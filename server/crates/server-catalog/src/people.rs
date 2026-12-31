//! Search by person: an index from the names of directors and top billed cast to the titles they are in, built once from the catalog
//! database at start. The catalog's full text index covers title, overview, genres and director only, so a search for an actor would
//! otherwise find nothing.
use crate::det::HashSet;
use crate::names::{Lists, Names};

const CAST_PER_TITLE: usize = 6;

/// The most names of a cast a title page is sent.
const CAST_SHOWN: usize = 10;

/// What only a title's own page shows, read when it is opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// Its story, or nothing.
    pub story: Box<str>,
    /// The best known of its cast in billing order.
    pub cast: Box<[String]>,
}

/// The views a title may stand in: the one rows are made of, then the one a search finds more in.
/// A set may be without the second.
const VIEWS: [&str; 2] = ["catalog", "catalog_search"];

/// The story and the cast of a title. None when the file could not be read; a set built without
/// one of them, or a title it does not hold, tells nothing.
#[must_use]
pub fn told_of(conn: &rusqlite::Connection, key: u32) -> Option<Told> {
    use rusqlite::OptionalExtension as _;
    let mut told = Told::default();
    for (at, view) in VIEWS.into_iter().enumerate() {
        let sql = format!("SELECT overview FROM {view} WHERE id = ?1");
        let mut find = match conn.prepare_cached(&sql) {
            Ok(find) => find,
            Err(_) if at > 0 => break,
            Err(_) => return None,
        };
        let story: Option<Option<String>> =
            find.query_row([key], |row| row.get(0)).optional().ok()?;
        let Some(story) = story else { continue };
        told.story = story.unwrap_or_default().into();
        let sql = format!("SELECT cast_members FROM {view} WHERE id = ?1");
        if let Ok(mut find) = conn.prepare_cached(&sql) {
            let line: Option<String> = find.query_row([key], |row| row.get(0)).ok()?;
            let mut cast = names_in(&line.unwrap_or_default());
            cast.truncate(CAST_SHOWN);
            told.cast = cast.into();
        }
        break;
    }
    Some(told)
}

/// The names in a line the data build joined with commas. "Sammy Davis, Jr." is one person.
#[must_use]
pub fn names_in(line: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for part in line
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let ending = matches!(
            part.trim_end_matches('.').to_lowercase().as_str(),
            "jr" | "sr" | "ii" | "iii" | "iv"
        );
        if ending && let Some(last) = names.last_mut() {
            last.push_str(", ");
            last.push_str(part);
        } else if !names.iter().any(|name| name == part) {
            names.push(part.to_owned());
        }
    }
    names
}

#[derive(Default)]
pub struct PeopleIndex {
    /// Each name with the titles it is on and how popular they are, the most popular first.
    names: Lists<(u32, f32)>,
    /// The people with titles enough to be found by one word: the place of each in `names`, and
    /// how popular their five best titles are together.
    known: Names,
    /// The rows of `known` each word stands in.
    words: Lists<u32>,
}

/// A person is found by one word of the name from this many titles on.
const KNOWN_FOR: usize = 3;

/// The most popular first.
fn popular_first(a: &(u32, f32), b: &(u32, f32)) -> std::cmp::Ordering {
    b.1.total_cmp(&a.1).then(a.0.cmp(&b.0))
}

/// Lower case, letters and digits only, single spaces: "Joseph Gordon-Levitt" becomes "joseph gordon levitt".
pub fn normalise(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = true;
    for c in text.chars() {
        // Arabic short vowels and the stretching line carry no letter: drop them, do not split.
        // The Persian half-space (U+200C) carries no letter either.
        if ('\u{064B}'..='\u{0652}').contains(&c)
            || c == '\u{0640}'
            || c == '\u{0670}'
            || c == '\u{200C}'
        {
            continue;
        }
        // Hebrew vowel points and cantillation marks carry no letter either.
        if ('\u{0591}'..='\u{05C7}').contains(&c) && c != '\u{05BE}' {
            continue;
        }
        if c.is_alphanumeric() {
            for lower in c.to_lowercase() {
                fold(lower, &mut out);
            }
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim_end().to_string()
}

/// One letter as search compares it: accents off, Arabic letter forms joined, every digit Western.
fn fold(c: char, out: &mut String) {
    let plain = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ű' | 'ů' => 'u',
        'ý' | 'ÿ' => 'y',
        'ł' => 'l',
        'ś' | 'š' | 'ş' => 's',
        'ź' | 'ż' | 'ž' => 'z',
        'ğ' => 'g',
        'ř' => 'r',
        'đ' | 'ď' => 'd',
        'ť' => 't',
        'ß' => {
            out.push_str("ss");
            return;
        }
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ة' => 'ه',
        'ى' | 'ئ' | 'ی' => 'ي',
        'ک' => 'ك',
        'ؤ' => 'و',
        // Hebrew final forms are the same letters at a word's end.
        'ך' => 'כ',
        'ם' => 'מ',
        'ן' => 'נ',
        'ף' => 'פ',
        'ץ' => 'צ',
        '\u{0660}'..='\u{0669}' => char::from_u32(c as u32 - 0x0660 + u32::from(b'0')).unwrap_or(c),
        '\u{06F0}'..='\u{06F9}' => char::from_u32(c as u32 - 0x06F0 + u32::from(b'0')).unwrap_or(c),
        // Katakana folds to Hiragana so either script matches in search.
        '\u{30A1}'..='\u{30F6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        // Full-width ASCII folds to standard ASCII.
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFF01 + 0x21).unwrap_or(c),
        other => other,
    };
    out.push(plain);
}

impl PeopleIndex {
    /// Read the index. The file opens read only, so a missing file is never created.
    pub fn load(db_path: &std::path::Path) -> Self {
        let Ok(conn) = crate::sqlite::open_read_only(db_path) else {
            return Self::default();
        };
        let Ok(mut stmt) = conn.prepare("SELECT id, popularity, director, cast_members FROM catalog WHERE cast_members IS NOT NULL OR director IS NOT NULL") else {
            return Self::default();
        };
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        });
        let Ok(rows) = rows else {
            return Self::default();
        };
        Self::of(
            rows.filter_map(Result::ok)
                .flat_map(|(id, pop, director, cast)| {
                    let title = (id as u32, pop as f32);
                    let director = director.unwrap_or_default();
                    let cast = cast.unwrap_or_default();
                    director
                        .split(',')
                        .chain(cast.split(',').take(CAST_PER_TITLE))
                        .map(normalise)
                        .filter(|name| name.chars().count() >= 5)
                        .map(|name| (name, title))
                        .collect::<Vec<_>>()
                }),
        )
    }

    fn of(said: impl IntoIterator<Item = (String, (u32, f32))>) -> Self {
        let mut names = Lists::of(said);
        names.sort_each(popular_first);
        let mut known = Names::default();
        for at in 0..names.len() {
            let titles = names.list(at);
            if titles.len() >= KNOWN_FOR {
                let weight = titles.iter().take(5).map(|title| title.1).sum();
                known.push(at as u32, weight, names.word(at));
            }
        }
        known.settle();
        Self {
            words: known.words(),
            names,
            known,
        }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The best known person whose name has `query` as a whole word (a surname or a first name typed alone: "nolan" gives Christopher Nolan, not every Nolan), with their titles,
    /// most popular first. The weight of a person is the popularity of their five best titles, so a director of several hits beats a name that appears once. None when the
    /// word is short or no person has three titles or more.
    pub fn person_by_word(&self, query: &str, limit: usize) -> Option<(String, f32, Vec<u32>)> {
        let q = normalise(query);
        if q.chars().count() < 4 || q.contains(' ') {
            return None;
        }
        let mut best: Option<(usize, f32)> = None;
        for &row in self.words.list(self.words.find(&q)?) {
            let weight = self.known.weight(row as usize);
            if best.is_none_or(|(_, w)| weight > w) {
                best = Some((row as usize, weight));
            }
        }
        let (row, weight) = best?;
        let person = self.known.key(row) as usize;
        let titles = self.names.list(person);
        Some((
            self.known.plain(row).to_owned(),
            weight,
            titles.iter().take(limit).map(|t| t.0).collect(),
        ))
    }

    /// Titles of the people the query names, most popular first. A query matches a person when the person's name is the query or starts with it
    /// (a single word must be a whole name, so a first name alone does not pull in everyone). The first element tells whether the query was an exact name.
    pub fn titles_for(&self, query: &str, limit: usize) -> (bool, Vec<u32>) {
        let q = normalise(query);
        if q.chars().count() < 5 {
            return (false, Vec::new());
        }
        let exact = self.names.find(&q);
        let people = if q.contains(' ') {
            self.names.beginning(&q)
        } else {
            exact.map_or(0..0, |at| at..at + 1)
        };
        let mut titles = self.names.lists(people).to_vec();
        titles.sort_unstable_by(popular_first);
        let mut seen = HashSet::default();
        titles.retain(|title| seen.insert(title.0));
        titles.truncate(limit);
        (
            exact.is_some(),
            titles.into_iter().map(|title| title.0).collect(),
        )
    }
}

/// True when `a` and `b` differ by at most `max` single letter edits (insert, delete, replace, or swap of two neighbours).
pub fn within_edits(a: &str, b: &str, max: usize) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > max {
        return false;
    }
    let mut prev2: Vec<usize> = vec![0; b.len() + 1];
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        let mut row_min = cur[0];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max {
            return false;
        }
        prev2 = prev;
        prev = cur;
    }
    prev[b.len()] <= max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalised() {
        assert_eq!(normalise("Joseph Gordon-Levitt"), "joseph gordon levitt");
        // Accents fold, so a remote keyboard without them still finds the name.
        assert_eq!(normalise("  Zoë  Saldaña "), "zoe saldana");
    }

    #[test]
    fn arabic_letter_forms_and_digits_fold() {
        assert_eq!(normalise("الأوديسة"), normalise("الاوديسه"));
        assert_eq!(normalise("مُسَلْسَل"), "مسلسل");
        assert_eq!(normalise("عام ٢٠٢٤"), "عام 2024");
    }

    #[test]
    fn arabic_and_persian_letter_forms_fold() {
        assert_eq!(normalise("كتاب"), normalise("کتاب"));
        assert_eq!(normalise("ایران"), normalise("إيران"));
        assert_eq!(normalise("خانه\u{200C}ها"), normalise("خانه‌ها"));
        assert_eq!(normalise("۰۱۲۳۴۵۶۷۸۹"), "0123456789");
    }

    #[test]
    fn a_line_of_names_reads_as_people() {
        assert_eq!(
            names_in("Ada Stone, Sammy Davis, Jr., Lee Moss,, Ada Stone, Tom Ray, III"),
            ["Ada Stone", "Sammy Davis, Jr.", "Lee Moss", "Tom Ray, III"]
        );
        assert!(names_in("").is_empty());
        assert!(names_in(" , ").is_empty());
    }

    #[test]
    fn a_title_tells_what_its_set_holds_of_it() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        assert!(told_of(&conn, 1).is_none(), "no catalogue");
        conn.execute_batch(
            "CREATE TABLE catalog (id INTEGER, overview TEXT);
             INSERT INTO catalog VALUES (1, 'A story.'), (2, NULL);",
        )
        .unwrap();
        let without_cast = told_of(&conn, 1).unwrap();
        assert_eq!(&*without_cast.story, "A story.");
        assert!(without_cast.cast.is_empty());
        assert_eq!(told_of(&conn, 2), Some(Told::default()));
        assert_eq!(told_of(&conn, 3), Some(Told::default()));
        conn.execute_batch(
            "CREATE TABLE catalog_search (id INTEGER, overview TEXT, cast_members TEXT);
             INSERT INTO catalog_search VALUES (3, 'Another.', 'Ada Stone, Lee Moss');",
        )
        .unwrap();
        let aside = told_of(&conn, 3).unwrap();
        assert_eq!(&*aside.story, "Another.");
        assert_eq!(aside.cast[..], ["Ada Stone", "Lee Moss"]);
    }

    #[test]
    fn hebrew_points_and_final_forms_fold() {
        assert_eq!(normalise("שָׁלוֹם"), normalise("שלומ"));
    }

    #[test]
    fn katakana_and_fullwidth_fold() {
        assert_eq!(normalise("アニメ"), "あにめ");
        assert_eq!(normalise("ガンダム"), "がんだむ");
        assert_eq!(normalise("ＴＯＫＹＯ　２０２４"), "tokyo 2024");
    }

    #[test]
    fn small_typos_are_within_reach() {
        assert!(within_edits("stranger thngs", "stranger things", 1));
        assert!(within_edits("inceptoin", "inception", 1));
        assert!(!within_edits("avatar", "avenger", 1));
        assert!(within_edits("the offce", "the office", 1));
        assert!(!within_edits("a", "abcd", 2));
    }
}
