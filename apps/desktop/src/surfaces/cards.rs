//! The parts a card is made of: its plate, a heading, a line and a button.

use super::scene::{Corner, Ink, Part, Rect, Scene, Touch};
use super::{Ask, sizes};

/// A card of fields in the middle of the window: where it starts, and how wide it is.
///
/// The card is as wide as the hero's own reading column and no wider, and it is centred both ways
/// over the whole window, so a door is the same shape on a window of any size the reference
/// measured.
pub(super) fn card(scene: &mut Scene, high: f64) -> Rect {
    let window = scene.window;
    let wide = sizes::card(window.wide);
    let rect = Rect::new(
        ((window.wide - wide) / 2.0).max(0.0),
        ((window.high - high) / 2.0).max(sizes::BAR_HIGH),
        wide,
        high,
    );
    scene.add(Part::plate(rect, Ink::Surface, Corner::Panel).border(Ink::Text, 0.10, 1.0));
    rect
}

/// The one card a list sits on. Its rows are told apart by [`hairline`]s and have no box each.
pub(super) fn list(scene: &mut Scene, rect: Rect) {
    scene.add(Part::plate(rect, Ink::Surface, Corner::Card).border(Ink::Text, 0.07, 1.0));
}

/// The line between two rows of a list, 1 px high.
pub(super) fn hairline(scene: &mut Scene, x: f64, y: f64, wide: f64) {
    scene.add(Part::plate(Rect::new(x, y, wide, 1.0), Ink::Text, Corner::Square).opacity(0.09));
}

/// The heading of a card, in the row title's own measured type.
pub(super) fn heading(scene: &mut Scene, rect: Rect, text: &str) -> f64 {
    let (size, box_high) = sizes::row_title(scene.window.wide);
    scene.add(
        Part::words(
            Rect::new(rect.x, rect.y, rect.wide, box_high),
            Ink::Text,
            text,
            size,
            500,
        )
        .displayed(),
    );
    box_high
}

/// A line of running text under a heading, in the hero synopsis's own measured type.
pub(super) fn line(scene: &mut Scene, rect: Rect, ink: Ink, text: &str) -> f64 {
    let (size, line_high) = sizes::body_type(scene.window.wide);
    scene.add(Part::words(
        Rect::new(rect.x, rect.y, rect.wide, line_high),
        ink,
        text,
        size,
        400,
    ));
    line_high
}

/// A rounded-rectangle action button a viewer presses.
pub(super) fn button(
    scene: &mut Scene,
    rect: Rect,
    ink: Ink,
    on: Ink,
    text: &str,
    ask: Ask,
) -> f64 {
    let high = sizes::pill(scene.window.wide);
    let at = Rect::new(rect.x, rect.y, rect.wide, high);
    let mut plate = Part::plate(at, ink, Corner::Button)
        .touched(Touch::Does(ask))
        .saying(text);
    if matches!(ink, Ink::Raised | Ink::Surface) {
        plate = plate.border(Ink::Text, 0.14, 1.0);
    }
    scene.add(plate);
    let (size, line_high) = sizes::body_type(scene.window.wide);
    let font_size = size.min(17.0);
    let text_h = line_high.min(24.0);
    scene.add(
        Part::words(
            Rect::new(
                at.x + 12.0,
                at.y + (high - text_h) / 2.0,
                (at.wide - 24.0).max(0.0),
                text_h,
            ),
            on,
            text,
            font_size,
            500,
        )
        .middle(),
    );
    high
}
