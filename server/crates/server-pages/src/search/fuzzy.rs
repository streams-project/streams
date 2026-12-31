//! Banded optimal string alignment over sorted titles, with shared prefix computation.

use std::ops::Range;

use server_catalog::names::Names;

use super::rank;

mod anchors;
mod bits;
use anchors::Anchors;
use bits::BitsQuery;

const MAX_EDITS: usize = 2;
const OUTSIDE: u8 = (MAX_EDITS + 1) as u8;

fn plain<'a>(names: &'a Names, entry: &(u32, f32)) -> &'a str {
    names.plain(entry.0 as usize)
}

#[derive(Debug)]
pub(super) struct FuzzyTitles {
    // Row in the shared names and popularity used by fuzzy ranking.
    primary: Box<[(u32, f32)]>,
    anchors: Option<Anchors>,
}

impl FuzzyTitles {
    pub(super) fn new(primary: Vec<(usize, f32)>, rows: &Names) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "no set has that many names"
        )]
        let mut primary: Box<[_]> = primary
            .into_iter()
            .map(|(row, popularity)| (row as u32, popularity))
            .collect();
        primary.sort_unstable_by(|a, b| plain(rows, a).cmp(plain(rows, b)));
        let anchors = Anchors::build(&primary, rows);
        Self { primary, anchors }
    }

    pub(super) fn matches(&self, rows: &Names, query: &str) -> Vec<u32> {
        let mut hits = Vec::new();
        self.visit(rows, query, |score, key| hits.push((score, key)));
        rank(hits, 12)
    }

    fn visit(&self, rows: &Names, query: &str, mut hit: impl FnMut(f32, u32)) {
        let query: Vec<_> = query.chars().collect();
        let edits = if query.len() <= 7 { 1 } else { MAX_EDITS };
        if let Some(anchors) = &self.anchors
            && let Some(bits) = BitsQuery::new(&query, edits)
            && anchors.candidates(&bits, self.primary.len(), |offset| {
                let (row, popularity) = self.primary[offset];
                if bits.matches(rows.plain(row as usize)) {
                    hit(popularity, rows.key(row as usize));
                }
            })
        {
            return;
        }
        self.visit_trie(rows, &query, edits, hit);
    }

    fn visit_trie(
        &self,
        rows: &Names,
        query: &[char],
        edits: usize,
        mut hit: impl FnMut(f32, u32),
    ) {
        let text = |index: usize| plain(rows, &self.primary[index]);
        let mut initial = Band::empty(0);
        for (i, cost) in initial.cost[..=edits.min(query.len())]
            .iter_mut()
            .enumerate()
        {
            *cost = i as u8;
        }
        let mut stack = vec![Prefix {
            left: 0..self.primary.len(),
            end: 0,
            depth: 0,
            last: None,
            band: initial,
            before: Band::empty(0),
        }];
        while let Some(prefix) = stack.last_mut() {
            if prefix.left.is_empty() {
                stack.pop();
                continue;
            }
            let first = prefix.left.start;
            let suffix = &text(first)[prefix.end..];
            let Some(letter) = suffix.chars().next() else {
                if prefix.band.get(query.len()) <= edits as u8 {
                    let (row, popularity) = self.primary[first];
                    hit(popularity, rows.key(row as usize));
                }
                prefix.left.start += 1;
                continue;
            };
            let bytes = letter.len_utf8();
            let matches = |index: usize| text(index)[prefix.end..].starts_with(&suffix[..bytes]);
            let end = if matches(prefix.left.end - 1) {
                prefix.left.end
            } else {
                // All remaining names have the parent prefix; equal next scalars form one run.
                first
                    + self.primary[first..prefix.left.end].partition_point(|entry| {
                        plain(rows, entry)[prefix.end..].starts_with(&suffix[..bytes])
                    })
            };
            prefix.left.start = end;
            let depth = prefix.depth + 1;
            if depth > query.len().saturating_add(edits) {
                continue;
            }
            let band = prefix.extend(letter, query, edits);
            if band.cost.iter().all(|&cost| cost > edits as u8) {
                // Any transposition crossing this row has a predecessor two rows back.
                // Deleting one scalar from that same predecessor reaches this row at the
                // same cost as the swap. Hence an empty band also rules out crossing swaps.
                continue;
            }
            let next = Prefix {
                left: first..end,
                end: prefix.end + bytes,
                depth,
                last: Some(letter),
                band,
                before: prefix.band,
            };
            stack.push(next);
        }
    }
}

#[derive(Clone, Copy)]
struct Band {
    start: usize,
    cost: [u8; 2 * MAX_EDITS + 1],
}

impl Band {
    fn empty(start: usize) -> Self {
        Self {
            start,
            cost: [OUTSIDE; 2 * MAX_EDITS + 1],
        }
    }

    fn get(&self, column: usize) -> u8 {
        column
            .checked_sub(self.start)
            .and_then(|offset| self.cost.get(offset))
            .copied()
            .unwrap_or(OUTSIDE)
    }
}

struct Prefix {
    left: Range<usize>,
    end: usize,
    depth: usize,
    last: Option<char>,
    band: Band,
    before: Band,
}

impl Prefix {
    fn extend(&self, letter: char, query: &[char], edits: usize) -> Band {
        let depth = self.depth + 1;
        let mut band = Band::empty(depth.saturating_sub(edits));
        for column in band.start..=query.len().min(depth + edits) {
            let mut cost = self.band.get(column) + 1;
            if column > 0 {
                cost = cost.min(band.get(column - 1) + 1);
                cost = cost.min(self.band.get(column - 1) + u8::from(letter != query[column - 1]));
                if column >= 2
                    && self.last == Some(query[column - 1])
                    && letter == query[column - 2]
                {
                    cost = cost.min(self.before.get(column - 2) + 1);
                }
            }
            band.cost[column - band.start] = cost.min(OUTSIDE);
        }
        band
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use server_catalog::people::within_edits;

    fn fixture(names: impl IntoIterator<Item = String>) -> (Names, FuzzyTitles) {
        let mut rows = Names::default();
        for (i, name) in names.into_iter().enumerate() {
            rows.push(i as u32, (i % 107 + 1) as f32 / 10.0, &name);
        }
        let primary = (0..rows.len())
            .map(|row| (row, rows.weight(row)))
            .filter(|row| row.1 >= 1.0)
            .collect();
        let index = FuzzyTitles::new(primary, &rows);
        (rows, index)
    }

    fn scan_matches(rows: &Names, query: &str) -> Vec<(f32, u32)> {
        let length = query.chars().count();
        let edits = if length <= 7 { 1 } else { 2 };
        (0..rows.len())
            .filter(|&row| rows.weight(row) >= 1.0)
            .filter(|&row| {
                let name = rows.plain(row);
                name.chars().count().abs_diff(length) <= edits && within_edits(query, name, edits)
            })
            .map(|row| (rows.weight(row), rows.key(row)))
            .collect()
    }

    fn assert_parity(rows: &Names, index: &FuzzyTitles, query: &str) {
        let mut expected = scan_matches(rows, query);
        let mut actual = Vec::new();
        index.visit(rows, query, |score, key| actual.push((score, key)));
        expected.sort_unstable_by_key(|row| row.1);
        actual.sort_unstable_by_key(|row| row.1);
        assert_eq!(actual, expected, "{query:?}");
        expected.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        assert_eq!(
            index.matches(rows, query),
            expected
                .into_iter()
                .take(12)
                .map(|row| row.1)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn separated_anchors_and_bit_verification_preserve_exact_matches() {
        let target = String::from("東京駅南口珈琲店春夜祭");
        let (rows, index) = fixture(
            (0..2048)
                .map(|id| format!("a short name {id:04}"))
                .chain(std::iter::once(target.clone())),
        );
        let mut shifted: Vec<_> = target.chars().collect();
        shifted.swap(2, 3);
        shifted.swap(7, 8);
        let bits = BitsQuery::new(&shifted, 2).unwrap();
        let mut candidates = Vec::new();
        assert!(
            index
                .anchors
                .as_ref()
                .unwrap()
                .candidates(&bits, index.primary.len(), |i| candidates.push(i))
        );
        let id = rows.key(rows.len() - 1);
        assert!(
            candidates
                .iter()
                .any(|&i| rows.key(index.primary[i].0 as usize) == id)
        );
        assert!(bits.matches(&target));
        assert_parity(&rows, &index, &shifted.iter().collect::<String>());
        for size in [4, 7, 8, 10, 11, 62, 63] {
            let query = format!("{}東京", "a".repeat(size - 2));
            let chars: Vec<_> = query.chars().collect();
            let edits = if size <= 7 { 1 } else { 2 };
            let bits = BitsQuery::new(&chars, edits).unwrap();
            for name in [
                query.clone(),
                format!("{query}東"),
                format!("{query}abcdef"),
                format!("{}京東", "a".repeat(size - 2)),
                format!("{}東京", "a".repeat(size - 4)),
                String::new(),
            ] {
                assert_eq!(
                    bits.matches(&name),
                    within_edits(&query, &name, edits),
                    "{query:?} {name:?}"
                );
            }
        }
    }

    #[test]
    fn pruned_osa_matches_full_scan_on_unicode_prefixes_and_transpositions() {
        let mut names = vec![String::new()];
        let mut band = names.clone();
        for _ in 0..5 {
            band = band
                .into_iter()
                .flat_map(|prefix| {
                    ['a', '東', 'é']
                        .into_iter()
                        .map(move |letter| format!("{prefix}{letter}"))
                })
                .collect();
            names.extend(band.iter().cloned());
        }
        let queries = names.clone();
        let (rows, index) = fixture(
            names
                .iter()
                .chain(&names)
                .cloned()
                .chain(names.iter().map(|name| format!("black{name}島"))),
        );
        for query in queries {
            assert_parity(&rows, &index, &query);
            assert_parity(&rows, &index, &format!("blcak{query}島"));
        }
        assert_parity(&rows, &index, "blνck東島a");
        assert_parity(&rows, &index, "blacka");
    }

    #[test]
    fn long_queries_use_banded_trie() {
        let long = format!("{}東京", "a".repeat(62));
        let (rows, index) = fixture((0..20).map(|_| long.clone()));
        assert_parity(&rows, &index, &format!("{}京東", "a".repeat(62)));
    }

    #[test]
    #[ignore = "release-mode synthetic fuzzy retrieval replay"]
    fn fuzzy_retrieval_replay() {
        use std::hint::black_box;
        use std::time::Instant;

        let names: Vec<_> = (0..100_000usize)
            .map(|id| {
                let mut state = (id as u64)
                    .wrapping_mul(0x9e3779b97f4a7c15)
                    .wrapping_add(0x517cc1b727220a95);
                (0..8 + id % 9)
                    .map(|_| {
                        let letter = char::from(b'a' + (state % 26) as u8);
                        state = state.rotate_left(11).wrapping_mul(0xbf58476d1ce4e5b9);
                        letter
                    })
                    .collect::<String>()
            })
            .collect();
        let start = Instant::now();
        let (rows, index) = fixture(names.iter().cloned());
        println!(
            "rows={} indexed={} vector_bytes={} bloom_bytes={} prepare={:?}",
            rows.len(),
            index.primary.len(),
            index.primary.len() * size_of::<(usize, f32)>(),
            index.anchors.as_ref().unwrap().bytes(),
            start.elapsed()
        );
        let mut queries = Vec::new();
        for i in (0..names.len()).step_by(100) {
            let name = &names[i];
            queries.push(name.clone());
            let mut letters: Vec<_> = name.chars().collect();
            letters[2] = if letters[2] == 'z' {
                'a'
            } else {
                char::from(letters[2] as u8 + 1)
            };
            queries.push(letters.iter().collect());
            letters = name.chars().collect();
            letters.swap(3, 4);
            queries.push(letters.iter().collect());
            letters = name.chars().collect();
            letters[1] = 'x';
            letters[6] = 'q';
            queries.push(letters.iter().collect());
            queries.push(format!("zzzzzzzz{i}"));
        }

        let sample: Vec<_> = queries.iter().step_by(101).collect();
        let start = Instant::now();
        let expected: Vec<_> = sample
            .iter()
            .map(|q| rank(scan_matches(&rows, black_box(q)), 12))
            .collect();
        let scan = start.elapsed();
        let replay = |trie: bool| {
            let start = Instant::now();
            for (&q, keys) in sample.iter().zip(&expected) {
                let mut hits = Vec::new();
                let mut collect = |score, key| hits.push((score, key));
                if trie {
                    let chars: Vec<_> = q.chars().collect();
                    let edits = if chars.len() <= 7 { 1 } else { 2 };
                    index.visit_trie(&rows, &chars, edits, &mut collect);
                } else {
                    index.visit(&rows, q, collect);
                }
                assert_eq!(&black_box(rank(hits, 12)), keys, "{q:?}");
            }
            start.elapsed()
        };
        let medians = [true, false].map(|trie| {
            let mut times = [replay(trie), replay(trie), replay(trie)];
            times.sort_unstable();
            times[1]
        });
        let mut selected = 0;
        let mut candidates = 0;
        for q in &sample {
            let chars: Vec<_> = q.chars().collect();
            let bits = BitsQuery::new(&chars, 2).unwrap();
            if index
                .anchors
                .as_ref()
                .unwrap()
                .candidates(&bits, index.primary.len(), |_| candidates += 1)
            {
                selected += 1;
            }
        }
        println!(
            "sample={} prepared_scan={scan:?} band_trie={:?} hybrid={:?} anchors_selected={selected} candidates={candidates}",
            sample.len(),
            medians[0],
            medians[1]
        );

        let (rows, index) = fixture((0..100_000).map(|id| format!("the storm{id:05}")));
        assert_parity(&rows, &index, "the strom01234");
        assert_parity(&rows, &index, "the storm0123");
        let start = Instant::now();
        let query = black_box("the storm0123");
        let expected = rank(scan_matches(&rows, query), 12);
        let scan = start.elapsed();
        let start = Instant::now();
        assert_eq!(index.matches(&rows, query), expected);
        println!(
            "shared_prefix prepared_scan={scan:?} indexed={:?}",
            start.elapsed()
        );
    }
}
