//! Reusable HTTP runtime for subtitle packs: constant-time rotating bearer auth, `/v1/health`
//! with per-slot circuit breakers, parallel provider fan-out, bounded TTL search caching,
//! locator-ownership routing on `/v1/file`, and automatic `.ass`/`.ssa` -> WebVTT conversion.

use std::collections::{HashMap, HashSet};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use contract::finder::{FinderHealth, SlotHealth};
use contract::hello::ServiceState;
use contract::{EpisodeRef, TitleKey};
use serde::Serialize;

use crate::slot::{DEFAULT_FAILURES_TO_REST, DEFAULT_REST};
use crate::subtitle_ass::{ass_to_vtt, is_ass_or_ssa};
use crate::subtitle_zip::MAX_ZIP_ENTRY_BYTES;
use crate::{Failed, env_u64, refused_tokens, tokens_from_env};

const MIN_RATE_LIMIT_REST: Duration = Duration::from_secs(5);
const MAX_RATE_LIMIT_REST: Duration = Duration::from_secs(3600);

/// Parsed search parameters received on `GET /v1/search`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleQuery {
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub name: Option<String>,
    pub year: Option<u32>,
    pub imdb_id: Option<String>,
    pub original_language: Option<String>,
}

impl SubtitleQuery {
    fn cache_key(&self) -> String {
        let ep = self.episode.as_ref().map(|e| (e.season, e.episode));
        let name = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let imdb_id = self
            .imdb_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        let original_language = self
            .original_language
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        serde_json::to_string(&(
            self.title.to_string(),
            ep,
            name,
            self.year,
            imdb_id,
            original_language,
        ))
        .unwrap_or_else(|_| self.title.to_string())
    }
}

/// One subtitle file offered by a [`SubtitleProvider`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SubtitleOffer {
    pub locator: String,
    pub language: String,
    #[serde(default)]
    pub hearing_impaired: bool,
}

#[derive(Serialize)]
struct SearchReply {
    files: Vec<SubtitleOffer>,
}

/// One source of subtitle files.
#[async_trait]
pub trait SubtitleProvider: Send + Sync {
    /// Short stable name for health reports.
    fn name(&self) -> &str;
    /// True when this provider owns `locator` and should handle `/v1/file?locator=...`.
    fn handles_locator(&self, locator: &str) -> bool;
    /// Search available subtitle tracks for a title/episode.
    async fn search(&self, query: &SubtitleQuery) -> Result<Vec<SubtitleOffer>, Failed>;
    /// Fetch raw subtitle bytes (SRT, WebVTT, or ASS/SSA) for an owned locator.
    async fn fetch(&self, locator: &str) -> Result<Vec<u8>, Failed>;
}

/// Settings for [`SubtitleService`].
#[derive(Clone, Debug)]
pub struct SubtitleSettings {
    pub build: String,
    pub tokens: Vec<String>,
    pub provider_deadline: Duration,
    pub failures_to_rest: u32,
    pub rest: Duration,
    pub cache_ttl: Duration,
    pub negative_cache_ttl: Duration,
    pub cache_max_entries: usize,
    pub max_file_bytes: usize,
}

impl Default for SubtitleSettings {
    fn default() -> Self {
        Self {
            build: option_env!("FINDER_BUILD").unwrap_or("dev").to_owned(),
            tokens: Vec::new(),
            provider_deadline: Duration::from_secs(10),
            failures_to_rest: DEFAULT_FAILURES_TO_REST,
            rest: DEFAULT_REST,
            cache_ttl: Duration::ZERO,
            negative_cache_ttl: Duration::ZERO,
            cache_max_entries: 2048,
            max_file_bytes: MAX_ZIP_ENTRY_BYTES,
        }
    }
}

impl SubtitleSettings {
    /// Read settings from environment variables with safe production defaults.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            tokens: tokens_from_env(),
            provider_deadline: Duration::from_millis(env_u64(
                "FINDER_PROVIDER_DEADLINE_MS",
                10_000,
                500,
                60_000,
            )),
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

#[derive(Default)]
struct SlotState {
    failures: u32,
    resting_until: Option<Instant>,
    probe_in_flight: bool,
}

struct SubtitleSlot {
    provider: Arc<dyn SubtitleProvider>,
    failures_to_rest: u32,
    rest: Duration,
    state: Mutex<SlotState>,
}

impl SubtitleSlot {
    fn new(provider: Arc<dyn SubtitleProvider>, failures_to_rest: u32, rest: Duration) -> Self {
        Self {
            provider,
            failures_to_rest: failures_to_rest.max(1),
            rest,
            state: Mutex::new(SlotState::default()),
        }
    }

    fn working(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .resting_until
            .is_none_or(|until| Instant::now() >= until)
    }

    fn try_acquire(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match state.resting_until {
            None => true,
            Some(until) if Instant::now() < until => false,
            Some(_) => {
                if state.probe_in_flight {
                    false
                } else {
                    state.probe_in_flight = true;
                    true
                }
            }
        }
    }

    fn succeeded(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.failures = 0;
        state.resting_until = None;
        state.probe_in_flight = false;
    }

    fn failed(&self, err: &Failed) {
        let name = self.provider.name();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let was_probe = state.probe_in_flight;
        state.probe_in_flight = false;
        eprintln!("subtitle provider {name} failed: {}", err.0);

        if let Some(retry_after) = err.retry_after() {
            let delay = retry_after.clamp(MIN_RATE_LIMIT_REST, MAX_RATE_LIMIT_REST);
            state.failures = state.failures.saturating_add(1);
            state.resting_until = Some(Instant::now() + delay);
            return;
        }
        if was_probe {
            state.failures = self.failures_to_rest;
            state.resting_until = Some(Instant::now() + self.rest);
            return;
        }
        state.failures = state.failures.saturating_add(1);
        if state.failures >= self.failures_to_rest {
            state.failures = 0;
            state.resting_until = Some(Instant::now() + self.rest);
        }
    }

    fn health(&self) -> SlotHealth {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        match state.resting_until {
            None => SlotHealth {
                name: self.provider.name().to_owned(),
                state: ServiceState::Ready,
                consecutive_failures: (state.failures > 0).then_some(state.failures),
                resting_remaining_s: None,
            },
            Some(until) if now < until => {
                let remaining = until.saturating_duration_since(now).as_secs().max(1);
                SlotHealth {
                    name: self.provider.name().to_owned(),
                    state: ServiceState::Degraded,
                    consecutive_failures: (state.failures > 0).then_some(state.failures),
                    resting_remaining_s: Some(u32::try_from(remaining).unwrap_or(u32::MAX)),
                }
            }
            Some(_) => SlotHealth {
                name: self.provider.name().to_owned(),
                state: ServiceState::Degraded,
                consecutive_failures: None,
                resting_remaining_s: Some(0),
            },
        }
    }
}

struct CachedSearch {
    files: Vec<SubtitleOffer>,
    stored_at: Instant,
    expires_at: Instant,
}

/// Subtitle service over one or more [`SubtitleProvider`] implementations.
pub struct SubtitleService {
    settings: SubtitleSettings,
    slots: Vec<Arc<SubtitleSlot>>,
    cache: Mutex<HashMap<String, CachedSearch>>,
}

impl SubtitleService {
    #[must_use]
    pub fn new(settings: SubtitleSettings, providers: Vec<Arc<dyn SubtitleProvider>>) -> Self {
        let failures_to_rest = settings.failures_to_rest;
        let rest = settings.rest;
        Self {
            settings,
            slots: providers
                .into_iter()
                .map(|p| Arc::new(SubtitleSlot::new(p, failures_to_rest, rest)))
                .collect(),
            cache: Mutex::new(HashMap::new()),
        }
    }

    #[must_use]
    pub fn dark(&self) -> Option<&'static str> {
        if self.slots.is_empty() {
            return Some("no subtitle source: started with no providers");
        }
        if self.slots.iter().any(|slot| slot.working()) {
            return None;
        }
        Some("no subtitle source is answering: every provider is resting")
    }

    fn state(&self) -> ServiceState {
        if self.settings.tokens.is_empty() || self.dark().is_some() {
            ServiceState::Degraded
        } else {
            ServiceState::Ready
        }
    }

    fn cache_get(&self, key: &str) -> Option<Vec<SubtitleOffer>> {
        if self.settings.cache_max_entries == 0
            || (self.settings.cache_ttl.is_zero() && self.settings.negative_cache_ttl.is_zero())
        {
            return None;
        }
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if let Some(entry) = cache.get(key) {
            if entry.expires_at > now {
                return Some(entry.files.clone());
            }
            cache.remove(key);
        }
        None
    }

    fn cache_put(&self, key: String, files: Vec<SubtitleOffer>) {
        if self.settings.cache_max_entries == 0 {
            return;
        }
        let ttl = if files.is_empty() {
            self.settings.negative_cache_ttl
        } else {
            self.settings.cache_ttl
        };
        if ttl.is_zero() {
            return;
        }
        let now = Instant::now();
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= self.settings.cache_max_entries && !cache.contains_key(&key) {
            cache.retain(|_, entry| entry.expires_at > now);
            while cache.len() >= self.settings.cache_max_entries {
                let oldest = cache
                    .iter()
                    .min_by_key(|(_, entry)| entry.stored_at)
                    .map(|(k, _)| k.clone());
                match oldest {
                    Some(old) => {
                        cache.remove(&old);
                    }
                    None => break,
                }
            }
        }
        cache.insert(
            key,
            CachedSearch {
                files,
                stored_at: now,
                expires_at: now + ttl,
            },
        );
    }

    /// Search all working providers in parallel, deduplicating by `(language, locator)`.
    pub async fn search(&self, query: &SubtitleQuery) -> Vec<SubtitleOffer> {
        let key = query.cache_key();
        if let Some(cached) = self.cache_get(&key) {
            return cached;
        }
        let deadline = self.settings.provider_deadline;
        let mut tasks = Vec::new();
        for (idx, slot) in self.slots.iter().enumerate() {
            if !slot.try_acquire() {
                continue;
            }
            let slot = Arc::clone(slot);
            let query = query.clone();
            tasks.push(tokio::spawn(async move {
                let provider = Arc::clone(&slot.provider);
                let inner = tokio::spawn(async move {
                    tokio::time::timeout(deadline, provider.search(&query)).await
                });
                let (ok, offers) = match inner.await {
                    Ok(Ok(Ok(offers))) => {
                        slot.succeeded();
                        (true, offers)
                    }
                    Ok(Ok(Err(err))) => {
                        slot.failed(&err);
                        (false, Vec::new())
                    }
                    Ok(Err(_)) => {
                        slot.failed(&Failed(String::from("no answer by the deadline")));
                        (false, Vec::new())
                    }
                    Err(_) => {
                        slot.failed(&Failed(String::from("it panicked")));
                        (false, Vec::new())
                    }
                };
                (idx, ok, offers)
            }));
        }

        let mut per_provider: Vec<(usize, Vec<SubtitleOffer>)> = Vec::new();
        let mut any_ok = false;
        for task in tasks {
            if let Ok((idx, ok, offers)) = task.await {
                if ok {
                    any_ok = true;
                }
                per_provider.push((idx, offers));
            }
        }
        per_provider.sort_by_key(|(idx, _)| *idx);

        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut out = Vec::new();
        for (_, offers) in per_provider {
            for offer in offers {
                if offer.locator.trim().is_empty() || offer.language.trim().is_empty() {
                    continue;
                }
                let dedup_key = (
                    offer.language.trim().to_ascii_lowercase(),
                    offer.locator.clone(),
                );
                if seen.insert(dedup_key) {
                    out.push(offer);
                }
            }
        }

        if !out.is_empty() || any_ok {
            self.cache_put(key, out.clone());
        }
        out
    }

    /// Fetch raw subtitle bytes via the provider that owns `locator`, enforcing `max_file_bytes`
    /// and converting `.ass`/`.ssa` scripts to WebVTT automatically.
    ///
    /// # Errors
    /// Returns HTTP status codes: `400` if no provider claims `locator`, `413` if over cap,
    /// `502` on provider failure/timeout.
    pub async fn fetch_file(&self, locator: &str) -> Result<Vec<u8>, StatusCode> {
        let Some(slot) = self
            .slots
            .iter()
            .find(|slot| slot.provider.handles_locator(locator))
        else {
            return Err(StatusCode::BAD_REQUEST);
        };
        let deadline = self.settings.provider_deadline;
        let provider = Arc::clone(&slot.provider);
        let loc = locator.to_owned();
        let inner =
            tokio::spawn(async move { tokio::time::timeout(deadline, provider.fetch(&loc)).await });
        let raw = match inner.await {
            Ok(Ok(Ok(bytes))) => {
                slot.succeeded();
                bytes
            }
            Ok(Ok(Err(err))) => {
                slot.failed(&err);
                return Err(StatusCode::BAD_GATEWAY);
            }
            Ok(Err(_)) => {
                slot.failed(&Failed(String::from("file fetch timed out")));
                return Err(StatusCode::BAD_GATEWAY);
            }
            Err(_) => {
                slot.failed(&Failed(String::from("file fetch panicked")));
                return Err(StatusCode::BAD_GATEWAY);
            }
        };
        if raw.len() > self.settings.max_file_bytes {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        if is_ass_or_ssa(&raw) {
            let text = String::from_utf8_lossy(&raw);
            let converted = ass_to_vtt(&text).into_bytes();
            if converted.len() > self.settings.max_file_bytes {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            return Ok(converted);
        }
        Ok(raw)
    }
}

/// Protocol header carried on every subtitle pack HTTP response so `launcher` and `server`
/// can verify wire compatibility during startup health checks.
pub const SUBTITLE_PROTOCOL_HEADER: &str = "Subtitle-Protocol";
/// Current subtitle pack wire protocol version (JSON search + raw VTT/SRT `/v1/file`).
pub const SUBTITLE_PROTOCOL_VERSION: &str = "1";

fn with_subtitle_protocol(mut response: Response) -> Response {
    response.headers_mut().insert(
        axum::http::header::HeaderName::from_static("subtitle-protocol"),
        axum::http::HeaderValue::from_static(SUBTITLE_PROTOCOL_VERSION),
    );
    response
}

async fn search_route(
    State(service): State<Arc<SubtitleService>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(refusal) = refused_tokens(&service.settings.tokens, &headers) {
        return refusal;
    }
    if let Some(why) = service.dark() {
        return (StatusCode::SERVICE_UNAVAILABLE, why).into_response();
    }
    let Some(raw_title) = params.get("title") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(title) = TitleKey::parse(raw_title) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let episode = match (params.get("season"), params.get("episode")) {
        (Some(s), Some(e)) => match (s.parse::<u32>(), e.parse::<u32>()) {
            (Ok(season), Ok(episode)) => Some(EpisodeRef { season, episode }),
            _ => return StatusCode::BAD_REQUEST.into_response(),
        },
        (None, None) => None,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let query = SubtitleQuery {
        title,
        episode,
        name: params.get("name").cloned().filter(|s| !s.trim().is_empty()),
        year: params.get("year").and_then(|s| s.parse::<u32>().ok()),
        imdb_id: params
            .get("imdb_id")
            .cloned()
            .filter(|s| !s.trim().is_empty()),
        original_language: params.get("lang").cloned().filter(|s| !s.trim().is_empty()),
    };
    let files = service.search(&query).await;
    with_subtitle_protocol(Json(SearchReply { files }).into_response())
}

async fn file_route(
    State(service): State<Arc<SubtitleService>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(refusal) = refused_tokens(&service.settings.tokens, &headers) {
        return refusal;
    }
    let Some(locator) = params
        .get("locator")
        .map(String::as_str)
        .filter(|s| !s.is_empty())
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match service.fetch_file(locator).await {
        Ok(bytes) => with_subtitle_protocol(bytes.into_response()),
        Err(status) => status.into_response(),
    }
}

async fn health_route(State(service): State<Arc<SubtitleService>>) -> Response {
    with_subtitle_protocol(
        Json(FinderHealth {
            build: service.settings.build.clone(),
            state: service.state(),
            slots: service.slots.iter().map(|s| s.health()).collect(),
        })
        .into_response(),
    )
}

/// Published subtitle pack routes: `GET /v1/search`, `GET /v1/file`, `GET /v1/health`.
pub fn router(service: Arc<SubtitleService>) -> Router {
    Router::new()
        .route("/v1/search", get(search_route))
        .route("/v1/file", get(file_route))
        .route("/v1/health", get(health_route))
        .with_state(service)
}

/// Run a subtitle pack from the environment until it stops.
pub async fn run(providers: Vec<Arc<dyn SubtitleProvider>>) -> ExitCode {
    let Ok(bind) = std::env::var("FINDER_BIND") else {
        eprintln!("not started: FINDER_BIND is not set");
        return ExitCode::from(2);
    };
    let settings = SubtitleSettings::from_env();
    if settings.tokens.is_empty() {
        eprintln!("subtitles are off: FINDER_SERVICE_TOKEN is not set");
    }
    if providers.is_empty() {
        eprintln!("no subtitle providers configured");
    }
    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(listener) => listener,
        Err(why) => {
            eprintln!("not started: {why}");
            return ExitCode::from(2);
        }
    };
    let service = Arc::new(SubtitleService::new(settings, providers));
    if let Err(why) = axum::serve(listener, router(service)).await {
        eprintln!("stopped: {why}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_query() -> SubtitleQuery {
        SubtitleQuery {
            title: TitleKey::parse("tv:101").unwrap(),
            episode: Some(EpisodeRef {
                season: 1,
                episode: 3,
            }),
            name: Some("Tatort".to_owned()),
            year: Some(1970),
            imdb_id: Some("tt0806910".to_owned()),
            original_language: Some("de".to_owned()),
        }
    }

    #[test]
    fn subtitle_cache_key_isolates_all_metadata_dimensions() {
        let base = base_query();
        let base_key = base.cache_key();

        // Canonicalization of whitespace & casing matches.
        let canonical = SubtitleQuery {
            name: Some("  Tatort ".to_owned()),
            imdb_id: Some(" TT0806910 ".to_owned()),
            original_language: Some(" DE ".to_owned()),
            ..base.clone()
        };
        assert_eq!(canonical.cache_key(), base_key);

        // Empty/blank optional fields normalize to None.
        let mut blank = base.clone();
        blank.name = Some("   ".to_owned());
        blank.imdb_id = Some(String::new());
        blank.original_language = Some(" ".to_owned());
        let mut absent = base.clone();
        absent.name = None;
        absent.imdb_id = None;
        absent.original_language = None;
        assert_eq!(blank.cache_key(), absent.cache_key());

        let mut diff_title = base.clone();
        diff_title.title = TitleKey::parse("tv:102").unwrap();
        assert_ne!(diff_title.cache_key(), base_key);

        let mut diff_ep = base.clone();
        diff_ep.episode = Some(EpisodeRef {
            season: 1,
            episode: 4,
        });
        assert_ne!(diff_ep.cache_key(), base_key);

        let mut diff_name = base.clone();
        diff_name.name = Some("Dark".to_owned());
        assert_ne!(diff_name.cache_key(), base_key);

        let mut diff_year = base.clone();
        diff_year.year = Some(2017);
        assert_ne!(diff_year.cache_key(), base_key);

        let mut diff_imdb = base.clone();
        diff_imdb.imdb_id = Some("tt5753856".to_owned());
        assert_ne!(diff_imdb.cache_key(), base_key);

        let mut diff_lang = base;
        diff_lang.original_language = Some("en".to_owned());
        assert_ne!(diff_lang.cache_key(), base_key);
    }
}
