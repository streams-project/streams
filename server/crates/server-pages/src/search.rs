//! Search: titles first, then people, near misses, full text and topics. Every result still passes
//! the rules, so a limited profile looks further and keeps what it may see.

use rusqlite::{Connection, OpenFlags};
use server_catalog::DataSet;
use server_catalog::det::{HashMap, HashSet};
use server_catalog::manifest::role;
use server_catalog::people::{normalise, within_edits};
use server_domain::catalog::CatalogItem;

use crate::page::{Tier, eligible};

mod fuzzy;
use fuzzy::FuzzyTitles;

/// Fewer title matches than this and the search reads the full text.
const FEW_TITLES: usize = 5;
/// Normalised titles with their weight, built once per data set.
#[derive(Debug, Default)]
pub struct TitleIndex {
    /// Item key, weight, normalised title with a space at each end.
    rows: Vec<(u32, f32, String)>,
    /// Sorted tokens with the row offsets of the title names that contain each token.
    words: Vec<(Box<str>, Box<[usize]>)>,
    fuzzy: Option<FuzzyTitles>,
}

/// One continuous score, so a real title stands out among equal matches, and an entry with nothing
/// to show sinks and is still found when it is the only match.
fn search_weight(item: &CatalogItem) -> f32 {
    let has = |path: &Option<String>| path.as_deref().is_some_and(|text| !text.is_empty());
    (1.0 + item.popularity.max(0.0)).ln()
        + if has(&item.poster_path) { 0.8 } else { 0.0 }
        + if has(&item.backdrop_path) { 0.3 } else { 0.0 }
        + if item.overview.chars().count() >= 30 {
            0.4
        } else {
            0.0
        }
        + 0.25 * (1.0 + item.vote_count as f32).ln().min(6.0)
}

impl TitleIndex {
    /// Read every title of a set.
    #[must_use]
    pub fn build(data: &DataSet) -> Self {
        // A title is found by its name and by its other names: the original title and its names
        // in other languages, so a viewer can search in their own language.
        let mut items: Vec<_> = data.catalog.findable().collect();
        items.sort_unstable_by_key(|item| item.id);
        let mut rows = Vec::new();
        let mut primary = Vec::new();
        for item in items {
            let vouched = data.catalog.is_vouched();
            let weight = search_weight(item) + 2.0 * data.catalog.proof(item.id);
            let mut names = vec![normalise(&item.title)];
            for other in &item.other_names {
                let other = normalise(other);
                if !other.is_empty() && !names.contains(&other) {
                    names.push(other);
                }
            }
            if if vouched {
                data.catalog.on_shelf(item.id)
            } else {
                item.popularity >= 1.0
            } {
                primary.push((rows.len(), item.popularity));
            }
            rows.extend(
                names
                    .into_iter()
                    .map(|name| (item.id, weight, format!(" {name} "))),
            );
        }
        let fuzzy = Some(FuzzyTitles::new(primary, &rows));
        Self {
            fuzzy,
            ..Self::from_rows(rows)
        }
    }

    fn from_rows(rows: Vec<(u32, f32, String)>) -> Self {
        let mut words: HashMap<&str, Vec<usize>> = HashMap::default();
        for (offset, (_, _, title)) in rows.iter().enumerate() {
            for word in title.split(' ').filter(|word| !word.is_empty()) {
                let offsets = words.entry(word).or_default();
                if offsets.last() != Some(&offset) {
                    offsets.push(offset);
                }
            }
        }
        let mut words: Vec<_> = words
            .into_iter()
            .map(|(word, offsets)| (Box::<str>::from(word), offsets.into_boxed_slice()))
            .collect();
        words.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Self {
            rows,
            words,
            fuzzy: None,
        }
    }

    fn candidates(&self, head: &[&str], last: &str, mut visit: impl FnMut(usize)) {
        let mut anchor: Option<&[usize]> = None;
        for word in head {
            let Ok(index) = self
                .words
                .binary_search_by(|(key, _)| key.as_ref().cmp(word))
            else {
                return;
            };
            let offsets = &self.words[index].1;
            if anchor.is_none_or(|current| offsets.len() < current.len()) {
                anchor = Some(offsets);
            }
        }

        let start = self.words.partition_point(|(word, _)| word.as_ref() < last);
        let words = &self.words[start..];
        let terms = words.partition_point(|(word, _)| word.starts_with(last));
        let matching = &words[..terms];
        let budget = anchor.map_or(self.rows.len(), <[usize]>::len);
        // Include the dictionary entries in the work estimate. Prefixes that match many
        // distinct rare words can cost more to expand than a sequential row scan.
        let Some((_, first)) = matching.first() else {
            return;
        };
        let prefix_budget = budget.saturating_sub(terms);
        let prefix_cost = if terms < prefix_budget {
            matching.iter().try_fold(0usize, |visits, (_, offsets)| {
                let visits = visits.saturating_add(offsets.len());
                (visits < prefix_budget).then_some(visits)
            })
        } else {
            None
        };
        let Some(visits) = prefix_cost else {
            if let Some(offsets) = anchor {
                offsets.iter().copied().for_each(visit);
            } else {
                (0..self.rows.len()).for_each(visit);
            }
            return;
        };
        if terms == 1 {
            first.iter().copied().for_each(visit);
            return;
        }
        let offsets = matching
            .iter()
            .map(|(_, offsets)| offsets)
            .flat_map(|offsets| offsets.iter().copied());
        const BITS: usize = u64::BITS as usize;
        let chunks = self.rows.len().div_ceil(BITS);
        if visits < chunks {
            let mut seen = HashSet::default();
            for offset in offsets {
                if seen.insert(offset) {
                    visit(offset);
                }
            }
        } else {
            // Dense unions use one bit per title-name row and visit rows in storage order.
            let mut seen = vec![0u64; chunks];
            for offset in offsets {
                seen[offset / BITS] |= 1 << (offset % BITS);
            }
            for (chunk, mut bits) in seen.into_iter().enumerate() {
                while bits != 0 {
                    visit(chunk * BITS + bits.trailing_zeros() as usize);
                    bits &= bits - 1;
                }
            }
        }
    }

    fn scored(&self, query: &str) -> Vec<(f32, u32)> {
        let words: Vec<&str> = query.split(' ').filter(|w| !w.is_empty()).collect();
        let Some((last, head)) = words.split_last() else {
            return Vec::new();
        };
        let exact = format!(" {query} ");
        let starts = format!(" {query}");
        let head_pats: Vec<String> = head.iter().map(|w| format!(" {w} ")).collect();
        let last_pat = format!(" {last}");
        let mut hits = Vec::new();
        self.candidates(head, last, |offset| {
            let (key, weight, t) = &self.rows[offset];
            if t.contains(&last_pat) && head_pats.iter().all(|p| t.contains(p.as_str())) {
                let tier = if *t == exact {
                    3.0
                } else if t.starts_with(&starts) {
                    1.6
                } else {
                    0.0
                };
                hits.push((tier + weight, *key));
            }
        });
        hits
    }

    /// Keys of titles whose words all match; the last word may be unfinished. An alias swap
    /// competes on the same score.
    #[must_use]
    pub fn matches(&self, query: &str, aliases: &[Vec<String>], limit: usize) -> Vec<u32> {
        let mut hits = self.scored(query);
        for variant in alias_variants(query, aliases) {
            hits.extend(self.scored(&variant));
        }
        rank(hits, limit)
    }
}

fn rank(mut hits: Vec<(f32, u32)>, limit: usize) -> Vec<u32> {
    let order = |a: &(f32, u32), b: &(f32, u32)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
    let mut seen = HashSet::default();
    let mut keys = Vec::with_capacity(limit.min(hits.len()));
    let mut remaining = hits.as_mut_slice();
    let mut chunk = limit;
    while keys.len() < limit && !remaining.is_empty() {
        let count = chunk.min(remaining.len());
        if count < remaining.len() {
            remaining.select_nth_unstable_by(count, order);
        }
        let (best, tail) = remaining.split_at_mut(count);
        best.sort_unstable_by(order);
        keys.extend(
            best.iter()
                .filter_map(|&(_, key)| seen.insert(key).then_some(key))
                .take(limit - keys.len()),
        );
        remaining = tail;
        // Aliases can occupy several high-ranked positions for the same title.
        chunk = chunk.saturating_mul(2);
    }
    keys
}

/// The groups of words that mean the same in a title, from the data set.
#[must_use]
pub fn load_aliases(data: &DataSet) -> Vec<Vec<String>> {
    let Some(path) = data.files.get(role::ALIASES) else {
        return Vec::new();
    };
    let groups: Vec<Vec<String>> = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    groups
        .into_iter()
        .map(|group| group.iter().map(|word| normalise(word)).collect())
        .collect()
}

/// The query with one word swapped for each other member of its group.
fn alias_variants(query: &str, aliases: &[Vec<String>]) -> Vec<String> {
    let words: Vec<&str> = query.split(' ').filter(|w| !w.is_empty()).collect();
    let mut out = Vec::new();
    for (i, word) in words.iter().enumerate() {
        for group in aliases
            .iter()
            .filter(|group| group.iter().any(|m| m == word))
        {
            for other in group.iter().filter(|m| m.as_str() != *word) {
                let mut variant = words.clone();
                variant[i] = other;
                out.push(variant.join(" "));
            }
        }
    }
    out
}

/// Titles whose overview, genres or director hold the query as a phrase. Only letters and digits
/// reach the query, so nothing in it reads as full text syntax. The table is checked at load.
fn full_text(data: &DataSet, query: &str, limit: usize) -> Vec<u32> {
    let Some(path) = data.files.get(role::CATALOG) else {
        return Vec::new();
    };
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Vec::new();
    };
    let Ok(mut statement) = conn.prepare(
        "SELECT c.id FROM catalog_fts f JOIN catalog c ON c.id = f.id WHERE catalog_fts MATCH ?1 \
         ORDER BY rank, c.popularity DESC LIMIT ?2",
    ) else {
        return Vec::new();
    };
    let phrase = format!("\"{query}\"");
    let cap = i64::try_from(limit).unwrap_or(i64::MAX);
    let Ok(rows) = statement.query_map(rusqlite::params![phrase, cap], |row| row.get::<_, i64>(0))
    else {
        return Vec::new();
    };
    rows.filter_map(Result::ok)
        .filter_map(|key| u32::try_from(key).ok())
        .collect()
}

/// Near misses, only when few titles were found. Compared on the normalised title, as the old code
/// meant to do when it compared raw title lengths.
fn near_misses(data: &DataSet, query: &str) -> Vec<u32> {
    let length = query.chars().count();
    let max = if length <= 7 { 1 } else { 2 };
    let mut hits: Vec<&CatalogItem> = data
        .catalog
        .values()
        .filter(|item| data.catalog.is_vouched() || item.popularity >= 1.0)
        .filter(|item| {
            let name = normalise(&item.title);
            name.chars().count().abs_diff(length) <= max && within_edits(query, &name, max)
        })
        .collect();
    hits.sort_unstable_by(|a, b| b.popularity.total_cmp(&a.popularity).then(a.id.cmp(&b.id)));
    hits.into_iter().take(12).map(|item| item.id).collect()
}

/// The keys of a search, best first, filtered to what this tier may see.
#[must_use]
pub fn search_keys(
    data: &DataSet,
    index: &TitleIndex,
    aliases: &[Vec<String>],
    tier: Tier,
    raw: &str,
    wanted: usize,
) -> Vec<u32> {
    let query = normalise(raw);
    if query.is_empty() {
        return Vec::new();
    }
    let catalog = &data.catalog;
    let limit = if tier == Tier::Adult {
        wanted
    } else {
        (wanted * 4).min(200)
    };
    let title_keys = index.matches(&query, aliases, limit);
    let text_keys = if title_keys.len() < FEW_TITLES {
        full_text(data, &query, limit)
    } else {
        Vec::new()
    };
    let (exact_person, person_keys) = data.people.titles_for(raw, 24);
    let mut near = Vec::new();
    if title_keys.len() < 4 && person_keys.is_empty() && query.chars().count() >= 4 {
        near = index.fuzzy.as_ref().map_or_else(
            || near_misses(data, &query),
            |fuzzy| fuzzy.matches(&index.rows, &query),
        );
    }
    let popularity = |key: &u32| catalog.get(key).map_or(0.0, |item| item.popularity);
    let (title_keys, near) = if near.is_empty() {
        (title_keys, near)
    } else {
        let mut all: Vec<u32> = title_keys.iter().chain(near.iter()).copied().collect();
        all.sort_by(|a, b| popularity(b).total_cmp(&popularity(a)).then(a.cmp(b)));
        all.dedup();
        (all, Vec::new())
    };
    let word_person = if !exact_person && person_keys.is_empty() {
        data.people.person_by_word(raw, 24)
    } else {
        None
    };
    let best_title = title_keys.iter().map(popularity).fold(0.0f32, f32::max);
    let word_first = word_person
        .as_ref()
        .is_some_and(|(_, weight, _)| *weight > 60.0 && best_title < 40.0);
    let word_keys = word_person.map(|(_, _, keys)| keys).unwrap_or_default();
    let topic = data.topics.match_query(&query).into_iter().next();
    let topic_keys: Vec<u32> = topic
        .and_then(|(slug, _)| catalog.topic_keys.get(slug))
        .map(|keys| {
            keys.iter()
                .filter(|key| catalog.is_vouched() || popularity(key) >= 1.0)
                .take(30)
                .copied()
                .collect()
        })
        .unwrap_or_default();
    let named_title = title_keys
        .iter()
        .filter_map(|key| catalog.get(key))
        .any(|item| normalise(&item.title) == query);
    let person_first = exact_person && (query.contains(' ') || !named_title);
    let ordered: Vec<u32> = if person_first {
        person_keys
            .iter()
            .take(12)
            .chain(&title_keys)
            .chain(person_keys.iter().skip(12))
            .chain(&text_keys)
            .chain(&topic_keys)
            .copied()
            .collect()
    } else if word_first {
        word_keys
            .iter()
            .take(12)
            .chain(&title_keys)
            .chain(word_keys.iter().skip(12))
            .chain(&person_keys)
            .chain(&text_keys)
            .chain(&topic_keys)
            .copied()
            .collect()
    } else {
        title_keys
            .iter()
            .chain(&person_keys)
            .chain(&near)
            .chain(word_keys.iter().take(8))
            .chain(&text_keys)
            .chain(&topic_keys)
            .copied()
            .collect()
    };
    let mut seen = HashSet::default();
    ordered
        .into_iter()
        .filter(|key| seen.insert(*key))
        .filter(|key| {
            catalog
                .get(key)
                .is_some_and(|item| eligible(tier, item, &data.profiles))
        })
        .take(wanted)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The previous production retrieval, retained as a parity oracle for the title stage.
    fn scan(index: &TitleIndex, query: &str, aliases: &[Vec<String>], limit: usize) -> Vec<u32> {
        let mut hits = Vec::new();
        for query in std::iter::once(query.to_owned()).chain(alias_variants(query, aliases)) {
            let words: Vec<_> = query.split(' ').filter(|word| !word.is_empty()).collect();
            let Some((last, head)) = words.split_last() else {
                continue;
            };
            let exact = format!(" {query} ");
            let starts = format!(" {query}");
            let head: Vec<_> = head.iter().map(|word| format!(" {word} ")).collect();
            let last = format!(" {last}");
            for (key, weight, title) in &index.rows {
                if title.contains(&last) && head.iter().all(|word| title.contains(word.as_str())) {
                    let tier = if *title == exact {
                        3.0
                    } else if title.starts_with(&starts) {
                        1.6
                    } else {
                        0.0
                    };
                    hits.push((tier + weight, *key));
                }
            }
        }
        hits.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut seen = HashSet::default();
        hits.into_iter()
            .filter(|(_, key)| seen.insert(*key))
            .take(limit)
            .map(|(_, key)| key)
            .collect()
    }

    #[test]
    fn indexed_titles_preserve_alias_order_prefixes_and_ties() {
        let titles = [
            (1, 2.0, "the long road"),
            (1, 2.0, "el camino"),
            (2, 3.0, "the road"),
            (3, 3.0, "the road"),
            (4, 20.0, "road the theatre"),
            (5, 1.0, "the theater theater"),
            (6, 4.0, "東京 物語"),
            (7, 1.0, "東京 物語 物語集"),
            (8, 3.0, "there"),
        ];
        let index = TitleIndex::from_rows(
            titles
                .into_iter()
                .map(|(id, weight, title)| (id, weight, format!(" {title} ")))
                .collect(),
        );
        let aliases = vec![vec!["theater".into(), "theatre".into()]];
        for query in [
            "",
            "the",
            "th",
            "the road",
            "road th",
            "the the",
            "long ro",
            "  the   road ",
            "el cam",
            "theater",
            "東京 物",
            "物語 東",
            "z",
            "missing the",
        ] {
            for limit in [0, 1, 2, 20] {
                assert_eq!(
                    index.matches(query, &aliases, limit),
                    scan(&index, query, &aliases, limit),
                    "{query:?} at {limit}",
                );
            }
        }
        assert_eq!(index.matches("road th", &[], 3), [4, 2, 3]);
        assert_eq!(index.matches("東京 物", &[], 5), [6, 7]);
    }

    #[test]
    fn title_ranking_extends_the_prefix_when_aliases_repeat() {
        let index = TitleIndex::from_rows(
            (0..100)
                .map(|alias| (1, 3.0, format!(" film alias{alias} ")))
                .chain([
                    (3, 1.0, " film three ".into()),
                    (2, 1.0, " film two ".into()),
                ])
                .collect(),
        );
        assert_eq!(index.matches("film", &[], 3), [1, 2, 3]);
        for limit in [0, 1, 2, 3, 100] {
            assert_eq!(
                index.matches("film", &[], limit),
                scan(&index, "film", &[], limit)
            );
        }
    }

    #[test]
    fn fuzzy_search_recovers_normalised_titles_and_applies_profile_rules() {
        use server_catalog::sample::{sample_trust, special, write_sample};

        let directory = std::env::temp_dir().join(format!("fuzzy-search-{}", std::process::id()));
        let manifest = write_sample(&directory);
        let data = DataSet::load(&manifest, &sample_trust()).unwrap();
        let mut index = TitleIndex::build(&data);
        let accent = server_catalog::catalog::item_key("movie", special::ACCENT_NAME);
        let twin = server_catalog::catalog::item_key("movie", special::SHARED_ID);
        let cases = [
            (Tier::Adult, "Cfaé Münster", accent, true),
            (Tier::Adult, "Twim Film", twin, true),
            (Tier::LittleKids, "Twim Film", twin, false),
        ];
        let indexed: Vec<_> = cases
            .iter()
            .map(|&(tier, query, key, visible)| {
                let found = search_keys(&data, &index, &[], tier, query, 40);
                assert_eq!(found.contains(&key), visible);
                found
            })
            .collect();
        index.fuzzy = None;
        for ((tier, query, _, _), found) in cases.into_iter().zip(indexed) {
            assert_eq!(search_keys(&data, &index, &[], tier, query, 40), found);
        }
    }

    #[test]
    #[ignore = "release-mode synthetic title retrieval replay"]
    fn title_retrieval_replay() {
        use std::hint::black_box;
        use std::time::Instant;

        let rows = (0..200_000)
            .flat_map(|id| {
                let weight = (id % 81) as f32 / 4.0;
                [
                    (
                        id,
                        weight,
                        format!(" the saga region{} title{id:06} ", id % 203),
                    ),
                    (
                        id,
                        weight,
                        format!(" la historia locale{} code{id:06} ", id % 119),
                    ),
                ]
            })
            .collect();
        let start = Instant::now();
        let index = TitleIndex::from_rows(rows);
        let posting_bytes: usize = index
            .words
            .iter()
            .map(|(word, offsets)| word.len() + offsets.len() * size_of::<usize>())
            .sum::<usize>()
            + index.words.capacity() * size_of::<(Box<str>, Box<[usize]>)>();
        println!(
            "rows={} tokens={} posting_bytes={posting_bytes} build={:?}",
            index.rows.len(),
            index.words.len(),
            start.elapsed()
        );
        let aliases = vec![vec!["saga".into(), "historia".into()]];
        for query in [
            "title178349",
            "saga title1783",
            "region42 tit",
            "code",
            "the",
            "missing",
        ] {
            let expected = scan(&index, query, &aliases, 60);
            assert_eq!(index.matches(query, &aliases, 60), expected);
            let words: Vec<_> = query.split_ascii_whitespace().collect();
            let (last, head) = words.split_last().unwrap();
            let mut visited = 0;
            index.candidates(head, last, |_| visited += 1);
            let measure = |indexed| {
                let start = Instant::now();
                for _ in 0..10 {
                    let actual = if indexed {
                        index.matches(black_box(query), &aliases, 60)
                    } else {
                        scan(&index, black_box(query), &aliases, 60)
                    };
                    assert_eq!(black_box(actual), expected);
                }
                start.elapsed() / 10
            };
            let mut scan_times = Vec::new();
            let mut index_times = Vec::new();
            for _ in 0..3 {
                scan_times.push(measure(false));
                index_times.push(measure(true));
            }
            scan_times.sort_unstable();
            index_times.sort_unstable();
            println!(
                "{query:?} visited={visited} scan={:?} index={:?}",
                scan_times[1], index_times[1]
            );
        }
    }
}
