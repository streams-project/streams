//! What was read from the catalogue file, kept for as long as its set is in service. The file never
//! changes under a set, so a title's cast and seasons are read when its page is first opened and
//! not again. A read that failed is not kept: the next request tries again.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use moka::sync::Cache;
use rusqlite::Connection;

use crate::dataset::DataSet;
use crate::manifest::role;
use crate::people::{Told, told_of};
use crate::seasons::{
    EpisodeFact, SeasonFact, SeasonStart, episode_after, episodes_of, is_whole_season, seasons_of,
    seasons_starting,
};
use crate::sqlite::Readers;

/// Titles whose list of seasons is kept.
const TITLES: u64 = 8192;
/// Memory for kept stories and casts.
const TOLD_BYTES: u64 = 6 * 1024 * 1024;
/// Memory for kept episodes.
const EPISODE_BYTES: u64 = 8 * 1024 * 1024;
/// What an episode costs beside its words.
const EPISODE_LEAST: usize = 120;
/// Spans of days kept: each asker has its own, and it moves once a day.
const SPANS: u64 = 8;

/// A season's name and episodes, or none for a season the set does not have.
pub type Season = Option<(Option<String>, Vec<EpisodeFact>)>;

/// One set's kept reads.
pub(crate) struct Kept {
    told: Cache<u32, Arc<Told>>,
    seasons: Cache<u32, Arc<[SeasonFact]>>,
    episodes: Cache<(u32, u32), Arc<Season>>,
    starting: Cache<(String, String), Arc<[SeasonStart]>>,
    file: Readers,
    faults: AtomicU64,
}

fn weigh(season: &Season) -> u32 {
    let words = |text: &Option<String>| text.as_ref().map_or(0, String::len);
    let episodes = season.iter().flat_map(|(_, episodes)| episodes);
    let bytes: usize = episodes
        .map(|one| EPISODE_LEAST + one.name.len() + words(&one.overview) + words(&one.still))
        .sum();
    u32::try_from(EPISODE_LEAST + bytes).unwrap_or(u32::MAX)
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            told: Cache::builder()
                .max_capacity(TOLD_BYTES)
                .weigher(|_, told: &Arc<Told>| {
                    let cast: usize = told.cast.iter().map(|name| 24 + name.len()).sum();
                    u32::try_from(EPISODE_LEAST + told.story.len() + cast).unwrap_or(u32::MAX)
                })
                .build(),
            seasons: Cache::new(TITLES),
            episodes: Cache::builder()
                .max_capacity(EPISODE_BYTES)
                .weigher(|_, season: &Arc<Season>| weigh(season))
                .build(),
            starting: Cache::new(SPANS),
            file: Readers::default(),
            faults: AtomicU64::new(0),
        }
    }
}

fn telling_of(file: &Connection, phrase: &str, limit: usize) -> Option<Vec<u32>> {
    let mut find = file
        .prepare_cached(
            "SELECT c.id FROM catalog_fts f JOIN catalog c ON c.id = f.id \
             WHERE catalog_fts MATCH ?1 ORDER BY rank, c.popularity DESC LIMIT ?2",
        )
        .ok()?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    find.query_map(rusqlite::params![format!("\"{phrase}\""), limit], |row| {
        row.get(0)
    })
    .ok()?
    .collect::<Result<_, _>>()
    .ok()
}

impl DataSet {
    /// Reads of the catalogue file that failed. An answer made while this moved may lack
    /// something, so it is not one to keep.
    #[must_use]
    pub fn faults(&self) -> u64 {
        self.kept.faults.load(Ordering::Acquire)
    }

    /// Read the catalogue file.
    fn read_file<T>(&self, read: impl FnOnce(&Connection) -> Option<T>) -> Option<T> {
        self.kept.file.read(self.files.get(role::CATALOG)?, read)
    }

    fn failed<T>(&self, nothing: T) -> T {
        self.kept.faults.fetch_add(1, Ordering::AcqRel);
        nothing
    }

    /// A title's story and the best known of its cast.
    #[must_use]
    pub fn told_of(&self, key: u32) -> Arc<Told> {
        let read = || self.read_file(|file| told_of(file, key)).map(Arc::new);
        let kept = self.kept.told.optionally_get_with(key, read);
        kept.unwrap_or_else(|| self.failed(Arc::default()))
    }

    /// The numbered seasons of a series.
    #[must_use]
    pub fn seasons_of(&self, series: u32) -> Arc<[SeasonFact]> {
        let read = || {
            self.read_file(|file| seasons_of(file, series))
                .map(Arc::from)
        };
        let kept = self.kept.seasons.optionally_get_with(series, read);
        kept.unwrap_or_else(|| self.failed(Arc::from([])))
    }

    /// One season's name and episodes.
    #[must_use]
    pub fn episodes_of(&self, series: u32, season: u32) -> Arc<Season> {
        self.season(series, season).unwrap_or_default()
    }

    /// None when the file could not be read for it.
    fn season(&self, series: u32, season: u32) -> Option<Arc<Season>> {
        let read = || {
            self.read_file(|file| episodes_of(file, series, season))
                .map(Arc::new)
        };
        let key = (series, season);
        let kept = self.kept.episodes.optionally_get_with(key, read);
        kept.or_else(|| self.failed(None))
    }

    /// Whether this episode, a special too, is gone: its season is here in full without it. False
    /// when the season is missing or only partly listed, as a pull that lost something leaves it,
    /// and when the file could not be read. Neither says anything of the episode.
    #[must_use]
    pub fn lost_episode(&self, series: u32, season: u32, episode: u32) -> bool {
        let Some(kept) = self.season(series, season) else {
            return false;
        };
        let mut listed = kept.iter().flat_map(|(_, episodes)| episodes);
        if listed.any(|one| one.number == episode) {
            return false;
        }
        self.read_file(|file| is_whole_season(file, series, season))
            .unwrap_or_else(|| self.failed(false))
    }

    /// The episode after this one in the set's order, across seasons, or none after the last.
    #[must_use]
    pub fn next_episode(&self, series: u32, season: u32, episode: u32) -> Option<(u32, u32)> {
        self.read_file(|file| episode_after(file, series, season, episode))
            .unwrap_or_else(|| self.failed(None))
    }

    /// The first episode of the first numbered season, or none for a series without any. It is not
    /// always number 1, and a special is not where a series starts.
    #[must_use]
    pub fn first_episode(&self, series: u32) -> Option<(u32, u32)> {
        let season = self.seasons_of(series).first()?.number;
        let kept = self.episodes_of(series, season);
        let (_, episodes) = kept.as_ref().as_ref()?;
        episodes.first().map(|first| (season, first.number))
    }

    /// Titles whose overview, genres or director hold a phrase, the closest first. Only letters and
    /// digits may stand in it, so nothing in it reads as the syntax of the search. None when the
    /// file could not be read. The table is checked when a set is loaded.
    #[must_use]
    pub fn telling_of(&self, phrase: &str, limit: usize) -> Option<Vec<u32>> {
        self.read_file(|file| telling_of(file, phrase, limit))
            .or_else(|| self.failed(None))
    }

    /// Seasons after the first that start after `after` and on or before `until`, earliest first.
    #[must_use]
    pub fn seasons_starting(&self, after: String, until: String) -> Arc<[SeasonStart]> {
        let read = || self.read_file(|file| seasons_starting(file, &after, &until));
        let key = (after.clone(), until.clone());
        let read = || read().map(Arc::from);
        let kept = self.kept.starting.optionally_get_with(key, read);
        kept.unwrap_or_else(|| self.failed(Arc::from([])))
    }
}

#[cfg(all(test, feature = "sample"))]
mod tests {
    use super::*;
    use crate::sample::{sample_trust, write_sample};

    #[test]
    fn a_series_is_read_once_and_a_failed_read_is_tried_again() {
        let dir = std::env::temp_dir().join(format!("catalog_kept_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let set = DataSet::load(&write_sample(&dir), &sample_trust()).expect("sample set");
        let file = set
            .files
            .get(role::CATALOG)
            .expect("a catalogue")
            .to_owned();
        let away = file.with_extension("away");
        let open = Connection::open(&file).expect("the catalogue opens");
        let series: Vec<u32> = set
            .catalog
            .values()
            .filter(|item| item.media_type == "tv")
            .map(|item| item.title_id)
            .collect();
        let with_seasons = series
            .iter()
            .copied()
            .find(|id| seasons_of(&open, *id).is_some_and(|found| !found.is_empty()))
            .expect("a series with seasons");
        let there = seasons_of(&open, with_seasons).expect("seasons");
        let first = there[0].number;

        std::fs::rename(&file, &away).expect("moved away");
        assert!(set.seasons_of(with_seasons).is_empty());
        assert!(set.episodes_of(with_seasons, first).is_none());
        assert_eq!(set.faults(), 2);

        std::fs::rename(&away, &file).expect("moved back");
        assert_eq!(set.seasons_of(with_seasons)[..], there[..]);
        let season = set.episodes_of(with_seasons, first);
        assert_eq!(
            Some((*season).clone()),
            episodes_of(&open, with_seasons, first)
        );
        assert!(season.is_some());

        std::fs::rename(&file, &away).expect("moved away");
        assert_eq!(set.seasons_of(with_seasons)[..], there[..]);
        assert_eq!(set.episodes_of(with_seasons, first), season);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
