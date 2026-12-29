//! The hero: a session seeded weighted draw from the top quality pool of a page.

use server_domain::catalog::{CatalogItem, FLAG_SUGGESTIVE};

use crate::genre_spec::{GenreSpec, SpecFacts};
use crate::noise::session_uniform;
use crate::page::{Tier, eligible};
use server_catalog::DataSet;
use server_catalog::quality::settled_rating;

/// Candidates kept per surface and genre before the draw.
const POOL_SIZE: usize = 50;
const MIN_VOTE_AVERAGE: f32 = 6.5;
/// For a set that does not say who vouches for its titles.
const MIN_POPULARITY: f32 = 15.0;
/// A banner is the loudest place there is, so somebody must vouch for its title well.
const MIN_PROOF: f32 = 0.5;
/// Formats that make poor hero banners.
const EXCLUDED_GENRES: [&str; 5] = ["News", "Talk", "Soap", "Reality", "Documentary"];
/// Most titles in a hero.
pub const HERO_MAX: usize = 20;
/// Titles in a hero by default.
pub const HERO_DEFAULT: usize = 8;

/// True when the title's format makes a banner: no news, talk, soap, reality or documentary.
#[must_use]
pub fn is_banner_format(item: &CatalogItem) -> bool {
    !item
        .genres
        .iter()
        .any(|g| EXCLUDED_GENRES.iter().any(|x| g.eq_ignore_ascii_case(x)))
}

fn quality_score(item: &CatalogItem) -> f32 {
    item.vote_average * item.popularity.ln_1p()
}

/// A draw with weights (key = u^(1/w), highest keys win). With no session the order is by quality.
fn weighted_draw<'a>(
    pool: Vec<&'a CatalogItem>,
    count: usize,
    session: &str,
) -> Vec<&'a CatalogItem> {
    if session.is_empty() {
        return pool.into_iter().take(count).collect();
    }
    let mut keyed: Vec<(f64, &CatalogItem)> = pool
        .into_iter()
        .map(|item| {
            let weight = f64::from(quality_score(item)).max(0.01);
            (session_uniform(session, item.id).powf(1.0 / weight), item)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    keyed
        .into_iter()
        .take(count)
        .map(|(_, item)| item)
        .collect()
}

/// Pre-filtered, pre-sorted hero candidate buckets for one `(tier, surface, genre)` pool.
#[derive(Clone, Debug)]
pub struct HeroSurfacePool {
    main: Vec<u32>,
    rest: Vec<u32>,
}

impl HeroSurfacePool {
    fn from_items(mut pool: Vec<&CatalogItem>) -> Self {
        pool.sort_by(|a, b| {
            quality_score(b)
                .total_cmp(&quality_score(a))
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut rest = if pool.len() > POOL_SIZE {
            pool.split_off(POOL_SIZE)
        } else {
            Vec::new()
        };
        let extra_main: Vec<u32> = rest.iter().take(24).map(|item| item.id).collect();
        rest.retain(|item| item.vote_average >= 7.2 && item.vote_count >= 150);
        let found_score = |item: &CatalogItem| item.vote_average * item.popularity.ln_1p().sqrt();
        rest.sort_by(|a, b| {
            found_score(b)
                .total_cmp(&found_score(a))
                .then_with(|| a.id.cmp(&b.id))
        });
        rest.truncate(40 + 24);
        let mut main: Vec<u32> = pool.into_iter().map(|item| item.id).collect();
        main.extend(extra_main);
        Self {
            main,
            rest: rest.into_iter().map(|item| item.id).collect(),
        }
    }

    fn draw<'a>(
        &self,
        data: &'a DataSet,
        limit: usize,
        session: &str,
        seen: &[u32],
    ) -> Vec<&'a CatalogItem> {
        let pool: Vec<&CatalogItem> = self
            .main
            .iter()
            .filter(|id| !seen.contains(id))
            .filter_map(|id| data.catalog.get(id))
            .take(POOL_SIZE)
            .collect();
        let rest: Vec<&CatalogItem> = self
            .rest
            .iter()
            .filter(|id| !seen.contains(id))
            .filter_map(|id| data.catalog.get(id))
            .take(40)
            .collect();
        let discoveries = if session.is_empty() {
            0
        } else {
            (limit / 4).min(rest.len())
        };
        let mut main = weighted_draw(pool, limit - discoveries, session);
        let found = weighted_draw(rest, discoveries, &format!("{session}|discover"));
        for (n, item) in found.into_iter().enumerate() {
            main.insert((2 + 3 * n).min(main.len()), item);
        }
        main
    }
}

/// Shared non-personal hero candidates cached per `(dataset, tier, surface, genre)`.
#[derive(Clone, Debug)]
pub struct HeroPool {
    single: Option<HeroSurfacePool>,
    films: Option<HeroSurfacePool>,
    series: Option<HeroSurfacePool>,
}

impl HeroPool {
    /// Filter and pre-sort eligible hero candidates once per `(tier, surface, genre)`.
    #[must_use]
    pub fn build(data: &DataSet, tier: Tier, surface: &str, genre: Option<&GenreSpec>) -> Self {
        let facts = SpecFacts {
            events: &data.events,
            judged: data.catalog.judged,
        };
        let nonscripted_ok = genre.is_some_and(GenreSpec::includes_nonscripted);
        let media = (surface != "both").then_some(surface);
        let pool: Vec<&CatalogItem> = data
            .catalog
            .values()
            .filter(|item| {
                let known = if data.catalog.is_vouched() {
                    data.catalog.proof(item.id) >= MIN_PROOF
                        && settled_rating(item) >= MIN_VOTE_AVERAGE
                } else {
                    item.vote_average >= MIN_VOTE_AVERAGE && item.popularity >= MIN_POPULARITY
                };
                known
                    && item.has_backdrop()
                    && item.has_poster()
                    && item.has_overview()
                    && (nonscripted_ok || is_banner_format(item))
                    && media.is_none_or(|kind| item.media_type == kind)
                    && item.flags & FLAG_SUGGESTIVE == 0
                    && genre.is_none_or(|spec| spec.matches(item, &facts))
                    && eligible(tier, item, &data.profiles)
            })
            .collect();
        if media.is_some() {
            Self {
                single: Some(HeroSurfacePool::from_items(pool)),
                films: None,
                series: None,
            }
        } else {
            let (films, series): (Vec<&CatalogItem>, Vec<&CatalogItem>) = pool
                .into_iter()
                .partition(|item| item.media_type == "movie");
            Self {
                single: None,
                films: Some(HeroSurfacePool::from_items(films)),
                series: Some(HeroSurfacePool::from_items(series)),
            }
        }
    }

    /// Draw session-seeded hero keys while skipping `seen` titles.
    #[must_use]
    pub fn keys(&self, data: &DataSet, limit: usize, session: &str, seen: &[u32]) -> Vec<u32> {
        let limit = limit.clamp(1, HERO_MAX);
        if let Some(single) = &self.single {
            return single
                .draw(data, limit, session, seen)
                .into_iter()
                .map(|item| item.id)
                .collect();
        }
        let (Some(films_pool), Some(series_pool)) = (&self.films, &self.series) else {
            return Vec::new();
        };
        let salt = format!("{session}|home");
        let films = films_pool.draw(data, limit, &salt, seen);
        let series = series_pool.draw(data, limit, &salt, seen);
        let series_first = !session.is_empty() && session_uniform(session, 7) < 0.5;
        let (mut first, mut second) = if series_first {
            (series.into_iter(), films.into_iter())
        } else {
            (films.into_iter(), series.into_iter())
        };
        let mut out = Vec::with_capacity(limit);
        while out.len() < limit {
            let (a, b) = (first.next(), second.next());
            if a.is_none() && b.is_none() {
                break;
            }
            out.extend(a);
            if out.len() < limit {
                out.extend(b);
            }
        }
        out.into_iter().map(|item| item.id).collect()
    }
}

/// What a hero is drawn for.
#[derive(Clone, Copy, Debug)]
pub struct HeroAsk<'a> {
    pub tier: Tier,
    /// `movie`, `tv` or `both`.
    pub surface: &'a str,
    pub genre: Option<&'a GenreSpec>,
    pub session: &'a str,
    pub limit: usize,
    pub seen: &'a [u32],
}

/// The hero titles of a page, as item keys.
#[must_use]
pub fn hero_keys(data: &DataSet, ask: &HeroAsk<'_>) -> Vec<u32> {
    HeroPool::build(data, ask.tier, ask.surface, ask.genre).keys(
        data,
        ask.limit,
        ask.session,
        ask.seen,
    )
}
