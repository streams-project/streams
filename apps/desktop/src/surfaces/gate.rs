//! Who is watching.
//!
//! The faces of one household are gathered in the middle of the window under the question, with
//! nothing else to look at. Where they are too many for the window they fall back to the page's own
//! grid: the same page margin, the same count across and the same 8 px gutter as a row
//! of tiles. A face there is a square as tall as a tile, which is the one measurement the
//! reference gives for anything that size.
//!
//! A profile with a PIN opens the PIN card instead of entering: `Profile.has_pin` is the server's
//! own answer and the only thing this screen reads it for. No PIN is ever held in a view, and the
//! one typed here is drawn as marks and dropped the moment it is sent.

use contract::account::Profile;
use contract::core_msg::Action;

use super::letters::wide_of;
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, door, settings, sizes};

/// The letter that stands in for a picture of a person: the first of their name.
pub(super) fn letter(name: &str) -> String {
    name.chars().next().map(String::from).unwrap_or_default()
}

/// Where the face of the profile at this place in the list sits.
fn face_at(wide: f64, place: usize) -> Rect {
    let across = sizes::across(wide);
    // A count to a float with nothing lost and no cast: the server caps a list of profiles at
    // `Limits.profiles_max`, and `f64::from` takes a `u32` exactly.
    let place = f64::from(u32::try_from(place).unwrap_or(u32::MAX));
    let column = place % across;
    let row = (place / across).floor();
    let side = sizes::tile(wide) * sizes::TILE_HIGH;
    let (_, name_high) = sizes::row_title(wide);
    let pitch = sizes::pitch(wide);
    Rect::new(
        sizes::margin(wide) + column * pitch + (sizes::tile(wide) - side) / 2.0,
        sizes::BAR_HIGH + sizes::HERO_GAP + row * (side + name_high + sizes::ROW_GAP),
        side,
        side,
    )
}

/// Default brand-asset avatar URI resolved by the native painter from `brand.json`'s `assets`
/// directory (`avatars/sets.json`) when a profile carries no explicit server avatar URL.
pub(super) fn default_avatar_uri(place: usize, kids: bool) -> String {
    let idx = if kids { 6 + (place % 4) } else { place % 6 };
    format!("avatar://default/{idx}")
}

/// Where everything on the picker stands.
struct Stand {
    heading: Rect,
    heading_size: f64,
    faces: Vec<Rect>,
    /// The top of the `Manage Profiles` button.
    button: f64,
}

/// The website's own measures (`.gate`, `.people`, `.person`, `.gate-manage`).
const NAME_HIGH: f64 = 24.0;
const NAME_GAP: f64 = 14.0;
const MANAGE_HIGH: f64 = 48.0;
const MANAGE_PAD: f64 = 26.0;
/// What stays clear over the faces, for the bar, and under them.
const OVER: f64 = 88.0;
const UNDER: f64 = 56.0;
const ROWS_APART: f64 = 24.0;

/// The faces in the middle of the window, in as many rows as they need, and the page's grid where
/// they are too many for that.
fn stand(window: super::Window, count: usize, manage: bool) -> Stand {
    let (wide, high) = (window.wide, window.high);
    let side = if wide < 940.0 { 120.0 } else { 152.0 };
    let gap = if wide < 600.0 { 18.0 } else { 32.0 };
    let under = if wide < 600.0 { 32.0 } else { 44.0 };
    let heading_size = (wide * 0.06).clamp(28.0, 48.0);
    let heading_high = heading_size * 1.2;
    let line = |faces: usize| faces as f64 * (side + gap) - gap;
    let room = sizes::content(wide);
    let across = (1..=count.max(1))
        .rev()
        .find(|faces| line(*faces) <= room)
        .unwrap_or(1);
    let row_high = side + NAME_GAP + NAME_HIGH;
    let rows = count.max(1).div_ceil(across) as f64;
    let people = rows * (row_high + ROWS_APART) - ROWS_APART;
    let foot = if manage { 44.0 + MANAGE_HIGH } else { 0.0 };
    let spare = high - OVER - UNDER - (heading_high + under + people + foot);
    if spare >= 0.0 {
        let top = OVER + spare / 2.0;
        let first = top + heading_high + under;
        return Stand {
            heading: Rect::new(sizes::margin(wide), top, room, heading_high),
            heading_size,
            faces: (0..count)
                .map(|place| {
                    let row = place / across;
                    let from = (wide - line(across.min(count - row * across))) / 2.0;
                    Rect::new(
                        from + (place % across) as f64 * (side + gap),
                        first + row as f64 * (row_high + ROWS_APART),
                        side,
                        side,
                    )
                })
                .collect(),
            button: first + people + 44.0,
        };
    }
    let many = count.max(1) as f64;
    let across = sizes::across(wide);
    let shift = if (count as f64) < across {
        (across - many) * sizes::pitch(wide) / 2.0
    } else {
        0.0
    };
    let faces: Vec<Rect> = (0..count)
        .map(|place| {
            let at = face_at(wide, place);
            Rect::new(at.x + shift, at.y + 24.0, at.wide, at.high)
        })
        .collect();
    let last = faces.last().map_or(sizes::BAR_HIGH, |face| face.bottom());
    Stand {
        heading: Rect::new(sizes::margin(wide), sizes::BAR_HIGH - 12.0, room, 40.0),
        heading_size: 28.0,
        faces,
        button: last + NAME_GAP + NAME_HIGH + 24.0,
    }
}

/// The picture a profile wears. A profile nobody has chosen one for names a word and not an
/// address, and wears one of the brand's own.
pub(super) fn wears(place: usize, profile: &Profile) -> String {
    profile
        .avatar
        .as_deref()
        .filter(|address| address.contains('/'))
        .map_or_else(|| default_avatar_uri(place, profile.kids), str::to_owned)
}

/// One profile: the face, the name under it, a lock where it has a PIN, and the child's mark. While
/// the profiles are being managed a press opens the profile's own settings instead of the profile.
fn person(surface: &Surface, scene: &mut Scene, place: usize, profile: &Profile, rect: Rect) {
    let managing = surface.managing;
    let says = if managing {
        format!("{}: {}", surface.text("profile.edit"), profile.name)
    } else if profile.has_pin {
        surface
            .filled("say.profile_locked", "name", &profile.name)
            .unwrap_or_else(|| profile.name.clone())
    } else {
        profile.name.clone()
    };
    let ask = if managing {
        Ask::Local(LocalMove::EditProfile(profile.id.clone()))
    } else {
        Ask::Act(Action::EnterProfile {
            profile: profile.id.clone(),
            pin: None,
        })
    };
    let (ink, on) = if profile.kids {
        (Ink::Join, Ink::JoinText)
    } else {
        (Ink::Accent, Ink::AccentText)
    };
    scene.add(
        Part::plate(rect, ink, Corner::Field)
            .touched(Touch::Does(ask))
            .saying(says),
    );
    // The first letter, for as long as there is no picture over it.
    scene.add(
        Part::words(
            rect,
            on,
            letter(&profile.name),
            if rect.wide < 152.0 { 38.0 } else { 48.0 },
            600,
        )
        .middle(),
    );
    scene.add(Part::picture(rect, Corner::Field, wears(place, profile)));
    if managing {
        scene.add(Part::plate(rect, Ink::Background, Corner::Field).opacity(0.56));
        let side = 44.0;
        let disc = Rect::new(
            rect.x + (rect.wide - side) / 2.0,
            rect.y + (rect.high - side) / 2.0,
            side,
            side,
        );
        scene.add(
            Part::plate(disc, Ink::Background, Corner::Button)
                .opacity(0.60)
                .border(Ink::Text, 0.85, 1.5),
        );
        scene.add(Part::glyph(
            Rect::new(disc.x + 12.0, disc.y + 12.0, 20.0, 20.0),
            Ink::Text,
            Glyph::Edit,
        ));
    }
    name_under(scene, rect, profile.name.clone());
    if profile.has_pin {
        let lock = Rect::new(rect.right() - 34.0, rect.y + 10.0, 24.0, 24.0);
        scene.add(Part::plate(lock, Ink::Background, Corner::Button).opacity(0.72));
        scene.add(Part::glyph(
            Rect::new(lock.x + 5.0, lock.y + 5.0, 14.0, 14.0),
            Ink::Text,
            Glyph::Lock,
        ));
    }
    if profile.kids {
        let words = surface.text("profile.badge.kids");
        let badge_w = (wide_of(&words, 12.0, 700) + 20.0).min(rect.wide - 20.0);
        let badge = Rect::new(
            rect.right() - badge_w - 10.0,
            rect.bottom() - 32.0,
            badge_w,
            22.0,
        );
        scene.add(Part::plate(badge, Ink::Background, Corner::Button).opacity(0.72));
        scene.add(Part::words(badge, Ink::Text, words, 12.0, 700).middle());
    }
}

/// The name under a face.
fn name_under(scene: &mut Scene, face: Rect, name: String) {
    let at = Rect::new(face.x, face.bottom() + NAME_GAP, face.wide, NAME_HIGH);
    scene.add(
        Part::words(at, Ink::Text, name, 18.0, 500)
            .middle()
            .opacity(0.80),
    );
}

/// The place for one more profile.
fn add_tile(surface: &Surface, scene: &mut Scene, rect: Rect) {
    let words = surface.text("profile.add");
    scene.add(
        Part::plate(rect, Ink::Text, Corner::Field)
            .opacity(0.07)
            .touched(Touch::Does(Ask::Local(LocalMove::AddProfile)))
            .saying(words.clone()),
    );
    let side = 44.0;
    scene.add(
        Part::glyph(
            Rect::new(
                rect.x + (rect.wide - side) / 2.0,
                rect.y + (rect.high - side) / 2.0,
                side,
                side,
            ),
            Ink::Text,
            Glyph::Plus,
        )
        .opacity(0.8),
    );
    name_under(scene, rect, words);
}

/// The card that makes one more profile: its name, and whether it is a child's.
fn adder(surface: &Surface, scene: &mut Scene) {
    let inside = card_wide(scene, 480.0) - 2.0 * CARD_PAD;
    let wrong = surface.trouble();
    let wrong_high = wrong
        .as_deref()
        .map_or(0.0, |words| wrong_high(words, inside));
    let gap = 16.0;
    let more = if wrong.is_some() {
        wrong_high + gap
    } else {
        0.0
    };
    let high = 36.0 + door::FIELD_HIGH + 48.0 + more + 48.0 + 3.0 * gap + 2.0 * CARD_PAD;
    let mut at = middle_card(scene, 480.0, high);
    at.high = 36.0;
    scene.add(Part::words(
        at,
        Ink::Text,
        surface.text("profile.add"),
        24.0,
        600,
    ));
    at.y += 36.0 + gap;
    let field = Rect::new(at.x, at.y, at.wide, door::FIELD_HIGH);
    door::entry(surface, scene, field, Field::ProfileName, "profile.name");
    at.y += door::FIELD_HIGH + gap;
    let words = surface.text("profile.add.kids");
    let row = Rect::new(at.x, at.y, at.wide, 48.0);
    let answer = surface.text(if surface.new_kids {
        "profile.add.kids.yes"
    } else {
        "profile.add.kids.no"
    });
    scene.add(
        Part::plate(row, Ink::Text, Corner::Field)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(LocalMove::ToggleNewKids)))
            .saying(format!("{words} {answer}")),
    );
    scene.add(Part::words(
        Rect::new(row.x, row.y, row.wide - 60.0, row.high),
        Ink::Text,
        words,
        16.0,
        500,
    ));
    settings::switch(
        scene,
        Rect::new(row.right() - 44.0, row.y + 11.0, 44.0, 26.0),
        surface.new_kids,
    );
    at.y += 48.0 + gap;
    if let Some(words) = wrong {
        say_wrong(scene, Rect::new(at.x, at.y, at.wide, wrong_high), words);
        at.y += more;
    }
    answers(
        surface,
        scene,
        at,
        Ask::Local(LocalMove::SaveProfile),
        Ask::Local(LocalMove::CloseProfile),
    );
}

/// A card's room round what is in it, and the line round the card.
pub(super) const CARD_PAD: f64 = 33.0;

pub(super) fn card_wide(scene: &Scene, most: f64) -> f64 {
    sizes::content(scene.window.wide).min(most)
}

/// A card this tall over what the page shows, in the middle of the window. Returns the room in it.
pub(super) fn middle_card(scene: &mut Scene, most: f64, high: f64) -> Rect {
    let wide = card_wide(scene, most);
    let card = Rect::new(
        (scene.window.wide - wide) / 2.0,
        ((scene.window.high - high) / 2.0).max(24.0),
        wide,
        high,
    );
    scene.add(
        Part::plate(card, Ink::Surface, Corner::Panel)
            .border(Ink::Text, 0.10, 1.0)
            .touched(Touch::Does(Ask::Local(LocalMove::Noop))),
    );
    Rect::new(
        card.x + CARD_PAD,
        card.y + CARD_PAD,
        card.wide - 2.0 * CARD_PAD,
        0.0,
    )
}

/// How high the words of what went wrong are in a card this wide inside.
pub(super) fn wrong_high(words: &str, inside: f64) -> f64 {
    22.0 * settings::lines(words, 15.0, 500, inside - WRONG_IN)
}

/// The mark before what went wrong, and the room after it.
const WRONG_IN: f64 = 26.0;

/// What went wrong, beside the lines it is about.
pub(super) fn say_wrong(scene: &mut Scene, at: Rect, words: String) {
    scene.add(Part::glyph(
        Rect::new(at.x, at.y + 2.0, 18.0, 18.0),
        Ink::Join,
        Glyph::Alert,
    ));
    scene.add(
        Part::words(
            Rect::new(at.x + WRONG_IN, at.y, at.wide - WRONG_IN, at.high),
            Ink::Text,
            words,
            15.0,
            500,
        )
        .leading(22.0),
    );
}

/// Yes and no, side by side across this column.
pub(super) fn answers(surface: &Surface, scene: &mut Scene, at: Rect, yes: Ask, no: Ask) {
    let half = (at.wide - 12.0) / 2.0;
    answer(surface, scene, Rect::new(at.x, at.y, half, 48.0), true, yes);
    let beside = Rect::new(at.x + half + 12.0, at.y, half, 48.0);
    answer(surface, scene, beside, false, no);
}

/// One of the two.
pub(super) fn answer(surface: &Surface, scene: &mut Scene, at: Rect, yes: bool, ask: Ask) {
    let (label, on, alpha) = if yes {
        ("common.done", Ink::Background, 1.0)
    } else {
        ("common.cancel", Ink::Text, 0.16)
    };
    let words = surface.text(label);
    scene.add(
        Part::plate(at, Ink::Text, Corner::Button)
            .opacity(alpha)
            .touched(Touch::Does(ask))
            .saying(words.clone()),
    );
    scene.add(Part::words(at, on, words, 16.0, 600).middle());
}

/// The card that asks for a PIN, over the faces.
fn pin(surface: &Surface, scene: &mut Scene, profile: &str) {
    let gap = 20.0;
    let words = surface.text("profile.pin.enter");
    let inside = card_wide(scene, 400.0) - 2.0 * CARD_PAD;
    let words_high = 28.0 * settings::lines(&words, 20.0, 600, inside);
    let wrong = surface.notice.as_ref().map(|notice| surface.said(notice));
    let wrong_high = wrong
        .as_ref()
        .map_or(0.0, |words| wrong_high(words, inside));
    let more = if wrong.is_some() {
        wrong_high + gap
    } else {
        0.0
    };
    let high = words_high + door::BOX_HIGH + 48.0 + 2.0 * gap + 2.0 * CARD_PAD + more;
    let mut at = middle_card(scene, 400.0, high);
    scene.add(
        Part::words(
            Rect::new(at.x, at.y, at.wide, words_high),
            Ink::Text,
            words,
            20.0,
            600,
        )
        .middle()
        .leading(28.0),
    );
    at.y += words_high + gap;
    door::digit_boxes(
        surface,
        scene,
        Rect::new(at.x, at.y, at.wide, door::BOX_HIGH),
        Field::Pin,
        surface.pin_digits(),
        "say.pin",
    );
    at.y += door::BOX_HIGH + gap;
    if let Some(words) = wrong {
        say_wrong(scene, Rect::new(at.x, at.y, at.wide, wrong_high), words);
        at.y += more;
    }
    answers(
        surface,
        scene,
        at,
        Ask::Act(Action::EnterProfile {
            profile: profile.to_owned(),
            pin: Some(surface.text_in(Field::Pin).to_owned()),
        }),
        Ask::Local(LocalMove::CancelPin),
    );
}

/// What stands between a card and the faces behind it. A press on it puts the card away.
fn veil(surface: &Surface, scene: &mut Scene, away: LocalMove) {
    let window = scene.window;
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, window.wide, window.high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.72)
        .touched(Touch::Does(Ask::Local(away)))
        .saying(surface.text("common.cancel")),
    );
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    // One profile's page stands in the place of the faces and not over them.
    if surface.opened_profile().is_some() {
        super::profile::draw(surface, scene);
        return;
    }
    let wide = scene.window.wide;
    door::wash(scene);
    door::bar(surface, scene, None);

    let manage = surface.may_manage_profiles();
    let add = surface.may_add_profile();
    let at = stand(
        scene.window,
        surface.profiles.len() + usize::from(add),
        manage,
    );
    scene.add(
        Part::words(
            at.heading,
            Ink::Text,
            surface.text(if surface.managing {
                "profiles.manage"
            } else {
                "profiles.who"
            }),
            at.heading_size,
            700,
        )
        .spaced(-0.025)
        .middle(),
    );
    for (place, (profile, face)) in surface.profiles.iter().zip(&at.faces).enumerate() {
        person(surface, scene, place, profile, *face);
    }
    if let Some(place) = at.faces.get(surface.profiles.len()).filter(|_| add) {
        add_tile(surface, scene, *place);
    }
    if manage {
        let words = surface.text(if surface.managing {
            "common.done"
        } else {
            "profiles.manage"
        });
        // The pencil and the words after it take the middle of the pill together.
        let pencil = if surface.managing { 0.0 } else { 18.0 + 10.0 };
        let words_w = wide_of(&words, 15.0, 600);
        let button_w = (words_w + pencil + 2.0 * MANAGE_PAD).min(sizes::content(wide));
        let button = Rect::new((wide - button_w) / 2.0, at.button, button_w, MANAGE_HIGH);
        let (alpha, on) = if surface.managing {
            (1.0, Ink::Background)
        } else {
            (0.14, Ink::Text)
        };
        scene.add(
            Part::plate(button, Ink::Text, Corner::Button)
                .opacity(alpha)
                .touched(Touch::Does(Ask::Local(LocalMove::ManageProfiles)))
                .saying(words.clone()),
        );
        if !surface.managing {
            scene.add(Part::glyph(
                Rect::new(button.x + MANAGE_PAD, button.y + 15.0, 18.0, 18.0),
                on,
                Glyph::Edit,
            ));
        }
        // To the far edge, so a word a hair wider than it was counted is not cut.
        let from = button.x + MANAGE_PAD + pencil;
        let words_at = Rect::new(from, button.y, button.right() - from, button.high);
        scene.add(Part::words(words_at, on, words, 15.0, 600));
    }
    if let Some(profile) = &surface.locked {
        veil(surface, scene, LocalMove::CancelPin);
        pin(surface, scene, profile);
    } else if surface.adding {
        veil(surface, scene, LocalMove::CloseProfile);
        adder(surface, scene);
    }
}

#[cfg(test)]
mod tests {
    use super::super::reading::{english, source};
    use super::super::scene::Field;
    use super::super::tests::a_profile;
    use super::super::{Ask, Face, Surface, Window, sizes};
    use super::{face_at, stand};
    use crate::host::{Reply, Turn, WIRE};
    use contract::account::{ProfileCreate, ProfileList, ProfileUpdate};
    use contract::core_msg::{Action, GateView, HttpMethod, SessionState, SessionView, View};

    const WINDOWS: [(f64, f64); 4] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    fn watching(profiles: Vec<contract::account::Profile>) -> Surface {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            gate: Some(GateView { ask: true }),
            profiles: Some(ProfileList {
                profiles,
                active: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);
        assert_eq!(surface.face(), Face::Gate);
        surface
    }

    /// One face per profile, each on the page's own grid, each pressable, none outside the window.
    #[test]
    fn every_profile_the_account_has_is_drawn_and_can_be_chosen() {
        let book = english();
        let people = vec![
            a_profile("Ada", false, false),
            a_profile("Grace", false, false),
            a_profile("Bo", true, false),
        ];
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = watching(people.clone());
            let scene = surface.draw(window);
            assert!(scene.says(&book["profiles.who"]), "at {wide}");
            for person in &people {
                assert!(
                    scene.says(&person.name),
                    "{} is not drawn at {wide}",
                    person.name
                );
            }
            // The child's profile says so, in the words the strings file carries.
            assert!(scene.says(&book["profile.badge.kids"]), "at {wide}");
            assert!(scene.outside().is_empty(), "a face is outside at {wide}");
            // Pressing a face enters that profile, by its own id.
            let asks = surface.press(window, "Grace");
            assert_eq!(
                asks,
                vec![Ask::Act(Action::EnterProfile {
                    profile: "p-Grace".to_owned(),
                    pin: None,
                })],
                "at {wide}"
            );
        }
    }

    /// The web's style sheet says where the faces stand, and this file only repeats it.
    #[test]
    fn the_faces_stand_where_the_website_puts_them() {
        let sheet = source("apps/web/style.css");
        for said in [
            "overflow-y: auto; padding: 88px var(--edge) 56px;",
            "& h1 { font-size: clamp(28px, 6vw, 48px); line-height: 1.2; font-weight: 700; letter-spacing: -0.025em;",
            "justify-content: center; gap: 24px 32px; margin-top: 44px; }",
            "justify-items: center; gap: 14px; width: 152px;",
            "font-size: 18px; line-height: 24px; font-weight: 500; text-overflow: ellipsis;",
            "min-height: 48px; margin-top: 44px; padding: 0 26px;",
            ".person { width: 120px; }",
            ".people { gap: 24px 18px; margin-top: 32px; }",
        ] {
            assert!(
                sheet.contains(said),
                "the style sheet no longer says {said}"
            );
        }
        let near =
            |at: f64, wanted: f64| assert!((at - wanted).abs() < 0.01, "{at} is not {wanted}");
        let at = stand(Window::new(1440.0, 900.0), 5, true);
        near(at.heading.y, 274.2);
        near(at.faces[0].x, 276.0);
        near(at.faces[4].right(), 1164.0);
        near(at.faces[0].y, 375.8);
        near(at.button, 609.8);
        // Five of them stand in one row of the smallest window, and wrap where they do not.
        assert_eq!(
            stand(Window::new(960.0, 700.0), 5, true).faces[4].y,
            stand(Window::new(960.0, 700.0), 5, true).faces[0].y
        );
        let two = stand(Window::new(700.0, 900.0), 5, true);
        near(two.faces[4].y - two.faces[0].y, 120.0 + 14.0 + 24.0 + 24.0);
        near(two.faces[4].x + 60.0, 350.0);
    }

    /// The faces sit on the same grid the rows do: the page margin, the row's pitch, and the count
    /// across the reference measured. A grid of its own would be a second layout rule.
    #[test]
    fn the_faces_sit_on_the_page_s_own_grid() {
        for (wide, _) in WINDOWS {
            let across = sizes::across(wide);
            let first = face_at(wide, 0);
            let second = face_at(wide, 1);
            let next_row = face_at(wide, across as usize);
            assert!(
                (second.x - first.x - sizes::pitch(wide)).abs() < 0.01,
                "two faces are not one pitch apart at {wide}"
            );
            assert!(next_row.y > first.y, "the grid does not wrap at {wide}");
            assert!(
                (next_row.x - first.x).abs() < 0.01,
                "the second row does not start on the margin at {wide}"
            );
            assert!(
                first.x >= sizes::margin(wide) - 0.01,
                "a face is inside the page margin at {wide}"
            );
            assert!(
                (first.high - sizes::tile(wide) * sizes::TILE_HIGH).abs() < 0.01,
                "a face is not as tall as a tile at {wide}"
            );
        }
    }

    /// A locked profile asks for its PIN instead of entering, and the PIN is never drawn.
    #[test]
    fn a_locked_profile_asks_for_its_pin_and_never_draws_it() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = watching(vec![a_profile("Ada", false, true)]);
        let asks = surface.press(window, "Ada");
        assert!(
            asks.is_empty(),
            "a locked profile was entered without a PIN"
        );
        let scene = surface.draw(window);
        assert!(
            scene.says(&book["profile.pin.enter"]),
            "nothing asks for a PIN"
        );
        assert!(scene.says(&book["say.pin"]));
        assert!(surface.write(Field::Pin, "123").is_empty());
        let scene = surface.draw(window);
        for part in &scene.parts {
            assert!(
                part.text() != Some("123"),
                "the PIN is drawn where anyone can read it"
            );
        }
        assert!(scene.says("\u{2022}"));
        // Three digits are no PIN, whichever way they are sent.
        assert!(surface.press(window, &book["common.done"]).is_empty());
        assert!(surface.submit().is_empty());
        let asks = surface.write(Field::Pin, "4");
        assert_eq!(
            asks,
            vec![Ask::Act(Action::EnterProfile {
                profile: "p-Ada".to_owned(),
                pin: Some("1234".to_owned()),
            })]
        );
        // And it is gone from the surface the moment it was sent.
        assert_eq!(surface.text_in(Field::Pin), "");

        // A refusal is said in the card, and not along the foot of the page as well.
        let mut turn = crate::host::Turn::default();
        turn.notices.push(contract::error::Notice {
            label: "error.pin_wrong".to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
        surface.apply(&turn);
        let wrong = &book["error.pin_wrong"];
        let scene = surface.draw(window);
        assert!(scene.says(&book["profile.pin.enter"]), "the card went");
        let said: Vec<_> = scene
            .parts
            .iter()
            .filter(|part| part.text() == Some(wrong))
            .collect();
        assert_eq!(said.len(), 1, "said {} times", said.len());
        assert!(said[0].rect.y < window.high * 0.7);
        // The next PIN takes it down, and so does putting the card away.
        assert_eq!(surface.write(Field::Pin, "2468").len(), 1);
        assert!(!surface.draw(window).says(wrong));
        surface.apply(&turn);
        surface.press(window, &book["common.cancel"]);
        assert!(!surface.draw(window).says(wrong));
    }

    /// The server gives a new profile the word `default`, which is no picture's address.
    #[test]
    fn a_new_profile_wears_a_picture_of_the_brand_s_own() {
        let mut profile = a_profile("Ada", false, false);
        for word in [None, Some(""), Some("default")] {
            profile.avatar = word.map(str::to_owned);
            assert_eq!(super::wears(1, &profile), "avatar://default/1");
        }
        profile.avatar = Some("/avatars/fern.webp".to_owned());
        assert_eq!(super::wears(1, &profile), "/avatars/fern.webp");
    }

    /// One more profile is made from the picker, for as long as the account has room.
    #[test]
    fn a_profile_is_added_from_the_picker_until_the_account_is_full() {
        let book = english();
        let window = Window::new(1440.0, 900.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profile.add"]);
        surface.write(Field::ProfileName, "Grace");
        surface.press(window, &book["profile.add.kids"]);
        let asks = surface.key("Enter");
        let [
            Ask::Request {
                method, path, body, ..
            },
        ] = asks.as_slice()
        else {
            panic!("one request makes a profile: {asks:?}");
        };
        assert_eq!((*method, path.as_str()), (HttpMethod::Post, "/v1/profiles"));
        let sent: ProfileCreate = WIRE
            .read(&body.as_ref().expect("a body").0)
            .expect("a new profile");
        assert_eq!((sent.name.as_str(), sent.kids), ("Grace", true));
        answer(&mut surface, "surface.profile.add", 200, Vec::new());
        assert!(!surface.draw(window).says(&book["profile.add.kids"]));

        let full = ["Ada", "Grace", "Leo", "Nora", "Sam"];
        answer(
            &mut surface,
            "surface.profiles",
            200,
            WIRE.write(&ProfileList {
                profiles: full.map(|name| a_profile(name, false, false)).to_vec(),
                active: None,
            })
            .expect("list")
            .0,
        );
        let scene = surface.draw(window);
        assert!(scene.says("Sam") && !scene.says(&book["profile.add"]));
    }

    /// A profile with no PIN is entered on the press, with no PIN at all rather than an empty one.
    #[test]
    fn a_profile_with_no_pin_is_entered_at_once() {
        let window = Window::new(1440.0, 900.0);
        let mut surface = watching(vec![a_profile("Ada", false, false)]);
        let asks = surface.press(window, "Ada");
        assert_eq!(
            asks,
            vec![Ask::Act(Action::EnterProfile {
                profile: "p-Ada".to_owned(),
                pin: None,
            })]
        );
    }

    #[test]
    fn every_label_this_screen_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.cancel",
            "common.done",
            "error.name",
            "profile.add",
            "profile.add.kids",
            "profile.add.kids.no",
            "profile.add.kids.yes",
            "profile.badge.kids",
            "profile.edit",
            "profile.name",
            "profile.pin.enter",
            "profiles.who",
            "profiles.manage",
            "say.pin",
            "say.profile_locked",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    fn signed_in(watching_as: Option<&str>) -> Surface {
        let mut main = a_profile("Ada", false, false);
        main.main = true;
        let people = vec![
            main,
            a_profile("Leo", false, false),
            a_profile("Bo", true, false),
        ];
        let mut surface = watching(people);
        let mut turn = Turn::default();
        turn.views.push(View {
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: watching_as.map(str::to_owned),
                scope: None,
                ended: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);
        surface
    }

    fn answer(surface: &mut Surface, request: &str, status: u32, body: Vec<u8>) -> Vec<Ask> {
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: request.to_owned(),
            status,
            elapsed_ms: 5,
            body,
        });
        surface.apply(&turn)
    }

    fn pencil(surface: &mut Surface, window: Window, name: &str) -> Vec<Ask> {
        surface.press(window, &format!("{}: {name}", english()["profile.edit"]))
    }

    fn sent(asks: &[Ask]) -> (HttpMethod, String) {
        let [Ask::Request { method, path, .. }] = asks else {
            panic!("one request: {asks:?}");
        };
        (*method, path.clone())
    }

    /// The pencils only choose. A press opens that profile's own page in the place of the faces,
    /// asks the server to change nothing, and the way back ends at the pencils.
    #[test]
    fn a_pencil_opens_that_profile_s_own_page_and_changes_nothing() {
        let book = english();
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = signed_in(None);
            surface.press(window, &book["profiles.manage"]);
            let asks = pencil(&mut surface, window, "Leo");
            assert!(
                asks.iter().all(|ask| matches!(ask, Ask::Read { .. })),
                "a pencil did more than read: {asks:?}"
            );
            let scene = surface.draw(window);
            assert!(scene.says(&book["profile.settings"]) && scene.says("Leo"));
            assert!(!scene.says("Ada") && !scene.says(&book["profiles.manage"]));
            assert!(!scene.says(&book["profile.name"]), "a name can be typed");
            surface.press(window, &book["common.back"]);
            let scene = surface.draw(window);
            assert!(scene.says(&book["profiles.manage"]) && scene.says("Ada"));
            assert!(!scene.says(&book["profiles.who"]), "at {wide}");
        }
    }

    /// The name is changed on a page of its own, sent alone, and shown from the server's answer.
    #[test]
    fn a_profile_is_renamed_on_its_own_page() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        pencil(&mut surface, window, "Leo");
        assert!(surface.press(window, "Leo").is_empty());
        surface.press(window, &book["profile.name"]);
        surface.write(Field::ProfileName, "nora");
        let asks = surface.key("Enter");
        assert_eq!(
            sent(&asks),
            (HttpMethod::Patch, "/v1/profiles/p-Leo".to_owned())
        );
        let [Ask::Request { id, body, .. }] = asks.as_slice() else {
            unreachable!()
        };
        let update: ProfileUpdate = WIRE
            .read(&body.as_ref().expect("a body").0)
            .expect("an update");
        assert_eq!(update.name.as_deref(), Some("Leonora"));
        assert!(update.kids.is_none() && update.avatar.is_none() && update.language.is_none());
        assert!(surface.key("Enter").is_empty(), "sent twice");
        let mut kept = a_profile("Leonora", false, false);
        kept.id = "p-Leo".to_owned();
        answer(
            &mut surface,
            id,
            200,
            WIRE.write(&kept).expect("a profile").0,
        );
        let scene = surface.draw(window);
        assert!(scene.says("Leonora") && scene.says(&book["profile.settings"]));
    }

    /// A refused password never sends a PIN, two PINs that differ start again, and no secret is
    /// drawn or left behind.
    #[test]
    fn a_lock_wants_the_password_and_the_same_pin_twice() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        pencil(&mut surface, window, "Leo");
        surface.press(window, &book["profile.lock"]);
        surface.write(Field::StepUpPassword, "secret words");
        assert!(!surface.draw(window).says("secret words"));
        let asks = surface.key("Enter");
        assert_eq!(sent(&asks).1, "/v1/auth/confirm");
        let Ask::Request { id, .. } = &asks[0] else {
            unreachable!()
        };
        assert!(answer(&mut surface, id, 403, Vec::new()).is_empty());
        assert!(surface.draw(window).says(&book["error.sign_in"]));
        surface.write(Field::StepUpPassword, "secret words");
        surface.key("Enter");
        answer(&mut surface, id, 200, Vec::new());
        surface.write(Field::Pin, "24689");
        assert!(!surface.draw(window).says("2"), "a digit is drawn");
        assert!(surface.key("Enter").is_empty());
        surface.write(Field::Pin, "1111");
        assert!(
            surface.key("Enter").is_empty(),
            "PINs that differ were sent"
        );
        assert!(surface.draw(window).says(&book["profile.lock.mismatch"]));
        surface.write(Field::Pin, "2468");
        surface.key("Enter");
        surface.write(Field::Pin, "2468");
        let asks = surface.key("Enter");
        assert_eq!(
            sent(&asks),
            (HttpMethod::Put, "/v1/profiles/p-Leo/pin".to_owned())
        );
        let Ask::Request { id, .. } = &asks[0] else {
            unreachable!()
        };
        answer(&mut surface, id, 200, Vec::new());
        assert!(surface.draw(window).says(&book["profile.lock.remove"]));

        surface.press(window, &book["profile.lock.remove"]);
        surface.write(Field::StepUpPassword, "secret words");
        surface.key("Escape");
        assert_eq!(surface.text_in(Field::StepUpPassword), "");
    }

    /// Deleting asks first, and is not offered for the account's first profile or the one watching.
    #[test]
    fn a_profile_is_deleted_only_after_the_question_and_never_the_first_one() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        pencil(&mut surface, window, "Ada");
        assert!(!surface.draw(window).says(&book["profile.delete"]));
        surface.key("Escape");
        pencil(&mut surface, window, "Leo");
        assert!(surface.press(window, &book["profile.delete"]).is_empty());
        assert!(surface.draw(window).says(&book["profile.delete.ask"]));
        assert!(
            surface.key("Enter").is_empty(),
            "Enter alone deleted a profile"
        );
        let asks = surface.press(window, &book["profile.delete"]);
        assert_eq!(
            sent(&asks),
            (HttpMethod::Delete, "/v1/profiles/p-Leo".to_owned())
        );
        answer(&mut surface, "surface.profile.delete", 200, Vec::new());
        assert!(surface.draw(window).says(&book["profiles.manage"]));

        let mut watching = signed_in(Some("p-Leo"));
        watching.press(window, &book["profiles.manage"]);
        pencil(&mut watching, window, "Leo");
        assert!(!watching.draw(window).says(&book["profile.delete"]));
    }

    /// Escape steps back one thing at a time, and a child is never offered the button.
    #[test]
    fn managing_is_left_a_step_at_a_time_and_is_not_a_child_s() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        pencil(&mut surface, window, "Leo");
        surface.press(window, "Leo");
        assert!(surface.draw(window).says(&book["profile.name"]));
        for next in ["profile.settings", "profiles.manage", "profiles.who"] {
            surface.key("Escape");
            assert!(surface.draw(window).says(&book[next]), "{next}");
        }

        assert!(
            !signed_in(Some("p-Bo"))
                .draw(window)
                .says(&book["profiles.manage"])
        );
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert!(scene.says(&book["profiles.manage"]), "at {wide}");
            assert!(scene.outside().is_empty(), "outside at {wide}");
        }
    }
}
