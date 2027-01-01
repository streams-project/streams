//! From a screen name to a safe answer. Rows are built and kept per surface, genre, tier and class;
//! the viewer's blocked names apply last, per request, when each title is turned into a tile.

use std::collections::{HashMap as StdMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

static DEFAULT_GAMES_ENABLED: AtomicBool = AtomicBool::new(false);

/// Configure the process-wide default for the opt-in Games surface from the binary entrypoint.
pub fn set_games_enabled_default(enabled: bool) {
    DEFAULT_GAMES_ENABLED.store(enabled, Ordering::Relaxed);
}

use contract::EpisodeRef;
use contract::TitleKind;
use contract::client::DeviceClass;
use contract::error::Notice;
use contract::screen::{
    CalendarDay, Cursor, GateLine, GateLineKind, Nav, NavItem, RefreshTrigger, ScreenName,
    SectionKind,
};
use moka::sync::Cache;
use server_catalog::DataSet;
use server_catalog::det::HashSet;
use server_catalog::manifest::role;
use server_domain::catalog::CatalogItem;
use server_rules::age::{RatingSystem, age_mark};
use server_rules::answer::{
    Cards, DetailExtras, Images, SafeMore, SafeProfileGate, SafeScreen, SafeSection,
    SafeSuggestions, SafeTile, SafeTitleDetail, TileExtras,
};
use server_rules::{Tier, Viewer, Visible};
use thiserror::Error;

use crate::cursor::{CursorError, CursorKey, Position};
use crate::genre_pages::{Surface, page as genre_page};
use crate::genre_spec::{GenreSpec, resolve};
use crate::page::{FIRST_SCREEN, PageAsk, PageContext, Row, RowItem, SLOT_MS, SharedPagePool};
use crate::plan::{INITIAL_ROWS, INITIAL_ROWS_GENRE, MIN_ROWS_FLOOR, PagePlan, ROWS_CAP, page_cap};
use crate::requests::RequestStore;
use crate::search::{TitleIndex, load_aliases, search_keys};
use crate::signals::Signals;
use crate::tags::{item_badges, item_tags};
use crate::words::{Books, Words};

/// Seconds a screen stays good on a client.
const SCREEN_TTL_S: u32 = 30;
/// Tiles sent with a row, and the most one page of a row holds. The rest are read through its
/// cursor, a page at a time.
pub(crate) const ROW_PAGE: usize = 24;
/// A row with fewer titles after sharing out is dropped.
const MIN_ROW_ITEMS: usize = 4;
/// A profile's own list makes a row from its first title.
const MIN_OWN_ROW_ITEMS: usize = 1;
/// Full rows are kept for paging.
const ROWS_IDLE_S: u64 = 1800;
/// Bytes the rows of all pages may hold, as an estimate.
const ROWS_KEPT_BYTES: u64 = 96 * 1024 * 1024;
const SHARED_POOLS_BYTES: u64 = 64 * 1024 * 1024;
const TILE_CACHE_CAPACITY: u64 = 16_384;
/// A row without its titles: its name, its kind and the facts for the client.
const BYTES_PER_ROW: usize = 512;
/// The longest search kept, in bytes. A longer one is nobody else's.
const KEPT_QUERY: usize = 48;
/// Names a suggestion holds at most.
const SUGGESTED: usize = 12;
const KEPT_SEARCHES: u64 = 8192;
const KEPT_MORE_LIKE: u64 = 16_384;
/// Tiers times the days one set is in service for.
const KEPT_NEW: u64 = 16;
/// Titles a search screen shows.
const SEARCH_TITLES: usize = 40;
/// Titles on the search page before anything is typed.
const RECOMMENDED_TITLES: usize = 24;
/// Most notification tiles.
const NOTIFICATIONS_MAX: usize = 12;

/// Why a screen has no answer.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum PageError {
    #[error("no such page")]
    NotFound,
    #[error("this page is not offered now")]
    Refused,
    #[error("this feature is off")]
    Off(&'static str),
    #[error("the cursor was not written for this caller")]
    BadCursor,
}

/// What a page may read about a profile. Consent decides what is filled in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Personal {
    pub signals: Signals,
    /// Genre weights, empty with consent off.
    pub taste: Vec<(String, f32)>,
    /// Titles this profile started, for leaving out of rows.
    pub seen: Vec<u32>,
    /// Percent watched and episode of each Continue Watching title.
    pub progress: StdMap<u32, (u32, Option<EpisodeRef>)>,
}

/// One request for a screen.
#[derive(Clone, Debug)]
pub struct ScreenAsk {
    pub screen: ScreenName,
    pub genre: Option<String>,
    pub class: DeviceClass,
    pub now_ms: u64,
    /// Whose answer this is, for cursors: the session and profile, or `visitor`.
    pub owner: String,
    /// Seeds a session's rotation. Empty with consent off.
    pub seed: String,
    pub personal: Personal,
    /// Row titles the operator took off every page, lower case.
    pub blocked_rows: Vec<String>,
    /// The profile's language: the page's words, row names and title text are in it, with
    /// English for whatever it lacks. Empty speaks English.
    pub language: String,
}

/// The facts of one data set, or of one being read. Whoever asks for a set waits for its own facts
/// only, so a set made ready holds up nobody served from the one before.
struct SetSlot {
    hash: String,
    facts: OnceLock<Arc<SetFacts>>,
}

/// Sets whose facts are held: the one in service, and the one before it or after it.
const SETS: usize = 2;

/// Facts built once per data set.
struct SetFacts {
    requests: RequestStore,
    search: OnceLock<(TitleIndex, Vec<Vec<String>>)>,
    /// What a search found, for a word many people type.
    found: Cache<(Tier, usize, String), Arc<[u32]>>,
    /// More Like This of a title.
    more_like: Cache<(Tier, u32), Arc<[u32]>>,
    /// The rows of `new` on a day.
    new_rows: Cache<(Tier, i64), KeptRows>,
}

/// The kept value of `key`, or a new one. One made while the catalogue file could not be read lacks
/// something: it is answered with and not kept.
fn kept_when_whole<K, V>(kept: &Cache<K, V>, data: &DataSet, key: K, make: impl Fn() -> V) -> V
where
    K: std::hash::Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    let mut lacking = None;
    let whole = kept.optionally_get_with(key, || {
        let faults = data.faults();
        let made = make();
        if data.faults() == faults {
            return Some(made);
        }
        lacking = Some(made);
        None
    });
    whole.or(lacking).unwrap_or_else(make)
}

impl SetFacts {
    fn searched(&self, data: &DataSet) -> &(TitleIndex, Vec<Vec<String>>) {
        self.search
            .get_or_init(|| (TitleIndex::build(data), load_aliases(data)))
    }

    fn search_keys(&self, data: &DataSet, tier: Tier, query: &str, limit: usize) -> Arc<[u32]> {
        let find = || {
            let (titles, aliases) = self.searched(data);
            Arc::from(search_keys(data, titles, aliases, tier, query, limit))
        };
        if query.len() > KEPT_QUERY {
            return find();
        }
        kept_when_whole(&self.found, data, (tier, limit, query.to_owned()), find)
    }
}

/// Rows kept for one key.
type KeptRows = Arc<Vec<Row>>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SharedPoolKey {
    data_hash: String,
    surface: &'static str,
    genre: Option<String>,
    language: Option<String>,
    collection: Option<String>,
    tier: &'static str,
    slot: u64,
    wanted: usize,
}

/// Everything the rows of a page are built from. It holds what the builder reads of a profile, not
/// a count of its changes, so a changed list is never answered with old rows, and a play position,
/// which changes no row, rebuilds nothing.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct RowsKey {
    page: SharedPoolKey,
    seed: String,
    signals: Signals,
    /// Genre and the bits of its weight.
    taste: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TileCacheKey {
    data_hash: String,
    tier: &'static str,
    lang: String,
    today: i64,
    key: u32,
    /// Its place in a Top 10, which its badge says.
    rank: Option<u32>,
}

#[derive(Clone)]
struct CachedTile {
    proof: server_rules::TierVisible,
    tile: SafeTile,
}

/// Everything that builds pages.
pub struct Pages {
    key: CursorKey,
    images: Images,
    words: Words,
    rows: Cache<RowsKey, KeptRows>,
    shared_pools: Cache<SharedPoolKey, Arc<SharedPagePool>>,
    tiles: Cache<TileCacheKey, Option<CachedTile>>,
    caps: Cache<String, usize>,
    gates: Cache<String, Arc<Vec<crate::gate::GatePick>>>,
    sets: Mutex<VecDeque<Arc<SetSlot>>>,
    games_enabled: Option<bool>,
}

impl std::fmt::Debug for Pages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pages")
    }
}

/// The kept page a request belongs to.
struct Shape {
    surface: Surface,
    spec: Option<GenreSpec>,
    language: Option<String>,
    collection: Option<String>,
    tier: Tier,
}

/// Seconds a chooser's titles stay good.
const GATE_TTL_S: u32 = 3600;

/// The wire facts of a chosen line. A day the contract cannot read drops the title.
fn gate_line(line: &crate::gate::Line) -> Option<GateLine> {
    use crate::gate::Line;
    let plain = |kind| GateLine {
        kind,
        date: None,
        rank: None,
        media: None,
    };
    Some(match line {
        Line::Coming(day) => GateLine {
            date: Some(CalendarDay::parse(day).ok()?),
            ..plain(GateLineKind::Coming)
        },
        Line::SeasonsComing(day) => GateLine {
            date: Some(CalendarDay::parse(day).ok()?),
            ..plain(GateLineKind::SeasonsComing)
        },
        Line::Ranked { rank, kind } => GateLine {
            rank: Some(*rank),
            media: Some(if *kind == "tv" {
                TitleKind::Tv
            } else {
                TitleKind::Movie
            }),
            ..plain(GateLineKind::Ranked)
        },
        Line::None => plain(GateLineKind::None),
    })
}

impl SharedPoolKey {
    fn of(data: &DataSet, ask: &ScreenAsk, shape: &Shape, slot: u64, wanted: usize) -> Self {
        Self {
            data_hash: data.data_hash.clone(),
            surface: shape.surface.word(),
            genre: ask.genre.clone(),
            language: shape.language.clone(),
            collection: shape.collection.clone(),
            tier: shape.tier.as_str(),
            slot,
            wanted,
        }
    }
}

fn slot_of(now_ms: u64) -> u64 {
    now_ms / SLOT_MS
}

fn screen_word(name: ScreenName) -> String {
    serde_json::to_value(name)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn screen_of_word(word: &str) -> Option<ScreenName> {
    serde_json::from_value(serde_json::Value::from(word)).ok()
}

fn weigh(rows: &KeptRows) -> u32 {
    let bytes: usize = rows
        .iter()
        .map(|row| BYTES_PER_ROW + row.items.len() * size_of::<RowItem>())
        .sum();
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

impl Pages {
    /// Pages with a random cursor key.
    #[must_use]
    pub fn new(images: Images) -> Self {
        Self::with_key(images, CursorKey::random())
    }

    /// Pages with a cursor key.
    #[must_use]
    pub fn with_key(images: Images, key: CursorKey) -> Self {
        Self {
            key,
            images,
            words: Words::default(),
            rows: Cache::builder()
                .max_capacity(ROWS_KEPT_BYTES)
                .weigher(|_, rows: &KeptRows| weigh(rows))
                .time_to_idle(Duration::from_secs(ROWS_IDLE_S))
                .build(),
            shared_pools: Cache::builder()
                .max_capacity(SHARED_POOLS_BYTES)
                .weigher(|_, pool: &Arc<SharedPagePool>| {
                    u32::try_from(pool.approx_bytes()).unwrap_or(u32::MAX)
                })
                .time_to_live(Duration::from_millis(SLOT_MS))
                .build(),
            tiles: Cache::builder()
                .max_capacity(TILE_CACHE_CAPACITY)
                .time_to_live(Duration::from_millis(SLOT_MS))
                .build(),
            caps: Cache::builder()
                .max_capacity(4096)
                .time_to_live(Duration::from_millis(SLOT_MS))
                .build(),
            gates: Cache::builder()
                .max_capacity(64)
                .time_to_live(Duration::from_secs(u64::from(GATE_TTL_S)))
                .build(),
            sets: Mutex::default(),
            games_enabled: None,
        }
    }

    /// Explicitly enable or disable the opt-in `ScreenName::Games` surface (default OFF).
    #[must_use]
    pub const fn with_games(mut self, enabled: bool) -> Self {
        self.games_enabled = Some(enabled);
        self
    }

    fn games_enabled(&self) -> bool {
        self.games_enabled
            .unwrap_or_else(|| DEFAULT_GAMES_ENABLED.load(Ordering::Relaxed))
    }

    /// Use the wide cards this finds for titles the data set chose none for.
    pub fn use_cards(&mut self, cards: Arc<dyn Cards>) {
        self.images = self.images.clone().with_cards(cards);
    }

    /// The picture of one episode, under this set's image address.
    #[must_use]
    pub fn still(&self, path: Option<&str>) -> Vec<contract::screen::Image> {
        self.images.still(path)
    }

    /// These pages, with this brand's name in their words.
    #[must_use]
    pub fn branded(mut self, name: &str) -> Self {
        self.words = Words::new(name).with_books(self.words.books());
        self
    }

    /// These pages, reading every language's words from the strings folder.
    #[must_use]
    pub fn speaking_from(mut self, books: Arc<Books>) -> Self {
        self.words = self.words.with_books(books);
        self
    }

    /// A row's title in a language: its key with its arguments, a title named in it in that
    /// language, else the row's name translated whole.
    fn row_title(&self, data: &DataSet, row: &Row, lang: &str) -> String {
        let words = self.words.speaking(lang);
        let meta = row.meta.as_ref();
        // A row about one title names that title as the language does.
        let named = (words.lang() != crate::words::ENGLISH_CODE)
            .then_some(meta)
            .flatten()
            .and_then(|meta| meta.get("reason"))
            .and_then(|reason| {
                let id = u32::try_from(reason.get("id")?.as_u64()?).ok()?;
                let kind = reason.get("media_type")?.as_str()?;
                data.title_name(server_catalog::catalog::item_key(kind, id), words.lang())
            })
            .filter(|name| !name.is_empty());
        let args = named.and_then(|name| {
            let mut args = meta?.get("title_args")?.as_object()?.clone();
            args.insert(String::from("title"), serde_json::Value::String(name));
            Some(args)
        });
        words.row_title(meta, &row.title, args.as_ref())
    }

    /// Read what is read once for a set, so the first to ask does not wait for it.
    pub fn ready(&self, data: &DataSet) {
        self.facts(data).searched(data);
        // The menu asks how full each genre's page is.
        for tier in Tier::ALL {
            let _menu = self.nav(data, tier, "");
        }
    }

    fn facts(&self, data: &DataSet) -> Arc<SetFacts> {
        let slot = {
            let mut sets = self
                .sets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(slot) = sets.iter().find(|slot| slot.hash == data.data_hash) {
                slot.clone()
            } else {
                let slot = Arc::new(SetSlot {
                    hash: data.data_hash.clone(),
                    facts: OnceLock::new(),
                });
                sets.push_front(slot.clone());
                sets.truncate(SETS);
                slot
            }
        };
        slot.facts.get_or_init(|| Self::read_facts(data)).clone()
    }

    fn read_facts(data: &DataSet) -> Arc<SetFacts> {
        let requests = data
            .files
            .get(role::REQUESTS)
            .map_or_else(RequestStore::default, |path| {
                RequestStore::load(path, &data.catalog, &data.vectors, &data.mean, &data.events)
            });
        Arc::new(SetFacts {
            requests,
            search: OnceLock::new(),
            found: Cache::new(KEPT_SEARCHES),
            more_like: Cache::new(KEPT_MORE_LIKE),
            new_rows: Cache::new(KEPT_NEW),
        })
    }

    fn shape(data: &DataSet, viewer: &Viewer, ask: &ScreenAsk) -> Result<Shape, PageError> {
        let today = server_catalog::taxonomy::month_day(ask.now_ms);
        let mut shape = Shape {
            surface: Surface::Both,
            spec: None,
            language: None,
            collection: None,
            tier: viewer.tier(),
        };
        match ask.screen {
            ScreenName::Home => {}
            ScreenName::Films => shape.surface = Surface::Movie,
            ScreenName::Series => shape.surface = Surface::Tv,
            // an adult who opens Kids sees what a child would, never the other way round
            ScreenName::Kids => shape.tier = viewer.tier().min(Tier::OlderKids),
            ScreenName::Language => {
                let code = ask
                    .genre
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let plain =
                    (1..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic());
                if !plain {
                    return Err(PageError::NotFound);
                }
                shape.language = Some(code);
            }
            ScreenName::Genre => {
                let asked = ask
                    .genre
                    .as_deref()
                    .map(str::trim)
                    .filter(|g| !g.is_empty())
                    .ok_or(PageError::NotFound)?;
                if let Some(id) = asked.strip_prefix("collection.") {
                    let plain = !id.is_empty()
                        && id.len() <= 48
                        && id
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
                    if !plain {
                        return Err(PageError::NotFound);
                    }
                    shape.collection = Some(id.to_owned());
                    return Ok(shape);
                }
                let (name, surface) = match (asked.strip_prefix("event."), genre_page(asked)) {
                    (Some(event), _) => (event, Surface::Both),
                    (None, Some(page)) => (page.name, page.surface),
                    (None, None) => return Err(PageError::NotFound),
                };
                let spec = resolve(name, surface.word(), &data.events);
                if !spec.in_season(&data.events, today) {
                    return Err(PageError::Refused);
                }
                if matches!(spec, GenreSpec::Unsupported | GenreSpec::Name(_)) {
                    return Err(PageError::NotFound);
                }
                shape.surface = surface;
                shape.spec = Some(spec);
            }
            _ => return Err(PageError::NotFound),
        }
        Ok(shape)
    }

    fn cap(&self, data: &DataSet, shape: &Shape, composed: bool) -> usize {
        if shape.spec.is_none() && shape.language.is_none() {
            return usize::MAX;
        }
        let key = format!(
            "{}|{}|{:?}|{:?}|{}",
            data.data_hash,
            shape.surface.word(),
            shape.spec,
            shape.language,
            shape.tier.as_str()
        );
        self.caps.get_with(key, || {
            page_cap(
                data,
                shape.surface.word(),
                shape.spec.as_ref(),
                shape.language.as_deref(),
                shape.tier,
                composed,
            )
        })
    }

    fn shared_pool(
        &self,
        data: &DataSet,
        ask: &ScreenAsk,
        shape: &Shape,
        slot: u64,
        wanted: usize,
    ) -> Arc<SharedPagePool> {
        let key = SharedPoolKey::of(data, ask, shape, slot, wanted);
        self.shared_pools.get_with(key, || {
            let set = self.facts(data);
            let composed = set.requests.version >= 2;
            let plan = PagePlan::new(
                self.cap(data, shape, composed),
                shape.spec.is_some(),
                shape.language.is_some(),
                wanted,
            );
            let signals = Signals::default();
            let page = PageAsk {
                surface: shape.surface.word(),
                genre: ask.genre.as_deref().filter(|_| shape.spec.is_some()),
                genre_spec: shape.spec.as_ref(),
                language: shape.language.as_deref(),
                tier: shape.tier,
                late_night: false,
                taste: vec![0.0; data.vectors.dims],
                target_rows: plan.target_rows,
                session: "",
                signals: &signals,
                now_ms: ask.now_ms,
            };
            let context = PageContext::new(data, &set.requests, page);
            let mut pool = context.prebake_shared_pool(shape.collection.as_deref());
            // Pre-build English base tiles for all keys reachable from this shared pool.
            let today = server_catalog::fresh::days_of_ms(ask.now_ms);
            let mut en_tiles = rustc_hash::FxHashMap::default();
            for key in pool.collect_item_ids() {
                if let Some(held) = self.held_tile(data, shape.tier, key, None, today, "") {
                    en_tiles.insert(key, (held.proof, held.tile));
                }
            }
            pool.en_tiles = en_tiles;
            Arc::new(pool)
        })
    }

    fn build_base_tile(
        &self,
        data: &DataSet,
        tier_viewer: &Viewer,
        key: u32,
        rank: Option<u32>,
        today: i64,
        lang: &str,
    ) -> Option<(server_rules::TierVisible, SafeTile)> {
        let proof = tier_viewer.tier_check(data, key)?;
        let title = tier_viewer.visible(data, proof)?;
        let item = title.item();
        let release = data
            .fresh
            .get(&item.media_type, item.title_id)
            .map(|fresh| fresh.release_date.as_str());
        let extras = TileExtras {
            badges: item_badges(rank, release, today),
            tags: item_tags(data.profiles.get(item.id), &item.genres, 3),
            episode: None,
            percent: None,
        };
        let base = SafeTile::new(title, &self.images, extras)?;
        let tile = self.named_tile(data, key, lang, base);
        Some((proof, tile))
    }

    /// All rows of a page, built once per key while kept.
    fn rows_with_pool(
        &self,
        data: &DataSet,
        ask: &ScreenAsk,
        shape: &Shape,
        slot: u64,
        wanted: usize,
        precomputed_pool: Option<&SharedPagePool>,
    ) -> KeptRows {
        let key = RowsKey {
            page: SharedPoolKey::of(data, ask, shape, slot, wanted),
            seed: ask.seed.clone(),
            signals: ask.personal.signals.clone(),
            taste: ask
                .personal
                .taste
                .iter()
                .map(|(genre, weight)| (genre.clone(), weight.to_bits()))
                .collect(),
        };
        self.rows.get_with(key, || {
            Arc::new(self.build_rows(data, ask, shape, slot, wanted, precomputed_pool))
        })
    }

    fn build_rows(
        &self,
        data: &DataSet,
        ask: &ScreenAsk,
        shape: &Shape,
        slot: u64,
        wanted: usize,
        precomputed_pool: Option<&SharedPagePool>,
    ) -> Vec<Row> {
        let owned_pool;
        let pool = match precomputed_pool {
            Some(p) => p,
            None => {
                owned_pool = self.shared_pool(data, ask, shape, slot, wanted);
                &owned_pool
            }
        };
        if let Some(collection_rows) = &pool.collection_rows {
            return collection_rows.clone();
        }
        let set = self.facts(data);
        let composed = set.requests.version >= 2;
        let plan = PagePlan::new(
            self.cap(data, shape, composed),
            shape.spec.is_some(),
            shape.language.is_some(),
            wanted,
        );
        let taste = if ask.personal.taste.is_empty() {
            vec![0.0; data.vectors.dims]
        } else {
            data.vault.blend_taste(&ask.personal.taste)
        };
        let seed = if ask.seed.is_empty() {
            String::new()
        } else {
            format!("{}|{slot}", ask.seed)
        };
        let page = PageAsk {
            surface: shape.surface.word(),
            genre: ask.genre.as_deref().filter(|_| shape.spec.is_some()),
            genre_spec: shape.spec.as_ref(),
            language: shape.language.as_deref(),
            tier: shape.tier,
            late_night: false,
            taste,
            target_rows: plan.target_rows,
            session: &seed,
            signals: &ask.personal.signals,
            now_ms: ask.now_ms,
        };
        let context = PageContext::new(data, &set.requests, page);
        context.build_page_from_pool(pool)
    }

    fn tile(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        row: &Row,
        key: u32,
        rank: Option<u32>,
        ask: &ScreenAsk,
    ) -> Option<SafeTile> {
        self.tile_with_pool(data, viewer, row, key, rank, ask, None)
    }

    /// The one copy of a tile that every page showing it at this tier and in this language holds.
    fn held_tile(
        &self,
        data: &DataSet,
        tier: Tier,
        key: u32,
        rank: Option<u32>,
        today: i64,
        language: &str,
    ) -> Option<CachedTile> {
        let cache_key = TileCacheKey {
            data_hash: data.data_hash.clone(),
            tier: tier.as_str(),
            lang: self.words.code_of(language).to_owned(),
            rank,
            today,
            key,
        };
        let visitor = Viewer::visitor(tier);
        let make = || {
            let (proof, tile) = self.build_base_tile(data, &visitor, key, rank, today, language)?;
            Some(CachedTile { proof, tile })
        };
        let held = self.tiles.get_with_by_ref(&cache_key, make)?;
        let title = visitor.visible(data, held.proof)?;
        if !self.images.found_since(title, &held.tile) {
            return Some(held);
        }
        let made = make();
        self.tiles.insert(cache_key, made.clone());
        made
    }

    /// A tile that says nothing of who asked, kept for everyone at the tier.
    fn plain_tile(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        key: u32,
        rank: Option<u32>,
        today: i64,
        language: &str,
    ) -> Option<SafeTile> {
        let held = self.held_tile(data, viewer.tier(), key, rank, today, language)?;
        // Always verify caller's per-profile blocked_titles + tier against the cached proof.
        viewer.visible(data, held.proof)?;
        Some(held.tile)
    }

    #[allow(clippy::too_many_arguments)]
    fn tile_with_pool(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        row: &Row,
        key: u32,
        rank: Option<u32>,
        ask: &ScreenAsk,
        pool: Option<&SharedPagePool>,
    ) -> Option<SafeTile> {
        let today = server_catalog::fresh::days_of_ms(ask.now_ms);
        if row.archetype != "continue" {
            if rank.is_none()
                && self.words.code_of(&ask.language) == crate::words::ENGLISH_CODE
                && let Some(p) = pool
                && p.en_tiles_tier == viewer.tier().as_str()
                && let Some((proof, tile)) = p.en_tiles.get(&key)
            {
                let title = viewer.visible(data, *proof)?;
                if !self.images.found_since(title, tile) {
                    return Some(tile.clone());
                }
            }
            return self.plain_tile(data, viewer, key, rank, today, &ask.language);
        }

        let title = viewer.see(data, key)?;
        let item = title.item();
        let release = data
            .fresh
            .get(&item.media_type, item.title_id)
            .map(|fresh| fresh.release_date.as_str());
        let progress = (row.archetype == "continue")
            .then(|| ask.personal.progress.get(&key))
            .flatten();
        let extras = TileExtras {
            badges: item_badges(rank, release, today),
            tags: item_tags(data.profiles.get(item.id), &item.genres, 3),
            episode: progress.and_then(|(_, episode)| episode.clone()),
            percent: progress.map(|(percent, _)| *percent),
        };
        SafeTile::new(title, &self.images, extras)
            .map(|tile| self.named_tile(data, key, &ask.language, tile))
    }

    /// A tile named as the language names its title, when the catalog has a translation.
    fn named_tile(&self, data: &DataSet, key: u32, lang: &str, tile: SafeTile) -> SafeTile {
        let code = self.words.code_of(lang);
        if code == crate::words::ENGLISH_CODE {
            return tile;
        }
        match data.title_name(key, code) {
            Some(name) => tile.named(&name),
            None => tile,
        }
    }

    /// A title page in the profile's language: name and story from the catalog's translations,
    /// genres by their names in the strings files, More Like This named the same way. English, or
    /// a title with no translation, keeps the catalog's own words.
    #[must_use]
    pub fn speak_title(
        &self,
        data: &DataSet,
        page: SafeTitleDetail,
        key: u32,
        lang: &str,
    ) -> SafeTitleDetail {
        let words = self.words.speaking(lang);
        if words.lang() == crate::words::ENGLISH_CODE {
            return page;
        }
        let code = words.lang().to_owned();
        let text = data.title_text(key, &code);
        let name = text
            .as_ref()
            .map(|text| text.title.clone())
            .unwrap_or_default();
        let overview = text
            .as_ref()
            .map(|text| text.overview.clone())
            .unwrap_or_default();
        page.speaking(
            &name,
            &overview,
            |genre| words.genre(genre),
            |title| {
                let kind = if title.kind() == contract::TitleKind::Tv {
                    "tv"
                } else {
                    "movie"
                };
                let key = server_catalog::catalog::item_key(kind, title.id());
                data.title_name(key, &code)
            },
        )
    }

    /// Rows with the seen titles out, titles shared out, short rows dropped, and each name checked
    /// on what remains. A viewer's own lists keep what it has seen.
    fn share_out(
        data: &DataSet,
        viewer: &Viewer,
        rows: &[Row],
        ask: &ScreenAsk,
        composed: bool,
        upto: &UpTo<'_>,
    ) -> Vec<Shown> {
        let seen = &ask.personal.seen;
        let seen: HashSet<u32> = seen.iter().copied().collect();
        let mut shown_before: HashSet<u32> = HashSet::default();
        let mut out = Vec::new();
        for (position, row) in rows.iter().enumerate() {
            if upto.reached(&out) {
                break;
            }
            if !ask.blocked_rows.is_empty() && ask.blocked_rows.contains(&row.title.to_lowercase())
            {
                continue;
            }
            let own_list = row.is_own_list();
            let chart = row.archetype == "trending";
            let fresh = |item: &&RowItem| own_list || !seen.contains(&item.id);
            // the blocked names apply here too, so a row is judged on what this viewer will get
            let allowed = |item: &&RowItem| viewer.see(data, item.id).is_some();
            let kept: Vec<u32> = if composed && !chart {
                let (mut head, mut tail, mut moved) = (Vec::new(), Vec::new(), Vec::new());
                for item in row.items.iter().filter(fresh).filter(allowed) {
                    if head.len() >= FIRST_SCREEN {
                        tail.push(item.id);
                    } else if shown_before.contains(&item.id) {
                        moved.push(item.id);
                    } else {
                        head.push(item.id);
                    }
                }
                head.into_iter().chain(tail).chain(moved).collect()
            } else {
                row.items
                    .iter()
                    .filter(fresh)
                    .filter(allowed)
                    .filter(|item| chart || own_list || !shown_before.contains(&item.id))
                    .map(|item| item.id)
                    .collect()
            };
            if kept.len()
                < if own_list {
                    MIN_OWN_ROW_ITEMS
                } else if row.archetype == "soon" {
                    crate::new_popular::MIN_UPCOMING_ITEMS
                } else {
                    MIN_ROW_ITEMS
                }
            {
                continue;
            }
            let promise = crate::row_label::Promise::of(&row.title);
            if !promise.is_empty() {
                let titles: Vec<&CatalogItem> = kept
                    .iter()
                    .filter_map(|key| data.catalog.get(key))
                    .collect();
                if !promise.kept_by(&titles) {
                    continue;
                }
            }
            shown_before.extend(
                kept.iter()
                    .take(if composed { FIRST_SCREEN } else { usize::MAX }),
            );
            out.push(Shown {
                id: format!("{}-{position}", row.archetype),
                position,
                keys: kept,
            });
        }
        out
    }

    fn position(
        &self,
        ask: &ScreenAsk,
        slot: u64,
        section: Option<String>,
        offset: usize,
    ) -> Cursor {
        Cursor(self.key.write(&Position {
            owner: ask.owner.clone(),
            screen: screen_word(ask.screen),
            genre: ask.genre.clone(),
            slot,
            section,
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn section(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
        slot: u64,
        rows: &[Row],
        shown: &Shown,
        pool: Option<&SharedPagePool>,
    ) -> SafeSection {
        let row = &rows[shown.position];
        let ranked = row.archetype == "trending";
        let tiles: Vec<SafeTile> = shown
            .keys
            .iter()
            .take(ROW_PAGE)
            .enumerate()
            .filter_map(|(n, key)| {
                let rank = ranked.then(|| u32::try_from(n + 1).unwrap_or(u32::MAX));
                self.tile_with_pool(data, viewer, row, *key, rank, ask, pool)
            })
            .collect();
        let kind = match row.archetype.as_str() {
            "trending" => SectionKind::Ranked,
            "continue" => SectionKind::Continue,
            _ => SectionKind::Row,
        };
        let cursor = (shown.keys.len() > ROW_PAGE)
            .then(|| self.position(ask, slot, Some(shown.id.clone()), ROW_PAGE));
        SafeSection::new(
            shown.id.clone(),
            kind,
            Some(self.row_title(data, row, &ask.language)),
            tiles,
            cursor,
        )
    }

    fn hero(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
        shape: &Shape,
        slot: u64,
        pool: Option<&SharedPagePool>,
    ) -> Option<SafeSection> {
        let seed = if ask.seed.is_empty() {
            String::new()
        } else {
            format!("{}|{slot}", ask.seed)
        };
        let keys = match pool.and_then(|p| p.hero_pool.as_ref()) {
            Some(hero_pool) => {
                hero_pool.keys(data, crate::hero::HERO_DEFAULT, &seed, &ask.personal.seen)
            }
            None => crate::hero::hero_keys(
                data,
                &crate::hero::HeroAsk {
                    tier: shape.tier,
                    surface: shape.surface.word(),
                    genre: shape.spec.as_ref(),
                    session: &seed,
                    limit: crate::hero::HERO_DEFAULT,
                    seen: &ask.personal.seen,
                },
            ),
        };
        let row = Row {
            title: String::new(),
            archetype: String::from("hero"),
            kind: String::new(),
            items: Vec::new(),
            meta: None,
        };
        let tiles: Vec<SafeTile> = keys
            .iter()
            .filter_map(|key| self.tile_with_pool(data, viewer, &row, *key, None, ask, pool))
            .collect();
        (!tiles.is_empty())
            .then(|| SafeSection::new(String::from("hero"), SectionKind::Hero, None, tiles, None))
    }

    fn wanted(ask: &ScreenAsk, shape: &Shape) -> usize {
        let genre = ask.genre.is_some() && (shape.spec.is_some() || shape.language.is_some());
        if genre {
            INITIAL_ROWS_GENRE
        } else {
            INITIAL_ROWS
        }
    }

    /// One screen for this viewer.
    ///
    /// # Errors
    /// `NotFound` for a name or genre with no page, `Refused` for an event out of season, and `Off`
    /// for a feature the operator left off.
    pub fn screen(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
    ) -> Result<SafeScreen, PageError> {
        match ask.screen {
            ScreenName::Help | ScreenName::Settings => return Err(PageError::NotFound),
            ScreenName::Search => return Ok(self.recommended_screen(data, viewer, ask)),
            ScreenName::Games => {
                if !self.games_enabled() {
                    return Err(PageError::Off("games"));
                }
                return Ok(self.games_screen(ask));
            }
            ScreenName::Clips => return Err(PageError::Off("clips")),
            ScreenName::MyList | ScreenName::Activity | ScreenName::Notifications => {
                return self.keyed_screen(data, viewer, ask);
            }
            ScreenName::Mine => return Ok(self.mine_screen(data, viewer, ask)),
            _ => {}
        }
        let shape = if ask.screen == ScreenName::New {
            Shape {
                surface: Surface::Both,
                spec: None,
                language: None,
                collection: None,
                tier: viewer.tier(),
            }
        } else {
            Self::shape(data, viewer, ask)?
        };
        let slot = slot_of(ask.now_ms);
        let pool = (ask.screen != ScreenName::New)
            .then(|| self.shared_pool(data, ask, &shape, slot, ROWS_CAP.max(MIN_ROWS_FLOOR)));
        let per_page = Self::wanted(ask, &shape);
        let (rows, shown) = self.rows_of_viewer(
            data,
            viewer,
            ask,
            &shape,
            slot,
            pool.as_deref(),
            &UpTo::Rows(per_page + 1),
        );
        let mut sections = Vec::new();
        if ask.screen != ScreenName::New && shape.collection.is_none() {
            sections.extend(self.hero(data, viewer, ask, &shape, slot, pool.as_deref()));
        }
        for row in shown.iter().take(per_page) {
            sections.push(self.section(data, viewer, ask, slot, &rows, row, pool.as_deref()));
        }
        let cursor = (shown.len() > per_page).then(|| self.position(ask, slot, None, per_page));
        Ok(SafeScreen::new(
            ask.screen,
            sections,
            SCREEN_TTL_S,
            refresh_triggers(),
            cursor,
        ))
    }

    fn games_screen(&self, ask: &ScreenAsk) -> SafeScreen {
        let play_label = self.words.speaking(&ask.language).say("common.play");
        let action_label = (!play_label.is_empty()).then_some(play_label);
        let sections = [
            ("game.paddle", "games.paddle", "Paddle", "/games/paddle"),
            ("game.plasma", "games.plasma", "Plasma", "/games/plasma"),
            (
                "game.breakwater",
                "games.breakwater",
                "Signal at Breakwater Point",
                "/games/breakwater",
            ),
        ]
        .into_iter()
        .map(|(id, label, name, address)| {
            SafeSection::notice(
                String::from(id),
                Notice {
                    label: String::from(label),
                    text: String::from(name),
                    action_label: action_label.clone(),
                    action_address: Some(String::from(address)),
                },
            )
        })
        .collect();
        SafeScreen::new(
            ScreenName::Games,
            sections,
            SCREEN_TTL_S,
            refresh_triggers(),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn rows_of_viewer(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
        shape: &Shape,
        slot: u64,
        pool: Option<&SharedPagePool>,
        upto: &UpTo<'_>,
    ) -> (KeptRows, Vec<Shown>) {
        let rows = if ask.screen == ScreenName::New {
            let today = server_catalog::fresh::days_of_ms(ask.now_ms);
            let build = || crate::new_popular::new_popular_rows(data, shape.tier, today);
            let kept = &self.facts(data).new_rows;
            kept.get_with((shape.tier, today), || Arc::new(build()))
        } else {
            self.rows_with_pool(data, ask, shape, slot, ROWS_CAP.max(MIN_ROWS_FLOOR), pool)
        };
        let composed = self.facts(data).requests.version >= 2;
        let shown = Self::share_out(data, viewer, &rows, ask, composed, upto);
        (rows, shown)
    }

    /// The viewer's own page: a row each for what they are watching, saved and liked, in that order.
    fn mine_screen(&self, data: &DataSet, viewer: &Viewer, ask: &ScreenAsk) -> SafeScreen {
        let signals = &ask.personal.signals;
        let parts = [
            (
                "continue",
                "row.continue_watching",
                SectionKind::Continue,
                "continue",
                &signals.recent,
            ),
            (
                "my-list",
                "row.my_list",
                SectionKind::Row,
                "list",
                &signals.saved,
            ),
            (
                "liked",
                "row.liked",
                SectionKind::Row,
                "liked",
                &signals.liked,
            ),
        ];
        let sections = parts
            .into_iter()
            .filter_map(|(id, key, kind, archetype, keys)| {
                let row = Row {
                    title: String::new(),
                    archetype: String::from(archetype),
                    kind: String::new(),
                    items: Vec::new(),
                    meta: None,
                };
                let tiles: Vec<SafeTile> = keys
                    .iter()
                    .filter_map(|title| self.tile(data, viewer, &row, *title, None, ask))
                    .collect();
                (!tiles.is_empty()).then(|| {
                    SafeSection::new(
                        String::from(id),
                        kind,
                        self.words.speaking(&ask.language).known(key),
                        tiles,
                        None,
                    )
                })
            })
            .collect();
        SafeScreen::new(ask.screen, sections, SCREEN_TTL_S, refresh_triggers(), None)
    }

    /// A screen whose titles come from the library or the fresh list.
    fn keyed_screen(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
    ) -> Result<SafeScreen, PageError> {
        let keys: Vec<u32> = match ask.screen {
            ScreenName::MyList => ask.personal.signals.saved.clone(),
            ScreenName::Activity => ask.personal.seen.clone(),
            _ => notification_keys(data, ask.now_ms),
        };
        let row = Row {
            title: String::new(),
            archetype: String::from(if ask.screen == ScreenName::Activity {
                "continue"
            } else {
                "grid"
            }),
            kind: String::new(),
            items: Vec::new(),
            meta: None,
        };
        let tiles: Vec<SafeTile> = keys
            .iter()
            .filter_map(|key| self.tile(data, viewer, &row, *key, None, ask))
            .collect();
        let section = SafeSection::new(String::from("grid"), SectionKind::Grid, None, tiles, None);
        Ok(SafeScreen::new(
            ask.screen,
            vec![section],
            SCREEN_TTL_S,
            refresh_triggers(),
            None,
        ))
    }

    /// The next part of a screen or a row. Filtered again at read, so a cursor grants nothing.
    ///
    /// # Errors
    /// `BadCursor` for a forged cursor or one written for another caller.
    pub fn more(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        text: &str,
        ask: &ScreenAsk,
    ) -> Result<SafeMore, PageError> {
        let at = self
            .key
            .read(text, &ask.owner)
            .map_err(|error| match error {
                CursorError::Forged | CursorError::NotYours => PageError::BadCursor,
            })?;
        let screen = screen_of_word(&at.screen).ok_or(PageError::BadCursor)?;
        let ask = ScreenAsk {
            screen,
            genre: at.genre.clone(),
            ..ask.clone()
        };
        let shape = if screen == ScreenName::New {
            Shape {
                surface: Surface::Both,
                spec: None,
                language: None,
                collection: None,
                tier: viewer.tier(),
            }
        } else {
            Self::shape(data, viewer, &ask)?
        };
        let offset = at.offset as usize;
        let per_page = Self::wanted(&ask, &shape).min(MIN_ROWS_FLOOR);
        let upto = at.section.as_deref().map_or_else(
            || UpTo::Rows(offset.saturating_add(per_page + 1)),
            UpTo::Row,
        );
        let (rows, shown) = self.rows_of_viewer(data, viewer, &ask, &shape, at.slot, None, &upto);
        if let Some(section) = &at.section {
            let row = shown
                .iter()
                .find(|row| row.id == *section)
                .ok_or(PageError::BadCursor)?;
            let end = (offset + ROW_PAGE).min(row.keys.len());
            let source = &rows[row.position];
            let ranked = source.archetype == "trending";
            let tiles: Vec<SafeTile> = row
                .keys
                .iter()
                .enumerate()
                .take(end)
                .skip(offset)
                .filter_map(|(n, key)| {
                    let rank = ranked.then(|| u32::try_from(n + 1).unwrap_or(u32::MAX));
                    self.tile(data, viewer, source, *key, rank, &ask)
                })
                .collect();
            let cursor = (row.keys.len() > end)
                .then(|| self.position(&ask, at.slot, Some(section.clone()), end));
            return Ok(SafeMore::new(Vec::new(), tiles, cursor));
        }
        let end = (offset + per_page).min(shown.len());
        let sections = shown[offset.min(end)..end]
            .iter()
            .map(|row| self.section(data, viewer, &ask, at.slot, &rows, row, None))
            .collect();
        let cursor = (shown.len() > end).then(|| self.position(&ask, at.slot, None, end));
        Ok(SafeMore::new(sections, Vec::new(), cursor))
    }

    /// Search results as a screen.
    #[must_use]
    pub fn search(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        query: &str,
        language: &str,
        now_ms: u64,
    ) -> SafeScreen {
        let set = self.facts(data);
        let keys = set.search_keys(data, viewer.tier(), query, SEARCH_TITLES);
        let today = server_catalog::fresh::days_of_ms(now_ms);
        let tiles: Vec<SafeTile> = keys
            .iter()
            .filter_map(|key| self.plain_tile(data, viewer, *key, None, today, language))
            .collect();
        let section = SafeSection::new(
            String::from("results"),
            SectionKind::Grid,
            None,
            tiles,
            None,
        );
        SafeScreen::new(
            ScreenName::Search,
            vec![section],
            SCREEN_TTL_S,
            Vec::new(),
            None,
        )
    }

    /// The recommended mix: what search offers before anything is typed.
    fn recommended_keys(
        data: &DataSet,
        viewer: &Viewer,
        ask: &ScreenAsk,
        limit: usize,
    ) -> Vec<u32> {
        let today = server_catalog::taxonomy::month_day(ask.now_ms);
        let events = crate::personal::events_in_season(&data.taxonomy, &data.vibe, today);
        crate::suggest::suggest_keys(
            data,
            &crate::suggest::SuggestAsk {
                tier: viewer.tier(),
                session: if ask.seed.is_empty() { "-" } else { &ask.seed },
                slot: slot_of(ask.now_ms),
                today_days: server_catalog::fresh::days_of_ms(ask.now_ms),
                limit,
                taste: &ask.personal.taste,
                seen: &ask.personal.seen,
                season_events: &events,
            },
        )
    }

    /// The search page before anything is typed: the recommended mix as tiles, in the order the
    /// suggestions name them. What was typed is answered by `search`.
    fn recommended_screen(&self, data: &DataSet, viewer: &Viewer, ask: &ScreenAsk) -> SafeScreen {
        let row = Row {
            title: String::new(),
            archetype: String::from("search"),
            kind: String::new(),
            items: Vec::new(),
            meta: None,
        };
        let tiles: Vec<SafeTile> = Self::recommended_keys(data, viewer, ask, RECOMMENDED_TITLES)
            .into_iter()
            .filter_map(|key| self.tile(data, viewer, &row, key, None, ask))
            .collect();
        let sections = if tiles.is_empty() {
            Vec::new()
        } else {
            vec![SafeSection::new(
                String::from("recommended"),
                SectionKind::Grid,
                self.words
                    .speaking(&ask.language)
                    .known("search.recommended"),
                tiles,
                None,
            )]
        };
        SafeScreen::new(ask.screen, sections, SCREEN_TTL_S, refresh_triggers(), None)
    }

    /// Search suggestions: names that start with what was typed, best first.
    #[must_use]
    pub fn suggest(&self, data: &DataSet, viewer: &Viewer, query: &str) -> SafeSuggestions {
        let set = self.facts(data);
        Self::names_of(
            data,
            viewer,
            &set.search_keys(data, viewer.tier(), query, SUGGESTED),
        )
    }

    /// The names offered before anything is typed: the start of the recommended mix.
    #[must_use]
    pub fn offer(&self, data: &DataSet, viewer: &Viewer, ask: &ScreenAsk) -> SafeSuggestions {
        let keys = Self::recommended_keys(data, viewer, ask, SUGGESTED);
        Self::names_of(data, viewer, &keys)
    }

    fn names_of(data: &DataSet, viewer: &Viewer, keys: &[u32]) -> SafeSuggestions {
        let titles: Vec<Visible<'_>> = keys
            .iter()
            .filter_map(|key| viewer.see(data, *key))
            .collect();
        SafeSuggestions::new(&titles)
    }

    /// A title to show beside a profile on the picker, before anyone has entered it. The seed keeps
    /// one choice for each profile.
    #[must_use]
    pub fn feature(&self, data: &DataSet, viewer: &Viewer, seed: &str) -> Option<SafeTile> {
        // The pool is drawn by tier alone, so a title this viewer blocked is passed over and the
        // next is drawn. With nothing blocked the first draw stands.
        let mut passed: Vec<u32> = Vec::new();
        while passed.len() < crate::hero::HERO_MAX {
            let key = *crate::hero::hero_keys(
                data,
                &crate::hero::HeroAsk {
                    tier: viewer.tier(),
                    surface: "both",
                    genre: None,
                    session: seed,
                    limit: 1,
                    seen: &passed,
                },
            )
            .first()?;
            if let Some(other) = viewer.see(data, key) {
                let extras = TileExtras {
                    tags: item_tags(data.profiles.get(key), &other.item().genres, 3),
                    ..TileExtras::default()
                };
                return SafeTile::new(other, &self.images, extras);
            }
            if passed.contains(&key) {
                break;
            }
            passed.push(key);
        }
        None
    }

    /// The titles over the profile chooser that this viewer may see, each with its line. One choice
    /// per set, tier and day, kept for an hour, and less what the viewer blocked.
    #[must_use]
    pub fn gate(&self, data: &DataSet, viewer: &Viewer, now_ms: u64) -> SafeProfileGate {
        let tier = viewer.tier();
        let today = server_catalog::fresh::days_of_ms(now_ms);
        let kept = format!("{}|{}|{today}", data.data_hash, tier.as_str());
        let picks = kept_when_whole(&self.gates, data, kept, || {
            let starts = data.seasons_starting(
                server_catalog::fresh::ymd(today),
                server_catalog::fresh::ymd(today + crate::gate::COMING_DAYS),
            );
            Arc::new(crate::gate::gate_picks(data, tier, today, &starts))
        });
        let titles = picks
            .iter()
            .filter_map(|pick| {
                let line = gate_line(&pick.line)?;
                let title = viewer.see(data, pick.key)?;
                let extras = TileExtras {
                    tags: item_tags(data.profiles.get(pick.key), &title.item().genres, 3),
                    ..TileExtras::default()
                };
                let tile =
                    SafeTile::new(title, &self.images, extras)?.with_art(title, &self.images);
                Some((tile, line))
            })
            .collect();
        SafeProfileGate::new(titles, GATE_TTL_S)
    }

    /// The notification feed for one profile.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn notification_feed(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        now_ms: u64,
        reminded: &[contract::TitleKey],
        in_list: &[contract::TitleKey],
        in_progress: &[contract::TitleKey],
        read_state: &server_library::NotificationReadState,
    ) -> crate::notifications::NotificationFeed {
        let today = server_catalog::fresh::days_of_ms(now_ms);
        let starts = data.seasons_starting(
            server_catalog::fresh::ymd(today - 30),
            server_catalog::fresh::ymd(today + 30),
        );
        crate::notifications::build_notifications(&crate::notifications::NotificationFeedAsk {
            data,
            viewer,
            today_days: today,
            starts: &starts,
            reminded,
            in_list,
            in_progress,
            read_state,
            images: &self.images,
        })
    }

    /// A title page: its facts and More Like This, hidden when empty.
    #[must_use]
    pub fn title_page(
        &self,
        data: &DataSet,
        viewer: &Viewer,
        title: Visible<'_>,
        system: RatingSystem,
    ) -> Option<SafeTitleDetail> {
        let anchor = title.item().id;
        let item = title.item();
        let age = age_mark(system, item.cert_gb, item.cert_us).or_else(|| {
            let sure = !item
                .keywords
                .iter()
                .any(|k| k == server_catalog::catalog::UNSURE_AGE);
            sure.then(|| server_rules::age::age_mark_elsewhere(system, item.cert))
                .flatten()
        });
        let set = self.facts(data);
        let keys = set.more_like.get_with((viewer.tier(), anchor), || {
            let limit = crate::more_like::DEFAULT_LIMIT;
            crate::more_like::more_like_keys(data, viewer.tier(), anchor, limit).into()
        });
        let more_like_this = keys
            .iter()
            .filter_map(|key| {
                let other = viewer.see(data, *key)?;
                let extras = TileExtras {
                    tags: item_tags(data.profiles.get(*key), &other.item().genres, 3),
                    ..TileExtras::default()
                };
                SafeTile::new(other, &self.images, extras)
            })
            .collect();
        let made_by = title
            .item()
            .director
            .as_deref()
            .map(server_catalog::people::names_in)
            .unwrap_or_default();
        let told = data.told_of(anchor);
        SafeTitleDetail::new(
            title,
            &self.images,
            DetailExtras {
                age,
                story: told.story.to_string(),
                cast: told.cast.to_vec(),
                made_by,
                seasons: Vec::new(),
                more_like_this,
                ..Default::default()
            },
        )
    }
}

/// One line of `server check pages`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCheck {
    pub id: String,
    pub surface: &'static str,
    pub cap: usize,
    pub offered: bool,
}

impl Pages {
    /// How every genre page stands for a tier, so an operator sees which pages can fill.
    #[must_use]
    pub fn check_pages(&self, data: &DataSet, tier: Tier) -> Vec<PageCheck> {
        let composed = self.facts(data).requests.version >= 2;
        crate::genre_pages::PAGES
            .iter()
            .filter(|page| page.kids == tier.is_kids())
            .map(|page| {
                let shape = Shape {
                    surface: page.surface,
                    spec: Some(resolve(page.name, page.surface.word(), &data.events)),
                    language: None,
                    collection: None,
                    tier,
                };
                let cap = self.cap(data, &shape, composed);
                PageCheck {
                    id: page.id.to_owned(),
                    surface: page.surface.word(),
                    cap,
                    offered: PagePlan::new(cap, true, false, INITIAL_ROWS_GENRE).supported(),
                }
            })
            .collect()
    }
}

/// One entry of a menu, offered from eight rows, an event only in season.
fn nav_item(id: &str, label: &str, screen: ScreenName, genre: Option<&str>) -> NavItem {
    NavItem {
        id: id.to_owned(),
        label: label.to_owned(),
        screen,
        genre: genre.map(str::to_owned),
    }
}

/// A fixed menu entry. Its words are `nav.{id}` in the strings files.
fn named_item(words: &Words, id: &str, screen: ScreenName) -> NavItem {
    nav_item(id, &words.say(&format!("nav.{id}")), screen, None)
}

impl Pages {
    /// The menu for this tier. Kids get their own home and pages.
    #[must_use]
    pub fn nav(&self, data: &DataSet, tier: Tier, lang: &str) -> Nav {
        let words = self.words.speaking(lang);
        let kids = tier.is_kids();
        let mut items = if kids {
            vec![named_item(&words, "kids", ScreenName::Kids)]
        } else {
            vec![named_item(&words, "home", ScreenName::Home)]
        };
        items.extend([
            named_item(&words, "series", ScreenName::Series),
            named_item(&words, "films", ScreenName::Films),
            named_item(&words, "new", ScreenName::New),
        ]);
        if !kids {
            items.push(named_item(&words, "games", ScreenName::Games));
        }
        items.push(named_item(&words, "mine", ScreenName::Mine));
        let composed = self.facts(data).requests.version >= 2;
        for page in crate::genre_pages::PAGES
            .iter()
            .filter(|page| page.kids == kids)
        {
            let spec = resolve(page.name, page.surface.word(), &data.events);
            let shape = Shape {
                surface: page.surface,
                spec: Some(spec),
                language: None,
                collection: None,
                tier,
            };
            let plan = PagePlan::new(
                self.cap(data, &shape, composed),
                true,
                false,
                INITIAL_ROWS_GENRE,
            );
            if plan.supported() {
                items.push(nav_item(
                    page.id,
                    &words.name(page.name),
                    ScreenName::Genre,
                    Some(page.id),
                ));
            }
        }
        Nav {
            items,
            ttl_s: SCREEN_TTL_S,
        }
    }
}

/// Released in the last 14 days, newest first, then due within 14 days.
fn notification_keys(data: &DataSet, now_ms: u64) -> Vec<u32> {
    let today = server_catalog::fresh::days_of_ms(now_ms);
    let mut dated: Vec<(i64, u32)> = data
        .fresh
        .items
        .iter()
        .filter_map(|fresh| {
            let day = server_catalog::fresh::parse_days(&fresh.release_date)?;
            let key = server_catalog::catalog::item_key(&fresh.media_type, fresh.id);
            let art = data.catalog.get(&key)?.has_poster();
            (art && (today - day).abs() <= 14).then_some((day, key))
        })
        .collect();
    dated.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let (past, due): (Vec<_>, Vec<_>) = dated.into_iter().partition(|(day, _)| *day <= today);
    let mut keys: Vec<u32> = past.into_iter().map(|(_, key)| key).collect();
    keys.extend(due.into_iter().rev().map(|(_, key)| key));
    keys.truncate(NOTIFICATIONS_MAX);
    keys
}

fn refresh_triggers() -> Vec<RefreshTrigger> {
    vec![
        RefreshTrigger::Focus,
        RefreshTrigger::ProfileChange,
        RefreshTrigger::ListChange,
        RefreshTrigger::HistoryChange,
    ]
}

/// How far down a page is worked out: no further than the answer needs, and one row more to know
/// that there is a next part.
enum UpTo<'a> {
    Rows(usize),
    Row(&'a str),
}

impl UpTo<'_> {
    fn reached(&self, out: &[Shown]) -> bool {
        match self {
            Self::Rows(count) => out.len() >= *count,
            Self::Row(id) => out.last().is_some_and(|row| row.id == *id),
        }
    }
}

/// One row as this viewer gets it.
struct Shown {
    id: String,
    position: usize,
    keys: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use server_catalog::sample::{sample_trust, write_composed_sample, write_sample};
    use std::time::Instant;

    use super::*;

    fn sample_data(name: &str) -> DataSet {
        let dir = std::env::temp_dir().join(format!("pages_build_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest = write_sample(&dir);
        let data = DataSet::load(&manifest, &sample_trust()).expect("sample dataset");
        let _ = std::fs::remove_dir_all(&dir);
        data
    }

    fn games_ask() -> ScreenAsk {
        ScreenAsk {
            screen: ScreenName::Games,
            genre: None,
            class: DeviceClass::Desktop,
            now_ms: 1_700_000_100_000,
            owner: String::from("viewer"),
            seed: String::new(),
            personal: Personal::default(),
            blocked_rows: Vec::new(),
            language: String::new(),
        }
    }

    #[test]
    fn a_set_made_ready_leaves_the_facts_of_the_one_in_service() {
        let pages = Pages::new(Images::default());
        let set = |name: &str| {
            let mut data = sample_data(&format!("ready_{name}"));
            data.data_hash = name.to_owned();
            data
        };
        let (first, second, third) = (set("first"), set("second"), set("third"));
        pages.ready(&first);
        let held = pages.facts(&first);
        assert!(held.search.get().is_some(), "search waits for nobody");
        pages.ready(&second);
        assert!(Arc::ptr_eq(&held, &pages.facts(&first)));
        assert!(!Arc::ptr_eq(&held, &pages.facts(&second)));
        pages.ready(&third);
        assert_eq!(pages.sets.lock().expect("sets").len(), SETS);
        assert!(!Arc::ptr_eq(&held, &pages.facts(&first)), "let go of");
    }

    #[test]
    fn a_kept_tile_with_a_place_in_a_chart_is_not_the_one_without() {
        let data = sample_data("ranked");
        let pages = Pages::new(Images::default());
        let viewer = Viewer::visitor(Tier::Adult);
        let key = data
            .catalog
            .chart_keys
            .iter()
            .copied()
            .find(|key| {
                pages
                    .plain_tile(&data, &viewer, *key, None, 0, "")
                    .is_some()
            })
            .expect("a title with a tile");
        let badges = |rank| {
            let tile = pages.plain_tile(&data, &viewer, key, rank, 0, "");
            tile.expect("a tile").wire().badges.clone()
        };
        // Twice, so that the second is the kept one.
        for _ in 0..2 {
            for rank in [None, Some(1), Some(2)] {
                assert_eq!(badges(rank), item_badges(rank, None, 0));
            }
        }
    }

    #[test]
    fn what_was_made_without_the_catalogue_file_is_not_kept() {
        let dir = std::env::temp_dir().join(format!("pages_away_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let set = DataSet::load(&write_sample(&dir), &sample_trust()).expect("sample dataset");
        let file = set.files.get("catalog").expect("a catalogue").to_owned();
        let away = file.with_extension("away");
        // The second season of a series starts sixteen days later, and only the file knows it.
        let now_ms = 1_700_000_100_000;
        let viewer = Viewer::visitor(Tier::Adult);
        let answers = |pages: &Pages| {
            let gate = pages.gate(&set, &viewer, now_ms);
            let found = pages.suggest(&set, &viewer, "invented");
            (format!("{gate:?}"), format!("{found:?}"))
        };
        let pages = Pages::new(Images::default());
        pages.ready(&set);
        std::fs::rename(&file, &away).expect("moved away");
        let without = answers(&pages);
        std::fs::rename(&away, &file).expect("moved back");
        let again = answers(&pages);
        let whole = answers(&Pages::new(Images::default()));
        assert_ne!(without.0, whole.0);
        assert_ne!(without.1, whole.1);
        assert_eq!(again, whole);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_personal_page_is_watching_then_saved_then_liked() {
        let data = sample_data("mine");
        let viewer = Viewer::visitor(Tier::Adult);
        let pages = Pages::new(Images::default());
        let mut ask = games_ask();
        ask.screen = ScreenName::Films;
        let one = pages
            .screen(&data, &viewer, &ask)
            .expect("films")
            .whole()
            .sections
            .iter()
            .flat_map(|section| section.tiles.iter())
            .map(|tile| server_catalog::item_key("movie", tile.title.id()))
            .next()
            .expect("a film this viewer may see");
        ask.screen = ScreenName::Mine;
        ask.personal.signals.saved = vec![one];
        ask.personal.signals.recent = vec![one];
        ask.personal.signals.liked = vec![one];
        let mine = pages.screen(&data, &viewer, &ask).expect("mine");
        let mine = mine.whole();
        let ids: Vec<&str> = mine.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["continue", "my-list", "liked"]);
    }

    fn row_keys(screen: &SafeScreen, id: &str) -> Vec<contract::TitleKey> {
        let wire = screen.whole();
        let row = wire.sections.iter().find(|row| row.id.starts_with(id));
        row.map(|row| row.tiles.iter().map(|tile| tile.title).collect())
            .unwrap_or_default()
    }

    /// Eight films this viewer may see, with a home page to put them on.
    fn home_and_films(name: &str) -> (DataSet, Pages, ScreenAsk, Vec<u32>) {
        let data = composed_sample_data(name);
        let pages = Pages::new(Images::default());
        let mut ask = games_ask();
        ask.screen = ScreenName::Home;
        let mut films: Vec<u32> = data
            .catalog
            .values()
            .filter(|item| item.has_poster())
            .map(|item| item.id)
            .collect();
        films.sort_unstable();
        films.truncate(8);
        assert_eq!(films.len(), 8);
        (data, pages, ask, films)
    }

    #[test]
    fn one_saved_title_put_in_place_of_another_shows_on_the_next_home() {
        let (data, pages, mut ask, films) = home_and_films("swap");
        let viewer = Viewer::visitor(Tier::Adult);
        ask.personal.signals.saved = films[..4].to_vec();
        let before = pages.screen(&data, &viewer, &ask).expect("home");
        let before = row_keys(&before, "list-");
        assert_eq!(before.len(), 4);
        // as many titles as before, so a count of them says nothing changed
        ask.personal.signals.saved = vec![films[4], films[0], films[1], films[2]];
        let after = pages.screen(&data, &viewer, &ask).expect("home");
        let after = row_keys(&after, "list-");
        assert_eq!(after.len(), 4);
        assert_eq!(after[1..], before[..3]);
        assert_ne!(after[0], before[3]);
    }

    #[test]
    fn a_play_position_moves_its_bar_and_rebuilds_no_rows() {
        let (data, pages, mut ask, films) = home_and_films("position");
        let viewer = Viewer::visitor(Tier::Adult);
        ask.personal.signals.recent = vec![films[0]];
        ask.personal.progress.insert(films[0], (10, None));
        let _ = pages.screen(&data, &viewer, &ask).expect("home");
        ask.personal.progress.insert(films[0], (55, None));
        let after = pages.screen(&data, &viewer, &ask).expect("home");
        let bar = after
            .whole()
            .sections
            .iter()
            .find(|row| row.kind == SectionKind::Continue)
            .and_then(|row| row.tiles[0].percent);
        assert_eq!(bar, Some(55));
        pages.rows.run_pending_tasks();
        assert_eq!(pages.rows.entry_count(), 1);
    }

    #[test]
    fn games_screen_defaults_off_and_serves_paddle_and_plasma_when_opted_in() {
        let data = sample_data("games");
        let viewer = Viewer::visitor(Tier::Adult);
        let ask = games_ask();

        let default_pages = Pages::new(Images::default());
        assert_eq!(
            default_pages.screen(&data, &viewer, &ask).unwrap_err(),
            PageError::Off("games")
        );

        let opted_in = Pages::new(Images::default()).with_games(true);
        let screen = opted_in
            .screen(&data, &viewer, &ask)
            .expect("games screen when opted in");
        let wire = screen.whole();
        assert_eq!(wire.name, ScreenName::Games);
        assert_eq!(wire.sections.len(), 3);

        let ids: Vec<&str> = wire.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["game.paddle", "game.plasma", "game.breakwater"]);

        let addrs: Vec<Option<&str>> = wire
            .sections
            .iter()
            .map(|s| s.notice.as_ref().and_then(|n| n.action_address.as_deref()))
            .collect();
        assert_eq!(
            addrs,
            vec![
                Some("/games/paddle"),
                Some("/games/plasma"),
                Some("/games/breakwater")
            ]
        );
        assert!(wire.sections.iter().all(|s| s.kind == SectionKind::Notice
            && s.notice.as_ref().is_some_and(|n| n.action_label.is_some())));
    }

    fn percentile_us(samples: &[u128], pct: usize) -> u128 {
        if samples.is_empty() {
            return 0;
        }
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let idx = ((sorted.len() - 1) * pct) / 100;
        sorted[idx]
    }

    fn composed_sample_data(name: &str) -> DataSet {
        let dir = std::env::temp_dir().join(format!("pages_bench_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest = write_composed_sample(&dir);
        let data = DataSet::load(&manifest, &sample_trust()).expect("composed sample dataset");
        let _ = std::fs::remove_dir_all(&dir);
        data
    }

    #[test]
    fn shared_row_pool_and_tile_cache_preserve_tier_and_blocked_isolation() {
        let data = composed_sample_data("isolation");
        let pages = Pages::new(Images::default());

        let adult_viewer = Viewer::visitor(Tier::Adult);
        let kids_viewer = Viewer::visitor(Tier::OlderKids);

        let adult_a = ScreenAsk {
            screen: ScreenName::Home,
            genre: None,
            class: DeviceClass::Web,
            now_ms: 1_700_000_100_000,
            owner: String::from("sess-a:prof-1"),
            seed: String::from("seed-a"),
            personal: Personal::default(),
            blocked_rows: Vec::new(),
            language: String::new(),
        };
        let mut adult_b = adult_a.clone();
        adult_b.owner = String::from("sess-b:prof-2");
        adult_b.seed = String::from("seed-b");

        let screen_a = pages
            .screen(&data, &adult_viewer, &adult_a)
            .expect("adult a");
        let screen_b = pages
            .screen(&data, &adult_viewer, &adult_b)
            .expect("adult b");
        pages.shared_pools.run_pending_tasks();
        assert!(pages.shared_pools.entry_count() >= 1);

        let kids_screen = pages
            .screen(&data, &kids_viewer, &adult_a)
            .expect("kids screen");
        // Verify zero adult-only titles leaked into the kids screen from any shared pool.
        for section in &kids_screen.whole().sections {
            for tile in &section.tiles {
                let kind_word = if tile.title.kind() == TitleKind::Tv {
                    "tv"
                } else {
                    "movie"
                };
                let key = server_catalog::catalog::item_key(kind_word, tile.title.id());
                assert!(
                    kids_viewer.see(&data, key).is_some(),
                    "kids viewer must never receive ineligible title {}",
                    tile.title
                );
            }
        }

        // Verify blocked_rows only suppresses rows for the caller requesting it, not shared pool peers.
        if let Some(first_row_title) = screen_a
            .whole()
            .sections
            .iter()
            .find_map(|s| s.title.clone())
        {
            let mut blocked_ask = adult_a.clone();
            blocked_ask.owner = String::from("sess-blocked:prof-3");
            blocked_ask.blocked_rows = vec![first_row_title.to_lowercase()];
            let blocked_screen = pages
                .screen(&data, &adult_viewer, &blocked_ask)
                .expect("blocked ask");
            assert!(
                !blocked_screen
                    .whole()
                    .sections
                    .iter()
                    .any(|s| s.title.as_deref() == Some(first_row_title.as_str()))
            );
            let unblocked_screen = pages
                .screen(&data, &adult_viewer, &adult_b)
                .expect("unblocked peer");
            assert!(!unblocked_screen.whole().sections.is_empty());
            let _ = screen_b;
        }
    }

    #[test]
    fn bench_build_screen_authenticated_baseline() {
        let data = composed_sample_data("auth_bench");
        let pages = Pages::new(Images::default());

        let mut seen: Vec<u32> = Vec::new();
        let mut progress = StdMap::new();
        let mut recent = Vec::new();
        let mut saved = Vec::new();
        let mut liked = Vec::new();
        for (idx, item) in data.catalog.values().take(16).enumerate() {
            if idx < 4 {
                seen.push(item.id);
                recent.push(item.id);
                progress.insert(item.id, (45, None));
            } else if idx < 10 {
                saved.push(item.id);
            } else {
                liked.push(item.id);
            }
        }
        let blocked_title = data
            .catalog
            .values()
            .nth(20)
            .map(|item| item.title.clone())
            .unwrap_or_default();

        let screens = [ScreenName::Home, ScreenName::Films, ScreenName::Series];
        let mut lat_us: Vec<u128> = Vec::with_capacity(90);
        let mut total_sections = 0usize;

        for iter in 0..90u64 {
            let screen_name = screens[(iter as usize) % screens.len()];
            let viewer = Viewer::visitor(Tier::Adult);
            let ask = ScreenAsk {
                screen: screen_name,
                genre: None,
                class: DeviceClass::Web,
                now_ms: 1_700_000_100_000,
                owner: format!("sess-{iter}:prof-{}", iter % 7),
                seed: format!("seed-{iter}"),
                personal: Personal {
                    signals: Signals {
                        recent: recent.clone(),
                        saved: saved.clone(),
                        liked: liked.clone(),
                        ..Signals::default()
                    },
                    taste: vec![(String::from("Drama"), 1.0), (String::from("Action"), 0.7)],
                    seen: seen.clone(),
                    progress: progress.clone(),
                },
                blocked_rows: vec![blocked_title.to_lowercase()],
                language: String::new(),
            };
            let t0 = Instant::now();
            let out = pages.screen(&data, &viewer, &ask).expect("screen ok");
            lat_us.push(t0.elapsed().as_micros());
            total_sections += out.whole().sections.len();
        }

        // Measure repeated same-user hot cache hit latency too for reference.
        let warm_viewer = Viewer::visitor(Tier::Adult);
        let warm_ask = ScreenAsk {
            screen: ScreenName::Home,
            genre: None,
            class: DeviceClass::Web,
            now_ms: 1_700_000_100_000,
            owner: String::from("warm:prof"),
            seed: String::from("warm-seed"),
            personal: Personal {
                signals: Signals {
                    recent,
                    saved,
                    liked,
                    ..Signals::default()
                },
                taste: vec![(String::from("Drama"), 1.0)],
                seen,
                progress,
            },
            blocked_rows: Vec::new(),
            language: String::new(),
        };
        let _ = pages
            .screen(&data, &warm_viewer, &warm_ask)
            .expect("warm prime");
        let mut warm_us: Vec<u128> = Vec::with_capacity(60);
        for _ in 0..60 {
            let t0 = Instant::now();
            let _ = pages
                .screen(&data, &warm_viewer, &warm_ask)
                .expect("warm hit");
            warm_us.push(t0.elapsed().as_micros());
        }

        eprintln!(
            "BENCH server_pages_build_screen distinct_users_p50_us={} distinct_users_p95_us={} distinct_users_max_us={} same_user_p50_us={} same_user_p95_us={} avg_sections={}",
            percentile_us(&lat_us, 50),
            percentile_us(&lat_us, 95),
            lat_us.iter().copied().max().unwrap_or(0),
            percentile_us(&warm_us, 50),
            percentile_us(&warm_us, 95),
            total_sections / 90,
        );
    }
}
