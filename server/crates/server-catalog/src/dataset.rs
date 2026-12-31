//! A loaded data set behind one atomic pointer. A new set is validated and loaded beside the old
//! one, and the old one keeps serving when the new one is refused.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use anyhow::Result;
use arc_swap::{ArcSwap, ArcSwapOption};
use server_domain::catalog::{CatalogItem, KidsChannels, TitleLookup, TitleProfile};
use thiserror::Error;
use tracing::{info, warn};

use crate::catalog::{CatalogMap, load_catalog};
use crate::centroid::CentroidVault;
use crate::cluster::ClusterSeeds;
use crate::det::HashMap;
use crate::events::EventStore;
use crate::fresh::FreshStore;
use crate::groups::{self, GroupMap, GroupNames};
use crate::index::{HnswIndex, IndexStamp, read_stamp};
use crate::manifest::{DataFiles, DataTrust, DatasetManifest, ManifestError, role};
use crate::people::PeopleIndex;
use crate::profiles::ProfileStore;
use crate::row_prefixes::{self, RowPrefixes, TAXONOMY_PREFIX_DEPTH};
use crate::taxonomy::TaxonomyStore;
use crate::topics::TopicStore;
use crate::vectors::VectorStore;
use crate::vibe::{self, VibeIndex};

/// One whole data set, immutable once loaded apart from the index, which arrives when built.
pub struct DataSet {
    pub manifest: DatasetManifest,
    /// Hash of the manifest file. Shown in `/v1/ready`.
    pub data_hash: String,
    pub files: DataFiles,
    pub catalog: CatalogMap,
    pub vectors: Arc<VectorStore>,
    pub profiles: ProfileStore,
    /// Channels the set names as children's channels. Empty when the file is absent.
    pub kids_channels: KidsChannels,
    pub mean: Vec<f32>,
    pub seeds: ClusterSeeds,
    pub vault: CentroidVault,
    pub groups: GroupMap,
    pub group_names: GroupNames,
    pub vibe: VibeIndex,
    pub topics: TopicStore,
    pub fresh: FreshStore,
    pub people: PeopleIndex,
    pub events: EventStore,
    pub play_facts: PlayFacts,
    /// Row definitions, centred on the corpus mean. Empty when the files are absent.
    pub taxonomy: Arc<TaxonomyStore>,
    /// Row definitions of the Kids pages.
    pub kids_taxonomy: Arc<TaxonomyStore>,
    /// Empty while the index builds. Pages then use the exact scan.
    pub index: ArcSwapOption<HnswIndex>,
    row_prefixes: ArcSwapOption<RowPrefixes>,
    /// Optional files that failed their check.
    pub dropped: Vec<String>,
    /// Titles' names and stories in other languages, read from the catalog file when asked.
    pub texts: Arc<crate::texts::TitleTexts>,
    /// Index searches that failed and fell back to the exact scan.
    pub index_errors: AtomicU64,
    /// Reads of the catalogue file, kept.
    pub(crate) kept: crate::kept::Kept,
    /// What lies near a title or a taste, kept.
    pub(crate) nearby: crate::near::Nearby,
}

/// Per title facts of a video, as lines of JSON keyed by title key.
#[derive(Debug, Default)]
pub struct PlayFacts {
    /// Skip marks as ratios of a video's length.
    pub marks: KeyedLines,
    /// Content reasons.
    pub reasons: KeyedLines,
}

/// Lines of JSON as they stand in their file, each read when it is asked for. A line that was read
/// takes several times the memory, and most titles are never played.
#[derive(Debug, Default)]
pub struct KeyedLines(HashMap<Box<str>, Box<str>>);

impl KeyedLines {
    fn load(path: Option<&Path>) -> Self {
        #[derive(serde::Deserialize)]
        struct Keyed<'a> {
            #[serde(borrow)]
            k: std::borrow::Cow<'a, str>,
        }
        let text = path
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        let keyed = |line: &str| {
            let read: Keyed<'_> = serde_json::from_str(line).ok()?;
            Some((read.k.into(), line.into()))
        };
        Self(text.lines().filter_map(keyed).collect())
    }

    /// The facts of a title.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<serde_json::Value> {
        serde_json::from_str(self.0.get(key)?).ok()
    }
}

impl PlayFacts {
    fn load(files: &DataFiles) -> Self {
        Self {
            marks: KeyedLines::load(files.get(role::SKIP_MARKS)),
            reasons: KeyedLines::load(files.get(role::CONTENT_REASONS)),
        }
    }
}

/// Why a swap was refused. The last good set keeps serving.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SwapError {
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error("the data set did not load: {0}")]
    Load(String),
    /// A set built before the one in service. Nothing offers the newer set again, so taking this
    /// one would serve older data for good.
    #[error("the set offered was built at {offered_ms} and the set in service at {in_service_ms}")]
    Older { offered_ms: u64, in_service_ms: u64 },
}

impl DataSet {
    /// Validate and load one set against the keys this server holds. Reads files; call on a
    /// blocking thread. No load skips the signature: a trust with no key refuses every set, so an
    /// unset `DATA_PUBLIC_KEYS` cannot turn the check off.
    ///
    /// # Errors
    /// No key is held, the signature does not fit, a file is refused, or a required file does not
    /// load.
    pub fn load(manifest_path: &Path, trust: &DataTrust) -> Result<Self, SwapError> {
        trust.check(manifest_path)?;
        let (manifest, data_hash) = DatasetManifest::read(manifest_path)?;
        let dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
        let (files, dropped) = manifest.validate(dir)?;
        for note in &dropped {
            warn!("Optional data file left out: {note}");
        }
        let need = |name: &'static str| {
            files
                .get(name)
                .ok_or(ManifestError::MissingRole(name))
                .map(Path::to_path_buf)
        };
        let dims = manifest.dimensions as usize;
        let vectors = VectorStore::load(&need(role::VECTORS)?, &need(role::VECTOR_KEYS)?, dims)
            .map_err(|e| SwapError::Load(e.to_string()))?;
        let mut catalog = load_catalog(&files).map_err(|e| SwapError::Load(e.to_string()))?;
        let profiles = files
            .get(role::PROFILES)
            .map_or_else(ProfileStore::empty, ProfileStore::load);
        let mean = vectors.compute_mean();
        let coverage = crate::coverage::Coverage::of(&catalog, &vectors);
        if let Some(advice) = coverage.advice() {
            warn!("{advice}");
        }
        let mut dropped = dropped;
        let seeds = load_seeds(&files, dims, &mut dropped);
        let vault = CentroidVault::compute(&catalog, &vectors);
        let db = need(role::CATALOG)?;
        require_text_index(&db)?;
        let texts = Arc::new(crate::texts::TitleTexts::new(&db));
        let group_map = groups::load(&db);
        let group_names = groups::load_names(&db);
        let vibe = vibe::load(&db, groups::vibe_members(&group_map));
        let taxonomy = load_taxonomy(
            &files,
            (role::TAXONOMY_VECTORS, role::TAXONOMY_ENTRIES),
            dims,
            &mean,
            &mut dropped,
        );
        let kids_taxonomy = load_taxonomy(
            &files,
            (role::KIDS_VECTORS, role::KIDS_ENTRIES),
            dims,
            &mean,
            &mut dropped,
        );
        let kids_channels = load_kids_channels(&files, &mut dropped);
        catalog.mark_childrens_channels(&kids_channels);
        Ok(Self {
            manifest,
            data_hash,
            topics: files
                .get(role::TOPICS_META)
                .map_or_else(TopicStore::default, TopicStore::load),
            fresh: files
                .get(role::FRESH)
                .map_or_else(FreshStore::default, FreshStore::load),
            events: files
                .get(role::EVENTS)
                .map_or_else(EventStore::default, EventStore::load),
            play_facts: PlayFacts::load(&files),
            kids_channels,
            people: PeopleIndex::load(&db),
            files,
            catalog,
            vectors,
            profiles,
            mean,
            seeds,
            vault,
            groups: group_map,
            group_names,
            vibe,
            taxonomy,
            kids_taxonomy,
            index: ArcSwapOption::empty(),
            row_prefixes: ArcSwapOption::empty(),
            dropped,
            texts,
            index_errors: AtomicU64::new(0),
            kept: crate::kept::Kept::default(),
            nearby: crate::near::Nearby::default(),
        })
    }

    /// A title's name, story and line in a language (a code such as `ar`), or None for English,
    /// an unknown title or no translation.
    #[must_use]
    pub fn title_text(&self, key: u32, lang: &str) -> Option<Arc<crate::texts::TitleText>> {
        let item = self.catalog.get(&key)?;
        self.texts.get(key, &item.media_type, item.title_id, lang)
    }

    /// A title's name in a language, from the names read once for that language; None for
    /// English or no translation.
    #[must_use]
    pub fn title_name(&self, key: u32, lang: &str) -> Option<String> {
        self.texts.name(key, lang)
    }

    /// True when the index holds and has not failed.
    #[must_use]
    pub fn index_healthy(&self) -> bool {
        self.index.load().is_some() && self.index_errors.load(Ordering::Relaxed) == 0
    }

    /// Width of the vectors.
    #[must_use]
    pub fn dims(&self) -> usize {
        self.vectors.dims
    }

    /// Open the index file when its stamp matches this set exactly. The one sided size test and
    /// the trust switch are gone.
    pub fn open_index(&self, path: &Path) -> bool {
        let Some(stamp) =
            read_stamp(path).filter(|stamp| stamp.matches(&self.data_hash, self.dims(), path))
        else {
            return false;
        };
        match HnswIndex::load(path, self.dims()) {
            Ok(index) => {
                self.use_index(index, path, &stamp);
                true
            }
            Err(error) => {
                warn!("Index not opened: {error}");
                false
            }
        }
    }

    /// Build the index, save it with its stamp, and start using it. Blocking.
    ///
    /// # Errors
    /// The build or the save failed.
    pub fn build_index(&self, path: &Path) -> Result<()> {
        let index = HnswIndex::build_from_store(&self.vectors)?;
        let stamp = index.save(path, &self.data_hash, self.dims())?;
        self.use_index(index, path, &stamp);
        Ok(())
    }

    fn use_index(&self, index: HnswIndex, path: &Path, stamp: &IndexStamp) {
        let index = Arc::new(index);
        self.index.store(Some(index.clone()));
        match row_prefixes::prepare(self, index.clone(), path, stamp) {
            Ok(prefixes)
                if self
                    .index
                    .load()
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &index)) =>
            {
                self.row_prefixes.store(prefixes.map(Arc::new));
            }
            Ok(_) => {}
            Err(error) => {
                warn!("Could not compile taxonomy rows; live retrieval remains available: {error}")
            }
        }
    }

    /// Ordered IDs for a fixed taxonomy row. Use the compiled result only at its
    /// original ANN depth. Changing depth and truncating a cached rerank differ.
    #[must_use]
    pub fn taxonomy_candidates(
        &self,
        taxonomy: &TaxonomyStore,
        row: usize,
        depth: usize,
    ) -> Arc<[u32]> {
        let Some(entry) = taxonomy.entries.get(row) else {
            return Arc::from([]);
        };
        if depth == TAXONOMY_PREFIX_DEPTH
            && let Some(prefixes) = self.row_prefixes.load().as_ref()
            && let Some(index) = self.index.load().as_deref()
            && let Some(ids) = prefixes.get(index, taxonomy, row)
        {
            return ids;
        }
        self.nearest(&entry.embedding, depth)
            .into_iter()
            .map(|(key, _)| key)
            .collect::<Vec<_>>()
            .into()
    }

    /// Prepare exact retrieval over an eligible subset. A larger subset
    /// returns None so the caller can keep its existing bounded ANN path.
    pub fn scope_neighbours(
        &self,
        keys: impl IntoIterator<Item = u32>,
        max_rows: usize,
    ) -> Option<ScopedNeighbours<'_>> {
        if max_rows == 0 {
            return None;
        }
        let mut rows = Vec::new();
        for key in keys {
            let (Some(row), Some(item)) = (self.vectors.index_of(key), self.catalog.get(&key))
            else {
                continue;
            };
            if self.vectors.is_zero_row(row) {
                continue;
            }
            if rows.len() == max_rows {
                return None;
            }
            rows.push((row, crate::quality::popularity_penalty(item.popularity)));
        }
        // Scan the query-independent f16 buffer in storage order.
        rows.sort_unstable_by_key(|&(row, _)| row);
        Some(ScopedNeighbours {
            vectors: &self.vectors,
            rows,
        })
    }

    /// Nearest titles by cosine, reranked by popularity: by a scan of every row where that is no
    /// more work, else by the index. Both rank the same way.
    #[must_use]
    pub fn nearest(&self, query: &[f32], k: usize) -> Vec<(u32, f32)> {
        let found = self.keys_scanned(query, k);
        let mut results = found.unwrap_or_else(|| self.by_index(query, k));
        rank_neighbours(&self.catalog, &mut results);
        results
    }

    /// The nearest titles by a scan, where [`Self::scanned`] has one.
    pub(crate) fn keys_scanned(&self, query: &[f32], k: usize) -> Option<Vec<(u32, f32)>> {
        let rows = self.scanned(query, &[k])?.into_iter();
        Some(
            rows.map(|(row, _)| row as usize)
                .map(|row| (self.vectors.ids[row], self.vectors.likeness(query, row)))
                .collect(),
        )
    }

    /// The rows nearest to `query` by a scan, when that is no more work than the index, or while
    /// there is no index. `depths` is as in [`crate::vectors::VectorStore::scan`].
    pub(crate) fn scanned(&self, query: &[f32], depths: &[usize]) -> Option<Vec<(u32, f32)>> {
        let deepest = *depths.last()?;
        if self.vectors.scan_is_quicker(deepest) || self.index.load().is_none() {
            return self.vectors.scan(query, depths);
        }
        None
    }

    /// The nearest titles by the index, the nearest first, or by the exact scan when it fails.
    pub(crate) fn by_index(&self, query: &[f32], k: usize) -> Vec<(u32, f32)> {
        let guard = self.index.load();
        let found = guard
            .as_ref()
            .and_then(|index| match index.search(query, k) {
                Ok(found) => Some(found),
                Err(error) => {
                    // counted and logged, so a broken index cannot pass for a ready one
                    warn!("Index search failed, the exact scan answers: {error}");
                    self.index_errors.fetch_add(1, Ordering::Relaxed);
                    None
                }
            });
        found.unwrap_or_else(|| self.vectors.brute_force_topk(query, k))
    }
}

pub(crate) fn rank_neighbours(catalog: &CatalogMap, results: &mut [(u32, f32)]) {
    for (id, sim) in results.iter_mut() {
        if let Some(item) = catalog.get(id) {
            *sim = crate::quality::rerank_score(*sim, item.popularity);
        }
    }
    results.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
}

/// Reusable search domain for a set of queries sharing an eligibility rule.
/// Membership is decided by the caller before any query scores titles.
pub struct ScopedNeighbours<'a> {
    vectors: &'a VectorStore,
    rows: Vec<(usize, f32)>,
}

impl ScopedNeighbours<'_> {
    /// Rank eligible rows by the final cosine and popularity score.
    /// The caller can parallelize across queries, so this scan stays local to one worker.
    #[must_use]
    pub fn top(&self, query: &[f32], limit: usize) -> Vec<u32> {
        if limit == 0 || query.len() != self.vectors.dims {
            return Vec::new();
        }
        let mut scores: Vec<_> = self
            .rows
            .iter()
            .map(|&(row, penalty)| {
                let score = crate::vectors::cosine_sim_f16(query, self.vectors.row(row)) - penalty;
                (self.vectors.ids[row], score)
            })
            .collect();
        let order = |a: &(u32, f32), b: &(u32, f32)| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0));
        if scores.len() > limit {
            scores.select_nth_unstable_by(limit, order);
            scores.truncate(limit);
        }
        scores.sort_unstable_by(order);
        scores.into_iter().map(|(key, _)| key).collect()
    }
}

impl TitleLookup for DataSet {
    fn title(&self, key: u32) -> Option<&CatalogItem> {
        self.catalog.get(&key)
    }

    fn title_profile(&self, key: u32) -> Option<&TitleProfile> {
        self.profiles.get(key)
    }
}

/// Search reads a full text table. With none its text step would quietly find nothing, so a set
/// without one is refused at load.
fn require_text_index(db: &Path) -> Result<(), SwapError> {
    let refused = |error: rusqlite::Error| SwapError::Load(error.to_string());
    let conn = crate::sqlite::open_read_only(db).map_err(refused)?;
    let found: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'catalog_fts'",
            [],
            |row| row.get(0),
        )
        .map_err(refused)?;
    if found == 0 {
        return Err(SwapError::Load(String::from(
            "the catalogue has no text index",
        )));
    }
    Ok(())
}

/// Seeds are optional, so a bad file is dropped and never stops the set.
fn load_seeds(files: &DataFiles, dims: usize, dropped: &mut Vec<String>) -> ClusterSeeds {
    let Some(path) = files.get(role::SEEDS) else {
        return ClusterSeeds::default();
    };
    let mut seeds = ClusterSeeds::load(path, dims).unwrap_or_else(|error| {
        warn!("Seeds left out: {error}");
        dropped.push(role::SEEDS.to_owned());
        ClusterSeeds::default()
    });
    seeds.read_names(files.get(role::SEED_NAMES), files.get(role::SEED_GROUPS));
    seeds
}

/// The set's children's channel names. The data builder writes this file for every set and marks
/// it required, so its bytes are checked like any other. A set that names no such file at all
/// leaves the list empty: the channel clause of the children's title rule then does not fire, the
/// role is named in `dropped` and the reason is logged, so the loss is stated and not silent.
fn load_kids_channels(files: &DataFiles, dropped: &mut Vec<String>) -> KidsChannels {
    let Some(path) = files.get(role::KIDS_CHANNELS) else {
        warn!(
            "The set names no children's channels, so that part of the children's title rule is off"
        );
        dropped.push(role::KIDS_CHANNELS.to_owned());
        return KidsChannels::default();
    };
    let channels = crate::channels::load(path);
    if channels.is_empty() {
        dropped.push(role::KIDS_CHANNELS.to_owned());
    }
    channels
}

/// Row definitions, centred on the corpus mean, with an empty store when absent or bad.
fn load_taxonomy(
    files: &DataFiles,
    (vectors, entries): (&str, &str),
    dims: usize,
    mean: &[f32],
    dropped: &mut Vec<String>,
) -> Arc<TaxonomyStore> {
    let (Some(bin), Some(json)) = (files.get(vectors), files.get(entries)) else {
        return TaxonomyStore::from_raw(Vec::new());
    };
    match TaxonomyStore::load(bin, json, dims) {
        Ok(mut store) => {
            if let Some(owned) = Arc::get_mut(&mut store) {
                owned.center_with(mean);
            }
            store
        }
        Err(error) => {
            warn!("Row definitions left out: {error}");
            dropped.push(entries.to_owned());
            TaxonomyStore::from_raw(Vec::new())
        }
    }
}

/// A set may only move forward in time. An equal build time passes, because a daily job writes a
/// new manifest around a new daily file and keeps the build time of the export it came from. The
/// build time decides and not `dataset_version`, which is a name with no order.
fn refuse_older(offered: &DatasetManifest, in_service: &DatasetManifest) -> Result<(), SwapError> {
    if offered.built_at_ms < in_service.built_at_ms {
        return Err(SwapError::Older {
            offered_ms: offered.built_at_ms,
            in_service_ms: in_service.built_at_ms,
        });
    }
    Ok(())
}

/// The one pointer every request reads. The swap is atomic and keeps the last good set.
pub struct DataSlot {
    current: ArcSwap<DataSet>,
    manifest_path: PathBuf,
    trust: DataTrust,
    swap_lock: Mutex<()>,
}

impl DataSlot {
    /// Load the first set against the keys this server holds.
    ///
    /// # Errors
    /// The set was refused, a key is missing included. With no good set there is nothing to serve.
    pub fn open(manifest_path: &Path, trust: DataTrust) -> Result<Self, SwapError> {
        Ok(Self {
            current: ArcSwap::from_pointee(DataSet::load(manifest_path, &trust)?),
            manifest_path: manifest_path.to_path_buf(),
            trust,
            swap_lock: Mutex::new(()),
        })
    }

    /// The set in use.
    #[must_use]
    pub fn load(&self) -> Arc<DataSet> {
        self.current.load_full()
    }

    /// Read the manifest again. A changed set is validated and loaded first; a refused one leaves
    /// the current set in place. `ready` is handed the new set before anyone is served from it, so
    /// what takes seconds to work out makes nobody wait. True when the set changed.
    ///
    /// # Errors
    /// The new set was refused: a bad signature or file, or a set older than the one in service.
    pub fn reload(&self, ready: impl FnOnce(&DataSet)) -> Result<bool, SwapError> {
        let swap = self
            .swap_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (offered, hash) = DatasetManifest::read(&self.manifest_path)?;
        let serving = self.load();
        if hash == serving.data_hash {
            return Ok(false);
        }
        // Refuse an older set before reading a whole one off disk. The manifest is unsigned at
        // this point, which only ever refuses: `adopt` checks the signed one again.
        refuse_older(&offered, &serving.manifest)?;
        let next = DataSet::load(&self.manifest_path, &self.trust)?;
        ready(&next);
        self.adopt(&swap, next)
    }

    /// Put a loaded set in service, or refuse it. Every swap goes through here, so the age rule
    /// holds for every caller and the last good set keeps serving when it does not.
    ///
    /// The swap lock is an argument, not something this takes itself: the check and the store
    /// must be one step, or two callers could each read the current set, each find itself newer,
    /// and the older one land last. `swap_lock` is a plain mutex and is not reentrant, so a
    /// caller that already holds it — `reload` does — cannot have this take it again. Asking for
    /// the guard is what makes a swap without the lock impossible to write rather than a rule in
    /// this comment.
    fn adopt(&self, _swap: &MutexGuard<'_, ()>, next: DataSet) -> Result<bool, SwapError> {
        refuse_older(&next.manifest, &self.load().manifest)?;
        info!("Data set {} in use", next.manifest.dataset_version);
        self.current.store(Arc::new(next));
        Ok(true)
    }
}
