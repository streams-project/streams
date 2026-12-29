//! The parts a card is made of: its plate, a heading, a line and a button.

use super::scene::{Corner, Ink, Part, Rect, Scene, Touch};
use super::{Ask, sizes};

/// The one card a list sits on. Its rows are told apart by [`hairline`]s and have no box each.
pub(super) fn list(scene: &mut Scene, rect: Rect) {
    scene.add(Part::plate(rect, Ink::Surface, Corner::Card).border(Ink::Text, 0.07, 1.0));
}

/// The line between two rows of a list, 1 px high.
pub(super) fn hairline(scene: &mut Scene, x: f64, y: f64, wide: f64) {
    scene.add(Part::plate(Rect::new(x, y, wide, 1.0), Ink::Text, Corner::Square).opacity(0.09));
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
