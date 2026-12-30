//! Age certificates parsed from catalog JSON into ranks and codes.
//!
//! A certificate is a fact only in the country that gave it: `A` is for everyone in Norway, for
//! adults in India, and `M` is 15 in Australia. So each country has its own words, and a word its
//! country does not use counts as no certificate.

/// The real GB rank (1 to 5) and US code of a certificates column, each 0 when the country has none that is a rating.
pub fn cert_codes(certs: Option<&str>) -> (u8, u8) {
    let Some(text) = certs else { return (0, 0) };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return (0, 0);
    };
    let get = |c: &str| {
        v.get(c)
            .and_then(|x| x.as_str())
            .map(|s| s.trim().to_ascii_uppercase())
    };
    let gb = match get("GB").as_deref() {
        Some("U") | Some("UC") => 1,
        Some("PG") => 2,
        Some("12") | Some("12A") => 3,
        Some("15") => 4,
        Some("18") | Some("R18") => 5,
        _ => 0,
    };
    let us = match get("US").as_deref() {
        Some("G") => 1,
        Some("PG") => 2,
        Some("PG-13") => 3,
        Some("R") => 4,
        Some("NC-17") => 5,
        Some("TV-Y") => 6,
        Some("TV-Y7") | Some("TV-Y7-FV") => 7,
        Some("TV-G") => 8,
        Some("TV-PG") => 9,
        Some("TV-14") => 10,
        Some("TV-MA") => 11,
        _ => 0,
    };
    (gb, us)
}

/// What a rating board says about a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Says {
    /// Meant for viewers of this age and older. 0 is everyone.
    From(u8),
    /// Open to everyone, with advice to a parent of a child under this age. It limits a title that
    /// has no other certificate, and does not overrule a board that rated it for children.
    Advice(u8),
}

/// Words of the boards whose certificates are not plain ages.
fn special(country: &str, word: &str) -> Option<Says> {
    use Says::{Advice, From};
    Some(match (country, word) {
        ("GB", "U" | "UC") => From(0),
        ("GB" | "IE", "PG") => From(8),
        ("GB", "R18") => From(18),
        ("US" | "PR" | "VI", "G" | "TV-G" | "TV-Y") => From(0),
        ("US" | "PR" | "VI", "PG" | "TV-PG" | "TV-Y7" | "TV-Y7-FV") => From(8),
        ("US" | "PR" | "VI", "PG-13") => From(13),
        ("US" | "PR" | "VI", "TV-14") => From(14),
        ("US" | "PR" | "VI", "R" | "TV-MA" | "NC-17") => From(17),
        ("AU", "G" | "P" | "C") => From(0),
        ("AU" | "NZ" | "CA" | "ZA" | "PH" | "SG", "PG") => From(8),
        ("AU" | "NZ", "M") => From(15),
        ("AU", "X 18+" | "RC") => From(18),
        ("NZ" | "PH", "R") => From(18),
        ("NZ" | "CA" | "IE" | "PH" | "SG" | "JP", "G") => From(0),
        ("CA", "C") => From(0),
        ("CA", "R" | "A") => From(18),
        ("BR", "L") | ("AR", "ATP") => From(0),
        ("AR", "C") => From(18),
        ("MX", "AA" | "A") => From(0),
        ("MX", "B") => From(12),
        ("MX", "C" | "D") => From(18),
        ("CL", "TE" | "I" | "F") => From(0),
        ("FR", "U" | "TP") | ("BE" | "NL" | "PL", "AL") => From(0),
        ("DK", "A") | ("NO", "A") | ("AT", "AA") | ("FI", "S") | ("SE", "BTL") => From(0),
        ("ES", "A" | "AI" | "APTA" | "TP" | "ERI") => From(0),
        ("ES", "X") => From(18),
        ("PT", "PÚBLICOS" | "T") | ("IT", "T") | ("GR", "K") | ("LV" | "SK" | "CZ", "U") => {
            From(0)
        }
        ("IT", "BA") | ("RO", "AP") => From(8),
        ("RO", "IC") => From(18),
        ("HU", "KN" | "CHILDREN") | ("LT", "V") | ("LU", "A" | "TOUS") => From(0),
        ("HU", "X") | ("LT", "S") => From(18),
        ("BG", "A" | "B") | ("CH", "0") => From(0),
        ("BG", "C") => From(12),
        ("BG", "D") => From(16),
        ("BG", "X") => From(18),
        ("IL", "ALL" | "E" | "G") | ("ZA", "A" | "ALL") => From(0),
        ("ZA", "XX") => From(18),
        ("IN", "U") | ("MY", "U") | ("KR", "ALL") | ("HK", "I") | ("MO", "A") => From(0),
        ("IN", "UA") => Advice(12),
        ("IN", "A" | "S") => From(18),
        ("JP", "PG12") => Advice(12),
        ("KR", "RESTRICTED SCREENING") | ("PH", "X") => From(18),
        ("PH", "SPG") => From(13),
        ("HK", "IIA") => From(8),
        ("HK", "IIB") => From(15),
        ("HK", "III") => From(18),
        ("MO", "B") => From(13),
        ("MO", "C") => From(16),
        ("MO", "D") => From(18),
        ("SG", "R21") => From(18),
        ("ID", "SU" | "P") => From(0),
        ("ID", "A") => From(7),
        ("ID", "R") => From(13),
        ("ID", "D") => From(18),
        ("TH", "P" | "G" | "ส" | "ท") => From(0),
        ("TH", "BANNED") => From(18),
        ("TR", w) if w.starts_with("GENEL") => From(0),
        _ => return None,
    })
}

/// Countries whose other certificates carry the age in the word: `12`, `16+`, `FSK 6`, `K-12`,
/// `M/12`, `VM14`, `Från 7 år`.
const AGE_IN_WORD: [&str; 46] = [
    "AR", "AT", "AU", "BE", "BG", "BR", "CA", "CH", "CL", "CZ", "DE", "DK", "ES", "FI", "FR", "GB",
    "GR", "HU", "ID", "IE", "IL", "IN", "IT", "JP", "KR", "LT", "LU", "LV", "MA", "MX", "MY", "NL",
    "NO", "NZ", "PH", "PL", "PT", "RO", "RU", "SE", "SG", "SK", "TH", "TR", "TW", "UA",
];

fn board(country: &str, word: &str) -> Option<Says> {
    let word = word.trim().to_uppercase();
    if let Some(says) = special(country, &word) {
        return Some(says);
    }
    if country != "ZA" && !AGE_IN_WORD.contains(&country) {
        return None;
    }
    // the first number of the word is the age, in a range such as `10-12PG` too
    let digits: String = word
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    let age: u8 = digits.parse().ok()?;
    (age <= 21).then_some(Says::From(age.min(18)))
}

/// The ten boards that rate the most titles, each three in ten or more of the 900 titles with five
/// certificates in a sample of 8,000 (2026-12-29). What one of them keeps from children is kept
/// from them. The entries of the others are fewer and typed in by hand, and slip more often.
const LARGE: [&str; 10] = ["US", "GB", "DE", "FR", "BR", "ES", "AU", "KR", "IE", "NL"];

/// Boards that call many grown-up titles fit for everyone: of titles the other boards give a 12 or
/// more, India 18 percent, France 24, Japan 44, Italy 48, the Philippines 53, and the rest 15 or
/// less. Alone, their word for everyone says only that nobody was kept out.
const LENIENT: [&str; 5] = ["IN", "FR", "JP", "IT", "PH"];

/// An age on the British scale: 1 everyone, 2 PG, 3 12, 4 15, 5 18. A limit between two steps goes
/// to the older one, so an 18 is never offered as a 15, nor a 16.
fn rank_of_age(age: u8) -> u8 {
    match age {
        0..=5 => 1,
        6..=9 => 2,
        10..=13 => 3,
        14..=15 => 4,
        _ => 5,
    }
}

fn held(certs: Option<&str>) -> Vec<(String, Says)> {
    let Some(serde_json::Value::Object(held)) =
        certs.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
    else {
        return Vec::new();
    };
    held.into_iter()
        .filter_map(|(country, word)| {
            let says = board(&country, word.as_str()?)?;
            Some((country, says))
        })
        .collect()
}

/// Age rank of a title from the certificates column (a JSON object of country to certificate), on
/// the British scale. The British certificate wins, then the American one, then the strictest of
/// the other boards. When only lenient boards spoke and none kept anybody out, it counts as a 12.
/// 0 when no board of any country rated it.
pub fn cert_rank(certs: Option<&str>) -> u8 {
    let held = held(certs);
    let rank = |says: &Says| match says {
        Says::From(age) | Says::Advice(age) => rank_of_age(*age),
    };
    ["GB", "US"]
        .iter()
        .find_map(|lead| held.iter().find(|(country, _)| country == lead))
        .map(|(_, says)| rank(says))
        .or_else(|| {
            let strictest = held.iter().map(|(_, says)| rank(says)).max()?;
            let firm = held.iter().any(|(c, _)| !LENIENT.contains(&c.as_str()));
            Some(if firm { strictest } else { strictest.max(3) })
        })
        .unwrap_or(0)
}

/// Keyword of a title only lenient boards spoke for. Its rank is a precaution, so no age is shown.
pub const UNSURE_AGE: &str = "age:unsure";

/// Whether only lenient boards spoke, and none of them kept anybody out.
pub fn age_is_unsure(certs: Option<&str>) -> bool {
    let held = held(certs);
    !held.is_empty()
        && held.iter().all(|(country, says)| {
            LENIENT.contains(&country.as_str())
                && matches!(says, Says::From(age) if rank_of_age(*age) < 3)
        })
}

/// Whether the boards together keep a title from children: any of them says 15 or older, a large
/// one says 12 or older, or small ones do and are not alone in it. One small board against three or
/// more others is taken for a slip.
fn kept_from_children(held: &[(String, Says)]) -> bool {
    let older = |least: u8| {
        held.iter()
            .filter(move |(_, says)| matches!(says, Says::From(age) if *age >= least))
    };
    let small = older(12).count();
    older(15).next().is_some()
        || older(12).any(|(country, _)| LARGE.contains(&country.as_str()))
        || (small == 1 && held.len() < 4)
        || (small >= 2 && small * 5 >= held.len())
}

/// The rank that limits a profile. As [`cert_rank`], except that a title it would show to a child
/// counts as a 12 when the boards together keep it from children.
pub fn limit_rank(certs: Option<&str>) -> u8 {
    let rank = cert_rank(certs);
    if (1..3).contains(&rank) && kept_from_children(&held(certs)) {
        3
    } else {
        rank
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(text: &str) -> u8 {
        limit_rank(Some(text))
    }

    #[test]
    fn the_british_certificate_leads_then_the_american_one() {
        assert_eq!(rank(r#"{"GB":"12A","US":"R","DE":"16"}"#), 3);
        assert_eq!(rank(r#"{"US":"TV-14"}"#), 4);
        assert_eq!(rank(r#"{"US":"R"}"#), 5);
        assert_eq!(rank(r#"{"GB":"U"}"#), 1);
        assert_eq!(rank(r#"{"US":"TV-Y7"}"#), 2);
    }

    #[test]
    fn a_title_rated_only_elsewhere_takes_the_strictest_board() {
        assert_eq!(rank(r#"{"DE":"0"}"#), 1);
        assert_eq!(rank(r#"{"DE":"6","FR":"TP"}"#), 2);
        assert_eq!(rank(r#"{"KR":"ALL","TW":"12+"}"#), 3);
        assert_eq!(rank(r#"{"BR":"14"}"#), 4);
        // a 16 is above a 15 limit
        assert_eq!(rank(r#"{"DE":"16"}"#), 5);
        assert_eq!(rank(r#"{"SE":"Från 7 år"}"#), 2);
        assert_eq!(rank(r#"{"TR":"Genel İzleyici Kitlesi"}"#), 1);
        assert_eq!(rank(r#"{"PT":"M/12"}"#), 3);
        assert_eq!(rank(r#"{"IT":"VM14"}"#), 4);
        assert_eq!(rank(r#"{"ZA":"7-9PG"}"#), 2);
    }

    #[test]
    fn a_letter_means_what_its_own_country_says() {
        assert_eq!(rank(r#"{"NO":"A"}"#), 1);
        assert_eq!(rank(r#"{"IN":"A"}"#), 5);
        assert_eq!(rank(r#"{"AU":"M"}"#), 4);
        assert_eq!(rank(r#"{"LT":"S"}"#), 5);
        assert_eq!(rank(r#"{"FI":"S"}"#), 1);
        assert_eq!(rank(r#"{"MX":"B"}"#), 3);
        assert_eq!(rank(r#"{"BG":"B"}"#), 1);
    }

    #[test]
    fn a_word_no_board_uses_is_no_certificate() {
        for text in [
            r#"{"US":"NR"}"#,
            r#"{"DE":"Unrated"}"#,
            r#"{"CL":"UR"}"#,
            r#"{"KR":"Exempt"}"#,
            r#"{"XX":"12"}"#,
            r#"{"GB":""}"#,
            r#"{"DE":"99"}"#,
            "[]",
            "not json",
        ] {
            assert_eq!(rank(text), 0, "{text}");
        }
        assert_eq!(cert_rank(None), 0);
    }

    #[test]
    fn a_large_board_or_a_15_keeps_a_title_from_children() {
        assert_eq!(rank(r#"{"GB":"PG","DE":"12"}"#), 3);
        assert_eq!(rank(r#"{"US":"G","KR":"15"}"#), 3);
        assert_eq!(rank(r#"{"GB":"U","US":"PG-13"}"#), 3);
        assert_eq!(rank(r#"{"GB":"PG","DE":"6","FR":"TP"}"#), 2);
        // a 15 anywhere, however many others say otherwise
        let mild = r#""GB":"PG","US":"PG","DE":"6","NL":"6","FR":"TP","ES":"A""#;
        assert_eq!(rank(&format!(r#"{{{mild},"JP":"R15+"}}"#)), 3);
        // advice to a parent does not overrule a board that rated the title for children
        assert_eq!(rank(r#"{"GB":"PG","JP":"PG12","IN":"UA"}"#), 2);
        assert_eq!(rank(r#"{"IN":"UA"}"#), 3);
    }

    #[test]
    fn a_small_board_alone_against_many_is_a_slip_and_a_fifth_of_them_is_not() {
        let mild = r#""GB":"PG","US":"PG","DE":"6","NL":"6","FR":"TP","ES":"A""#;
        assert_eq!(rank(&format!(r#"{{{mild},"HU":"12"}}"#)), 2);
        assert_eq!(rank(&format!(r#"{{{mild},"HU":"12","PL":"12"}}"#)), 3);
        assert_eq!(rank(r#"{"GB":"PG","HU":"12"}"#), 3);
    }

    #[test]
    fn a_lenient_board_alone_does_not_open_a_title_to_children() {
        assert_eq!(rank(r#"{"IT":"T"}"#), 3);
        assert_eq!(rank(r#"{"JP":"G","FR":"U"}"#), 3);
        assert!(age_is_unsure(Some(r#"{"JP":"G","FR":"U"}"#)));
        assert!(!age_is_unsure(Some(r#"{"FR":"U","DE":"0"}"#)));
        assert!(!age_is_unsure(Some(r#"{"FR":"16"}"#)) && !age_is_unsure(None));
        assert_eq!(rank(r#"{"FR":"16"}"#), 5);
        assert_eq!(rank(r#"{"FR":"U","DE":"0"}"#), 1);
        assert_eq!(rank(r#"{"FR":"U","US":"G"}"#), 1);
    }
}
