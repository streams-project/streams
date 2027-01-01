//! The card that comes up over a tile when the pointer rests on it, what a viewer thinks of a title,
//! and the words of a control that has only a mark.
//!
//! The web's (`apps/web/src/surfaces/peek.rs` and its style sheet) and the Mac's (`MacPeek.swift`),
//! number for number. This file decides what is up and when; the painter moves it in and out.

use std::time::{Duration, Instant};

use contract::command::Command;
use contract::core_msg::Action;
use contract::screen::{ImageRole, SectionKind, Tile, TitleDetail};
use contract::{Rating, TitleKind};

use super::browse::{TILE_ART, length, title_address};
use super::letters::{wide_of, wide_of_ticket};
use super::scene::{Corner, Glyph, Ink, Over, Part, Rect, Scene, ScrimDir, Ticket, Touch};
use super::{Ask, LocalMove, Surface, Window, sizes};

/// How long the pointer rests on a tile before its card comes, and on the thumb before the three do.
const RESTS: Duration = Duration::from_millis(400);
const RATE_RESTS: Duration = Duration::from_millis(300);
/// How many times as wide as its tile a card is, what stands under its picture, and the least there
/// is between a card and the window's own edge.
const GROWN: f64 = 1.5;
const UNDER: f64 = 166.0;
const CLEAR: f64 = 8.0;
/// The window all of this starts at.
const WIDE: f64 = 960.0;
/// In from the card's sides, and from its picture down to its controls, its facts and its kinds.
const IN: f64 = 16.0;
const TO_CONTROLS: f64 = 20.0;
const TO_FACTS: f64 = 80.0;
const TO_KINDS: f64 = 120.0;
const LINE: f64 = 24.0;
/// The play button, a disc, and what is between two of them.
const PLAY: (f64, f64) = (72.0, 40.0);
const DISC: f64 = 40.0;
const BETWEEN: f64 = 8.0;
/// The type of the name on the picture, its line, and how far over the picture's foot it is.
const NAME: (f64, f64, f64) = (18.0, 22.0, 14.0);
/// The facts, the ticket among them, and the kinds.
const FACT: f64 = 16.0;
const TICKET: f64 = 12.0;
const KIND: f64 = 14.0;
/// What says a title is in a Top 10: how far in, its size, its type and its line.
const TEN: (f64, f64, f64, f64, f64) = (12.0, 32.0, 34.0, 11.0, 12.0);
/// The three thumbs: their size, and how far they are over the disc.
const THREE: (f64, f64) = (130.0, 48.0);
const OVER: f64 = 8.0;
/// A control's words: their height, the air beside them, their type.
const TIP: (f64, f64, f64) = (32.0, 12.0, 14.0);
/// How they move, in milliseconds: the card grows and shrinks, and all three fade in and out.
const CARD_MOVES: (u32, u32) = (300, 250);
const CARD_FADES: (u32, u32) = (50, 150);
const RATE_FADES: (u32, u32) = (100, 90);
const TIP_FADES: (u32, u32) = (200, 200);
const GROWS: [f64; 4] = [0.21, 0.0, 0.07, 1.0];
const LINEAR: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const EASE: [f64; 4] = [0.25, 0.1, 0.25, 1.0];
const EASE_IN: [f64; 4] = [0.42, 0.0, 1.0, 1.0];
const EASE_OUT: [f64; 4] = [0.0, 0.0, 0.58, 1.0];

/// A title whose card is up or coming, and its tile: where it starts, how wide it is, and its foot.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    tile: Tile,
    kind: SectionKind,
    x: f64,
    wide: f64,
    foot: f64,
}

/// What the pointer has brought up, and what it is about to.
#[derive(Debug, Default)]
pub(super) struct Peek {
    at: Option<(f64, f64)>,
    waits: Option<(Shown, Instant)>,
    open: Option<Shown>,
    rate_due: Option<Instant>,
    rate_open: bool,
    /// The part whose words are up.
    tip: Option<usize>,
}

impl Peek {
    /// The next moment something of this comes up by itself.
    pub(super) fn due(&self) -> Option<Instant> {
        let card = self.waits.as_ref().map(|(_, at)| *at);
        [card, self.rate_due].into_iter().flatten().min()
    }

    pub(super) fn title(&self) -> Option<contract::TitleKey> {
        self.open.as_ref().map(|shown| shown.tile.title)
    }
}

/// Where the card of a tile stands, and the point it grows about: over the tile's middle with the
/// foot of its picture on the tile's own, inside the margins and the window. It grows about the one
/// point that has it begin on the tile.
fn place(x: f64, wide: f64, foot: f64, window: Window) -> (Rect, (f64, f64)) {
    let grown = wide * GROWN;
    let art = grown * 9.0 / 16.0;
    let edge = sizes::margin(window.wide);
    let at = (x + (wide - grown) / 2.0)
        .min(window.wide - edge - grown)
        .max(edge);
    let top = (foot - art)
        .min(window.high - CLEAR - art - UNDER)
        .max(CLEAR);
    let from = 1.0 / GROWN;
    let about = (
        at + (x - at) / (1.0 - from),
        top + (foot - top - art * from) / (1.0 - from),
    );
    (Rect::new(at, top, grown, art + UNDER), about)
}

/// The box of the three thumbs over this disc.
fn three(disc: Rect) -> Rect {
    let (wide, high) = THREE;
    Rect::new(
        disc.x + (disc.wide - wide) / 2.0,
        disc.y - OVER - high,
        wide,
        high,
    )
}

impl Surface {
    /// The pointer is here now, or out of the window. True when what is drawn changes with it.
    pub fn point(&mut self, window: Window, at: Option<(f64, f64)>) -> bool {
        self.point_impl(window, None, at)
    }

    /// Hit-test pointer movement against an already-built [`Scene`] so mouse motion does not
    /// rebuild the entire layout on every pixel moved. Falls back to redrawing only when pointer
    /// arrival itself mutates the scene (closing a peek card or stirring watch controls).
    pub fn point_on(&mut self, scene: &Scene, at: Option<(f64, f64)>) -> bool {
        self.point_impl(scene.window, Some(scene), at)
    }

    fn point_impl(
        &mut self,
        window: Window,
        cached: Option<&Scene>,
        at: Option<(f64, f64)>,
    ) -> bool {
        if at == self.peek.at {
            return false;
        }
        self.peek.at = at;
        let stirred = self.stir();
        let Some((x, y)) = at else {
            let had = stirred
                || self.peek.open.is_some()
                || self.peek.rate_open
                || self.peek.tip.is_some();
            self.shut_peek();
            return had;
        };
        // The page is laid out from the left and turned over whole.
        let along = if self.rtl { window.wide - x } else { x };
        let mut changed = stirred;
        if let Some(shown) = &self.peek.open
            && !place(shown.x, shown.wide, shown.foot, window)
                .0
                .holds(along, y)
        {
            self.shut_peek();
            changed = true;
        }
        let rebuilt;
        let scene = match cached {
            Some(existing) if !changed => existing,
            _ => {
                rebuilt = self.draw(window);
                &rebuilt
            }
        };
        let zone = scene.thumb.is_some_and(|disc| {
            let over = three(disc);
            let band = Rect::new(over.x, over.y, over.wide, over.high + OVER);
            disc.holds(along, y) || self.peek.rate_open && band.holds(along, y)
        });
        if !zone {
            changed |= std::mem::take(&mut self.peek.rate_open);
            self.peek.rate_due = None;
        } else if !self.peek.rate_open && self.peek.rate_due.is_none() {
            self.peek.rate_due = Some(Instant::now() + RATE_RESTS);
        }
        let under = scene.at(x, y);
        let spot = scene
            .spots
            .iter()
            .find(|spot| Some(spot.part) == under)
            // With less than half of it in the window it is the tile the row goes on with.
            .filter(|spot| {
                let middle = spot.rect.x + spot.rect.wide / 2.0;
                (0.0..=window.wide).contains(&middle)
            })
            .filter(|_| window.wide >= WIDE && self.peek.open.is_none());
        match spot {
            None => self.peek.waits = None,
            Some(spot) => {
                let shown = Shown {
                    tile: spot.tile.clone(),
                    kind: spot.kind,
                    x: spot.rect.x,
                    wide: spot.rect.wide,
                    foot: spot.rect.bottom(),
                };
                if self
                    .peek
                    .waits
                    .as_ref()
                    .is_none_or(|(now, _)| *now != shown)
                {
                    self.peek.waits = Some((shown, Instant::now() + RESTS));
                }
            }
        }
        let tip = under.filter(|at| scene.parts[*at].tip);
        changed |= tip != self.peek.tip;
        self.peek.tip = tip;
        changed
    }

    /// Nothing the pointer brought up stays: the page moved, or something was opened.
    pub(super) fn shut_peek(&mut self) {
        self.peek = Peek {
            at: self.peek.at,
            ..Peek::default()
        };
    }

    /// What the pointer has rested long enough for.
    pub(super) fn peek_tick(&mut self, now: Instant) -> Vec<Ask> {
        if self.peek.rate_due.is_some_and(|due| due <= now) {
            self.peek.rate_due = None;
            self.peek.rate_open = true;
        }
        if let Some((shown, _)) = self.peek.waits.take_if(|(_, due)| *due <= now) {
            self.peek.open = Some(shown);
            return self.ask_facts();
        }
        Vec::new()
    }

    /// Escape shuts what is in front first. True when it had something to shut.
    pub(super) fn peek_escape(&mut self) -> bool {
        if std::mem::take(&mut self.peek.rate_open) {
            return true;
        }
        let had = self.peek.open.is_some();
        self.shut_peek();
        had
    }

    /// The thumb was pressed. From the keyboard the first of the three is where it goes on.
    pub(super) fn open_rating(&mut self) {
        self.peek.rate_due = None;
        self.peek.rate_open = true;
        if self.focus.is_some() {
            self.focus = self
                .draw(self.last_window.get())
                .overs
                .iter()
                .find(|over| over.key == RATE_KEY)
                .map(|over| over.first + 2);
        }
    }

    /// The keyboard went on to something that is not one of the three.
    pub(super) fn rating_left_behind(&mut self) {
        let inside = |over: &Over| {
            over.key == RATE_KEY
                && self
                    .focus
                    .is_some_and(|at| (over.first..over.first + over.count).contains(&at))
        };
        if self.peek.rate_open && !self.draw(self.last_window.get()).overs.iter().any(inside) {
            self.peek.rate_open = false;
        }
    }
}

const RATE_KEY: &str = "rate";

/// The mark and the words of what was said about a title, or of the first thing there is to say.
fn thumb(said: Option<Rating>) -> (Glyph, &'static str) {
    match said {
        Some(Rating::Down) => (Glyph::ThumbDown, "player.down"),
        Some(Rating::Love) => (Glyph::Love, "player.love"),
        _ => (Glyph::ThumbUp, "player.up"),
    }
}

/// One round control with a mark. Chosen, it is white.
pub(super) struct Disc {
    pub rect: Rect,
    pub mark: Glyph,
    pub chosen: bool,
    pub says: String,
    pub ask: Option<Ask>,
}

/// The middle grey a disc is made of, seen through.
pub(super) const GREY: f64 = 0.40;

impl Disc {
    pub(super) fn draw(self, scene: &mut Scene, grey: f64) {
        let (fill, ink, strength) = if self.chosen {
            (Ink::Text, Ink::Background, 1.0)
        } else {
            (Ink::Quiet, Ink::Text, grey)
        };
        let mut plate = Part::plate(self.rect, fill, Corner::Button)
            .opacity(strength)
            .saying(self.says);
        plate.touch = self.ask.map(Touch::Does);
        scene.add(plate);
        let air = (self.rect.wide - 22.0) / 2.0;
        let mark = Rect::new(self.rect.x + air, self.rect.y + air, 22.0, 22.0);
        scene.add(Part::glyph(mark, ink, self.mark));
    }

    /// The same, whose words come up over it.
    pub(super) fn draw_tipped(self, scene: &mut Scene, grey: f64) {
        let at = scene.parts.len();
        self.draw(scene, grey);
        scene.parts[at].tip = true;
    }
}

/// The disc that puts a title in the viewer's list or takes it out. Until the title's facts are here
/// which of the two it does is not known, and it does nothing.
pub(super) fn list_disc(
    surface: &Surface,
    scene: &mut Scene,
    rect: Rect,
    title: contract::TitleKey,
    detail: Option<&TitleDetail>,
) {
    let listed = detail.is_some_and(|detail| detail.in_list);
    let command = Command::List {
        title,
        in_list: !listed,
    };
    Disc {
        rect,
        mark: if listed { Glyph::Check } else { Glyph::Plus },
        chosen: false,
        says: surface.text(if listed { "list.added" } else { "list.add" }),
        ask: detail.map(|_| Ask::Act(Action::Command { command })),
    }
    .draw_tipped(scene, GREY);
}

/// The one disc for what a viewer thinks, which wears what was said.
pub(super) fn thumb_disc(
    surface: &Surface,
    scene: &mut Scene,
    rect: Rect,
    detail: Option<&TitleDetail>,
) {
    let said = detail.and_then(|detail| detail.rating);
    let (mark, word) = thumb(said);
    if detail.is_some() {
        scene.thumb = Some(rect);
    }
    Disc {
        rect,
        mark,
        chosen: said.is_some(),
        says: surface.text(word),
        ask: detail.map(|_| Ask::Local(LocalMove::Rate)),
    }
    .draw(scene, GREY);
}

/// The three over that disc, while they are up. Drawn after all the rest of its page.
pub(super) fn rating(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) {
    let Some(disc) = scene.thumb.filter(|_| surface.peek.rate_open) else {
        return;
    };
    let rect = three(disc);
    let first = scene.parts.len();
    let mut ground = Part::plate(rect, Ink::Surface, Corner::Button);
    ground.touch = Some(Touch::Does(Ask::Local(LocalMove::Noop)));
    scene.add(ground);
    scene.add(Part::plate(rect, Ink::Text, Corner::Button).opacity(0.12));
    let beside = (rect.wide - 3.0 * DISC) / 2.0;
    let over = (rect.high - DISC) / 2.0;
    for (place, target) in [Rating::Down, Rating::Up, Rating::Love]
        .into_iter()
        .enumerate()
    {
        let on = detail.rating == Some(target);
        let (mark, word) = thumb(Some(target));
        let command = Command::Rate {
            title: detail.title,
            rating: (!on).then_some(target),
        };
        Disc {
            rect: Rect::new(
                rect.x + beside + place as f64 * DISC,
                rect.y + over,
                DISC,
                DISC,
            ),
            mark,
            chosen: on,
            says: surface.text(word),
            ask: Some(Ask::Act(Action::Command { command })),
        }
        .draw_tipped(scene, 0.0);
    }
    scene.overs.push(Over {
        key: RATE_KEY.to_owned(),
        first,
        count: scene.parts.len() - first,
        about: (rect.x, rect.y),
        from: 1.0,
        moves: (0, 0),
        fades: RATE_FADES,
        curves: (EASE_OUT, EASE_IN),
        moving: LINEAR,
        shadow: true,
    });
}

/// The words of the control the pointer is on, over it. Drawn last, after the page is turned over.
pub(super) fn tip(surface: &Surface, scene: &mut Scene) {
    let under = surface.peek.at.and_then(|(x, y)| scene.at(x, y));
    let Some(part) = under
        .or(surface.focus)
        .and_then(|at| scene.parts.get(at))
        .filter(|part| part.tip && !part.says.is_empty())
    else {
        return;
    };
    let (disc, says) = (part.rect, part.says.clone());
    let (high, beside, size) = TIP;
    let long = wide_of(&says, size, 500);
    let middle = disc.x + disc.wide / 2.0;
    let wide = long + 2.0 * beside;
    let rect = Rect::new(middle - wide / 2.0, disc.y - OVER - high, wide, high);
    let first = scene.parts.len();
    // The shared arrow is 12 across and 6 high, 10 down in its box of 24.
    let arrow = Rect::new(middle - 12.0, rect.bottom() - 10.0, 24.0, 24.0);
    for (ink, strength) in [(Ink::Text, 1.0), (Ink::Background, 0.12)] {
        let mut plate = Part::plate(rect, ink, Corner::Face).opacity(strength);
        let mut point = Part::glyph(arrow, ink, Glyph::Caret).opacity(strength);
        plate.past = true;
        point.past = true;
        scene.add(plate);
        scene.add(point);
    }
    let words = Rect::new(rect.x, rect.y, rect.wide, rect.high);
    scene.add(
        Part::words(words, Ink::Background, says.clone(), size, 500)
            .middle()
            .running_past(),
    );
    scene.overs.push(Over {
        key: format!("tip:{says}"),
        first,
        count: scene.parts.len() - first,
        about: (rect.x, rect.y),
        from: 1.0,
        moves: (0, 0),
        fades: TIP_FADES,
        curves: (EASE, EASE),
        moving: LINEAR,
        shadow: false,
    });
}

/// The card, while it is up: over the page and over its bar.
pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let Some(shown) = surface
        .peek
        .open
        .as_ref()
        .filter(|_| scene.window.wide >= WIDE)
    else {
        return;
    };
    let tile = &shown.tile;
    let detail = surface.facts_of(tile.title);
    let (card, about) = place(shown.x, shown.wide, shown.foot, scene.window);
    let art = Rect::new(card.x, card.y, card.wide, card.high - UNDER);
    let first = scene.parts.len();
    let mut ground = Part::plate(card, Ink::Surface, Corner::Panel);
    ground.touch = Some(Touch::Does(Ask::Local(LocalMove::Noop)));
    scene.add(ground);
    face(surface, scene, shown, art);
    controls(surface, scene, shown, detail, card, art.bottom());
    words(surface, scene, shown, detail, card, art.bottom());
    scene.overs.push(Over {
        key: format!("card:{}", tile.title),
        first,
        count: scene.parts.len() - first,
        about,
        from: 1.0 / GROWN,
        moves: CARD_MOVES,
        fades: CARD_FADES,
        curves: (LINEAR, LINEAR),
        moving: GROWS,
        shadow: true,
    });
    if let Some(detail) = detail {
        rating(surface, scene, detail);
    }
}

/// The picture, with the title's lettering or its name in its foot.
fn face(surface: &Surface, scene: &mut Scene, shown: &Shown, art: Rect) {
    let tile = &shown.tile;
    let opens = Touch::Does(Ask::Go(title_address(tile)));
    if let Some(pair) =
        super::browse::chosen_card(scene, art, tile, Corner::PanelHead, Some(shown.wide))
    {
        scene.add(
            Part::plate(art, Ink::Raised, Corner::PanelHead)
                .touched(opens)
                .saying(tile.name.clone()),
        );
        scene.add(pair);
    } else {
        let wide_px = scene.window.picture_px(art.wide);
        let card_px = scene.window.picture_px(shown.wide);
        let card_url =
            super::browse::image_for_width(&tile.images, &TILE_ART, card_px).map(|(url, _)| url);
        let picture = super::browse::image_for_width(&tile.images, &TILE_ART, wide_px).map_or_else(
            || Part::plate(art, Ink::Raised, Corner::PanelHead),
            |(url, role)| {
                let mut part = Part::picture(art, Corner::PanelHead, url.clone())
                    .fitted(role == ImageRole::Poster);
                if let Some(fb) = card_url
                    && fb != url
                {
                    part = part.with_fallback(fb);
                }
                part
            },
        );
        scene.add(picture.touched(opens).saying(tile.name.clone()));
        let half = art.high / 2.0;
        scene.add(Part::scrim(
            Rect::new(art.x, art.y + half, art.wide, half),
            Ink::Surface,
            Corner::Square,
            ScrimDir::BottomToTop,
            0.80,
            0.0,
        ));
        let (size, line, up) = NAME;
        let foot = art.bottom() - up;
        let rect = Rect::new(art.x + IN, foot - line, art.wide - 2.0 * IN, line);
        scene.add(Part::words(rect, Ink::Text, tile.name.clone(), size, 700));
    }
    if shown.kind == SectionKind::Ranked {
        let (inside, wide, high, size, line) = TEN;
        let y = if tile
            .card
            .as_ref()
            .is_some_and(|card| card.top + card.high / 2 < 500)
        {
            art.bottom() - inside - high
        } else {
            art.y + inside
        };
        let mark = Rect::new(art.x + inside, y, wide, high);
        scene.add(Part::plate(mark, Ink::Join, Corner::Face));
        let words = surface.text("badge.top_10");
        let rows = super::letters::lines_of(&words, size, 800, wide, 2) as f64;
        let rect = Rect::new(
            mark.x,
            mark.y + (high - rows * line) / 2.0,
            wide,
            rows * line,
        );
        scene.add(
            Part::words(rect, Ink::JoinText, words, size, 800)
                .leading(line)
                .middle(),
        );
    }
}

fn controls(
    surface: &Surface,
    scene: &mut Scene,
    shown: &Shown,
    detail: Option<&TitleDetail>,
    card: Rect,
    foot: f64,
) {
    let title = shown.tile.title;
    let y = foot + TO_CONTROLS;
    let (wide, high) = PLAY;
    let button = Rect::new(card.x + IN, y, wide, high);
    let resumes = detail.and_then(|detail| detail.resume.as_ref());
    let coming = detail.is_some_and(|detail| detail.available_from.is_some());
    let reminded = detail.is_some_and(|detail| detail.reminder_set);
    let under_way =
        shown.tile.percent.is_some_and(|p| p > 0) || resumes.is_some_and(|r| r.position_s > 0);
    let (mark, word) = match (coming, reminded, under_way) {
        (true, true, _) => (Glyph::Check, "remind.set"),
        (true, false, _) => (Glyph::Bell, "remind.me"),
        (false, _, true) => (Glyph::Play, "title.resume"),
        (false, _, false) => (Glyph::Play, "common.play"),
    };
    let ask = if coming {
        Some(Action::Command {
            command: Command::Remind {
                title,
                on: !reminded,
            },
        })
    } else {
        // Where a series plays from is known once its page is read.
        (detail.is_some() || title.kind() != TitleKind::Tv).then(|| Action::Play {
            title,
            episode: resumes.and_then(|resume| resume.episode.clone()),
        })
    };
    let mut plate = Part::plate(button, Ink::Text, Corner::Button).saying(surface.text(word));
    plate.touch = ask.map(|ask| Touch::Does(Ask::Act(ask)));
    scene.add(plate);
    scene.add(Part::glyph(
        Rect::new(
            button.x + (wide - 24.0) / 2.0,
            y + (high - 24.0) / 2.0,
            24.0,
            24.0,
        ),
        Ink::Background,
        mark,
    ));
    let mut x = button.right() + BETWEEN;
    let mut next = || {
        let rect = Rect::new(x, y, DISC, DISC);
        x += DISC + BETWEEN;
        rect
    };
    list_disc(surface, scene, next(), title, detail);
    thumb_disc(surface, scene, next(), detail);
    if shown.kind == SectionKind::Continue {
        let command = Command::Hide { title };
        Disc {
            rect: next(),
            mark: Glyph::Close,
            chosen: false,
            says: surface.text("row.continue.remove"),
            ask: Some(Ask::Act(Action::Command { command })),
        }
        .draw_tipped(scene, GREY);
    }
    Disc {
        rect: Rect::new(card.right() - IN - DISC, y, DISC, DISC),
        mark: Glyph::ChevronDown,
        chosen: false,
        says: surface.text("common.more_info"),
        ask: Some(Ask::Go(title_address(&shown.tile))),
    }
    .draw_tipped(scene, GREY);
}

fn words(
    surface: &Surface,
    scene: &mut Scene,
    shown: &Shown,
    detail: Option<&TitleDetail>,
    card: Rect,
    foot: f64,
) {
    let tile = &shown.tile;
    let inside = Rect::new(card.x + IN, foot + TO_FACTS, card.wide - 2.0 * IN, LINE);
    // All of it opens the title.
    let top = foot + TO_CONTROLS + PLAY.1;
    scene.add(
        Part::plate(
            Rect::new(card.x, top, card.wide, card.bottom() - top),
            Ink::Surface,
            Corner::Square,
        )
        .opacity(0.0)
        .touched(Touch::Does(Ask::Go(title_address(tile))))
        .saying(tile.name.clone()),
    );
    let kind = if tile.title.kind() == TitleKind::Tv {
        "title.kind.series"
    } else {
        "title.kind.film"
    };
    let mut x = inside.x;
    let fact = |scene: &mut Scene, x: f64, words: String| {
        let long = wide_of(&words, FACT, 400);
        let room = Rect::new(x, inside.y, (long + 2.0).min(inside.right() - x), LINE);
        if room.wide > 0.0 {
            scene.add(Part::words(room, Ink::Muted, words, FACT, 400));
        }
        x + long + BETWEEN
    };
    x = fact(scene, x, surface.text(kind));
    if let Some(mark) = detail.and_then(|detail| detail.age.as_ref()) {
        let ticket = Ticket::new(mark, TICKET);
        let long = wide_of_ticket(&ticket);
        scene.add(Part::ticket(Rect::new(x, inside.y, long, LINE), ticket));
        x += long + BETWEEN;
    }
    if let Some(detail) = detail {
        let long = if detail.seasons.is_empty() {
            detail.runtime_min.map(|minutes| length(surface, minutes))
        } else {
            surface.seasons(detail.seasons.len())
        };
        if let Some(words) = long {
            fact(scene, x, words);
        }
    }
    let line = Rect::new(inside.x, foot + TO_KINDS, inside.wide, LINE);
    if let Some(percent) = tile.percent.filter(|percent| *percent > 0) {
        let bar = Rect::new(line.x, line.y + (LINE - 3.0) / 2.0, line.wide, 3.0);
        scene.add(Part::plate(bar, Ink::Text, Corner::ChipEnd).opacity(0.24));
        let done = bar.wide * f64::from(percent.min(100)) / 100.0;
        scene.add(Part::plate(
            Rect::new(bar.x, bar.y, done.max(bar.high), bar.high),
            Ink::Accent,
            Corner::ChipEnd,
        ));
        return;
    }
    let kinds = detail
        .map(|detail| &detail.genres)
        .filter(|kinds| !kinds.is_empty())
        .unwrap_or(&tile.tags);
    let mut x = line.x;
    let dot = wide_of("\u{2022}", KIND, 400);
    for (at, kind) in kinds.iter().take(3).enumerate() {
        if at > 0 {
            let rect = Rect::new(x + BETWEEN, line.y, dot + 2.0, LINE);
            if rect.right() > line.right() {
                break;
            }
            scene.add(Part::words(rect, Ink::Text, "\u{2022}", KIND, 400).opacity(0.40));
            x += dot + 2.0 * BETWEEN;
        }
        let long = wide_of(kind, KIND, 400);
        let room = (long + 2.0).min(line.right() - x);
        if room <= 0.0 {
            break;
        }
        let rect = Rect::new(x, line.y, room, LINE);
        scene.add(Part::words(rect, Ink::Text, kind.clone(), KIND, 400));
        x += long;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = include_str!("../../../web/style.css");
    const WEB: &str = include_str!("../../../web/src/surfaces/peek.rs");

    /// The one rule of the web's sheet that begins like this, up to its first inner rule.
    fn rule(name: &str) -> &'static str {
        let block = SHEET
            .split_once("/* The card over a tile")
            .expect("the block of the card")
            .1;
        let from = block.find(name).unwrap_or_else(|| panic!("no {name}"));
        block[from..].lines().next().unwrap_or_default()
    }

    fn holds(name: &str, said: &[String]) {
        for each in said {
            assert!(rule(name).contains(each.as_str()), "{name} has no {each}");
        }
    }

    /// A painter's `cubic-bezier` in the sheet's own words.
    fn curve(at: [f64; 4]) -> String {
        format!("cubic-bezier({}, {}, {}, {})", at[0], at[1], at[2], at[3])
    }

    /// The three desktops draw one card. This holds the window's numbers to the web's.
    #[test]
    fn every_number_is_the_webs() {
        for said in [
            format!("const RESTS_MS: i32 = {};", RESTS.as_millis()),
            format!("const RATE_RESTS_MS: i32 = {};", RATE_RESTS.as_millis()),
            format!("const GROWN: f64 = {GROWN:?};"),
            format!("const UNDER: f64 = {UNDER:?};"),
            format!("const CLEAR: f64 = {CLEAR:?};"),
            format!("const WIDE: f64 = {WIDE:?};"),
        ] {
            assert!(WEB.contains(&said), "the web's card has no `{said}`");
        }
        let grows = curve(GROWS);
        holds(
            "  .peek {",
            &[
                format!("peek-grows {}ms {grows}", CARD_MOVES.0),
                format!("peek-seen {}ms linear", CARD_FADES.0),
                "box-shadow: 0 8px 24px rgb(0 0 0 / 50%)".into(),
            ],
        );
        holds(
            "    &.leaving {",
            &[
                format!("peek-shrinks {}ms {grows}", CARD_MOVES.1),
                format!("peek-gone {}ms linear", CARD_FADES.1),
            ],
        );
        holds(
            "    & .solid {",
            &[format!("width: {}px; height: {}px", PLAY.0, PLAY.1)],
        );
        holds(
            "  .peek-name {",
            &[
                format!("padding: 0 {IN}px {}px", NAME.2),
                format!("font-size: {}px", NAME.0),
                format!("line-height: {}px", NAME.1),
            ],
        );
        let (inside, wide, high, size, line) = TEN;
        holds(
            "  .peek-ten {",
            &[
                format!("top: {inside}px; inset-inline-start: {inside}px"),
                format!("width: {wide}px; height: {high}px"),
                format!("font-size: {size}px; font-weight: 800; line-height: {line}px"),
            ],
        );
        holds(
            "  .peek-does {",
            &[format!(
                "gap: {BETWEEN}px; padding: {TO_CONTROLS}px {IN}px 0"
            )],
        );
        // The words begin 20 under the controls, one line and 16 apart.
        assert!((TO_CONTROLS + PLAY.1 + 20.0 - TO_FACTS).abs() < 0.01);
        assert!((TO_FACTS + LINE + 16.0 - TO_KINDS).abs() < 0.01);
        holds(
            "  .peek-words {",
            &[
                "gap: 16px".into(),
                format!("height: {}px", UNDER - TO_CONTROLS - PLAY.1),
                format!("padding: 20px {IN}px 0"),
            ],
        );
        holds("  .peek-facts {", &[format!("font-size: {FACT}px")]);
        holds("    & > .age {", &[format!("font-size: {TICKET}px")]);
        holds("  .peek-kinds {", &[format!("font-size: {KIND}px")]);
        holds(
            "  .rate-three {",
            &[
                format!("bottom: calc(100% + {OVER}px)"),
                format!("width: {}px; height: {}px", THREE.0, THREE.1),
                format!("opacity {}ms ease-in,", RATE_FADES.1),
            ],
        );
        holds(
            "  .rating-group.open > .rate-three {",
            &[format!("opacity {}ms ease-out", RATE_FADES.0)],
        );
        holds(
            "  .tip {",
            &[
                format!("bottom: calc(100% + {OVER}px)"),
                format!("height: {}px; padding: 0 {}px", TIP.0, TIP.1),
                format!("font-size: {}px; font-weight: 500", TIP.2),
                format!("opacity {}ms ease,", TIP_FADES.1),
            ],
        );
    }

    /// A card begins on its own tile, and stays inside the margins and the window.
    #[test]
    fn a_card_grows_out_of_its_own_tile() {
        let window = Window::new(1440.0, 900.0);
        for x in [48.0, 580.0, 1129.6] {
            for foot in [200.0, 500.0, 860.0] {
                let (card, about) = place(x, 262.4, foot, window);
                let from = 1.0 / GROWN;
                let left = about.0 + (card.x - about.0) * from;
                let under = about.1 + (card.bottom() - UNDER - about.1) * from;
                assert!((left - x).abs() < 0.01 && (under - foot).abs() < 0.01);
                assert!(card.x >= 48.0 && card.right() <= 1392.01);
                assert!(card.y >= CLEAR && card.bottom() <= 900.0 - CLEAR + 0.01);
            }
        }
    }

    #[test]
    fn hover_card_uses_wider_url_at_2x_with_card_url_as_fallback_and_no_fallback_at_1x() {
        use super::super::scene::Mark;
        use contract::screen::{Image, ImageRole, SectionKind, Tile};
        use contract::{TitleKey, TitleKind};

        let tile = Tile {
            title: TitleKey::new(TitleKind::Movie, 42).expect("key"),
            name: String::from("Test Film"),
            images: vec![
                Image {
                    role: ImageRole::Backdrop,
                    url: String::from("/w1280/b.jpg"),
                    width: Some(1280),
                },
                Image {
                    role: ImageRole::Backdrop,
                    url: String::from("/w780/b.jpg"),
                    width: Some(780),
                },
                Image {
                    role: ImageRole::Backdrop,
                    url: String::from("/w500/b.jpg"),
                    width: Some(500),
                },
            ],
            episode: None,
            percent: None,
            card: None,
            badges: Vec::new(),
            tags: Vec::new(),
        };
        let shown = Shown {
            tile,
            kind: SectionKind::Row,
            x: 48.0,
            wide: 262.4,
            foot: 500.0,
        };
        let surface = Surface::new();
        // At 2x (1440x900): card is 525px -> w780, grown hover card is 788px -> w1280 with w780 fallback.
        let mut scene_2x = Scene::new(
            super::super::Face::Browse,
            Window::new(1440.0, 900.0).with_scale(2.0),
        );
        let art = Rect::new(48.0, 200.0, 262.4 * GROWN, 262.4 * GROWN * 9.0 / 16.0);
        face(&surface, &mut scene_2x, &shown, art);
        let pic_2x = scene_2x
            .parts
            .iter()
            .find(|p| matches!(p.mark, Mark::Picture { .. }))
            .expect("2x picture");
        assert_eq!(
            pic_2x.mark,
            Mark::Picture {
                url: String::from("/w1280/b.jpg")
            }
        );
        assert_eq!(pic_2x.fallback.as_deref(), Some("/w780/b.jpg"));

        // At 1x (1440x900): card is 263px -> w500, grown hover card is 394px -> w500 (same URL, no fallback).
        let mut scene_1x = Scene::new(
            super::super::Face::Browse,
            Window::new(1440.0, 900.0).with_scale(1.0),
        );
        face(&surface, &mut scene_1x, &shown, art);
        let pic_1x = scene_1x
            .parts
            .iter()
            .find(|p| matches!(p.mark, Mark::Picture { .. }))
            .expect("1x picture");
        assert_eq!(
            pic_1x.mark,
            Mark::Picture {
                url: String::from("/w500/b.jpg")
            }
        );
        assert_eq!(pic_1x.fallback, None);
    }
}
