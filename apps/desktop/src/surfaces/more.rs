//! The rest of a page, and the rest of a row, read as the viewer gets near the end of what is here.
//!
//! One answer carries the first rows of a page and the first fifteen titles of a row, each with a
//! cursor when there is more. The website reads both through `GET /v1/more/{cursor}`
//! (`apps/web/src/surfaces/browse.rs`, `Page` and `Depth`), and this is the same reading: two
//! windows before the end, one at a time, and never again after one that did not arrive.

use std::collections::BTreeSet;

use contract::screen::{Cursor, More, Screen, Section};

use super::browse;
use super::{Ask, Surface};
use crate::host::{Reply, WIRE};

const ID: &str = "surface.more:";
/// How many windows of what is not seen yet are kept in hand.
const AHEAD: f64 = 2.0;

impl Surface {
    /// Takes a page the server sent whole. What was being read for the one before belongs to it.
    pub(super) fn turn_page(&mut self, screen: Screen) {
        self.screen = Some(screen);
        self.more_asked.clear();
    }

    /// The next rows of the page, once the viewer is two windows from its foot.
    pub(super) fn more_rows(&mut self) -> Vec<Ask> {
        let Some(next) = self
            .screen
            .as_ref()
            .and_then(|page| page.cursor.as_ref())
            .filter(|cursor| !self.more_asked.contains(&cursor.0))
            .cloned()
        else {
            return Vec::new();
        };
        let window = self.last_window.get();
        if !browse::shows_rows(self)
            || browse::page_high(self, window) - (self.down + window.high) > AHEAD * window.high
        {
            return Vec::new();
        }
        self.ask_more(Some(next))
    }

    /// The next titles of a row the viewer is moving along, from its first tile in view.
    pub(super) fn more_titles(&mut self, section: &str, first: usize, across: usize) -> Vec<Ask> {
        let next = self
            .screen
            .iter()
            .flat_map(|page| &page.sections)
            .find(|row| row.id == section)
            .filter(|row| {
                let left = row.tiles.len().saturating_sub(first + across);
                left as f64 <= AHEAD * across as f64
            })
            .and_then(|row| row.cursor.clone());
        self.ask_more(next)
    }

    fn ask_more(&mut self, next: Option<Cursor>) -> Vec<Ask> {
        next.filter(|next| self.more_asked.insert(next.0.clone()))
            .map(|next| Ask::Read {
                id: format!("{ID}{}", next.0),
                path: format!("/v1/more/{}", next.0),
            })
            .into_iter()
            .collect()
    }

    /// Take the next part of a page or of a row. False when the answer is some other one.
    pub(super) fn more_answered(&mut self, reply: &Reply) -> bool {
        let Some(asked) = reply.request.strip_prefix(ID) else {
            return false;
        };
        let more = (200..300)
            .contains(&reply.status)
            .then(|| WIRE.read::<More>(&reply.body))
            .flatten();
        let is_it = |cursor: &Option<Cursor>| cursor.as_ref().is_some_and(|now| now.0 == asked);
        // A page that was turned since has no such cursor, and nothing is added to it.
        let Some(page) = self.screen.as_mut() else {
            return true;
        };
        if is_it(&page.cursor) {
            let (rows, cursor) =
                more.map_or((Vec::new(), None), |more| (more.sections, more.cursor));
            let here: BTreeSet<String> = page.sections.iter().map(|row| row.id.clone()).collect();
            page.sections
                .extend(rows.into_iter().filter(|row| !here.contains(&row.id)));
            page.cursor = cursor;
        } else if let Some(row) = page.sections.iter_mut().find(|row| is_it(&row.cursor)) {
            let (tiles, cursor) = more.map_or((Vec::new(), None), |more| (more.tiles, more.cursor));
            add(row, tiles);
            row.cursor = cursor;
        }
        true
    }
}

/// Titles this row has not got yet. The copy the viewer is looking at stays.
fn add(row: &mut Section, tiles: Vec<contract::screen::Tile>) {
    for tile in tiles {
        if row.tiles.iter().all(|here| here.title != tile.title) {
            row.tiles.push(tile);
        }
    }
}

#[cfg(test)]
mod tests {
    use contract::screen::{More, Screen, ScreenName, Section, SectionKind, Tile};
    use contract::{TitleKey, TitleKind};

    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn, WIRE};
    use contract::core_msg::{RouteTarget, Target, View};

    const WINDOW: Window = Window::new(1440.0, 900.0);

    fn row(id: &str, titles: std::ops::Range<u32>, cursor: Option<&str>) -> Section {
        let tiles: Vec<Tile> = titles
            .map(|id| {
                serde_json::from_value(serde_json::json!({
                    "title": TitleKey::new(TitleKind::Movie, id).expect("a title"),
                    "name": format!("Title {id}"),
                }))
                .expect("a tile")
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "id": id,
            "kind": SectionKind::Row,
            "title": id,
            "tiles": tiles,
            "cursor": cursor,
        }))
        .expect("a row")
    }

    fn page(rows: Vec<Section>, cursor: Option<&str>) -> Screen {
        serde_json::from_value(serde_json::json!({
            "name": ScreenName::Films,
            "sections": rows,
            "ttl_s": 60,
            "refresh_on": [],
            "cursor": cursor,
        }))
        .expect("a page")
    }

    fn opened(screen: Screen) -> Surface {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Films),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);
        surface.turn_page(screen);
        let _ = surface.draw(WINDOW);
        surface
    }

    fn answer(surface: &mut Surface, asks: &[Ask], status: u32, more: &More) {
        let [Ask::Read { id, .. }] = asks else {
            panic!("one read: {asks:?}");
        };
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: id.clone(),
            status,
            elapsed_ms: 1,
            body: WIRE.write(more).expect("a part").0,
        });
        surface.apply(&turn);
    }

    fn part(rows: Vec<Section>, tiles: Vec<Tile>, cursor: Option<&str>) -> More {
        serde_json::from_value(serde_json::json!({
            "sections": rows,
            "tiles": tiles,
            "cursor": cursor,
        }))
        .expect("a part")
    }

    /// The rows past the first answer come two windows before the foot of the page, once, and end.
    #[test]
    fn the_rest_of_a_page_is_read_before_its_foot() {
        let rows: Vec<Section> = (0..16).map(|n| row(&format!("r{n}"), 1..9, None)).collect();
        let mut surface = opened(page(rows, Some("next")));
        assert!(surface.more_rows().is_empty(), "asked at the top");
        surface.wheel(WINDOW, 1600.0);
        let asks = surface.more_rows();
        assert!(
            matches!(asks.as_slice(), [Ask::Read { path, .. }] if path == "/v1/more/next"),
            "{asks:?}"
        );
        assert!(surface.more_rows().is_empty(), "asked twice");
        let rest = part(
            vec![row("r3", 1..9, None), row("r16", 1..9, None)],
            vec![],
            None,
        );
        answer(&mut surface, &asks, 200, &rest);
        let page = surface.screen.as_ref().expect("the page");
        assert_eq!(page.sections.len(), 17, "a row came twice");
        assert_eq!(page.sections[16].id, "r16");
        surface.wheel(WINDOW, 9000.0);
        assert!(surface.more_rows().is_empty(), "read past the end");
    }

    /// When no cursor is available or the active cursor is already in flight, pagination skips
    /// measuring rows and tiles altogether.
    #[test]
    fn pagination_does_not_measure_rows_without_an_available_page() {
        use super::browse::ROW_MEASUREMENTS;

        let count = || ROW_MEASUREMENTS.with(std::cell::Cell::get);
        let mut at_end = opened(page(vec![row("r", 1..9, None)], None));
        let before = count();
        assert!(at_end.more_rows().is_empty());
        assert_eq!(count(), before, "measured the page after its last cursor");

        at_end.turn_page(page(vec![row("r", 1..9, None)], Some("next")));
        at_end.down = 1600.0;
        assert_eq!(at_end.more_rows().len(), 1);
        let before = count();
        assert!(at_end.more_rows().is_empty());
        assert_eq!(
            count(),
            before,
            "measured the page with a request already pending"
        );
    }

    /// A part that does not arrive is not asked for on every frame after it.
    #[test]
    fn a_part_that_is_refused_is_not_asked_for_again() {
        let mut surface = opened(page(vec![row("r", 1..9, None)], Some("next")));
        let asks = surface.more_rows();
        answer(&mut surface, &asks, 500, &part(vec![], vec![], None));
        assert!(surface.more_rows().is_empty());
        assert_eq!(surface.screen.as_ref().expect("the page").sections.len(), 1);
    }

    /// A row grows as the viewer moves along it, and keeps one copy of each title.
    #[test]
    fn the_rest_of_a_row_is_read_as_the_viewer_moves_along_it() {
        let mut surface = opened(page(vec![row("long", 1..16, Some("tail"))], None));
        let asks = surface.does(Ask::Page {
            section: "long".into(),
            on: true,
        });
        assert!(
            matches!(asks.as_slice(), [Ask::Read { path, .. }] if path == "/v1/more/tail"),
            "{asks:?}"
        );
        let tail = part(vec![], row("tail", 15..22, None).tiles, None);
        answer(&mut surface, &asks, 200, &tail);
        assert_eq!(
            surface.screen.as_ref().expect("the page").sections[0]
                .tiles
                .len(),
            21
        );
    }
}
