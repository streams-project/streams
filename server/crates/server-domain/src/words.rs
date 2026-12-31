//! Words that many titles share. A catalogue says "movie", "en" and "Drama" hundreds of thousands
//! of times, so a title holds a pointer to the one copy of each and not a copy of its own.

use std::borrow::Borrow;
use std::collections::HashSet;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

/// A word, or a short phrase. Cloning it copies a pointer.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word(Arc<str>);

impl Word {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether these words have this one among them.
    #[must_use]
    pub fn is_one_of(&self, words: &[String]) -> bool {
        words.iter().any(|one| *one == *self.0)
    }
}

impl Default for Word {
    fn default() -> Self {
        Self(Arc::from(""))
    }
}

impl Deref for Word {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Word {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Word {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Word {
    fn from(text: &str) -> Self {
        Self(Arc::from(text))
    }
}

impl From<String> for Word {
    fn from(text: String) -> Self {
        Self(Arc::from(text))
    }
}

impl PartialEq<str> for Word {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}

impl PartialEq<&str> for Word {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}

impl PartialEq<String> for Word {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<Word> for String {
    fn eq(&self, other: &Word) -> bool {
        **self == *other.0
    }
}

impl PartialEq<Word> for str {
    fn eq(&self, other: &Word) -> bool {
        *self == *other.0
    }
}

/// A list of words. Titles with the same list share one.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Words(Arc<[Word]>);

impl Words {
    /// Whether this word is in the list.
    #[must_use]
    pub fn holds(&self, word: &str) -> bool {
        self.0.iter().any(|one| one == word)
    }

    /// Put a word at the end. This makes the list anew, so it is for a catalogue being loaded.
    pub fn push(&mut self, word: Word) {
        self.0 = self.0.iter().cloned().chain([word]).collect();
    }

    /// The words as text of their own, for an answer.
    #[must_use]
    pub fn to_strings(&self) -> Vec<String> {
        self.0.iter().map(ToString::to_string).collect()
    }
}

impl Deref for Words {
    type Target = [Word];
    fn deref(&self) -> &[Word] {
        &self.0
    }
}

impl fmt::Debug for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.iter()).finish()
    }
}

impl<'a> IntoIterator for &'a Words {
    type Item = &'a Word;
    type IntoIter = std::slice::Iter<'a, Word>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T: Into<Word>> FromIterator<T> for Words {
    fn from_iter<I: IntoIterator<Item = T>>(words: I) -> Self {
        Self(words.into_iter().map(Into::into).collect())
    }
}

impl<T: Into<Word>> From<Vec<T>> for Words {
    fn from(words: Vec<T>) -> Self {
        words.into_iter().collect()
    }
}

impl<T: Into<Word>, const N: usize> From<[T; N]> for Words {
    fn from(words: [T; N]) -> Self {
        words.into_iter().collect()
    }
}

/// What has been said so far while a catalogue is read, so nothing is held twice.
#[derive(Debug, Default)]
pub struct Said {
    words: HashSet<Word>,
    lists: HashSet<Words>,
}

impl Said {
    /// The one copy of this word.
    pub fn word(&mut self, text: &str) -> Word {
        if let Some(word) = self.words.get(text) {
            return word.clone();
        }
        let word = Word::from(text);
        self.words.insert(word.clone());
        word
    }

    /// The one copy of this list, of the one copy of each of its words.
    pub fn list<S: AsRef<str>>(&mut self, words: impl IntoIterator<Item = S>) -> Words {
        let list: Words = words
            .into_iter()
            .map(|word| self.word(word.as_ref()))
            .collect();
        self.again(list)
    }

    /// The copy already held of a list and of its words, or this one from now on.
    pub fn again(&mut self, list: Words) -> Words {
        if let Some(held) = self.lists.get(&*list) {
            return held.clone();
        }
        self.lists.insert(list.clone());
        list
    }
}

impl Borrow<[Word]> for Words {
    fn borrow(&self) -> &[Word] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_word_and_the_same_list_are_held_once() {
        let mut said = Said::default();
        let (one, two) = (said.word("Drama"), said.word("Drama"));
        assert!(Arc::ptr_eq(&one.0, &two.0));
        let (first, second) = (said.list(["Drama", "War"]), said.list(["Drama", "War"]));
        assert!(Arc::ptr_eq(&first.0, &second.0));
        assert!(Arc::ptr_eq(&first[0].0, &one.0));
        assert_ne!(said.list(["War", "Drama"]), first);
    }

    #[test]
    fn a_list_reads_like_the_words_it_was_made_of() {
        let mut list = Words::from(vec!["a", "b"]);
        let before = list.clone();
        list.push("c".into());
        assert_eq!(list.to_strings(), ["a", "b", "c"]);
        assert_eq!(before.len(), 2);
        assert!(list.holds("c") && !before.holds("c"));
        let owned = String::from("a");
        assert!(list[0] == "a" && list[0] == owned);
    }
}
