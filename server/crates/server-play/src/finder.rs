//! The finder, reached over a private route with a service token. Tests use a scripted one.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use contract::finder::{
    FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource, SlotHealth,
};
use contract::hello::ServiceState;
use contract::play::AttemptKind;
use contract::{EpisodeRef, TitleKey};
use moka::sync::Cache;
use net_guard::{Ask, Guard, Limits};
use thiserror::Error;
use uuid::Uuid;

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

/// What play needs from a finder.
#[async_trait]
pub trait Finder: Send + Sync {
    /// Look for sources within the budget in the request.
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError>;
    /// The rest of a partial answer.
    async fn rest(&self, job: &str) -> Result<FindAnswer, FinderError>;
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
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError> {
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
        })
    }

    async fn rest(&self, _: &str) -> Result<FindAnswer, FinderError> {
        self.up()?;
        let mut answers = self
            .rest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(if answers.is_empty() {
            not_found()
        } else {
            answers.remove(0)
        })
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

/// Job handles remembered, and for how long. A handle is followed up only while the play session
/// holding it lives, so these are that cache's own numbers (`gate.rs`: six hours, a hundred
/// thousand plays), and a handle is written here at the moment its session is written there.
/// A follow-up that superseded an earlier handle leaves the earlier one behind, so under enough
/// churn a live handle can still be dropped by capacity; then the follow-up falls back to asking
/// every finder, which is what every handle used to get, and never to answering nothing.
const JOBS_MAX: u64 = 100_000;
const JOB_TTL: Duration = Duration::from_secs(6 * 3600);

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
    /// Confirmed upstream `404`/`410` via `HEAD` and posted `/v1/invalidate` to owning pack(s).
    Invalidated {
        status: u16,
        notified_packs: usize,
    },
}

#[derive(Clone, Debug, Default)]
struct FailureCluster {
    sessions: HashSet<String>,
    last_probed: Option<Instant>,
}

/// Validates client-reported playback failures before invalidating finder pack caches:
/// requires failures from `>= threshold` distinct sessions (default `2`) and performs a bounded
/// server-side `HEAD` check via `net_guard::Guard`, triggering `POST /v1/invalidate` ONLY on
/// confirmed upstream `404` or `410`.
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
                .max_capacity(JOBS_MAX)
                .time_to_live(JOB_TTL)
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
        let fetched = match self.guard.fetch_with(&Ask::head(&candidate.url), limits).await {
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
            let ask = Ask::post_json(format!("{pack}/v1/invalidate"), body.clone())
                .bearer(&self.token);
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
    addresses: Vec<String>,
    token: String,
    guard: Guard,
    invalidator: Arc<ValidatedInvalidator>,
    /// Maps each issued job handle to the `(finder_address, remote_job)` pair(s) that still have
    /// work in flight. Single-finder handles stay unchanged; multi-finder partial/pending searches
    /// mint a composite handle (`c:<hex>`) so `POST /v1/play/{id}/more` fans out to every partial
    /// finder rather than silently discarding all handles after the first.
    issued: Cache<String, Vec<(String, String)>>,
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
        Ok(Self {
            addresses,
            token: token.to_owned(),
            guard,
            invalidator,
            issued: Cache::builder()
                .max_capacity(JOBS_MAX)
                .time_to_live(JOB_TTL)
                .build(),
        })
    }

    /// Access the validated staleness invalidator paired with this finder client.
    #[must_use]
    pub fn invalidator(&self) -> &Arc<ValidatedInvalidator> {
        &self.invalidator
    }

    /// Every call at once, and whatever came back inside the budget.
    ///
    /// The budget covers the fan-out rather than each call, so two slow finders cost what one
    /// does. Calls still running when it ends are dropped with the set.
    async fn all(&self, asks: Vec<(String, Ask)>, budget: Duration) -> Vec<(String, FindAnswer)> {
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
            // A finder that answered with an error, or with something that is not an answer, said
            // nothing. A two hundred that says not found did say something, and merges in below.
            if let Ok((address, Ok(found))) = done
                && found.ok()
                && let Ok(answer) = serde_json::from_slice::<FindAnswer>(&found.bytes)
            {
                answers.push((address, answer));
            }
        }
        answers
    }

    /// Remember the finder target(s) and source pack owners behind a merged answer.
    fn finish(&self, pairs: Vec<(String, FindAnswer)>) -> Option<FindAnswer> {
        for (address, answer) in &pairs {
            for source in &answer.sources {
                self.invalidator.record_source_owner(&source.url, address);
            }
        }
        let (merged, targets) = merge_with_targets(pairs)?;
        if let Some(handle) = &merged.job
            && !targets.is_empty()
        {
            self.issued.insert(handle.clone(), targets);
        }
        Some(merged)
    }

    /// The `(address, remote_job)` targets a follow-up call goes to.
    fn targets_for(&self, job: &str) -> Vec<(String, String)> {
        match self.issued.get(job) {
            Some(targets) if !targets.is_empty() => targets,
            _ => self
                .addresses
                .iter()
                .map(|address| (address.clone(), job.to_owned()))
                .collect(),
        }
    }
}

fn is_tracking_param(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("utm_")
        || matches!(
            lower.as_str(),
            "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "ref_src"
        )
}

/// Canonical deduplication key for a source URL (scheme/host lowercased, default `:443`/`:80`
/// ports and `#fragment` stripped, tracking query params removed, remaining query sorted).
/// Never mutates the returned playback URL.
#[must_use]
pub fn canonical_url_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let (base, query) = match without_frag.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (without_frag, None),
    };

    let canonical_base = if let Some((scheme, rest)) = base.split_once("://") {
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };
        let authority_lower = authority.to_ascii_lowercase();
        let stripped_authority = if scheme == "https" {
            authority_lower
                .strip_suffix(":443")
                .unwrap_or(&authority_lower)
        } else if scheme == "http" {
            authority_lower
                .strip_suffix(":80")
                .unwrap_or(&authority_lower)
        } else {
            &authority_lower
        };
        format!("{scheme}://{stripped_authority}{path}")
    } else {
        base.to_owned()
    };

    let Some(query) = query else {
        return canonical_base;
    };
    let mut pairs: Vec<(&str, &str)> = query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| part.split_once('=').unwrap_or((part, "")))
        .filter(|(name, _)| !is_tracking_param(name))
        .collect();
    if pairs.is_empty() {
        return canonical_base;
    }
    pairs.sort_unstable();
    let joined: Vec<String> = pairs
        .into_iter()
        .map(|(k, v)| {
            if v.is_empty() {
                k.to_owned()
            } else {
                format!("{k}={v}")
            }
        })
        .collect();
    format!("{canonical_base}?{}", joined.join("&"))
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
                _ if base.ends_with(".webm") || base.ends_with(".ogv") || base.ends_with(".ogg") => 1,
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

/// Everything the finders said, as one answer plus all remaining `(address, remote_job)` targets,
/// or `None` when not one of them answered.
fn merge_with_targets(
    pairs: Vec<(String, FindAnswer)>,
) -> Option<(FindAnswer, Vec<(String, String)>)> {
    if pairs.is_empty() {
        return None;
    }
    let mut sources: Vec<FoundSource> = Vec::new();
    let mut key_to_idx: HashMap<String, usize> = HashMap::new();
    let mut targets: Vec<(String, String)> = Vec::new();
    for (address, answer) in pairs {
        for source in answer.sources {
            let key = canonical_url_key(&source.url);
            if let Some(&pos) = key_to_idx.get(&key) {
                if source_richness(&source) > source_richness(&sources[pos]) {
                    sources[pos] = source;
                }
            } else {
                key_to_idx.insert(key, sources.len());
                sources.push(source);
            }
        }
        if let Some(remote_job) = answer.job {
            targets.push((address, remote_job));
        }
    }
    let job = match targets.len() {
        0 => None,
        1 => Some(targets[0].1.clone()),
        _ => Some(format!("c:{}", Uuid::new_v4().simple())),
    };
    let outcome = match (job.is_some(), sources.is_empty()) {
        (false, true) => FindOutcome::NotFound,
        (false, false) => FindOutcome::Found,
        (true, true) => FindOutcome::Pending,
        (true, false) => FindOutcome::Partial,
    };
    Some((
        FindAnswer {
            outcome,
            sources,
            job,
        },
        targets,
    ))
}

#[cfg(test)]
fn merge(answers: Vec<FindAnswer>) -> Option<FindAnswer> {
    let pairs = answers
        .into_iter()
        .enumerate()
        .map(|(i, a)| (format!("http://finder-{i}.invalid"), a))
        .collect();
    merge_with_targets(pairs).map(|(answer, _)| answer)
}

#[async_trait]
impl Finder for HttpFinder {
    async fn find(&self, request: &FindRequest) -> Result<FindAnswer, FinderError> {
        let budget = Duration::from_millis(u64::from(request.budget_ms));
        let body = serde_json::to_vec(request).map_err(|_| FinderError::Unavailable)?;
        let asks = self
            .addresses
            .iter()
            .map(|address| {
                let ask =
                    Ask::post_json(format!("{address}/v1/find"), body.clone()).bearer(&self.token);
                (address.clone(), ask)
            })
            .collect();
        self.finish(self.all(asks, budget).await)
            .ok_or(FinderError::Unavailable)
    }

    async fn rest(&self, job: &str) -> Result<FindAnswer, FinderError> {
        let asks = self
            .targets_for(job)
            .into_iter()
            .map(|(address, remote_job)| {
                let ask = Ask::get(format!("{address}/v1/find/{remote_job}")).bearer(&self.token);
                (address, ask)
            })
            .collect();
        self.finish(self.all(asks, REST_BUDGET).await)
            .ok_or(FinderError::Unavailable)
    }

    async fn report_invalid_attempt(
        &self,
        session_key: &str,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        url: &str,
    ) {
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
        for address in &self.addresses {
            let address = address.clone();
            let guard = self.guard.clone();
            calling.spawn(async move {
                let ask = Ask::get(format!("{address}/v1/health"));
                let limits = Limits::provider(ANSWER_BYTES).within(HEALTH_BUDGET);
                match guard.fetch_with(&ask, limits).await {
                    Ok(fetched) if fetched.ok() => {
                        match serde_json::from_slice::<FinderHealth>(&fetched.bytes) {
                            Ok(parsed) => FinderStatus {
                                address,
                                build: Some(parsed.build),
                                state: parsed.state,
                                slots: parsed.slots,
                            },
                            Err(_) => FinderStatus {
                                address,
                                build: None,
                                state: ServiceState::Degraded,
                                slots: Vec::new(),
                            },
                        }
                    }
                    _ => FinderStatus {
                        address,
                        build: None,
                        state: ServiceState::Down,
                        slots: Vec::new(),
                    },
                }
            });
        }
        let mut out = Vec::with_capacity(self.addresses.len());
        while let Some(done) = calling.join_next().await {
            if let Ok(status) = done {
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

    /// A finder over HTTP that answers this body after this wait. Raw TCP, because what is proved
    /// here is which addresses were asked and when, not what any library does with them.
    async fn finder_at(body: String, after: Duration) -> String {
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
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                    let _ = stream.flush().await;
                });
            }
        });
        address
    }

    /// A finder that answers this body and writes down the first line of every request it is
    /// sent, so a test can prove which finders were asked and which were not.
    async fn finder_noting(body: String) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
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
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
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

    /// A handle names a job inside one pack, and the follow-up used to be sent to every pack
    /// configured: each one was handed another pack's handle with the service token, and the
    /// whole follow-up budget could be spent on packs that have no such job. One operator with
    /// one pack never saw it, which is why nothing caught it.
    #[tokio::test]
    async fn h78_a_job_handle_goes_only_to_the_finder_that_issued_it() {
        let holder = r#"{"outcome":"partial","sources":[],"job":"job-of-the-first"}"#;
        let (first, first_seen) = finder_noting(String::from(holder)).await;
        let (second, second_seen) = finder_noting(nothing()).await;
        let finder = HttpFinder::new(&[first.clone(), second.clone()], "token").expect("a finder");

        let found = finder.find(&ask(2000)).await.expect("an answer");
        assert_eq!(found.job.as_deref(), Some("job-of-the-first"));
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

        finder.rest("job-of-the-first").await.expect("the rest");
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

        // A handle this process never issued has nowhere to go, so it is asked of all of them,
        // which is what every handle used to get. It is reachable only after a restart, which
        // loses the plays that hold handles as well.
        finder.rest("job-nobody-issued").await.expect("the rest");
        assert_eq!(asked(&first_seen).len(), 2);
        assert_eq!(asked(&second_seen).len(), 1);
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
        let first = finder_at(nothing(), Duration::ZERO).await;
        let second = finder_at(holding("https://real.example/master.m3u8"), Duration::ZERO).await;
        let finder = HttpFinder::new(&[first, second], "token").expect("a finder");
        let found = finder.find(&ask(2000)).await.expect("an answer");
        assert_eq!(found.outcome, FindOutcome::Found);
        assert_eq!(found.sources.len(), 1);
        assert_eq!(found.sources[0].url, "https://real.example/master.m3u8");
    }

    #[tokio::test]
    async fn s167_the_same_link_from_two_finders_counts_once() {
        let body = holding("https://same.example/a.m3u8");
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
        let first = finder_at(holding("https://a.example/1.m3u8"), slow).await;
        let second = finder_at(holding("https://b.example/2.m3u8"), slow).await;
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
        assert_eq!(finder.find(&ask(500)).await, Err(FinderError::Unavailable));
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
        assert_eq!(merged.job.as_deref(), Some("j1"));
        assert_eq!(merged.sources.len(), 1);
        assert_eq!(merge(Vec::new()), None, "nothing answered");
    }

    #[tokio::test]
    async fn health_probes_report_ready_degraded_and_down_finders() {
        let ready = finder_at(
            r#"{"build":"b-ready","state":"ready"}"#.to_owned(),
            Duration::ZERO,
        )
        .await;
        let dark = finder_at(
            r#"{"build":"b-dark","state":"degraded"}"#.to_owned(),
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
    async fn multiple_partial_finders_preserve_all_handles_via_composite_job() {
        async fn scripted_finder(
            find_body: String,
            rest_body: String,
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
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.flush().await;
                    });
                }
            });
            (address, seen)
        }

        let (first, first_seen) = scripted_finder(
            String::from(r#"{"outcome":"partial","sources":[{"url":"https://early.example/a.m3u8","kind":"hls","group":"ga","headers":{},"verified":true}],"job":"job-alpha"}"#),
            holding("https://late-alpha.example/b.m3u8"),
        )
        .await;
        let (second, second_seen) = scripted_finder(
            String::from(r#"{"outcome":"pending","sources":[],"job":"job-beta"}"#),
            holding("https://late-beta.example/c.m3u8"),
        )
        .await;
        let (third, third_seen) = scripted_finder(nothing(), nothing()).await;

        let finder = HttpFinder::new(&[first, second, third], "token").expect("a finder");
        let initial = finder.find(&ask(2000)).await.expect("initial");
        assert_eq!(initial.outcome, FindOutcome::Partial);
        let composite = initial.job.expect("composite handle");
        assert!(
            composite.starts_with("c:"),
            "expected composite job: {composite}"
        );

        let late = finder.rest(&composite).await.expect("late");
        assert_eq!(late.outcome, FindOutcome::Found);
        assert_eq!(late.job, None);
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

    #[test]
    fn canonical_dedup_normalizes_ports_tracking_params_and_keeps_richer_source() {
        let low = FoundSource {
            url: String::from("https://CDN.EXAMPLE:443/v.mp4?utm_source=feed&a=1#frag"),
            kind: AttemptKind::File,
            group: String::from("pack-a"),
            headers: std::collections::BTreeMap::new(),
            verified: false,
            container: Some(String::from("mp4")),
            height: Some(480),
            audio: Vec::new(),
            key_system: None,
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
}
