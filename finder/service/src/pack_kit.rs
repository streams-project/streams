//! Reusable zero-extra-dependency helpers for Finder packs: title normalization and alias
//! matching, trailer/clip filtering, HTTP 429 `Retry-After` parsing, JSON fetching via
//! `net_guard::Guard`, and semaphore-bounded intra-pack fan-out.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use contract::finder::{FindRequest, FoundSource};
use contract::play::AttemptKind;
use net_guard::{Ask, Fetched, Guard};
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::Failed;
use crate::search::canonical_url_key;

/// Default upper bound for parsed HTTP `Retry-After` cooldowns (1 hour).
pub const DEFAULT_MAX_RETRY_AFTER: Duration = Duration::from_secs(3600);

/// Default cooldown used when an upstream HTTP 429 carries no parseable retry hint.
const DEFAULT_RATE_LIMIT_RETRY: Duration = Duration::from_secs(60);

/// Default minimum duration in seconds for a full-length feature when `runtime_min` is unknown.
const DEFAULT_MIN_FULL_DURATION_SECS: f64 = 180.0;

/// Lower duration floor in seconds for early silent shorts (pre-1915) or short-runtime works.
const SHORT_MIN_FULL_DURATION_SECS: f64 = 60.0;

/// Word-boundary phrases indicating trailers, teasers, clips, promos, or commentary rather than
/// the full work. Ignored if the same phrase appears in the requested title itself.
const NON_FULL_PHRASES: &[&str] = &[
    "trailer",
    "teaser",
    "promo",
    "clip",
    "excerpt",
    "preview",
    "commercial",
    "advert",
    "making of",
    "behind the scenes",
    "interview",
    "review",
    "commentary",
    "deleted scene",
    "blooper",
    "outtake",
    "sample",
    "snippet",
    "credits",
    "intro",
    "outro",
    "theme song",
    "recap",
    "sneak peek",
    "condensed",
    "reaction",
    "featurette",
    "pv",
    "moments",
    "classic scenes",
];

/// Normalize a title or filename to lowercase Unicode alphanumeric space-separated tokens.
#[must_use]
pub fn normalize_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

/// Build an ordered, deduplicated list of query strings from `primary` and `other_names`.
///
/// Blank entries are skipped and variants that normalize (or lowercase-trim) identically are
/// emitted only once, keeping the first occurrence's casing.
#[must_use]
pub fn candidate_queries(primary: &str, other_names: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(1 + other_names.len());
    let mut seen = Vec::with_capacity(1 + other_names.len());

    for raw in std::iter::once(primary).chain(other_names.iter().map(String::as_str)) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let norm = normalize_title(trimmed);
        let dedup_key = if norm.is_empty() {
            trimmed.to_lowercase()
        } else {
            norm
        };
        if !seen.contains(&dedup_key) {
            seen.push(dedup_key);
            out.push(trimmed.to_owned());
        }
    }
    out
}

fn is_episode_token(token: &str) -> bool {
    let Some(rest) = token.strip_prefix('s') else {
        return false;
    };
    let Some((season, episode)) = rest.split_once('e') else {
        return false;
    };
    !season.is_empty()
        && !episode.is_empty()
        && season.chars().all(|c| c.is_ascii_digit())
        && episode.chars().all(|c| c.is_ascii_digit())
}

fn is_allowed_single_word_suffix(rest: &str) -> bool {
    let first = rest.split_whitespace().next().unwrap_or("");
    if first.len() == 4 && first.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if is_episode_token(first) {
        return true;
    }
    matches!(
        first,
        "4k" | "2160p"
            | "1080p"
            | "720p"
            | "480p"
            | "360p"
            | "hd"
            | "uhd"
            | "full"
            | "film"
            | "movie"
            | "remastered"
            | "restored"
            | "blender"
    )
}

/// Check whether `candidate` matches `primary` or any alias in `other_names` on word boundaries.
///
/// Single-word titles require either an exact normalized match or a recognized year, episode
/// (`s01e01`), or quality qualifier suffix so unrelated titles sharing a common first word
/// (e.g. `"Spring"` vs `"Spring in Kargil"`) are rejected.
#[must_use]
pub fn titles_match(primary: &str, other_names: &[String], candidate: &str) -> bool {
    let cand = normalize_title(candidate);
    if cand.is_empty() {
        return false;
    }

    for target in std::iter::once(primary).chain(other_names.iter().map(String::as_str)) {
        let norm = normalize_title(target);
        if norm.is_empty() {
            continue;
        }
        if cand == norm {
            return true;
        }
        let is_single_word = !norm.contains(' ');
        if is_single_word {
            if let Some(rest) = cand.strip_prefix(&norm).and_then(|s| s.strip_prefix(' '))
                && is_allowed_single_word_suffix(rest)
            {
                return true;
            }
        } else if norm.chars().count() >= 4
            && (cand.strip_prefix(&norm).is_some_and(|r| r.starts_with(' '))
                || norm.strip_prefix(&cand).is_some_and(|r| r.starts_with(' ')))
        {
            return true;
        }
    }
    false
}

fn contains_word_phrase(haystack_norm: &str, phrase: &str) -> bool {
    let padded_hay = format!(" {haystack_norm} ");
    let padded_phrase = format!(" {phrase} ");
    padded_hay.contains(&padded_phrase)
}

/// Return `true` if `candidate_title` contains a trailer, teaser, clip, promo, or commentary
/// marker on word boundaries that is not part of `request_name`.
#[must_use]
pub fn is_non_full_media(request_name: &str, candidate_title: &str) -> bool {
    let cand_norm = normalize_title(candidate_title);
    if cand_norm.is_empty() {
        return false;
    }
    let req_norm = normalize_title(request_name);
    NON_FULL_PHRASES.iter().any(|phrase| {
        contains_word_phrase(&cand_norm, phrase) && !contains_word_phrase(&req_norm, phrase)
    })
}

/// Minimum acceptable duration in seconds for a candidate to be considered a full work.
#[must_use]
pub fn min_full_duration_secs(expected_runtime_min: Option<u32>, year: Option<u32>) -> f64 {
    if let Some(mins) = expected_runtime_min.filter(|&m| m > 0) {
        let floor = if mins == 1 {
            30.0
        } else {
            SHORT_MIN_FULL_DURATION_SECS
        };
        return (f64::from(mins) * 30.0).max(floor);
    }
    if year.is_some_and(|y| y < 1915) {
        SHORT_MIN_FULL_DURATION_SECS
    } else {
        DEFAULT_MIN_FULL_DURATION_SECS
    }
}

/// Return `true` when a candidate is likely a trailer, teaser, promo, or short clip rather than
/// the full requested work, checking both title markers and positive `duration_secs`.
///
/// Unknown (`None`) or non-positive (`<= 0`) durations do not trigger a duration rejection.
#[must_use]
pub fn is_likely_trailer_or_clip(
    request_name: &str,
    candidate_title: &str,
    duration_secs: Option<f64>,
    expected_runtime_min: Option<u32>,
) -> bool {
    is_likely_trailer_or_clip_inner(
        request_name,
        candidate_title,
        duration_secs,
        expected_runtime_min,
        None,
    )
}

/// Variant of [`is_likely_trailer_or_clip`] taking a full [`FindRequest`] (also honoring
/// `request.year` for pre-1915 silent shorts).
#[must_use]
pub fn is_likely_trailer_or_clip_for_request(
    request: &FindRequest,
    candidate_title: &str,
    duration_secs: Option<f64>,
) -> bool {
    is_likely_trailer_or_clip_inner(
        &request.name,
        candidate_title,
        duration_secs,
        request.runtime_min,
        request.year,
    )
}

fn is_likely_trailer_or_clip_inner(
    request_name: &str,
    candidate_title: &str,
    duration_secs: Option<f64>,
    expected_runtime_min: Option<u32>,
    year: Option<u32>,
) -> bool {
    if is_non_full_media(request_name, candidate_title) {
        return true;
    }
    if let Some(dur) = duration_secs.filter(|d| d.is_finite() && *d > 0.0) {
        return dur < min_full_duration_secs(expected_runtime_min, year);
    }
    false
}

/// Parse a JSON duration value in seconds (number, numeric string, `MM:SS`, or `HH:MM:SS`).
#[must_use]
pub fn parse_duration_secs(value: &Value) -> Option<f64> {
    if let Some(n) = value.as_f64() {
        return (n.is_finite() && n >= 0.0).then_some(n);
    }
    let s = value.as_str()?.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<f64>() {
        return (n.is_finite() && n >= 0.0).then_some(n);
    }
    let parts: Vec<f64> = s
        .split(':')
        .map(|p| p.trim().parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.iter().any(|p| !p.is_finite() || *p < 0.0) {
        return None;
    }
    match parts.as_slice() {
        [m, s] => Some(m * 60.0 + s),
        [h, m, s] => Some(h * 3600.0 + m * 60.0 + s),
        _ => None,
    }
}

/// Infer a canonical container label from a URL or file path.
#[must_use]
pub fn infer_container(path_or_url: &str) -> Option<String> {
    let base = path_or_url
        .split(['?', '#'])
        .next()
        .unwrap_or(path_or_url)
        .to_ascii_lowercase();
    if base.ends_with(".mp4") || base.ends_with(".m4v") {
        Some("mp4".to_owned())
    } else if base.ends_with(".webm") {
        Some("webm".to_owned())
    } else if base.ends_with(".ogv") || base.ends_with(".ogg") {
        Some("ogg".to_owned())
    } else if base.ends_with(".m3u8") {
        Some("hls".to_owned())
    } else if base.ends_with(".mpd") {
        Some("dash".to_owned())
    } else if base.ends_with(".mkv") {
        Some("mkv".to_owned())
    } else {
        None
    }
}

/// Infer vertical resolution height from explicit dimensions or filename/label hints.
#[must_use]
pub fn infer_height(text: &str, width: Option<u32>, height: Option<u32>) -> Option<u32> {
    if let Some(h) = height.filter(|&h| h > 0) {
        return Some(h);
    }
    if let Some(w) = width.filter(|&w| w > 0) {
        if w >= 3800 {
            return Some(2160);
        }
        if w >= 1900 {
            return Some(1080);
        }
        if w >= 1200 {
            return Some(720);
        }
        if w >= 800 {
            return Some(480);
        }
        return Some(360);
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("2160") || lower.contains("4k") || lower.contains("uhd") {
        Some(2160)
    } else if lower.contains("1080") {
        Some(1080)
    } else if lower.contains("720") {
        Some(720)
    } else if lower.contains("480") {
        Some(480)
    } else if lower.contains("360") {
        Some(360)
    } else {
        None
    }
}

/// Parse an HTTP `Retry-After` header value (delay-seconds or HTTP-date), capped at
/// [`DEFAULT_MAX_RETRY_AFTER`].
#[must_use]
pub fn parse_retry_after(value: &str) -> Option<Duration> {
    parse_retry_after_at(value, SystemTime::now(), DEFAULT_MAX_RETRY_AFTER)
}

/// Parse an HTTP `Retry-After` header value relative to `now`, capped at `max`.
///
/// Supports integer delay-seconds (`"120"`) and RFC 9110 HTTP-dates (IMF-fixdate, RFC 850, and
/// `asctime()` formats in GMT/UTC). Past dates return `Some(Duration::ZERO)`.
#[must_use]
pub fn parse_retry_after_at(value: &str, now: SystemTime, max: Duration) -> Option<Duration> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let secs = trimmed.parse::<u64>().ok()?;
        return Some(Duration::from_secs(secs).min(max));
    }
    let target_unix = parse_http_date_unix(trimmed)?;
    let now_unix = i64::try_from(now.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
    if target_unix <= now_unix {
        return Some(Duration::ZERO);
    }
    let delta = u64::try_from(target_unix - now_unix).unwrap_or(u64::MAX);
    Some(Duration::from_secs(delta).min(max))
}

fn parse_month(word: &str) -> Option<u32> {
    match word.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Convert a proleptic Gregorian `(year, month, day)` date to days since `1970-01-01`.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_hms(hms: &str) -> Option<(u32, u32, u32)> {
    let mut parts = hms.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let s: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || h >= 24 || m >= 60 || s > 60 {
        return None;
    }
    Some((h, m, s))
}

pub(crate) fn to_unix_timestamp(
    year: i64,
    month: u32,
    day: u32,
    hms: (u32, u32, u32),
) -> Option<i64> {
    if year < 1970 || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let secs_of_day = i64::from(hms.0) * 3600 + i64::from(hms.1) * 60 + i64::from(hms.2);
    days.checked_mul(86_400)?.checked_add(secs_of_day)
}

fn parse_http_date_unix(s: &str) -> Option<i64> {
    // Format 1 & 2: `<day-name>, <date> <time> GMT` (IMF-fixdate or RFC 850).
    if let Some((_, rest)) = s.split_once(',') {
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        match tokens.as_slice() {
            // IMF-fixdate: `21 Oct 2015 07:28:00 GMT`
            [day_s, mon_s, year_s, hms_s, tz]
                if tz.eq_ignore_ascii_case("GMT") || tz.eq_ignore_ascii_case("UTC") =>
            {
                let day: u32 = day_s.parse().ok()?;
                let month = parse_month(mon_s)?;
                if year_s.len() != 4 {
                    return None;
                }
                let year: i64 = year_s.parse().ok()?;
                let hms = parse_hms(hms_s)?;
                return to_unix_timestamp(year, month, day, hms);
            }
            // RFC 850: `06-Nov-94 08:49:37 GMT`
            [date_s, hms_s, tz]
                if tz.eq_ignore_ascii_case("GMT") || tz.eq_ignore_ascii_case("UTC") =>
            {
                let mut dparts = date_s.split('-');
                let day: u32 = dparts.next()?.parse().ok()?;
                let month = parse_month(dparts.next()?)?;
                let year2_s = dparts.next()?;
                if dparts.next().is_some() || year2_s.len() != 2 {
                    return None;
                }
                let year2: i64 = year2_s.parse().ok()?;
                let year = if year2 >= 70 {
                    1900 + year2
                } else {
                    2000 + year2
                };
                let hms = parse_hms(hms_s)?;
                return to_unix_timestamp(year, month, day, hms);
            }
            _ => return None,
        }
    }

    // Format 3: asctime `Sun Nov  6 08:49:37 1994`
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if let [_weekday, mon_s, day_s, hms_s, year_s] = tokens.as_slice() {
        let month = parse_month(mon_s)?;
        let day: u32 = day_s.parse().ok()?;
        let hms = parse_hms(hms_s)?;
        if year_s.len() != 4 {
            return None;
        }
        let year: i64 = year_s.parse().ok()?;
        return to_unix_timestamp(year, month, day, hms);
    }
    None
}

/// Extract a capped retry cooldown from a JSON error payload (e.g. `{"retry_after": 30}`).
#[must_use]
pub fn parse_retry_after_body(bytes: &[u8], max: Duration) -> Option<Duration> {
    let val: Value = serde_json::from_slice(bytes).ok()?;
    let field = val.get("retry_after")?;
    if let Some(secs) = field.as_u64() {
        return Some(Duration::from_secs(secs).min(max));
    }
    if let Some(s) = field.as_str() {
        return parse_retry_after_at(s, SystemTime::now(), max);
    }
    None
}

/// Map a [`Fetched`] HTTP response to `Ok(true)` (2xx), `Ok(false)` (non-429 4xx),
/// `Err(Failed::rate_limited(..))` (429), or `Err(Failed(..))` (5xx / unexpected status).
pub fn map_status_to_failed(
    provider: &str,
    fetched: &Fetched,
    default_retry: Duration,
) -> Result<bool, Failed> {
    if fetched.status == 429 {
        let retry = parse_retry_after_body(&fetched.bytes, DEFAULT_MAX_RETRY_AFTER)
            .unwrap_or(default_retry)
            .min(DEFAULT_MAX_RETRY_AFTER);
        return Err(Failed::rate_limited(retry));
    }
    if fetched.status >= 500 {
        return Err(Failed(format!(
            "{provider}: upstream HTTP {}",
            fetched.status
        )));
    }
    if fetched.ok() {
        return Ok(true);
    }
    Ok(false)
}

/// Execute an outbound JSON request via `net_guard::Guard` with `User-Agent` and `Accept`
/// headers, translating HTTP 429 and 5xx errors via [`map_status_to_failed`] and 4xx to `Ok(None)`.
pub async fn fetch_json_with_ua(
    guard: &Guard,
    ask: Ask,
    user_agent: &str,
    provider: &str,
) -> Result<Option<Value>, Failed> {
    let fetched = guard
        .fetch(
            &ask.header("User-Agent", user_agent)
                .header("Accept", "application/json"),
        )
        .await
        .map_err(|r| Failed(format!("{provider}: guard refused: {r}")))?;

    if !map_status_to_failed(provider, &fetched, DEFAULT_RATE_LIMIT_RETRY)? {
        return Ok(None);
    }
    let parsed: Value = serde_json::from_slice(&fetched.bytes)
        .map_err(|e| Failed(format!("{provider}: invalid json: {e}")))?;
    Ok(Some(parsed))
}

/// Outcome of one item executed via [`fan_out_bounded`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FanOutOutcome<R> {
    /// Item finished within the per-item timeout.
    Completed(R),
    /// Item exceeded `per_item_timeout` and was aborted.
    TimedOut,
    /// Item task panicked or was cancelled.
    Failed,
}

impl<R> FanOutOutcome<R> {
    /// Extract the completed value, discarding timeouts and panics.
    #[must_use]
    pub fn into_ok(self) -> Option<R> {
        match self {
            Self::Completed(v) => Some(v),
            Self::TimedOut | Self::Failed => None,
        }
    }
}

/// Run an async operation over `items` with at most `max_concurrency` tasks executing in parallel
/// and each item bounded by `per_item_timeout`, returning outcomes in input order.
///
/// The concurrency semaphore permit is acquired before starting an item's timeout so queued items
/// do not time out while waiting for an earlier slot.
pub async fn fan_out_bounded<T, R, F, Fut>(
    items: impl IntoIterator<Item = T>,
    max_concurrency: usize,
    per_item_timeout: Duration,
    mut f: F,
) -> Vec<FanOutOutcome<R>>
where
    T: Send + 'static,
    R: Send + 'static,
    F: FnMut(T) -> Fut,
    Fut: Future<Output = R> + Send + 'static,
{
    let items: Vec<T> = items.into_iter().collect();
    if items.is_empty() {
        return Vec::new();
    }
    let count = items.len();
    let sem = Arc::new(Semaphore::new(max_concurrency.max(1)));
    let mut join_set = JoinSet::new();
    let mut results: Vec<Option<FanOutOutcome<R>>> = (0..count).map(|_| None).collect();

    for (idx, item) in items.into_iter().enumerate() {
        let Ok(permit) = Arc::clone(&sem).acquire_owned().await else {
            break;
        };
        let fut = f(item);
        join_set.spawn(async move {
            let _permit = permit;
            let outcome = match tokio::time::timeout(per_item_timeout, fut).await {
                Ok(val) => FanOutOutcome::Completed(val),
                Err(_) => FanOutOutcome::TimedOut,
            };
            (idx, outcome)
        });

        while let Some(joined) = join_set.try_join_next() {
            if let Ok((done_idx, outcome)) = joined {
                results[done_idx] = Some(outcome);
            }
        }
    }

    while let Some(joined) = join_set.join_next().await {
        if let Ok((done_idx, outcome)) = joined {
            results[done_idx] = Some(outcome);
        }
    }

    results
        .into_iter()
        .map(|slot| slot.unwrap_or(FanOutOutcome::Failed))
        .collect()
}

fn source_quality_tier(source: &FoundSource) -> u8 {
    match source.kind {
        AttemptKind::Hls => 5,
        AttemptKind::Dash => 4,
        AttemptKind::File => {
            let container = source
                .container
                .as_deref()
                .map(str::to_ascii_lowercase)
                .or_else(|| infer_container(&source.url));
            match container.as_deref() {
                Some("webm" | "ogg" | "ogv") => 1,
                Some("mp4" | "m4v" | "mov" | "mkv") | None => {
                    if source.height.unwrap_or(0) >= 720 {
                        3
                    } else {
                        2
                    }
                }
                Some(_) => 1,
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

/// Deduplicate `FoundSource` entries across providers by canonical URL and rank them by playable
/// quality (`Hls`/`Dash` >= high-res `File` MP4 >= lower-res MP4 >= `WebM`/`Ogg`), while
/// interleaving distinct provider groups within each quality tier so multi-source diversity is
/// preserved near the top.
#[must_use]
pub fn dedupe_and_rank_sources(sources: Vec<FoundSource>) -> Vec<FoundSource> {
    let mut deduped: Vec<FoundSource> = Vec::with_capacity(sources.len());
    let mut key_to_idx: HashMap<String, usize> = HashMap::with_capacity(sources.len());

    for src in sources {
        let key = canonical_url_key(&src.url);
        if let Some(&pos) = key_to_idx.get(&key) {
            if source_richness(&src) > source_richness(&deduped[pos]) {
                deduped[pos] = src;
            }
        } else {
            key_to_idx.insert(key, deduped.len());
            deduped.push(src);
        }
    }

    // First order by intrinsic playback quality to assign per-provider round-robin rank inside
    // each `(verified, quality_tier)` bucket.
    let mut indexed: Vec<(usize, FoundSource)> = deduped.into_iter().enumerate().collect();
    indexed.sort_by(|(idx_a, a), (idx_b, b)| {
        let key_a = (
            u8::from(a.verified),
            source_quality_tier(a),
            a.height.unwrap_or(0),
            u8::from(!a.audio.is_empty()),
            u8::from(a.key_system.is_none()),
        );
        let key_b = (
            u8::from(b.verified),
            source_quality_tier(b),
            b.height.unwrap_or(0),
            u8::from(!b.audio.is_empty()),
            u8::from(b.key_system.is_none()),
        );
        key_b.cmp(&key_a).then_with(|| idx_a.cmp(idx_b))
    });

    let mut group_counts_per_tier: HashMap<(bool, u8, String), usize> = HashMap::new();
    let mut ranked: Vec<(bool, u8, usize, u32, usize, FoundSource)> =
        Vec::with_capacity(indexed.len());
    for (orig_idx, src) in indexed {
        let tier = source_quality_tier(&src);
        let group_key = (src.verified, tier, src.group.trim().to_ascii_lowercase());
        let diversity_rank = {
            let count = group_counts_per_tier.entry(group_key).or_insert(0);
            let r = *count;
            *count += 1;
            r
        };
        let height = src.height.unwrap_or(0);
        let verified = src.verified;
        ranked.push((verified, tier, diversity_rank, height, orig_idx, src));
    }

    ranked.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.4.cmp(&b.4))
    });

    ranked.into_iter().map(|(_, _, _, _, _, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn normalize_and_candidate_queries_dedup_aliases() {
        assert_eq!(
            normalize_title("Night_of_the_Living_Dead_(1968)!"),
            "night of the living dead 1968"
        );
        assert_eq!(
            normalize_title("千と千尋の神隠し (2001)"),
            "千と千尋の神隠し 2001"
        );

        let queries = candidate_queries(
            "  Night of the Living Dead ",
            &[
                String::new(),
                "night of the living dead".to_owned(),
                "NIGHT-OF-THE-LIVING-DEAD".to_owned(),
                "Die Nacht der lebenden Toten".to_owned(),
                "  Die Nacht der lebenden Toten ".to_owned(),
                "   ".to_owned(),
            ],
        );
        assert_eq!(
            queries,
            vec![
                "Night of the Living Dead".to_owned(),
                "Die Nacht der lebenden Toten".to_owned(),
            ]
        );
    }

    #[test]
    fn titles_match_handles_aliases_single_words_and_cjk() {
        let aliases = vec![
            "Die Nacht der lebenden Toten".to_owned(),
            "千と千尋の神隠し".to_owned(),
        ];
        assert!(titles_match(
            "Night of the Living Dead",
            &aliases,
            "Night_of_the_Living_Dead_(1968)"
        ));
        assert!(titles_match(
            "Night of the Living Dead",
            &aliases,
            "Die Nacht der lebenden Toten 1080p"
        ));
        assert!(titles_match(
            "Spirited Away",
            &aliases,
            "千と千尋の神隠し (2001)"
        ));
        assert!(titles_match("Spring", &[], "Spring (2019)"));
        assert!(titles_match("Spring", &[], "Spring 4K"));
        assert!(titles_match("Dark", &[], "Dark S01E01"));
        assert!(!titles_match("Spring", &[], "Spring in Kargil"));
        assert!(!titles_match("Dark", &[], "Dark Knight"));
        assert!(!titles_match("Charge", &[], "Charge of the Light Brigade"));
    }

    #[test]
    fn trailer_and_clip_filter_checks_phrases_and_duration() {
        assert!(is_likely_trailer_or_clip(
            "Night of the Living Dead",
            "Night of the Living Dead - Official Trailer",
            Some(5000.0),
            Some(96),
        ));
        // Phrase present in requested title itself is NOT rejected as a trailer.
        assert!(!is_likely_trailer_or_clip(
            "Trailer Park Boys",
            "Trailer Park Boys S01E01",
            Some(1400.0),
            Some(22),
        ));
        // Short duration relative to expected runtime (96m -> floor 48m = 2880s).
        assert!(is_likely_trailer_or_clip(
            "Night of the Living Dead",
            "Night of the Living Dead (1968)",
            Some(120.0),
            Some(96),
        ));
        assert!(!is_likely_trailer_or_clip(
            "Night of the Living Dead",
            "Night of the Living Dead (1968)",
            Some(5700.0),
            Some(96),
        ));
        // Unknown duration does not trigger false rejection.
        assert!(!is_likely_trailer_or_clip(
            "Night of the Living Dead",
            "Night of the Living Dead (1968)",
            None,
            Some(96),
        ));
        // Default floor when runtime_min is None is 180s (or 60s for pre-1915).
        assert!(is_likely_trailer_or_clip(
            "Big Buck Bunny",
            "Big Buck Bunny",
            Some(90.0),
            None,
        ));
        let silent_req: FindRequest = serde_json::from_value(serde_json::json!({
            "title": "movie:99",
            "name": "A Trip to the Moon",
            "year": 1902,
            "budget_ms": 1000
        }))
        .unwrap();
        assert!(!is_likely_trailer_or_clip_for_request(
            &silent_req,
            "A Trip to the Moon (1902)",
            Some(90.0),
        ));
    }

    #[test]
    fn retry_after_parses_seconds_http_dates_and_caps() {
        let cap = Duration::from_secs(600);
        // 2015-10-21T07:28:00Z == 1445412480
        let now = UNIX_EPOCH + Duration::from_secs(1_445_412_480);

        assert_eq!(
            parse_retry_after_at(" 45 ", now, cap),
            Some(Duration::from_secs(45))
        );
        assert_eq!(
            parse_retry_after_at("0", now, cap),
            Some(Duration::from_secs(0))
        );
        assert_eq!(parse_retry_after_at("99999", now, cap), Some(cap));

        // IMF-fixdate: +120s -> 07:30:00
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 07:30:00 GMT", now, cap),
            Some(Duration::from_secs(120))
        );
        // IMF-fixdate past date -> 0s
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 07:20:00 GMT", now, cap),
            Some(Duration::from_secs(0))
        );
        // IMF-fixdate far future -> capped
        assert_eq!(
            parse_retry_after_at("Wed, 21 Oct 2015 10:00:00 GMT", now, cap),
            Some(cap)
        );
        // RFC 850 format (2015 -> 15)
        assert_eq!(
            parse_retry_after_at("Wednesday, 21-Oct-15 07:29:00 GMT", now, cap),
            Some(Duration::from_secs(60))
        );
        // asctime format
        assert_eq!(
            parse_retry_after_at("Wed Oct 21 07:28:30 2015", now, cap),
            Some(Duration::from_secs(30))
        );

        // Invalid inputs
        assert_eq!(parse_retry_after_at("", now, cap), None);
        assert_eq!(parse_retry_after_at("-10", now, cap), None);
        assert_eq!(parse_retry_after_at("not-a-date", now, cap), None);
        assert_eq!(
            parse_retry_after_at("Wed, 32 Oct 2015 07:28:00 GMT", now, cap),
            None
        );
    }

    #[test]
    fn status_mapping_handles_429_5xx_4xx_and_2xx() {
        let f429 = Fetched {
            status: 429,
            bytes: br#"{"retry_after": 19}"#.to_vec(),
        };
        let err = map_status_to_failed("prov", &f429, Duration::from_secs(60)).unwrap_err();
        assert_eq!(err.retry_after(), Some(Duration::from_secs(19)));

        let f503 = Fetched {
            status: 503,
            bytes: Vec::new(),
        };
        assert!(map_status_to_failed("prov", &f503, Duration::from_secs(60)).is_err());

        let f404 = Fetched {
            status: 404,
            bytes: Vec::new(),
        };
        assert!(!map_status_to_failed("prov", &f404, Duration::from_secs(60)).unwrap());

        let f200 = Fetched {
            status: 200,
            bytes: b"{}".to_vec(),
        };
        assert!(map_status_to_failed("prov", &f200, Duration::from_secs(60)).unwrap());
    }

    #[test]
    fn duration_and_media_hint_parsers() {
        assert_eq!(parse_duration_secs(&serde_json::json!(125.5)), Some(125.5));
        assert_eq!(
            parse_duration_secs(&serde_json::json!("01:36:12")),
            Some(5772.0)
        );
        assert_eq!(
            parse_duration_secs(&serde_json::json!("10:05")),
            Some(605.0)
        );
        assert_eq!(parse_duration_secs(&serde_json::json!(-5)), None);

        assert_eq!(
            infer_container("https://cdn.example/video.m3u8?token=abc").as_deref(),
            Some("hls")
        );
        assert_eq!(infer_container("manifest.mpd").as_deref(), Some("dash"));
        assert_eq!(infer_height("film_4k.mp4", None, None), Some(2160));
        assert_eq!(infer_height("film.mp4", Some(1920), None), Some(1080));
        assert_eq!(infer_height("film.mp4", Some(1920), Some(800)), Some(800));
    }

    #[tokio::test]
    async fn fan_out_bounded_enforces_concurrency_timeout_and_order() {
        let active = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));

        let items = vec![0u64, 1, 2, 3, 4, 5];
        let outcomes = fan_out_bounded(items, 2, Duration::from_millis(80), |idx| {
            let active = Arc::clone(&active);
            let max_seen = Arc::clone(&max_seen);
            async move {
                let now_active = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_seen.fetch_max(now_active, Ordering::SeqCst);
                if idx == 2 {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                } else {
                    tokio::time::sleep(Duration::from_millis(15)).await;
                }
                active.fetch_sub(1, Ordering::SeqCst);
                idx * 10
            }
        })
        .await;

        assert!(max_seen.load(Ordering::SeqCst) <= 2);
        assert_eq!(
            outcomes,
            vec![
                FanOutOutcome::Completed(0),
                FanOutOutcome::Completed(10),
                FanOutOutcome::TimedOut,
                FanOutOutcome::Completed(30),
                FanOutOutcome::Completed(40),
                FanOutOutcome::Completed(50),
            ]
        );
    }

    #[tokio::test]
    async fn fan_out_bounded_isolates_panics() {
        let outcomes = fan_out_bounded(
            vec![1u32, 2, 3],
            3,
            Duration::from_secs(1),
            |n| async move {
                assert!(n != 2, "boom");
                n
            },
        )
        .await;

        assert_eq!(
            outcomes,
            vec![
                FanOutOutcome::Completed(1),
                FanOutOutcome::Failed,
                FanOutOutcome::Completed(3),
            ]
        );
    }

    fn test_source(
        url: &str,
        kind: AttemptKind,
        group: &str,
        container: Option<&str>,
        height: Option<u32>,
        verified: bool,
    ) -> FoundSource {
        FoundSource {
            url: url.to_owned(),
            kind,
            group: group.to_owned(),
            headers: std::collections::BTreeMap::new(),
            verified,
            container: container.map(str::to_owned),
            height,
            audio: Vec::new(),
            key_system: None,
        }
    }

    #[test]
    fn dedupe_and_rank_sources_prefers_adaptive_and_high_res_mp4_while_preserving_diversity() {
        let sources = vec![
            test_source(
                "https://ia.example/film.ogv",
                AttemptKind::File,
                "ia",
                Some("ogg"),
                Some(480),
                true,
            ),
            test_source(
                "https://cdn.example/video.mp4?utm_source=feed",
                AttemptKind::File,
                "prov-a",
                None,
                Some(720),
                false,
            ),
            test_source(
                "https://cdn.example/video.mp4",
                AttemptKind::File,
                "prov-b",
                Some("mp4"),
                Some(1080),
                true,
            ),
            test_source(
                "https://broadcaster.example/master.m3u8",
                AttemptKind::Hls,
                "ard",
                Some("hls"),
                Some(720),
                true,
            ),
            test_source(
                "https://broadcaster.example/backup.m3u8",
                AttemptKind::Hls,
                "ard",
                Some("hls"),
                Some(1080),
                true,
            ),
            test_source(
                "https://other.example/live.m3u8",
                AttemptKind::Hls,
                "arte",
                Some("hls"),
                Some(720),
                true,
            ),
            test_source(
                "https://commons.example/film.webm",
                AttemptKind::File,
                "commons",
                Some("webm"),
                Some(1080),
                true,
            ),
            test_source(
                "https://commons.example/manifest.mpd",
                AttemptKind::Dash,
                "commons",
                Some("dash"),
                Some(1080),
                true,
            ),
            test_source(
                "https://ia.example/film_360p.mp4",
                AttemptKind::File,
                "ia",
                Some("mp4"),
                Some(360),
                true,
            ),
        ];

        let ranked = dedupe_and_rank_sources(sources);
        // 2 canonical duplicates merged into 1 -> 8 total unique sources.
        assert_eq!(ranked.len(), 8);

        let urls: Vec<&str> = ranked.iter().map(|s| s.url.as_str()).collect();
        // Top tier (HLS): one from `ard` (1080p) and one from `arte` (720p) before `ard`'s 2nd HLS!
        assert_eq!(urls[0], "https://broadcaster.example/backup.m3u8");
        assert_eq!(urls[1], "https://other.example/live.m3u8");
        assert_eq!(urls[2], "https://broadcaster.example/master.m3u8");
        // Next: DASH
        assert_eq!(urls[3], "https://commons.example/manifest.mpd");
        // Next: High-res MP4 (kept richer verified 1080p duplicate)
        assert_eq!(urls[4], "https://cdn.example/video.mp4");
        assert!(ranked[4].verified);
        assert_eq!(ranked[4].height, Some(1080));
        // Next: Lower-res MP4
        assert_eq!(urls[5], "https://ia.example/film_360p.mp4");
        // Next: WebM / Ogg (1080p WebM before 480p Ogg)
        assert_eq!(urls[6], "https://commons.example/film.webm");
        assert_eq!(urls[7], "https://ia.example/film.ogv");
    }
}
