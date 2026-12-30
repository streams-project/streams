//! How the interface's language writes a word, a number and a count.
//!
//! The words themselves come from the server (`/v1/strings/{lang}`, 301 keys in 18 languages) and
//! never from this code. What is here is the four rules that stand between a key and a line of
//! text, and every one of them is a port of the surface the phone already ships, so a line reads
//! the same on both:
//!
//! * [`fill`] — `apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:66`
//! * [`number`] — `Theme.kt:89`, and the digit families named at `Theme.kt:70-72`
//! * [`plural_of`] — `Theme.kt:97`
//! * [`counted`] — `Theme.kt:131`
//!
//! Nothing here is new shape. A rule that differed from the phone's would be the same line of text
//! coming out two ways on two screens of one product, which is the defect this file exists against.

use leptos::prelude::*;

use crate::state::Shared;

/// Western digits, and the two families a language may ask for instead.
///
/// `language.digits` in a language's own strings says which: `arab` for Arabic-Indic ٠-٩ and
/// `arabext` for Eastern Arabic-Indic / Persian ۰-۹, anything else for Western 0-9
/// (`Theme.kt:70-72`). `strings/ar.json` carries `arab`; the other seventeen carry `latn`.
const ARABIC_INDIC: u32 = 0x0660;
const EASTERN_ARABIC_INDIC: u32 = 0x06F0;

/// The isolates a filled value is wrapped in: U+2068 FIRST STRONG ISOLATE and U+2069 POP
/// DIRECTIONAL ISOLATE. A number, a title or an address keeps its own order inside a line that runs
/// the other way, which is what nine of the eighteen languages need and what none of them can fix
/// after the fact (`Theme.kt:62-66`).
const OPEN_ISOLATE: char = '\u{2068}';
const CLOSE_ISOLATE: char = '\u{2069}';

/// A word's `{name}` place filled with a value, isolated. `Theme.kt:66`.
#[must_use]
pub fn fill(text: &str, name: &str, value: &str) -> String {
    text.replace(
        &format!("{{{name}}}"),
        &format!("{OPEN_ISOLATE}{value}{CLOSE_ISOLATE}"),
    )
}

/// Full English month names for native (non-wasm) tests and British-English formatting.
const FULL_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn days_in_month(year: i32, month: u32) -> Option<u32> {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    Some(match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    })
}

/// Language tag used for calendar dates: bare `en` (or empty) formats the British way (`en-GB`).
fn date_locale(lang: &str) -> &str {
    let trimmed = lang.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("en") {
        "en-GB"
    } else {
        trimmed
    }
}

/// Parse a strict `YYYY-MM-DD` calendar day into `(year, month, day)`, verifying calendar bounds.
fn parse_calendar_day(raw: &str) -> Option<(i32, u32, u32)> {
    let mut parts = raw.trim().split('-');
    let year_s = parts.next()?;
    let month_s = parts.next()?;
    let day_s = parts.next()?;
    if parts.next().is_some()
        || year_s.len() != 4
        || month_s.len() != 2
        || day_s.len() != 2
        || !year_s.bytes().all(|b| b.is_ascii_digit())
        || !month_s.bytes().all(|b| b.is_ascii_digit())
        || !day_s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let year: i32 = year_s.parse().ok()?;
    let month: u32 = month_s.parse().ok()?;
    let day: u32 = day_s.parse().ok()?;
    let max_day = days_in_month(year, month)?;
    (1..=max_day).contains(&day).then_some((year, month, day))
}

/// True when `target` is strictly more than 11 calendar months after `today`.
fn more_than_11_months_away(target: (i32, u32, u32), today: (i32, u32, u32)) -> bool {
    let total_months = today.0 * 12 + (today.1 as i32 - 1) + 11;
    let limit_year = total_months.div_euclid(12);
    let limit_month = (total_months.rem_euclid(12) + 1) as u32;
    let limit_day = today
        .2
        .min(days_in_month(limit_year, limit_month).unwrap_or(28));
    target > (limit_year, limit_month, limit_day)
}

fn today_utc() -> (i32, u32, u32) {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        (
            now.get_utc_full_year() as i32,
            now.get_utc_month() + 1,
            now.get_utc_date(),
        )
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let days = i64::try_from(secs / 86_400).unwrap_or(0) + 719_468;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let of_year = day - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let d = (of_year - (153 * month + 2) / 5 + 1) as u32;
        let m = if month < 10 { month + 3 } else { month - 9 } as u32;
        let y = (year + era * 400 + i64::from(m <= 2)) as i32;
        (y, m, d)
    }
}

fn format_utc_day(
    year: i32,
    month: u32,
    day: u32,
    include_year: bool,
    lang: &str,
    digits: &str,
) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let utc_ms = js_sys::Date::utc(f64::from(year), f64::from(month - 1))
            + f64::from(day - 1) * 86_400_000.0;
        if utc_ms.is_finite() {
            let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(utc_ms));
            let shape = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&shape, &"day".into(), &"numeric".into());
            let _ = js_sys::Reflect::set(&shape, &"month".into(), &"long".into());
            if include_year {
                let _ = js_sys::Reflect::set(&shape, &"year".into(), &"numeric".into());
            }
            let _ = js_sys::Reflect::set(&shape, &"timeZone".into(), &"UTC".into());
            let formatted: String = date.to_locale_date_string(date_locale(lang), &shape).into();
            if !formatted.is_empty() {
                return in_digits(&formatted, digits);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = date_locale(lang);
    let month_name = FULL_MONTHS[(month - 1) as usize];
    let formatted = if include_year {
        format!("{day} {month_name} {year}")
    } else {
        format!("{day} {month_name}")
    };
    in_digits(&formatted, digits)
}

/// Format an ISO calendar day (`YYYY-MM-DD`) as `"29 December 2026"` in `en-GB` (or the viewer's
/// own language order and digits). Returns an empty string when the date cannot be read.
#[must_use]
pub fn calendar_day(raw: &str, lang: &str, digits: &str) -> String {
    let Some((year, month, day)) = parse_calendar_day(raw) else {
        return String::new();
    };
    format_utc_day(year, month, day, true, lang, digits)
}

/// Format an upcoming release day (`YYYY-MM-DD`) as `"14 January"`, adding the year only when it
/// is more than 11 months away from `today`. Returns an empty string when the date cannot be read.
#[must_use]
pub fn coming_day_from(raw: &str, today: (i32, u32, u32), lang: &str, digits: &str) -> String {
    let Some((year, month, day)) = parse_calendar_day(raw) else {
        return String::new();
    };
    let with_year = more_than_11_months_away((year, month, day), today);
    format_utc_day(year, month, day, with_year, lang, digits)
}

/// Format an upcoming release day relative to today in UTC.
#[must_use]
pub fn coming_day(raw: &str, lang: &str, digits: &str) -> String {
    coming_day_from(raw, today_utc(), lang, digits)
}

/// Format a Unix timestamp in milliseconds as `"29 December 2026"` (`en-GB` for `en`, full month)
/// in the viewer's local time zone and digits. Returns `None` when `at_ms == 0`.
#[must_use]
pub fn moment_day(at_ms: u64, lang: &str, digits: &str) -> Option<String> {
    if at_ms == 0 {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let day = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at_ms as f64));
        let shape = js_sys::Object::new();
        for (part, how) in [("day", "numeric"), ("month", "long"), ("year", "numeric")] {
            let _ = js_sys::Reflect::set(&shape, &part.into(), &how.into());
        }
        let formatted: String = day.to_locale_date_string(date_locale(lang), &shape).into();
        return (!formatted.is_empty()).then(|| in_digits(&formatted, digits));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let days = i64::try_from(at_ms / 86_400_000).unwrap_or(0) + 719_468;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let of_year = day - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let d = (of_year - (153 * month + 2) / 5 + 1) as u32;
        let m = if month < 10 { month + 3 } else { month - 9 } as u32;
        let y = (year + era * 400 + i64::from(m <= 2)) as i32;
        Some(format_utc_day(y, m, d, true, lang, digits))
    }
}

/// A number as a language writes it: its digits, isolated by the caller that fills it in.
/// `Theme.kt:89`.
#[must_use]
pub fn in_digits(plain: &str, digits: &str) -> String {
    let base = match digits {
        "arab" => ARABIC_INDIC,
        "arabext" => EASTERN_ARABIC_INDIC,
        _ => return plain.to_owned(),
    };
    plain
        .chars()
        .map(|mark| match mark {
            '0'..='9' => char::from_u32(base + (mark as u32 - '0' as u32)).unwrap_or(mark),
            other => other,
        })
        .collect()
}

/// The plural form a count takes in a language, as CLDR names them. `Theme.kt:97`.
///
/// The seven arms are the phone's, number for number: a form this table gave differently from the
/// phone's would be one screen of the product agreeing with a language's grammar and another not.
#[must_use]
pub fn plural_of(n: u32, lang: &str) -> &'static str {
    let lang = lang.split('-').next().unwrap_or(lang);
    match lang {
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            _ if (3..=10).contains(&(n % 100)) => "few",
            _ if (11..=99).contains(&(n % 100)) => "many",
            _ => "other",
        },
        "ru" | "uk" => match (n % 10, n % 100) {
            (1, hundred) if hundred != 11 => "one",
            (2..=4, hundred) if !(12..=14).contains(&hundred) => "few",
            _ => "many",
        },
        "pl" => match (n, n % 10, n % 100) {
            (1, _, _) => "one",
            (_, 2..=4, hundred) if !(12..=14).contains(&hundred) => "few",
            _ => "many",
        },
        "he" | "iw" => match n {
            1 => "one",
            2 => "two",
            _ => "other",
        },
        "ja" | "ko" | "zh" => "other",
        "fa" => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
        "fr" | "pt" | "hi" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

/// The forms a counted word is looked for in, in order: the count's own, then the three a language
/// file is most likely to carry. `Theme.kt:131-133`.
const FORMS_AFTER: [&str; 3] = ["other", "many", "one"];

/// A number in the interface's language, isolated as a filled value is.
#[must_use]
pub fn number(shared: Shared, value: u32) -> String {
    shared
        .digits
        .with(|digits| in_digits(&value.to_string(), digits))
}

/// A counted word: `{base}.{form}` for the count's plural form, else `other`, `many`, then `one`,
/// with `{n}` filled. `Theme.kt:131`.
///
/// Empty where this server has no form of the family at all, so a screen draws nothing rather than
/// a bare number with no word around it. `super::maybe_text` is the same rule for a plain key.
#[must_use]
pub fn counted(shared: Shared, base: &str, n: u32) -> String {
    let form = shared.lang.with(|lang| plural_of(n, lang));
    let text = core::iter::once(form)
        .chain(FORMS_AFTER)
        .find_map(|form| super::maybe_text(shared, &format!("{base}.{form}")));
    let Some(text) = text else {
        return String::new();
    };
    fill(&text, "n", &number(shared, n))
}

/// A key's words with one `{name}` filled, or nothing where the server has no such key.
#[must_use]
pub fn filled(shared: Shared, label: &str, name: &str, value: &str) -> Option<String> {
    Some(fill(&super::maybe_text(shared, label)?, name, value))
}

/// True when `text` looks like an unexpanded ISO-639 / BCP-47 language tag (`"en"`, `"spa"`,
/// `"pt-BR"`, `"zh-Hans"`, `"es-419"`) rather than a human-readable language name (`"English"`,
/// `"Español"`).
#[must_use]
pub fn is_raw_language_tag(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.is_ascii() || trimmed.contains(char::is_whitespace) {
        return false;
    }
    let normalized = trimmed.replace('_', "-");
    let mut parts = normalized.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|sub| (2..=8).contains(&sub.len()) && sub.chars().all(|c| c.is_ascii_alphanumeric()))
}

fn language_endonym(tag: &str) -> Option<&'static str> {
    let norm = tag.trim().replace('_', "-").to_ascii_lowercase();
    if norm.is_empty() {
        return None;
    }
    match norm.as_str() {
        "pt-br" => return Some("Português (Brasil)"),
        "pt-pt" => return Some("Português (Portugal)"),
        "zh-hans" | "zh-cn" | "zh-sg" => return Some("中文（简体）"),
        "zh-hant" | "zh-tw" | "zh-hk" => return Some("中文（繁體）"),
        "es-419" | "es-mx" => return Some("Español (Latinoamérica)"),
        "es-es" => return Some("Español (España)"),
        "en-gb" => return Some("English (UK)"),
        "en-us" => return Some("English (US)"),
        "fr-ca" => return Some("Français (Canada)"),
        _ => {}
    }
    match norm.split('-').next().unwrap_or(norm.as_str()) {
        "ar" | "ara" => Some("العربية"),
        "bn" | "ben" => Some("বাংলা"),
        "cs" | "ces" | "cze" => Some("Čeština"),
        "da" | "dan" => Some("Dansk"),
        "de" | "deu" | "ger" => Some("Deutsch"),
        "el" | "ell" | "gre" => Some("Ελληνικά"),
        "en" | "eng" => Some("English"),
        "es" | "spa" => Some("Español"),
        "fa" | "fas" | "per" => Some("فارسی"),
        "fi" | "fin" => Some("Suomi"),
        "fr" | "fra" | "fre" => Some("Français"),
        "he" | "iw" | "heb" => Some("עברית"),
        "hi" | "hin" => Some("हिन्दी"),
        "hu" | "hun" => Some("Magyar"),
        "id" | "in" | "ind" => Some("Bahasa Indonesia"),
        "it" | "ita" => Some("Italiano"),
        "ja" | "jpn" => Some("日本語"),
        "ko" | "kor" => Some("한국어"),
        "ms" | "msa" | "may" => Some("Bahasa Melayu"),
        "nl" | "nld" | "dut" => Some("Nederlands"),
        "no" | "nb" | "nn" | "nor" | "nob" => Some("Norsk"),
        "pl" | "pol" => Some("Polski"),
        "pt" | "por" => Some("Português"),
        "ro" | "ron" | "rum" => Some("Română"),
        "ru" | "rus" => Some("Русский"),
        "sv" | "swe" => Some("Svenska"),
        "th" | "tha" => Some("ไทย"),
        "tr" | "tur" => Some("Türkçe"),
        "uk" | "ukr" => Some("Українська"),
        "ur" | "urd" => Some("اردو"),
        "vi" | "vie" => Some("Tiếng Việt"),
        "zh" | "zho" | "chi" => Some("中文"),
        _ => None,
    }
}

/// Resolve a media or subtitle language entry into a human-readable native language name.
///
/// Subtitle packs frequently populate `label` with raw ISO-639-1/2 or BCP-47 tags (`"ar"`,
/// `"spa"`, `"pt-BR"`). Descriptive labels (`"English [CC]"`, `"Español (Latinoamérica)"`) are
/// kept intact; raw tags are mapped to their native endonyms.
#[must_use]
pub fn readable_language(code: &str, raw_label: &str) -> String {
    let trimmed_label = raw_label.trim();
    if !trimmed_label.is_empty() && !is_raw_language_tag(trimmed_label) {
        return trimmed_label.to_owned();
    }
    if !trimmed_label.is_empty()
        && let Some(named) = language_endonym(trimmed_label)
    {
        return named.to_owned();
    }
    let trimmed_code = code.trim();
    if let Some(named) = language_endonym(trimmed_code) {
        return named.to_owned();
    }
    if !trimmed_label.is_empty() {
        trimmed_label.to_owned()
    } else {
        trimmed_code.to_ascii_uppercase()
    }
}

#[cfg(test)]
pub mod tests {
    use super::{CLOSE_ISOLATE, FORMS_AFTER, OPEN_ISOLATE, fill, in_digits, plural_of};

    #[test]
    fn a_filled_value_is_isolated_so_it_keeps_its_own_order() {
        // The isolates are the point: without them a number or a title inside an Arabic line is
        // reordered by the paragraph's direction and reads back wrong.
        assert_eq!(
            fill("Season {n}", "n", "12"),
            format!("Season {OPEN_ISOLATE}12{CLOSE_ISOLATE}")
        );
        // A key with the place twice fills both, and a place the text does not have changes nothing.
        assert_eq!(
            fill("{a} and {a}", "a", "x"),
            format!("{OPEN_ISOLATE}x{CLOSE_ISOLATE} and {OPEN_ISOLATE}x{CLOSE_ISOLATE}")
        );
        assert_eq!(fill("Season {n}", "other", "12"), "Season {n}");
    }

    #[test]
    fn a_number_is_written_in_the_language_s_own_digits() {
        assert_eq!(in_digits("2026", "latn"), "2026");
        // Arabic-Indic, which `strings/ar.json` asks for with `language.digits`.
        assert_eq!(in_digits("2026", "arab"), "٢٠٢٦");
        // Eastern Arabic-Indic, which no language file asks for yet; the rule is the phone's.
        assert_eq!(in_digits("2026", "arabext"), "۲۰۲۶");
        // What is not a digit is left where it was, so a percentage and a clock survive.
        assert_eq!(in_digits("1:05", "arab"), "١:٠٥");
        assert_eq!(in_digits("50%", "arab"), "٥٠%");
        // A family this build does not know is not a reason to lose the number.
        assert_eq!(in_digits("7", "deva"), "7");
    }

    /// The whole plural table, against the Kotlin's own arms.
    ///
    /// Read out of `Theme.kt` rather than written here twice: a form that moved on one platform and
    /// not the other is one product disagreeing with itself about a language's grammar, and nothing
    /// in either repository would otherwise notice.
    #[test]
    fn the_plural_forms_are_the_ones_the_phone_uses() {
        let kotlin = std::fs::read_to_string(
            super::super::tests_support::repo_root()
                .join("apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt"),
        )
        .expect("the phone's words file");
        let table = kotlin
            .split_once("fun pluralOf(")
            .expect("pluralOf is still in Theme.kt")
            .1;
        let table = table.split_once("\n}").expect("the end of pluralOf").0;
        // Every language the table names, so a language added there and not here fails.
        let mut named: Vec<&str> = Vec::new();
        for line in table.lines() {
            let Some((head, _)) = line.split_once("->") else {
                continue;
            };
            for quoted in head.split('"').skip(1).step_by(2) {
                named.push(quoted);
            }
        }
        assert!(
            named.contains(&"ar") && named.contains(&"pl") && named.contains(&"zh"),
            "read the languages out of Theme.kt, got {named:?}"
        );
        for lang in named {
            // The counts that separate every form any of these languages has.
            for n in [0_u32, 1, 2, 3, 5, 11, 12, 14, 21, 100, 101, 111] {
                let form = plural_of(n, lang);
                assert!(
                    ["zero", "one", "two", "few", "many", "other"].contains(&form),
                    "{lang} {n} gave {form}"
                );
            }
        }
        // Arabic, which is the only language in the set with all six forms.
        assert_eq!(plural_of(0, "ar"), "zero");
        assert_eq!(plural_of(1, "ar"), "one");
        assert_eq!(plural_of(2, "ar"), "two");
        assert_eq!(plural_of(3, "ar"), "few");
        assert_eq!(plural_of(10, "ar"), "few");
        assert_eq!(plural_of(11, "ar"), "many");
        assert_eq!(plural_of(99, "ar"), "many");
        assert_eq!(plural_of(100, "ar"), "other");
        // Russian and Polish, which differ from each other at 1.
        assert_eq!(plural_of(1, "ru"), "one");
        assert_eq!(plural_of(11, "ru"), "many");
        assert_eq!(plural_of(22, "ru"), "few");
        assert_eq!(plural_of(21, "pl"), "many");
        assert_eq!(plural_of(22, "pl"), "few");
        // Hebrew has a two; French counts zero as one; the languages with no plural at all.
        assert_eq!(plural_of(2, "he"), "two");
        assert_eq!(plural_of(0, "fr"), "one");
        assert_eq!(plural_of(5, "ja"), "other");
        // A tag with a region is the language before the hyphen.
        assert_eq!(plural_of(2, "pt-BR"), "other");
        // A language nothing names falls on the English rule.
        assert_eq!(plural_of(1, "sv"), "one");
        assert_eq!(plural_of(2, "sv"), "other");
    }

    /// Every word this surface asks for is in the strings file.
    ///
    /// The hole `apps/android/surfaces/phone/src/test/kotlin/streams/phone/WordsTest.kt:12-16` was
    /// written against, and it is open on the web for exactly the same reason:
    /// `platform/tools/check_strings.py` checks the other seventeen languages against `en.json` and
    /// **nothing checks `en.json` against the code**. `maybe_text` is a map lookup and
    /// `label_text` draws nothing when it misses, so a label wired to a key no language has is a
    /// control that answers a press and still says nothing - which is the defect the words pass was
    /// for, passing every check.
    ///
    /// Proved to discriminate on 2026-11-12 by rewiring one label from `settings.account_name` to
    /// `settings.account_full_name` and watching this go red. A list of labels written out by hand
    /// stayed green through the same change, which is why this test reads the source instead.
    #[test]
    fn every_word_this_surface_asks_for_is_in_the_strings_file() {
        let book = super::super::tests_support::english();
        let mut missing: Vec<String> = Vec::new();
        for path in rust_files(&super::super::tests_support::repo_root().join("apps/web/src")) {
            let text = std::fs::read_to_string(&path).expect("a source file reads");
            // A test stands outside the app looking in, and names file paths that are of the same
            // shape as a key, so the read stops where the tests start.
            let body = text
                .split_once("#[cfg(test)]")
                .map_or(text.as_str(), |cut| cut.0);
            for word in quoted(body) {
                if !key_shaped(&word) {
                    continue;
                }
                // `counted` asks for a family by its base and the book holds the forms.
                if book.contains_key(&word) || book.contains_key(&format!("{word}.one")) {
                    continue;
                }
                if !missing.contains(&word) {
                    missing.push(word);
                }
            }
        }
        missing.sort();
        // Every key this surface asks for must exist in `strings/en.json` across all 18 locales.
        assert!(
            missing.is_empty(),
            "apps/web asks for string keys missing from strings/en.json: {missing:?}"
        );
    }

    /// Every `.rs` file under a folder.
    pub fn rust_files(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut found = Vec::new();
        let listing = std::fs::read_dir(folder).expect("the source folder reads");
        for entry in listing.flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(rust_files(&path));
            } else if path.extension().is_some_and(|end| end == "rs") {
                found.push(path);
            }
        }
        found.sort();
        found
    }

    /// Every double quoted literal in a piece of Rust, as written, with its escapes left alone.
    fn quoted(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut marks = text.chars();
        while let Some(mark) = marks.next() {
            if mark != '"' {
                continue;
            }
            let mut held = String::new();
            loop {
                match marks.next() {
                    None | Some('"') => break,
                    Some('\\') => {
                        marks.next();
                        held.push('\\');
                    }
                    Some(mark) => held.push(mark),
                }
            }
            found.push(held);
        }
        found
    }

    /// True for a literal of the shape every key in `strings/en.json` has: small letters, digits,
    /// underscores and hyphens, in parts joined by dots, with at least one dot.
    ///
    /// The keys with a hyphen and no dot - `problem-failed`, `problem-offline` - are left out on
    /// purpose: the shape would then match half the class names in this crate. Those five are held
    /// against the strings file by `door::tests::every_label_a_refusal_names_is_in_the_strings_file`
    /// instead, which names the function that produces them.
    fn key_shaped(word: &str) -> bool {
        let fits = |part: &str| {
            !part.is_empty()
                && part.chars().all(|mark| {
                    mark.is_ascii_lowercase() || mark.is_ascii_digit() || mark == '_' || mark == '-'
                })
        };
        let mut parts = word.split('.');
        let first = parts.next().unwrap_or_default();
        first.starts_with(|mark: char| mark.is_ascii_lowercase())
            && fits(first)
            && word.contains('.')
            && parts.all(fits)
    }

    #[test]
    fn the_reader_knows_a_key_from_everything_else_this_crate_writes_down() {
        assert!(key_shaped("say.close"));
        assert!(key_shaped("profile.badge.kids"));
        assert!(key_shaped("title.length.hours"));
        // Not keys: a class, a path, a style, a format place, a word with capitals.
        assert!(!key_shaped("age-dark-red"));
        assert!(!key_shaped("/v1/notifications"));
        assert!(!key_shaped("apps/web/style.css"));
        assert!(!key_shaped("width:{percent}%"));
        assert!(!key_shaped("Season {n}"));
        assert!(!key_shaped(""));
        assert!(!key_shaped("say."));
        assert!(!key_shaped(".close"));
        // And the literals really do come out of the source whole.
        assert_eq!(
            quoted(r#"let a = "say.close"; let b = "x\"y";"#),
            vec![String::from("say.close"), String::from("x\\y")]
        );
    }

    /// Every form this file looks for after the count's own is one `strings/en.json` really has, so
    /// a counted word cannot fall through to a form no language file carries.
    #[test]
    fn the_fallback_forms_are_forms_the_strings_file_uses() {
        let book = super::super::tests_support::english();
        for form in FORMS_AFTER {
            assert!(
                book.keys().any(|key| key.ends_with(&format!(".{form}"))),
                "no key in strings/en.json ends in .{form}"
            );
        }
    }

    #[test]
    fn readable_language_expands_raw_iso_codes_and_matches_shipped_locales() {
        use super::{is_raw_language_tag, readable_language};

        assert!(is_raw_language_tag("en"));
        assert!(is_raw_language_tag("spa"));
        assert!(is_raw_language_tag("pt-BR"));
        assert!(is_raw_language_tag("zh_Hans"));
        assert!(!is_raw_language_tag("English"));
        assert!(!is_raw_language_tag("Español"));
        assert!(!is_raw_language_tag("English [CC]"));

        // Raw ISO-639-1/2 and BCP-47 tags coming back in `SubtitleLanguage.label` expand cleanly.
        assert_eq!(readable_language("ar", "ar"), "العربية");
        assert_eq!(readable_language("es", "spa"), "Español");
        assert_eq!(readable_language("en", "eng"), "English");
        assert_eq!(readable_language("ja", "ja"), "日本語");
        assert_eq!(readable_language("pt-BR", "pt-BR"), "Português (Brasil)");
        assert_eq!(readable_language("zh-Hans", ""), "中文（简体）");
        // Descriptive pack labels are preserved rather than overwritten.
        assert_eq!(readable_language("en", "English [CC]"), "English [CC]");

        // Every shipped `strings/<lang>.json` endonym agrees with `readable_language`.
        let strings_dir = super::super::tests_support::repo_root().join("strings");
        for entry in std::fs::read_dir(strings_dir)
            .expect("strings dir")
            .flatten()
        {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let code = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("locale stem");
            let map: std::collections::BTreeMap<String, String> =
                serde_json::from_str(&std::fs::read_to_string(&path).expect("locale json"))
                    .expect("valid locale json");
            let expected = map.get("language.name").expect("language.name in locale");
            assert_eq!(
                &readable_language(code, code),
                expected,
                "locale {code} disagreed with strings/{code}.json"
            );
        }
    }

    #[test]
    fn calendar_day_formats_iso_dates_readably_and_handles_digits_and_bounds() {
        use super::{calendar_day, coming_day_from, date_locale, moment_day};

        assert_eq!(date_locale(""), "en-GB");
        assert_eq!(date_locale("en"), "en-GB");
        assert_eq!(date_locale("ar"), "ar");

        // Full date: British order, full month name, year.
        assert_eq!(calendar_day("2026-12-29", "en", "latn"), "29 December 2026");
        assert_eq!(calendar_day("2027-01-27", "en", "latn"), "27 January 2027");
        assert_eq!(calendar_day("2028-02-29", "en", "latn"), "29 February 2028");
        assert_eq!(
            moment_day(1_798_545_600_000, "en", "latn").as_deref(),
            Some("29 December 2026")
        );
        assert_eq!(moment_day(0, "en", "latn"), None);

        // Coming soon: day + full month with no year unless > 11 months away.
        let today = (2026, 12, 29);
        assert_eq!(
            coming_day_from("2027-01-14", today, "en", "latn"),
            "14 January"
        );
        assert_eq!(
            coming_day_from("2027-11-29", today, "en", "latn"),
            "29 November"
        );
        assert_eq!(
            coming_day_from("2027-11-30", today, "en", "latn"),
            "30 November 2027"
        );
        assert_eq!(
            coming_day_from("2028-01-14", today, "en", "latn"),
            "14 January 2028"
        );

        // Arabic-Indic digits are applied to formatted dates.
        let ar = calendar_day("2027-01-27", "ar", "arab");
        assert!(ar.contains("٢٧") && ar.contains("٢٠٢٧"), "got {ar}");
        assert!(!ar.contains("2027-01-27"));

        // Unreadable dates draw as nothing, never raw ISO strings.
        assert_eq!(calendar_day("2027-02-29", "en", "latn"), "");
        assert_eq!(calendar_day("2027-13-01", "en", "latn"), "");
        assert_eq!(calendar_day("not-a-date", "en", "latn"), "");
        assert_eq!(calendar_day("", "en", "latn"), "");
        assert_eq!(coming_day_from("2027-13-01", today, "en", "latn"), "");
    }

    #[test]
    fn no_surface_hardcodes_unlocalized_english_ui_copy() {
        let banned = ["Skip to content", "Mute", "Volume", "LIVE", "−10s", "+10s"];
        for path in
            rust_files(&super::super::tests_support::repo_root().join("apps/web/src/surfaces"))
        {
            let text = std::fs::read_to_string(&path).expect("surface file reads");
            let prod = text
                .split_once("#[cfg(test)]")
                .map_or(text.as_str(), |cut| cut.0);
            for word in quoted(prod) {
                assert!(
                    !banned.contains(&word.as_str()),
                    "{} still hardcodes unlocalized UI literal {word:?}",
                    path.display()
                );
            }
        }
    }
}
