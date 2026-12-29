//! How the server keeps the look of a profile's subtitles.
//!
//! These words are the wire's and not a look of this window: every app writes the same ones, and a
//! painter draws the colours by role (`Ink::Yellow`).

use std::collections::BTreeMap;

/// How subtitles look: which of the few answers of each question is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caption {
    pub size: usize,
    pub colour: usize,
    pub ground: usize,
}

/// Each answer: what the server keeps for it, and its label.
pub const SIZES: [(&str, &str); 3] = [
    ("0", "settings.size_small"),
    ("1", "settings.size_medium"),
    ("2", "settings.size_large"),
];
pub const COLOURS: [(&str, &str); 2] = [
    ("#ffffff", "settings.color_white"),
    ("#ffff00", "settings.color_yellow"),
];
pub const GROUNDS: [(&str, &str); 2] =
    [("none", "settings.bg_none"), ("black", "settings.bg_black")];

impl Default for Caption {
    fn default() -> Self {
        Self {
            size: 1,
            colour: 0,
            ground: 0,
        }
    }
}

impl Caption {
    pub fn read(kept: &BTreeMap<String, String>) -> Self {
        let at = |key: &str, answers: &[(&str, &str)], other: usize| {
            let kept = kept.get(key).map(|word| {
                let word = word.trim().to_ascii_lowercase();
                // The yellow the Apple apps kept.
                if word == "#ffd54f" {
                    "#ffff00".to_owned()
                } else {
                    word
                }
            });
            answers
                .iter()
                .position(|(word, _)| kept.as_deref() == Some(*word))
                .unwrap_or(other)
        };
        Self {
            size: at("size", &SIZES, 1),
            colour: at("color", &COLOURS, 0),
            ground: at("background", &GROUNDS, 0),
        }
    }

    pub fn kept(self) -> String {
        format!(
            r#"{{"size":"{}","color":"{}","background":"{}"}}"#,
            SIZES[self.size].0, COLOURS[self.colour].0, GROUNDS[self.ground].0
        )
    }
}
