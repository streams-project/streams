//! What lies near a title or near a person's taste, kept for as long as the set is in service. The
//! titles near a title are the same for everyone who watched it, and those near a taste are the
//! same on every page of the person whose taste it is, so each is searched for once.

use std::sync::{Arc, OnceLock};

use moka::sync::Cache;
use server_domain::catalog::CatalogItem;

use crate::dataset::DataSet;

/// Memory for kept lists: about 20 KB for each person who is browsing.
const KEPT_BYTES: u64 = 24 * 1024 * 1024;
/// What an entry costs beside its list.
const ENTRY_BYTES: usize = 240;

/// The point a list is about.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Centre {
    /// One title, as its own vector is.
    Title(u32),
    /// The mean of some titles, each with the bits of its weight.
    Titles(Box<[(u32, u32)]>),
}

impl Centre {
    /// The mean of these titles by weight.
    #[must_use]
    pub fn of(parts: &[(u32, f32)]) -> Self {
        let parts = parts.iter();
        Self::Titles(
            parts
                .map(|(key, weight)| (*key, weight.to_bits()))
                .collect(),
        )
    }
}

/// A title near a point.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// Its row in the vectors.
    pub row: u32,
    /// How near its vector is, right to within the doubt of the vector that was asked for (see
    /// [`crate::vectors::Asked`]). Not a number for a title whose vector is a placeholder.
    pub likeness: f32,
}

/// A rule that picks titles. Lists are kept by its name, so no two rules share one.
#[derive(Clone, Copy, Debug)]
pub struct Pick {
    pub name: &'static str,
    pub test: fn(&CatalogItem) -> bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    centre: Centre,
    depth: usize,
    /// The rule whose titles alone the list holds.
    picked: Option<&'static str>,
}

/// One set's kept lists.
pub(crate) struct Nearby {
    lists: Cache<Key, Arc<[Near]>>,
    quality: OnceLock<Box<[f32]>>,
}

impl Default for Nearby {
    fn default() -> Self {
        Self {
            lists: Cache::builder()
                .max_capacity(KEPT_BYTES)
                .weigher(|key: &Key, list: &Arc<[Near]>| {
                    let parts = match &key.centre {
                        Centre::Title(_) => 0,
                        Centre::Titles(parts) => size_of_val(&**parts),
                    };
                    let bytes = ENTRY_BYTES + parts + size_of_val(&**list);
                    u32::try_from(bytes).unwrap_or(u32::MAX)
                })
                .build(),
            quality: OnceLock::new(),
        }
    }
}

impl DataSet {
    /// The `depth` titles nearest to `vector`, which is the vector of `centre`, in no order that
    /// means anything. With `pick`, only those it picks.
    pub fn near(
        &self,
        centre: Centre,
        vector: &[f32],
        depth: usize,
        pick: Option<Pick>,
    ) -> Arc<[Near]> {
        let key = Key {
            centre,
            depth,
            picked: pick.map(|pick| pick.name),
        };
        self.nearby.lists.get_with(key, || {
            let rows = self.rows_near(vector, &[depth]);
            self.near_of(&rows, pick)
        })
    }

    /// Have both lists of one centre ready by a single search: the `depth` nearest, and those of
    /// the `deep` nearest that `pick` picks.
    pub fn near_both(
        &self,
        centre: &Centre,
        vector: &[f32],
        depth: usize,
        (deep, pick): (usize, Pick),
    ) {
        let key = |depth, picked| Key {
            centre: centre.clone(),
            depth,
            picked,
        };
        let (all, picked) = (key(depth, None), key(deep, Some(pick.name)));
        let lists = &self.nearby.lists;
        if lists.contains_key(&all) && lists.contains_key(&picked) {
            return;
        }
        let rows = self.rows_near(vector, &[depth, deep]);
        lists.insert(all, self.near_of(&rows[..depth.min(rows.len())], None));
        lists.insert(picked, self.near_of(&rows, Some(pick)));
    }

    /// The rows nearest to `vector`: the first so many are the nearest so many, for each of
    /// `depths`.
    fn rows_near(&self, vector: &[f32], depths: &[usize]) -> Vec<Near> {
        if let Some(found) = self.scanned(vector, depths) {
            let near = found.into_iter();
            return near.map(|(row, likeness)| Near { row, likeness }).collect();
        }
        let deepest = depths.last().copied().unwrap_or(0);
        self.by_index(vector, deepest)
            .into_iter()
            .filter_map(|(key, _)| {
                let row = self.vectors.index_of(key)?;
                let likeness = if self.vectors.is_zero_row(row) {
                    f32::NAN
                } else {
                    self.vectors.likeness(vector, row)
                };
                let row = u32::try_from(row).ok()?;
                Some(Near { row, likeness })
            })
            .collect()
    }

    fn near_of(&self, rows: &[Near], pick: Option<Pick>) -> Arc<[Near]> {
        let kept = rows.iter().filter(|one| {
            let item = self.catalog.get(&self.vectors.ids[one.row as usize]);
            item.is_some_and(|item| pick.is_none_or(|pick| (pick.test)(item)))
        });
        kept.copied().collect()
    }

    /// The quality of every title that has a vector, by its row. 0 for a row whose title the set
    /// does not hold.
    #[must_use]
    pub fn quality_by_row(&self) -> &[f32] {
        self.nearby.quality.get_or_init(|| {
            let rows = self.vectors.ids.iter();
            rows.map(|key| {
                let item = self.catalog.get(key);
                item.map_or(0.0, |item| self.catalog.quality(item))
            })
            .collect()
        })
    }
}
