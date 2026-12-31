//! Titles by key, side by side in one block of memory. A table of whole titles keeps room for as
//! many again as it holds, and a title is large.
use super::*;

/// Titles in the order of their keys, once settled.
#[derive(Clone, Debug, Default)]
pub struct Items {
    list: Vec<CatalogItem>,
    at: HashMap<u32, u32>,
}

impl Items {
    #[must_use]
    pub fn with_capacity(titles: usize) -> Self {
        Self {
            list: Vec::with_capacity(titles),
            at: crate::det::map_with_capacity(titles),
        }
    }

    /// Put a title in, in the place of one with the same key.
    ///
    /// # Panics
    /// Past four billion titles, which is more than there are keys.
    pub fn insert(&mut self, item: CatalogItem) {
        if let Some(held) = self.get_mut(&item.id) {
            *held = item;
            return;
        }
        let at = u32::try_from(self.list.len()).expect("a key is 32 bits wide");
        self.at.insert(item.id, at);
        self.list.push(item);
    }

    pub fn remove(&mut self, key: &u32) -> Option<CatalogItem> {
        let at = self.at.remove(key)?;
        let item = self.list.swap_remove(at as usize);
        if let Some(moved) = self.list.get(at as usize) {
            self.at.insert(moved.id, at);
        }
        Some(item)
    }

    /// Order the titles by key and give back the room nothing uses.
    pub fn settle(&mut self) {
        self.list.sort_unstable_by_key(|item| item.id);
        self.list.shrink_to_fit();
        self.at = (0..)
            .zip(&self.list)
            .map(|(at, item)| (item.id, at))
            .collect();
    }

    #[must_use]
    pub fn get(&self, key: &u32) -> Option<&CatalogItem> {
        self.list.get(*self.at.get(key)? as usize)
    }

    pub fn get_mut(&mut self, key: &u32) -> Option<&mut CatalogItem> {
        self.list.get_mut(*self.at.get(key)? as usize)
    }

    #[must_use]
    pub fn contains_key(&self, key: &u32) -> bool {
        self.at.contains_key(key)
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = &u32> {
        self.list.iter().map(|item| &item.id)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&u32, &CatalogItem)> {
        self.list.iter().map(|item| (&item.id, item))
    }

    pub fn values(&self) -> std::slice::Iter<'_, CatalogItem> {
        self.list.iter()
    }

    pub fn values_mut(&mut self) -> std::slice::IterMut<'_, CatalogItem> {
        self.list.iter_mut()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

impl FromIterator<CatalogItem> for Items {
    fn from_iter<I: IntoIterator<Item = CatalogItem>>(items: I) -> Self {
        let mut held = Self::default();
        items.into_iter().for_each(|item| held.insert(item));
        held
    }
}

impl std::ops::Index<&u32> for Items {
    type Output = CatalogItem;
    /// # Panics
    /// For a key that is not held, as every map does.
    fn index(&self, key: &u32) -> &CatalogItem {
        self.get(key).expect("no title has this key")
    }
}
