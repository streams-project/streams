//! The loaded catalog: titles by key, plus the lists a page reads (chart keys, attribute keys, topics).
use std::collections::BTreeMap;

use super::*;

/// Titles sharing a genre sequence have the same affinity for every viewer.
pub struct TasteSuggestionGroup {
    pub genres: Vec<String>,
    /// Item key and the score before viewer affinity or exploration, descending.
    pub candidates: Vec<(u32, f32)>,
}

/// Keyword of a title that ran on a channel the set names as a children's channel. The age rule
/// reads the same word; a test of the pages holds the two together.
pub const CHILDRENS_CHANNEL: &str = "channel:children";

/// What the data builder decided about titles, beside the titles themselves.
#[derive(Default)]
pub struct Shelves {
    /// Titles found by name and shown in no row: nobody vouches for them yet, or they are not out.
    pub aside: HashMap<u32, CatalogItem>,
    /// Those of `aside` that somebody vouches for and that were not out when the set was built.
    pub soon: crate::det::HashSet<u32>,
    /// How strongly each title is vouched for, 0 to 1. Empty for a set that was not judged.
    pub proof: HashMap<u32, f32>,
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
    /// Titles that share their kind and name with another, each under the first key of its name.
    namesakes: HashMap<u32, u32>,
    shelves: Shelves,
}

/// The titles whose kind and name, as `people::normalise` reads it, are also another title's.
fn namesakes<'a>(titles: impl Iterator<Item = &'a CatalogItem>) -> HashMap<u32, u32> {
    let mut by_name = HashMap::<(bool, String), Vec<u32>>::default();
    for item in titles {
        let name = crate::people::normalise(&item.title);
        let named = by_name.entry((item.media_type == "tv", name)).or_default();
        named.push(item.id);
    }
    let shared = by_name.into_values().filter(|keys| keys.len() > 1);
    shared
        .flat_map(|keys| {
            let first = keys.iter().copied().min().unwrap_or_default();
            keys.into_iter().map(move |key| (key, first))
        })
        .collect()
}

impl Catalog {
    pub fn new(items: HashMap<u32, CatalogItem>) -> Self {
        Self::with_shelves(items, Shelves::default())
    }

    /// `items` are the titles a row may show. A set that was not judged has empty shelves.
    pub fn with_shelves(items: HashMap<u32, CatalogItem>, shelves: Shelves) -> Self {
        let vouched = !shelves.proof.is_empty();
        let member = |i: &CatalogItem| {
            if vouched {
                crate::quality::vouched_member(i, false)
            } else {
                crate::quality::passes_member_quality(i)
            }
        };
        let quality = |i: &CatalogItem| quality_of(&shelves, i);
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
                .filter(|i| member(i) && (spec.test)(i))
                .collect();
            crate::quality::sort_by(&mut v, quality);
            attr_keys.insert(spec.id, v.into_iter().map(|i| i.id).collect());
        }
        let mut gems: Vec<&CatalogItem> = items
            .values()
            .filter(|i| member(i) && crate::quality::is_gem(i))
            .collect();
        crate::quality::sort_by(&mut gems, quality);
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
                crate::quality::sort_by(&mut v, quality);
                (slug, v.into_iter().map(|i| i.id).collect())
            })
            .collect();
        let namesakes = namesakes(items.values().chain(shelves.aside.values()));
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
            namesakes,
            shelves,
        }
    }

    /// Marks every title of a children's channel, so the age rule can read it from the title.
    pub fn mark_childrens_channels(&mut self, channels: &server_domain::catalog::KidsChannels) {
        for item in self
            .items
            .values_mut()
            .chain(self.shelves.aside.values_mut())
        {
            if item.networks.iter().any(|name| channels.holds(name)) {
                item.keywords.push(CHILDRENS_CHANNEL.to_owned());
            }
        }
    }

    /// A title by key, whether a row may show it or only a search finds it. Everything that walks
    /// the catalogue (`values`, `len`) sees the titles of rows alone.
    #[must_use]
    pub fn get(&self, key: &u32) -> Option<&CatalogItem> {
        self.items.get(key).or_else(|| self.shelves.aside.get(key))
    }

    /// One key for every title of this title's kind and name: a remake, or the same film released
    /// again. A title with a name of its own answers with its own key.
    #[must_use]
    pub fn namesake(&self, key: u32) -> u32 {
        self.namesakes.get(&key).copied().unwrap_or(key)
    }

    /// Whether the set holds this title at all.
    #[must_use]
    pub fn contains_key(&self, key: &u32) -> bool {
        self.get(key).is_some()
    }

    /// Every title a search may find.
    pub fn findable(&self) -> impl Iterator<Item = &CatalogItem> {
        self.items.values().chain(self.shelves.aside.values())
    }

    /// Whether a row may show this title.
    #[must_use]
    pub fn on_shelf(&self, key: u32) -> bool {
        self.items.contains_key(&key)
    }

    /// Whether a list of new and coming titles may show this one: a title of the rows, or one that
    /// was not out when the set was built and somebody vouches for.
    #[must_use]
    pub fn new_or_coming(&self, key: u32) -> bool {
        self.on_shelf(key) || self.shelves.soon.contains(&key)
    }

    /// Whether the set says who vouches for its titles. An older set does not.
    #[must_use]
    pub fn is_vouched(&self) -> bool {
        !self.shelves.proof.is_empty()
    }

    /// How strongly a title is vouched for, 0 to 1. 0 when the set does not say.
    #[must_use]
    pub fn proof(&self, key: u32) -> f32 {
        self.shelves.proof.get(&key).copied().unwrap_or(0.0)
    }

    /// The gate of a row. `niche` is for pages whose members were chosen one by one.
    #[must_use]
    pub fn row_member(&self, item: &CatalogItem, niche: bool) -> bool {
        if self.is_vouched() {
            crate::quality::vouched_member(item, niche)
        } else {
            crate::quality::passes_member_quality(item)
        }
    }

    /// What rows are ordered by, higher first.
    #[must_use]
    pub fn quality(&self, item: &CatalogItem) -> f32 {
        quality_of(&self.shelves, item)
    }

    /// Sort titles best first, ties by id.
    pub fn sort_by_quality(&self, items: &mut Vec<&CatalogItem>) {
        crate::quality::sort_by(items, |item| self.quality(item));
    }
}

fn quality_of(shelves: &Shelves, item: &CatalogItem) -> f32 {
    if shelves.proof.is_empty() {
        return crate::quality::item_quality(item);
    }
    let proof = shelves.proof.get(&item.id).copied().unwrap_or(0.0);
    crate::quality::vouched_quality(item, proof)
}

impl std::ops::Deref for Catalog {
    type Target = HashMap<u32, CatalogItem>;
    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

pub type CatalogMap = Catalog;

pub type SharedCatalog = Arc<ArcSwap<CatalogMap>>;
