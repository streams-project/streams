//! Where subtitle files come from. A source holds the keys and calls the outside service, so the key
//! stays on the server. Its real form goes out through the outbound guard in `platform/base`, and
//! tests use a scripted one.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use contract::play::{Cue as WireCue, SubtitleBody, SubtitleFile, SubtitleLanguage, SubtitleList};
use contract::{EpisodeRef, TitleKey};
use moka::sync::Cache;
use sha2::{Digest, Sha256};
use thiserror::Error;

use super::clean::{Cue, read_file, to_vtt};
use super::detect::{SkipMarks, detect_marks_from_cues};
use super::lang_tag;

/// Files kept per language.
const PER_LANGUAGE: usize = 3;
/// A file locator is kept this long.
const LIST_TTL_S: u64 = 6 * 3600;
const LISTS_MAX: u64 = 10_000;
/// Search list cache TTL for non-empty answers.
const SEARCH_CACHE_TTL_S: u64 = 15 * 60;
/// Search list cache TTL for empty answers.
const SEARCH_EMPTY_TTL_S: u64 = 2 * 60;
/// Read files kept for reuse, counted in bytes of cue text rather than in files. Counting files
/// let two thousand of them sit here at once, and a file may be three million bytes.
const FILES_BYTES: u64 = 64 * 1024 * 1024;

/// Optional title metadata passed to subtitle packs so they avoid extra lookup round-trips.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleMeta {
    pub name: Option<String>,
    pub year: Option<u32>,
    pub original_language: Option<String>,
}

/// One file a source offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    /// The source's own name for this file. Never leaves the server.
    pub locator: String,
    /// The language as the source writes it.
    pub language: String,
    pub hearing_impaired: bool,
}

/// Why a source gave nothing.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum SubtitleError {
    #[error("the source did not answer")]
    Unavailable,
    #[error("no such file")]
    Unknown,
    #[error("the file is not usable")]
    Unusable,
}

/// What subtitles need from the outside.
#[async_trait]
pub trait SubtitleSource: Send + Sync {
    /// Files for a title, in the source's own order.
    async fn search(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
    ) -> Result<Vec<FoundFile>, SubtitleError>;
    /// Files for a title, carrying optional catalogue metadata (`name`, `year`, `original_language`).
    async fn search_with_meta(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        _meta: &SubtitleMeta,
    ) -> Result<Vec<FoundFile>, SubtitleError> {
        self.search(title, episode).await
    }
    /// The bytes of one file.
    async fn fetch(&self, locator: &str) -> Result<Vec<u8>, SubtitleError>;
}

/// A source with files set by a test.
#[derive(Debug, Default)]
pub struct MemorySubtitles {
    pub files: Vec<(FoundFile, Vec<u8>)>,
}

#[async_trait]
impl SubtitleSource for MemorySubtitles {
    async fn search(
        &self,
        _: TitleKey,
        _: Option<&EpisodeRef>,
    ) -> Result<Vec<FoundFile>, SubtitleError> {
        Ok(self.files.iter().map(|(file, _)| file.clone()).collect())
    }

    async fn fetch(&self, locator: &str) -> Result<Vec<u8>, SubtitleError> {
        let found = self.files.iter().find(|(file, _)| file.locator == locator);
        found
            .map(|(_, bytes)| bytes.clone())
            .ok_or(SubtitleError::Unknown)
    }
}

#[derive(Clone, Debug)]
struct Held {
    title: TitleKey,
    episode: Option<EpisodeRef>,
    locator: String,
    lang: String,
}

#[derive(Clone, Debug)]
struct CachedList {
    list: SubtitleList,
    expires_at: std::time::Instant,
}

// Keep only the last timing variant per parsed file. A delay change must never
// invalidate the shared cues or trigger another download.
#[derive(PartialEq)]
struct Timing {
    duration_ms: u64,
    delay_ms: i64,
    prior: SkipMarks,
}

struct Parsed {
    cues: Arc<Vec<Cue>>,
    marks: tokio::sync::Mutex<Option<(Timing, SkipMarks)>>,
}

/// The list and file service.
pub struct Subtitles {
    source: Arc<dyn SubtitleSource>,
    lists: Cache<String, CachedList>,
    held: Cache<String, Held>,
    read: moka::future::Cache<String, Arc<Parsed>>,
}

impl std::fmt::Debug for Subtitles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Subtitles")
    }
}

/// What one read file costs: its cue text, plus a little for the two times and the string itself.
fn weight_of(cues: &[Cue]) -> u32 {
    let bytes: usize = cues.iter().map(|cue| cue.t.len() + 40).sum();
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// An opaque file id. A locator holds an address and a key may hide in it, so it never leaves.
fn file_id(scope: &str, language: &str, locator: &str) -> String {
    Sha256::new()
        .chain_update(scope)
        .chain_update([0])
        .chain_update(language)
        .chain_update([0])
        .chain_update(locator)
        .finalize()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Subtitles {
    /// A service over a source.
    #[must_use]
    pub fn new(source: Arc<dyn SubtitleSource>) -> Self {
        let keep = Duration::from_secs(LIST_TTL_S);
        Self {
            source,
            lists: Cache::builder()
                .max_capacity(LISTS_MAX)
                .time_to_live(Duration::from_secs(SEARCH_CACHE_TTL_S))
                .build(),
            held: Cache::builder()
                .max_capacity(LISTS_MAX)
                .time_to_live(keep)
                .build(),
            read: moka::future::Cache::builder()
                .max_capacity(FILES_BYTES)
                .weigher(|_: &String, file: &Arc<Parsed>| {
                    weight_of(&file.cues).saturating_add(std::mem::size_of::<Parsed>() as u32)
                })
                .time_to_live(keep)
                .build(),
        }
    }

    fn list_cache_key(title: TitleKey, episode: Option<&EpisodeRef>) -> String {
        match episode {
            Some(ep) => format!("{title}|{}|{}", ep.season, ep.episode),
            None => title.to_string(),
        }
    }

    /// One entry per language: forced files out, hearing impaired after the others, three files
    /// at most, languages sorted by tag.
    ///
    /// # Errors
    /// The source did not answer.
    pub async fn list(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
    ) -> Result<SubtitleList, SubtitleError> {
        self.list_with_meta(title, episode, &SubtitleMeta::default())
            .await
    }

    /// Like [`Subtitles::list`], forwarding optional catalogue metadata and caching search results
    /// for 15 minutes (2 minutes when empty).
    ///
    /// # Errors
    /// The source did not answer.
    pub async fn list_with_meta(
        &self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        meta: &SubtitleMeta,
    ) -> Result<SubtitleList, SubtitleError> {
        let cache_key = Self::list_cache_key(title, episode);
        if let Some(cached) = self.lists.get(&cache_key)
            && cached.expires_at > std::time::Instant::now()
        {
            return Ok(cached.list);
        }
        let found = self.source.search_with_meta(title, episode, meta).await?;
        let mut languages: Vec<SubtitleLanguage> = Vec::new();
        let mut entries: Vec<(String, String, bool, String)> = found
            .into_iter()
            .filter_map(|file| {
                let parsed = lang_tag::parse(&file.language)?;
                (!parsed.forced).then(|| {
                    let hearing = file.hearing_impaired || parsed.hi;
                    (parsed.tag, file.language, hearing, file.locator)
                })
            })
            .collect();
        entries.sort_by_key(|entry| entry.2);
        for (tag, label, hearing, locator) in entries {
            let id = file_id(&cache_key, &tag, &locator);
            self.held.insert(
                id.clone(),
                Held {
                    title,
                    episode: episode.cloned(),
                    locator,
                    lang: tag.clone(),
                },
            );
            let index = languages.iter().position(|language| language.lang == tag);
            let language = match index {
                Some(at) => &mut languages[at],
                None => {
                    languages.push(SubtitleLanguage {
                        lang: tag,
                        label,
                        files: Vec::new(),
                    });
                    let last = languages.len() - 1;
                    &mut languages[last]
                }
            };
            if language.files.len() < PER_LANGUAGE {
                language.files.push(SubtitleFile {
                    id,
                    hearing_impaired: hearing,
                });
            }
        }
        languages.sort_by(|a, b| a.lang.cmp(&b.lang));
        let list = SubtitleList { languages };
        let ttl = if list.languages.is_empty() {
            Duration::from_secs(SEARCH_EMPTY_TTL_S)
        } else {
            Duration::from_secs(SEARCH_CACHE_TTL_S)
        };
        self.lists.insert(
            cache_key,
            CachedList {
                list: list.clone(),
                expires_at: std::time::Instant::now() + ttl,
            },
        );
        Ok(list)
    }

    /// The title a file id was listed for, so the rules run again before it is read.
    #[must_use]
    pub fn title_of(&self, id: &str) -> Option<TitleKey> {
        self.held.get(id).map(|held| held.title)
    }

    async fn parsed(&self, id: &str, held: Held) -> Result<Arc<Parsed>, SubtitleError> {
        self.read
            .try_get_with(id.to_owned(), async {
                let bytes = self.source.fetch(&held.locator).await?;
                let cues = read_file(&bytes, &held.lang).map_err(|_| SubtitleError::Unusable)?;
                Ok(Arc::new(Parsed {
                    cues: Arc::new(cues),
                    marks: tokio::sync::Mutex::new(None),
                }))
            })
            .await
            .map_err(|error: Arc<SubtitleError>| *error)
    }

    async fn cues(&self, id: &str) -> Result<Arc<Vec<Cue>>, SubtitleError> {
        let held = self.held.get(id).ok_or(SubtitleError::Unknown)?;
        Ok(self.parsed(id, held).await?.cues.clone())
    }

    /// Reuse the same parsed track for series skip detection and subtitle playback.
    ///
    /// # Errors
    /// An expired file or a track from another title or episode is unknown.
    pub async fn detect_marks(
        &self,
        id: &str,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        duration_ms: u64,
        delay_ms: i64,
        prior: &SkipMarks,
    ) -> Result<SkipMarks, SubtitleError> {
        let held = self
            .held
            .get(id)
            .filter(|held| held.title == title && held.episode.as_ref() == episode)
            .ok_or(SubtitleError::Unknown)?;
        let file = self.parsed(id, held).await?;
        let timing = Timing {
            duration_ms,
            delay_ms,
            prior: prior.clone(),
        };
        let mut cached = file.marks.lock().await;
        if let Some((key, marks)) = cached.as_ref()
            && *key == timing
        {
            return Ok(marks.clone());
        }
        let marks = detect_marks_from_cues(
            &file.cues,
            duration_ms as f64 / 1000.0,
            delay_ms as f64 / 1000.0,
            true,
            Some(prior),
        )
        .marks;
        *cached = Some((timing, marks.clone()));
        Ok(marks)
    }

    /// Clean cues of one file. A refused file answers `Unusable`, and the core moves on.
    ///
    /// # Errors
    /// See [`SubtitleError`].
    pub async fn body(&self, id: &str) -> Result<SubtitleBody, SubtitleError> {
        let cues = self.cues(id).await?;
        let ms = |seconds: f64| (seconds.max(0.0) * 1000.0).round() as u64;
        let wire: Vec<WireCue> = cues
            .iter()
            .map(|cue| WireCue {
                start_ms: ms(cue.s),
                end_ms: ms(cue.e),
                text: cue.t.clone(),
            })
            .collect();
        let last_end_ms = wire.iter().map(|cue| cue.end_ms).max().unwrap_or(0);
        Ok(SubtitleBody {
            cues: wire,
            last_end_ms,
        })
    }

    /// WebVTT of one file, for players that load a side file.
    ///
    /// # Errors
    /// See [`SubtitleError`].
    pub async fn vtt(&self, id: &str, delay_ms: i64) -> Result<String, SubtitleError> {
        Ok(to_vtt(&self.cues(id).await?, delay_ms))
    }

    /// The cues the detector reads, for a file of this title.
    ///
    /// # Errors
    /// See [`SubtitleError`].
    pub async fn detector_cues(&self, id: &str) -> Result<Arc<Vec<Cue>>, SubtitleError> {
        self.cues(id).await
    }
}
