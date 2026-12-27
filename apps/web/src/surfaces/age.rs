//! The maturity ticket: a title's age mark, drawn as a cinema ticket.
//!
//! The server decides both halves of a mark, its label and its tone
//! (`server/crates/server-rules/src/age.rs`), because it knows which system the viewer reads and
//! which certificates the title really holds. So a tone that arrives is painted as it arrived and
//! is never worked out again here: Israel's `16+` and a neutral `16+` read the same and are not the
//! same rank.
//!
//! A label is ranked here only when no readable tone came with it, which is a tone newer than this
//! build. What is not on the published list is not rated: nothing is guessed, and nothing is turned
//! into a certificate of another system. The colours are not in this file. They are the eight pairs
//! in `style.css`, and the tests below read them from there.

use contract::screen::{AgeMark, AgeTone};
use leptos::prelude::*;

/// The class an age mark wears, from its tone. It names the pair of colours in the style sheet.
pub(super) fn age_tone(tone: AgeTone) -> &'static str {
    match tone {
        AgeTone::Green => "age-green",
        AgeTone::Yellow => "age-yellow",
        AgeTone::Orange => "age-orange",
        AgeTone::Pink => "age-pink",
        AgeTone::Red => "age-red",
        AgeTone::DarkRed => "age-dark-red",
        AgeTone::Blue => "age-blue",
        _ => "age-grey",
    }
}

/// The tone of a published label that came without one. The British certificates, the American
/// ones for films and for series, and the neutral ages a title gets when it holds neither.
/// Everything else is grey, which is what "not rated" wears.
fn tone_of_label(label: &str) -> AgeTone {
    match label.trim().to_ascii_uppercase().as_str() {
        "U" | "G" | "TV-Y" | "TV-G" | "ALL" => AgeTone::Green,
        "PG" | "TV-PG" | "TV-Y7" | "TV-Y7-FV" | "8+" => AgeTone::Yellow,
        "12" | "12A" | "PG-13" | "TV-14" | "12+" => AgeTone::Orange,
        "15" | "15+" => AgeTone::Pink,
        "18" | "R" | "TV-MA" | "16+" | "18+" => AgeTone::Red,
        "NC-17" => AgeTone::DarkRed,
        "R18" => AgeTone::Blue,
        _ => AgeTone::Grey,
    }
}

/// The tone a mark is painted in: the server's, or its label's where this build cannot read it.
fn tone_of(mark: &AgeMark) -> AgeTone {
    match mark.tone {
        AgeTone::Unknown => tone_of_label(&mark.label),
        known => known,
    }
}

/// One mark as a ticket. The outer box carries the thin dark rim, because the notches are a mask
/// and a mask would cut a shadow drawn on the same box.
///
/// Its direction is fixed: a label is a mark and not a sentence, so `12+` keeps its sign on the
/// right on a page that runs right to left.
#[component]
pub(super) fn AgeTicket(mark: AgeMark) -> impl IntoView {
    let tone = age_tone(tone_of(&mark));
    view! {
        <span class=format!("age {tone}")>
            <span class="age-ticket" dir="ltr">{mark.label}</span>
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::{age_tone, tone_of, tone_of_label};
    use crate::surfaces::tests_support::{source, without_css_comments};
    use contract::screen::{AgeMark, AgeTone};

    /// The palette as it was approved: the tone, its fill, and the ink on it.
    const PALETTE: [(AgeTone, &str, &str); 8] = [
        (AgeTone::Green, "#00a826", "#0b0b0c"),
        (AgeTone::Yellow, "#f5a800", "#0b0b0c"),
        (AgeTone::Orange, "#f05a1a", "#0b0b0c"),
        (AgeTone::Pink, "#eb287f", "#0b0b0c"),
        (AgeTone::Red, "#dc1420", "#ffffff"),
        (AgeTone::DarkRed, "#7f1d1d", "#ffffff"),
        (AgeTone::Blue, "#0060cf", "#ffffff"),
        (AgeTone::Grey, "#6b6b72", "#ffffff"),
    ];

    /// The body of the one top-level rule for `.class` in the style sheet, comments left out.
    fn rule(class: &str) -> String {
        let css = format!("\n{}", without_css_comments(&source("apps/web/style.css")));
        let opening = format!("\n.{class} {{");
        let mut found = css.split(opening.as_str()).skip(1);
        let body = found
            .next()
            .unwrap_or_else(|| panic!("the style sheet has no rule for .{class}"));
        assert!(found.next().is_none(), "two rules paint .{class}");
        body.split('}').next().expect("a rule closes").to_owned()
    }

    /// One declaration of a rule.
    fn value(body: &str, name: &str) -> String {
        body.split(';')
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| key.trim() == name)
            .unwrap_or_else(|| panic!("no {name} in {body}"))
            .1
            .trim()
            .to_owned()
    }

    /// Relative luminance, WCAG 2.2.
    fn luminance(hex: &str) -> f64 {
        assert_eq!(hex.len(), 7, "{hex} is not #rrggbb");
        let part = |at: usize| {
            let held = u8::from_str_radix(&hex[at..at + 2], 16).expect("a hex colour");
            let share = f64::from(held) / 255.0;
            if share <= 0.04045 {
                share / 12.92
            } else {
                ((share + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    fn contrast(one: &str, other: &str) -> f64 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// The arithmetic itself, held to WCAG's own two ends, so the test below cannot pass on a
    /// formula that answers high for everything.
    #[test]
    fn the_contrast_formula_is_wcags() {
        assert!((contrast("#000000", "#ffffff") - 21.0).abs() < 0.001);
        assert!((contrast("#777777", "#ffffff") - 4.48).abs() < 0.01);
        assert!((contrast("#dc1420", "#dc1420") - 1.0).abs() < 0.001);
    }

    /// Read out of the style sheet that ships, so a colour changed there is what is measured here.
    #[test]
    fn every_ticket_in_the_style_sheet_is_the_approved_pair_and_reads_at_aa() {
        for (tone, fill, ink) in PALETTE {
            let body = rule(age_tone(tone));
            let drawn = (value(&body, "--age-bg"), value(&body, "--age-fg"));
            assert_eq!(drawn, (fill.to_owned(), ink.to_owned()), "{tone:?}");
            let measured = contrast(&drawn.0, &drawn.1);
            assert!(measured >= 4.5, "{tone:?} reads at {measured:.2}");
        }
    }

    /// One look across the two apps: the android surfaces carry the same eight pairs.
    #[test]
    fn android_paints_the_same_eight_pairs() {
        let kotlin =
            source("apps/android/surfaces/shared/src/main/kotlin/streams/shared/AgeInk.kt");
        for (tone, fill, ink) in PALETTE {
            let argb = |hex: &str| format!("0xFF{}.toInt()", hex[1..].to_uppercase());
            let pair = format!("({}, {})", argb(fill), argb(ink));
            assert!(
                kotlin.contains(&pair),
                "AgeInk.kt has no {pair} for {tone:?}"
            );
        }
    }

    #[test]
    fn every_published_label_has_its_rank() {
        for (tone, labels) in [
            (AgeTone::Green, &["U", "G", "TV-Y", "TV-G", "All"][..]),
            (AgeTone::Yellow, &["PG", "TV-PG", "TV-Y7", "TV-Y7-FV", "8+"]),
            (AgeTone::Orange, &["12", "12A", "PG-13", "TV-14", "12+"]),
            (AgeTone::Pink, &["15", "15+"]),
            (AgeTone::Red, &["18", "R", "TV-MA", "18+", "16+"]),
            (AgeTone::DarkRed, &["NC-17"]),
            (AgeTone::Blue, &["R18"]),
            (AgeTone::Grey, &["NR"]),
        ] {
            for label in labels {
                assert_eq!(tone_of_label(label), tone, "{label}");
            }
        }
        // As written by hand in a source, too.
        assert_eq!(tone_of_label(" tv-ma "), AgeTone::Red);
    }

    /// A word that only looks like a certificate is not rated. It is never the nearest one.
    #[test]
    fn a_label_nobody_published_is_not_rated() {
        for label in [
            "", " ", "X", "Unrated", "17", "1", "R 18", "PG13", "TV", "FSK 16",
        ] {
            assert_eq!(tone_of_label(label), AgeTone::Grey, "{label:?}");
        }
    }

    /// The server's tone stands, even where the same label would rank otherwise on its own.
    #[test]
    fn the_servers_tone_is_never_worked_out_again() {
        let mark = |label: &str, tone| AgeMark {
            label: label.to_owned(),
            tone,
        };
        // Israel's 16+ is the fourth band there (`server-rules/src/age.rs`).
        assert_eq!(tone_of(&mark("16+", AgeTone::Pink)), AgeTone::Pink);
        assert_eq!(tone_of(&mark("FSK 16", AgeTone::Pink)), AgeTone::Pink);
        assert_eq!(tone_of(&mark("18", AgeTone::Grey)), AgeTone::Grey);
        // Only a tone this build cannot read falls back on the label.
        assert_eq!(tone_of(&mark("PG-13", AgeTone::Unknown)), AgeTone::Orange);
        assert_eq!(tone_of(&mark("FSK 16", AgeTone::Unknown)), AgeTone::Grey);
    }

    /// The ticket's shape, as measured on the design it carries over.
    #[test]
    fn the_ticket_keeps_its_shape() {
        let ticket = rule("age-ticket");
        assert_eq!(value(&ticket, "min-width"), "2.4em");
        assert_eq!(value(&ticket, "height"), "1.7em");
        assert_eq!(value(&ticket, "border-radius"), "2px");
        // The notch is .28em, and nothing at all under 12 px, where it cannot be read.
        assert_eq!(
            value(&ticket, "--notch"),
            "min(0.28em, max(0px, (1em - 11.99px) * 999))"
        );
        // One notch on each short side, cut out rather than painted over.
        let mask = value(&ticket, "mask");
        assert!(mask.contains("at 0 50%") && mask.contains("at 100% 50%"));
        // Both cover the whole box, so there is no join for a hairline to show through.
        assert!(!mask.contains("no-repeat") && !mask.contains(" / "));
        assert_eq!(value(&ticket, "mask-composite"), "intersect");
        assert!(!value(&rule("age"), "filter").is_empty(), "no dark rim");
    }
}
