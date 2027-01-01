//! Search: a field in the bar, one line of suggestions while words are typed, and a grid of titles.
//! With nothing typed the grid is of the titles the server recommends.
//!
//! The web in a wide window (`apps/web/style.css`, "Search in a wide window") and the Mac
//! (`MacSearch.swift`) draw the same page, number for number.

use std::time::Instant;

use contract::screen::{ImageRole, Screen, SectionKind, Suggestions, Tile};

use crate::host::Reply;

use super::browse::{TILE_ART, image_for_width, title_address};
use super::letters::wide_of;
use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, ScrimDir, Spot, Touch};
use super::{
    Ask, LocalMove, SEARCH_NAMES_PREFIX, SEARCH_OFFERED_PREFIX, SEARCH_PREFIX, SETTLE, Surface,
    WIRE, sizes, url_encode,
};

/// The field in the bar: its width, its height, the air at its ends, its glass and the gap after it.
const FIELD: (f64, f64) = (400.0, 56.0);
const FIELD_BESIDE: f64 = 16.0;
const LENS: f64 = 24.0;
const AFTER_LENS: f64 = 8.0;
const FIELD_TYPE: f64 = 16.0;
/// The disc that empties it: how wide it is, the cross in it, and how near the end it is.
const CLEAR: (f64, f64, f64) = (24.0, 16.0, 16.0);
/// From the top of the window to the first thing on the page.
const TOP: f64 = 112.0;
/// A suggestion: its height, its type, the air beside its words, and what is between two.
const NAME: (f64, f64) = (48.0, 16.0);
const NAME_BESIDE: f64 = 24.0;
const NAME_GAP: f64 = 16.0;
/// Where the line goes on past an end: how far it fades, and the disc of the arrow that moves it.
const FADE: f64 = 64.0;
const STEP: f64 = 40.0;
/// Under the line of them, under the heading, and under the last line of titles.
const UNDER_NAMES: f64 = 24.0;
const UNDER_HEADING: f64 = 18.0;
const FOOT: f64 = 40.0;
/// What a search with no matches says: its column, its line, and what is between two of its parts.
const EMPTY_WIDE: f64 = 437.0;
const EMPTY_LINE: f64 = 20.0;
const EMPTY_GAP: f64 = 16.0;
const EMPTY_INDENT: f64 = 40.0;
/// What this page holds, apart from the words in its field.
#[derive(Default)]
pub(super) struct Search {
    offered: Vec<Tile>,
    offers_asked: bool,
    names: Vec<String>,
    /// The suggestion at the start of the line of them.
    pub(super) names_from: usize,
    found: Option<Vec<Tile>>,
    /// The words the titles found are for.
    found_for: String,
    /// The number of the newest ask, so an older answer never lands on a newer one.
    round: u32,
    due: Option<Instant>,
}

impl Search {
    pub(super) const fn due(&self) -> Option<Instant> {
        self.due
    }
}

impl Surface {
    /// Ask for the words in the field once the typing has stopped. An empty field is the page as it
    /// was opened, and waits for nothing.
    pub(super) fn search_soon(&mut self) {
        if self.text_in(Field::Search).trim().is_empty() {
            self.empty_search();
        } else {
            self.search.due = Some(Instant::now() + SETTLE);
        }
    }

    pub(super) fn search_now(&mut self) -> Vec<Ask> {
        let words = self.text_in(Field::Search).trim().to_owned();
        if words.is_empty() {
            self.empty_search();
            return Vec::new();
        }
        self.search.due = None;
        self.search.round = self.search.round.wrapping_add(1);
        let (round, q) = (self.search.round, url_encode(&words));
        vec![
            Ask::Read {
                id: format!("{SEARCH_NAMES_PREFIX}{round}"),
                path: format!("/v1/search/suggest?q={q}"),
            },
            Ask::Read {
                id: format!("{SEARCH_PREFIX}{round}:{words}"),
                path: format!("/v1/search?q={q}"),
            },
        ]
    }

    fn empty_search(&mut self) {
        let search = &mut self.search;
        search.due = None;
        search.round = search.round.wrapping_add(1);
        search.names.clear();
        search.names_from = 0;
        search.found = None;
        self.down = 0.0;
    }

    /// Leaving for another page: the next search starts empty.
    pub(super) fn leave_search(&mut self) {
        self.typed.remove(&Field::Search);
        self.empty_search();
        self.search.offers_asked = false;
    }

    /// Another viewer's search starts with nothing of the last one's.
    pub(super) fn forget_search(&mut self) {
        self.leave_search();
        self.search.offered.clear();
    }

    /// Read what the page offers with nothing typed, once each time it is opened.
    pub(super) fn offer_titles(&mut self) -> Option<Ask> {
        if std::mem::replace(&mut self.search.offers_asked, true) {
            return None;
        }
        Some(Ask::Read {
            id: format!("{SEARCH_OFFERED_PREFIX}{}", self.facts_round),
            path: String::from("/v1/screens/search"),
        })
    }

    /// Take an answer meant for this page. False for one that is not.
    pub(super) fn search_answered(&mut self, reply: &Reply) -> bool {
        let good = (200..300).contains(&reply.status);
        if let Some(round) = reply.request.strip_prefix(SEARCH_OFFERED_PREFIX) {
            if good
                && round == self.facts_round.to_string()
                && let Some(page) = WIRE.read::<Screen>(&reply.body)
            {
                self.search.offered = page.sections.into_iter().flat_map(|s| s.tiles).collect();
            }
        } else if let Some(round) = reply.request.strip_prefix(SEARCH_NAMES_PREFIX) {
            if round == self.search.round.to_string() {
                self.search.names_from = 0;
                self.search.names = good
                    .then(|| WIRE.read::<Suggestions>(&reply.body))
                    .flatten()
                    .map(|found| found.items)
                    .unwrap_or_default();
            }
        } else if let Some((round, words)) = reply
            .request
            .strip_prefix(SEARCH_PREFIX)
            .and_then(|rest| rest.split_once(':'))
        {
            // What was found stays when an answer does not come.
            if good
                && round == self.search.round.to_string()
                && let Some(page) = WIRE.read::<Screen>(&reply.body)
            {
                self.search.found_for = words.to_owned();
                self.search.found = Some(page.sections.into_iter().flat_map(|s| s.tiles).collect());
                self.down = 0.0;
            }
        } else {
            return false;
        }
        true
    }
}

/// The field, on glass, ending at `right` and starting no further left than `from`.
pub(super) fn field(surface: &Surface, scene: &mut Scene, right: f64, from: f64) {
    let wide = FIELD.0.min(right - from).max(0.0);
    let rect = Rect::new(
        right - wide,
        (sizes::BAR_HIGH - FIELD.1) / 2.0,
        wide,
        FIELD.1,
    );
    let typing = surface.caret == Some(Field::Search);
    let says = surface.text("nav.search");
    scene.add(Part::glass(rect, Corner::Button));
    scene.add(
        Part::plate(rect, Ink::Text, Corner::Button)
            .opacity(0.0)
            .touched(Touch::Field(Field::Search))
            .saying(says.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(
            rect.x + FIELD_BESIDE,
            rect.y + (FIELD.1 - LENS) / 2.0,
            LENS,
            LENS,
        ),
        if typing { Ink::Text } else { Ink::Muted },
        Glyph::Search,
    ));
    let words = surface.text_in(Field::Search);
    let start = rect.x + FIELD_BESIDE + LENS + AFTER_LENS;
    let (press, mark, near) = CLEAR;
    let end = rect.right()
        - if words.is_empty() {
            FIELD_BESIDE
        } else {
            near + press + AFTER_LENS
        };
    let inside = Rect::new(
        start,
        rect.y + (FIELD.1 - 20.0) / 2.0,
        (end - start).max(0.0),
        20.0,
    );
    let (ink, shown) = if words.is_empty() {
        (Ink::Muted, says)
    } else {
        (Ink::Text, words.to_owned())
    };
    scene.add(Part::words(inside, ink, shown, FIELD_TYPE, 400));
    if typing {
        let mut caret = Part::plate(inside, Ink::Text, Corner::Square);
        caret.mark = Mark::Caret {
            after: words.to_owned(),
            size: FIELD_TYPE,
        };
        scene.add(caret);
    }
    if words.is_empty() {
        return;
    }
    let cross = Rect::new(
        rect.right() - near - press,
        rect.y + (FIELD.1 - press) / 2.0,
        press,
        press,
    );
    scene.add(
        Part::plate(cross, Ink::Text, Corner::Button)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(LocalMove::SearchFor(String::new()))))
            .saying(surface.text("common.cancel")),
    );
    scene.add(Part::plate(cross, Ink::Text, Corner::Button).opacity(0.20));
    let in_by = (press - mark) / 2.0;
    scene.add(Part::glyph(
        Rect::new(cross.x + in_by, cross.y + in_by, mark, mark),
        Ink::Background,
        Glyph::Close,
    ));
}

/// How tall the whole page is. The same layout that draws it, so the two cannot disagree.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let mut scratch = Scene::new(surface.face(), window);
    draw(surface, &mut scratch) + surface.down
}

/// Draw the page, and say where its foot is in the window.
pub(super) fn draw(surface: &Surface, scene: &mut Scene) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let search = &surface.search;
    let mut y = TOP - surface.down;
    let Some(found) = &search.found else {
        if search.offered.is_empty() {
            return y;
        }
        let (size, high) = sizes::row_title(wide);
        let heading = Rect::new(margin, y, sizes::content(wide), high);
        scene.add(
            Part::words(
                heading,
                Ink::Text,
                surface.text("search.recommended"),
                size,
                500,
            )
            .displayed(),
        );
        return grid(scene, &search.offered, y + high + UNDER_HEADING);
    };
    if !search.names.is_empty() {
        names(surface, scene, y);
        y += NAME.0 + UNDER_NAMES;
    }
    if found.is_empty() {
        return nothing(surface, scene, TOP - surface.down + NAME.0 + UNDER_NAMES);
    }
    grid(scene, found, y)
}

/// Which suggestion an arrow brings to the start of the line: the first one cut at the far end going
/// on, and going back the furthest one that still leaves the one before the start whole. `boxes` are
/// their two ends, from the start of the line as it stands. The web's `turned` and the Mac's.
fn turned(boxes: &[(f64, f64)], wide: f64, on: bool) -> Option<usize> {
    if on {
        return boxes
            .iter()
            .position(|one| one.1 > wide + 1.0 && one.0 > 1.0);
    }
    let last = boxes.iter().rposition(|one| one.0 < -1.0)?;
    boxes
        .iter()
        .position(|one| boxes[last].1 - one.0 <= wide)
        .map(|first| first.min(last))
}

/// The line of suggestions, between the page's margins. Where it goes on past one of them it fades,
/// and an arrow stands there.
fn names(surface: &Surface, scene: &mut Scene, y: f64) {
    let wide = scene.window.wide;
    let (margin, room) = (sizes::margin(wide), sizes::content(wide));
    let search = &surface.search;
    let (high, size) = NAME;
    let mut boxes = Vec::with_capacity(search.names.len());
    let mut end = 0.0;
    for name in &search.names {
        let start = end;
        end = start + wide_of(name, size, 500) + 2.0 * NAME_BESIDE;
        boxes.push((start, end));
        end += NAME_GAP;
    }
    let most = (end - NAME_GAP - room).max(0.0);
    let along = boxes
        .get(search.names_from)
        .map_or(0.0, |one| one.0)
        .min(most);
    for one in &mut boxes {
        *one = (one.0 - along, one.1 - along);
    }
    for (name, (from, to)) in search.names.iter().zip(&boxes) {
        if *to <= 0.0 || *from >= room {
            continue;
        }
        let rect = Rect::new(margin + from, y, to - from, high);
        let ask = Ask::Local(LocalMove::SearchFor(name.clone()));
        scene.add(
            Part::plate(rect, Ink::Text, Corner::Chip)
                .opacity(0.10)
                .touched(Touch::Does(ask))
                .saying(name.clone())
                .running_past(),
        );
        scene.add(
            Part::words(rect, Ink::Text, name.clone(), size, 500)
                .middle()
                .opacity(0.80)
                .running_past(),
        );
    }
    let ends = [
        (along > 0.0, false, "common.back", "\u{2039}"),
        (along < most, true, "common.next", "\u{203A}"),
    ];
    for (goes_on, on, says, arrow) in ends {
        if !goes_on {
            continue;
        }
        // The page's own ground, over the margin and fading in over the line.
        let (beside, fade, step, dir) = if on {
            let right = margin + room;
            (
                right,
                right - FADE,
                right - STEP - 4.0,
                ScrimDir::RightToLeft,
            )
        } else {
            (0.0, margin, margin + 4.0, ScrimDir::LeftToRight)
        };
        scene.add(Part::plate(
            Rect::new(beside, y, margin, high),
            Ink::Background,
            Corner::Square,
        ));
        scene.add(Part::scrim(
            Rect::new(fade, y, FADE, high),
            Ink::Background,
            Corner::Square,
            dir,
            1.0,
            0.0,
        ));
        let Some(first) = turned(&boxes, room, on) else {
            continue;
        };
        let disc = Rect::new(step, y + (high - STEP) / 2.0, STEP, STEP);
        scene.add(
            Part::plate(disc, Ink::Background, Corner::Button)
                .touched(Touch::Does(Ask::Local(LocalMove::NamesFrom(first))))
                .saying(surface.text(says)),
        );
        scene.add(super::browse::row_arrow(disc, arrow));
    }
}

/// Titles on larger pictures than a row's, each with its name in the foot of its picture.
fn grid(scene: &mut Scene, tiles: &[Tile], top: f64) -> f64 {
    let wide = scene.window.wide;
    let (columns, between) = sizes::found(wide);
    let across = (columns as usize).max(1);
    let tile = sizes::tile_of(wide, columns);
    let high = tile * sizes::TILE_HIGH;
    for (place, one) in tiles.iter().enumerate() {
        let (column, line) = ((place % across) as f64, (place / across) as f64);
        let rect = Rect::new(
            sizes::margin(wide) + column * (tile + sizes::GUTTER),
            top + line * (high + between),
            tile,
            high,
        );
        named_tile(scene, rect, one);
    }
    let lines = tiles.len().div_ceil(across) as f64;
    top + lines * high + (lines - 1.0) * between + FOOT
}

fn named_tile(scene: &mut Scene, rect: Rect, tile: &Tile) {
    scene.spots.push(Spot {
        part: scene.parts.len(),
        rect,
        tile: tile.clone(),
        kind: SectionKind::Grid,
    });
    scene.add(
        Part::plate(rect, Ink::Raised, Corner::Card)
            .touched(Touch::Does(Ask::Go(title_address(tile))))
            .saying(tile.name.clone()),
    );
    if let Some(pair) = super::browse::chosen_card(scene, rect, tile, Corner::Card, None) {
        scene.add(pair);
        return;
    }
    if let Some((url, role)) =
        image_for_width(&tile.images, &TILE_ART, scene.window.picture_px(rect.wide))
    {
        scene.add(Part::picture(rect, Corner::Card, url).fitted(role == ImageRole::Poster));
    }
    // Under the name, and gone at the picture's middle.
    let foot = Rect::new(rect.x, rect.y + rect.high / 2.0, rect.wide, rect.high / 2.0);
    let up = ScrimDir::BottomToTop;
    scene.add(Part::scrim(
        foot,
        Ink::Background,
        Corner::Card,
        up,
        0.80,
        0.0,
    ));
    scene.add(Part::words(
        Rect::new(
            rect.x + 12.0,
            rect.bottom() - 11.0 - 18.0,
            rect.wide - 24.0,
            18.0,
        ),
        Ink::Text,
        tile.name.clone(),
        15.0,
        700,
    ));
}

/// What a search with no matches says. The words are the server's, one line each, an item of its
/// list marked by a leading "- ". The web's `lines_of`.
fn nothing(surface: &Surface, scene: &mut Scene, top: f64) -> f64 {
    let wide = EMPTY_WIDE.min(sizes::content(scene.window.wide));
    let x = (scene.window.wide - wide) / 2.0;
    let said = surface
        .filled("search.empty", "query", &surface.search.found_for)
        .unwrap_or_else(|| surface.text("error.not_found"));
    let mut y = top;
    let mut listing = false;
    for line in said.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let item = line.strip_prefix("- ");
        if y > top && !(listing && item.is_some()) {
            y += EMPTY_GAP;
        }
        listing = item.is_some();
        let words = item.unwrap_or(line);
        let indent = if listing { EMPTY_INDENT } else { 0.0 };
        let room = wide - indent;
        let rows = super::letters::lines_of(words, 16.0, 400, room, 4).max(1) as f64;
        let rect = Rect::new(x + indent, y, room, rows * EMPTY_LINE);
        scene.add(Part::words(rect, Ink::Text, words, 16.0, 400).leading(EMPTY_LINE));
        if listing {
            // A browser's own dot: 6 across, 8 clear of the words, on the middle of small letters.
            let dot = Rect::new(rect.x - 15.0, rect.y + 8.0, 6.0, 6.0);
            scene.add(Part::plate(dot, Ink::Text, Corner::Button));
        }
        y = rect.bottom();
    }
    y + FOOT
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{RouteTarget, Target, View};
    use contract::screen::ScreenName;

    use super::*;
    use crate::host::Turn;
    use crate::surfaces::reading::{english, flat, on_the_wire, source};

    const WINDOW: super::super::Window = super::super::Window::new(1440.0, 900.0);

    fn at(screen: ScreenName) -> Turn {
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(screen),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        turn
    }

    fn answer(surface: &mut Surface, request: &str, body: Vec<u8>) {
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: request.to_owned(),
            status: 200,
            body,
            elapsed_ms: 1,
        });
        let _ = surface.apply(&turn);
    }

    fn page(name: &str) -> Vec<u8> {
        on_the_wire::<Screen>(&format!(
            r#"{{"ttl_s":60,"name":"search","sections":[{{"id":"r","kind":"grid","tiles":[{{"title":"movie:7","name":"{name}"}}]}}]}}"#
        ))
    }

    fn ids(asks: &[Ask]) -> Vec<String> {
        asks.iter()
            .filter_map(|ask| match ask {
                Ask::Read { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// Before anything is typed the page shows what the server recommends, in the server's order,
    /// and asks for it once each time it is opened.
    #[test]
    fn an_empty_search_shows_what_the_server_recommends() {
        let mut surface = Surface::new();
        let _ = surface.apply(&at(ScreenName::Search));
        surface.search.offers_asked = false;
        let Some(Ask::Read { id, path }) = surface.offer_titles() else {
            panic!("the page asked for nothing");
        };
        assert_eq!(path, "/v1/screens/search");
        assert!(surface.offer_titles().is_none(), "asked once");
        answer(&mut surface, &id, page("Recommended Film"));
        assert!(surface.draw(WINDOW).says("Recommended Film"));
    }

    /// Words are asked for once the typing stops and not before, and an answer to older words never
    /// takes the place of a newer one's.
    #[test]
    fn a_search_waits_for_the_typing_and_keeps_the_newest_answer() {
        let mut surface = Surface::new();
        let _ = surface.apply(&at(ScreenName::Search));
        surface.typed.insert(Field::Search, "me".to_owned());
        surface.search_soon();
        let due = surface.search.due().expect("a time to ask");
        assert!(
            surface
                .tick(due - std::time::Duration::from_millis(1))
                .is_empty()
        );
        let first = ids(&surface.tick(due));
        assert_eq!(first.len(), 2);
        assert!(surface.tick(due).is_empty(), "asked once");

        surface.typed.insert(Field::Search, "mead".to_owned());
        let second = ids(&surface.search_now());
        answer(&mut surface, &second[1], page("Newer"));
        answer(&mut surface, &first[1], page("Older"));
        let scene = surface.draw(WINDOW);
        assert!(scene.says("Newer"));
        assert!(!scene.says("Older"));

        // Emptied, it is the page as it was opened, and a late answer does not fill it again.
        surface.typed.remove(&Field::Search);
        surface.search_soon();
        answer(&mut surface, &second[1], page("Newer"));
        assert!(!surface.draw(WINDOW).says("Newer"));
    }

    /// A line longer than the page goes on by whole suggestions and comes back to its start.
    #[test]
    fn the_line_of_suggestions_turns_both_ways() {
        let book = english();
        let mut surface = Surface::new();
        let _ = surface.apply(&at(ScreenName::Search));
        surface.typed.insert(Field::Search, "me".to_owned());
        let asks = ids(&surface.search_now());
        let names: Vec<String> = (0..14).map(|n| format!("\"Suggestion {n}\"")).collect();
        let names = on_the_wire::<Suggestions>(&format!(r#"{{"items":[{}]}}"#, names.join(",")));
        answer(&mut surface, &asks[0], names);
        answer(&mut surface, &asks[1], page("Found"));

        let start = |surface: &Surface, name: &str| {
            let scene = surface.draw(WINDOW);
            let found = scene.parts.iter().find(|part| part.says == name);
            found.map(|part| part.rect.x)
        };
        let margin = sizes::margin(WINDOW.wide);
        assert_eq!(start(&surface, "Suggestion 0"), Some(margin));
        assert!(!surface.draw(WINDOW).says(&book["help.back"]));
        let _ = surface.press(WINDOW, &book["common.next"]);
        assert_ne!(start(&surface, "Suggestion 0"), Some(margin));
        let last = surface.draw(WINDOW);
        let last = last.parts.iter().find(|part| part.says == "Suggestion 13");
        let end = last.expect("the last suggestion").rect.right();
        assert!(
            (end - (WINDOW.wide - margin)).abs() < 0.01,
            "ends on the margin"
        );
        let back = turned(
            &[(-300.0, -100.0), (-84.0, 116.0), (132.0, 332.0)],
            332.0,
            false,
        );
        assert_eq!(back, Some(1));
        assert_eq!(
            turned(&[(0.0, 200.0), (216.0, 416.0)], 332.0, true),
            Some(1)
        );
        assert_eq!(turned(&[(0.0, 200.0)], 332.0, true), None);
    }

    /// The web draws this page in a wide window, and its sheet states every number of it: each is
    /// written here from this file's own, so neither can move alone.
    #[test]
    fn the_web_s_sheet_draws_the_same_search() {
        let css = flat(&source("apps/web/style.css"));
        let page = css
            .split_once("/* Search in a wide window")
            .expect("Search in a wide window")
            .1;
        let px = |n: f64| format!("{n}px");
        for wide in [960.0, 1280.0, 1920.0] {
            let (across, between) = sizes::found(wide);
            let says = format!(
                "@media (min-width: {}) {{ :root {{ --found-across: {across}; --found-between: {}; }} }}",
                px(wide),
                px(between)
            );
            assert!(page.contains(&says), "{says}");
        }
        assert_eq!(sizes::found(1600.0), sizes::found(1280.0));
        for says in [
            format!("padding: {} 0 0;", px(TOP)),
            format!(
                "gap: {}; width: {}; height: {}; padding: 0 {};",
                px(AFTER_LENS),
                px(FIELD.0),
                px(FIELD.1),
                px(FIELD_BESIDE)
            ),
            format!("display: block; width: {0}; height: {0};", px(LENS)),
            format!("flex: none; width: {0}; height: {0};", px(CLEAR.0)),
            format!(
                "display: flex; gap: {}; max-height: none; margin: 0 var(--edge) {};",
                px(NAME_GAP),
                px(UNDER_NAMES)
            ),
            format!(
                "padding: 0 {}; border-radius: var(--radius-chip)",
                px(NAME_BESIDE)
            ),
            format!(
                "font-size: {}; font-weight: 500; line-height: {};",
                px(NAME.1),
                px(NAME.0)
            ),
            format!("width: {0}; height: {0}; padding: 0;", px(STEP)),
            format!("width: {}; height: {};", px(FADE), px(NAME.0)),
            format!("h2 {{ margin-bottom: {}; }}", px(UNDER_HEADING)),
            format!("padding: 0 var(--edge) {};", px(FOOT)),
            String::from(".page:has(> .search) { padding-top: 0; padding-bottom: 0; }"),
        ] {
            assert!(page.contains(&says), "the sheet does not say {says:?}");
        }
        // Empty search renders `<section class="row offered">` under `<form class="search">`;
        // `.page` must not apply row top-padding on top of `.search`'s `TOP` (`112px`).
        assert!(
            css.contains(".page:not(:has(> .hero)):not(:has(> .search)):has(> .row)"),
            "search page must not double-pad top above offered recommendations"
        );
    }
}
