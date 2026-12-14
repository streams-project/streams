//! Bounded, observation-driven TTL cache for completed searches with Stale-While-Revalidate
//! (SWR), signed-URL TTL capping, per-provider empirical stability tracking, and explicit
//! invalidation.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

    /// Fresh and total lifetimes, both bounded by the shortest signed URL cap.
    #[must_use]
    fn lifetimes(
        &self,
        base_ttl: Duration,
        swr: Duration,
        answer: &FindAnswer,
    ) -> (Duration, Duration) {
        if base_ttl.is_zero() {
            return (Duration::ZERO, Duration::ZERO);
        }
        let mut signed_cap = Duration::MAX;
        let mut ttl = self.config.max_ttl.max(base_ttl);
        let mut saw_group = false;
        for src in &answer.sources {
            if !src.group.trim().is_empty() {
                saw_group = true;
                ttl = ttl.min(self.ttl_for_provider(base_ttl, &src.group));
            }
            if let Some(url_cap) = self.signed_url_ttl_cap(&src.url) {
                signed_cap = signed_cap.min(url_cap);
            }
        }
        if !saw_group {
            ttl = ttl.min(base_ttl);
        }
        let ttl = ttl.max(Duration::from_millis(1));
        (ttl.min(signed_cap), ttl.saturating_add(swr).min(signed_cap))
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

/// Expiry hints may shorten reuse. They never grant access or extend policy limits.
/// Ignore fragments, which are not sent to the origin. Use the earliest explicit
/// deadline even when a provider supplies multiple signing schemes.
pub(crate) fn source_expiry(url: &str) -> Option<SystemTime> {
    let (_, query) = url.split('#').next()?.split_once('?')?;
    let mut earliest = None;
    let mut signed_at = None;
    let mut valid_for = None;
    let remember = |slot: &mut Option<u64>, value: u64| {
        *slot = Some(slot.map_or(value, |old| old.min(value)));
    };
    for pair in query.split('&') {
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if name.eq_ignore_ascii_case("expires") || name.eq_ignore_ascii_case("exp") {
            if let Ok(seconds) = value.parse() {
                remember(&mut earliest, seconds);
            }
        } else if name.eq_ignore_ascii_case("hdnts") {
            for field in value.split('~') {
                if let Some(("exp", seconds)) = field.split_once('=')
                    && let Ok(seconds) = seconds.parse()
                {
                    remember(&mut earliest, seconds);
                }
            }
        } else if name.eq_ignore_ascii_case("x-amz-date") {
            if let Some(seconds) = signing_time(value) {
                remember(&mut signed_at, seconds);
            }
        } else if name.eq_ignore_ascii_case("x-amz-expires")
            && let Ok(seconds) = value.parse()
        {
            remember(&mut valid_for, seconds);
        }
    }
    if let (Some(start), Some(duration)) = (signed_at, valid_for)
        && let Some(end) = start.checked_add(duration)
    {
        remember(&mut earliest, end);
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(earliest?))
}

fn signing_time(value: &str) -> Option<u64> {
    if value.len() != 16
        || !value.is_ascii()
        || value.as_bytes()[8] != b'T'
        || !value.ends_with('Z')
    {
        return None;
    }
    let hour = value[9..11].parse().ok()?;
    let minute = value[11..13].parse().ok()?;
    let second = value[13..15].parse().ok()?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return None;
    }
    crate::pack_kit::to_unix_timestamp(
        value[..4].parse().ok()?,
        value[4..6].parse().ok()?,
        value[6..8].parse().ok()?,
        (hour, minute, second),
    )?
    .try_into()
    .ok()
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
    expires_at: Option<SystemTime>,
}

/// Outcome of reading [`SearchCache`] with Stale-While-Revalidate support.
#[derive(Debug)]
pub(crate) enum CacheLookup {
    /// Entry is still within its primary adaptive TTL.
    Fresh(FindAnswer),
    /// Entry is past `fresh_until` but inside `swr_window`.
    Stale(FindAnswer),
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

    /// Hot hits do not need to contend with job retention and provider admission.
    /// A miss must be rechecked under the registry lock before scheduling work.
    pub(crate) fn fresh(&self, key: &RunKey) -> Option<FindAnswer> {
        if self.max_entries == 0 || (self.ttl.is_zero() && self.negative_ttl.is_zero()) {
            return None;
        }
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = entries.get(key)?;
        (Instant::now() < entry.fresh_until
            && entry.expires_at.is_none_or(|end| SystemTime::now() < end))
        .then(|| entry.answer.clone())
    }

    pub(crate) fn get(&self, key: &RunKey) -> CacheLookup {
        if self.max_entries == 0 || (self.ttl.is_zero() && self.negative_ttl.is_zero()) {
            return CacheLookup::Miss;
        }
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if let Some(entry) = entries.get(key) {
            if entry.expires_at.is_some_and(|end| SystemTime::now() >= end) {
                entries.remove(key);
                return CacheLookup::Miss;
            }
            if now < entry.fresh_until {
                return CacheLookup::Fresh(entry.answer.clone());
            }
            if now < entry.stale_until {
                return CacheLookup::Stale(entry.answer.clone());
            }
            entries.remove(key);
        }
        CacheLookup::Miss
    }

    pub(crate) fn put(&self, key: RunKey, mut answer: FindAnswer) {
        if self.max_entries == 0 {
            return;
        }
        let (ttl, total) = match answer.outcome {
            FindOutcome::Found => self.policy.lifetimes(self.ttl, self.swr_window, &answer),
            FindOutcome::NotFound => (
                self.negative_ttl,
                self.negative_ttl.saturating_add(self.swr_window),
            ),
            _ => return,
        };
        // Keep monotonic deadlines as well as checking the wall clock on reuse.
        // Moving either clock forward must end reuse, and rollback cannot prolong it.
        let now = Instant::now();
        let expires_at = answer
            .sources
            .iter()
            .filter_map(|s| source_expiry(&s.url))
            .min();
        let remaining = expires_at.map_or(Duration::MAX, |end| {
            end.duration_since(SystemTime::now()).unwrap_or_default()
        });
        if ttl.is_zero() || remaining.is_zero() {
            // A completed refresh supersedes a stale snapshot even when caching the
            // new outcome is disabled (for example a confirmed miss).
            self.entries
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&key);
            return;
        }
        // Cached answers are complete snapshots and carry no live job handle.
        answer.job = None;
        let fresh_until = now + ttl.min(remaining);
        let stale_until = now + total.min(remaining);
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
                expires_at,
                fresh_until,
                stale_until,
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
    ) -> (Vec<RunKey>, Vec<String>) {
        let canon_url = url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(canonical_url_key);
        if title.is_none() && canon_url.is_none() {
            return (Vec::new(), Vec::new());
        }

        let ep_pair = episode.map(|e| (e.season, e.episode));
        let mut penalized = Vec::new();
        let mut evicted = Vec::new();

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
                    evicted.push(key);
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
    fn explicit_deadlines_choose_the_earliest_valid_timestamp() {
        for (query, seconds) in [
            ("exp=30&Expires=40#exp=10", 30),
            ("hdnts=st=2~exp=22~acl=/*&exp=40", 22),
            ("X-Amz-Expires=60&X-Amz-Date=19700101T000030Z", 90),
            ("X-Amz-Date=20240229T000000Z&X-Amz-Expires=1", 1_709_164_801),
        ] {
            assert_eq!(
                source_expiry(&format!("https://cdn.test/f?{query}")),
                Some(UNIX_EPOCH + Duration::from_secs(seconds)),
                "{query}"
            );
        }
        for query in [
            "#?exp=1",
            "?exp=bad",
            "?X-Amz-Date=20250229T000000Z&X-Amz-Expires=1",
            "?X-Amz-Expires=2",
            "?X-Amz-Date=é19700101T0000Z&X-Amz-Expires=2",
        ] {
            assert_eq!(source_expiry(&format!("https://cdn.test/f{query}")), None);
        }
    }

    #[test]
    fn absolute_expiry_overrides_fresh_and_stale_windows() {
        let cache = SearchCache::new(
            Duration::from_secs(300),
            Duration::ZERO,
            Duration::from_secs(90),
            4,
            AdaptiveCachePolicy::default(),
        );
        let req = serde_json::from_value(
            serde_json::json!({"title":"movie:42","name":"Example","budget_ms":100}),
        )
        .unwrap();
        let key = RunKey::of(&req);
        let url = format!(
            "https://cdn.test/f?exp={}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
                + 10
        );
        cache.put(key.clone(), sample_answer(vec![sample_source(&url, "p")]));
        assert!(cache.fresh(&key).is_some());
        {
            let mut entries = cache.entries.lock().unwrap();
            let entry = entries.get_mut(&key).unwrap();
            assert!(entry.stale_until.duration_since(entry.stored_at) <= Duration::from_secs(10));
            entry.expires_at = Some(UNIX_EPOCH);
        }
        assert!(cache.fresh(&key).is_none());
        assert!(matches!(cache.get(&key), CacheLookup::Miss));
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
            "https://cdn.example/eyJdummy.fakebody.fakesign/master.m3u8",
        ] {
            assert!(has_short_lived_signed_url(signed_url), "{signed_url}");
            let (eff, total) = policy.lifetimes(
                base,
                Duration::from_secs(60),
                &sample_answer(vec![sample_source(signed_url, "p")]),
            );
            assert_eq!(total, eff);
            assert!(eff <= DEFAULT_SIGNED_URL_MAX_TTL, "{signed_url} -> {eff:?}");
        }

        // Explicit short X-Amz-Expires=20 caps at half (10s).
        let very_short = policy.lifetimes(
            base,
            Duration::from_secs(60),
            &sample_answer(vec![sample_source(
                "https://s3.example/video.mp4?X-Amz-Expires=20",
                "s3",
            )]),
        );
        assert_eq!(
            very_short,
            (Duration::from_secs(10), Duration::from_secs(10))
        );

        // Plain open-archive URL keeps base TTL.
        let static_url = "https://archive.org/download/night/film.mp4";
        assert!(!has_short_lived_signed_url(static_url));
        assert_eq!(
            policy.lifetimes(
                base,
                Duration::from_secs(60),
                &sample_answer(vec![sample_source(static_url, "ia")])
            ),
            (base, base + Duration::from_secs(60))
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
    fn swr_cache_returns_stale_and_invalidate_evicts_and_penalizes() {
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

        cache
            .entries
            .lock()
            .unwrap()
            .get_mut(&key)
            .unwrap()
            .fresh_until = Instant::now();
        assert!(matches!(cache.get(&key), CacheLookup::Stale(_)));

        let (evicted, penalized) =
            cache.invalidate(None, None, Some("https://cdn.example/a.mp4"), None);
        assert_eq!(evicted, vec![key]);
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

    use crate::{Failed, Finder, InvalidateRequest, Provider, Settings};
    use contract::finder::FindRequest;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::sync::Notify;

    struct Gated {
        calls: AtomicUsize,
        started: Notify,
        release: Notify,
        fail_refresh: bool,
    }

    #[async_trait::async_trait]
    impl Provider for Gated {
        fn name(&self) -> &str {
            "gate"
        }

        async fn find(&self, _: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
            let version = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if version == 2 {
                self.started.notify_one();
                self.release.notified().await;
                if self.fail_refresh {
                    return Err(Failed("temporary".into()));
                }
            }
            Ok(vec![sample_source(
                &format!("https://cdn.example/{version}"),
                self.name(),
            )])
        }
    }

    // Age a completed snapshot directly. No sleeps, external providers or timing guesses.
    async fn stale_fixture(
        fail_refresh: bool,
    ) -> (Finder, Arc<Gated>, FindRequest, Arc<crate::search::Run>) {
        let provider = Arc::new(Gated {
            calls: AtomicUsize::new(0),
            started: Notify::new(),
            release: Notify::new(),
            fail_refresh,
        });
        let finder = Finder::new(
            Settings {
                cache_ttl: Duration::from_secs(300),
                cache_swr: Duration::from_secs(60),
                ..Settings::default()
            },
            vec![provider.clone()],
        );
        let mut req: FindRequest = serde_json::from_value(serde_json::json!({
            "title":"movie:9", "name":"Film", "budget_ms":5000
        }))
        .unwrap();
        let first = finder.find(&req).await;
        assert_eq!(first.sources[0].url, "https://cdn.example/1");
        let key = RunKey::of(&req);
        finder
            .cache
            .entries
            .lock()
            .unwrap()
            .get_mut(&key)
            .unwrap()
            .fresh_until = Instant::now();
        for budget in 0..64 {
            req.budget_ms = budget;
            let answer = finder.find(&req).await;
            assert_eq!(answer.sources, first.sources);
            assert!(answer.job.is_none());
        }
        tokio::time::timeout(Duration::from_secs(5), provider.started.notified())
            .await
            .unwrap();
        let refresh = finder.runs.lock().unwrap().by_title[&key].clone();
        req.budget_ms = 5000;
        (finder, provider, req, refresh)
    }

    #[tokio::test]
    async fn polling_prunes_completed_jobs_without_losing_pending_ones() {
        let (mut finder, provider, _, refresh) = stale_fixture(false).await;
        finder.settings.job_keep = Duration::ZERO;
        assert!(finder.job(&refresh.job).is_some());
        {
            let registry = finder.runs.lock().unwrap();
            assert_eq!(registry.by_job.len(), 1);
            assert!(registry.completed.is_empty());
        }
        provider.release.notify_one();
        crate::search::wait(&refresh, Duration::from_secs(5), Duration::ZERO).await;
        assert!(refresh.finished());
        // No new search has intervened since completion.
        assert!(finder.job(&refresh.job).is_none());
        let registry = finder.runs.lock().unwrap();
        assert!(registry.completed.is_empty() && registry.by_job.is_empty());
    }

    #[tokio::test]
    async fn invalidation_detaches_a_refresh_and_late_completion_cannot_overwrite_a_newer_answer() {
        let (finder, provider, req, refresh) = stale_fixture(false).await;
        let result = finder.invalidate(&InvalidateRequest {
            url: Some("https://CDN.example/1?utm_source=x".into()),
            ..InvalidateRequest::default()
        });
        assert_eq!(result.evicted, 1);
        let mut no_wait = req.clone();
        no_wait.budget_ms = 0;
        let next_job = finder.find(&no_wait).await.job.unwrap();
        assert_ne!(next_job, refresh.job);
        let latest = finder.find(&req).await;
        assert_eq!(latest.sources[0].url, "https://cdn.example/3");
        provider.release.notify_one();
        crate::search::wait(&refresh, Duration::from_secs(5), Duration::ZERO).await;
        assert!(refresh.finished());
        for _ in 0..64 {
            assert_eq!(finder.find(&req).await.sources, latest.sources);
        }
        assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn failed_refresh_releases_the_slot_for_a_single_retry() {
        let (finder, provider, req, refresh) = stale_fixture(true).await;
        provider.release.notify_one();
        crate::search::wait(&refresh, Duration::from_secs(5), Duration::ZERO).await;
        assert!(refresh.finished());
        assert_eq!(provider.calls.load(Ordering::SeqCst), 2);
        for _ in 0..64 {
            assert_eq!(
                finder.find(&req).await.sources[0].url,
                "https://cdn.example/1"
            );
        }
        let retry = finder.runs.lock().unwrap().by_title[&RunKey::of(&req)].clone();
        assert_ne!(retry.job, refresh.job);
        crate::search::wait(&retry, Duration::from_secs(5), Duration::ZERO).await;
        assert_eq!(
            finder.find(&req).await.sources[0].url,
            "https://cdn.example/3"
        );
        assert_eq!(provider.calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn title_invalidation_detaches_only_the_requested_episode_before_publication() {
        let provider = Arc::new(Gated {
            calls: AtomicUsize::new(0),
            started: Notify::new(),
            release: Notify::new(),
            fail_refresh: false,
        });
        let finder = Finder::new(Settings::default(), vec![provider.clone()]);
        let mut req: FindRequest = serde_json::from_value(serde_json::json!({
            "title":"tv:9", "name":"Series", "budget_ms":0
        }))
        .unwrap();
        req.episode = Some(EpisodeRef {
            season: 1,
            episode: 1,
        });
        let mut adjacent = req.clone();
        adjacent.episode = Some(EpisodeRef {
            season: 1,
            episode: 2,
        });
        let first = finder.find(&req).await.job.unwrap();
        let second = finder.find(&adjacent).await.job.unwrap();
        assert_ne!(first, second);
        let result = finder.invalidate(&InvalidateRequest {
            title: Some(req.title),
            episode: req.episode.clone(),
            ..InvalidateRequest::default()
        });
        assert_eq!(result.evicted, 0);
        assert!(finder.job(&first).is_some());
        assert_ne!(finder.find(&req).await.job.unwrap(), first);
        assert_eq!(finder.find(&adjacent).await.job.unwrap(), second);
        provider.release.notify_one();
    }

    #[test]
    fn a_confirmed_miss_clears_old_sources_when_negative_caching_is_disabled() {
        let cache = SearchCache::new(
            Duration::from_secs(60),
            Duration::ZERO,
            Duration::from_secs(60),
            10,
            AdaptiveCachePolicy::default(),
        );
        let req = serde_json::from_value(serde_json::json!({
            "title":"movie:10", "name":"Film", "budget_ms":0
        }))
        .unwrap();
        let key = RunKey::of(&req);
        cache.put(
            key.clone(),
            sample_answer(vec![sample_source("https://cdn.example/film", "test")]),
        );
        assert!(cache.fresh(&key).is_some());
        cache.put(key.clone(), sample_answer(Vec::new()));
        assert!(matches!(cache.get(&key), CacheLookup::Miss));
    }
}
