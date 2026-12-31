//! Pure catalog domain types, certificate labels, title profiles, children's channel sets,
//! and read-only lookup ports.

use std::collections::HashSet;

use crate::words::{Word, Words};

/// A single item in the streaming catalog.
#[derive(Debug, Clone)]
pub struct CatalogItem {
    /// Internal key, unique across movies and TV. Use `title_id` for anything shown to clients.
    pub id: u32,
    /// Source id. Movies and TV series share the same id space, so it is only unique together with `media_type`.
    pub title_id: u32,
    pub media_type: Word,
    pub title: Word,
    pub release_year: Option<i32>,
    /// Source genre names, e.g. ["Action", "Science Fiction"]
    pub genres: Words,
    /// How many characters its story has. The story itself stays in the catalogue file, because
    /// only its own page shows it.
    pub overview_chars: u16,
    pub director: Option<Word>,
    pub poster_path: Option<Box<str>>,
    pub backdrop_path: Option<Box<str>>,
    pub logo_path: Option<Box<str>>,
    /// A poster with no words on it, for a tall screen. Absent when every poster carries text.
    pub art_path: Option<Box<str>>,
    pub card_art: Option<Box<CardChoice>>,
    pub vote_average: f32,
    pub popularity: f32,
    pub is_anime: bool,
    /// Votes behind the rating; 0 when unknown.
    pub vote_count: u32,
    pub adult: bool,
    pub original_language: Word,
    /// Source tv type: Scripted, Reality, Talk Show, News, Documentary, Miniseries, Video
    pub tv_type: Option<Word>,
    /// ISO 3166 origin or production countries
    pub countries: Words,
    /// Source keywords, lower case
    pub keywords: Words,
    /// British age rating of the title as a rank: 0 unknown, 1 U, 2 PG, 3 12, 4 15, 5 18. Taken from the GB certificate, else the US one.
    pub cert: u8,
    /// The real certificates, kept so a client can show the system its user reads: GB rank 1 to 5 (U, PG, 12, 15, 18), and the US code (see `us_label`). 0 when absent.
    pub cert_gb: u8,
    pub cert_us: u8,
    /// Minutes: movie runtime or median episode runtime, 0 when unknown
    pub runtime: u32,
    /// The networks a series ran on (source), empty for films and unknown series
    pub networks: Words,
    /// The title in other languages, and the original title, for blocked name matching
    pub other_names: Box<[Box<str>]>,
    /// Bit flags computed once at load (see FLAG_*), so page builders never scan titles or keywords per request
    pub flags: u8,
}

/// The measured choice stored in the catalogue. Asset paths name files under the image host.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CardChoice {
    pub picture: Box<str>,
    pub logo: Box<str>,
    pub at: [u32; 4],
    #[serde(default)]
    pub white: bool,
}

impl CardChoice {
    #[must_use]
    pub fn valid(&self) -> bool {
        fn path(value: &str, extensions: &[&str]) -> bool {
            let Some((name, extension)) = value.strip_prefix('/').and_then(|s| s.rsplit_once('.'))
            else {
                return false;
            };
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                && extensions.contains(&extension)
        }
        let [left, top, wide, high] = self.at;
        // An approved bitmap can have transparent padding just outside the crop.
        left < 1000
            && top < 1000
            && wide > 0
            && high > 0
            && left.saturating_add(wide) <= 1050
            && top.saturating_add(high) <= 1050
            && path(&self.picture, &["jpg", "png", "webp"])
            && path(&self.logo, &["png", "webp"])
    }
}

pub const FLAG_CHRISTMAS: u8 = 1;
pub const FLAG_HALLOWEEN: u8 = 2;
pub const FLAG_WRESTLING_EVENT: u8 = 4;
pub const FLAG_NONSCRIPTED: u8 = 8; // news, talk, soap
pub const FLAG_SUGGESTIVE: u8 = 16; // ecchi, harem, softcore, erotic: not for billboards, Top 10 or default rows
/// The flags above are the data defect rules; a page asks `flags & FLAGS_RULES` to know whether any applies
pub const FLAGS_RULES: u8 = 31;
pub const FLAG_OVERVIEW: u8 = 32; // overview of 60 characters or more
pub const FLAG_POSTER: u8 = 64; // has a poster
pub const FLAG_BACKDROP: u8 = 128; // has a backdrop

#[must_use]
pub fn compute_flags(
    title: &str,
    keywords: &[String],
    tv_type: Option<&str>,
    overview: &str,
    poster: Option<&str>,
    backdrop: Option<&str>,
) -> u8 {
    let t = title.to_lowercase();
    let mut f = 0u8;
    if overview.chars().take(60).count() >= 60 {
        f |= FLAG_OVERVIEW;
    }
    if poster.is_some_and(|p| !p.is_empty()) {
        f |= FLAG_POSTER;
    }
    if backdrop.is_some_and(|b| !b.is_empty()) {
        f |= FLAG_BACKDROP;
    }
    if keywords.iter().any(|k| k.contains("christmas"))
        || t.contains("christmas")
        || t.contains("xmas")
        || t.contains("santa claus")
    {
        f |= FLAG_CHRISTMAS;
    }
    if keywords.iter().any(|k| k.contains("halloween")) || t.contains("halloween") {
        f |= FLAG_HALLOWEEN;
    }
    if keywords
        .iter()
        .any(|k| k == "pro wrestling" || k == "professional wrestling")
        || [
            "wwe ",
            "wwf ",
            "wcw ",
            "wrestlemania",
            "summerslam",
            "royal rumble",
            "survivor series",
        ]
        .iter()
        .any(|w| t.contains(w))
    {
        f |= FLAG_WRESTLING_EVENT;
    }
    if matches!(tv_type, Some("News") | Some("Talk Show") | Some("Soap")) {
        f |= FLAG_NONSCRIPTED;
    }
    const SUGGESTIVE: &[&str] = &[
        "ecchi",
        "harem",
        "reverse harem",
        "softcore",
        "eroticism",
        "erotic",
        "erotic movie",
        "erotic thriller",
        "sex",
        "sex comedy",
        "nudity",
        "sexy",
        "pornography",
        "stripper",
        "brothel",
        "hentai",
        "sexual humor",
    ];
    if keywords.iter().any(|k| SUGGESTIVE.contains(&k.as_str())) {
        f |= FLAG_SUGGESTIVE;
    }
    f
}

impl CatalogItem {
    /// Overview of 60 characters or more, poster and backdrop present: flags set once at load, so a scan of the catalog never counts characters or compares strings
    #[inline]
    #[must_use]
    pub fn has_overview(&self) -> bool {
        self.flags & FLAG_OVERVIEW != 0
    }

    #[inline]
    #[must_use]
    pub fn has_poster(&self) -> bool {
        self.flags & FLAG_POSTER != 0
    }

    #[inline]
    #[must_use]
    pub fn has_backdrop(&self) -> bool {
        self.flags & FLAG_BACKDROP != 0
    }
}

/// The real GB certificate as a label, None when the title has no GB rating.
#[must_use]
pub fn gb_label(rank: u8) -> Option<&'static str> {
    Some(match rank {
        1 => "U",
        2 => "PG",
        3 => "12",
        4 => "15",
        5 => "18",
        _ => return None,
    })
}

/// The label a client shows for a certificate rank: the British rating, or NR (not rated) when there is none.
#[must_use]
pub fn cert_label(cert: u8) -> &'static str {
    match cert {
        1 => "U",
        2 => "PG",
        3 => "12",
        4 => "15",
        5 => "18",
        _ => "NR",
    }
}

/// US certificate codes: 1 G, 2 PG, 3 PG-13, 4 R, 5 NC-17 (films), 6 TV-Y, 7 TV-Y7, 8 TV-G, 9 TV-PG, 10 TV-14, 11 TV-MA.
#[must_use]
pub fn us_label(code: u8) -> Option<&'static str> {
    Some(match code {
        1 => "G",
        2 => "PG",
        3 => "PG-13",
        4 => "R",
        5 => "NC-17",
        6 => "TV-Y",
        7 => "TV-Y7",
        8 => "TV-G",
        9 => "TV-PG",
        10 => "TV-14",
        11 => "TV-MA",
        _ => return None,
    })
}

pub const KIDS: u8 = 1;
pub const FAMILY: u8 = 2;
pub const TEEN: u8 = 4;
pub const ADULT: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lgbtq {
    Central,
    Present,
    None,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleProfile {
    /// Bit set of the audiences the model named (KIDS, FAMILY, TEEN, ADULT)
    pub audience: u8,
    pub lgbtq: Lgbtq,
    pub themes: Words,
    pub tone: Words,
    pub content: Words,
}

impl TitleProfile {
    /// A children's or family title for a limited profile when the title has no age certificate. Measured against the real certificates of 1,525
    /// popular titles that have one: audience kids or family only (no teen, no adult named) and no heavy content flag gave 303 of 303 correct
    /// (all U or PG), recall 20 percent. Looser rules let 12 and 15 titles through (precision 0.89), so they are not used.
    #[must_use]
    pub fn suits_children(&self) -> bool {
        self.audience & (KIDS | FAMILY) != 0
            && self.audience & (TEEN | ADULT) == 0
            && !self.content.iter().any(|c| {
                matches!(
                    c.as_str(),
                    "violence"
                        | "sex"
                        | "nudity"
                        | "horror"
                        | "drugs"
                        | "abuse"
                        | "suicide"
                        | "strong language"
                        | "war"
                )
            })
    }

    /// Suits teenagers: no flag for sex, nudity or abuse, and the model did not name only adults.
    #[must_use]
    pub fn suits_teens(&self) -> bool {
        self.audience != ADULT
            && !self
                .content
                .iter()
                .any(|c| matches!(c.as_str(), "sex" | "nudity" | "abuse"))
    }
}

/// Channel names that mark a programme as made for children, folded to lowercase so a set written
/// with another capitalisation still matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KidsChannels {
    names: HashSet<String>,
}

impl KidsChannels {
    /// The list from names in memory, for a loader, fixture, or test.
    #[must_use]
    pub fn from_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            names: names
                .into_iter()
                .map(|name| name.as_ref().trim().to_lowercase())
                .filter(|name| !name.is_empty())
                .collect(),
        }
    }

    /// Does the set name this channel a children's channel?
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        !self.names.is_empty() && self.names.contains(&name.trim().to_lowercase())
    }

    /// How many channels the set names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// True when the set names none, so the channel part of the rule cannot fire.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// Pure read port for looking up model-written title profiles by internal item key.
pub trait TitleProfiles {
    fn get(&self, key: u32) -> Option<&TitleProfile>;
}

/// Pure read port for looking up catalog items and their profiles by internal item key.
pub trait TitleLookup {
    fn title(&self, key: u32) -> Option<&CatalogItem>;
    fn title_profile(&self, key: u32) -> Option<&TitleProfile>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(audience: u8, content: &[&str]) -> TitleProfile {
        TitleProfile {
            audience,
            lgbtq: Lgbtq::None,
            themes: Words::default(),
            tone: Words::default(),
            content: content.iter().copied().collect(),
        }
    }

    #[test]
    fn a_name_matches_whatever_its_case_and_an_empty_list_matches_nothing() {
        let list = KidsChannels::from_names(["Some Kids Channel", " other kids channel "]);
        assert_eq!(list.len(), 2);
        assert!(list.holds("some kids channel"));
        assert!(list.holds("Other Kids Channel"));
        assert!(!list.holds("Some Other Channel"));
        let empty = KidsChannels::default();
        assert!(empty.is_empty());
        assert!(!empty.holds("Some Kids Channel"));
    }

    #[test]
    fn children_means_a_child_audience_without_heavy_content() {
        let ok = profile(KIDS | FAMILY, &["humor"]);
        let violent = profile(KIDS | FAMILY, &["violence"]);
        let mixed = profile(FAMILY | ADULT, &[]);
        let teen = profile(FAMILY | TEEN, &[]);
        assert!(ok.suits_children());
        assert!(!violent.suits_children());
        assert!(!mixed.suits_children());
        assert!(!teen.suits_children());
    }

    #[test]
    fn teens_exclude_adult_only_and_sexual_content() {
        let adult_only = profile(ADULT, &[]);
        let teen = profile(TEEN | ADULT, &["violence"]);
        let sexual = profile(TEEN | ADULT, &["sex"]);
        assert!(!adult_only.suits_teens());
        assert!(teen.suits_teens());
        assert!(!sexual.suits_teens());
    }

    #[test]
    fn certificate_labels_cover_known_and_unknown_ranks() {
        assert_eq!(gb_label(0), None);
        assert_eq!(gb_label(1), Some("U"));
        assert_eq!(gb_label(5), Some("18"));
        assert_eq!(cert_label(0), "NR");
        assert_eq!(cert_label(2), "PG");
        assert_eq!(us_label(3), Some("PG-13"));
        assert_eq!(us_label(11), Some("TV-MA"));
        assert_eq!(us_label(12), None);
    }

    #[test]
    fn compute_flags_sets_media_and_defect_bits() {
        let overview = "a".repeat(60);
        let flags = compute_flags(
            "Christmas Special",
            &[String::from("nudity")],
            Some("Talk Show"),
            &overview,
            Some("/poster.jpg"),
            Some("/backdrop.jpg"),
        );
        assert_ne!(flags & FLAG_CHRISTMAS, 0);
        assert_ne!(flags & FLAG_SUGGESTIVE, 0);
        assert_ne!(flags & FLAG_NONSCRIPTED, 0);
        assert_ne!(flags & FLAG_OVERVIEW, 0);
        assert_ne!(flags & FLAG_POSTER, 0);
        assert_ne!(flags & FLAG_BACKDROP, 0);
    }
}
