//! Names kept close together. A set holds hundreds of thousands of them, and a piece of memory for
//! each costs more than the names do.

use std::hash::Hash;
use std::ops::Range;

use crate::det::HashMap;

/// A place in one of the blocks. They hold far less than four thousand million of anything.
#[expect(clippy::cast_possible_truncation, reason = "no block grows that far")]
const fn small(at: usize) -> u32 {
    at as u32
}

#[derive(Debug, Clone, Copy)]
struct Name {
    key: u32,
    weight: f32,
    /// Where the space before it stands. The space after it is the one before the next.
    from: u32,
}

/// Names one after another with one space between them, each a row of a title.
#[derive(Debug)]
pub struct Names {
    text: String,
    rows: Vec<Name>,
}

impl Default for Names {
    fn default() -> Self {
        Self {
            text: " ".to_owned(),
            rows: Vec::new(),
        }
    }
}

impl Names {
    /// Add a name of a title.
    pub fn push(&mut self, key: u32, weight: f32, name: &str) {
        self.rows.push(Name {
            key,
            weight,
            from: small(self.text.len() - 1),
        });
        self.text.push_str(name);
        self.text.push(' ');
    }

    /// Give back the room that adding left over.
    pub fn settle(&mut self) {
        self.text.shrink_to_fit();
        self.rows.shrink_to_fit();
    }

    /// How many names there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The title a name is of.
    #[must_use]
    pub fn key(&self, row: usize) -> u32 {
        self.rows[row].key
    }

    /// What its title weighs.
    #[must_use]
    pub fn weight(&self, row: usize) -> f32 {
        self.rows[row].weight
    }

    /// The name with a space at each end.
    #[must_use]
    pub fn spaced(&self, row: usize) -> &str {
        let end = self
            .rows
            .get(row + 1)
            .map_or(self.text.len(), |next| next.from as usize + 1);
        &self.text[self.rows[row].from as usize..end]
    }

    /// The name alone.
    #[must_use]
    pub fn plain(&self, row: usize) -> &str {
        let spaced = self.spaced(row);
        &spaced[1..spaced.len() - 1]
    }

    /// The rows each word stands in, once each and in order.
    #[must_use]
    pub fn words(&self) -> Lists<u32> {
        Lists::of((0..self.len()).flat_map(|row| {
            self.plain(row)
                .split(' ')
                .filter(|word| !word.is_empty())
                .map(move |word| (word, small(row)))
        }))
    }
}

/// Words in order, each with a list.
#[derive(Debug)]
pub struct Lists<T> {
    text: Box<str>,
    /// Where each word and its list begin, and the end of both.
    begins: Box<[(u32, u32)]>,
    items: Box<[T]>,
}

impl<T> Default for Lists<T> {
    fn default() -> Self {
        Self {
            text: Box::default(),
            begins: Box::default(),
            items: Box::default(),
        }
    }
}

impl<T: Copy + Default + PartialEq> Lists<T> {
    /// Gather what is said of each word, in the order it is said. The same said twice running of
    /// one word stands once.
    pub fn of<K: AsRef<str> + Eq + Hash>(said: impl IntoIterator<Item = (K, T)>) -> Self {
        let mut found: HashMap<K, u32> = HashMap::default();
        // How long each list is, then where its next item goes.
        let mut places: Vec<u32> = Vec::new();
        let mut last: Vec<T> = Vec::new();
        let mut stands: Vec<(u32, T)> = Vec::new();
        for (word, item) in said {
            let next = small(places.len());
            let at = *found.entry(word).or_insert(next);
            if at == next {
                places.push(0);
                last.push(item);
            } else if last[at as usize] == item {
                continue;
            }
            last[at as usize] = item;
            places[at as usize] += 1;
            stands.push((at, item));
        }
        drop(last);
        let mut words: Vec<(K, u32)> = found.into_iter().collect();
        words.sort_unstable_by(|a, b| a.0.as_ref().cmp(b.0.as_ref()));
        let mut text = String::with_capacity(words.iter().map(|word| word.0.as_ref().len()).sum());
        let mut begins = Vec::with_capacity(words.len() + 1);
        let mut next = 0;
        for (word, at) in words {
            begins.push((small(text.len()), next));
            text.push_str(word.as_ref());
            next += std::mem::replace(&mut places[at as usize], next);
        }
        begins.push((small(text.len()), next));
        let mut items = vec![T::default(); stands.len()];
        for (at, item) in stands {
            let place = &mut places[at as usize];
            items[*place as usize] = item;
            *place += 1;
        }
        Self {
            text: text.into(),
            begins: begins.into(),
            items: items.into(),
        }
    }
}

impl<T> Lists<T> {
    /// How many words there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.begins.len().saturating_sub(1)
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A word by its place.
    #[must_use]
    pub fn word(&self, at: usize) -> &str {
        &self.text[self.begins[at].0 as usize..self.begins[at + 1].0 as usize]
    }

    /// The first word from `from` on that does not hold.
    fn first_not(&self, from: usize, holds: impl Fn(&str) -> bool) -> usize {
        let (mut low, mut high) = (from, self.len());
        while low < high {
            let middle = usize::midpoint(low, high);
            if holds(self.word(middle)) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The words that begin so.
    #[must_use]
    pub fn beginning(&self, start: &str) -> Range<usize> {
        let first = self.first_not(0, |word| word < start);
        first..self.first_not(first, |word| word.starts_with(start))
    }

    /// The place of a whole word.
    #[must_use]
    pub fn find(&self, word: &str) -> Option<usize> {
        let at = self.first_not(0, |other| other < word);
        (at < self.len() && self.word(at) == word).then_some(at)
    }

    fn span(&self, words: Range<usize>) -> Range<usize> {
        if words.is_empty() {
            return 0..0;
        }
        self.begins[words.start].1 as usize..self.begins[words.end].1 as usize
    }

    /// The lists of neighbouring words, one after another.
    #[must_use]
    pub fn lists(&self, words: Range<usize>) -> &[T] {
        &self.items[self.span(words)]
    }

    /// The list of the word at a place.
    #[must_use]
    pub fn list(&self, at: usize) -> &[T] {
        self.lists(at..at + 1)
    }

    /// Put every list in an order of its own.
    pub fn sort_each(&mut self, order: impl Fn(&T, &T) -> std::cmp::Ordering) {
        for at in 0..self.len() {
            let span = self.span(at..at + 1);
            self.items[span].sort_by(&order);
        }
    }

    /// How much memory it holds.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.text.len() + size_of_val(&*self.begins) + size_of_val(&*self.items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(said: &[(u32, f32, &str)]) -> Names {
        let mut names = Names::default();
        for &(key, weight, name) in said {
            names.push(key, weight, name);
        }
        names.settle();
        names
    }

    #[test]
    fn names_share_the_space_between_them() {
        let names = names(&[(7, 1.0, "the road"), (8, 2.0, ""), (9, 3.0, "東京 road")]);
        assert_eq!(names.len(), 3);
        assert_eq!(
            [0, 1, 2].map(|row| names.spaced(row)),
            [" the road ", "  ", " 東京 road "]
        );
        assert_eq!(
            [0, 1, 2].map(|row| names.plain(row)),
            ["the road", "", "東京 road"]
        );
        assert_eq!((names.key(2), names.weight(2)), (9, 3.0));
    }

    #[test]
    fn a_word_knows_its_rows_once_each() {
        let words = names(&[
            (1, 0.0, "road to the road"),
            (2, 0.0, "the roads"),
            (3, 0.0, ""),
            (4, 0.0, "road"),
        ])
        .words();
        let rows = |word: &str| words.find(word).map(|at| words.list(at));
        assert_eq!(words.len(), 4);
        assert_eq!(rows("road"), Some([0, 3].as_slice()));
        assert_eq!(rows("the"), Some([0, 1].as_slice()));
        assert_eq!(rows("roa"), None);
        assert_eq!(rows("zoo"), None);
        assert_eq!(words.lists(words.beginning("roa")), [0, 3, 1]);
        assert!(words.lists(words.beginning("x")).is_empty());
        for none in [Names::default().words(), Lists::default()] {
            assert!(none.is_empty());
            assert_eq!(none.find("road"), None);
            assert!(none.beginning("").is_empty());
        }
    }

    #[test]
    fn each_list_takes_its_own_order() {
        let mut lists = Lists::of([("b", 1), ("a", 5), ("b", 3), ("b", 3), ("a", 9)]);
        assert_eq!(
            (lists.list(0), lists.list(1)),
            ([5, 9].as_slice(), [1, 3].as_slice())
        );
        lists.sort_each(|a, b| b.cmp(a));
        assert_eq!(
            (lists.list(0), lists.list(1)),
            ([9, 5].as_slice(), [3, 1].as_slice())
        );
    }
}
