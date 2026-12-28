//! The way in: the door, signing in, making an account, choosing a new password, and answering a
//! device that shows a code.
//!
//! The pages stand on the window itself with no card round them. They hand the core what was typed
//! and draw where the core says it stands; what to send, what a refusal means and when a code may
//! be asked for again are the core's. The shell resolves the server address before it opens the
//! host, so nothing here names one.

use contract::address;
use contract::core_msg::{AccountStep, AccountStepState, Action, DeviceSignInState};
use contract::screen::{ImageRole, TitleDetail};
use qrcodegen::{QrCode, QrCodeEcc};

use super::browse::about_wide;
use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, SignInMode, Surface, sizes};

/// How wide the column every page of signing in stands in is.
const COLUMN: f64 = 440.0;
pub(super) const FIELD_HIGH: f64 = 64.0;
pub(super) const BOX_HIGH: f64 = 84.0;
const PILL_HIGH: f64 = 56.0;
/// Where the column starts on a window tall enough to give it room above.
const COLUMN_TOP: f64 = 148.0;

/// The largest box a picture has on the wall, and how wide the boxes of a row are, in turn. No two
/// rows next to each other begin alike.
const CELL_HIGH: f64 = 212.0;
const CELL_GAP: f64 = 12.0;
const CELLS_WIDE: [f64; 7] = [377.0, 300.0, 377.0, 170.0, 377.0, 330.0, 250.0];
const LEAN: f64 = 8.0;
const WALL_SCALE: f64 = 1.08;
/// Fewer than this repeat too plainly to be a wall.
const FEWEST: usize = 5;
const MOST: usize = 24;

/// The wide pictures of these titles, one from each title before a second from any, each once.
pub(super) fn wall_pictures(titles: &[TitleDetail]) -> Vec<String> {
    let each: Vec<Vec<&str>> = titles
        .iter()
        .map(|title| {
            title
                .images
                .iter()
                .filter(|image| matches!(image.role, ImageRole::Backdrop | ImageRole::Still))
                .map(|image| image.url.as_str())
                .collect()
        })
        .collect();
    let deepest = each.iter().map(Vec::len).max().unwrap_or(0);
    let mut found: Vec<String> = Vec::new();
    for turn in 0..deepest {
        for url in each.iter().filter_map(|urls| urls.get(turn)) {
            if !url.is_empty() && found.len() < MOST && !found.iter().any(|kept| kept == url) {
                found.push((*url).to_owned());
            }
        }
    }
    found
}

/// A code in two halves, the way it is read out loud.
pub(super) fn in_halves(code: &str) -> String {
    let plain: Vec<char> = code.chars().filter(|mark| mark.is_alphanumeric()).collect();
    if plain.len() < 6 {
        return plain.into_iter().collect();
    }
    let (first, second) = plain.split_at(plain.len().div_ceil(2));
    first
        .iter()
        .chain(std::iter::once(&'\u{A0}'))
        .chain(second)
        .collect()
}

/// The one light a page of signing in has: the brand's own, from above the window, and gone before
/// the lower half.
pub(super) fn wash(scene: &mut Scene) {
    let (wide, high) = (scene.window.wide, scene.window.high);
    scene.add(Part::scrim(
        Rect::new(-0.7 * wide, -0.2 * high, 2.4 * wide, 0.85 * high),
        Ink::Accent,
        Corner::Square,
        ScrimDir::Glow,
        0.33,
        0.0,
    ));
}

/// The row at the top of a page of signing in: Back, and whose service this is.
pub(super) fn bar(surface: &Surface, scene: &mut Scene, back: Option<Ask>) {
    let mut x = sizes::margin(scene.window.wide);
    if let Some(ask) = back {
        let round = Rect::new(x, (sizes::BAR_HIGH - 32.0) / 2.0, 32.0, 32.0);
        scene.add(
            Part::plate(round, Ink::Text, Corner::Button)
                .opacity(0.10)
                .touched(Touch::Does(ask))
                .saying(surface.text("common.back")),
        );
        scene.add(Part::glyph(
            Rect::new(round.x + 8.0, round.y + 8.0, 16.0, 16.0),
            Ink::Text,
            Glyph::Back,
        ));
        x += 32.0 + 14.0;
    }
    let mut lockup = Part::plate(
        Rect::new(x, (sizes::BAR_HIGH - 24.0) / 2.0, 122.0, 24.0),
        Ink::Text,
        Corner::Square,
    );
    lockup.mark = Mark::Lockup;
    scene.add(lockup);
}

/// How many lines these words take. A box is made for this many, so it runs a little wide.
pub(super) fn lines(text: &str, size: f64, wide: f64) -> f64 {
    (about_wide(text, size) * 0.95 / wide.max(1.0))
        .ceil()
        .clamp(1.0, 5.0)
}

/// Where the next part of a page goes: down one column, top to bottom.
struct Column<'a> {
    surface: &'a Surface,
    scene: &'a mut Scene,
    x: f64,
    y: f64,
    wide: f64,
}

impl Column<'_> {
    fn room(&mut self, high: f64) -> &mut Self {
        self.y += high;
        self
    }

    fn take(&mut self, high: f64) -> Rect {
        let rect = Rect::new(self.x, self.y, self.wide, high);
        self.y += high;
        rect
    }

    fn heading(&mut self, label: &str) {
        let words = self.surface.text(label);
        let high = 42.0 * lines(&words, 34.0, self.wide * 1.06);
        let at = self.take(high);
        self.scene.add(
            Part::words(at, Ink::Text, words, 34.0, 700)
                .displayed()
                .leading(42.0),
        );
    }

    /// Running words, with one stretch of them standing out.
    fn says(&mut self, words: &str, size: f64, line: f64, ink: Ink, loud: Option<&str>) {
        if words.is_empty() {
            return;
        }
        let at = self.take(line * lines(words, size, self.wide));
        let mut part = Part::words(at, ink, words, size, 400).leading(line);
        if let Some(stretch) = loud {
            part = part.loud(stretch);
        }
        self.scene.add(part);
    }

    fn lead(&mut self, label: &str) {
        let words = self.surface.text(label);
        self.room(8.0).says(&words, 16.0, 24.0, Ink::Muted, None);
    }

    /// Where the code went, with the address standing out so a slip in it is seen.
    fn sent(&mut self) {
        let surface = self.surface;
        let email = surface.text_in(Field::Email).trim().to_owned();
        let whole = |n: u32| format!("\u{2068}{}\u{2069}", surface.in_digits(&n.to_string()));
        let words = surface
            .text("signin.code.sent")
            .replace("{n}", &whole(surface.code_digits()))
            .replace("{minutes}", &whole(surface.code_minutes()))
            .replace("{email}", &format!("\u{2068}{email}\u{2069}"));
        self.room(8.0)
            .says(&words, 16.0, 24.0, Ink::Muted, Some(&email));
    }

    fn field(&mut self, which: Field, label: &str) {
        let at = self.take(FIELD_HIGH);
        entry(self.surface, self.scene, at, which, label);
    }

    fn boxes(&mut self) {
        let at = self.take(BOX_HIGH);
        let digits = self.surface.code_digits().max(1) as usize;
        digit_boxes(
            self.surface,
            self.scene,
            at,
            Field::Code,
            digits,
            "signin.code",
        );
    }

    /// The one thing a page is for, or the quiet other way. Nothing can be pressed while an answer
    /// is on its way.
    fn pill(&mut self, label: &str, quiet: bool, busy: Option<AccountStep>, ask: Ask) {
        let words = self.surface.text(label);
        let at = self.take(PILL_HIGH);
        let working = busy.is_some_and(|step| self.surface.stands(step, AccountStepState::Sending));
        let mut plate = Part::plate(
            at,
            if quiet { Ink::Text } else { Ink::Accent },
            Corner::Button,
        )
        .opacity(match (quiet, working) {
            (true, _) => 0.14,
            (false, true) => 0.55,
            (false, false) => 1.0,
        })
        .saying(words.clone());
        if !self.surface.sending() {
            plate = plate.touched(Touch::Does(ask));
        }
        self.scene.add(plate);
        self.scene.add(
            Part::words(at, Ink::Text, words, 17.0, 600)
                .middle()
                .opacity(if working { 0.6 } else { 1.0 }),
        );
    }

    fn or(&mut self) {
        let words = self.surface.text("signin.or");
        self.room(14.0);
        let at = self.take(20.0);
        self.scene
            .add(Part::words(at, Ink::Muted, words, 15.0, 400).middle());
        self.room(14.0);
    }

    /// Words that can be pressed, in the middle of the column.
    fn link(&mut self, label: &str, ask: Ask) {
        let words = self.surface.text(label);
        let row = self.take(24.0);
        let wide = (about_wide(&words, 16.0) + 24.0).min(row.wide);
        let at = Rect::new(row.x + (row.wide - wide) / 2.0, row.y, wide, row.high);
        self.scene.add(pressed(
            Part::words(at, Ink::Text, words.clone(), 16.0, 500).middle(),
            words,
            ask,
        ));
    }

    /// Words that can be pressed after words, or a picture, that explain them.
    fn way(&mut self, lead: Option<&str>, icon: Option<Glyph>, label: &str, ask: Ask) {
        let word = self.surface.text(label);
        // A question that still wants the service's name says nothing until the name is here.
        let lead = lead
            .map(|key| self.surface.text(key))
            .filter(|said| !said.is_empty() && !said.contains('{'));
        let words = lead.map_or_else(|| word.clone(), |said| format!("{said} {word}"));
        let row = self.take(24.0);
        let mut at = row;
        if let Some(kind) = icon {
            self.scene.add(Part::glyph(
                Rect::new(row.x, row.y + 3.0, 18.0, 18.0),
                Ink::Text,
                kind,
            ));
            at.x += 26.0;
            at.wide -= 26.0;
        }
        at.wide = at.wide.min(about_wide(&words, 16.0) * 1.05 + 12.0);
        self.scene.add(pressed(
            Part::words(at, Ink::Muted, words.clone(), 16.0, 400).loud(word),
            words,
            ask,
        ));
    }

    /// What went wrong, beside the lines it is about.
    fn trouble(&mut self) {
        let Some(words) = self.surface.trouble() else {
            return;
        };
        self.room(14.0);
        let inset = 23.0;
        let at = self.take(22.0 * lines(&words, 15.0, self.wide - inset));
        self.scene.add(Part::glyph(
            Rect::new(at.x, at.y + 3.5, 15.0, 15.0),
            Ink::Join,
            Glyph::Alert,
        ));
        self.scene.add(
            Part::words(
                Rect::new(at.x + inset, at.y, at.wide - inset, at.high),
                Ink::Text,
                words,
                15.0,
                500,
            )
            .leading(22.0),
        );
    }

    fn hint(&mut self) {
        let least = self.surface.password_min();
        let words = self
            .surface
            .filled(
                "signup.password.hint",
                "n",
                &self.surface.in_digits(&least.to_string()),
            )
            .unwrap_or_default();
        self.room(10.0).says(&words, 14.0, 20.0, Ink::Muted, None);
    }

    /// Counts down to when another code may be asked for, then is the words that ask.
    fn resend(&mut self, step: AccountStep) {
        self.room(20.0);
        let left = self.surface.resend_left();
        if left == 0 {
            self.link("signin.code.resend", Ask::Local(LocalMove::SendAgain(step)));
            return;
        }
        let clock = self
            .surface
            .in_digits(&format!("{}:{:02}", left / 60, left % 60));
        let words = self
            .surface
            .filled("signin.code.resend_in", "time", &clock)
            .unwrap_or_default();
        let at = self.take(24.0);
        self.scene
            .add(Part::words(at, Ink::Muted, words, 16.0, 500).middle());
    }
}

fn pressed(part: Part, says: String, ask: Ask) -> Part {
    part.saying(says).touched(Touch::Does(ask))
}

/// The line round a field: thin and quiet, and solid while the field is in use.
fn frame(rect: Rect, on: bool) -> Part {
    let (alpha, wide) = if on { (1.0, 2.0) } else { (0.34, 1.0) };
    Part::plate(rect, Ink::Background, Corner::Field)
        .opacity(0.62)
        .border(Ink::Text, alpha, wide)
}

/// A box for each digit, across the whole of `at`. Their order is a number's on every page. A PIN
/// shows that a digit is there and not which.
pub(super) fn digit_boxes(
    surface: &Surface,
    scene: &mut Scene,
    at: Rect,
    which: Field,
    digits: usize,
    label: &str,
) {
    let gap = 12.0;
    let wide = (at.wide - gap * (digits as f64 - 1.0)) / digits as f64;
    let typed: Vec<char> = surface.text_in(which).chars().collect();
    let on = surface.caret == Some(which);
    for place in 0..digits {
        let column = if surface.rtl {
            digits - 1 - place
        } else {
            place
        };
        let cell = Rect::new(at.x + column as f64 * (wide + gap), at.y, wide, at.high);
        let here = on && place == typed.len().min(digits - 1);
        scene.add(frame(cell, here));
        if let Some(digit) = typed.get(place) {
            let shown = if which.secret() { '\u{2022}' } else { *digit };
            scene.add(Part::words(cell, Ink::Text, shown.to_string(), 32.0, 600).middle());
        } else if here {
            let stroke = Rect::new(
                cell.x + cell.wide / 2.0 - 1.0,
                cell.y + (cell.high - 30.0) / 2.0,
                2.0,
                30.0,
            );
            scene.add(Part::plate(stroke, Ink::Text, Corner::Square));
        }
    }
    // One field under all of them, so a reader meets a code and not four letters.
    scene.add(
        Part::plate(at, Ink::Text, Corner::Field)
            .opacity(0.0)
            .touched(Touch::Field(which))
            .saying(surface.text(label)),
    );
}

/// One line to type in. Its name stands in it, and moves up out of the way of what is typed.
pub(super) fn entry(surface: &Surface, scene: &mut Scene, at: Rect, which: Field, label: &str) {
    let name = surface.text(label);
    let on = surface.caret == Some(which);
    let typed = surface.text_in(which);
    let raised = on || !typed.is_empty();
    // The eye is offered where a password is, and never over a PIN.
    let eye = matches!(
        which,
        Field::Password | Field::NewPassword | Field::StepUpPassword
    );
    let inside = at.wide - 32.0 - if eye { 36.0 } else { 0.0 };
    scene.add(
        frame(at, on)
            .touched(Touch::Field(which))
            .saying(name.clone()),
    );
    let (box_at, ink, size, weight, alpha) = if raised {
        let line = Rect::new(at.x + 16.0, at.y + 12.0, inside, 18.0);
        (line, Ink::Muted, 12.0, 500, 1.0)
    } else {
        let line = Rect::new(at.x + 16.0, at.y + 20.0, inside, 24.0);
        (line, Ink::Text, 17.0, 400, 0.72)
    };
    scene.add(Part::words(box_at, ink, name, size, weight).opacity(alpha));
    let line = Rect::new(at.x + 16.0, at.y + 30.0, inside, 22.0);
    let shown = if which.secret() && !(eye && surface.password_shown) {
        "\u{2022}".repeat(typed.chars().count())
    } else {
        typed.to_owned()
    };
    if !shown.is_empty() {
        scene.add(Part::words(line, Ink::Text, shown.clone(), 17.0, 400));
    }
    if on {
        let mut caret = Part::plate(line, Ink::Text, Corner::Square);
        caret.mark = Mark::Caret {
            after: shown,
            size: 17.0,
        };
        scene.add(caret);
    }
    if eye {
        let round = Rect::new(at.right() - 50.0, at.y + 10.0, 44.0, 44.0);
        let (glyph, says) = if surface.password_shown {
            (Glyph::EyeOff, "signin.password.hide")
        } else {
            (Glyph::Eye, "signin.password.show")
        };
        scene.add(
            Part::plate(round, Ink::Text, Corner::Button)
                .opacity(0.0)
                .touched(Touch::Does(Ask::Local(LocalMove::ShowPassword)))
                .saying(surface.text(says)),
        );
        scene.add(Part::glyph(
            Rect::new(round.x + 12.0, round.y + 12.0, 20.0, 20.0),
            Ink::Muted,
            glyph,
        ));
    }
}

/// The door: today's titles behind one headline and one line to start on.
pub(super) fn landing(surface: &Surface, scene: &mut Scene) {
    let (wide, high) = (scene.window.wide, scene.window.high);
    if surface.wall.len() >= FEWEST {
        wall(surface, scene);
    } else {
        wash(scene);
    }
    bar(surface, scene, None);
    let margin = sizes::margin(wide);

    let words = surface.text("door.sign_in");
    let sign_in_w = (about_wide(&words, 15.0) + 38.0).max(84.0);
    let sign_in = Rect::new(
        wide - margin - sign_in_w,
        (sizes::BAR_HIGH - 36.0) / 2.0,
        sign_in_w,
        36.0,
    );
    scene.add(pressed(
        Part::plate(sign_in, Ink::Accent, Corner::Button),
        words.clone(),
        Ask::Local(LocalMove::OpenSignIn(SignInMode::Password)),
    ));
    scene.add(Part::words(sign_in, Ink::AccentText, words, 15.0, 600).middle());

    let room = sizes::content(wide);
    let headline = surface.text("door.watch");
    let largest = if wide < 920.0 { 56.0 } else { 76.0 };
    let size = (room / (about_wide(&headline, 1.0) * 1.05).max(1.0)).clamp(28.0, largest);
    let head_high = (size * 1.2).ceil();
    let lead = surface.text("door.lead");
    let lead_high = 26.0 * lines(&lead, 18.0, room);
    let join = surface.text("door.join");
    let join_w = (about_wide(&join, 21.0) + 28.0 + 60.0).max(208.0);
    let beside = room >= 260.0 + 10.0 + join_w;
    let form_high = if beside {
        FIELD_HIGH
    } else {
        2.0 * FIELD_HIGH + 10.0
    };
    let block = head_high + 14.0 + lead_high + 24.0 + form_high;
    let mut y = ((high - block) / 2.0).max(sizes::BAR_HIGH);
    scene.add(
        Part::words(
            Rect::new(margin, y, room, head_high),
            Ink::Text,
            headline,
            size,
            800,
        )
        .displayed()
        .middle(),
    );
    y += head_high + 14.0;
    scene.add(
        Part::words(
            Rect::new(margin, y, room, lead_high),
            Ink::Text,
            lead,
            18.0,
            500,
        )
        .middle()
        .leading(26.0),
    );
    y += lead_high + 24.0;
    let (field, button) = if beside {
        let field_w = (room - 10.0 - join_w).min(380.0);
        let x = (wide - field_w - 10.0 - join_w) / 2.0;
        (
            Rect::new(x, y, field_w, FIELD_HIGH),
            Rect::new(x + field_w + 10.0, y, join_w, FIELD_HIGH),
        )
    } else {
        let w = room.min(COLUMN);
        let x = (wide - w) / 2.0;
        (
            Rect::new(x, y, w, FIELD_HIGH),
            Rect::new(x, y + FIELD_HIGH + 10.0, w, FIELD_HIGH),
        )
    };
    entry(surface, scene, field, Field::Email, "signin.email");
    scene.add(pressed(
        Part::plate(button, Ink::Accent, Corner::Button),
        join.clone(),
        Ask::Local(LocalMove::OpenSignIn(SignInMode::Join)),
    ));
    let from = ((button.wide - about_wide(&join, 21.0) - 28.0) / 2.0).max(16.0);
    let point = button.right() - from - 16.0;
    scene.add(
        Part::words(
            Rect::new(
                button.x + 8.0,
                button.y,
                point - 12.0 - button.x - 8.0,
                button.high,
            ),
            Ink::AccentText,
            join,
            21.0,
            700,
        )
        .ending(),
    );
    scene.add(Part::glyph(
        Rect::new(
            point - 2.0,
            button.y + (button.high - 20.0) / 2.0,
            20.0,
            20.0,
        ),
        Ink::AccentText,
        Glyph::ChevronRight,
    ));
}

/// The leaning wall of pictures, under a shade that keeps the middle dark enough to read on.
fn wall(surface: &Surface, scene: &mut Scene) {
    let (wide, high) = (scene.window.wide, scene.window.high);
    let pictures = &surface.wall;
    // A step that shares no factor with how many pictures there are, so a row uses all of them
    // before one comes round again.
    let step = [5, 3, 2]
        .into_iter()
        .find(|step| !pictures.len().is_multiple_of(*step))
        .unwrap_or(1);
    let (sin, cos) = LEAN.to_radians().sin_cos();
    // Leaning uncovers the corners, so the wall is hung past every edge.
    let rows = (high * 1.5 / (CELL_HIGH + CELL_GAP)).ceil() as usize + 2;
    let across = wide * 0.85 + 400.0;
    for row in 0..rows {
        let y = (row as f64 - (rows as f64 - 1.0) / 2.0) * (CELL_HIGH + CELL_GAP);
        let mut x = -across - if row % 2 == 0 { 0.0 } else { 210.0 };
        let mut column = 0;
        while x < across {
            let cell = CELLS_WIDE[(column + row * 2) % CELLS_WIDE.len()];
            let (mid, w, h) = (x + cell / 2.0, cell * WALL_SCALE, CELL_HIGH * WALL_SCALE);
            let at_x = wide / 2.0 + (mid * cos - y * sin) * WALL_SCALE;
            let at_y = high / 2.0 + (mid * sin + y * cos) * WALL_SCALE;
            let reach = w.hypot(h) / 2.0;
            if at_x + reach > 0.0
                && at_x - reach < wide
                && at_y + reach > 0.0
                && at_y - reach < high
            {
                let picture = &pictures[(column * step + row * 3) % pictures.len()];
                scene.add(
                    Part::picture(
                        Rect::new(at_x - w / 2.0, at_y - h / 2.0, w, h),
                        Corner::Card,
                        picture.clone(),
                    )
                    .leaning(LEAN),
                );
            }
            x += cell + CELL_GAP;
            column += 1;
        }
    }
    let whole = Rect::new(0.0, 0.0, wide, high);
    scene.add(Part::plate(whole, Ink::Background, Corner::Square).opacity(0.52));
    let shade = |rect: Rect, dir: ScrimDir, from: f64| {
        Part::scrim(rect, Ink::Background, Corner::Square, dir, from, 0.0)
    };
    scene.add(shade(
        Rect::new(0.0, 0.0, wide, high * 0.26),
        ScrimDir::TopToBottom,
        0.85,
    ));
    scene.add(shade(
        Rect::new(0.0, high * 0.62, wide, high * 0.38),
        ScrimDir::BottomToTop,
        0.95,
    ));
    scene.add(shade(
        Rect::new(0.0, high * 0.05, wide, high * 0.9),
        ScrimDir::Middle,
        0.70,
    ));
}

/// Signing in, making an account and choosing a new password.
pub(super) fn sign_in(surface: &Surface, scene: &mut Scene) {
    wash(scene);
    if surface.sign_in_mode == SignInMode::Phone {
        phone(surface, scene);
    } else {
        // Laid out once to know how tall it is: a page taller than its window starts higher, and
        // one that still does not fit is scrolled.
        let high = page_high(surface, scene);
        let top = column_top(scene.window.high, high);
        page(
            surface,
            scene,
            top - surface.down.min(travel(scene.window.high, high)),
        );
    }
    bar(surface, scene, Some(Ask::Local(LocalMove::SignInBack)));
}

fn column_top(window: f64, page: f64) -> f64 {
    let wanted = (window * 0.165).clamp(sizes::BAR_HIGH, COLUMN_TOP);
    wanted.min((window - page - 28.0).max(sizes::BAR_HIGH))
}

fn travel(window: f64, page: f64) -> f64 {
    (column_top(window, page) + page + 28.0 - window).max(0.0)
}

fn page_high(surface: &Surface, scene: &Scene) -> f64 {
    page(surface, &mut Scene::new(scene.face, scene.window), 0.0)
}

/// How far a page that does not fit its window can be scrolled.
pub(super) fn sign_in_travel(surface: &Surface, window: super::Window) -> f64 {
    if surface.sign_in_mode == SignInMode::Phone {
        return 0.0;
    }
    travel(
        window.high,
        page_high(surface, &Scene::new(surface.face(), window)),
    )
}

/// Draws the page that is up from here down, and says where it ended.
fn page(surface: &Surface, scene: &mut Scene, top: f64) -> f64 {
    let wide = sizes::content(scene.window.wide).min(COLUMN);
    let x = (scene.window.wide - wide) / 2.0;
    let mut at = Column {
        surface,
        scene,
        x,
        y: top,
        wide,
    };
    let submit = || Ask::Local(LocalMove::SignInSubmit);
    let open = |mode: SignInMode| Ask::Local(LocalMove::SignInMode(mode));
    match surface.sign_in_mode {
        SignInMode::Password | SignInMode::Phone => {
            at.heading("door.sign_in");
            at.room(26.0).field(Field::Email, "signin.email");
            at.room(14.0).field(Field::Password, "signin.password");
            at.trouble();
            at.room(20.0)
                .pill("door.sign_in", false, Some(AccountStep::SignIn), submit());
            at.or();
            at.pill(
                "signin.use_code",
                true,
                Some(AccountStep::SendCode),
                Ask::Local(LocalMove::SendAgain(AccountStep::SendCode)),
            );
            at.room(20.0)
                .link("signin.forgot", open(SignInMode::RecoveryEmail));
            at.room(28.0).way(
                Some("signin.new_here"),
                None,
                "door.join",
                open(SignInMode::Join),
            );
            at.room(8.0).way(
                None,
                Some(Glyph::Phone),
                "signin.with_phone",
                open(SignInMode::Phone),
            );
        }
        SignInMode::EmailCode => {
            at.heading("signin.code.enter");
            at.sent();
            at.room(26.0).boxes();
            at.trouble();
            at.room(26.0).pill(
                "door.sign_in",
                false,
                Some(AccountStep::SignInCode),
                submit(),
            );
            at.or();
            at.pill(
                "signin.use_password",
                true,
                None,
                open(SignInMode::Password),
            );
            at.resend(AccountStep::SendCode);
        }
        SignInMode::Join => {
            at.heading("signup.title");
            // It names the service, so it waits for the name.
            if !surface.text("signup.lead").contains('{') {
                at.lead("signup.lead");
            }
            at.room(26.0).field(Field::Email, "signin.email");
            at.room(14.0).field(Field::Name, "profile.name");
            at.room(14.0).field(Field::Password, "signin.password");
            at.hint();
            at.trouble();
            at.room(20.0)
                .pill("door.join", false, Some(AccountStep::SignUp), submit());
            at.room(28.0).way(
                Some("signin.have_account"),
                None,
                "door.sign_in",
                open(SignInMode::Password),
            );
        }
        SignInMode::RecoveryEmail => {
            at.heading("recover.title");
            at.lead("recover.lead");
            at.room(26.0).field(Field::Email, "signin.email");
            at.trouble();
            at.room(20.0).pill(
                "recover.send",
                false,
                Some(AccountStep::StartRecovery),
                submit(),
            );
            at.or();
            at.pill("recover.back", true, None, open(SignInMode::Password));
            let words = surface.text("recover.tv");
            at.room(30.0).says(&words, 15.0, 22.0, Ink::Muted, None);
        }
        SignInMode::RecoveryFinish => {
            at.heading("recover.new");
            at.sent();
            at.room(26.0).boxes();
            at.room(20.0)
                .field(Field::NewPassword, "signin.new_password");
            at.hint();
            at.trouble();
            at.room(20.0).pill(
                "signin.reset_password",
                false,
                Some(AccountStep::FinishRecovery),
                submit(),
            );
            at.resend(AccountStep::StartRecovery);
        }
    }
    at.y
}

/// The code a phone approves. The core asks for one while this page is up.
fn phone(surface: &Surface, scene: &mut Scene) {
    let (wide, high) = (scene.window.wide, scene.window.high);
    let device = surface.device.as_ref();
    let state = device.map(|device| device.state);
    let stopped = matches!(
        state,
        Some(DeviceSignInState::Denied | DeviceSignInState::Off)
    );
    let short = high < 700.0;
    let side = if short { 232.0 } else { 296.0 };
    let beside = sizes::content(wide) >= side + 64.0 + 380.0;
    let text_w = if beside {
        380.0
    } else {
        sizes::content(wide).min(380.0)
    };

    // What the words beside the square say, laid out first to know how tall they are.
    let words = |scene: &mut Scene, x: f64, y: f64| -> f64 {
        let mut at = Column {
            surface,
            scene,
            x,
            y,
            wide: text_w,
        };
        at.says(
            &surface.text("signin.phone.lead"),
            19.0,
            28.0,
            Ink::Text,
            None,
        );
        at.room(26.0);
        if let Some(code) = device.and_then(|device| device.user_code.as_deref()) {
            // Letters and digits keep one order on a page of either direction.
            let said = format!("\u{2066}{}\u{2069}", in_halves(code));
            let rect = at.take(62.0);
            at.scene
                .add(Part::words(rect, Ink::Text, said, 52.0, 700).displayed());
        } else {
            let label = match state {
                Some(DeviceSignInState::Off) => "signin.off",
                Some(DeviceSignInState::Denied) => "error.code",
                _ => "signin.getting",
            };
            at.says(&surface.text(label), 24.0, 32.0, Ink::Text, None);
        }
        at.room(18.0);
        if stopped {
            at.way(
                None,
                None,
                "problem.retry",
                Ask::Local(LocalMove::SignInMode(SignInMode::Phone)),
            );
        } else {
            let note = if cfg!(target_os = "macos") {
                "signin.phone.mac"
            } else {
                "signin.phone.computer"
            };
            at.says(&surface.text(note), 16.0, 24.0, Ink::Muted, None);
        }
        at.y - y
    };
    let words_high = words(&mut Scene::new(scene.face, scene.window), 0.0, 0.0);

    let title = surface.text("signin.with_phone");
    let title_size =
        (sizes::content(wide) / (about_wide(&title, 1.0) * 1.05).max(1.0)).clamp(24.0, 44.0);
    let (after_title, before_pill) = if short { (28.0, 28.0) } else { (48.0, 56.0) };
    let middle = if beside {
        side.max(words_high)
    } else {
        side + 24.0 + words_high
    };
    let block = 54.0 + after_title + middle + before_pill + PILL_HIGH;
    let mut y = ((high - block) / 2.0 + 20.0).max(sizes::BAR_HIGH);
    scene.add(
        Part::words(
            Rect::new(sizes::margin(wide), y, sizes::content(wide), 54.0),
            Ink::Text,
            title,
            title_size,
            700,
        )
        .displayed()
        .middle(),
    );
    y += 54.0 + after_title;
    let (square, text_x, text_y) = if beside {
        let x = (wide - side - 64.0 - text_w) / 2.0;
        (
            Rect::new(x, y + (middle - side) / 2.0, side, side),
            x + side + 64.0,
            y + (middle - words_high) / 2.0,
        )
    } else {
        (
            Rect::new((wide - side) / 2.0, y, side, side),
            (wide - text_w) / 2.0,
            y + side + 24.0,
        )
    };
    let link = device.and_then(|device| device.verification_uri_complete.as_deref());
    code_square(scene, square, link);
    words(scene, text_x, text_y);
    y += middle + before_pill;
    let mut under = Column {
        surface,
        scene,
        x: (wide - 280.0) / 2.0,
        y,
        wide: 280.0,
    };
    under.pill(
        "signin.use_password",
        true,
        None,
        Ask::Local(LocalMove::SignInMode(SignInMode::Password)),
    );
}

/// The square a camera reads, dark on a light card with room round it, or the quiet place it will
/// be in.
fn code_square(scene: &mut Scene, at: Rect, link: Option<&str>) {
    let code = link.and_then(|link| QrCode::encode_text(link, QrCodeEcc::Medium).ok());
    let Some(code) = code else {
        scene.add(Part::plate(at, Ink::Text, Corner::Card).opacity(0.08));
        return;
    };
    scene.add(Part::plate(at, Ink::Text, Corner::Card));
    let across = code.size();
    // Whole pixels, so every cell is as wide as the next.
    let cell = ((at.wide - 48.0) / f64::from(across)).floor().max(1.0);
    let side = cell * f64::from(across);
    let dark = (0..across)
        .flat_map(|y| (0..across).map(move |x| (x, y)))
        .map(|(x, y)| code.get_module(x, y))
        .collect();
    scene.add(Part::code(
        Rect::new(
            (at.x + (at.wide - side) / 2.0).round(),
            (at.y + (at.high - side) / 2.0).round(),
            side,
            side,
        ),
        Ink::Background,
        usize::try_from(across).unwrap_or(1),
        dark,
    ));
}

/// Answering a device that shows a code: this account may sign it in, or it may not.
pub(super) fn activate(surface: &Surface, scene: &mut Scene) {
    wash(scene);
    let wide = sizes::content(scene.window.wide).min(COLUMN);
    let done = surface.stands(AccountStep::ApproveDevice, AccountStepState::Done)
        || surface.stands(AccountStep::DenyDevice, AccountStepState::Done);
    let mut at = Column {
        surface,
        x: (scene.window.wide - wide) / 2.0,
        y: (scene.window.high * 0.165).clamp(sizes::BAR_HIGH, COLUMN_TOP),
        wide,
        scene,
    };
    let home = || Ask::Go(address::HOME.to_owned());
    at.heading("settings.pair_tv");
    if done {
        at.lead("common.done");
        at.room(26.0).pill("nav.home", false, None, home());
    } else {
        at.lead("signin.step2");
        at.room(26.0).field(Field::Code, "signin.code");
        at.trouble();
        at.room(20.0).pill(
            "common.done",
            false,
            Some(AccountStep::ApproveDevice),
            Ask::Local(LocalMove::AnswerDevice(true)),
        );
        at.room(12.0).pill(
            "common.cancel",
            true,
            Some(AccountStep::DenyDevice),
            Ask::Local(LocalMove::AnswerDevice(false)),
        );
    }
    bar(surface, scene, Some(home()));
}

impl Surface {
    /// Whether the last account action was this one and stands here.
    pub(super) fn stands(&self, step: AccountStep, state: AccountStepState) -> bool {
        self.account
            .as_ref()
            .is_some_and(|now| now.step == step && now.state == state)
    }

    pub(super) fn sending(&self) -> bool {
        self.account
            .as_ref()
            .is_some_and(|now| now.state == AccountStepState::Sending)
    }

    /// The first line of the page that still wants something, for the page and for a press that
    /// came too early.
    pub(super) fn first_empty(&self) -> Option<Field> {
        let lines: &[Field] = match self.sign_in_mode {
            SignInMode::Password => &[Field::Email, Field::Password],
            SignInMode::EmailCode => &[Field::Code],
            SignInMode::Join => &[Field::Email, Field::Name, Field::Password],
            SignInMode::RecoveryEmail => &[Field::Email],
            SignInMode::RecoveryFinish => &[Field::Code, Field::NewPassword],
            SignInMode::Phone => &[],
        };
        lines
            .iter()
            .copied()
            .find(|line| self.text_in(*line).trim().is_empty())
    }

    /// What this page hands the core, exactly as it was typed.
    pub(super) fn sign_in_action(&self) -> Option<Action> {
        let typed = |field: Field| self.text_in(field).to_owned();
        Some(match self.sign_in_mode {
            SignInMode::Password => Action::SignIn {
                email: typed(Field::Email),
                password: typed(Field::Password),
            },
            SignInMode::EmailCode => Action::SignInCode {
                email: typed(Field::Email),
                code: typed(Field::Code),
            },
            SignInMode::Join => Action::SignUp {
                email: typed(Field::Email),
                password: typed(Field::Password),
                name: typed(Field::Name),
            },
            SignInMode::RecoveryEmail => Action::StartRecovery {
                email: typed(Field::Email),
            },
            SignInMode::RecoveryFinish => Action::FinishRecovery {
                email: typed(Field::Email),
                code: typed(Field::Code),
                new_password: typed(Field::NewPassword),
            },
            SignInMode::Phone => return None,
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::reading::{english, source};
    use super::super::scene::{Field, Ink, Mark, Scene};
    use super::super::tests::route;
    use super::super::{Ask, Face, SignInMode, Surface, Window};
    use super::{in_halves, wall_pictures};
    use crate::host::{Reply, Turn, WIRE};
    use contract::core_msg::{
        AccountStep, AccountStepState, AccountStepView, Action, DeviceSignInState,
        DeviceSignInView, Target, View,
    };
    use contract::error::Notice;
    use contract::hello::Hello;
    use contract::screen::{Image, ImageRole, PublicTitles, TitleDetail};

    /// Every window the reference measured, so a screen is checked at the widths the layout steps
    /// at and not only at a comfortable one.
    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 720.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];
    const LAPTOP: Window = Window::new(1440.0, 900.0);

    pub(in crate::surfaces) fn hello(code_digits: u32) -> Hello {
        let mut parsed: Hello = serde_json::from_str(&source(
            "platform/contract/fixtures/2026-11-05/valid/Hello.basic.json",
        ))
        .expect("Hello.basic.json reads");
        parsed.features.accounts_required = true;
        parsed.limits.code_digits = code_digits;
        parsed.limits.code_valid_s = 900;
        parsed.limits.password_min = 11;
        parsed.brand.name = "Cinema".to_owned();
        parsed
    }

    fn see(surface: &mut Surface, view: View) -> Vec<Ask> {
        let mut turn = Turn::default();
        turn.views.push(view);
        surface.apply(&turn)
    }

    fn at(target: Target) -> Surface {
        let mut surface = Surface::new();
        see(
            &mut surface,
            View {
                hello: Some(hello(4)),
                ..View::default()
            },
        );
        route(&mut surface, target);
        surface
    }

    fn step(
        surface: &mut Surface,
        step: AccountStep,
        state: AccountStepState,
        resend: Option<u32>,
    ) {
        see(
            surface,
            View {
                account: Some(AccountStepView {
                    step,
                    state,
                    resend_in: resend,
                    expires_in: None,
                }),
                ..View::default()
            },
        );
    }

    fn refused(surface: &mut Surface, which: AccountStep, label: &str) {
        let mut turn = Turn::default();
        turn.views.push(View {
            account: Some(AccountStepView {
                step: which,
                state: AccountStepState::Failed,
                resend_in: None,
                expires_in: None,
            }),
            ..View::default()
        });
        turn.notices.push(Notice {
            label: label.to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
        surface.apply(&turn);
    }

    fn holds(scene: &Scene, words: &str) -> bool {
        scene
            .words()
            .iter()
            .any(|said| said.replace(['\u{2068}', '\u{2069}'], "").contains(words))
    }

    #[test]
    fn the_door_starts_an_account_with_the_address_typed_on_it() {
        let book = english();
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = at(Target::Start);
            let scene = surface.draw(window);
            assert_eq!(scene.face, Face::Door, "at {wide}");
            for label in ["door.watch", "door.lead", "door.join", "door.sign_in"] {
                assert!(scene.says(&book[label]), "{label} at {wide}");
            }
            assert!(!scene.says(&book["nav.home"]), "a way past the door");
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let join = scene
                .parts
                .iter()
                .find(|part| part.says == book["door.join"])
                .expect("a button");
            assert_eq!(join.ink, Ink::Accent);
            surface.write(Field::Email, "ada@example.test");
            let asks = surface.press(window, &book["door.join"]);
            assert_eq!(asks, vec![Ask::Go(contract::address::SIGN_IN.to_owned())]);
            route(&mut surface, Target::SignIn);
            let scene = surface.draw(window);
            assert!(scene.says(&book["signup.title"]), "at {wide}");
            assert!(scene.says("ada@example.test"), "the address was dropped");
            assert_eq!(surface.caret, Some(Field::Name));
        }
    }

    #[test]
    fn the_wall_hangs_the_pictures_of_the_day_and_not_a_wall_of_four() {
        let picture = |url: &str, role| Image {
            url: url.to_owned(),
            role,
            width: Some(780),
        };
        let title = |id: u32, images: Vec<Image>| -> TitleDetail {
            let mut detail: TitleDetail = serde_json::from_str(&source(
                "platform/contract/fixtures/2026-11-05/valid/TitleDetail.series.json",
            ))
            .expect("a title");
            detail.name = id.to_string();
            detail.images = images;
            detail
        };
        let titles: Vec<TitleDetail> = (0..6)
            .map(|id| {
                title(
                    id,
                    vec![
                        picture(&format!("/{id}/poster"), ImageRole::Poster),
                        picture(&format!("/{id}/wide"), ImageRole::Backdrop),
                        picture(&format!("/{id}/still"), ImageRole::Still),
                    ],
                )
            })
            .collect();
        let found = wall_pictures(&titles);
        assert_eq!(found.len(), 12);
        assert_eq!(found[..2], ["/0/wide", "/1/wide"]);
        assert_eq!(found[6], "/0/still");

        let hung = |titles: Vec<TitleDetail>| {
            let mut surface = Surface::new();
            let asks = see(
                &mut surface,
                View {
                    route: Some(serde_json::from_str(r#"{"target":"start"}"#).expect("a route")),
                    ..View::default()
                },
            );
            let Some(Ask::Read { id, path }) = asks.first() else {
                panic!("the door asks for its pictures: {asks:?}");
            };
            assert_eq!(path, "/v1/public/trending");
            let mut turn = Turn::default();
            turn.replies.push(Reply {
                request: id.clone(),
                status: 200,
                elapsed_ms: 1,
                body: WIRE.write(&PublicTitles { titles }).expect("titles").0,
            });
            assert!(surface.apply(&turn).is_empty(), "asked once");
            let scene = surface.draw(LAPTOP);
            scene
                .parts
                .iter()
                .filter(|part| matches!(part.mark, Mark::Picture { .. }) && part.turn != 0.0)
                .count()
        };
        assert!(hung(titles.clone()) > 20);
        let mut few = titles;
        few.truncate(2);
        assert_eq!(hung(few), 0, "four pictures repeat too plainly");
    }

    #[test]
    fn signing_in_sends_what_was_typed_and_never_draws_the_password() {
        let book = english();
        let secret = "correct horse battery";
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = at(Target::SignIn);
            surface.write(Field::Email, "ada@example.test");
            surface.write(Field::Password, secret);
            let scene = surface.draw(window);
            assert!(scene.says(&book["signin.email"]), "at {wide}");
            assert!(scene.says(&book["signin.password"]), "at {wide}");
            assert!(scene.says("ada@example.test"), "at {wide}");
            for part in &scene.parts {
                assert!(
                    part.text().is_none_or(|text| !text.contains("battery")),
                    "the password is drawn at {wide}"
                );
            }
            assert!(scene.says(&"\u{2022}".repeat(secret.chars().count())));
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            // Shown only by the press that asks for it, and hidden by the next.
            surface.press(window, &book["signin.password.show"]);
            assert!(surface.draw(window).says(secret));
            surface.press(window, &book["signin.password.hide"]);
            assert!(!surface.draw(window).says(secret));
            let asks = surface.press(window, &book["door.sign_in"]);
            assert_eq!(
                asks,
                vec![Ask::Act(Action::SignIn {
                    email: "ada@example.test".to_owned(),
                    password: secret.to_owned(),
                })],
                "at {wide}"
            );
            // A password stops being held the moment it is sent. The address is no secret.
            assert_eq!(surface.text_in(Field::Password), "");
            assert_eq!(surface.text_in(Field::Email), "ada@example.test");
        }
    }

    #[test]
    fn tab_goes_on_from_the_line_being_typed_in() {
        let mut surface = at(Target::SignIn);
        surface.write(Field::Email, "ada@example.test");
        surface.key("Tab");
        assert_eq!(surface.caret, Some(Field::Password));
        let scene = surface.draw(LAPTOP);
        let part = scene.parts.iter().find(|part| part.focused).expect("focus");
        assert!(!scene.ringed(part), "a second line round a line in use");
        surface.key("Shift+Tab");
        assert_eq!(surface.caret, Some(Field::Email));
    }

    #[test]
    fn a_press_that_came_too_early_goes_to_the_line_that_is_empty() {
        let mut surface = at(Target::SignIn);
        assert_eq!(surface.caret, Some(Field::Email));
        surface.write(Field::Email, "ada@example.test");
        assert!(surface.key("Enter").is_empty());
        assert_eq!(surface.caret, Some(Field::Password));
        let mut surface = at(Target::SignIn);
        assert!(
            surface
                .press(LAPTOP, &english()["signin.use_code"])
                .is_empty()
        );
        assert_eq!(surface.caret, Some(Field::Email));
    }

    #[test]
    fn a_code_by_e_mail_has_a_box_for_each_digit_the_server_sends() {
        let book = english();
        let mut surface = at(Target::SignIn);
        surface.write(Field::Email, "ada@example.test");
        let asks = surface.press(LAPTOP, &book["signin.use_code"]);
        assert_eq!(
            asks,
            vec![Ask::Act(Action::SendCode {
                email: "ada@example.test".to_owned(),
            })]
        );
        step(
            &mut surface,
            AccountStep::SendCode,
            AccountStepState::Sending,
            None,
        );
        assert!(
            surface.key("Enter").is_empty() && surface.sending(),
            "two askings at once"
        );
        step(
            &mut surface,
            AccountStep::SendCode,
            AccountStepState::Done,
            Some(30),
        );
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert!(scene.says(&book["signin.code.enter"]), "at {wide}");
            assert!(holds(&scene, "4-digit code to ada@example.test"));
            assert!(holds(&scene, "0:30") || holds(&scene, "0:29"));
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let boxes: Vec<_> = scene
                .parts
                .iter()
                .filter(|part| part.border.is_some() && part.rect.high == 84.0)
                .collect();
            assert_eq!(boxes.len(), 4, "at {wide}");
            // The four stand across the whole column, with the button under them as wide.
            let button = scene
                .parts
                .iter()
                .find(|part| part.touch.is_some() && part.says == book["door.sign_in"])
                .expect("a button");
            assert!((boxes[0].rect.x - button.rect.x).abs() < 0.01);
            assert!((boxes[3].rect.right() - button.rect.right()).abs() < 0.01);
        }
        assert!(surface.redraw_in().is_some(), "the countdown stands still");
        surface.write(Field::Code, "12a34567");
        assert_eq!(surface.text_in(Field::Code), "1234");
        assert_eq!(
            surface.key("Enter"),
            vec![Ask::Act(Action::SignInCode {
                email: "ada@example.test".to_owned(),
                code: "1234".to_owned(),
            })]
        );
        refused(&mut surface, AccountStep::SignInCode, "error.code");
        assert_eq!(surface.text_in(Field::Code), "");
        assert_eq!(surface.caret, Some(Field::Code));
        let scene = surface.draw(LAPTOP);
        let said = scene
            .words()
            .iter()
            .filter(|words| **words == book["error.code"])
            .count();
        assert_eq!(said, 1, "the trouble is said once, beside the boxes");
        // The clock runs out and the line becomes the words that ask again.
        surface.resend_at = None;
        assert!(surface.redraw_in().is_none());
        assert_eq!(surface.press(LAPTOP, &book["signin.code.resend"]).len(), 1);
    }

    #[test]
    fn an_account_is_made_and_a_password_is_changed_through_the_core() {
        let book = english();
        let mut surface = at(Target::SignIn);
        surface.press(LAPTOP, &book["door.join"]);
        let scene = surface.draw(LAPTOP);
        assert!(scene.says("Cinema is free. A few details and you're ready to watch."));
        assert!(holds(&scene, "At least 11 characters"));
        surface.write(Field::Email, "ada@example.test");
        surface.write(Field::Name, "Ada Lovelace");
        surface.write(Field::Password, "secret1234");
        assert_eq!(
            surface.press(LAPTOP, &book["door.join"]),
            vec![Ask::Act(Action::SignUp {
                email: "ada@example.test".to_owned(),
                password: "secret1234".to_owned(),
                name: "Ada Lovelace".to_owned(),
            })]
        );
        assert_eq!(surface.text_in(Field::Password), "");

        let mut surface = at(Target::SignIn);
        surface.press(LAPTOP, &book["signin.forgot"]);
        surface.write(Field::Email, "ada@example.test");
        assert_eq!(
            surface.press(LAPTOP, &book["recover.send"]),
            vec![Ask::Act(Action::StartRecovery {
                email: "ada@example.test".to_owned(),
            })]
        );
        step(
            &mut surface,
            AccountStep::StartRecovery,
            AccountStepState::Done,
            Some(30),
        );
        assert!(surface.draw(LAPTOP).says(&book["recover.new"]));
        surface.write(Field::Code, "4821");
        surface.write(Field::NewPassword, "another secret");
        assert_eq!(
            surface.press(LAPTOP, &book["signin.reset_password"]),
            vec![Ask::Act(Action::FinishRecovery {
                email: "ada@example.test".to_owned(),
                code: "4821".to_owned(),
                new_password: "another secret".to_owned(),
            })]
        );
    }

    #[test]
    fn a_phone_code_is_asked_for_only_on_its_page_and_stopped_when_it_is_left() {
        let book = english();
        let started = |asks: &[Ask]| matches!(asks, [Ask::Act(Action::DeviceSignIn { device_name })] if !device_name.is_empty());
        let mut surface = at(Target::SignIn);
        assert!(started(&surface.press(LAPTOP, &book["signin.with_phone"])));
        assert!(surface.draw(LAPTOP).says(&book["signin.getting"]));
        see(
            &mut surface,
            View {
                device_sign_in: Some(DeviceSignInView {
                    state: DeviceSignInState::Waiting,
                    user_code: Some("KGHCFLKM".to_owned()),
                    verification_uri: None,
                    verification_uri_complete: Some(
                        "https://streams.example/activate?code=KGHCFLKM".to_owned(),
                    ),
                    expires_in: Some(900),
                }),
                ..View::default()
            },
        );
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert!(
                scene
                    .words()
                    .iter()
                    .any(|words| words.contains("KGHC\u{A0}FLKM"))
            );
            assert!(
                !scene
                    .words()
                    .iter()
                    .any(|words| words.contains("streams.example"))
            );
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let (across, dark) = scene
                .parts
                .iter()
                .find_map(|part| match &part.mark {
                    Mark::Code { across, dark } => Some((*across, dark)),
                    _ => None,
                })
                .expect("a square to read");
            assert_eq!(dark.len(), across * across);
            // The three corner marks every such square has: seven dark cells along the edge.
            assert!(dark[..7].iter().all(|cell| *cell) && !dark[7]);
        }
        let stop = vec![Ask::Act(Action::DeviceSignInStop)];
        assert_eq!(surface.press(LAPTOP, &book["signin.use_password"]), stop);
        assert!(started(&surface.press(LAPTOP, &book["signin.with_phone"])));
        // A phone said yes and the core opened a page: nothing on this one was pressed.
        let left = see(
            &mut surface,
            View {
                route: Some(serde_json::from_str(r#"{"target":"home"}"#).expect("a route")),
                ..View::default()
            },
        );
        assert!(left.contains(&stop[0]), "{left:?}");
    }

    #[test]
    fn back_goes_the_way_the_pages_came() {
        let start = vec![Ask::Go(contract::address::START.to_owned())];
        let book = english();
        let mut surface = at(Target::SignIn);
        surface.press(LAPTOP, &book["signin.forgot"]);
        step(
            &mut surface,
            AccountStep::StartRecovery,
            AccountStepState::Done,
            None,
        );
        assert_eq!(surface.sign_in_mode, SignInMode::RecoveryFinish);
        assert!(surface.key("Escape").is_empty());
        assert_eq!(surface.sign_in_mode, SignInMode::RecoveryEmail);
        assert!(surface.press(LAPTOP, &book["common.back"]).is_empty());
        assert_eq!(surface.sign_in_mode, SignInMode::Password);
        assert_eq!(surface.press(LAPTOP, &book["common.back"]), start);
        // The door opened the page of making an account, so Back from there is the door.
        let mut surface = at(Target::Start);
        surface.press(LAPTOP, &book["door.join"]);
        route(&mut surface, Target::SignIn);
        assert_eq!(surface.key("Escape"), start);
    }

    #[test]
    fn a_page_taller_than_its_window_scrolls_to_its_last_line() {
        let book = english();
        let window = Window::new(700.0, 400.0);
        let mut surface = at(Target::SignIn);
        let foot = |surface: &Surface| {
            surface
                .draw(window)
                .parts
                .iter()
                .find(|part| part.touch.is_some() && part.says == book["signin.with_phone"])
                .map(|part| part.rect.bottom())
                .expect("the last line")
        };
        assert!(foot(&surface) > window.high);
        surface.wheel(window, 4_000.0);
        assert!(foot(&surface) <= window.high);
        surface.wheel(window, -4_000.0);
        assert!(foot(&surface) > window.high);
    }

    #[test]
    fn a_device_is_let_in_or_turned_away_through_the_core() {
        let book = english();
        let mut surface = Surface::new();
        see(
            &mut surface,
            View {
                route: Some(
                    serde_json::from_str(r#"{"target":"activate","code":"KGHCFLKM"}"#)
                        .expect("a route"),
                ),
                ..View::default()
            },
        );
        assert!(surface.draw(LAPTOP).says("KGHC\u{A0}FLKM"));
        assert!(matches!(
            surface.press(LAPTOP, &book["common.done"]).as_slice(),
            [Ask::Act(Action::ApproveDevice { user_code })] if in_halves(user_code) == "KGHC\u{A0}FLKM"
        ));
        assert!(matches!(
            surface.press(LAPTOP, &book["common.cancel"]).as_slice(),
            [Ask::Act(Action::DenyDevice { .. })]
        ));
        step(
            &mut surface,
            AccountStep::ApproveDevice,
            AccountStepState::Done,
            None,
        );
        let scene = surface.draw(LAPTOP);
        assert!(scene.says(&book["common.done"]) && !scene.says(&book["signin.step2"]));
    }

    /// A screen that named a key no language file has would draw a blank control. Every key these
    /// pages name is read back out of this file.
    #[test]
    fn every_label_these_pages_name_is_in_the_strings_file() {
        let book = english();
        let text = source("apps/desktop/src/surfaces/door.rs");
        let pages = text.split("#[cfg(test)]").next().unwrap_or_default();
        let mut named = 0;
        for word in pages.split('"').skip(1).step_by(2) {
            let group = word.split('.').next().unwrap_or_default();
            if [
                "common", "door", "signin", "signup", "recover", "profile", "problem", "nav",
            ]
            .contains(&group)
                && word.contains('.')
            {
                assert!(book.contains_key(word), "strings/en.json has no {word}");
                named += 1;
            }
        }
        assert!(named > 30, "the labels are no longer read: {named}");
    }
}
