//! Does a written row title keep its promise? The check a name for a group has to pass before it is shown.
use super::*;

/// Nationality and language words that make a promise about where titles come from: (word, origin country codes, original language codes). English and Greek are left out:
/// English is the language of most titles from every country, and "Greek" mostly names myths.
pub(crate) const ORIGIN_WORDS: &[(&str, &[&str], &[&str])] = &[
    ("american", &["US"], &[]),
    ("british", &["GB"], &[]),
    ("irish", &["IE"], &[]),
    ("canadian", &["CA"], &[]),
    ("australian", &["AU"], &[]),
    ("korean", &["KR"], &["ko"]),
    ("japanese", &["JP"], &["ja"]),
    ("chinese", &["CN", "HK", "TW"], &["zh", "cn"]),
    ("taiwanese", &["TW"], &[]),
    ("thai", &["TH"], &["th"]),
    (
        "indian",
        &["IN"],
        &["hi", "ta", "te", "ml", "kn", "bn", "mr", "pa"],
    ),
    ("bollywood", &["IN"], &["hi"]),
    ("french", &["FR"], &["fr"]),
    ("german", &["DE"], &["de"]),
    ("italian", &["IT"], &["it"]),
    ("spanish", &["ES"], &["es"]),
    ("portuguese", &["PT", "BR"], &["pt"]),
    ("brazilian", &["BR"], &["pt"]),
    ("mexican", &["MX"], &["es"]),
    ("turkish", &["TR"], &["tr"]),
    ("russian", &["RU"], &["ru"]),
    ("swedish", &["SE"], &["sv"]),
    ("danish", &["DK"], &["da"]),
    ("norwegian", &["NO"], &["no", "nb", "nn"]),
    ("dutch", &["NL"], &["nl"]),
    ("polish", &["PL"], &["pl"]),
];

/// The start of a word in a name, and the genre it promises.
const GENRE_WORDS: &[(&str, &str)] = &[
    ("action", "action"),
    ("adventure", "adventure"),
    ("animat", "animation"),
    ("cartoon", "animation"),
    ("anime", "animation"),
    ("comed", "comedy"),
    ("crime", "crime"),
    ("documentar", "documentary"),
    ("drama", "drama"),
    ("family", "family"),
    ("fantasy", "fantasy"),
    ("histor", "history"),
    ("horror", "horror"),
    ("music", "music"),
    ("mystery", "mystery"),
    ("mysteries", "mystery"),
    ("romanc", "romance"),
    ("rom-com", "romance"),
    ("rom-com", "comedy"),
    ("romcom", "romance"),
    ("romcom", "comedy"),
    ("sci-fi", "sci"),
    ("thriller", "thriller"),
    ("war", "war"),
    ("western", "western"),
    ("reality", "reality"),
];

/// Words that start like "war" and are not about one.
const NOT_WAR: &[&str] = &["warm", "warn", "ward", "warr"];

/// What a row's name promises about its titles. Read from the name alone, so a name that promises
/// nothing, as most do, asks nothing of the catalog.
#[derive(Debug, Default)]
pub struct Promise {
    genres: Vec<&'static str>,
    origins: Vec<&'static (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
    )>,
    decades: Vec<i32>,
}

/// True when `text` holds `word`, a lower case ASCII word, in any case.
fn holds(text: &str, word: &str) -> bool {
    text.as_bytes()
        .windows(word.len())
        .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

impl Promise {
    #[must_use]
    pub fn of(name: &str) -> Self {
        let name = name.to_lowercase();
        let mut promise = Self::default();
        for word in name.split(|c: char| !c.is_alphabetic() && c != '-') {
            if NOT_WAR.iter().any(|start| word.starts_with(start)) {
                continue;
            }
            let named = GENRE_WORDS.iter().filter(|(k, _)| word.starts_with(k));
            promise.genres.extend(named.map(|(_, genre)| *genre));
        }
        // two such words together count as one group
        for word in name.split(|c: char| !c.is_alphabetic()) {
            promise
                .origins
                .extend(ORIGIN_WORDS.iter().find(|rule| rule.0 == word));
        }
        // every decade named anywhere in the title ("90s", "2000s", "of the 1950s and 1960")
        for word in name.split(|c: char| !c.is_alphanumeric()) {
            let digits = word.strip_suffix('s').unwrap_or(word);
            if !matches!(digits.len(), 2 | 4) || !digits.bytes().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let bare_year = digits.len() == 4
                && !name.contains(&format!("{digits}s"))
                && (name.contains(" to ") || name.contains(" and "));
            if !word.ends_with('s') && !bare_year {
                continue;
            }
            let number: i32 = digits.parse().unwrap_or(0);
            promise.decades.push(if digits.len() == 4 {
                number / 10 * 10
            } else if number >= 30 {
                1900 + number
            } else {
                2000 + number
            });
        }
        promise
    }

    /// True for a name any titles would keep.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.genres.is_empty() && self.origins.is_empty() && self.decades.is_empty()
    }

    /// Each genre word must be a genre of at least 40 percent of the titles, a nationality or
    /// language word ("Korean", "British") the origin of at least 40 percent, and the decades
    /// together must hold at least 60 percent of their release years.
    #[must_use]
    pub fn kept_by(&self, items: &[&CatalogItem]) -> bool {
        if items.is_empty() {
            return false;
        }
        let least = 0.4 * items.len() as f32;
        let enough = |test: &dyn Fn(&CatalogItem) -> bool| {
            items.iter().filter(|item| test(item)).count() as f32 >= least
        };
        let genres = self
            .genres
            .iter()
            .all(|genre| enough(&|item| item.genres.iter().any(|name| holds(name, genre))));
        if !genres {
            return false;
        }
        let from = |item: &CatalogItem| {
            self.origins.iter().any(|(_, countries, languages)| {
                primary_country(item).is_some_and(|country| countries.contains(&country))
                    || languages.contains(&item.original_language.as_str())
            })
        };
        if !self.origins.is_empty() && !enough(&from) {
            return false;
        }
        if self.decades.is_empty() {
            return true;
        }
        let years: Vec<i32> = items.iter().filter_map(|item| item.release_year).collect();
        let within = |year: &&i32| {
            let mut decades = self.decades.iter();
            decades.any(|decade| (*decade..*decade + 10).contains(*year))
        };
        !years.is_empty() && years.iter().filter(within).count() as f32 >= 0.6 * years.len() as f32
    }
}

/// Does a written row title keep its promise? Used before a name written for a group is shown as
/// the row title.
#[must_use]
pub fn name_fits(name: &str, items: &[&CatalogItem]) -> bool {
    Promise::of(name).kept_by(items)
}
