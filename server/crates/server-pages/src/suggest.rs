//! What search offers before anything is typed: groups taken in turn, each with its own measure
//! and a little noise per session and slot, at most three titles of a genre.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use server_catalog::DataSet;
use server_catalog::det::{HashMap, HashSet};
use server_catalog::quality::chart_ok;
use server_domain::catalog::CatalogItem;

use crate::page::{Tier, eligible, entry_noise};

/// What a suggestion list is for.
#[derive(Clone, Copy, Debug)]
pub struct SuggestAsk<'a> {
    pub tier: Tier,
    pub session: &'a str,
    pub slot: u64,
    pub today_days: i64,
    pub limit: usize,
    /// Genre weights of the profile, empty with consent off.
    pub taste: &'a [(String, f32)],
    pub seen: &'a [u32],
    pub season_events: &'a [&'a str],
}

const GROUP_LIMIT: usize = 60;

struct Hit<'a>(f32, &'a CatalogItem);

impl PartialEq for Hit<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Hit<'_> {}

impl PartialOrd for Hit<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Hit<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(other.1.id.cmp(&self.1.id))
    }
}

/// With bases descending and a boost in [0, ceiling], every unseen score is bounded by
/// the current base plus ceiling. Strict comparison preserves ties in favour of lower IDs.
fn bounded_group<'a>(
    sorted_bases: impl Iterator<Item = (f32, &'a CatalogItem)>,
    allowed: impl Fn(&CatalogItem) -> bool,
    boost: impl Fn(&CatalogItem) -> f32,
    ceiling: f32,
) -> Vec<&'a CatalogItem> {
    let mut best = BinaryHeap::<Reverse<Hit<'_>>>::with_capacity(GROUP_LIMIT);
    for (base, item) in sorted_bases {
        if best.len() == GROUP_LIMIT
            && (base + ceiling)
                .total_cmp(&best.peek().unwrap().0.0)
                .is_lt()
        {
            break;
        }
        if !allowed(item) {
            continue;
        }
        let candidate = Hit(base + boost(item), item);
        if best.len() < GROUP_LIMIT {
            best.push(Reverse(candidate));
        } else if candidate > best.peek().unwrap().0 {
            *best.peek_mut().unwrap() = Reverse(candidate);
        }
    }
    best.into_sorted_vec()
        .into_iter()
        .map(|Reverse(Hit(_, item))| item)
        .collect()
}

/// A cursor into one static genre group's ordered scores. The affinity shift is
/// constant for every title in the group, so adding it preserves that order.
struct TasteCursor<'a> {
    current: (u32, f32),
    pending: core::slice::Iter<'a, (u32, f32)>,
    shift: f32,
}

impl TasteCursor<'_> {
    fn base(&self) -> f32 {
        self.current.1 + self.shift
    }
}

impl PartialEq for TasteCursor<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for TasteCursor<'_> {}

impl PartialOrd for TasteCursor<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TasteCursor<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.base()
            .total_cmp(&other.base())
            .then(other.current.0.cmp(&self.current.0))
    }
}

fn taste_bases<'a>(
    catalog: &'a server_catalog::CatalogMap,
    taste: &[(String, f32)],
) -> impl Iterator<Item = (f32, &'a CatalogItem)> + 'a {
    let mut heads = BinaryHeap::from(
        catalog
            .taste_suggestions
            .iter()
            .filter_map(|group| {
                let fit: f32 = group
                    .genres
                    .iter()
                    .map(|genre| {
                        taste
                            .iter()
                            .find(|(name, _)| name == genre)
                            .map_or(0.0, |(_, weight)| *weight)
                    })
                    .sum();
                if fit <= 0.0 || fit.is_nan() {
                    return None;
                }
                let mut pending = group.candidates.iter();
                Some(TasteCursor {
                    current: *pending.next()?,
                    pending,
                    shift: 5.0 * fit,
                })
            })
            .collect::<Vec<_>>(),
    );
    std::iter::from_fn(move || {
        let mut cursor = heads.peek_mut()?;
        let base = cursor.base();
        let key = cursor.current.0;
        match cursor.pending.next() {
            Some(next) => cursor.current = *next,
            None => {
                std::collections::binary_heap::PeekMut::pop(cursor);
            }
        }
        // The immutable catalogue creates these cursors from its own item map.
        Some((base, &catalog[&key]))
    })
}

/// Suggested titles, as item keys.
#[must_use]
pub fn suggest_keys(data: &DataSet, ask: &SuggestAsk<'_>) -> Vec<u32> {
    let catalog = &data.catalog;
    let slot = usize::try_from(ask.slot).unwrap_or(0);
    let year: i32 = server_catalog::fresh::ymd(ask.today_days)[..4]
        .parse()
        .unwrap_or(0);
    let noise = |item: &CatalogItem, salt: usize| {
        entry_noise(ask.session, item.id as usize + slot * 7 + salt)
    };
    let seen: HashSet<_> = ask.seen.iter().copied().collect();
    let returned = |item: &CatalogItem| {
        item.release_year.is_none_or(|y| y <= year)
            && !seen.contains(&item.id)
            && eligible(ask.tier, item, &data.profiles)
    };
    let ok = |item: &CatalogItem| chart_ok(item) && returned(item);
    let chart = || {
        catalog
            .chart_keys
            .iter()
            .filter_map(|id| catalog.get(id))
            .filter(|i| i.popularity >= 6.0)
    };
    let mut sources: Vec<(&str, Vec<&CatalogItem>)> = Vec::new();
    if !ask.taste.is_empty() {
        sources.push((
            "for_you",
            bounded_group(
                taste_bases(catalog, ask.taste),
                returned,
                |i| 1.4 * noise(i, 1),
                1.4,
            ),
        ));
    }
    sources.push((
        "top10",
        bounded_group(
            chart().map(|item| (item.popularity, item)),
            returned,
            |item| 25.0 * noise(item, 2),
            25.0,
        ),
    ));
    let new = catalog
        .recent_suggestions
        .get(&year)
        .into_iter()
        .flatten()
        .filter_map(|key| catalog.get(key))
        .map(|item| ((1.0 + item.popularity).ln(), item));
    sources.push((
        "new",
        bounded_group(new, returned, |item| 1.4 * noise(item, 3), 1.4),
    ));
    let acclaimed = catalog
        .acclaimed_suggestions
        .iter()
        .filter_map(|(key, base)| catalog.get(key).map(|item| (*base, item)));
    sources.push((
        "acclaimed",
        bounded_group(acclaimed, returned, |item| 1.4 * noise(item, 4), 1.4),
    ));
    let season: Vec<&CatalogItem> = ask
        .season_events
        .iter()
        .filter_map(|event| data.vibe.seasons.get(*event))
        .flat_map(|subs| subs.iter().flat_map(|sub| sub.items.iter()))
        .filter_map(|key| catalog.get(key))
        .filter(|item| ok(item))
        .take(40)
        .collect();
    if !season.is_empty() {
        sources.push(("season", season));
    }
    let mut slugs: Vec<&String> = catalog
        .topic_keys
        .iter()
        .filter(|(_, keys)| keys.len() >= 30)
        .map(|(slug, _)| slug)
        .collect();
    slugs.sort();
    if !slugs.is_empty() {
        let pick =
            (entry_noise(ask.session, 41 + slot) * slugs.len() as f32) as usize % slugs.len();
        let items: Vec<&CatalogItem> = catalog.topic_keys[slugs[pick]]
            .iter()
            .filter_map(|key| catalog.get(key))
            .filter(|item| item.popularity >= 3.0 && ok(item))
            .take(40)
            .collect();
        if !items.is_empty() {
            sources.push(("topic", items));
        }
    }
    sources.sort_by(|a, b| {
        let weight = |name: &str| entry_noise(ask.session, name.len() * 13 + slot);
        weight(a.0).total_cmp(&weight(b.0))
    });
    take_in_turn(&sources, ask.limit)
}

/// One title from each group in turn, never one twice, at most three of a first genre.
fn take_in_turn(sources: &[(&str, Vec<&CatalogItem>)], limit: usize) -> Vec<u32> {
    let mut cursors = vec![0usize; sources.len()];
    let mut used: HashSet<u32> = HashSet::default();
    let mut per_genre: HashMap<&str, usize> = HashMap::default();
    let mut picked = Vec::new();
    'fill: loop {
        let mut progressed = false;
        for (n, (_, list)) in sources.iter().enumerate() {
            while cursors[n] < list.len() {
                let item = list[cursors[n]];
                cursors[n] += 1;
                let genre = per_genre
                    .entry(item.genres.first().map_or("", |genre| genre.as_str()))
                    .or_insert(0);
                if used.contains(&item.id) || *genre >= 3 {
                    continue;
                }
                *genre += 1;
                used.insert(item.id);
                picked.push(item.id);
                progressed = true;
                break;
            }
            if picked.len() >= limit {
                break 'fill;
            }
        }
        if !progressed {
            break;
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use server_catalog::sample::{sample_trust, write_sample};

    use super::*;

    fn best(mut scores: Vec<(f32, &CatalogItem)>) -> Vec<&CatalogItem> {
        scores.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        scores
            .into_iter()
            .take(GROUP_LIMIT)
            .map(|(_, item)| item)
            .collect()
    }

    #[test]
    fn bounded_scores_equal_full_ranking_and_leave_a_tail_unscored() {
        let folder = std::env::temp_dir().join(format!("suggest-bound-{}", std::process::id()));
        let manifest = write_sample(&folder);
        let data = DataSet::load(&manifest, &sample_trust()).unwrap();
        let exemplar = data.catalog.values().next().unwrap();
        let n = 12_000;
        let rows = (0..n)
            .map(|id| {
                let mut item = exemplar.clone();
                item.id = n - id;
                item
            })
            .collect::<Vec<_>>();
        for dense in [false, true] {
            let base = |i: usize| {
                if dense {
                    25.0
                } else {
                    20_000.0 / (1 + i) as f32
                }
            };
            for salt in ["fixture-a", "fixture-b", "fixture-c"] {
                let allowed = |item: &CatalogItem| !item.id.is_multiple_of(3);
                let boost = |item: &CatalogItem| 25.0 * entry_noise(salt, item.id as usize);
                let evaluated = Cell::new(0);
                let faster = bounded_group(
                    rows.iter().enumerate().map(|(i, item)| (base(i), item)),
                    allowed,
                    |item| {
                        evaluated.set(evaluated.get() + 1);
                        boost(item)
                    },
                    25.0,
                );
                let eager = best(
                    rows.iter()
                        .enumerate()
                        .filter(|(_, item)| allowed(item))
                        .map(|(i, item)| (base(i) + boost(item), item))
                        .collect(),
                );
                let ids = |items: Vec<&CatalogItem>| {
                    items.into_iter().map(|item| item.id).collect::<Vec<_>>()
                };
                assert_eq!(ids(faster), ids(eager), "{dense} {salt}");
                println!("flat={dense} {salt}: 8000 to {} scored", evaluated.get());
                if dense {
                    assert_eq!(evaluated.get(), 8_000);
                } else {
                    assert!(evaluated.get() <= 100, "{} scores", evaluated.get());
                }
            }
        }
    }
    #[test]
    fn genre_groups_preserve_personalized_ranking_with_negative_weights_and_ties() {
        let folder = std::env::temp_dir().join(format!("suggest-taste-{}", std::process::id()));
        let manifest = write_sample(&folder);
        let data = DataSet::load(&manifest, &sample_trust()).unwrap();
        let exemplar = data.catalog.values().find(|item| chart_ok(item)).unwrap();
        let genre_sets = [
            vec!["Comedy", "Action"],
            vec!["Drama"],
            vec!["Action", "Comedy", "Action"],
            vec!["Comedy", "Drama"],
        ];
        let catalog = server_catalog::CatalogMap::new(
            (1..=8_000_u32)
                .map(|id| {
                    let mut item = exemplar.clone();
                    item.id = id;
                    item.popularity = (100_000.0 / id as f32).max(6.0);
                    item.vote_average = 6.0 + (id % 5) as f32 / 4.0;
                    item.genres = genre_sets[id as usize % genre_sets.len()]
                        .iter()
                        .map(|genre| (*genre).to_owned())
                        .collect();
                    item
                })
                .collect(),
        );
        assert_eq!(catalog.taste_suggestions.len(), 4);
        for taste in [
            vec![("Action".to_owned(), 2.0), ("Comedy".to_owned(), -1.0)],
            vec![("Drama".to_owned(), 1.0), ("Comedy".to_owned(), 1.0)],
            vec![("Comedy".to_owned(), -1.0)],
        ] {
            let allowed = |item: &CatalogItem| !item.id.is_multiple_of(3);
            let boost = |item: &CatalogItem| 1.4 * entry_noise("personal", item.id as usize);
            let evaluated = Cell::new(0);
            let actual = bounded_group(
                taste_bases(&catalog, &taste),
                allowed,
                |item| {
                    evaluated.set(evaluated.get() + 1);
                    boost(item)
                },
                1.4,
            );
            let scored = catalog
                .values()
                .filter(|item| allowed(item))
                .filter_map(|item| {
                    let fit: f32 = item
                        .genres
                        .iter()
                        .map(|genre| {
                            taste
                                .iter()
                                .find(|(name, _)| name == genre)
                                .map_or(0.0, |(_, weight)| *weight)
                        })
                        .sum();
                    (fit > 0.0).then(|| {
                        (
                            (1.0 + item.popularity).ln()
                                + 0.25 * item.vote_average
                                + 5.0 * fit
                                + boost(item),
                            item,
                        )
                    })
                })
                .collect::<Vec<_>>();
            let old_count = scored.len();
            let expected = best(scored);
            let ids = |items: Vec<&CatalogItem>| {
                items.into_iter().map(|item| item.id).collect::<Vec<_>>()
            };
            assert_eq!(ids(actual), ids(expected), "{taste:?}");
            println!(
                "taste fixture {taste:?}: {old_count} to {} final scores, 4 affinity calculations",
                evaluated.get()
            );
        }
    }
}
