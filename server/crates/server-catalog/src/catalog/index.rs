//! The loaded catalog: titles by key, plus the lists a page reads (chart keys, attribute keys, topics).
use std::collections::BTreeMap;

use super::*;

/// Titles sharing a genre sequence have the same affinity for every viewer.
pub struct TasteSuggestionGroup {
    pub genres: Vec<String>,
    /// Item key and the score before viewer affinity or exploration, descending.
    pub candidates: Vec<(u32, f32)>,
}

/// The titles of the catalog by key, plus the keys of the titles that can be on a Top 10 chart (`quality::chart_ok`), most popular first (made once at load,
/// after the popularity overlay, so a chart reads its first ten matching titles instead of scanning the catalog).
pub struct Catalog {
    items: HashMap<u32, CatalogItem>,
    pub chart_keys: Vec<u32>,
    /// Suggestion candidates of this release year, in descending popularity.
    pub recent_suggestions: HashMap<i32, Vec<u32>>,
    /// Acclaimed suggestion candidates with their immutable score, best first.
    pub acclaimed_suggestions: Vec<(u32, f32)>,
    pub taste_suggestions: Vec<TasteSuggestionGroup>,
    /// Per attribute row kind (`attributes::SPECS`) the quality titles that have the attribute, best quality first
    pub attr_keys: HashMap<&'static str, Vec<u32>>,
    /// Quality titles that few have found yet (`quality::is_gem`), best quality first
    pub gem_keys: Vec<u32>,
    /// Per topic slug the titles the judge accepted, best quality first
    pub topic_keys: HashMap<String, Vec<u32>>,
    /// True when judged page memberships were loaded
    pub judged: bool,
}

impl Catalog {
    pub fn new(items: HashMap<u32, CatalogItem>) -> Self {
        let mut chart: Vec<&CatalogItem> = items
            .values()
            .filter(|i| crate::quality::chart_ok(i))
            .collect();
        chart.sort_unstable_by(|a, b| {
            b.popularity
                .total_cmp(&a.popularity)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut recent_suggestions = HashMap::<i32, Vec<u32>>::default();
        let mut acclaimed_suggestions = Vec::new();
        let mut by_genres = BTreeMap::<&[String], Vec<(u32, f32)>>::new();
        for item in chart.iter().copied().filter(|item| item.popularity >= 6.0) {
            if let Some(year) = item.release_year {
                recent_suggestions.entry(year).or_default().push(item.id);
            }
            let base = (1.0 + item.popularity).ln() + 0.25 * item.vote_average;
            by_genres
                .entry(&item.genres)
                .or_default()
                .push((item.id, base));
            if item.vote_average >= 7.6 && item.vote_count >= 500 {
                let base = item.vote_average + 0.3 * (item.vote_count as f32).ln();
                acclaimed_suggestions.push((item.id, base));
            }
        }
        acclaimed_suggestions.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let taste_suggestions = by_genres
            .into_iter()
            .map(|(genres, mut candidates)| {
                candidates.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                TasteSuggestionGroup {
                    genres: genres.to_vec(),
                    candidates,
                }
            })
            .collect();
        let chart_keys = chart.into_iter().map(|i| i.id).collect();
        let mut attr_keys: HashMap<&'static str, Vec<u32>> = HashMap::default();
        for spec in crate::attributes::SPECS {
            let mut v: Vec<&CatalogItem> = items
                .values()
                .filter(|i| crate::quality::passes_member_quality(i) && (spec.test)(i))
                .collect();
            crate::quality::sort_by_quality(&mut v);
            attr_keys.insert(spec.id, v.into_iter().map(|i| i.id).collect());
        }
        let mut gems: Vec<&CatalogItem> = items
            .values()
            .filter(|i| crate::quality::passes_member_quality(i) && crate::quality::is_gem(i))
            .collect();
        crate::quality::sort_by_quality(&mut gems);
        let gem_keys = gems.into_iter().map(|i| i.id).collect();
        let mut by_topic: HashMap<String, Vec<&CatalogItem>> = HashMap::default();
        for i in items.values() {
            for k in &i.keywords {
                if let Some(slug) = k.strip_prefix("topic:") {
                    by_topic.entry(slug.to_string()).or_default().push(i);
                }
            }
        }
        let topic_keys = by_topic
            .into_iter()
            .map(|(slug, mut v)| {
                crate::quality::sort_by_quality(&mut v);
                (slug, v.into_iter().map(|i| i.id).collect())
            })
            .collect();
        Self {
            items,
            chart_keys,
            recent_suggestions,
            acclaimed_suggestions,
            taste_suggestions,
            attr_keys,
            gem_keys,
            topic_keys,
            judged: false,
        }
    }
}

impl std::ops::Deref for Catalog {
    type Target = HashMap<u32, CatalogItem>;
    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

pub type CatalogMap = Catalog;

pub type SharedCatalog = Arc<ArcSwap<CatalogMap>>;
