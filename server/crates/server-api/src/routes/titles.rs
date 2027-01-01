//! Title routes. `/v1/titles` answers for any row of the catalogue, and every answer goes through
//! the rules, so a refused title and a title the catalogue lacks are told apart by code alone.

use std::hash::Hash;
use std::sync::OnceLock;

use axum::extract::{Path, State};
use axum::http::header::ACCEPT_LANGUAGE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use contract::error::ErrorCode;
use contract::screen::{CalendarDay, Episode, Resume, SeasonSummary};
use contract::{EpisodeRef, TitleKey, TitleKind};
use moka::sync::Cache;
use server_cards::Lacks;
use server_catalog::{DataSet, item_key};
use server_library::Reached;
use server_play::PlayError;
use server_rules::age::{RatingSystem, system_of_country};
use server_rules::answer::{SafePublicTitles, SafeSeason, SafeTitleDetail, title_key};
use server_rules::{Tier, Viewer, Visible};

use crate::answer::{
    Keep, PreEncodedResponse, encode_cleared_precompressed, send_cached_slice, send_cleared,
    varying,
};
use crate::caller::Reader;
use crate::deadline;
use crate::error::{ApiError, ApiResult};
use crate::reuse::{self, Asked, ResumeAt, TitleAsked};
use crate::routes::pages::visitor_keep;
use crate::state::{AppState, Shared};

/// Seconds a visitor's title page may be kept by anyone.
const PUBLIC_TTL_S: u32 = 3600;
const PUBLIC_SWR_MAX_AGE_S: u32 = 30;
const PUBLIC_SWR_WINDOW_S: u32 = 60;
const TITLE_CACHE_MAX: u64 = 2048;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TitleSliceKey {
    kind: TitleKind,
    id: u32,
    tier: Tier,
    system: u8,
    language: String,
    data_hash: String,
    /// The public route's page has no seasons, so it is never the visitor's page.
    public_route: bool,
    compact_cards: bool,
    /// Image config, so distinct image hosts never collide in the process-local cache.
    site_sig: u64,
}

fn rating_system_code(system: RatingSystem) -> u8 {
    match system {
        RatingSystem::British => 0,
        RatingSystem::American => 1,
        RatingSystem::MiddleEast => 2,
        RatingSystem::Israel => 3,
        RatingSystem::Iran => 4,
        RatingSystem::Germany => 5,
    }
}

fn title_slice_cache() -> &'static Cache<TitleSliceKey, (PreEncodedResponse, Lacks)> {
    static CACHE: OnceLock<Cache<TitleSliceKey, (PreEncodedResponse, Lacks)>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(TITLE_CACHE_MAX)
            .time_to_live(std::time::Duration::from_secs(u64::from(
                PUBLIC_SWR_MAX_AGE_S,
            )))
            .build()
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PublicTrendingKey {
    tier: Tier,
    system: u8,
    today: i64,
    data_hash: String,
    site_sig: u64,
}

fn public_trending_cache() -> &'static Cache<PublicTrendingKey, PreEncodedResponse> {
    static CACHE: OnceLock<Cache<PublicTrendingKey, PreEncodedResponse>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Cache::builder()
            .max_capacity(128)
            .time_to_live(std::time::Duration::from_secs(u64::from(PUBLIC_TTL_S)))
            .build()
    })
}

/// Keep a visitor's page, unless the catalogue file could not be read while it was made: it may
/// lack something then. That one is sent as nobody's to keep, here or on the way.
fn keep_whole<K, V>(whole: bool, cache: &Cache<K, V>, key: K, slice: &V, keep: Keep) -> Keep
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    if !whole {
        return Keep::Never;
    }
    cache.insert(key, slice.clone());
    keep
}

fn site_signature(state: &AppState) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    state.config.image_base.hash(&mut h);
    state.config.image_base_art.hash(&mut h);
    state.config.image_size_poster.hash(&mut h);
    state.config.image_size_backdrop.hash(&mut h);
    state.config.image_sizes_tile.hash(&mut h);
    state.config.image_size_still.hash(&mut h);
    state.config.image_size_logo.hash(&mut h);
    state.config.image_size_avatar.hash(&mut h);
    state.config.brand_name.hash(&mut h);
    h.finish()
}

/// The key of a route's kind and id. A bare id has no route, and bad words are not found.
fn key_of(kind: &str, id: &str) -> ApiResult<TitleKey> {
    TitleKey::parse(&format!("{kind}:{id}")).map_err(|_| ApiError::not_found())
}

/// The data set in use.
///
/// # Errors
/// The feature is off with no data set.
pub fn data(state: &AppState) -> ApiResult<std::sync::Arc<DataSet>> {
    let slot = state.data.as_ref().ok_or_else(|| ApiError::off("titles"))?;
    Ok(slot.load())
}

fn no_longer_available() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        ErrorCode::NoLongerAvailable,
        "no_longer_available",
    )
}

fn packed(key: TitleKey) -> u32 {
    let word = match key.kind() {
        TitleKind::Tv => "tv",
        _ => "movie",
    };
    item_key(word, key.id())
}

/// The rating system of a request, from the region in its language. A profile's setting will sit
/// in front of this.
fn rating_system(headers: &HeaderMap) -> RatingSystem {
    let region = headers
        .get(ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.split([',', ';']).next())
        .and_then(|tag| tag.split('-').nth(1));
    system_of_country(region)
}

/// The title page of a key for a viewer. A title outside the catalogue answers no longer
/// available, and a title the rules refuse answers refused.
fn detail(
    state: &AppState,
    set: &DataSet,
    viewer: &Viewer,
    key: TitleKey,
    system: RatingSystem,
) -> ApiResult<SafeTitleDetail> {
    let visible = seen(set, viewer, key)?;
    state
        .pages
        .title_page(set, viewer, visible, system)
        .ok_or_else(no_longer_available)
}

/// A title the rules let this viewer see.
fn seen<'set>(set: &'set DataSet, viewer: &Viewer, key: TitleKey) -> ApiResult<Visible<'set>> {
    let packed = packed(key);
    if !set.catalog.contains_key(&packed) {
        return Err(no_longer_available());
    }
    viewer
        .see(set, packed)
        .ok_or_else(|| ApiError::refused("title_refused"))
}

/// Where a title goes on for a profile that reached these places in it, the newest first: where it
/// was left, or the next episode of one that finished or has left the catalogue, at that episode's
/// own place. None for a title that starts over from the top: one never started, a finished film, or
/// a series after its last episode. The title page and Play both ask this.
fn resume_from(set: &DataSet, key: TitleKey, places: &[Reached]) -> Option<ResumeAt> {
    let newest = places.first()?;
    if key.kind() != TitleKind::Tv {
        return (!newest.finished).then_some((None, newest.position_s));
    }
    let now = newest.episode.as_ref()?;
    if !newest.finished && !set.lost_episode(key.id(), now.season, now.episode) {
        return Some((Some((now.season, now.episode)), newest.position_s));
    }
    let next = set.next_episode(key.id(), now.season, now.episode)?;
    let is_next = |at: &EpisodeRef| (at.season, at.episode) == next;
    let own = places
        .iter()
        .find(|at| !at.finished && at.episode.as_ref().is_some_and(is_next));
    Some((Some(next), own.map_or(0, |at| at.position_s)))
}

/// The episode of a series that plays when none was asked for, and where it starts.
pub(crate) struct Start {
    pub episode: EpisodeRef,
    pub at_ms: u64,
}

/// Where Play starts a series: where the title page says it goes on, else at the beginning of the
/// first episode. The episode and its place come from one read, so nothing another device does in
/// between can part them. The rules come first, so a refused series says nothing of its episodes.
///
/// # Errors
/// The title is gone or refused, it has no episode, or a store that would say which cannot be
/// read: another episode in its place would become the viewer's newest.
pub(crate) async fn start_of(
    state: &AppState,
    set: &DataSet,
    reader: &Reader,
    key: TitleKey,
) -> ApiResult<Start> {
    seen(set, &reader.viewer, key)?;
    let places = match (&reader.watching, &state.library) {
        (Some(watching), Some(library)) => {
            deadline::store(library.places(watching.scope.profile(), key)).await?
        }
        _ => Vec::new(),
    };
    let faults = set.faults();
    let going_on =
        resume_from(set, key, &places).and_then(|(at, position_s)| Some((at?, position_s)));
    let found = going_on.or_else(|| Some((set.first_episode(key.id())?, 0)));
    if set.faults() != faults {
        return Err(ApiError::busy(ErrorCode::Overloaded, "try_again", 5));
    }
    let ((season, episode), position_s) = found.ok_or(PlayError::NoSource)?;
    Ok(Start {
        episode: EpisodeRef { season, episode },
        at_ms: u64::from(position_s) * 1000,
    })
}

/// The seasons a series has. A film has none.
fn season_list(set: &DataSet, key: TitleKey) -> Vec<SeasonSummary> {
    if key.kind() != TitleKind::Tv {
        return Vec::new();
    }
    set.seasons_of(key.id())
        .iter()
        .map(|season| SeasonSummary {
            number: season.number,
            episode_count: season.episodes,
        })
        .collect()
}

/// `GET /v1/titles/{kind}/{id}/seasons/{n}`.
pub async fn season(
    State(state): State<Shared>,
    reader: Reader,
    Path((kind, id, number)): Path<(String, String, u32)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let key = key_of(&kind, &id)?;
    let set = data(&state)?;
    let visible = seen(&set, &reader.viewer, key)?;
    if key.kind() != TitleKind::Tv {
        return Err(ApiError::not_found());
    }
    let asked = Asked::Season(key, number);
    reuse::answer(&state, &headers, None, &set, asked, async |headers| {
        let season = set.episodes_of(key.id(), number);
        let (name, facts) = season.as_ref().as_ref().ok_or_else(ApiError::not_found)?;
        let episodes = facts
            .iter()
            .map(|fact| Episode {
                number: fact.number,
                name: fact.name.clone(),
                overview: fact.overview.clone(),
                runtime_min: fact.runtime,
                images: state.pages.still(fact.still.as_deref()),
                percent: None,
            })
            .collect();
        let page = SafeSeason::new(visible, number, name.clone(), episodes);
        send_cleared(headers, &page, Keep::Private)
    })
    .await
}

/// `GET /v1/titles/{kind}/{id}`.
pub async fn title(
    state: State<Shared>,
    reader: Reader,
    path: Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let response = title_page(state, reader, path, headers).await?;
    Ok(varying(response, VISITOR_VARY))
}

async fn title_page(
    State(state): State<Shared>,
    reader: Reader,
    Path((kind, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let key = key_of(&kind, &id)?;
    let set = data(&state)?;
    let system = rating_system(&headers);
    let compact = crate::routes::pages::compact_cards(&headers);
    let Some(watching) = &reader.watching else {
        return visitor_title_page(&state, &set, &reader.viewer, key, system, compact, &headers)
            .await;
    };
    // What is refused is never answered from what others were sent.
    seen(&set, &reader.viewer, key)?;
    let language = crate::routes::pages::language_of(&state, &reader).await?;
    let mut own = TitleAsked {
        title: key,
        system,
        tier: reader.viewer.tier(),
        language,
        saved: false,
        rating: None,
        resume: None,
        reminded: false,
        compact_cards: compact,
    };
    if let Some(library) = &state.library {
        let (profile, store) = (watching.scope.profile(), library.store());
        (own.saved, own.rating) = deadline::store(store.standing(profile, key)).await?;
        let places = deadline::store(library.kept_places(profile, key)).await?;
        own.resume = resume_from(&set, key, &places);
        own.reminded = deadline::store(store.is_reminded(profile, key)).await?;
    }
    let make = async |headers: &HeaderMap| {
        let page =
            detail(&state, &set, &reader.viewer, key, system)?.with_seasons(season_list(&set, key));
        let page = state
            .pages
            .speak_title(&set, page, packed(key), &own.language)
            .coming(coming_day(&state, &set, key))
            .saved(own.saved)
            .rated(own.rating)
            .resuming(own.resume.map(|(episode, position_s)| Resume {
                episode: episode.map(|(season, episode)| EpisodeRef { season, episode }),
                position_s,
            }))
            .reminded(own.reminded);
        let page = if compact {
            page.for_compact_cards()
        } else {
            page.without_cards()
        };
        send_cleared(headers, &page, Keep::Private)
    };
    let asked = Asked::Title(Box::new(own.clone()));
    reuse::answer(&state, &headers, reader.apart(), &set, asked, make).await
}

/// The day a title that is not out yet comes out.
fn coming_day(state: &AppState, set: &DataSet, key: TitleKey) -> Option<CalendarDay> {
    let today = server_catalog::fresh::ymd((state.clock.now_ms() / 86_400_000) as i64);
    set.fresh
        .items
        .iter()
        .find(|f| f.media_type == key.kind().word() && f.id == key.id())
        .filter(|f| f.release_date > today)
        .and_then(|f| CalendarDay::parse(&f.release_date).ok())
}

/// The title page of a visitor, the same for every visitor at one tier.
async fn visitor_title_page(
    state: &AppState,
    set: &DataSet,
    viewer: &Viewer,
    key: TitleKey,
    system: RatingSystem,
    compact: bool,
    headers: &HeaderMap,
) -> ApiResult<Response> {
    // A visitor reads English.
    let language = String::new();
    let page = || -> ApiResult<SafeTitleDetail> {
        let page = detail(state, set, viewer, key, system)?.with_seasons(season_list(set, key));
        let page = state.pages.speak_title(set, page, packed(key), &language);
        Ok(if compact {
            page.for_compact_cards()
        } else {
            page.without_cards()
        })
    };
    let (faults, before) = (set.faults(), state.cards_before(compact));
    // A page that counts down to a day is not kept past it.
    if let Some(day) = coming_day(state, set, key) {
        let page = page()?.coming(Some(day));
        let keep = if set.faults() == faults {
            visitor_keep(state.cards_lacking(before))
        } else {
            Keep::Never
        };
        return send_cleared(headers, &page, keep);
    }
    let cache_key = TitleSliceKey {
        kind: key.kind(),
        id: key.id(),
        tier: viewer.tier(),
        system: rating_system_code(system),
        language: language.clone(),
        data_hash: set.data_hash.clone(),
        public_route: false,
        compact_cards: compact,
        site_sig: site_signature(state),
    };
    let cache = title_slice_cache();
    if let Some((slice, lacks)) = cache.get(&cache_key)
        && state.cards_hold(lacks)
    {
        return Ok(send_cached_slice(headers, &slice, visitor_keep(lacks)));
    }
    let slice = encode_cleared_precompressed(&page()?)?;
    let lacks = state.cards_lacking(before);
    let (whole, keep) = (set.faults() == faults, visitor_keep(lacks));
    let kept = (slice, lacks);
    let keep = keep_whole(whole, cache, cache_key, &kept, keep);
    Ok(send_cached_slice(headers, &kept.0, keep))
}

/// A visitor's title page depends on there being no token, on the region of the language,
/// which picks the rating system, and on whether compact wide-card art was requested.
const VISITOR_VARY: &str = "authorization, accept-language, client-class, client-card-art";
/// The public routes read no token. Their answers still depend on the region.
const PUBLIC_VARY: &str = "accept-language";

/// Cards on a television's landing, after its showreel.
const PUBLIC_TRENDING: usize = 10;
/// Episode pictures a series card shows in turn, after its backdrop.
const CARD_STILLS: usize = 4;

/// `GET /v1/public/trending`: today's most watched titles under the visitor tier, a series and a
/// film in turn. A series carries pictures of its first episodes, so a card can show the title as a
/// slideshow. Off when the deployer stated no tier, like the visitor's title page.
pub async fn public_trending(state: State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    let response = trending_list(state, headers).await?;
    Ok(varying(response, PUBLIC_VARY))
}

async fn trending_list(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    let tier = state
        .config
        .visitor_tier
        .ok_or_else(|| ApiError::off("public_titles"))?;
    let set = data(&state)?;
    let viewer = Viewer::visitor(tier);
    let system = rating_system(&headers);
    let today = server_catalog::fresh::days_of_ms(state.clock.now_ms());
    let key = PublicTrendingKey {
        tier,
        system: rating_system_code(system),
        today,
        data_hash: set.data_hash.clone(),
        site_sig: site_signature(&state),
    };
    let cache = public_trending_cache();
    if let Some(slice) = cache.get(&key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::Public(PUBLIC_TTL_S),
        ));
    }
    let faults = set.faults();
    let titles = server_pages::new_popular::public_trending(&set, tier, today, PUBLIC_TRENDING)
        .into_iter()
        .filter_map(|item| {
            let key = title_key(item)?;
            let page = detail(&state, &set, &viewer, key, system)
                .ok()?
                .without_cards();
            if key.kind() != TitleKind::Tv {
                return Some(page);
            }
            let stills = set
                .episodes_of(key.id(), 1)
                .as_ref()
                .as_ref()
                .map(|(_, episodes)| {
                    episodes
                        .iter()
                        .flat_map(|episode| state.pages.still(episode.still.as_deref()))
                        .take(CARD_STILLS)
                        .collect()
                })
                .unwrap_or_default();
            Some(page.with_stills(stills))
        })
        .collect();
    let slice = encode_cleared_precompressed(&SafePublicTitles::new(titles))?;
    let (whole, keep) = (set.faults() == faults, Keep::Public(PUBLIC_TTL_S));
    let keep = keep_whole(whole, cache, key, &slice, keep);
    Ok(send_cached_slice(&headers, &slice, keep))
}

/// `GET /v1/public/titles/{kind}/{id}`: under the visitor tier, with no profile. Off when the
/// deployer stated no tier, so a missing setting never means no limit.
pub async fn public_title(
    state: State<Shared>,
    path: Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let response = public_title_page(state, path, headers).await?;
    Ok(varying(response, PUBLIC_VARY))
}

async fn public_title_page(
    State(state): State<Shared>,
    Path((kind, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let tier = state
        .config
        .visitor_tier
        .ok_or_else(|| ApiError::off("public_titles"))?;
    let key = key_of(&kind, &id)?;
    let set = data(&state)?;
    let system = rating_system(&headers);
    let cache_key = TitleSliceKey {
        kind: key.kind(),
        id: key.id(),
        tier,
        system: rating_system_code(system),
        language: String::new(),
        data_hash: set.data_hash.clone(),
        public_route: true,
        compact_cards: false,
        site_sig: site_signature(&state),
    };
    let cache = title_slice_cache();
    if let Some((slice, _)) = cache.get(&cache_key) {
        return Ok(send_cached_slice(
            &headers,
            &slice,
            Keep::PublicSwr {
                max_age: PUBLIC_TTL_S,
                swr: PUBLIC_SWR_WINDOW_S,
            },
        ));
    }
    let faults = set.faults();
    let page = detail(&state, &set, &Viewer::visitor(tier), key, system)?.without_cards();
    let kept = (encode_cleared_precompressed(&page)?, Lacks::default());
    let keep = Keep::PublicSwr {
        max_age: PUBLIC_TTL_S,
        swr: PUBLIC_SWR_WINDOW_S,
    };
    let keep = keep_whole(set.faults() == faults, cache, cache_key, &kept, keep);
    Ok(send_cached_slice(&headers, &kept.0, keep))
}
