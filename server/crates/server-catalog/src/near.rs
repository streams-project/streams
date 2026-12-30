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
    /// How near its vector is. Not a number for a title whose vector is a placeholder.
    pub likeness: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    centre: Centre,
    depth: usize,
    /// The list holds only the titles a rule picked. One rule is used by all who ask for that.
    picked: bool,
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
        pick: Option<fn(&CatalogItem) -> bool>,
    ) -> Arc<[Near]> {
        let key = Key {
            centre,
            depth,
            picked: pick.is_some(),
        };
        self.nearby.lists.get_with(key, || {
            let found = self.nearest(vector, depth).into_iter();
            found
                .filter(|(key, _)| {
                    let item = self.catalog.get(key);
                    item.is_some_and(|item| pick.is_none_or(|pick| pick(item)))
                })
                .filter_map(|(key, _)| self.near_row(vector, self.vectors.index_of(key)?))
                .collect()
        })
    }

    /// How near one row of the vectors is.
    #[must_use]
    pub fn near_row(&self, vector: &[f32], row: usize) -> Option<Near> {
        let likeness = if self.vectors.is_zero_row(row) {
            f32::NAN
        } else {
            self.vectors.likeness(vector, row)
        };
        let row = u32::try_from(row).ok()?;
        Some(Near { row, likeness })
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
