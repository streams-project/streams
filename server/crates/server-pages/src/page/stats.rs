//! Small pure helpers over rows and titles: leading genre, era, ordering by genre, stable noise per session.
use super::*;

/// Prior weight per row type, mirroring the page policy type mix in
/// (vibe and theme rows dominate).
pub(crate) fn kind_weight(kind: &str) -> f32 {
    match kind {
        "vibe" => 1.0,
        "theme" => 0.85,
        "combo" => 0.7,
        "country" => 0.5,
        "setting" => 0.4,
        "animal" | "job" | "hobby" | "place" | "learning" => 0.6,
        "variant" => 0.5,
        "decade" | "character" | "audience" => 0.35,
        "animation" | "style" | "editorial" => 0.3,
        "identity" => 0.2,
        _ => 0.3,
    }
}

/// Stable value in (0, 1) per (session, entry): exploration without flicker.
pub fn entry_noise(session: &str, idx: usize) -> f32 {
    use std::hash::{Hash, Hasher};
    let mut h = rustc_hash::FxHasher::default();
    session.hash(&mut h);
    idx.hash(&mut h);
    // the fixed hash keeps a session's page the same across builds; a final mix spreads its bits
    let mixed = h.finish().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((mixed >> 40) as f32) / ((1u64 << 24) as f32)
}

/// The genre most of a row's titles carry (at least 40 percent of them), empty when no genre leads.
fn dominant_genre<'c>(catalog: &'c CatalogMap, row: &Row) -> &'c str {
    let titles = row.items.iter().filter_map(|item| catalog.get(&item.id));
    let genres = titles.flat_map(|title| title.genres.iter().take(3).map(Word::as_str));
    leading(genres, row.items.len())
}

/// The word said most, the first by name of two said as often, or none said for two in five of
/// this many.
fn leading<'w>(words: impl Iterator<Item = &'w str>, many: usize) -> &'w str {
    // Few genres, and nearly always one copy of each name: comparing addresses finds it.
    let mut counts: Vec<(&str, usize)> = Vec::with_capacity(24);
    for word in words {
        let same = counts.iter().position(|(one, _)| std::ptr::eq(*one, word));
        match same.or_else(|| counts.iter().position(|(one, _)| *one == word)) {
            Some(at) => counts[at].1 += 1,
            None => counts.push((word, 1)),
        }
    }
    counts
        .into_iter()
        .filter(|(_, n)| *n * 5 >= many * 2)
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(g, _)| g)
        .unwrap_or_default()
}

/// Reorders rows (looking ahead at most eight rows) so that a row's leading genre differs from that of the three rows before it whenever the following rows allow; the order is otherwise kept.
pub(crate) fn spread_by_genre(catalog: &CatalogMap, rows: Vec<Row>) -> Vec<Row> {
    let dom: Vec<&str> = rows.iter().map(|r| dominant_genre(catalog, r)).collect();
    let mut slots: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    let mut left: Vec<usize> = (0..slots.len()).collect();
    let mut out: Vec<Row> = Vec::with_capacity(left.len());
    let mut recent: Vec<usize> = Vec::new();
    while !left.is_empty() {
        let pos = left
            .iter()
            .take(8)
            .position(|&i| {
                dom[i].is_empty() || !recent.iter().rev().take(3).any(|&r| dom[r] == dom[i])
            })
            .unwrap_or(0);
        let i = left.remove(pos);
        recent.push(i);
        out.extend(slots[i].take());
    }
    out
}

/// Second most common genre, if any.
pub(crate) fn second_genre<'a>(
    genres_iter: impl Iterator<Item = &'a [Word]>,
    first: &str,
) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::default();
    for genres in genres_iter {
        for g in genres {
            if g != first && !g.contains(first) && !first.contains(g.as_str()) {
                *counts.entry(g.as_str()).or_insert(0) += 1;
            }
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(g, _)| g.to_string())
}

/// Decade label ("90s", "2010s") when at least half of the items share a decade.
pub(crate) fn dominant_era<'a>(items: impl Iterator<Item = &'a CatalogItem>) -> Option<String> {
    let mut counts: HashMap<i32, usize> = HashMap::default();
    let mut total = 0usize;
    for it in items {
        if let Some(y) = it.release_year {
            *counts.entry(y / 10 * 10).or_insert(0) += 1;
            total += 1;
        }
    }
    let (decade, n) = counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))?;
    if total == 0 || n * 10 < total * 7 {
        return None;
    }
    Some(if decade >= 2000 {
        format!("{decade}s")
    } else {
        format!("{}s", decade % 100)
    })
}

/// Dominant genre from an iterator of genre slices (majority vote).
pub(crate) fn majority_genre<'a>(genres_iter: impl Iterator<Item = &'a [Word]>) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::default();
    for genres in genres_iter {
        for genre in genres {
            *counts.entry(genre.as_str()).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map_or("Drama", |(g, _)| g)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::leading;

    #[test]
    fn the_genre_most_titles_have_leads_and_only_from_two_in_five() {
        // The same word at another address is the same word.
        let drama = String::from("Drama");
        let words = ["Drama", "Comedy", "War", drama.as_str(), "Comedy"];
        assert_eq!(leading(words.into_iter(), 5), "Comedy", "the first by name");
        let more = words.into_iter().chain([drama.as_str()]);
        assert_eq!(leading(more.clone(), 7), "Drama");
        assert_eq!(leading(more, 8), "", "three of eight is too few");
        assert_eq!(leading([].into_iter(), 0), "");
    }
}
