//! The width a page has to work with, by class, never by device name.
//!
//! The phone's `apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/Sizes.kt`, number for
//! number: the two breakpoints at `Sizes.kt:18-19` and the three margins at `Sizes.kt:26-30`. That
//! file says "These equal Sizes.swift" and the preservation table of note 215 names the margins as
//! a thing that must not be lost, so this is the third copy and the tests below hold all three
//! together.
//!
//! A CSS pixel is read as a dp here, which is what the rest of this crate already does: `host.rs`
//! compares a viewport in CSS pixels against the same 600 the phone compares a width in dp
//! against. It holds because a mobile browser's layout viewport under `width=device-width` is the
//! screen in dp - the page's own `index.html` asks for exactly that - and it is stated here rather
//! than left as a coincidence between two files.

/// Where a window stops being compact and where it stops being medium. `Sizes.kt:18-19`.
const COMPACT_UNDER: f64 = 600.0;
const MEDIUM_UNDER: f64 = 840.0;

/// The side margin of a page and the width each one starts at: the phone's 12 (`Sizes.kt:26`), which
/// is the row's own measured gutter, and from the first step the margins `reference/netflix-on-the-web.md`
/// states a row for. The desktop window and the Mac draw the same three.
///
/// Stated for the checks and not for the running page: the browser draws this from `style.css`'s
/// `--edge`, and the tests below are what holds the two together.
#[cfg(test)]
pub const EDGES: [(f64, f64); 4] = [(0.0, 12.0), (600.0, 36.0), (1280.0, 48.0), (1600.0, 60.0)];

/// The side margin of a page in a window this wide.
#[cfg(test)]
#[must_use]
pub fn page_edge(wide: f64) -> f64 {
    EDGES
        .into_iter()
        .rev()
        .find(|(from, _)| wide >= *from)
        .map_or(EDGES[0].1, |(_, edge)| edge)
}

/// The class of a window, as the phone names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthClass {
    Compact,
    Medium,
    Expanded,
}

impl WidthClass {
    /// The class of a window this wide, in CSS pixels. `Sizes.kt:15-22`.
    #[must_use]
    pub fn of(wide: f64) -> Self {
        if wide < COMPACT_UNDER {
            Self::Compact
        } else if wide < MEDIUM_UNDER {
            Self::Medium
        } else {
            Self::Expanded
        }
    }

    /// The word the contract's `Form` is named by for this class.
    ///
    /// The core keys its idle limit before the profile gate asks again on this one word
    /// (`platform/core/src/gate.rs:15-16`: two hours on a phone, forty minutes otherwise), so the
    /// class and the form are read off one pair of breakpoints rather than two that can drift. They
    /// did drift: this crate held 600 and 1024 against the phone's 600 and 840, and a window of
    /// exactly 600 was a phone here and medium there.
    #[cfg(test)]
    #[must_use]
    pub const fn form(self) -> &'static str {
        match self {
            Self::Compact => "phone",
            Self::Medium => "tablet",
            Self::Expanded => "desktop",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{COMPACT_UNDER, EDGES, MEDIUM_UNDER, WidthClass, page_edge};
    use crate::surfaces::tests_support::{numbers, source};

    const PHONE_SIZES: &str =
        "apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/Sizes.kt";

    #[test]
    fn a_window_is_in_the_class_its_width_puts_it_in() {
        assert_eq!(WidthClass::of(390.0), WidthClass::Compact);
        assert_eq!(WidthClass::of(599.0), WidthClass::Compact);
        // Exactly the breakpoint is the next class up, as `wide < 600` is on the phone.
        assert_eq!(WidthClass::of(600.0), WidthClass::Medium);
        assert_eq!(WidthClass::of(839.0), WidthClass::Medium);
        assert_eq!(WidthClass::of(840.0), WidthClass::Expanded);
        assert_eq!(WidthClass::of(1440.0), WidthClass::Expanded);
        // A width a browser would not give reads as the class with the shortest idle limit, which
        // is what `host.rs` relies on: an unknown device is never left open longer than a known one.
        assert_eq!(WidthClass::of(f64::INFINITY), WidthClass::Expanded);
    }

    /// The two breakpoints and the narrow margin are the phone's, read out of the phone's own file.
    ///
    /// The whole point of this test. `Sizes.kt:9` claims "These equal Sizes.swift" and
    /// `NumbersTest.kt:294` is the check of that claim; nothing tied the web to either, so the web
    /// drew a 48 pixel page edge from the brand's gutter and a 16 pixel one under 720, neither of
    /// which is any measurement of anything.
    #[test]
    fn the_breakpoints_and_the_narrow_margin_are_the_phone_s() {
        let kotlin = source(PHONE_SIZES);
        assert!(
            kotlin.contains("These equal Sizes.swift"),
            "the claim this test is the web's half of has gone from Sizes.kt"
        );
        let breaks = numbers(
            &[
                "wide < ",
                " -> WidthClass.COMPACT wide < ",
                " -> WidthClass.MEDIUM",
            ],
            &kotlin,
            "the phone's breakpoints",
        );
        assert_eq!(breaks, vec![COMPACT_UNDER, MEDIUM_UNDER]);
        let page_edge_body = kotlin
            .split_once("fun pageEdge()")
            .expect("pageEdge is still in Sizes.kt")
            .1
            .split_once("\n}")
            .expect("end of pageEdge")
            .0;
        let margins = numbers(
            &[
                "WidthClass.COMPACT -> ",
                " WidthClass.MEDIUM -> ",
                " WidthClass.EXPANDED -> ",
                "",
            ],
            page_edge_body,
            "the phone's page margins",
        );
        assert_eq!(margins[0], page_edge(390.0));
    }

    /// A phone's margin is the row's own measured gutter, and every wider one is the margin the
    /// reference measured at that width.
    #[test]
    fn the_margins_are_the_ones_measured_and_grow_with_the_window() {
        let rows =
            source("apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Rows.kt");
        let gutter = numbers(
            &["screen's edge (reference: ", " and ", " dp)"],
            &rows,
            "the row's measured gaps",
        )[1];
        assert_eq!(page_edge(390.0), gutter.round());
        let reference = source("reference/netflix-on-the-web.md");
        for wide in [
            768.0, 1024.0, 1280.0, 1440.0, 1536.0, 1600.0, 1800.0, 1920.0,
        ] {
            let said = numbers(
                &[&format!("| {wide} | "), " | "],
                &reference,
                "the margin at this width",
            )[0];
            assert_eq!(page_edge(wide), said, "at {wide}");
        }
        for pair in EDGES.windows(2) {
            assert!(pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1);
        }
        assert_eq!(EDGES[1].0, COMPACT_UNDER);
    }

    /// The style sheet draws the margins this file states.
    #[test]
    fn the_style_sheet_draws_the_same_margins() {
        let css = source("apps/web/style.css");
        let step = "px; } } @media (min-width: ";
        let drawn = numbers(
            &[
                ":root { --edge: ",
                "px; } @media (min-width: ",
                "px) { :root { --edge: ",
                step,
                "px) { :root { --edge: ",
                step,
                "px) { :root { --edge: ",
                "px; } }",
            ],
            &css,
            "the page edge in the style sheet",
        );
        let mut wanted = vec![EDGES[0].1];
        for (from, edge) in EDGES.into_iter().skip(1) {
            wanted.extend([from, edge]);
        }
        assert_eq!(drawn, wanted);
    }
}
