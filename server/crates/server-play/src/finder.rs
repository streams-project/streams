//! The finder, reached over a private route with a service token. Tests use a scripted one.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use contract::finder::{
    FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource, SlotHealth,
};
use contract::hello::ServiceState;
use contract::play::AttemptKind;
use contract::{EpisodeRef, TitleKey};
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use finder_open_films::{OpenFilmDownload, OpenFilms};
use moka::sync::Cache;
pub use net_guard::canonical_url_key;
use net_guard::{Ask, Fetched, Guard, Limits, MediaRequestKey};
use thiserror::Error;

use crate::saved::Saveable;

const FINDER_ACCEPT: &str = PROTOBUF_MEDIA_TYPE;

fn is_protobuf_response(fetched: &Fetched) -> bool {
    fetched
        .content_type
        .as_deref()
        .and_then(|v| v.split(';').next())
        .map(str::trim)
        .is_some_and(|media| media.eq_ignore_ascii_case(PROTOBUF_MEDIA_TYPE))
}

fn decode_wire<T: ProtoWire>(fetched: &Fetched) -> Option<T> {
    if is_protobuf_response(fetched) {
        T::decode_proto(&fetched.bytes).ok()
    } else {
        None
    }
}

/// Why a finder gave no answer.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum FinderError {
    #[error("no finder answered")]
    Unavailable,
}

/// Health of one configured finder endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinderStatus {
    pub address: String,
    pub build: Option<String>,
    pub state: ServiceState,
    pub slots: Vec<SlotHealth>,
}

/// An in-process follow-up owned by a play session.
#[derive(Clone, Debug)]
pub struct FinderJob(Continuation);

#[derive(Clone, Debug)]
enum Continuation {
    Opaque(Arc<str>),
    Packs {
        addresses: Arc<[String]>,
        targets: Arc<[PackJob]>,
        background: Option<Arc<BackgroundFanout>>,
    },
}

#[derive(Debug, Default)]
struct BackgroundInner {
    ready: Vec<(usize, FindAnswer)>,
    finished: bool,
}

#[derive(Debug, Default)]
struct BackgroundFanout {
    inner: Mutex<BackgroundInner>,
}

impl BackgroundFanout {
    fn push(&self, pack: usize, answer: FindAnswer) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.ready.push((pack, answer));
    }

    fn finish(&self) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.finished = true;
    }

    fn drain_ready(&self) -> (Vec<(usize, FindAnswer)>, bool) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let ready = std::mem::take(&mut guard.ready);
        (ready, guard.finished)
    }

    fn is_finished(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .finished
    }
}

#[derive(Clone, Debug)]
struct PackJob {
    pack: usize,
    segment: String,
}

impl FinderJob {
    /// A follow-up used by a finder implementation that manages its own job IDs.
    #[must_use]
    pub fn opaque_id(&self) -> Option<&str> {
        match &self.0 {
            Continuation::Opaque(id) => Some(id),
            Continuation::Packs { .. } => None,
        }
    }
}

/// What a finder returns to the play gate. Pack job IDs stay inside the server.
#[derive(Debug)]
pub struct FinderReply {
    pub outcome: FindOutcome,
    pub sources: Vec<FoundSource>,
    pub job: Option<FinderJob>,
}

impl From<FindAnswer> for FinderReply {
    fn from(answer: FindAnswer) -> Self {
        Self {
            outcome: answer.outcome,
            sources: answer.sources,
            job: answer
                .job
                .map(|id| FinderJob(Continuation::Opaque(id.into()))),
        }
    }
}

/// What play needs from a finder.
#[async_trait]
pub trait Finder: Send + Sync {
    /// Look for sources within the budget in the request.
    async fn find(&self, request: &FindRequest) -> Result<FinderReply, FinderError>;
    /// The rest of a partial answer.
    async fn rest(&self, job: &FinderJob) -> Result<FinderReply, FinderError>;
    /// Explicit permission for an exact direct-file record held by this finder.
    fn download(
        &self,
        _title: TitleKey,
        _episode: Option<&EpisodeRef>,
        _url: &str,
    ) -> Option<&OpenFilmDownload> {
        None
    }

    /// Every file of this title that the operator lets a device keep, in the list's order.
    fn saveable(&self, _request: &FindRequest) -> Vec<Saveable> {
        Vec::new()
    }

    /// Health of each configured finder endpoint.
    async fn health(&self) -> Vec<FinderStatus> {
        Vec::new()
    }
    /// Report a playback failure for validated staleness checking and pack cache invalidation.
    async fn report_invalid_attempt(
        &self,
        _session_key: &str,
        _title: TitleKey,
        _episode: Option<&EpisodeRef>,
        _url: &str,
    ) {
    }
}

/// A finder with answers set by a test.
#[derive(Debug, Default)]
pub struct MemoryFinder {
    answers: Mutex<Vec<FindAnswer>>,
    rest: Mutex<Vec<FindAnswer>>,
    /// Requests seen, so a test can prove none was made.
    pub seen: Mutex<Vec<FindRequest>>,
    /// True makes every call fail.
    pub down: std::sync::atomic::AtomicBool,
    /// True reports degraded/resting provider health without failing calls.
    pub degraded: std::sync::atomic::AtomicBool,
}

impl MemoryFinder {
    /// A finder that gives this answer, then a not found.
    #[must_use]
    pub fn answering(answer: FindAnswer) -> Self {
        let finder = Self::default();
        finder.push(answer);
        finder
    }

    /// Queue an answer for `find`.
    pub fn push(&self, answer: FindAnswer) {
        self.answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(answer);
    }

    /// Queue an answer for `rest`.
    pub fn push_rest(&self, answer: FindAnswer) {
        self.rest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(answer);
    }

    fn up(&self) -> Result<(), FinderError> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(FinderError::Unavailable);
        }
        Ok(())
    }
}

fn not_found() -> FindAnswer {
    FindAnswer {
        outcome: FindOutcome::NotFound,
        sources: Vec::new(),
        job: None,
    }
}

#[async_trait]
impl Finder for MemoryFinder {
    async fn find(&self, request: &FindRequest) -> Result<FinderReply, FinderError> {
        self.up()?;
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(request.clone());
        let mut answers = self
            .answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(if answers.is_empty() {
            not_found()
        } else {
            answers.remove(0)
        }
        .into())
    }

    async fn rest(&self, _: &FinderJob) -> Result<FinderReply, FinderError> {
        self.up()?;
        let mut answers = self
            .rest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(if answers.is_empty() {
            not_found()
        } else {
            answers.remove(0)
        }
        .into())
    }

    async fn health(&self) -> Vec<FinderStatus> {
        let state = if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            ServiceState::Down
        } else if self.degraded.load(std::sync::atomic::Ordering::SeqCst) {
            ServiceState::Degraded
        } else {
            ServiceState::Ready
        };
        vec![FinderStatus {
            address: String::from("memory"),
            build: None,
            state,
            slots: Vec::new(),
        }]
    }
}

/// The largest answer a finder may send. A source list is facts about a few dozen addresses.
const ANSWER_BYTES: usize = 1_000_000;

/// A backstop under the request deadline the API holds a play to, so a finder that answers its
/// headers and then stops writing cannot hold the request open to the end of that deadline. The
/// per-call budget below is what normally ends a search; this only catches the rest.
const BACKSTOP: Duration = Duration::from_secs(12);

/// How long the late attempts of a job may take. A job is already running, so reading it is quick.
const REST_BUDGET: Duration = Duration::from_secs(3);

/// How long an operator health probe waits on one finder endpoint.
const HEALTH_BUDGET: Duration = Duration::from_millis(1500);

/// Default hedge window after the first verified playable source arrives from any pack.
const DEFAULT_HEDGE_WINDOW: Duration = Duration::from_millis(150);

static CONFIGURED_HEDGE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(150);

/// Configure the process-wide finder hedge window in milliseconds from the binary entrypoint.
pub fn set_default_hedge_ms(ms: u64) {
    CONFIGURED_HEDGE_MS.store(ms.min(5_000), std::sync::atomic::Ordering::Relaxed);
}

/// When a complete (`Found`) verified playable response arrives within this warm-hit cutoff,
/// tighten the hedge window to [`WARM_SIBLING_DRAIN_WINDOW`] so sibling fast/warm packs still
/// merge without waiting out the full `hedge_window` for slow `NotFound` packs.
const WARM_FAST_PATH_CUTOFF: Duration = Duration::from_millis(25);

/// Maximum additional wait to drain fast/loopback sibling packs after a `< 25ms` warm `Found`.
const WARM_SIBLING_DRAIN_WINDOW: Duration = Duration::from_millis(10);

/// When only public-broadcaster packs respond first on pre-1995 archival works, wait up to this
/// extended hedge window so archive packs aren't cut off by modern broadcast clips.
const ARCHIVAL_BROADCASTER_HEDGE_WINDOW: Duration = Duration::from_millis(1800);

fn hedge_window_from_env() -> Duration {
    let ms = CONFIGURED_HEDGE_MS.load(std::sync::atomic::Ordering::Relaxed);
    if ms == DEFAULT_HEDGE_WINDOW.as_millis() as u64 {
        DEFAULT_HEDGE_WINDOW
    } else {
        Duration::from_millis(ms.min(5_000))
    }
}

fn is_broadcaster_group(group: &str) -> bool {
    group.starts_with("mediathekviewweb")
        || group.starts_with("srg_ssr")
        || group.starts_with("srg-ssr")
        || matches!(
            group,
            "ard"
                | "zdf"
                | "ndr"
                | "br"
                | "wdr"
                | "swr"
                | "mdr"
                | "hr"
                | "rbb"
                | "sr"
                | "3sat"
                | "phoenix"
                | "orf"
                | "srf"
                | "rts"
                | "rsi"
                | "rtr"
                | "nrk"
                | "nhk_world"
                | "nhk-world"
                | "rtve"
                | "ruv"
                | "lrt"
                | "arte"
        )
}

fn is_verified_playable(source: &FoundSource) -> bool {
    source.verified
        && matches!(
            source.kind,
            AttemptKind::Hls | AttemptKind::Dash | AttemptKind::File
        )
}

fn is_subtitle_only_provider(provider: &str) -> bool {
    provider.ends_with("-subs")
        || provider.contains("subtitle")
        || provider.contains("timedtext")
        || matches!(provider, "subsource" | "gestdown" | "assrt")
}

fn is_live_only_provider(provider: &str) -> bool {
    matches!(provider, "iptv-org" | "radio-browser" | "live-channels")
}

fn is_anime_only_provider(provider: &str) -> bool {
    matches!(
        provider,
        "jimaku" | "consumet-anime" | "nyaa" | "anime-only"
    )
}

fn is_episode_incapable_provider(provider: &str) -> bool {
    matches!(
        provider,
        "nasa"
            | "wikimedia-commons"
            | "europeana"
            | "cern-cds"
            | "mediaccc"
            | "tib-av"
            | "mrss-feeds"
    )
}

fn pack_matches_scope(slots: &[String], request: &FindRequest) -> bool {
    if slots.is_empty() {
        return true;
    }
    if slots.iter().all(|p| is_subtitle_only_provider(p)) {
        return false;
    }
    if (request.episode.is_some() || request.year.is_some())
        && slots.iter().all(|p| is_live_only_provider(p))
    {
        return false;
    }
    if request.is_anime == Some(false) && slots.iter().all(|p| is_anime_only_provider(p)) {
        return false;
    }
    if request.episode.is_some() && slots.iter().all(|p| is_episode_incapable_provider(p)) {
        return false;
    }
    true
}

/// Retention for source provenance used by validated invalidation.
const SOURCE_OWNERS_MAX: u64 = 100_000;
const SOURCE_OWNER_TTL: Duration = Duration::from_secs(6 * 3600);

/// Candidate stale stream failure report submitted to [`ValidatedInvalidator`].
#[derive(Clone, Debug)]
pub struct InvalidCandidate {
    pub session_key: String,
    pub url: String,
    pub title: Option<TitleKey>,
    pub episode: Option<EpisodeRef>,
    pub owner_pack: Option<String>,
}

/// Outcome of [`ValidatedInvalidator::record_failure_and_maybe_invalidate`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvalidationDecision {
    /// Ignored because the URL is not a valid HTTPS public URL.
    RejectedUrl,
    /// Below the distinct-session threshold; no `HEAD` probe or pack invalidation was run.
    BelowThreshold { distinct_sessions: usize },
    /// Recently probed within the cooldown window; suppressed duplicate `HEAD` probe.
    Cooldown,
    /// Server-side `HEAD` probe did not confirm `404`/`410` staleness (e.g. `200`/`500`/network).
    NotStale { status: Option<u16> },
    /// Confirmed origin `404`/`410` via `HEAD` and posted `/v1/invalidate` to owning pack(s).
    Invalidated { status: u16, notified_packs: usize },
}

#[derive(Clone, Debug, Default)]
struct FailureCluster {
    sessions: HashSet<String>,
    last_probed: Option<Instant>,
}

/// Validates client-reported playback failures before invalidating finder pack caches:
/// requires failures from `>= threshold` distinct sessions (default `2`) and performs a bounded
/// server-side `HEAD` check via `net_guard::Guard`, triggering `POST /v1/invalidate` ONLY on
/// confirmed origin `404` or `410`.
#[derive(Clone, Debug)]
pub struct ValidatedInvalidator {
    threshold: usize,
    cooldown: Duration,
    guard: Guard,
    pack_addresses: Vec<String>,
    token: String,
    allow_http_for_test: bool,
    clusters: Cache<String, FailureCluster>,
    source_owners: Cache<String, String>,
}

const INVALIDATOR_MAX_ENTRIES: u64 = 10_000;
const INVALIDATOR_WINDOW: Duration = Duration::from_secs(15 * 60);
const INVALIDATOR_COOLDOWN: Duration = Duration::from_secs(120);
const INVALIDATOR_HEAD_BYTES: usize = 64 * 1024;
const INVALIDATOR_HEAD_TIMEOUT: Duration = Duration::from_secs(5);
const INVALIDATOR_MAX_SESSIONS_PER_URL: usize = 16;

impl ValidatedInvalidator {
    /// Construct a [`ValidatedInvalidator`] with its own `net_guard::Guard` permitting only
    /// `pack_addresses` for internal `/v1/invalidate` calls and public HTTPS URLs for `HEAD`.
    ///
    /// # Errors
    /// Returns [`FinderError::Unavailable`] if the outbound guard cannot be built.
    pub fn new(pack_addresses: &[String], token: &str) -> Result<Self, FinderError> {
        let addresses: Vec<String> = pack_addresses
            .iter()
            .map(|a| a.trim_end_matches('/').to_owned())
            .filter(|a| !a.is_empty())
            .collect();
        let guard = Guard::new(
            Limits::provider(INVALIDATOR_HEAD_BYTES).within(INVALIDATOR_HEAD_TIMEOUT),
            &addresses,
        )
        .map_err(|_| FinderError::Unavailable)?;
        Ok(Self::with_guard(guard, addresses, token))
    }

    /// Construct a [`ValidatedInvalidator`] using an explicit [`Guard`].
    #[must_use]
    pub fn with_guard(guard: Guard, pack_addresses: Vec<String>, token: &str) -> Self {
        Self {
            threshold: 2,
            cooldown: INVALIDATOR_COOLDOWN,
            guard,
            pack_addresses,
            token: token.to_owned(),
            allow_http_for_test: false,
            clusters: Cache::builder()
                .max_capacity(INVALIDATOR_MAX_ENTRIES)
                .time_to_live(INVALIDATOR_WINDOW)
                .build(),
            source_owners: Cache::builder()
                .max_capacity(SOURCE_OWNERS_MAX)
                .time_to_live(SOURCE_OWNER_TTL)
                .build(),
        }
    }

    /// Override the required distinct-session threshold (clamped to `>= 1`).
    #[must_use]
    pub fn with_threshold(mut self, threshold: usize) -> Self {
        self.threshold = threshold.max(1);
        self
    }

    #[cfg(test)]
    fn with_allow_http_for_test(mut self) -> Self {
        self.allow_http_for_test = true;
        self
    }

    /// Remember which finder pack address returned `url` (keyed by canonical URL).
    pub fn record_source_owner(&self, url: &str, pack_address: &str) {
        let key = canonical_url_key(url);
        let addr = pack_address.trim_end_matches('/').to_owned();
        if !key.is_empty() && !addr.is_empty() {
            self.source_owners.insert(key, addr);
        }
    }

    fn allowed_probe_url(&self, url: &str) -> bool {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return false;
        }
        if self.allow_http_for_test && trimmed.starts_with("http://") {
            return true;
        }
        trimmed.starts_with("https://") && net_guard::public_address(trimmed)
    }

    /// Record one session failure for `candidate` and, if distinct-session threshold is met and
    /// a server-side `HEAD` check confirms HTTP `404` or `410`, post `/v1/invalidate` to the
    /// owning pack(s).
    pub async fn record_failure_and_maybe_invalidate(
        &self,
        candidate: InvalidCandidate,
    ) -> InvalidationDecision {
        if !self.allowed_probe_url(&candidate.url) {
            return InvalidationDecision::RejectedUrl;
        }
        let session = candidate.session_key.trim();
        if session.is_empty() {
            return InvalidationDecision::BelowThreshold {
                distinct_sessions: 0,
            };
        }
        let canon = canonical_url_key(&candidate.url);
        let mut cluster = self.clusters.get(&canon).unwrap_or_default();
        if cluster.sessions.len() < INVALIDATOR_MAX_SESSIONS_PER_URL {
            cluster.sessions.insert(session.to_owned());
        }
        let distinct_sessions = cluster.sessions.len();
        if distinct_sessions < self.threshold {
            self.clusters.insert(canon, cluster);
            return InvalidationDecision::BelowThreshold { distinct_sessions };
        }
        if cluster
            .last_probed
            .is_some_and(|at| at.elapsed() < self.cooldown)
        {
            self.clusters.insert(canon, cluster);
            return InvalidationDecision::Cooldown;
        }
        cluster.last_probed = Some(Instant::now());
        self.clusters.insert(canon.clone(), cluster);

        let limits = Limits::provider(INVALIDATOR_HEAD_BYTES).within(INVALIDATOR_HEAD_TIMEOUT);
        let fetched = match self
            .guard
            .fetch_with(&Ask::head(&candidate.url), limits)
            .await
        {
            Ok(res) => res,
            Err(_) => return InvalidationDecision::NotStale { status: None },
        };

        if !matches!(fetched.status, 404 | 410) {
            return InvalidationDecision::NotStale {
                status: Some(fetched.status),
            };
        }

        let targets: Vec<String> = candidate
            .owner_pack
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.source_owners.get(&canon))
            .map(|owner| vec![owner.trim_end_matches('/').to_owned()])
            .unwrap_or_else(|| self.pack_addresses.clone());

        let payload = serde_json::json!({
            "url": candidate.url,
            "title": candidate.title,
            "episode": candidate.episode,
        });
        let Ok(body) = serde_json::to_vec(&payload) else {
            return InvalidationDecision::Invalidated {
                status: fetched.status,
                notified_packs: 0,
            };
        };

        let mut notified = 0usize;
        for pack in targets {
            let ask =
                Ask::post_json(format!("{pack}/v1/invalidate"), body.clone()).bearer(&self.token);
            if let Ok(resp) = self.guard.fetch_with(&ask, limits).await
                && resp.ok()
            {
                notified += 1;
            }
        }

        InvalidationDecision::Invalidated {
            status: fetched.status,
            notified_packs: notified,
        }
    }
}

/// Finders over HTTP. Every address is asked at once, and one budget covers the whole fan-out.
///
/// Asking them in turn and taking the first that answered was a defect, not a shortcut: a finder
/// that answers two hundred with a real not found had the same effect as one that holds the title,
/// so the list's first entry decided every play and every other provider was never asked. Asking
/// in turn also spent the budget once per address, which the request deadline above cannot afford.
#[derive(Clone, Debug)]
pub struct HttpFinder {
    addresses: Arc<[String]>,
    token: String,
    guard: Guard,
    invalidator: Arc<ValidatedInvalidator>,
    open_films: Option<Arc<OpenFilms>>,
    hedge_window: Duration,
    pack_slots: Arc<Mutex<Vec<Option<Vec<String>>>>>,
}

impl HttpFinder {
    /// A client for these finders.
    ///
    /// # Errors
    /// The HTTP client could not be built.
    pub fn new(addresses: &[String], token: &str) -> Result<Self, FinderError> {
        let addresses: Vec<String> = addresses
            .iter()
            .map(|a| a.trim_end_matches('/').to_owned())
            .collect();
        // These addresses come from this install's own configuration, which is why they are the
        // hosts allowed to sit on a private address: an operator's finder packs listen on
        // loopback. Nothing a provider or a viewer names gets that.
        let guard = Guard::new(Limits::provider(ANSWER_BYTES).within(BACKSTOP), &addresses)
            .map_err(|_| FinderError::Unavailable)?;
        let invalidator = Arc::new(ValidatedInvalidator::new(&addresses, token)?);
        let slot_len = addresses.len();
        Ok(Self {
            addresses: addresses.into(),
            token: token.to_owned(),
            guard,
            invalidator,
            open_films: None,
            hedge_window: hedge_window_from_env(),
            pack_slots: Arc::new(Mutex::new(vec![None; slot_len])),
        })
    }

    /// Override the hedge window after the first verified playable source arrives.
    #[must_use]
    pub fn with_hedge_window(mut self, window: Duration) -> Self {
        self.hedge_window = window;
        self
    }

    /// Attach known provider names per configured pack address for deterministic scope skipping.
    #[must_use]
    pub fn with_pack_slots(self, slots: Vec<Vec<String>>) -> Self {
        let mut guard = self
            .pack_slots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (idx, list) in slots.into_iter().enumerate() {
            if idx < guard.len() && !list.is_empty() {
                guard[idx] = Some(list);
            }
        }
        drop(guard);
        self
    }

    fn pack_eligible(&self, pack: usize, request: &FindRequest) -> bool {
        let guard = self
            .pack_slots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .get(pack)
            .and_then(|s| s.as_deref())
            .is_none_or(|slots| pack_matches_scope(slots, request))
    }

    /// Add the immutable operator film list as a local source.
    #[must_use]
    pub fn with_open_films(mut self, films: OpenFilms) -> Self {
        self.open_films = Some(Arc::new(films));
        self
    }

    /// Access the validated staleness invalidator paired with this finder client.
    #[must_use]
    pub fn invalidator(&self) -> &Arc<ValidatedInvalidator> {
        &self.invalidator
    }

    /// Race initial `/v1/find` calls across eligible packs; once a verified playable source arrives,
    /// allow up to `self.hedge_window` for sibling fast packs and move any slower packs into a
    /// background collector so they finish cleanly and populate `more()` / warm caches.
    async fn race_find(
        &self,
        asks: Vec<(usize, Ask)>,
        budget: Duration,
        archival_request: bool,
    ) -> (Vec<(usize, FindAnswer)>, Option<Arc<BackgroundFanout>>) {
        let mut calling = tokio::task::JoinSet::new();
        for (address, ask) in asks {
            let guard = self.guard.clone();
            calling.spawn(async move { (address, guard.fetch(&ask).await) });
        }
        let started_at = tokio::time::Instant::now();
        let until = started_at + budget;
        let mut first_verified_at: Option<tokio::time::Instant> = None;
        let mut active_hedge = self.hedge_window;
        let mut saw_non_broadcaster_verified = false;
        let mut answers = Vec::new();
        while !calling.is_empty() {
            let deadline = first_verified_at.map_or(until, |at| (at + active_hedge).min(until));
            let Ok(Some(done)) = tokio::time::timeout_at(deadline, calling.join_next()).await
            else {
                break;
            };
            if let Ok((pack, Ok(found))) = done
                && found.ok()
                && let Some(answer) = decode_wire::<FindAnswer>(&found)
            {
                let has_verified = answer.sources.iter().any(is_verified_playable);
                if has_verified {
                    let has_non_broadcaster = answer
                        .sources
                        .iter()
                        .any(|s| is_verified_playable(s) && !is_broadcaster_group(&s.group));
                    let now = tokio::time::Instant::now();
                    if first_verified_at.is_none() {
                        first_verified_at = Some(now);
                        if archival_request && !has_non_broadcaster {
                            active_hedge = self.hedge_window.max(ARCHIVAL_BROADCASTER_HEDGE_WINDOW);
                        } else {
                            saw_non_broadcaster_verified = true;
                        }
                    } else if has_non_broadcaster && !saw_non_broadcaster_verified {
                        saw_non_broadcaster_verified = true;
                        // Once a non-broadcaster source arrives on an archival work, tighten the
                        // remaining hedge window to `self.hedge_window` from now (bounded by old).
                        let tightened = now + self.hedge_window;
                        if let Some(at) = first_verified_at {
                            let new_dur = tightened.saturating_duration_since(at);
                            active_hedge = active_hedge.min(new_dur);
                        }
                    }
                    if answer.outcome == FindOutcome::Found
                        && now.saturating_duration_since(started_at) < WARM_FAST_PATH_CUTOFF
                        && (!archival_request || has_non_broadcaster)
                        && let Some(at) = first_verified_at
                    {
                        let drain_until =
                            (now + self.hedge_window.min(WARM_SIBLING_DRAIN_WINDOW)).min(until);
                        active_hedge = active_hedge.min(drain_until.saturating_duration_since(at));
                    }
                }
                answers.push((pack, answer));
            }
        }
        if !calling.is_empty() && first_verified_at.is_some() {
            let bg = Arc::new(BackgroundFanout::default());
            let bg_task = Arc::clone(&bg);
            tokio::spawn(async move {
                while let Some(done) = calling.join_next().await {
                    if let Ok((pack, Ok(found))) = done
                        && found.ok()
                        && let Some(answer) = decode_wire::<FindAnswer>(&found)
                    {
                        bg_task.push(pack, answer);
                    }
                }
                bg_task.finish();
            });
            return (answers, Some(bg));
        }
        (answers, None)
    }

    /// Every call at once, and whatever came back inside the budget.
    ///
    /// The budget covers the fan-out rather than each call, so two slow finders cost what one
    /// does. Calls still running when it ends are dropped with the set.
    async fn all(
        &self,
        asks: Vec<(usize, Ask)>,
        budget: Duration,
        expires_on_404: bool,
    ) -> Vec<(usize, FindAnswer)> {
        let mut calling = tokio::task::JoinSet::new();
        for (address, ask) in asks {
            let guard = self.guard.clone();
            calling.spawn(async move { (address, guard.fetch(&ask).await) });
        }
        let until = tokio::time::Instant::now() + budget;
        let mut answers = Vec::new();
        while !calling.is_empty() {
            let Ok(Some(done)) = tokio::time::timeout_at(until, calling.join_next()).await else {
                break;
            };
            // On a follow-up, the pack uses 404 for a missing or expired job. Other errors
            // leave the continuation intact for the caller to retry.
            if let Ok((pack, Ok(found))) = done {
                if found.ok()
                    && let Some(answer) = decode_wire::<FindAnswer>(&found)
                {
                    answers.push((pack, answer));
                } else if expires_on_404 && found.status == 404 {
                    answers.push((pack, not_found()));
                }
            }
        }
        answers
    }

    /// Record source ownership and move only live pack jobs into the play session.
    fn finish(
        &self,
        pairs: Vec<(usize, FindAnswer)>,
        previous: &[PackJob],
        local: Option<Vec<FoundSource>>,
        background: Option<Arc<BackgroundFanout>>,
    ) -> Option<FinderReply> {
        for (pack, answer) in &pairs {
            for source in &answer.sources {
                self.invalidator
                    .record_source_owner(&source.url, &self.addresses[*pack]);
            }
        }
        merge_with_targets(
            Arc::clone(&self.addresses),
            pairs,
            previous,
            local,
            background,
        )
    }
}

/// A remote job is an opaque path segment. A returned value cannot add a path, query or fragment.
fn job_segment(job: &str) -> Option<String> {
    if job.is_empty() || job.len() > 256 || matches!(job, "." | "..") {
        return None;
    }
    let mut segment = String::with_capacity(job.len());
    for byte in job.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            segment.push(char::from(byte));
        } else {
            write!(segment, "%{byte:02X}").expect("writing to a string");
        }
    }
    Some(segment)
}

fn source_quality_tier(source: &FoundSource) -> u8 {
    match source.kind {
        AttemptKind::Hls => 5,
        AttemptKind::Dash => 4,
        AttemptKind::File => {
            let base = source
                .url
                .split(['?', '#'])
                .next()
                .unwrap_or(&source.url)
                .to_ascii_lowercase();
            let container = source.container.as_deref().map(str::to_ascii_lowercase);
            match container.as_deref() {
                Some("webm" | "ogg" | "ogv") => 1,
                _ if base.ends_with(".webm")
                    || base.ends_with(".ogv")
                    || base.ends_with(".ogg") =>
                {
                    1
                }
                _ => {
                    if source.height.unwrap_or(0) >= 720 {
                        3
                    } else {
                        2
                    }
                }
            }
        }
        _ => 0,
    }
}

fn source_richness(source: &FoundSource) -> (u8, u8, u32, u8, u8, u8) {
    (
        u8::from(source.verified),
        source_quality_tier(source),
        source.height.unwrap_or(0),
        u8::from(!source.audio.is_empty()),
        u8::from(source.container.is_some()),
        u8::from(!source.headers.is_empty()),
    )
}

/// Everything the finders said, as one answer plus remaining pack jobs,
/// or `None` when not one of them answered.
fn merge_with_targets(
    addresses: Arc<[String]>,
    pairs: Vec<(usize, FindAnswer)>,
    previous: &[PackJob],
    local: Option<Vec<FoundSource>>,
    background: Option<Arc<BackgroundFanout>>,
) -> Option<FinderReply> {
    let pending_background = background.as_ref().filter(|bg| !bg.is_finished()).cloned();
    if pairs.is_empty() && local.is_none() && background.is_none() {
        return None;
    }
    let mut sources: Vec<FoundSource> = Vec::new();
    let mut key_to_idx = HashMap::<_, usize>::new();
    // A pack that timed out on a follow-up still owns its existing job. An explicit answer
    // (including the pack's expired-job 404) may retire or replace it.
    let mut targets: Vec<_> = previous
        .iter()
        .filter(|target| !pairs.iter().any(|(pack, _)| *pack == target.pack))
        .cloned()
        .collect();
    let batches = local
        .into_iter()
        .map(|sources| (None, sources, None))
        .chain(
            pairs
                .into_iter()
                .map(|(pack, answer)| (Some(pack), answer.sources, answer.job)),
        );
    for (pack, batch, job) in batches {
        for source in batch {
            let key = (
                MediaRequestKey::new(&source.url, &source.headers),
                source.kind,
                source.key_system,
            );
            if let Some(&pos) = key_to_idx.get(&key) {
                if source_richness(&source) > source_richness(&sources[pos]) {
                    sources[pos] = source;
                }
            } else {
                key_to_idx.insert(key, sources.len());
                sources.push(source);
            }
        }
        if let (Some(pack), Some(segment)) = (pack, job.as_deref().and_then(job_segment)) {
            targets.push(PackJob { pack, segment });
        }
    }
    let job = (!targets.is_empty() || pending_background.is_some()).then(|| {
        FinderJob(Continuation::Packs {
            addresses,
            targets: targets.into(),
            background: pending_background,
        })
    });
    let outcome = match (job.is_some(), sources.is_empty()) {
        (false, true) => FindOutcome::NotFound,
        (false, false) => FindOutcome::Found,
        (true, true) => FindOutcome::Pending,
        (true, false) => FindOutcome::Partial,
    };
    Some(FinderReply {
        outcome,
        sources,
        job,
    })
}

#[cfg(test)]
fn merge(answers: Vec<FindAnswer>) -> Option<FinderReply> {
    merge_with_targets(
        Arc::from([]),
        answers.into_iter().enumerate().collect(),
        &[],
        None,
        None,
    )
}

#[async_trait]
impl Finder for HttpFinder {
    async fn find(&self, request: &FindRequest) -> Result<FinderReply, FinderError> {
        let budget = Duration::from_millis(u64::from(request.budget_ms));
        let local = self
            .open_films
            .as_ref()
            .filter(|films| !films.is_empty())
            .map(|films| films.resolve(request));
        if self.addresses.is_empty() {
            return self
                .finish(Vec::new(), &[], local, None)
                .ok_or(FinderError::Unavailable);
        }
        let body = request
            .encode_proto()
            .map_err(|_| FinderError::Unavailable)?;
        let asks: Vec<(usize, Ask)> = self
            .addresses
            .iter()
            .enumerate()
            .filter(|(pack, _)| self.pack_eligible(*pack, request))
            .map(|(pack, address)| {
                let ask = Ask::post_protobuf(format!("{address}/v1/find"), body.clone())
                    .accept(FINDER_ACCEPT)
                    .bearer(&self.token);
                (pack, ask)
            })
            .collect();
        if asks.is_empty() {
            let sources = local.unwrap_or_default();
            return Ok(FinderReply {
                outcome: if sources.is_empty() {
                    FindOutcome::NotFound
                } else {
                    FindOutcome::Found
                },
                sources,
                job: None,
            });
        }
        let archival_request = request.year.is_some_and(|y| y < 1995);
        let (answers, background) = self.race_find(asks, budget, archival_request).await;
        self.finish(answers, &[], local, background)
            .ok_or(FinderError::Unavailable)
    }

    async fn rest(&self, job: &FinderJob) -> Result<FinderReply, FinderError> {
        let Continuation::Packs {
            addresses,
            targets,
            background,
        } = &job.0
        else {
            return Err(FinderError::Unavailable);
        };
        if !Arc::ptr_eq(addresses, &self.addresses) {
            return Err(FinderError::Unavailable);
        }
        let mut combined = Vec::new();
        if let Some(bg) = background {
            let (ready, _) = bg.drain_ready();
            combined.extend(ready);
        }
        if !targets.is_empty() {
            let asks = targets
                .iter()
                .map(|target| {
                    let address = &self.addresses[target.pack];
                    let ask = Ask::get(format!("{address}/v1/find/{}", target.segment))
                        .accept(FINDER_ACCEPT)
                        .bearer(&self.token);
                    (target.pack, ask)
                })
                .collect();
            combined.extend(self.all(asks, REST_BUDGET, true).await);
            if let Some(bg) = background {
                let (ready, _) = bg.drain_ready();
                combined.extend(ready);
            }
        }
        self.finish(combined, targets, None, background.clone())
            .ok_or(FinderError::Unavailable)
    }

    fn download(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        url: &str,
    ) -> Option<&OpenFilmDownload> {
        self.open_films
            .as_ref()?
            .download(title, episode.is_some(), url)
    }

    fn saveable(&self, request: &FindRequest) -> Vec<Saveable> {
        let Some(films) = self.open_films.as_ref() else {
            return Vec::new();
        };
        films
            .resolve(request)
            .into_iter()
            .filter_map(|source| {
                let record =
                    films.download(request.title, request.episode.is_some(), &source.url)?;
                Some(Saveable {
                    url: source.url,
                    total_bytes: record.total_bytes,
                    sha256: record.sha256.clone(),
                    expires_at_ms: record.expires_at_ms,
                    verified: source.verified,
                })
            })
            .collect()
    }

    async fn report_invalid_attempt(
        &self,
        session_key: &str,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        url: &str,
    ) {
        // A static entry has no remote cache to invalidate. If a remote pack also
        // supplied the address, its recorded ownership still takes precedence.
        if self
            .open_films
            .as_ref()
            .is_some_and(|films| films.has_source(title, episode.is_some(), url))
            && self
                .invalidator
                .source_owners
                .get(&canonical_url_key(url))
                .is_none()
        {
            return;
        }
        let _ = self
            .invalidator
            .record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: session_key.to_owned(),
                url: url.to_owned(),
                title: Some(title),
                episode: episode.cloned(),
                owner_pack: None,
            })
            .await;
    }

    async fn health(&self) -> Vec<FinderStatus> {
        let mut calling = tokio::task::JoinSet::new();
        for (pack, address) in self.addresses.iter().enumerate() {
            let address = address.clone();
            let guard = self.guard.clone();
            calling.spawn(async move {
                let ask = Ask::get(format!("{address}/v1/health")).accept(FINDER_ACCEPT);
                let limits = Limits::provider(ANSWER_BYTES).within(HEALTH_BUDGET);
                let status = match guard.fetch_with(&ask, limits).await {
                    Ok(fetched) if fetched.ok() => match decode_wire::<FinderHealth>(&fetched) {
                        Some(parsed) => FinderStatus {
                            address,
                            build: Some(parsed.build),
                            state: parsed.state,
                            slots: parsed.slots,
                        },
                        None => FinderStatus {
                            address,
                            build: None,
                            state: ServiceState::Degraded,
                            slots: Vec::new(),
                        },
                    },
                    _ => FinderStatus {
                        address,
                        build: None,
                        state: ServiceState::Down,
                        slots: Vec::new(),
                    },
                };
                (pack, status)
            });
        }
        let mut out =
            Vec::with_capacity(self.addresses.len() + usize::from(self.open_films.is_some()));
        if let Some(films) = &self.open_films {
            out.push(FinderStatus {
                address: "open-films (local)".to_owned(),
                build: Some(env!("CARGO_PKG_VERSION").to_owned()),
                state: if films.is_empty() {
                    ServiceState::Degraded
                } else {
                    ServiceState::Ready
                },
                slots: Vec::new(),
            });
        }
        while let Some(done) = calling.join_next().await {
            if let Ok((pack, status)) = done {
                if !status.slots.is_empty() {
                    let providers: Vec<String> =
                        status.slots.iter().map(|s| s.name.clone()).collect();
                    let mut slots_guard = self
                        .pack_slots
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if pack < slots_guard.len() {
                        slots_guard[pack] = Some(providers);
                    }
                }
                out.push(status);
            }
        }
        out.sort_by(|a, b| a.address.cmp(&b.address));
        out
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// A finder over HTTP that answers this protobuf payload after this wait. Raw TCP, because what
    /// is proved here is which addresses were asked and when, not what any library does with them.
    async fn finder_at(body: Vec<u8>, after: Duration) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let body = body.clone();
                tokio::spawn(async move {
                    let mut ignored = [0u8; 4096];
                    let _ = stream.read(&mut ignored).await;
                    tokio::time::sleep(after).await;
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {PROTOBUF_MEDIA_TYPE}\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                    let _ = stream.flush().await;
                });
            }
        });
        address
    }

    /// A finder that answers this protobuf payload and writes down the first line of every request
    /// it is sent, so a test can prove which finders were asked and which were not.
    async fn finder_noting(
        status: &'static str,
        body: Vec<u8>,
    ) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let noting = std::sync::Arc::clone(&seen);
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let (body, noting) = (body.clone(), std::sync::Arc::clone(&noting));
                tokio::spawn(async move {
                    let mut head = [0u8; 4096];
                    let read = stream.read(&mut head).await.unwrap_or(0);
                    let line = String::from_utf8_lossy(&head[..read])
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    noting
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(line);
                    let reply_head = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: {PROTOBUF_MEDIA_TYPE}\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(reply_head.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                    let _ = stream.flush().await;
                });
            }
        });
        (address, seen)
    }

    fn asked(seen: &Mutex<Vec<String>>) -> Vec<String> {
        seen.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn pb<T: ProtoWire + serde::de::DeserializeOwned>(json: &str) -> Vec<u8> {
        let value: T = serde_json::from_str(json).expect("fixture json");
        value.encode_proto().expect("encode proto")
    }

    /// A handle names a job inside one pack, and the follow-up used to be sent to every pack
    /// configured: each one was handed another pack's handle with the service token, and the
    /// whole follow-up budget could be spent on packs that have no such job. One operator with
    /// one pack never saw it, which is why nothing caught it.
    #[tokio::test]
    async fn h78_a_job_handle_goes_only_to_the_finder_that_issued_it() {
        let holder =
            pb::<FindAnswer>(r#"{"outcome":"partial","sources":[],"job":"job-of-the-first"}"#);
        let (first, first_seen) = finder_noting("200 OK", holder).await;
        let (second, second_seen) = finder_noting("200 OK", pb::<FindAnswer>(&nothing())).await;
        let finder = HttpFinder::new(&[first.clone(), second.clone()], "token").expect("a finder");

        let found = finder.find(&ask(2000)).await.expect("an answer");
        let job = found.job.expect("job from the first pack");
        // Both were asked to search, which is what a search is.
        assert_eq!(asked(&first_seen).len(), 1);
        assert_eq!(asked(&second_seen).len(), 1);
        first_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        second_seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();

        finder.rest(&job).await.expect("the rest");
        assert_eq!(
            asked(&first_seen),
            vec![String::from("GET /v1/find/job-of-the-first HTTP/1.1")],
            "the finder that issued the handle was not the one asked"
        );
        assert!(
            asked(&second_seen).is_empty(),
            "another pack was handed this pack's job handle: {:?}",
            asked(&second_seen)
        );

        let opaque = FinderJob(Continuation::Opaque("job-nobody-issued".into()));
        assert!(finder.rest(&opaque).await.is_err());
        let other = HttpFinder::new(&[second, first], "token").expect("another finder");
        assert!(other.rest(&job).await.is_err());
        assert_eq!(asked(&first_seen).len(), 1);
        assert!(asked(&second_seen).is_empty());
    }

    fn nothing() -> String {
        String::from(r#"{"outcome":"not_found","sources":[]}"#)
    }

    fn holding(url: &str) -> String {
        format!(
            r#"{{"outcome":"found","sources":[{{"url":"{url}","kind":"hls",
            "group":"g","headers":{{}},"verified":false}}]}}"#
        )
    }

    fn ask(budget_ms: u32) -> FindRequest {
        serde_json::from_value(serde_json::json!({
            "title": "movie:7", "name": "A Film", "budget_ms": budget_ms,
        }))
        .expect("a request")
    }

    #[tokio::test]
    async fn s167_a_finder_that_answers_not_found_does_not_hide_the_one_holding_the_title() {
        // The order the launcher writes: the open film pack first, which answers for everything.
        let first = finder_at(pb::<FindAnswer>(&nothing()), Duration::ZERO).await;
        let second = finder_at(
            pb::<FindAnswer>(&holding("https://real.example/master.m3u8")),
            Duration::ZERO,
        )
        .await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        let found = finder.find(&ask(2000)).await.expect("an answer");
        assert_eq!(found.outcome, FindOutcome::Found);
        assert_eq!(found.sources.len(), 1);
        assert_eq!(found.sources[0].url, "https://real.example/master.m3u8");
    }

    fn open_films() -> OpenFilms {
        OpenFilms::from_json(r#"[
            {"title":"movie:7","url":"https://open.example/a.m3u8","kind":"hls","licence":"CC BY"},
            {"title":"tv:7","url":"https://open.example/b.m3u8","kind":"hls","licence":"CC BY","every_episode":true}
        ]"#).unwrap()
    }

    #[tokio::test]
    async fn local_catalogue_and_remote_pack_keep_their_sources_and_health() {
        let (remote, requests) = finder_noting(
            "200 OK",
            pb::<FindAnswer>(&holding("https://remote.example/other.m3u8")),
        )
        .await;
        let finder = HttpFinder::new(&[remote], "token")
            .unwrap()
            .with_open_films(open_films());
        let reply = finder.find(&ask(1000)).await.unwrap();
        assert_eq!(reply.outcome, FindOutcome::Found);
        assert_eq!(reply.sources.len(), 2);
        assert_eq!(reply.sources[0].url, "https://open.example/a.m3u8");
        assert!(!reply.sources[0].verified);
        assert_eq!(reply.sources[1].url, "https://remote.example/other.m3u8");
        assert_eq!(asked(&requests), ["POST /v1/find HTTP/1.1"]);

        let local = HttpFinder::new(&[], "")
            .unwrap()
            .with_open_films(open_films());
        let health = local.health().await;
        assert_eq!(health.len(), 1);
        assert_eq!(health[0].state, ServiceState::Ready);
        let mut request = ask(1000);
        request.title = TitleKey::new(contract::TitleKind::Tv, 7).unwrap();
        request.episode = Some(EpisodeRef {
            season: 1,
            episode: 2,
        });
        assert_eq!(
            local.find(&request).await.unwrap().sources[0].url,
            "https://open.example/b.m3u8"
        );
        request.title = TitleKey::new(contract::TitleKind::Movie, 7).unwrap();
        assert_eq!(
            local.find(&request).await.unwrap().outcome,
            FindOutcome::NotFound
        );
        let empty = HttpFinder::new(&[], "")
            .unwrap()
            .with_open_films(OpenFilms::default());
        assert!(empty.find(&request).await.is_err());
        assert_eq!(empty.health().await[0].state, ServiceState::Degraded);
    }

    #[tokio::test]
    #[ignore = "loopback transport replay"]
    async fn local_open_films_transport_replay() {
        const RUNS: usize = 64;
        let request = ask(1000);
        let films = open_films();
        let answer = FindAnswer {
            outcome: FindOutcome::Found,
            sources: films.resolve(&request),
            job: None,
        };
        let (endpoint, requests) = finder_noting("200 OK", answer.encode_proto().unwrap()).await;
        let remote = HttpFinder::new(&[endpoint], "token").unwrap();
        let local = HttpFinder::new(&[], "").unwrap().with_open_films(films);
        let start = Instant::now();
        for _ in 0..RUNS {
            assert_eq!(remote.find(&request).await.unwrap().sources, answer.sources);
        }
        let with_http = start.elapsed();
        let start = Instant::now();
        for _ in 0..RUNS {
            assert_eq!(local.find(&request).await.unwrap().sources, answer.sources);
        }
        println!(
            "queries={RUNS} loopback={with_http:?} in_process={:?} loopback_requests={}",
            start.elapsed(),
            asked(&requests).len()
        );
        assert_eq!(asked(&requests).len(), RUNS);
    }

    #[tokio::test]
    async fn s167_the_same_link_from_two_finders_counts_once() {
        let body = pb::<FindAnswer>(&holding("https://same.example/a.m3u8"));
        let first = finder_at(body.clone(), Duration::ZERO).await;
        let second = finder_at(body, Duration::ZERO).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        assert_eq!(
            finder
                .find(&ask(2000))
                .await
                .expect("an answer")
                .sources
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn s167_h78_one_budget_covers_the_whole_fan_out() {
        let slow = Duration::from_millis(300);
        let first = finder_at(pb::<FindAnswer>(&holding("https://a.example/1.m3u8")), slow).await;
        let second = finder_at(pb::<FindAnswer>(&holding("https://b.example/2.m3u8")), slow).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        let began = Instant::now();
        let found = finder.find(&ask(400)).await.expect("an answer");
        // Asked in turn, the second would start after the first finished and the budget would be
        // gone, so both sources here are what proves they were asked together.
        assert_eq!(found.sources.len(), 2, "both finders inside one budget");
        assert!(
            began.elapsed() < Duration::from_millis(400),
            "{:?}",
            began.elapsed()
        );
    }

    #[tokio::test]
    async fn s167_with_nothing_answering_the_play_fails_and_does_not_read_a_not_found() {
        let finder =
            HttpFinder::new(&[String::from("http://127.0.0.1:1")], "token").expect("a finder");
        assert!(matches!(
            finder.find(&ask(500)).await,
            Err(FinderError::Unavailable)
        ));
    }

    #[test]
    fn s167_an_answer_still_coming_keeps_its_job_and_merges_as_partial() {
        let pending = FindAnswer {
            outcome: FindOutcome::Pending,
            sources: Vec::new(),
            job: Some(String::from("j1")),
        };
        let found: FindAnswer =
            serde_json::from_str(&holding("https://a.example/1.m3u8")).expect("an answer");
        let merged = merge(vec![pending, found]).expect("merged");
        assert_eq!(merged.outcome, FindOutcome::Partial);
        assert!(merged.job.is_some());
        assert_eq!(merged.sources.len(), 1);
        assert!(merge(Vec::new()).is_none(), "nothing answered");
    }

    #[tokio::test]
    async fn health_probes_report_ready_degraded_and_down_finders() {
        let ready = finder_at(
            pb::<FinderHealth>(r#"{"build":"b-ready","state":"ready"}"#),
            Duration::ZERO,
        )
        .await;
        let dark = finder_at(
            pb::<FinderHealth>(r#"{"build":"b-dark","state":"degraded"}"#),
            Duration::ZERO,
        )
        .await;
        let dead = String::from("http://127.0.0.1:1");
        let finder =
            HttpFinder::new(&[ready.clone(), dark.clone(), dead.clone()], "token").expect("finder");
        let statuses = finder.health().await;
        assert_eq!(statuses.len(), 3);
        let by_addr: std::collections::BTreeMap<&str, &FinderStatus> = statuses
            .iter()
            .map(|status| (status.address.as_str(), status))
            .collect();
        assert_eq!(by_addr[ready.as_str()].state, ServiceState::Ready);
        assert_eq!(by_addr[ready.as_str()].build.as_deref(), Some("b-ready"));
        assert_eq!(by_addr[dark.as_str()].state, ServiceState::Degraded);
        assert_eq!(by_addr[dark.as_str()].build.as_deref(), Some("b-dark"));
        assert_eq!(by_addr[dead.as_str()].state, ServiceState::Down);
        assert_eq!(by_addr[dead.as_str()].build, None);
    }

    #[tokio::test]
    async fn multiple_partial_finders_keep_each_pack_job_in_the_continuation() {
        async fn scripted_finder(
            find_body: Vec<u8>,
            rest_body: Vec<u8>,
        ) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
            let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("a port");
            let address = format!("http://{}", listener.local_addr().expect("an address"));
            let noting = std::sync::Arc::clone(&seen);
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                while let Ok((mut stream, _)) = listener.accept().await {
                    let (find_body, rest_body, noting) = (
                        find_body.clone(),
                        rest_body.clone(),
                        std::sync::Arc::clone(&noting),
                    );
                    tokio::spawn(async move {
                        let mut head = [0u8; 4096];
                        let read = stream.read(&mut head).await.unwrap_or(0);
                        let line = String::from_utf8_lossy(&head[..read])
                            .lines()
                            .next()
                            .unwrap_or_default()
                            .to_owned();
                        noting
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push(line.clone());
                        let body = if line.starts_with("POST ") {
                            find_body
                        } else {
                            rest_body
                        };
                        let reply = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/x-protobuf\r\n\
                             Content-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.write_all(&body).await;
                        let _ = stream.flush().await;
                    });
                }
            });
            (address, seen)
        }

        let (first, first_seen) = scripted_finder(
            pb::<FindAnswer>(r#"{"outcome":"partial","sources":[{"url":"https://early.example/a.m3u8","kind":"hls","group":"ga","headers":{},"verified":true}],"job":"job-alpha"}"#),
            pb::<FindAnswer>(&holding("https://late-alpha.example/b.m3u8")),
        )
        .await;
        let (second, second_seen) = scripted_finder(
            pb::<FindAnswer>(r#"{"outcome":"pending","sources":[],"job":"job-beta"}"#),
            pb::<FindAnswer>(&holding("https://late-beta.example/c.m3u8")),
        )
        .await;
        let (third, third_seen) =
            scripted_finder(pb::<FindAnswer>(&nothing()), pb::<FindAnswer>(&nothing())).await;

        let finder = HttpFinder::new(&[first, second, third], "token").expect("a finder");
        let initial = finder.find(&ask(2000)).await.expect("initial");
        assert_eq!(initial.outcome, FindOutcome::Partial);
        let composite = initial.job.expect("two-pack continuation");
        let late = finder.rest(&composite).await.expect("late");
        assert_eq!(late.outcome, FindOutcome::Found);
        assert!(late.job.is_none());
        let urls: Vec<&str> = late.sources.iter().map(|s| s.url.as_str()).collect();
        assert!(
            urls.contains(&"https://late-alpha.example/b.m3u8"),
            "{urls:?}"
        );
        assert!(
            urls.contains(&"https://late-beta.example/c.m3u8"),
            "{urls:?}"
        );

        assert!(
            asked(&first_seen)
                .iter()
                .any(|line| line.starts_with("GET /v1/find/job-alpha ")),
            "{:?}",
            asked(&first_seen)
        );
        assert!(
            asked(&second_seen)
                .iter()
                .any(|line| line.starts_with("GET /v1/find/job-beta ")),
            "{:?}",
            asked(&second_seen)
        );
        // The third finder finished on POST and must not be polled on GET /more.
        assert_eq!(asked(&third_seen).len(), 1);
    }

    #[tokio::test]
    async fn equal_remote_handles_in_two_plays_do_not_alias() {
        let mut addresses = Vec::new();
        let mut seen = Vec::new();
        for pack in 0..8 {
            let (address, requests) = finder_noting(
                "200 OK",
                pb::<FindAnswer>(&holding(&format!("https://pack{pack}.example/a.m3u8"))),
            )
            .await;
            addresses.push(address);
            seen.push(requests);
        }
        let finder = HttpFinder::new(&addresses, "token").unwrap();
        let pending = || FindAnswer {
            outcome: FindOutcome::Pending,
            sources: Vec::new(),
            job: Some("same-id".into()),
        };
        let first = finder
            .finish(vec![(1, pending())], &[], None, None)
            .unwrap()
            .job
            .unwrap();
        let second = finder
            .finish(vec![(6, pending())], &[], None, None)
            .unwrap()
            .job
            .unwrap();
        let (first, second) = tokio::join!(finder.rest(&first), finder.rest(&second));
        assert_eq!(
            first.unwrap().sources[0].url,
            "https://pack1.example/a.m3u8"
        );
        assert_eq!(
            second.unwrap().sources[0].url,
            "https://pack6.example/a.m3u8"
        );
        for (pack, requests) in seen.iter().enumerate() {
            if matches!(pack, 1 | 6) {
                assert_eq!(asked(requests), ["GET /v1/find/same-id HTTP/1.1"]);
            } else {
                assert!(asked(requests).is_empty());
            }
        }
    }

    #[test]
    fn omitted_rest_target_survives_and_completed_target_is_retired() {
        let addresses: Arc<[String]> = Arc::from(["first".into(), "second".into()]);
        let previous = [
            PackJob {
                pack: 0,
                segment: "done".into(),
            },
            PackJob {
                pack: 1,
                segment: "waiting".into(),
            },
        ];
        let first = merge_with_targets(
            addresses.clone(),
            vec![(0, not_found())],
            &previous,
            None,
            None,
        )
        .unwrap();
        assert_eq!(first.outcome, FindOutcome::Pending);
        let FinderJob(Continuation::Packs { targets, .. }) = first.job.unwrap() else {
            panic!("expected pack continuation");
        };
        assert_eq!(targets.len(), 1);
        assert_eq!(
            (targets[0].pack, targets[0].segment.as_str()),
            (1, "waiting")
        );
        assert!(merge_with_targets(addresses.clone(), Vec::new(), &targets, None, None).is_none());
        let end =
            merge_with_targets(addresses, vec![(1, not_found())], &targets, None, None).unwrap();
        assert_eq!(end.outcome, FindOutcome::NotFound);
        assert!(end.job.is_none());
    }

    #[test]
    fn job_handles_are_bounded_single_segments() {
        assert_eq!(
            job_segment("job/東京?episode#%").as_deref(),
            Some("job%2F%E6%9D%B1%E4%BA%AC%3Fepisode%23%25")
        );
        for invalid in ["", ".", "..", &"x".repeat(257)] {
            assert!(job_segment(invalid).is_none());
        }
    }

    #[tokio::test]
    async fn expired_pack_job_finishes_without_polling_unrelated_packs() {
        let (expired, seen_expired) = finder_noting("404 Not Found", Vec::new()).await;
        let (unrelated, seen_unrelated) =
            finder_noting("200 OK", pb::<FindAnswer>(&nothing())).await;
        let finder = HttpFinder::new(&[expired, unrelated], "token").unwrap();
        let pending = FindAnswer {
            outcome: FindOutcome::Pending,
            sources: Vec::new(),
            job: Some("expired".into()),
        };
        let job = finder
            .finish(vec![(0, pending)], &[], None, None)
            .unwrap()
            .job
            .unwrap();
        let result = finder.rest(&job).await.unwrap();
        assert_eq!(result.outcome, FindOutcome::NotFound);
        assert!(result.job.is_none());
        assert_eq!(asked(&seen_expired), ["GET /v1/find/expired HTTP/1.1"]);
        assert!(asked(&seen_unrelated).is_empty());
    }

    #[test]
    fn pack_merge_keeps_distinct_headers_and_repeated_parameter_order() {
        let samples = [
            ("https://cdn.example/v?quality=high&quality=low", "online"),
            ("https://cdn.example/v?quality=low&quality=high", "online"),
            ("https://cdn.example/v?quality=high&quality=low", "other"),
            (
                "https://cdn.example/v?quality=high&quality=low&utm_medium=web",
                "online",
            ),
        ];
        let mut candidates = Vec::new();
        for (url, context) in samples {
            candidates.push(FoundSource {
                url: url.to_owned(),
                kind: AttemptKind::File,
                group: "pack".to_owned(),
                headers: std::collections::BTreeMap::from([(
                    "X-Media-Context".to_owned(),
                    context.to_owned(),
                )]),
                verified: true,
                container: None,
                height: None,
                audio: Vec::new(),
                key_system: None,
                ttl_s: None,
                cache_scope: None,
            });
        }
        let merged = merge(vec![FindAnswer {
            outcome: FindOutcome::Found,
            sources: candidates,
            job: None,
        }])
        .unwrap();
        assert_eq!(merged.sources.len(), 3);
    }

    #[test]
    fn canonical_dedup_normalizes_ports_tracking_params_and_keeps_richer_source() {
        let low = FoundSource {
            url: String::from("https://CDN.EXAMPLE:443/v.mp4?utm_source=feed&a=1"),
            kind: AttemptKind::File,
            group: String::from("pack-a"),
            headers: std::collections::BTreeMap::new(),
            verified: false,
            container: Some(String::from("mp4")),
            height: Some(480),
            audio: Vec::new(),
            key_system: None,
            ttl_s: None,
            cache_scope: None,
        };
        let high = FoundSource {
            url: String::from("https://cdn.example/v.mp4?a=1&fbclid=xyz"),
            kind: AttemptKind::File,
            group: String::from("pack-b"),
            headers: std::collections::BTreeMap::new(),
            verified: true,
            container: Some(String::from("mp4")),
            height: Some(1080),
            audio: vec![String::from("en")],
            key_system: None,
            ttl_s: None,
            cache_scope: None,
        };
        let other = FoundSource {
            url: String::from("https://other.example/stream.m3u8"),
            kind: AttemptKind::Hls,
            group: String::from("pack-b"),
            headers: std::collections::BTreeMap::new(),
            verified: true,
            container: Some(String::from("hls")),
            height: None,
            audio: Vec::new(),
            key_system: None,
            ttl_s: None,
            cache_scope: None,
        };

        let merged = merge(vec![
            FindAnswer {
                outcome: FindOutcome::Found,
                sources: vec![low],
                job: None,
            },
            FindAnswer {
                outcome: FindOutcome::Found,
                sources: vec![high, other],
                job: None,
            },
        ])
        .expect("merged");

        assert_eq!(merged.sources.len(), 2);
        assert_eq!(merged.sources[0].height, Some(1080));
        assert!(merged.sources[0].verified);
        assert_eq!(merged.sources[1].url, "https://other.example/stream.m3u8");
    }

    #[tokio::test]
    async fn validated_invalidator_enforces_threshold_and_head_404_or_410_only() {
        use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

        let head_status = Arc::new(AtomicU16::new(200));
        let head_hits = Arc::new(AtomicUsize::new(0));
        let inv_hits = Arc::new(AtomicUsize::new(0));
        let last_inv_body = Arc::new(Mutex::new(String::new()));

        let hs = Arc::clone(&head_status);
        let hh = Arc::clone(&head_hits);
        let ih = Arc::clone(&inv_hits);
        let lib = Arc::clone(&last_inv_body);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = format!("http://{}", listener.local_addr().expect("addr"));
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                let hs = Arc::clone(&hs);
                let hh = Arc::clone(&hh);
                let ih = Arc::clone(&ih);
                let lib = Arc::clone(&lib);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let first_line = req.lines().next().unwrap_or("");
                    let reply = if first_line.starts_with("HEAD ") {
                        hh.fetch_add(1, Ordering::SeqCst);
                        let code = hs.load(Ordering::SeqCst);
                        format!(
                            "HTTP/1.1 {code} Status\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                    } else if first_line.starts_with("POST /v1/invalidate ") {
                        ih.fetch_add(1, Ordering::SeqCst);
                        if let Some((_, body)) = req.split_once("\r\n\r\n") {
                            *lib.lock().unwrap() = body.to_owned();
                        }
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                            .to_owned()
                    } else {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_owned()
                    };
                    let _ = stream.write_all(reply.as_bytes()).await;
                });
            }
        });

        let guard = Guard::new(
            Limits::provider(64 * 1024).within(Duration::from_secs(5)),
            std::slice::from_ref(&addr),
        )
        .expect("guard");

        // Private IP / non-HTTPS must be rejected by default without allow_http_for_test.
        let strict = ValidatedInvalidator::with_guard(guard.clone(), vec![addr.clone()], "tok");
        assert_eq!(
            strict
                .record_failure_and_maybe_invalidate(InvalidCandidate {
                    session_key: String::from("s1"),
                    url: String::from("http://127.0.0.1/x.mp4"),
                    title: None,
                    episode: None,
                    owner_pack: None,
                })
                .await,
            InvalidationDecision::RejectedUrl
        );

        let inv = ValidatedInvalidator::with_guard(guard, vec![addr.clone()], "tok")
            .with_allow_http_for_test()
            .with_threshold(2);

        let stream_500 = format!("{addr}/media/transient.mp4");
        assert_eq!(
            inv.record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("sess-1"),
                url: stream_500.clone(),
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await,
            InvalidationDecision::BelowThreshold {
                distinct_sessions: 1
            }
        );
        // Same session repeated must NOT reach threshold=2.
        assert_eq!(
            inv.record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("sess-1"),
                url: stream_500.clone(),
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await,
            InvalidationDecision::BelowThreshold {
                distinct_sessions: 1
            }
        );
        assert_eq!(head_hits.load(Ordering::SeqCst), 0);

        // Second distinct session triggers HEAD, but 500 must NOT invalidate.
        head_status.store(500, Ordering::SeqCst);
        assert_eq!(
            inv.record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("sess-2"),
                url: stream_500,
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await,
            InvalidationDecision::NotStale { status: Some(500) }
        );
        assert_eq!(head_hits.load(Ordering::SeqCst), 1);
        assert_eq!(inv_hits.load(Ordering::SeqCst), 0);

        // Confirmed 404 from 2 distinct sessions triggers POST /v1/invalidate.
        let stream_404 = format!("{addr}/media/gone.mp4");
        inv.record_source_owner(&stream_404, &addr);
        head_status.store(404, Ordering::SeqCst);
        let _ = inv
            .record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("sess-1"),
                url: stream_404.clone(),
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await;
        let res = inv
            .record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("sess-2"),
                url: stream_404.clone(),
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await;
        assert_eq!(
            res,
            InvalidationDecision::Invalidated {
                status: 404,
                notified_packs: 1
            }
        );
        assert_eq!(inv_hits.load(Ordering::SeqCst), 1);
        assert!(last_inv_body.lock().unwrap().contains("gone.mp4"));

        // Confirmed 410 also invalidates.
        let stream_410 = format!("{addr}/media/removed.mp4");
        head_status.store(410, Ordering::SeqCst);
        let _ = inv
            .record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("s1"),
                url: stream_410.clone(),
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await;
        let res410 = inv
            .record_failure_and_maybe_invalidate(InvalidCandidate {
                session_key: String::from("s2"),
                url: stream_410,
                title: None,
                episode: None,
                owner_pack: None,
            })
            .await;
        assert_eq!(
            res410,
            InvalidationDecision::Invalidated {
                status: 410,
                notified_packs: 1
            }
        );
        assert_eq!(inv_hits.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn hedged_early_return_returns_fast_verified_pack_and_keeps_slow_pack_for_more() {
        let fast_body = r#"{"outcome":"found","sources":[{"url":"https://fast.example/film.mp4","kind":"file","group":"internet-archive","headers":{},"verified":true}]}"#;
        let slow_body = r#"{"outcome":"found","sources":[{"url":"https://slow.example/alt.m3u8","kind":"hls","group":"nrk","headers":{},"verified":true}]}"#;
        let fast = finder_at(pb::<FindAnswer>(fast_body), Duration::from_millis(10)).await;
        let slow = finder_at(pb::<FindAnswer>(slow_body), Duration::from_millis(400)).await;

        let finder = HttpFinder::new(&[fast, slow], "token")
            .unwrap()
            .with_hedge_window(Duration::from_millis(100));

        let began = Instant::now();
        let reply = finder.find(&ask(3000)).await.expect("fast reply");
        let elapsed = began.elapsed();

        assert_eq!(reply.outcome, FindOutcome::Partial);
        assert_eq!(reply.sources.len(), 1);
        assert_eq!(reply.sources[0].url, "https://fast.example/film.mp4");
        assert!(elapsed < Duration::from_millis(300), "elapsed={elapsed:?}");

        let job = reply.job.expect("background continuation");
        tokio::time::sleep(Duration::from_millis(450)).await;
        let late = finder.rest(&job).await.expect("late reply");
        assert_eq!(late.outcome, FindOutcome::Found);
        assert!(late.job.is_none());
        assert_eq!(late.sources.len(), 1);
        assert_eq!(late.sources[0].url, "https://slow.example/alt.m3u8");
    }

    #[tokio::test]
    async fn scope_predicate_skips_disjoint_packs_without_dropping_valid_matches() {
        let (ep_incompatible, ep_incompat_seen) =
            finder_noting("200 OK", pb::<FindAnswer>(&nothing())).await;
        let (live_only, live_seen) = finder_noting("200 OK", pb::<FindAnswer>(&nothing())).await;
        let (valid, valid_seen) = finder_noting(
            "200 OK",
            pb::<FindAnswer>(
                r#"{"outcome":"found","sources":[{"url":"https://valid.example/ep.mp4","kind":"file","group":"internet-archive","headers":{},"verified":true}]}"#,
            ),
        )
        .await;

        let finder = HttpFinder::new(&[ep_incompatible, live_only, valid], "token")
            .unwrap()
            .with_pack_slots(vec![
                vec!["cern-cds".into(), "mediaccc".into(), "tib-av".into()],
                vec!["iptv-org".into(), "radio-browser".into()],
                vec!["internet-archive".into(), "peertube".into()],
            ]);

        let mut req = ask(1000);
        req.title = TitleKey::new(contract::TitleKind::Tv, 7).unwrap();
        req.episode = Some(EpisodeRef {
            season: 1,
            episode: 2,
        });
        req.year = Some(1962);

        let reply = finder.find(&req).await.expect("reply");
        assert_eq!(reply.outcome, FindOutcome::Found);
        assert_eq!(reply.sources.len(), 1);
        assert_eq!(reply.sources[0].url, "https://valid.example/ep.mp4");
        assert!(asked(&ep_incompat_seen).is_empty());
        assert!(asked(&live_seen).is_empty());
        assert_eq!(asked(&valid_seen).len(), 1);
    }

    #[tokio::test]
    async fn archival_request_waits_past_broadcaster_only_clip_for_archive_pack() {
        let broadcaster_body = r#"{"outcome":"found","sources":[{"url":"https://srf.example/clip.m3u8","kind":"hls","group":"mediathekviewweb:br","headers":{},"verified":true}]}"#;
        let archive_body = r#"{"outcome":"found","sources":[{"url":"https://archive.example/film.mp4","kind":"file","group":"internet-archive","headers":{},"verified":true}]}"#;
        let broadcaster = finder_at(
            pb::<FindAnswer>(broadcaster_body),
            Duration::from_millis(10),
        )
        .await;
        let archive = finder_at(pb::<FindAnswer>(archive_body), Duration::from_millis(250)).await;

        let finder = HttpFinder::new(&[broadcaster, archive], "token")
            .unwrap()
            .with_hedge_window(Duration::from_millis(50));

        let mut req = ask(3000);
        req.year = Some(1969);
        let reply = finder.find(&req).await.expect("reply");
        let urls: Vec<&str> = reply.sources.iter().map(|s| s.url.as_str()).collect();
        assert!(
            urls.contains(&"https://archive.example/film.mp4"),
            "{urls:?}"
        );
        assert!(urls.contains(&"https://srf.example/clip.m3u8"), "{urls:?}");
    }

    #[tokio::test]
    async fn fast_warm_found_returns_without_waiting_full_hedge_window() {
        let fast_body = r#"{"outcome":"found","sources":[{"url":"https://fast.example/warm.mp4","kind":"file","group":"internet-archive","headers":{},"verified":true}]}"#;
        let fast = finder_at(pb::<FindAnswer>(fast_body), Duration::from_millis(2)).await;
        let slow_not_found =
            finder_at(pb::<FindAnswer>(&nothing()), Duration::from_millis(500)).await;

        let finder = HttpFinder::new(&[fast, slow_not_found], "token")
            .unwrap()
            .with_hedge_window(Duration::from_millis(200));

        let began = Instant::now();
        let reply = finder.find(&ask(3000)).await.expect("warm fast reply");
        let elapsed = began.elapsed();

        assert_eq!(reply.outcome, FindOutcome::Partial);
        assert_eq!(reply.sources.len(), 1);
        assert_eq!(reply.sources[0].url, "https://fast.example/warm.mp4");
        assert!(
            elapsed < Duration::from_millis(50),
            "expected warm fast-path < 50ms, got {elapsed:?}"
        );

        let job = reply.job.expect("background continuation");
        tokio::time::sleep(Duration::from_millis(550)).await;
        let late = finder.rest(&job).await.expect("late empty reply");
        assert_eq!(late.outcome, FindOutcome::NotFound);
        assert!(late.sources.is_empty());
        assert!(late.job.is_none());
    }

    #[tokio::test]
    async fn fast_warm_found_drains_fast_sibling_before_returning() {
        let fast_a_body = r#"{"outcome":"found","sources":[{"url":"https://a.example/stream.m3u8","kind":"hls","group":"ga","headers":{},"verified":true}]}"#;
        let fast_b_body = r#"{"outcome":"found","sources":[{"url":"https://b.example/video.mp4","kind":"file","group":"gb","headers":{},"verified":true}]}"#;
        let fast_a = finder_at(pb::<FindAnswer>(fast_a_body), Duration::from_millis(1)).await;
        let fast_b = finder_at(pb::<FindAnswer>(fast_b_body), Duration::from_millis(4)).await;
        let slow_not_found =
            finder_at(pb::<FindAnswer>(&nothing()), Duration::from_millis(500)).await;

        let finder = HttpFinder::new(&[fast_a, fast_b, slow_not_found], "token")
            .unwrap()
            .with_hedge_window(Duration::from_millis(200));

        let began = Instant::now();
        let reply = finder.find(&ask(3000)).await.expect("warm fast reply");
        let elapsed = began.elapsed();

        let urls: Vec<&str> = reply.sources.iter().map(|s| s.url.as_str()).collect();
        assert!(urls.contains(&"https://a.example/stream.m3u8"), "{urls:?}");
        assert!(urls.contains(&"https://b.example/video.mp4"), "{urls:?}");
        assert!(
            elapsed < Duration::from_millis(50),
            "expected warm sibling drain < 50ms, got {elapsed:?}"
        );
    }

    #[tokio::test]
    async fn http_finder_speaks_protobuf_end_to_end() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let address = format!("http://{}", listener.local_addr().expect("addr"));
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let raw = &buf[..n];
                    let header_end = raw
                        .windows(4)
                        .position(|w| w == b"\r\n\r\n")
                        .map_or(n, |p| p + 4);
                    let head = String::from_utf8_lossy(&raw[..header_end]);
                    let body = &raw[header_end..];
                    let payload = if head.starts_with("GET /v1/health") {
                        assert!(
                            head.to_ascii_lowercase().contains(PROTOBUF_MEDIA_TYPE),
                            "health probe should advertise protobuf in Accept: {head}"
                        );
                        FinderHealth {
                            build: String::from("proto-finder"),
                            state: ServiceState::Ready,
                            slots: Vec::new(),
                        }
                        .encode_proto()
                        .expect("encode health")
                    } else {
                        assert!(
                            head.to_ascii_lowercase().contains(PROTOBUF_MEDIA_TYPE),
                            "find call should send protobuf Content-Type: {head}"
                        );
                        let req = FindRequest::decode_proto(body).expect("decode FindRequest");
                        assert_eq!(req.name, "A Film");
                        let answer: FindAnswer =
                            serde_json::from_str(&holding("https://proto.example/stream.m3u8"))
                                .expect("answer");
                        answer.encode_proto().expect("encode FindAnswer")
                    };
                    let head_out = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {PROTOBUF_MEDIA_TYPE}\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    );
                    let _ = stream.write_all(head_out.as_bytes()).await;
                    let _ = stream.write_all(&payload).await;
                    let _ = stream.flush().await;
                });
            }
        });

        let finder = HttpFinder::new(std::slice::from_ref(&address), "token").expect("finder");
        let found = finder.find(&ask(1_000)).await.expect("protobuf FindAnswer");
        assert_eq!(found.outcome, FindOutcome::Found);
        assert_eq!(found.sources[0].url, "https://proto.example/stream.m3u8");

        let statuses = finder.health().await;
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].build.as_deref(), Some("proto-finder"));
        assert_eq!(statuses[0].state, ServiceState::Ready);
    }
}
