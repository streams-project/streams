//! The finder without its sources. A pack implements [`Provider`] and hands its list to [`run`];
//! everything else, from the token check to partial answers, lives here once.

mod cache;
pub mod id_bridge;
pub mod pack_kit;
mod search;
mod slot;
pub mod subtitle;
pub mod subtitle_ass;
pub mod subtitle_zip;

use std::collections::{HashMap, VecDeque};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use contract::EpisodeRef;
use contract::TitleKey;
use contract::finder::{FindAnswer, FindRequest, FinderHealth, FoundSource, SlotHealth};
use contract::hello::ServiceState;
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use serde::{Deserialize, Serialize};

use crate::cache::{AdaptiveCacheConfig, AdaptiveCachePolicy, CacheLookup, SearchCache};
pub use crate::cache::{ProviderStability, has_short_lived_signed_url};
use crate::search::{Run, RunKey, wait};
use crate::slot::{DEFAULT_FAILURES_TO_REST, DEFAULT_REST, Slot};

/// The way out of this process. A provider fetches pages from the outside, and every one of those
/// addresses comes from a page or a list rather than from this install, so they all go through the
/// guard: one deny table, the address pinned between resolving and connecting, each redirect hop
/// checked again, and bytes capped while they are read.
pub use net_guard::{Ask, Fetched, Guard, Limits, Refusal};

/// Prefix used to encode a structured rate-limit rest duration inside [`Failed`].
const RATE_LIMITED_PREFIX: &str = "rate_limited:";

/// Why a provider gave no answer. A title it simply does not have is an empty list instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed(pub String);

impl Failed {
    /// Signal an upstream rate limit (e.g. HTTP 429) with a requested cooldown.
    #[must_use]
    pub fn rate_limited(retry_after: Duration) -> Self {
        let secs = retry_after.as_secs().max(1);
        Self(format!("{RATE_LIMITED_PREFIX}{secs}s"))
    }

    /// Extract the requested cooldown if this failure came from [`Failed::rate_limited`].
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        let rest = self.0.strip_prefix(RATE_LIMITED_PREFIX)?;
        let digits = rest.strip_suffix('s').unwrap_or(rest).trim();
        digits.parse::<u64>().ok().map(Duration::from_secs)
    }
}

/// One source of video.
#[async_trait]
pub trait Provider: Send + Sync {
    /// A short stable name for health reports.
    fn name(&self) -> &str;
    /// Look for this title. Dropped at the provider deadline.
    async fn find(&self, request: &FindRequest) -> Result<Vec<FoundSource>, Failed>;
}

/// Settings read at start. A missing one turns its feature off and says so.
#[derive(Clone, Debug)]
pub struct Settings {
    pub build: String,
    /// Accepted service tokens. Two during a rotation, none turns finding off.
    pub tokens: Vec<String>,
    /// How long a provider may take, however large the budget.
    pub provider_deadline: Duration,
    /// How long to keep waiting for others once one source has arrived.
    pub grace: Duration,
    /// How long a finished search stays readable.
    pub job_keep: Duration,
    /// Consecutive failures before a provider rests.
    pub failures_to_rest: u32,
    /// How long a provider rests before a single half-open probe.
    pub rest: Duration,
    /// TTL for cached positive (`Found`) searches. Zero disables caching.
    pub cache_ttl: Duration,
    /// TTL for cached genuine `NotFound` searches. Zero disables negative caching.
    pub negative_cache_ttl: Duration,
    /// Stale-while-revalidate window past `cache_ttl` (zero disables SWR background refresh).
    pub cache_swr: Duration,
    /// Maximum cached search entries held in memory.
    pub cache_max_entries: usize,
    /// Adaptive TTL bounds for observation-driven cache scaling.
    pub adaptive_cache: AdaptiveCacheConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            build: option_env!("FINDER_BUILD").unwrap_or("dev").to_owned(),
            tokens: Vec::new(),
            provider_deadline: Duration::from_secs(12),
            grace: Duration::from_millis(1500),
            job_keep: Duration::from_secs(120),
            failures_to_rest: DEFAULT_FAILURES_TO_REST,
            rest: DEFAULT_REST,
            // Off in Default so direct in-process unit tests observe uncached calls unless opted in.
            // `Settings::from_env()` enables production TTL caching by default.
            cache_ttl: Duration::ZERO,
            negative_cache_ttl: Duration::ZERO,
            cache_swr: Duration::ZERO,
            cache_max_entries: 2048,
            adaptive_cache: AdaptiveCacheConfig::default(),
        }
    }
}

pub(crate) fn env_u64(name: &str, default: u64, min: u64, max: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(default, |v| v.clamp(min, max))
}

impl Settings {
    /// Read settings from environment variables with safe production defaults.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            tokens: tokens_from_env(),
            provider_deadline: Duration::from_millis(env_u64(
                "FINDER_PROVIDER_DEADLINE_MS",
                12_000,
                500,
                60_000,
            )),
            grace: Duration::from_millis(env_u64("FINDER_GRACE_MS", 1_500, 0, 30_000)),
            job_keep: Duration::from_secs(env_u64("FINDER_JOB_KEEP_S", 120, 10, 3_600)),
            failures_to_rest: u32::try_from(env_u64(
                "FINDER_FAILURES_TO_REST",
                u64::from(DEFAULT_FAILURES_TO_REST),
                1,
                50,
            ))
            .unwrap_or(DEFAULT_FAILURES_TO_REST),
            rest: Duration::from_secs(env_u64("FINDER_REST_S", DEFAULT_REST.as_secs(), 5, 3_600)),
            cache_ttl: Duration::from_secs(env_u64("FINDER_CACHE_TTL_S", 300, 0, 86_400)),
            negative_cache_ttl: Duration::from_secs(env_u64(
                "FINDER_NEGATIVE_CACHE_TTL_S",
                60,
                0,
                3_600,
            )),
            cache_swr: Duration::from_secs(env_u64("FINDER_CACHE_SWR_S", 60, 0, 3_600)),
            cache_max_entries: usize::try_from(env_u64(
                "FINDER_CACHE_MAX_ENTRIES",
                2_048,
                0,
                100_000,
            ))
            .unwrap_or(2_048),
            ..Self::default()
        }
    }
}

/// Request body accepted by `POST /v1/invalidate`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct InvalidateRequest {
    #[serde(default)]
    pub title: Option<TitleKey>,
    #[serde(default)]
    pub episode: Option<EpisodeRef>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
}

/// Summary returned by `POST /v1/invalidate`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct InvalidateReply {
    pub evicted: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub providers_penalized: Vec<String>,
}

/// A finder with its providers.
pub struct Finder {
    settings: Settings,
    slots: Vec<Arc<Slot>>,
    runs: Arc<Mutex<Runs>>,
    cache: Arc<SearchCache>,
}

#[derive(Default)]
struct Runs {
    by_job: HashMap<String, Arc<Run>>,
    by_title: HashMap<RunKey, Arc<Run>>,
    // Every job has the same retention duration. Publication under this
    // registry lock makes completion order expiry order as well.
    completed: VecDeque<(Instant, String)>,
}

impl Runs {
    fn prune(&mut self, keep: Duration) {
        let now = Instant::now();
        while let Some((finished, job)) = self.completed.front() {
            if now.duration_since(*finished) < keep {
                break;
            }
            self.by_job.remove(job);
            self.completed.pop_front();
        }
    }
}

impl Finder {
    /// A finder over these providers.
    #[must_use]
    pub fn new(settings: Settings, providers: Vec<Arc<dyn Provider>>) -> Self {
        let failures_to_rest = settings.failures_to_rest;
        let rest = settings.rest;
        let cache = Arc::new(SearchCache::new(
            settings.cache_ttl,
            settings.negative_cache_ttl,
            settings.cache_swr,
            settings.cache_max_entries,
            AdaptiveCachePolicy::new(settings.adaptive_cache.clone()),
        ));
        Self {
            settings,
            slots: providers
                .into_iter()
                .map(|provider| Arc::new(Slot::new(provider, failures_to_rest, rest)))
                .collect(),
            runs: Arc::default(),
            cache,
        }
    }

    // Keep lookup and admission under the same lock as publication and invalidation.
    // The active run is also the SWR reservation, so failures cannot strand a stale entry.
    fn lookup(&self, request: &FindRequest) -> Result<FindAnswer, Arc<Run>> {
        let key = RunKey::of(request);
        if let Some(answer) = self.cache.fresh(&key) {
            return Ok(answer);
        }
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        let stale = match self.cache.get(&key) {
            CacheLookup::Fresh(answer) => return Ok(answer),
            CacheLookup::Stale(answer) => Some(answer),
            CacheLookup::Miss => None,
        };
        if let Some(run) = runs.by_title.get(&key) {
            return stale.ok_or_else(|| run.clone());
        }
        runs.prune(self.settings.job_keep);
        let run = Run::start(
            key.clone(),
            request,
            &self.slots,
            self.settings.provider_deadline,
            Arc::clone(&self.cache),
            Arc::clone(&self.runs),
        );
        if !run.finished() {
            runs.by_title.insert(key, run.clone());
            runs.by_job.insert(run.job.clone(), run.clone());
        }
        stale.ok_or(run)
    }

    fn job(&self, job: &str) -> Option<Arc<Run>> {
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        runs.prune(self.settings.job_keep);
        runs.by_job.get(job).cloned()
    }

    /// Answer one request, within its budget.
    pub async fn find(&self, request: &FindRequest) -> FindAnswer {
        let run = match self.lookup(request) {
            Ok(answer) => return answer,
            Err(run) => run,
        };
        let budget = Duration::from_millis(u64::from(request.budget_ms));
        wait(&run, budget, self.settings.grace).await;
        run.answer()
    }

    /// Evict confirmed-stale cached entries matching `(title, episode)` or `url` and tighten
    /// adaptive cache TTLs for the owning providers.
    pub fn invalidate(&self, request: &InvalidateRequest) -> InvalidateReply {
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        let (evicted, providers_penalized) = self.cache.invalidate(
            request.title,
            request.episode.as_ref(),
            request.url.as_deref(),
            request.provider.as_deref(),
        );
        // Preserve handles for existing waiters but detach matching refreshes. A late
        // completion may only publish if it still owns the key.
        for key in &evicted {
            runs.by_title.remove(key);
        }
        let url = request
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(net_guard::canonical_url_key);
        if request.title.is_some() || url.is_some() {
            let episode = request.episode.as_ref().map(|ep| (ep.season, ep.episode));
            runs.by_title.retain(|key, run| {
                let title_matches = request.title.is_none_or(|title| {
                    key.title == title && episode.is_none_or(|ep| key.episode == Some(ep))
                });
                !(title_matches && url.as_ref().is_none_or(|url| run.contains_url(url)))
            });
        }
        InvalidateReply {
            evicted: evicted.len(),
            providers_penalized,
        }
    }

    /// Snapshot empirical stability metrics for `provider`, if any observations exist.
    #[must_use]
    pub fn provider_stability(&self, provider: &str) -> Option<ProviderStability> {
        self.cache.policy().stability(provider)
    }

    /// Effective adaptive cache TTL for `provider` under this finder's `cache_ttl`.
    #[must_use]
    pub fn effective_provider_ttl(&self, provider: &str) -> Duration {
        self.cache
            .policy()
            .ttl_for_provider(self.settings.cache_ttl, provider)
    }

    /// Why this finder cannot look at all right now, if it cannot.
    ///
    /// A finder with nothing able to look must not answer not found. That word means the title
    /// does not exist, and the server turns it into a four hundred and four the viewer reads as
    /// final; a finder that said nothing becomes a five hundred and three with a retry, which is
    /// the truth when every source is down. The two were the same answer, so a whole install
    /// whose only pack was resting told every viewer that nothing in the catalogue exists.
    #[must_use]
    pub fn dark(&self) -> Option<&'static str> {
        if self.slots.is_empty() {
            return Some("no source: this finder was started with no providers");
        }
        if self.slots.iter().any(|slot| slot.working()) {
            return None;
        }
        Some("no source is answering: every provider is resting after repeated failures")
    }

    fn state(&self) -> ServiceState {
        if self.settings.tokens.is_empty() || self.dark().is_some() {
            ServiceState::Degraded
        } else {
            ServiceState::Ready
        }
    }

    fn slot_health(&self) -> Vec<SlotHealth> {
        self.slots.iter().map(|slot| slot.health()).collect()
    }
}

pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |seen, (x, y)| seen | (x ^ y)) == 0
}

pub(crate) fn allowed(tokens: &[String], headers: &HeaderMap) -> bool {
    let Some(given) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return false;
    };
    // Every token is compared, so the time taken does not show which one matched.
    tokens
        .iter()
        .fold(false, |hit, t| same(t.as_bytes(), given.as_bytes()) | hit)
}

pub(crate) fn refused_tokens(tokens: &[String], headers: &HeaderMap) -> Option<Response> {
    if tokens.is_empty() {
        let why = "finding is off: no service token is set";
        return Some((StatusCode::SERVICE_UNAVAILABLE, why).into_response());
    }
    if !allowed(tokens, headers) {
        return Some(StatusCode::UNAUTHORIZED.into_response());
    }
    None
}

/// Protocol header carried on every video finder HTTP response so `launcher` and `server`
/// can fail fast on pre-ABI-2 JSON pack binaries instead of silently hitting HTTP 415 on `/v1/find`.
pub const FINDER_PROTOCOL_HEADER: &str = "Finder-Protocol";
/// Current video finder wire protocol version (ABI-2 protobuf).
pub const FINDER_PROTOCOL_VERSION: &str = "2";

fn is_protobuf_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::trim)
        .is_some_and(|media| media.eq_ignore_ascii_case(PROTOBUF_MEDIA_TYPE))
}

fn reply<T: ProtoWire>(value: &T) -> Response {
    let Ok(bytes) = value.encode_proto() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut out = HeaderMap::new();
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(PROTOBUF_MEDIA_TYPE),
    );
    out.insert(
        header::HeaderName::from_static("finder-protocol"),
        HeaderValue::from_static(FINDER_PROTOCOL_VERSION),
    );
    (StatusCode::OK, out, bytes).into_response()
}

async fn find(State(finder): State<Arc<Finder>>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(refusal) = refused_tokens(&finder.settings.tokens, &headers) {
        return refusal;
    }
    if !is_protobuf_content_type(&headers) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(request) = FindRequest::decode_proto(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // Only a new search. A job handle names a run that already asked, so its answer holds whatever
    // was found before the sources went down, and refusing it would throw that away.
    if let Some(why) = finder.dark() {
        return (StatusCode::SERVICE_UNAVAILABLE, why).into_response();
    }
    reply(&finder.find(&request).await)
}

async fn rest(
    State(finder): State<Arc<Finder>>,
    Path(job): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refusal) = refused_tokens(&finder.settings.tokens, &headers) {
        return refusal;
    }
    match finder.job(&job) {
        Some(run) => reply(&run.answer()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn health(State(finder): State<Arc<Finder>>) -> Response {
    reply(&FinderHealth {
        build: finder.settings.build.clone(),
        state: finder.state(),
        slots: finder.slot_health(),
    })
}

async fn invalidate_route(
    State(finder): State<Arc<Finder>>,
    headers: HeaderMap,
    Json(request): Json<InvalidateRequest>,
) -> Response {
    if let Some(refusal) = refused_tokens(&finder.settings.tokens, &headers) {
        return refusal;
    }
    let has_url = request.url.as_deref().is_some_and(|u| !u.trim().is_empty());
    if request.title.is_none() && !has_url {
        return StatusCode::BAD_REQUEST.into_response();
    }
    Json(finder.invalidate(&request)).into_response()
}

/// The published routes.
pub fn router(finder: Arc<Finder>) -> Router {
    Router::new()
        .route("/v1/find", post(find))
        .route("/v1/find/{job}", get(rest))
        .route("/v1/invalidate", post(invalidate_route))
        .route("/v1/health", get(health))
        .with_state(finder)
}

pub(crate) fn tokens_from_env() -> Vec<String> {
    ["FINDER_SERVICE_TOKEN", "FINDER_SERVICE_TOKEN_NEXT"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .filter(|token| !token.is_empty())
        .collect()
}

/// Run a finder from the environment until it stops. A pack's whole `main` is this one call.
pub async fn run(providers: Vec<Arc<dyn Provider>>) -> ExitCode {
    let Ok(bind) = std::env::var("FINDER_BIND") else {
        eprintln!("not started: FINDER_BIND is not set");
        return ExitCode::from(2);
    };
    let settings = Settings::from_env();
    if settings.tokens.is_empty() {
        eprintln!("finding is off: FINDER_SERVICE_TOKEN is not set");
    }
    if providers.is_empty() {
        eprintln!("no providers, so every search finds nothing");
    }
    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(listener) => listener,
        Err(why) => {
            eprintln!("not started: {why}");
            return ExitCode::from(2);
        }
    };
    let finder = Arc::new(Finder::new(settings, providers));
    if let Err(why) = axum::serve(listener, router(finder)).await {
        eprintln!("stopped: {why}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
