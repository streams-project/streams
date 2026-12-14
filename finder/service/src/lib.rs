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

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use contract::finder::{FindAnswer, FindRequest, FinderHealth, FoundSource, SlotHealth};
use contract::hello::ServiceState;

use crate::cache::SearchCache;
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
    /// Maximum cached search entries held in memory.
    pub cache_max_entries: usize,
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
            cache_max_entries: 2048,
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

/// A finder with its providers.
pub struct Finder {
    settings: Settings,
    slots: Vec<Arc<Slot>>,
    runs: Mutex<Runs>,
    cache: Arc<SearchCache>,
}

#[derive(Default)]
struct Runs {
    by_job: HashMap<String, Arc<Run>>,
    by_title: HashMap<RunKey, Arc<Run>>,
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
            settings.cache_max_entries,
        ));
        Self {
            settings,
            slots: providers
                .into_iter()
                .map(|provider| Arc::new(Slot::new(provider, failures_to_rest, rest)))
                .collect(),
            runs: Mutex::new(Runs::default()),
            cache,
        }
    }

    /// The search running for this title, or a new one. Two viewers pressing play on the same
    /// title share one search.
    fn run_for(&self, key: RunKey, request: &FindRequest) -> Arc<Run> {
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        let keep = self.settings.job_keep;
        runs.by_job.retain(|_, run| !run.expired(keep));
        runs.by_title.retain(|_, run| !run.finished());
        if let Some(run) = runs.by_title.get(&key) {
            return run.clone();
        }
        let run = Run::start(
            key.clone(),
            request,
            &self.slots,
            self.settings.provider_deadline,
            Arc::clone(&self.cache),
        );
        runs.by_title.insert(key, run.clone());
        runs.by_job.insert(run.job.clone(), run.clone());
        run
    }

    fn job(&self, job: &str) -> Option<Arc<Run>> {
        let runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
        runs.by_job.get(job).cloned()
    }

    /// Answer one request, within its budget.
    pub async fn find(&self, request: &FindRequest) -> FindAnswer {
        let key = RunKey::of(request);
        if let Some(cached) = self.cache.get(&key) {
            return cached;
        }
        let run = self.run_for(key, request);
        let budget = Duration::from_millis(u64::from(request.budget_ms));
        wait(&run, budget, self.settings.grace).await;
        run.answer()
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

async fn find(
    State(finder): State<Arc<Finder>>,
    headers: HeaderMap,
    Json(request): Json<FindRequest>,
) -> Response {
    if let Some(refusal) = refused_tokens(&finder.settings.tokens, &headers) {
        return refusal;
    }
    // Only a new search. A job handle names a run that already asked, so its answer holds whatever
    // was found before the sources went down, and refusing it would throw that away.
    if let Some(why) = finder.dark() {
        return (StatusCode::SERVICE_UNAVAILABLE, why).into_response();
    }
    Json(finder.find(&request).await).into_response()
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
        Some(run) => Json(run.answer()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn health(State(finder): State<Arc<Finder>>) -> Json<FinderHealth> {
    Json(FinderHealth {
        build: finder.settings.build.clone(),
        state: finder.state(),
        slots: finder.slot_health(),
    })
}

/// The published routes.
pub fn router(finder: Arc<Finder>) -> Router {
    Router::new()
        .route("/v1/find", post(find))
        .route("/v1/find/{job}", get(rest))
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
