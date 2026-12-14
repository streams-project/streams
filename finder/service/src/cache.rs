//! Bounded, observation-driven TTL cache for completed searches with Stale-While-Revalidate
//! (SWR), signed-URL TTL capping, per-provider empirical stability tracking, and explicit
//! invalidation.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::EpisodeRef;
use contract::TitleKey;
use contract::finder::{FindAnswer, FindOutcome};

use crate::search::{RunKey, canonical_url_key};

/// Default TTL cap applied when an answer contains short-lived signed/expiring stream URLs.
const DEFAULT_SIGNED_URL_MAX_TTL: Duration = Duration::from_secs(30);

/// Configuration bounds for [`AdaptiveCachePolicy`].
#[derive(Clone, Debug)]
pub struct AdaptiveCacheConfig {
    /// Minimum adaptive TTL when a base TTL is enabled (non-zero).
    pub min_ttl: Duration,
    /// Maximum adaptive TTL when providers have high empirical stability.
    pub max_ttl: Duration,
    /// Maximum TTL applied to answers containing signed/expiring URL parameters or JWT tokens.
    pub signed_url_max_ttl: Duration,
}

impl Default for AdaptiveCacheConfig {
    fn default() -> Self {
        Self {
            min_ttl: Duration::from_secs(10),
            max_ttl: Duration::from_secs(3_600),
            signed_url_max_ttl: DEFAULT_SIGNED_URL_MAX_TTL,
        }
    }
}

/// Empirical stability observations for one provider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProviderStability {
    pub validated_hits: u64,
    pub confirmed_stale_evictions: u64,
    pub upstream_errors: u64,
}

/// Observation-driven TTL policy tracking per-provider stability and short-lived signed URLs.
#[derive(Debug)]
pub struct AdaptiveCachePolicy {
    config: AdaptiveCacheConfig,
    providers: Mutex<HashMap<String, ProviderStability>>,
}

impl Default for AdaptiveCachePolicy {
    fn default() -> Self {
        Self::new(AdaptiveCacheConfig::default())
    }
}

impl AdaptiveCachePolicy {
    #[must_use]
    pub fn new(config: AdaptiveCacheConfig) -> Self {
        Self {
            config,
            providers: Mutex::new(HashMap::new()),
        }
    }

    /// Record a successful provider search that yielded one or more playable sources.
    pub fn record_validated_hit(&self, provider: &str) {
        let key = provider.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let mut map = self
            .providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(key).or_default();
        entry.validated_hits = entry.validated_hits.saturating_add(1);
    }

    /// Record a confirmed-stale cache eviction attributable to `provider`.
    pub fn record_confirmed_stale_eviction(&self, provider: &str) {
        let key = provider.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let mut map = self
            .providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(key).or_default();
        entry.confirmed_stale_evictions = entry.confirmed_stale_evictions.saturating_add(1);
    }

    /// Record an upstream error, timeout, or panic for `provider`.
    pub fn record_upstream_error(&self, provider: &str) {
        let key = provider.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let mut map = self
            .providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(key).or_default();
        entry.upstream_errors = entry.upstream_errors.saturating_add(1);
    }

    /// Snapshot stability metrics for `provider`, if any observations exist.
    #[must_use]
    pub fn stability(&self, provider: &str) -> Option<ProviderStability> {
        let key = provider.trim().to_ascii_lowercase();
        self.providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .copied()
    }

    /// Compute the adaptive TTL for `provider` given `base_ttl`.
    ///
    /// When `base_ttl` is zero, caching stays disabled (`Duration::ZERO`). Otherwise:
    /// - Confirmed stale evictions and upstream errors tighten TTL smoothly toward `min_ttl`.
    /// - Repeated validated hits with zero stale evictions lengthen TTL smoothly toward `max_ttl`.
    #[must_use]
    pub fn ttl_for_provider(&self, base_ttl: Duration, provider: &str) -> Duration {
        if base_ttl.is_zero() {
            return Duration::ZERO;
        }
        let key = provider.trim().to_ascii_lowercase();
        let stats = self
            .providers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .copied()
            .unwrap_or_default();

        let min_ttl = self.config.min_ttl.min(base_ttl);
        let max_ttl = self.config.max_ttl.max(base_ttl);

        let base_ms = base_ttl.as_millis() as f64;
        let penalty_factor = 1.0
            + (stats.confirmed_stale_evictions as f64) * 2.0
            + (stats.upstream_errors as f64) * 0.5;
        let bonus_steps = if stats.confirmed_stale_evictions == 0 && stats.upstream_errors == 0 {
            (stats.validated_hits / 3).min(4) as f64
        } else {
            0.0
        };
        let bonus_factor = 1.0 + bonus_steps * 0.5;
        let scaled_ms = (base_ms * bonus_factor / penalty_factor).round();
        let clamped_ms = scaled_ms.clamp(min_ttl.as_millis() as f64, max_ttl.as_millis() as f64);
        Duration::from_millis(clamped_ms as u64)
    }

    /// Infer the effective cache TTL for a finished [`FindAnswer`], respecting `base_ttl`,
    /// per-provider empirical stability, and conservative capping for signed/expiring URLs.
    #[must_use]
    pub fn effective_ttl(&self, base_ttl: Duration, answer: &FindAnswer) -> Duration {
        if base_ttl.is_zero() {
            return Duration::ZERO;
        }
        if answer.sources.is_empty() {
            return base_ttl;
        }

        let mut ttl = self.config.max_ttl.max(base_ttl);
        let mut saw_group = false;
        for src in &answer.sources {
            if !src.group.trim().is_empty() {
                saw_group = true;
                ttl = ttl.min(self.ttl_for_provider(base_ttl, &src.group));
            }
            if let Some(url_cap) = self.signed_url_ttl_cap(&src.url) {
                ttl = ttl.min(url_cap);
            }
        }
        if !saw_group {
            ttl = ttl.min(base_ttl);
        }
        ttl.max(Duration::from_millis(1))
    }

    fn signed_url_ttl_cap(&self, url: &str) -> Option<Duration> {
        if let Some(amz_secs) = extract_query_u64(url, "x-amz-expires") {
            let half = Duration::from_secs((amz_secs / 2).max(1));
            return Some(half.min(self.config.signed_url_max_ttl));
        }
        if has_short_lived_signed_url(url) {
            return Some(self.config.signed_url_max_ttl);
        }
        None
    }
}

fn extract_query_u64(url: &str, param_lower: &str) -> Option<u64> {
    let (_, query) = url.split_once('?')?;
    let query = query.split('#').next().unwrap_or(query);
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k.trim().eq_ignore_ascii_case(param_lower)
        {
            return v.trim().parse::<u64>().ok();
        }
    }
    None
}

fn is_jwt_segment(segment: &str) -> bool {
    let mut parts = segment.split('.');
    let (Some(h), Some(p), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    h.starts_with("eyJ")
        && h.len() >= 8
        && p.len() >= 8
        && s.len() >= 8
        && [h, p, s].into_iter().all(|part| {
            part.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

/// Detect whether `url` carries short-lived signed/expiring query parameters (`exp=`, `Expires=`,
/// `hdnts=`, `X-Amz-Expires=`) or JWT-style path/query tokens.
#[must_use]
pub fn has_short_lived_signed_url(url: &str) -> bool {
    let without_frag = url.split('#').next().unwrap_or(url);
    if let Some((path, query)) = without_frag.split_once('?') {
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let lower = k.trim().to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "exp" | "expires" | "hdnts" | "x-amz-expires"
            ) {
                return true;
            }
            if is_jwt_segment(v.trim()) {
                return true;
            }
        }
        if path.split('/').any(is_jwt_segment) {
            return true;
        }
    } else if without_frag.split('/').any(is_jwt_segment) {
        return true;
    }
    false
}

struct CacheEntry {
    answer: FindAnswer,
    stored_at: Instant,
    fresh_until: Instant,
    stale_until: Instant,
    refreshing: bool,
}

/// Outcome of reading [`SearchCache`] with Stale-While-Revalidate support.
#[derive(Debug)]
pub(crate) enum CacheLookup {
    /// Entry is still within its primary adaptive TTL.
    Fresh(FindAnswer),
    /// Entry is past `fresh_until` but inside `swr_window`.
    /// `should_refresh` is `true` for the first caller that observes staleness.
    Stale {
        answer: FindAnswer,
        should_refresh: bool,
    },
    /// Entry is absent or past `stale_until`.
    Miss,
}

/// Process-local adaptive TTL + SWR cache for finished search answers.
pub(crate) struct SearchCache {
    ttl: Duration,
    negative_ttl: Duration,
    swr_window: Duration,
    max_entries: usize,
    policy: AdaptiveCachePolicy,
    entries: Mutex<HashMap<RunKey, CacheEntry>>,
}

impl SearchCache {
    pub(crate) fn new(
        ttl: Duration,
        negative_ttl: Duration,
        swr_window: Duration,
        max_entries: usize,
        policy: AdaptiveCachePolicy,
    ) -> Self {
        Self {
            ttl,
            negative_ttl,
            swr_window,
            max_entries,
            policy,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn policy(&self) -> &AdaptiveCachePolicy {
        &self.policy
    }

    pub(crate) fn get(&self, key: &RunKey) -> CacheLookup {
        if self.max_entries == 0 || (self.ttl.is_zero() && self.negative_ttl.is_zero()) {
            return CacheLookup::Miss;
        }
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if let Some(entry) = entries.get_mut(key) {
            if now < entry.fresh_until {
                return CacheLookup::Fresh(entry.answer.clone());
            }
            if now < entry.stale_until {
                let should_refresh = !entry.refreshing;
                if should_refresh {
                    entry.refreshing = true;
                }
                return CacheLookup::Stale {
                    answer: entry.answer.clone(),
                    should_refresh,
                };
            }
            entries.remove(key);
        }
        CacheLookup::Miss
    }

    pub(crate) fn put(&self, key: RunKey, mut answer: FindAnswer) {
        if self.max_entries == 0 {
            return;
        }
        let ttl = match answer.outcome {
            FindOutcome::Found => self.policy.effective_ttl(self.ttl, &answer),
            FindOutcome::NotFound => self.negative_ttl,
            _ => return,
        };
        if ttl.is_zero() {
            return;
        }
        // Cached answers are complete snapshots and carry no live job handle.
        answer.job = None;
        let now = Instant::now();
        let fresh_until = now + ttl;
        let stale_until = fresh_until + self.swr_window;
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() >= self.max_entries && !entries.contains_key(&key) {
            entries.retain(|_, entry| entry.stale_until > now);
            while entries.len() >= self.max_entries {
                let oldest = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.stored_at)
                    .map(|(k, _)| k.clone());
                match oldest {
                    Some(old_key) => {
                        entries.remove(&old_key);
                    }
                    None => break,
                }
            }
        }
        entries.insert(
            key,
            CacheEntry {
                answer,
                stored_at: now,
                fresh_until,
                stale_until,
                refreshing: false,
            },
        );
    }

    /// Evict cached entries matching `(title, episode)` and/or canonical `url`, recording
    /// `confirmed_stale_eviction` observations for the owning providers.
    pub(crate) fn invalidate(
        &self,
        title: Option<TitleKey>,
        episode: Option<&EpisodeRef>,
        url: Option<&str>,
        explicit_provider: Option<&str>,
    ) -> (usize, Vec<String>) {
        let canon_url = url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(canonical_url_key);
        if title.is_none() && canon_url.is_none() {
            return (0, Vec::new());
        }

        let ep_pair = episode.map(|e| (e.season, e.episode));
        let mut penalized = Vec::new();
        let mut evicted = 0usize;

        {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            let matching_keys: Vec<RunKey> = entries
                .iter()
                .filter(|(key, entry)| {
                    let title_ok = title.is_none_or(|t| {
                        key.title == t && (ep_pair.is_none() || key.episode == ep_pair)
                    });
                    let url_ok = canon_url.as_ref().is_none_or(|target| {
                        entry
                            .answer
                            .sources
                            .iter()
                            .any(|s| canonical_url_key(&s.url) == *target)
                    });
                    title_ok && url_ok
                })
                .map(|(k, _)| k.clone())
                .collect();

            for key in matching_keys {
                if let Some(entry) = entries.remove(&key) {
                    evicted += 1;
                    for src in &entry.answer.sources {
                        let matches_url = canon_url
                            .as_ref()
                            .is_none_or(|target| canonical_url_key(&src.url) == *target);
                        if matches_url && !src.group.trim().is_empty() {
                            let g = src.group.trim().to_ascii_lowercase();
                            if !penalized.contains(&g) {
                                penalized.push(g);
                            }
                        }
                    }
                }
            }
        }

        if let Some(explicit) = explicit_provider
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase)
            && !penalized.contains(&explicit)
        {
            penalized.push(explicit);
        }

        for prov in &penalized {
            self.policy.record_confirmed_stale_eviction(prov);
        }

        (evicted, penalized)
    }

    /// Current number of cached entries (test/diagnostic helper).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use contract::finder::FoundSource;
    use contract::play::AttemptKind;

    use super::*;

    fn sample_source(url: &str, group: &str) -> FoundSource {
        FoundSource {
            url: url.to_owned(),
            kind: AttemptKind::File,
            group: group.to_owned(),
            headers: BTreeMap::new(),
            verified: true,
            container: Some("mp4".to_owned()),
            height: Some(720),
            audio: Vec::new(),
            key_system: None,
        }
    }

    fn sample_answer(sources: Vec<FoundSource>) -> FindAnswer {
        FindAnswer {
            outcome: if sources.is_empty() {
                FindOutcome::NotFound
            } else {
                FindOutcome::Found
            },
            sources,
            job: None,
        }
    }

    #[test]
    fn signed_url_detection_caps_ttl_conservatively() {
        let policy = AdaptiveCachePolicy::default();
        let base = Duration::from_secs(300);

        for signed_url in [
            "https://cdn.example/video.mp4?exp=1700000000&sig=abc",
            "https://cdn.example/video.mp4?Expires=1700000000",
            "https://cdn.example/master.m3u8?hdnts=exp=1700000000~hmac=deadbeef",
            "https://s3.example/video.mp4?X-Amz-Expires=120",
            "https://cdn.example/eyJhbGciOiJIUzI1NiJ9.eyJleHAiOjE3MDAwMDAwMDB9.sigpart123/master.m3u8",
        ] {
            assert!(has_short_lived_signed_url(signed_url), "{signed_url}");
            let eff =
                policy.effective_ttl(base, &sample_answer(vec![sample_source(signed_url, "p")]));
            assert!(eff <= DEFAULT_SIGNED_URL_MAX_TTL, "{signed_url} -> {eff:?}");
        }

        // Explicit short X-Amz-Expires=20 caps at half (10s).
        let very_short = policy.effective_ttl(
            base,
            &sample_answer(vec![sample_source(
                "https://s3.example/video.mp4?X-Amz-Expires=20",
                "s3",
            )]),
        );
        assert_eq!(very_short, Duration::from_secs(10));

        // Plain open-archive URL keeps base TTL.
        let static_url = "https://archive.org/download/night/film.mp4";
        assert!(!has_short_lived_signed_url(static_url));
        assert_eq!(
            policy.effective_ttl(base, &sample_answer(vec![sample_source(static_url, "ia")])),
            base
        );
    }

    #[test]
    fn adaptive_policy_lengthens_stable_providers_and_tightens_on_stale_evictions() {
        let policy = AdaptiveCachePolicy::new(AdaptiveCacheConfig {
            min_ttl: Duration::from_secs(15),
            max_ttl: Duration::from_secs(900),
            signed_url_max_ttl: Duration::from_secs(30),
        });
        let base = Duration::from_secs(300);

        // Repeated validated hits smoothly lengthen TTL.
        for _ in 0..9 {
            policy.record_validated_hit("open-archives");
        }
        let lengthened = policy.ttl_for_provider(base, "open-archives");
        assert!(lengthened > base, "expected > {base:?}, got {lengthened:?}");
        assert!(lengthened <= Duration::from_secs(900));

        // Confirmed stale eviction tightens TTL below base.
        policy.record_confirmed_stale_eviction("open-archives");
        let tightened = policy.ttl_for_provider(base, "open-archives");
        assert!(tightened < base, "expected < {base:?}, got {tightened:?}");
        assert!(tightened >= Duration::from_secs(15));
    }

    #[test]
    fn swr_cache_returns_stale_once_and_invalidate_evicts_and_penalizes() {
        let cache = SearchCache::new(
            Duration::from_millis(15),
            Duration::from_secs(30),
            Duration::from_secs(5),
            64,
            AdaptiveCachePolicy::default(),
        );
        let req: contract::finder::FindRequest = serde_json::from_value(serde_json::json!({
            "title": "movie:99",
            "name": "Test",
            "budget_ms": 500
        }))
        .unwrap();
        let key = RunKey::of(&req);
        cache.put(
            key.clone(),
            sample_answer(vec![sample_source(
                "https://cdn.example/a.mp4?utm_source=x",
                "ia",
            )]),
        );

        std::thread::sleep(Duration::from_millis(30));

        match cache.get(&key) {
            CacheLookup::Stale { should_refresh, .. } => assert!(should_refresh),
            other => panic!("expected first stale lookup to trigger refresh, got {other:?}"),
        }
        match cache.get(&key) {
            CacheLookup::Stale { should_refresh, .. } => assert!(!should_refresh),
            other => panic!("expected second stale lookup not to duplicate refresh, got {other:?}"),
        }

        let (evicted, penalized) =
            cache.invalidate(None, None, Some("https://cdn.example/a.mp4"), None);
        assert_eq!(evicted, 1);
        assert_eq!(penalized, vec!["ia".to_owned()]);
        assert_eq!(cache.len(), 0);
        assert_eq!(
            cache
                .policy()
                .stability("ia")
                .unwrap()
                .confirmed_stale_evictions,
            1
        );
    }
}
