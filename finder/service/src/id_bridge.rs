//! Reusable zero-extra-dependency cross-ID and multilingual AKA bridge for Finder packs:
//!
//! - [`CrossIds`] holding canonical external identifiers (`imdb_id`, `tmdb_id`, `tvdb_id`,
//!   `wikidata_qid`, `anilist_id`, `mal_id`, `ia_ids`, `commons_videos`) and deduplicated
//!   `aka_titles`.
//! - [`AnimeListIndex`] offline loader for the CC0/MIT `Fribb/anime-lists` (`anime-list-mini.json`)
//!   mapping between `tmdb`/`imdb`/`tvdb` and `anilist`/`mal`.
//! - Zero-auth JSON parsers, URL builders, and `net_guard::Guard` fetch helpers for Wikidata
//!   (`www.wikidata.org/w/api.php`), Cinemeta (`v3-cinemeta.strem.io`), and TVMaze
//!   (`api.tvmaze.com`).
//! - [`BridgeCache`] bounded in-memory TTL cache for positive and negative bridge lookups.

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use contract::TitleKind;
use contract::finder::FindRequest;
use net_guard::{Ask, Guard};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Failed;
use crate::pack_kit::{fetch_json_with_ua, normalize_title, titles_match};

/// Default base URL for the zero-auth Wikidata MediaWiki Action API.
pub const WIKIDATA_API_BASE: &str = "https://www.wikidata.org/w/api.php";

/// Default base URL for the zero-auth Stremio Cinemeta metadata addon.
pub const CINEMETA_BASE: &str = "https://v3-cinemeta.strem.io";

/// Default base URL for the zero-auth TVMaze API.
pub const TVMAZE_BASE: &str = "https://api.tvmaze.com";

/// Maximum offline anime-list JSON file size read into memory (64 MiB).
const MAX_ANIME_LIST_BYTES: u64 = 64 * 1024 * 1024;

/// Maximum number of unique multilingual AKA titles collected from Wikidata labels/aliases.
// Leave room for a distinct alternative even if every requested label exists.
const MAX_WIKIDATA_AKAS: usize = WIKIDATA_LANGS.len() + 1;

/// Multilingual language preference order for Wikidata labels and aliases.
const WIKIDATA_LANGS: &[&str] = &[
    "en", "de", "fr", "es", "it", "ja", "no", "sv", "ru", "ko", "zh", "pt", "nl", "pl", "uk", "tr",
    "ar", "hi", "el", "he",
];

const DEFAULT_BRIDGE_USER_AGENT: &str = "FinderIdBridge/1.0";

/// Cross-catalogue external identifiers and multilingual alias titles for one work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossIds {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imdb_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tvdb_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wikidata_qid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mal_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ia_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commons_videos: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aka_titles: Vec<String>,
}

impl CrossIds {
    /// True when no identifier and no AKA title is populated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.imdb_id.is_none()
            && self.tmdb_id.is_none()
            && self.tvdb_id.is_none()
            && self.wikidata_qid.is_none()
            && self.anilist_id.is_none()
            && self.mal_id.is_none()
            && self.ia_ids.is_empty()
            && self.commons_videos.is_empty()
            && self.aka_titles.is_empty()
    }

    /// Append an Internet Archive item identifier if non-empty and not already present.
    pub fn push_ia_id(&mut self, id: &str) {
        let trimmed = id.trim();
        if trimmed.is_empty() || self.ia_ids.iter().any(|existing| existing == trimmed) {
            return;
        }
        self.ia_ids.push(trimmed.to_owned());
    }

    /// Append a Wikimedia Commons video filename if non-empty and not already present.
    pub fn push_commons_video(&mut self, filename: &str) {
        let trimmed = filename.trim();
        if trimmed.is_empty()
            || self
                .commons_videos
                .iter()
                .any(|existing| existing == trimmed)
        {
            return;
        }
        self.commons_videos.push(trimmed.to_owned());
    }

    /// Append an alias title if non-empty and not already present (case/punctuation-insensitive).
    pub fn push_aka(&mut self, title: &str) {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return;
        }
        let key = aka_dedup_key(trimmed);
        if self
            .aka_titles
            .iter()
            .any(|existing| aka_dedup_key(existing) == key)
        {
            return;
        }
        self.aka_titles.push(trimmed.to_owned());
    }

    /// Fill any missing IDs from `other` and append deduplicated `ia_ids`, `commons_videos`, and
    /// `aka_titles`.
    pub fn merge(&mut self, other: &Self) {
        if self.imdb_id.is_none()
            && let Some(imdb) = other.imdb_id.as_deref().and_then(normalize_imdb_id)
        {
            self.imdb_id = Some(imdb);
        }
        if self.tmdb_id.is_none() {
            self.tmdb_id = other.tmdb_id.filter(|&id| id > 0);
        }
        if self.tvdb_id.is_none() {
            self.tvdb_id = other.tvdb_id.filter(|&id| id > 0);
        }
        if self.wikidata_qid.is_none()
            && let Some(qid) = other
                .wikidata_qid
                .as_deref()
                .and_then(normalize_wikidata_qid)
        {
            self.wikidata_qid = Some(qid);
        }
        if self.anilist_id.is_none() {
            self.anilist_id = other.anilist_id.filter(|&id| id > 0);
        }
        if self.mal_id.is_none() {
            self.mal_id = other.mal_id.filter(|&id| id > 0);
        }
        for ia in &other.ia_ids {
            self.push_ia_id(ia);
        }
        for video in &other.commons_videos {
            self.push_commons_video(video);
        }
        for aka in &other.aka_titles {
            self.push_aka(aka);
        }
    }
}

fn aka_dedup_key(s: &str) -> String {
    let norm = normalize_title(s);
    if norm.is_empty() {
        s.trim().to_lowercase()
    } else {
        norm
    }
}

/// Normalize an IMDb identifier (e.g. `" TT0063350 "` -> `Some("tt0063350")`).
#[must_use]
pub fn normalize_imdb_id(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let digits = lower.strip_prefix("tt")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(lower)
}

/// Normalize a Wikidata QID (e.g. `" q42 "` -> `Some("Q42")`).
#[must_use]
pub fn normalize_wikidata_qid(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let digits = trimmed
        .strip_prefix('Q')
        .or_else(|| trimmed.strip_prefix('q'))?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("Q{digits}"))
}

fn json_u64_lenient(v: Option<&Value>) -> Option<u64> {
    let val = v?;
    if let Some(n) = val.as_u64() {
        return (n > 0).then_some(n);
    }
    val.as_str()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
}

fn parse_year_prefix(s: &str) -> Option<u32> {
    let prefix: String = s.trim().chars().take(4).collect();
    if prefix.len() == 4 && prefix.chars().all(|c| c.is_ascii_digit()) {
        prefix.parse().ok()
    } else {
        None
    }
}

fn years_compatible(a: Option<u32>, b: Option<u32>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.abs_diff(y) <= 2,
        _ => true,
    }
}

fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

#[derive(Clone, Debug)]
struct AnimeEntry {
    ids: CrossIds,
    is_movie: Option<bool>,
}

/// Offline bidirectional index over the CC0/MIT `Fribb/anime-lists` (`anime-list-mini.json`)
/// dataset mapping `tmdb`/`imdb`/`tvdb` <-> `anilist`/`mal`.
#[derive(Clone, Debug, Default)]
pub struct AnimeListIndex {
    entries: Vec<AnimeEntry>,
    by_tmdb: HashMap<u64, Vec<usize>>,
    by_imdb: HashMap<String, Vec<usize>>,
    by_tvdb: HashMap<u64, Vec<usize>>,
    by_anilist: HashMap<u64, Vec<usize>>,
    by_mal: HashMap<u64, Vec<usize>>,
}

impl AnimeListIndex {
    /// Load and index a `Fribb/anime-lists` JSON array from disk (capped at 64 MiB).
    ///
    /// # Errors
    /// Returns an error string if the file cannot be read, exceeds the size cap, or contains
    /// invalid JSON.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("anime-list stat {}: {e}", path.display()))?;
        if meta.len() > MAX_ANIME_LIST_BYTES {
            return Err(format!(
                "anime-list {} exceeds {} byte limit",
                path.display(),
                MAX_ANIME_LIST_BYTES
            ));
        }
        let bytes =
            std::fs::read(path).map_err(|e| format!("anime-list read {}: {e}", path.display()))?;
        Self::from_json_bytes(&bytes)
    }

    /// Parse and index a `Fribb/anime-lists` JSON array from UTF-8 bytes.
    ///
    /// # Errors
    /// Returns an error string if the JSON is malformed or not a top-level array.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let raw_entries: Vec<Value> =
            serde_json::from_slice(bytes).map_err(|e| format!("anime-list invalid json: {e}"))?;
        let mut index = Self {
            entries: Vec::with_capacity(raw_entries.len()),
            ..Self::default()
        };

        for item in raw_entries {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let mut ids = CrossIds {
                imdb_id: obj
                    .get("imdb_id")
                    .and_then(Value::as_str)
                    .and_then(normalize_imdb_id),
                tmdb_id: json_u64_lenient(obj.get("themoviedb_id")),
                tvdb_id: json_u64_lenient(obj.get("thetvdb_id")),
                wikidata_qid: obj
                    .get("wikidata_id")
                    .and_then(Value::as_str)
                    .and_then(normalize_wikidata_qid),
                anilist_id: json_u64_lenient(obj.get("anilist_id")),
                mal_id: json_u64_lenient(obj.get("mal_id")),
                ..CrossIds::default()
            };
            if let Some(title) = obj.get("title").and_then(Value::as_str) {
                ids.push_aka(title);
            }
            if let Some(syns) = obj.get("synonyms").and_then(Value::as_array) {
                for syn in syns.iter().filter_map(Value::as_str) {
                    ids.push_aka(syn);
                }
            }
            if ids.is_empty() {
                continue;
            }
            let is_movie = obj.get("type").and_then(Value::as_str).and_then(|kind| {
                let upper = kind.trim().to_ascii_uppercase();
                match upper.as_str() {
                    "MOVIE" => Some(true),
                    "TV" | "OVA" | "ONA" | "SPECIAL" => Some(false),
                    _ => None,
                }
            });

            let pos = index.entries.len();
            if let Some(tmdb) = ids.tmdb_id {
                index.by_tmdb.entry(tmdb).or_default().push(pos);
            }
            if let Some(ref imdb) = ids.imdb_id {
                index.by_imdb.entry(imdb.clone()).or_default().push(pos);
            }
            if let Some(tvdb) = ids.tvdb_id {
                index.by_tvdb.entry(tvdb).or_default().push(pos);
            }
            if let Some(anilist) = ids.anilist_id {
                index.by_anilist.entry(anilist).or_default().push(pos);
            }
            if let Some(mal) = ids.mal_id {
                index.by_mal.entry(mal).or_default().push(pos);
            }
            index.entries.push(AnimeEntry { ids, is_movie });
        }
        Ok(index)
    }

    /// Parse and index a `Fribb/anime-lists` JSON array from a string.
    ///
    /// # Errors
    /// Returns an error string if the JSON is malformed or not a top-level array.
    pub fn from_json_str(json: &str) -> Result<Self, String> {
        Self::from_json_bytes(json.as_bytes())
    }

    /// Number of indexed mapping rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when zero mapping rows are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn merge_indices(&self, indices: &[usize], is_movie: Option<bool>) -> Option<CrossIds> {
        let mut out = CrossIds::default();
        let mut matched_any = false;
        // Prefer rows matching the requested media kind first, then merge remaining matches.
        for pass_exact_kind in [true, false] {
            for &idx in indices {
                let entry = &self.entries[idx];
                let kind_matches = match (is_movie, entry.is_movie) {
                    (Some(req_movie), Some(entry_movie)) => req_movie == entry_movie,
                    _ => true,
                };
                if pass_exact_kind && !kind_matches {
                    continue;
                }
                if !pass_exact_kind && is_movie.is_some() && !kind_matches {
                    continue;
                }
                out.merge(&entry.ids);
                matched_any = true;
            }
            if matched_any {
                break;
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Resolve cross IDs from a TMDB ID, optionally filtering by movie (`Some(true)`) vs series (`Some(false)`).
    #[must_use]
    pub fn lookup_by_tmdb(&self, tmdb_id: u64, is_movie: Option<bool>) -> Option<CrossIds> {
        let indices = self.by_tmdb.get(&tmdb_id)?;
        self.merge_indices(indices, is_movie)
    }

    /// Resolve cross IDs from an IMDb ID (e.g. `"tt0388629"`).
    #[must_use]
    pub fn lookup_by_imdb(&self, imdb_id: &str) -> Option<CrossIds> {
        let norm = normalize_imdb_id(imdb_id)?;
        let indices = self.by_imdb.get(&norm)?;
        self.merge_indices(indices, None)
    }

    /// Resolve cross IDs from a TheTVDB ID.
    #[must_use]
    pub fn lookup_by_tvdb(&self, tvdb_id: u64) -> Option<CrossIds> {
        let indices = self.by_tvdb.get(&tvdb_id)?;
        self.merge_indices(indices, None)
    }

    /// Resolve cross IDs from an AniList ID.
    #[must_use]
    pub fn lookup_by_anilist(&self, anilist_id: u64) -> Option<CrossIds> {
        let indices = self.by_anilist.get(&anilist_id)?;
        self.merge_indices(indices, None)
    }

    /// Resolve cross IDs from a MyAnimeList (MAL) ID.
    #[must_use]
    pub fn lookup_by_mal(&self, mal_id: u64) -> Option<CrossIds> {
        let indices = self.by_mal.get(&mal_id)?;
        self.merge_indices(indices, None)
    }

    /// Resolve cross IDs for a [`FindRequest`] using its `imdb_id` and `TitleKey` (`movie:<tmdb>` or `tv:<tmdb>`).
    #[must_use]
    pub fn resolve_request(&self, request: &FindRequest) -> Option<CrossIds> {
        let mut out = CrossIds::default();
        if let Some(imdb) = request.imdb_id.as_deref()
            && let Some(found) = self.lookup_by_imdb(imdb)
        {
            out.merge(&found);
        }
        let is_movie = Some(request.title.kind() == TitleKind::Movie);
        if let Some(found) = self.lookup_by_tmdb(u64::from(request.title.id()), is_movie) {
            out.merge(&found);
        }
        (!out.is_empty()).then_some(out)
    }
}

/// Map [`TitleKind`] to Cinemeta's path segment (`"movie"` or `"series"`).
#[must_use]
pub const fn cinemeta_media_type(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Tv => "series",
        _ => "movie",
    }
}

/// Build a Cinemeta `/meta/{type}/{id}.json` URL against [`CINEMETA_BASE`].
#[must_use]
pub fn cinemeta_meta_url(kind: TitleKind, id: &str) -> String {
    cinemeta_meta_url_with_base(CINEMETA_BASE, kind, id)
}

/// Build a Cinemeta `/meta/{type}/{id}.json` URL against a custom base URL.
#[must_use]
pub fn cinemeta_meta_url_with_base(base: &str, kind: TitleKind, id: &str) -> String {
    let base = base.trim_end_matches('/');
    let kind_seg = cinemeta_media_type(kind);
    let id_seg = encode_uri_component(id.trim());
    format!("{base}/meta/{kind_seg}/{id_seg}.json")
}

/// Build a Cinemeta `/catalog/{type}/top/search={query}.json` URL against [`CINEMETA_BASE`].
#[must_use]
pub fn cinemeta_search_url(kind: TitleKind, query: &str) -> String {
    cinemeta_search_url_with_base(CINEMETA_BASE, kind, query)
}

/// Build a Cinemeta `/catalog/{type}/top/search={query}.json` URL against a custom base URL.
#[must_use]
pub fn cinemeta_search_url_with_base(base: &str, kind: TitleKind, query: &str) -> String {
    let base = base.trim_end_matches('/');
    let kind_seg = cinemeta_media_type(kind);
    let q_seg = encode_uri_component(query.trim());
    format!("{base}/catalog/{kind_seg}/top/search={q_seg}.json")
}

fn extract_cinemeta_obj(meta: &Value) -> Option<CrossIds> {
    let obj = meta.as_object()?;
    let mut ids = CrossIds {
        imdb_id: obj
            .get("imdb_id")
            .or_else(|| obj.get("id"))
            .and_then(Value::as_str)
            .and_then(normalize_imdb_id),
        tmdb_id: json_u64_lenient(obj.get("moviedb_id")),
        ..CrossIds::default()
    };
    for key in ["name", "original_title", "originalName"] {
        if let Some(name) = obj.get(key).and_then(Value::as_str) {
            ids.push_aka(name);
        }
    }
    if let Some(aliases) = obj.get("aliases").and_then(Value::as_array) {
        for alias in aliases.iter().filter_map(Value::as_str) {
            ids.push_aka(alias);
        }
    }
    (!ids.is_empty()).then_some(ids)
}

/// Parse a Cinemeta `/meta/{type}/{id}.json` payload into [`CrossIds`].
#[must_use]
pub fn parse_cinemeta_meta(value: &Value) -> Option<CrossIds> {
    let meta = value.get("meta")?;
    extract_cinemeta_obj(meta)
}

/// Parse a Cinemeta `/catalog/{type}/top/search=....json` payload, selecting the first entry
/// matching `target_name` (including aliases) and compatible with `target_year` (±2 years).
#[must_use]
pub fn parse_cinemeta_catalog(
    value: &Value,
    target_name: &str,
    target_year: Option<u32>,
) -> Option<CrossIds> {
    let metas = value.get("metas").and_then(Value::as_array)?;
    for entry in metas {
        let Some(ids) = extract_cinemeta_obj(entry) else {
            continue;
        };
        let entry_year = entry
            .get("year")
            .and_then(Value::as_u64)
            .and_then(|y| u32::try_from(y).ok())
            .or_else(|| {
                entry
                    .get("releaseInfo")
                    .and_then(Value::as_str)
                    .and_then(parse_year_prefix)
            });
        if !years_compatible(target_year, entry_year) {
            continue;
        }
        let matches = ids
            .aka_titles
            .iter()
            .any(|cand| titles_match(target_name, &[], cand));
        if matches {
            return Some(ids);
        }
    }
    None
}

/// Build a TVMaze `/singlesearch/shows?q={query}` URL against [`TVMAZE_BASE`].
#[must_use]
pub fn tvmaze_singlesearch_url(query: &str) -> String {
    tvmaze_singlesearch_url_with_base(TVMAZE_BASE, query)
}

/// Build a TVMaze `/singlesearch/shows?q={query}` URL against a custom base URL.
#[must_use]
pub fn tvmaze_singlesearch_url_with_base(base: &str, query: &str) -> String {
    let base = base.trim_end_matches('/');
    let q = encode_uri_component(query.trim());
    format!("{base}/singlesearch/shows?q={q}")
}

/// Build a TVMaze `/search/shows?q={query}` URL against [`TVMAZE_BASE`].
#[must_use]
pub fn tvmaze_search_url(query: &str) -> String {
    tvmaze_search_url_with_base(TVMAZE_BASE, query)
}

/// Build a TVMaze `/search/shows?q={query}` URL against a custom base URL.
#[must_use]
pub fn tvmaze_search_url_with_base(base: &str, query: &str) -> String {
    let base = base.trim_end_matches('/');
    let q = encode_uri_component(query.trim());
    format!("{base}/search/shows?q={q}")
}

/// Parse a TVMaze show object (`singlesearch/shows` or `shows/{id}`) into [`CrossIds`].
#[must_use]
pub fn parse_tvmaze_show(value: &Value) -> Option<CrossIds> {
    let obj = value.as_object()?;
    let externals = obj.get("externals").and_then(Value::as_object);
    let mut ids = CrossIds {
        imdb_id: externals
            .and_then(|e| e.get("imdb"))
            .and_then(Value::as_str)
            .and_then(normalize_imdb_id),
        tvdb_id: externals.and_then(|e| json_u64_lenient(e.get("thetvdb"))),
        ..CrossIds::default()
    };
    if let Some(name) = obj.get("name").and_then(Value::as_str) {
        ids.push_aka(name);
    }
    if let Some(akas) = obj
        .get("_embedded")
        .and_then(|e| e.get("akas"))
        .and_then(Value::as_array)
    {
        for aka in akas {
            if let Some(name) = aka.get("name").and_then(Value::as_str) {
                ids.push_aka(name);
            }
        }
    }
    (!ids.is_empty()).then_some(ids)
}

/// Parse a TVMaze `/search/shows?q=...` array, picking the first show matching `target_name`
/// and `target_year` (±2 years).
#[must_use]
pub fn parse_tvmaze_search_results(
    value: &Value,
    target_name: &str,
    target_year: Option<u32>,
) -> Option<CrossIds> {
    let items = value.as_array()?;
    for item in items {
        let Some(show) = item.get("show") else {
            continue;
        };
        let Some(ids) = parse_tvmaze_show(show) else {
            continue;
        };
        let premiered_year = show
            .get("premiered")
            .and_then(Value::as_str)
            .and_then(parse_year_prefix);
        if !years_compatible(target_year, premiered_year) {
            continue;
        }
        let matches = ids
            .aka_titles
            .iter()
            .any(|cand| titles_match(target_name, &[], cand));
        if matches {
            return Some(ids);
        }
    }
    None
}

/// Fetch Cinemeta metadata for `kind` and `id` through `guard`.
pub async fn fetch_cinemeta_meta(
    guard: &Guard,
    kind: TitleKind,
    id: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    fetch_cinemeta_meta_with_base(guard, CINEMETA_BASE, kind, id, user_agent).await
}

/// Fetch Cinemeta metadata from a custom base URL through `guard`.
pub async fn fetch_cinemeta_meta_with_base(
    guard: &Guard,
    base: &str,
    kind: TitleKind,
    id: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    let url = cinemeta_meta_url_with_base(base, kind, id);
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BRIDGE_USER_AGENT
    } else {
        user_agent
    };
    let Some(json) = fetch_json_with_ua(guard, Ask::get(&url), ua, "cinemeta").await? else {
        return Ok(None);
    };
    Ok(parse_cinemeta_meta(&json))
}

/// Search Cinemeta catalog by title through `guard`.
pub async fn fetch_cinemeta_search(
    guard: &Guard,
    kind: TitleKind,
    name: &str,
    year: Option<u32>,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    fetch_cinemeta_search_with_base(guard, CINEMETA_BASE, kind, name, year, user_agent).await
}

/// Search Cinemeta catalog by title from a custom base URL through `guard`.
pub async fn fetch_cinemeta_search_with_base(
    guard: &Guard,
    base: &str,
    kind: TitleKind,
    name: &str,
    year: Option<u32>,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    if name.trim().is_empty() {
        return Ok(None);
    }
    let url = cinemeta_search_url_with_base(base, kind, name);
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BRIDGE_USER_AGENT
    } else {
        user_agent
    };
    let Some(json) = fetch_json_with_ua(guard, Ask::get(&url), ua, "cinemeta").await? else {
        return Ok(None);
    };
    Ok(parse_cinemeta_catalog(&json, name, year))
}

/// Query TVMaze `/singlesearch/shows?q=...` through `guard`.
pub async fn fetch_tvmaze_singlesearch(
    guard: &Guard,
    query: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    fetch_tvmaze_singlesearch_with_base(guard, TVMAZE_BASE, query, user_agent).await
}

/// Query TVMaze `/singlesearch/shows?q=...` from a custom base URL through `guard`.
pub async fn fetch_tvmaze_singlesearch_with_base(
    guard: &Guard,
    base: &str,
    query: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    if query.trim().is_empty() {
        return Ok(None);
    }
    let url = tvmaze_singlesearch_url_with_base(base, query);
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BRIDGE_USER_AGENT
    } else {
        user_agent
    };
    let Some(json) = fetch_json_with_ua(guard, Ask::get(&url), ua, "tvmaze").await? else {
        return Ok(None);
    };
    Ok(parse_tvmaze_show(&json))
}

/// Build a Wikidata `action=wbsearchentities` URL against [`WIKIDATA_API_BASE`].
#[must_use]
pub fn wikidata_search_url(query: &str, limit: usize) -> String {
    wikidata_search_url_with_base(WIKIDATA_API_BASE, query, limit)
}

/// Build a Wikidata `action=wbsearchentities` URL against a custom base URL.
#[must_use]
pub fn wikidata_search_url_with_base(base: &str, query: &str, limit: usize) -> String {
    let base = base.trim_end_matches('/');
    let capped = limit.clamp(1, 10);
    let q = encode_uri_component(query.trim());
    format!(
        "{base}?action=wbsearchentities&format=json&language=en&uselang=en&type=item&limit={capped}&search={q}"
    )
}

/// Build a Wikidata `action=wbgetentities` URL for `qids` against [`WIKIDATA_API_BASE`].
#[must_use]
pub fn wikidata_entities_url(qids: &[&str]) -> String {
    wikidata_entities_url_with_base(WIKIDATA_API_BASE, qids)
}

/// Build a Wikidata `action=wbgetentities` URL for `qids` against a custom base URL.
#[must_use]
pub fn wikidata_entities_url_with_base(base: &str, qids: &[&str]) -> String {
    let base = base.trim_end_matches('/');
    let joined_ids = qids
        .iter()
        .filter_map(|raw| normalize_wikidata_qid(raw))
        .collect::<Vec<_>>()
        .join("%7C");
    let langs = WIKIDATA_LANGS.join("%7C");
    format!(
        "{base}?action=wbgetentities&format=json&props=labels%7Caliases%7Cclaims&languages={langs}&ids={joined_ids}"
    )
}

/// Extract candidate QIDs from a Wikidata `wbsearchentities` response, prioritizing entries whose
/// descriptions indicate screen works (film/TV/anime/documentary).
#[must_use]
pub fn parse_wikidata_search_qids(value: &Value, max_qids: usize) -> Vec<String> {
    let Some(items) = value.get("search").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut prioritized = Vec::new();
    let mut fallback = Vec::new();
    for item in items {
        let Some(qid) = item
            .get("id")
            .and_then(Value::as_str)
            .and_then(normalize_wikidata_qid)
        else {
            continue;
        };
        let desc = item
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let screen_hint = desc.contains("film")
            || desc.contains("movie")
            || desc.contains("television")
            || desc.contains("tv series")
            || desc.contains("miniseries")
            || desc.contains("anime")
            || desc.contains("documentary")
            || desc.contains("animated");
        if screen_hint {
            if !prioritized.contains(&qid) {
                prioritized.push(qid);
            }
        } else if !fallback.contains(&qid) {
            fallback.push(qid);
        }
    }
    prioritized.extend(fallback);
    prioritized.truncate(max_qids.max(1));
    prioritized
}

fn wikidata_claim_strings(claims: &serde_json::Map<String, Value>, prop: &str) -> Vec<String> {
    let Some(arr) = claims.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for stmt in arr {
        let snak = stmt.get("mainsnak");
        if snak.and_then(|s| s.get("snaktype")).and_then(Value::as_str) == Some("novalue") {
            continue;
        }
        if let Some(s) = snak
            .and_then(|s| s.get("datavalue"))
            .and_then(|dv| dv.get("value"))
            .and_then(Value::as_str)
        {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
    }
    out
}

fn wikidata_claim_entity_qids(claims: &serde_json::Map<String, Value>, prop: &str) -> Vec<String> {
    let Some(arr) = claims.get(prop).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for stmt in arr {
        if let Some(qid) = stmt
            .get("mainsnak")
            .and_then(|s| s.get("datavalue"))
            .and_then(|dv| dv.get("value"))
            .and_then(|v| v.get("id"))
            .and_then(Value::as_str)
            .and_then(normalize_wikidata_qid)
        {
            out.push(qid);
        }
    }
    out
}

fn wikidata_claim_year(claims: &serde_json::Map<String, Value>, prop: &str) -> Option<u32> {
    let arr = claims.get(prop)?.as_array()?;
    for stmt in arr {
        let time_str = stmt
            .get("mainsnak")
            .and_then(|s| s.get("datavalue"))
            .and_then(|dv| dv.get("value"))
            .and_then(|v| v.get("time"))
            .and_then(Value::as_str);
        if let Some(raw) = time_str {
            let trimmed = raw.trim().trim_start_matches('+');
            if let Some(year) = parse_year_prefix(trimmed) {
                return Some(year);
            }
        }
    }
    None
}

/// True when Wikidata `P31` (instance of) or screen-specific claims indicate a film, TV series,
/// anime, or documentary work rather than a person, city, book, or unrelated entity.
fn is_screen_media_entity(claims: &serde_json::Map<String, Value>, ids: &CrossIds) -> bool {
    const SCREEN_P31: &[&str] = &[
        "Q11424",    // film
        "Q24862",    // short film
        "Q202866",   // animated film
        "Q29168811", // animated feature film
        "Q506240",   // television film
        "Q24869",    // feature film
        "Q226730",   // silent film
        "Q93204",    // documentary film
        "Q4164344",  // documentary
        "Q5398426",  // television series
        "Q15416",    // television program
        "Q1259759",  // miniseries
        "Q21191270", // television series episode
        "Q581714",   // animated series
        "Q63952888", // anime television series
        "Q1107",     // anime
        "Q20650540", // anime film
        "Q1047299",  // OVA
        "Q220898",   // ONA
        "Q526877",   // web series
    ];
    const NON_SCREEN_P31: &[&str] = &[
        "Q5",       // human
        "Q515",     // city
        "Q7725634", // literary work
        "Q571",     // book
        "Q482994",  // album
        "Q7366",    // song
        "Q7889",    // video game
        "Q215380",  // musical group
    ];

    let p31 = wikidata_claim_entity_qids(claims, "P31");
    if p31.iter().any(|qid| SCREEN_P31.contains(&qid.as_str())) {
        return true;
    }
    if p31.iter().any(|qid| NON_SCREEN_P31.contains(&qid.as_str())) {
        return false;
    }
    ids.imdb_id.is_some() || ids.tmdb_id.is_some() || ids.tvdb_id.is_some()
}

/// Parse a single Wikidata entity JSON object (`entities[qid]`) into [`CrossIds`], returning `None`
/// if the entity is missing or not a screen media work (film/TV/anime/documentary).
#[must_use]
pub fn parse_wikidata_entity(qid_hint: &str, entity: &Value) -> Option<CrossIds> {
    let obj = entity.as_object()?;
    if obj.get("missing").is_some() {
        return None;
    }
    let qid = obj
        .get("id")
        .and_then(Value::as_str)
        .and_then(normalize_wikidata_qid)
        .or_else(|| normalize_wikidata_qid(qid_hint))?;
    let claims = obj.get("claims").and_then(Value::as_object)?;

    let imdb_id = wikidata_claim_strings(claims, "P345")
        .into_iter()
        .find_map(|s| normalize_imdb_id(&s));
    let tmdb_id = wikidata_claim_strings(claims, "P4947")
        .into_iter()
        .chain(wikidata_claim_strings(claims, "P4983"))
        .find_map(|s| s.parse::<u64>().ok().filter(|&n| n > 0));
    let tvdb_id = wikidata_claim_strings(claims, "P4835")
        .into_iter()
        .find_map(|s| s.parse::<u64>().ok().filter(|&n| n > 0));

    let mut ids = CrossIds {
        imdb_id,
        tmdb_id,
        tvdb_id,
        wikidata_qid: Some(qid),
        ..CrossIds::default()
    };

    if !is_screen_media_entity(claims, &ids) {
        return None;
    }

    for ia in wikidata_claim_strings(claims, "P724") {
        ids.push_ia_id(&ia);
    }
    for vid in wikidata_claim_strings(claims, "P10") {
        ids.push_commons_video(&vid);
    }

    if let Some(labels) = obj.get("labels").and_then(Value::as_object) {
        for lang in WIKIDATA_LANGS {
            if ids.aka_titles.len() >= MAX_WIKIDATA_AKAS {
                break;
            }
            if let Some(val) = labels
                .get(*lang)
                .and_then(|l| l.get("value"))
                .and_then(Value::as_str)
            {
                ids.push_aka(val);
            }
        }
    }
    if let Some(aliases) = obj.get("aliases").and_then(Value::as_object) {
        for lang in WIKIDATA_LANGS {
            if ids.aka_titles.len() >= MAX_WIKIDATA_AKAS {
                break;
            }
            if let Some(arr) = aliases.get(*lang).and_then(Value::as_array) {
                for entry in arr {
                    if ids.aka_titles.len() >= MAX_WIKIDATA_AKAS {
                        break;
                    }
                    if let Some(val) = entry.get("value").and_then(Value::as_str) {
                        ids.push_aka(val);
                    }
                }
            }
        }
    }

    Some(ids)
}

/// Select and parse the best matching screen-media entity from a `wbgetentities` JSON response.
#[must_use]
pub fn parse_wikidata_entities(
    value: &Value,
    ordered_qids: &[String],
    target_name: Option<&str>,
    target_year: Option<u32>,
) -> Option<CrossIds> {
    let entities = value.get("entities").and_then(Value::as_object)?;
    let mut best: Option<(u8, CrossIds)> = None;

    for qid in ordered_qids {
        let Some(entity) = entities.get(qid) else {
            continue;
        };
        let Some(ids) = parse_wikidata_entity(qid, entity) else {
            continue;
        };
        let claims = entity.get("claims").and_then(Value::as_object);
        let pub_year = claims.and_then(|c| wikidata_claim_year(c, "P577"));
        if !years_compatible(target_year, pub_year) {
            continue;
        }
        let title_matches = target_name.is_none_or(|name| {
            ids.aka_titles.is_empty()
                || ids
                    .aka_titles
                    .iter()
                    .any(|aka| titles_match(name, &[], aka))
        });
        if !title_matches {
            continue;
        }
        let richness = u8::from(ids.imdb_id.is_some())
            + u8::from(ids.tmdb_id.is_some())
            + u8::from(!ids.ia_ids.is_empty())
            + u8::from(!ids.commons_videos.is_empty());
        if best.as_ref().is_none_or(|(score, _)| richness > *score) {
            best = Some((richness, ids));
        }
    }

    best.map(|(_, ids)| ids)
}

/// Fetch one Wikidata entity by QID through `guard` using [`WIKIDATA_API_BASE`].
pub async fn fetch_wikidata_entity(
    guard: &Guard,
    qid: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    fetch_wikidata_entity_with_base(guard, WIKIDATA_API_BASE, qid, user_agent).await
}

/// Fetch one Wikidata entity by QID from a custom base URL through `guard`.
pub async fn fetch_wikidata_entity_with_base(
    guard: &Guard,
    base: &str,
    qid: &str,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    let Some(norm_qid) = normalize_wikidata_qid(qid) else {
        return Ok(None);
    };
    let url = wikidata_entities_url_with_base(base, &[&norm_qid]);
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BRIDGE_USER_AGENT
    } else {
        user_agent
    };
    let Some(json) = fetch_json_with_ua(guard, Ask::get(&url), ua, "wikidata").await? else {
        return Ok(None);
    };
    let Some(entity) = json
        .get("entities")
        .and_then(Value::as_object)
        .and_then(|map| map.get(&norm_qid))
    else {
        return Ok(None);
    };
    Ok(parse_wikidata_entity(&norm_qid, entity))
}

/// Search Wikidata via `wbsearchentities` and enrich the top matching screen-media entity via
/// `wbgetentities` through `guard` using [`WIKIDATA_API_BASE`].
pub async fn search_wikidata_and_enrich(
    guard: &Guard,
    query: &str,
    year: Option<u32>,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    search_wikidata_and_enrich_with_base(guard, WIKIDATA_API_BASE, query, year, user_agent).await
}

/// Search Wikidata and enrich the top matching screen-media entity from a custom base URL.
pub async fn search_wikidata_and_enrich_with_base(
    guard: &Guard,
    base: &str,
    query: &str,
    year: Option<u32>,
    user_agent: &str,
) -> Result<Option<CrossIds>, Failed> {
    if query.trim().is_empty() {
        return Ok(None);
    }
    let ua = if user_agent.trim().is_empty() {
        DEFAULT_BRIDGE_USER_AGENT
    } else {
        user_agent
    };
    let search_url = wikidata_search_url_with_base(base, query, 10);
    let Some(search_json) =
        fetch_json_with_ua(guard, Ask::get(&search_url), ua, "wikidata").await?
    else {
        return Ok(None);
    };
    let qids = parse_wikidata_search_qids(&search_json, 10);
    if qids.is_empty() {
        return Ok(None);
    }
    let qid_refs: Vec<&str> = qids.iter().map(String::as_str).collect();
    let entities_url = wikidata_entities_url_with_base(base, &qid_refs);
    let Some(entities_json) =
        fetch_json_with_ua(guard, Ask::get(&entities_url), ua, "wikidata").await?
    else {
        return Ok(None);
    };
    Ok(parse_wikidata_entities(
        &entities_json,
        &qids,
        Some(query),
        year,
    ))
}

#[derive(Clone, Debug)]
struct BridgeCacheEntry {
    value: Option<CrossIds>,
    stored_at: Instant,
    expires_at: Instant,
}

/// Bounded, thread-safe in-memory TTL cache for cross-ID bridge lookups.
pub struct BridgeCache {
    ttl: Duration,
    negative_ttl: Duration,
    max_entries: usize,
    entries: Mutex<HashMap<String, BridgeCacheEntry>>,
}

impl Default for BridgeCache {
    fn default() -> Self {
        Self::new(Duration::from_secs(3600), Duration::from_secs(300), 4096)
    }
}

impl BridgeCache {
    /// Create a bounded TTL cache (`ttl` for hits, `negative_ttl` for `None` misses).
    #[must_use]
    pub fn new(ttl: Duration, negative_ttl: Duration, max_entries: usize) -> Self {
        Self {
            ttl,
            negative_ttl,
            max_entries,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Build a normalized cache key for `(namespace, query)`.
    #[must_use]
    pub fn canonical_key(namespace: &str, query: &str) -> String {
        format!(
            "{}:{}",
            namespace.trim().to_ascii_lowercase(),
            query.trim().to_lowercase()
        )
    }

    /// Look up a cached entry.
    ///
    /// Returns `None` when absent or expired, `Some(Some(ids))` on positive hit, and
    /// `Some(None)` on negative-cached miss.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<Option<CrossIds>> {
        if self.max_entries == 0 || (self.ttl.is_zero() && self.negative_ttl.is_zero()) {
            return None;
        }
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        if let Some(entry) = entries.get(key) {
            if entry.expires_at > now {
                return Some(entry.value.clone());
            }
            entries.remove(key);
        }
        None
    }

    /// Store a positive or negative bridge result, evicting expired or oldest entries when full.
    pub fn put(&self, key: String, value: Option<CrossIds>) {
        if self.max_entries == 0 {
            return;
        }
        let ttl = if value.is_some() {
            self.ttl
        } else {
            self.negative_ttl
        };
        if ttl.is_zero() {
            return;
        }
        let now = Instant::now();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() >= self.max_entries && !entries.contains_key(&key) {
            entries.retain(|_, entry| entry.expires_at > now);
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
            BridgeCacheEntry {
                value,
                stored_at: now,
                expires_at: now + ttl,
            },
        );
    }

    /// Current number of stored cache entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// True when the cache holds no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Remove all cached entries.
    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Combined offline (`AnimeListIndex`) + TTL-cached bridge helper for Finder packs.
#[derive(Default)]
pub struct IdBridge {
    anime_index: Option<Arc<AnimeListIndex>>,
    cache: BridgeCache,
}

impl IdBridge {
    /// Construct an [`IdBridge`] with an optional offline [`AnimeListIndex`] and [`BridgeCache`].
    #[must_use]
    pub fn new(anime_index: Option<Arc<AnimeListIndex>>, cache: BridgeCache) -> Self {
        Self { anime_index, cache }
    }

    /// Resolve cross IDs purely from the offline `Fribb/anime-lists` index, if loaded.
    #[must_use]
    pub fn resolve_offline(&self, request: &FindRequest) -> Option<CrossIds> {
        self.anime_index.as_ref()?.resolve_request(request)
    }

    /// Return a cached bridge result if fresh; otherwise run `resolver` and cache `Ok(...)` results.
    ///
    /// Upstream errors (`Err(Failed)`) are never negative-cached.
    pub async fn cached_or_fetch<F, Fut>(
        &self,
        cache_key: &str,
        resolver: F,
    ) -> Result<Option<CrossIds>, Failed>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<CrossIds>, Failed>>,
    {
        if let Some(hit) = self.cache.get(cache_key) {
            return Ok(hit);
        }
        let resolved = resolver().await?;
        self.cache.put(cache_key.to_owned(), resolved.clone());
        Ok(resolved)
    }

    /// Fetch a Wikidata entity by QID using [`BridgeCache`] (errors are never negative-cached).
    pub async fn fetch_wikidata_entity_cached(
        &self,
        guard: &Guard,
        qid: &str,
        user_agent: &str,
    ) -> Result<Option<CrossIds>, Failed> {
        self.fetch_wikidata_entity_cached_with_base(guard, WIKIDATA_API_BASE, qid, user_agent)
            .await
    }

    /// Fetch a Wikidata entity by QID from a custom base URL using [`BridgeCache`].
    pub async fn fetch_wikidata_entity_cached_with_base(
        &self,
        guard: &Guard,
        base: &str,
        qid: &str,
        user_agent: &str,
    ) -> Result<Option<CrossIds>, Failed> {
        let Some(norm_qid) = normalize_wikidata_qid(qid) else {
            return Ok(None);
        };
        let key = BridgeCache::canonical_key("wikidata_qid", &norm_qid);
        self.cached_or_fetch(&key, || {
            fetch_wikidata_entity_with_base(guard, base, &norm_qid, user_agent)
        })
        .await
    }

    /// Search Wikidata by title/year using [`BridgeCache`] (errors are never negative-cached).
    pub async fn search_wikidata_cached(
        &self,
        guard: &Guard,
        query: &str,
        year: Option<u32>,
        user_agent: &str,
    ) -> Result<Option<CrossIds>, Failed> {
        self.search_wikidata_cached_with_base(guard, WIKIDATA_API_BASE, query, year, user_agent)
            .await
    }

    /// Search Wikidata by title/year from a custom base URL using [`BridgeCache`].
    pub async fn search_wikidata_cached_with_base(
        &self,
        guard: &Guard,
        base: &str,
        query: &str,
        year: Option<u32>,
        user_agent: &str,
    ) -> Result<Option<CrossIds>, Failed> {
        if query.trim().is_empty() {
            return Ok(None);
        }
        let key_arg = match year {
            Some(y) => format!("{}|{y}", query.trim()),
            None => query.trim().to_owned(),
        };
        let key = BridgeCache::canonical_key("wikidata_search", &key_arg);
        self.cached_or_fetch(&key, || {
            search_wikidata_and_enrich_with_base(guard, base, query, year, user_agent)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::extract::Query;
    use axum::http::StatusCode;
    use axum::routing::get;
    use net_guard::Limits;
    use tokio::net::TcpListener;

    use super::*;

    const SAMPLE_ANIME_LIST: &str = r#"[
        {
            "type": "TV",
            "anilist_id": 21,
            "mal_id": 21,
            "thetvdb_id": 81797,
            "themoviedb_id": 37854,
            "imdb_id": "tt0388629",
            "title": "One Piece",
            "synonyms": ["ワンピース"]
        },
        {
            "type": "MOVIE",
            "anilist_id": 199,
            "mal_id": 199,
            "themoviedb_id": 129,
            "imdb_id": "tt0245429",
            "title": "Spirited Away",
            "synonyms": ["千と千尋の神隠し", "Sen to Chihiro no Kamikakushi"]
        },
        {
            "type": "MOVIE",
            "anilist_id": 9999,
            "mal_id": 9999,
            "themoviedb_id": 37854,
            "imdb_id": "tt9999999"
        }
    ]"#;

    #[test]
    fn anime_list_resolves_bidirectional_ids_and_respects_media_kind() {
        let index = AnimeListIndex::from_json_str(SAMPLE_ANIME_LIST).unwrap();
        assert_eq!(index.len(), 3);

        // TMDB TV 37854 resolves to One Piece rather than colliding with the movie row.
        let tv = index.lookup_by_tmdb(37854, Some(false)).unwrap();
        assert_eq!(tv.anilist_id, Some(21));
        assert_eq!(tv.mal_id, Some(21));
        assert_eq!(tv.tvdb_id, Some(81797));
        assert_eq!(tv.imdb_id.as_deref(), Some("tt0388629"));
        assert!(tv.aka_titles.contains(&"ワンピース".to_owned()));

        // Reverse lookups from AniList / MAL / TVDB / IMDb all work.
        let by_anilist = index.lookup_by_anilist(199).unwrap();
        assert_eq!(by_anilist.tmdb_id, Some(129));
        assert_eq!(by_anilist.imdb_id.as_deref(), Some("tt0245429"));
        assert!(
            by_anilist
                .aka_titles
                .contains(&"千と千尋の神隠し".to_owned())
        );

        assert_eq!(index.lookup_by_mal(199).unwrap().tmdb_id, Some(129));
        assert_eq!(index.lookup_by_tvdb(81797).unwrap().anilist_id, Some(21));
        assert_eq!(
            index.lookup_by_imdb(" TT0388629 ").unwrap().anilist_id,
            Some(21)
        );

        let req: FindRequest = serde_json::from_value(serde_json::json!({
            "title": "movie:129",
            "name": "Spirited Away",
            "budget_ms": 500
        }))
        .unwrap();
        let resolved = index.resolve_request(&req).unwrap();
        assert_eq!(resolved.imdb_id.as_deref(), Some("tt0245429"));
        assert_eq!(resolved.anilist_id, Some(199));
    }

    #[test]
    fn anime_list_from_file_loads_and_rejects_corrupt_json() {
        let dir = std::env::temp_dir().join(format!("id-bridge-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("anime-list-mini.json");
        std::fs::write(&file, SAMPLE_ANIME_LIST).unwrap();

        let loaded = AnimeListIndex::from_file(&file).unwrap();
        assert_eq!(loaded.len(), 3);

        assert!(AnimeListIndex::from_json_str("{bad").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cinemeta_and_tvmaze_url_builders_and_parsers_handle_aliases_and_years() {
        assert_eq!(
            cinemeta_meta_url(TitleKind::Movie, "tt0063350"),
            "https://v3-cinemeta.strem.io/meta/movie/tt0063350.json"
        );
        assert_eq!(
            cinemeta_search_url(TitleKind::Tv, "Dark Matter"),
            "https://v3-cinemeta.strem.io/catalog/series/top/search=Dark%20Matter.json"
        );
        assert_eq!(
            tvmaze_singlesearch_url("Dark Matter & Co"),
            "https://api.tvmaze.com/singlesearch/shows?q=Dark%20Matter%20%26%20Co"
        );

        let meta_json = serde_json::json!({
            "meta": {
                "id": "tt0063350",
                "moviedb_id": 10331,
                "name": "Night of the Living Dead",
                "aliases": ["Night of the Flesh Eaters", "night of the living dead"]
            }
        });
        let parsed_meta = parse_cinemeta_meta(&meta_json).unwrap();
        assert_eq!(parsed_meta.imdb_id.as_deref(), Some("tt0063350"));
        assert_eq!(parsed_meta.tmdb_id, Some(10331));
        assert_eq!(
            parsed_meta.aka_titles,
            vec!["Night of the Living Dead", "Night of the Flesh Eaters"]
        );

        // Catalog search skips mismatched years and picks matching title/year.
        let catalog_json = serde_json::json!({
            "metas": [
                {
                    "id": "tt9999991",
                    "name": "Suspiria",
                    "releaseInfo": "2018"
                },
                {
                    "id": "tt0076786",
                    "name": "Suspiria",
                    "releaseInfo": "1977",
                    "aliases": ["Suspiria (1977)"]
                }
            ]
        });
        let matched = parse_cinemeta_catalog(&catalog_json, "Suspiria", Some(1977)).unwrap();
        assert_eq!(matched.imdb_id.as_deref(), Some("tt0076786"));

        let tvmaze_json = serde_json::json!({
            "id": 17861,
            "name": "Dark",
            "premiered": "2017-12-01",
            "externals": {
                "thetvdb": 334824,
                "imdb": "tt5753856"
            },
            "_embedded": {
                "akas": [
                    {"name": "Тьма"},
                    {"name": "Dark"}
                ]
            }
        });
        let parsed_tv = parse_tvmaze_show(&tvmaze_json).unwrap();
        assert_eq!(parsed_tv.imdb_id.as_deref(), Some("tt5753856"));
        assert_eq!(parsed_tv.tvdb_id, Some(334824));
        assert_eq!(parsed_tv.aka_titles, vec!["Dark", "Тьма"]);
    }

    #[test]
    fn bridge_cache_respects_ttl_negative_ttl_and_max_entries() {
        let cache = BridgeCache::new(Duration::from_secs(60), Duration::from_secs(30), 2);
        let k1 = BridgeCache::canonical_key("cinemeta", " TT0063350 ");
        let k2 = BridgeCache::canonical_key("cinemeta", "tt0013442");
        let k3 = BridgeCache::canonical_key("tvmaze", "Dark");

        assert_eq!(cache.get(&k1), None);

        let ids1 = CrossIds {
            imdb_id: Some("tt0063350".to_owned()),
            ..CrossIds::default()
        };
        cache.put(k1.clone(), Some(ids1.clone()));
        assert_eq!(cache.get(&k1), Some(Some(ids1)));

        // Negative cache hit returns Some(None).
        cache.put(k2.clone(), None);
        assert_eq!(cache.get(&k2), Some(None));

        // Adding a 3rd entry evicts the oldest entry (max_entries = 2).
        let ids3 = CrossIds {
            imdb_id: Some("tt5753856".to_owned()),
            ..CrossIds::default()
        };
        cache.put(k3.clone(), Some(ids3.clone()));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&k1), None);
        assert_eq!(cache.get(&k3), Some(Some(ids3)));
    }

    #[tokio::test]
    async fn guard_backed_cinemeta_tvmaze_and_bridge_cache_work_end_to_end() {
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_meta = Arc::clone(&hits);
        let hits_tv = Arc::clone(&hits);

        let app = Router::new()
            .route(
                "/meta/movie/{id}",
                get(move || {
                    let hits = Arc::clone(&hits_meta);
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        axum::Json(serde_json::json!({
                            "meta": {
                                "id": "tt0063350",
                                "moviedb_id": 10331,
                                "name": "Night of the Living Dead"
                            }
                        }))
                    }
                }),
            )
            .route(
                "/singlesearch/shows",
                get(move |Query(params): Query<HashMap<String, String>>| {
                    let hits = Arc::clone(&hits_tv);
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        if params.get("q").map(String::as_str) == Some("Dark") {
                            Ok(axum::Json(serde_json::json!({
                                "name": "Dark",
                                "externals": { "imdb": "tt5753856", "thetvdb": 334824 }
                            })))
                        } else {
                            Err(StatusCode::NOT_FOUND)
                        }
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let base = format!("http://{addr}");
        let guard = Guard::new(
            Limits::provider(1024 * 1024).within(Duration::from_secs(2)),
            std::slice::from_ref(&base),
        )
        .unwrap();

        let bridge = IdBridge::new(
            Some(Arc::new(
                AnimeListIndex::from_json_str(SAMPLE_ANIME_LIST).unwrap(),
            )),
            BridgeCache::default(),
        );

        let meta = bridge
            .cached_or_fetch("cinemeta:tt0063350", || {
                fetch_cinemeta_meta_with_base(&guard, &base, TitleKind::Movie, "tt0063350", "Test")
            })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(meta.tmdb_id, Some(10331));

        // Second call served from BridgeCache without another HTTP call.
        let meta_cached = bridge
            .cached_or_fetch("cinemeta:tt0063350", || {
                fetch_cinemeta_meta_with_base(&guard, &base, TitleKind::Movie, "tt0063350", "Test")
            })
            .await
            .unwrap()
            .unwrap();
        assert_eq!(meta_cached, meta);
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let tv = fetch_tvmaze_singlesearch_with_base(&guard, &base, "Dark", "Test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(tv.imdb_id.as_deref(), Some("tt5753856"));
        assert_eq!(tv.tvdb_id, Some(334824));

        // 404 from TVMaze maps cleanly to Ok(None).
        let miss = fetch_tvmaze_singlesearch_with_base(&guard, &base, "MissingShow", "Test")
            .await
            .unwrap();
        assert_eq!(miss, None);

        server_task.abort();
    }

    #[test]
    fn wikidata_parser_extracts_claims_filters_non_screen_and_caps_multilingual_akas() {
        assert_eq!(
            wikidata_search_url("The Seventh Seal", 5),
            "https://www.wikidata.org/w/api.php?action=wbsearchentities&format=json&language=en&uselang=en&type=item&limit=5&search=The%20Seventh%20Seal"
        );
        assert!(wikidata_entities_url(&["q217121", "Q42"]).contains("ids=Q217121%7CQ42"));

        let search_json = serde_json::json!({
            "search": [
                { "id": "Q999", "description": "Wikimedia disambiguation page" },
                { "id": "Q217121", "description": "1957 Swedish film by Ingmar Bergman" },
                { "id": "Q888", "description": "city in Germany" }
            ]
        });
        assert_eq!(
            parse_wikidata_search_qids(&search_json, 5),
            vec!["Q217121", "Q999", "Q888"]
        );

        let film_entity = serde_json::json!({
            "id": "Q217121",
            "labels": {
                "en": { "value": "The Seventh Seal" },
                "de": { "value": "Das siebente Siegel" },
                "fr": { "value": "Le Septième Sceau" },
                "es": { "value": "El séptimo sello" },
                "it": { "value": "Il settimo sigillo" },
                "ja": { "value": "第七の封印" },
                "no": { "value": "Det syvende segl" },
                "sv": { "value": "Det sjunde inseglet" },
                "ru": { "value": "Седьмая печать" },
                "ko": { "value": "제7의 봉인" },
                "zh": { "value": "第七封印" },
                "pt": { "value": "O Sétimo Selo" },
                "nl": { "value": "Het zevende zegel" },
                "pl": { "value": "Siódma pieczęć" },
                "uk": { "value": "Сьома печатка" },
                "tr": { "value": "Yedinci Mühür" },
                "ar": { "value": "الختم السابع" },
                "hi": { "value": "द सेवेंथ सील" },
                "el": { "value": "Η έβδομη σφραγίδα" },
                "he": { "value": "החותם השביעי" }
            },
            "aliases": {
                "en": [
                    { "value": "Seventh Seal" },
                    { "value": "The Seventh Seal" },
                    { "value": "Extra Alias Over Cap" }
                ]
            },
            "claims": {
                "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q11424" } } } }],
                "P345": [{ "mainsnak": { "datavalue": { "value": "tt0050976" } } }],
                "P4947": [{ "mainsnak": { "datavalue": { "value": "490" } } }],
                "P4835": [{ "mainsnak": { "datavalue": { "value": "12345" } } }],
                "P724": [{ "mainsnak": { "datavalue": { "value": "det-sjunde-inseglet" } } }],
                "P10": [{ "mainsnak": { "datavalue": { "value": "Seventh_Seal_1957.webm" } } }],
                "P577": [{ "mainsnak": { "datavalue": { "value": { "time": "+1957-02-16T00:00:00Z" } } } }]
            }
        });

        let parsed = parse_wikidata_entity("Q217121", &film_entity).unwrap();
        assert_eq!(parsed.wikidata_qid.as_deref(), Some("Q217121"));
        assert_eq!(parsed.imdb_id.as_deref(), Some("tt0050976"));
        assert_eq!(parsed.tmdb_id, Some(490));
        assert_eq!(parsed.tvdb_id, Some(12345));
        assert_eq!(parsed.ia_ids, vec!["det-sjunde-inseglet"]);
        assert_eq!(parsed.commons_videos, vec!["Seventh_Seal_1957.webm"]);
        assert_eq!(parsed.aka_titles.len(), MAX_WIKIDATA_AKAS);
        assert!(
            parsed
                .aka_titles
                .contains(&"Det sjunde inseglet".to_owned())
        );
        assert!(parsed.aka_titles.contains(&"Seventh Seal".to_owned()));
        assert!(parsed.aka_titles.contains(&"O Sétimo Selo".to_owned()));
        assert!(parsed.aka_titles.contains(&"الختم السابع".to_owned()));
        assert!(parsed.aka_titles.contains(&"החותם השביעי".to_owned()));
        assert!(parsed.aka_titles.contains(&"第七封印".to_owned()));
        assert!(
            !parsed
                .aka_titles
                .contains(&"Extra Alias Over Cap".to_owned())
        );

        // Human entity (even with IMDb nm ID) is rejected as non-screen media.
        let human_entity = serde_json::json!({
            "id": "Q7546",
            "labels": { "en": { "value": "Ingmar Bergman" } },
            "claims": {
                "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q5" } } } }],
                "P345": [{ "mainsnak": { "datavalue": { "value": "nm0000005" } } }]
            }
        });
        assert_eq!(parse_wikidata_entity("Q7546", &human_entity), None);

        // City entity is rejected as non-screen media.
        let city_entity = serde_json::json!({
            "id": "Q515",
            "labels": { "en": { "value": "Metropolis" } },
            "claims": {
                "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q515" } } } }]
            }
        });
        assert_eq!(parse_wikidata_entity("Q515", &city_entity), None);

        // CrossIds::merge carries over ia_ids & commons_videos cleanly.
        let mut base = CrossIds::default();
        base.merge(&parsed);
        base.merge(&parsed);
        assert_eq!(base.ia_ids, vec!["det-sjunde-inseglet"]);
        assert_eq!(base.commons_videos, vec!["Seventh_Seal_1957.webm"]);
    }

    #[tokio::test]
    async fn wikidata_search_and_cache_work_end_to_end_without_negative_caching_errors() {
        let search_calls = Arc::new(AtomicUsize::new(0));
        let entity_calls = Arc::new(AtomicUsize::new(0));
        let fail_next = Arc::new(AtomicUsize::new(1));

        let s_calls = Arc::clone(&search_calls);
        let e_calls = Arc::clone(&entity_calls);
        let f_next = Arc::clone(&fail_next);

        let app = Router::new().route(
            "/w/api.php",
            get(move |Query(params): Query<HashMap<String, String>>| {
                let s_calls = Arc::clone(&s_calls);
                let e_calls = Arc::clone(&e_calls);
                let f_next = Arc::clone(&f_next);
                async move {
                    match params.get("action").map(String::as_str) {
                        Some("wbsearchentities") => {
                            s_calls.fetch_add(1, Ordering::SeqCst);
                            Ok(axum::Json(serde_json::json!({
                                "search": [
                                    { "id": "Q515", "description": "fictional city" },
                                    { "id": "Q151672", "description": "1927 German silent film by Fritz Lang" }
                                ]
                            })))
                        }
                        Some("wbgetentities") => {
                            e_calls.fetch_add(1, Ordering::SeqCst);
                            if f_next.swap(0, Ordering::SeqCst) > 0 {
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                            Ok(axum::Json(serde_json::json!({
                                "entities": {
                                    "Q515": {
                                        "id": "Q515",
                                        "labels": { "en": { "value": "Metropolis" } },
                                        "claims": {
                                            "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q515" } } } }]
                                        }
                                    },
                                    "Q151672": {
                                        "id": "Q151672",
                                        "labels": {
                                            "en": { "value": "Metropolis" },
                                            "de": { "value": "Metropolis" },
                                            "ja": { "value": "メトロポリス" }
                                        },
                                        "claims": {
                                            "P31": [{ "mainsnak": { "datavalue": { "value": { "id": "Q226730" } } } }],
                                            "P345": [{ "mainsnak": { "datavalue": { "value": "tt0017136" } } }],
                                            "P4947": [{ "mainsnak": { "datavalue": { "value": "19" } } }],
                                            "P724": [{ "mainsnak": { "datavalue": { "value": "Metropolis1927" } } }],
                                            "P10": [{ "mainsnak": { "datavalue": { "value": "Metropolis_(1927).webm" } } }],
                                            "P577": [{ "mainsnak": { "datavalue": { "value": { "time": "+1927-01-10T00:00:00Z" } } } }]
                                        }
                                    }
                                }
                            })))
                        }
                        _ => Err(StatusCode::BAD_REQUEST),
                    }
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let base = format!("http://{addr}/w/api.php");
        let guard = Guard::new(
            Limits::provider(1024 * 1024).within(Duration::from_secs(2)),
            &[format!("http://{addr}")],
        )
        .unwrap();

        let bridge = IdBridge::default();

        // First call returns HTTP 500 -> Err(Failed), NOT negative-cached.
        let err = bridge
            .search_wikidata_cached_with_base(&guard, &base, "Metropolis", Some(1927), "Test")
            .await
            .unwrap_err();
        assert!(err.0.contains("500"));

        // Second call succeeds and skips Q515 (city) in favor of Q151672 (silent film).
        let hit = bridge
            .search_wikidata_cached_with_base(&guard, &base, "Metropolis", Some(1927), "Test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(hit.wikidata_qid.as_deref(), Some("Q151672"));
        assert_eq!(hit.imdb_id.as_deref(), Some("tt0017136"));
        assert_eq!(hit.tmdb_id, Some(19));
        assert_eq!(hit.ia_ids, vec!["Metropolis1927"]);
        assert_eq!(hit.commons_videos, vec!["Metropolis_(1927).webm"]);
        assert!(hit.aka_titles.contains(&"メトロポリス".to_owned()));
        assert_eq!(search_calls.load(Ordering::SeqCst), 2);
        assert_eq!(entity_calls.load(Ordering::SeqCst), 2);

        // Third call is served from BridgeCache without touching the HTTP server.
        let cached = bridge
            .search_wikidata_cached_with_base(&guard, &base, "Metropolis", Some(1927), "Test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cached, hit);
        assert_eq!(search_calls.load(Ordering::SeqCst), 2);
        assert_eq!(entity_calls.load(Ordering::SeqCst), 2);

        // Direct entity fetch by QID also caches cleanly.
        let by_qid = bridge
            .fetch_wikidata_entity_cached_with_base(&guard, &base, "q151672", "Test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(by_qid.imdb_id.as_deref(), Some("tt0017136"));
        assert_eq!(entity_calls.load(Ordering::SeqCst), 3);

        let by_qid_cached = bridge
            .fetch_wikidata_entity_cached_with_base(&guard, &base, "Q151672", "Test")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(by_qid_cached, by_qid);
        assert_eq!(entity_calls.load(Ordering::SeqCst), 3);

        server_task.abort();
    }
}
