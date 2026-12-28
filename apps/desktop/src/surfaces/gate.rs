//! Who is watching.
//!
//! The faces of one household fit in one line, so they are gathered in the middle of the window
//! under the question, with nothing else to look at. Where they do not fit they fall back to the
//! page's own grid: the same page margin, the same count across and the same 8 px gutter as a row
//! of tiles. A face there is a square as tall as a tile, which is the one measurement the
//! reference gives for anything that size.
//!
//! A profile with a PIN opens the PIN card instead of entering: `Profile.has_pin` is the server's
//! own answer and the only thing this screen reads it for. No PIN is ever held in a view, and the
//! one typed here is drawn as marks and dropped the moment it is sent.

use contract::account::Profile;
use contract::core_msg::Action;

use super::browse::about_wide;
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, cards, door, sizes};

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

const NAME_HIGH: f64 = 26.0;
const NAME_GAP: f64 = 12.0;
const MANAGE_HIGH: f64 = 46.0;

/// One gathered line where it fits, and the page's grid where it does not.
fn stand(window: super::Window, count: usize, manage: bool) -> Stand {
    let (wide, high) = (window.wide, window.high);
    let many = count.max(1) as f64;
    let compact = wide < 940.0;
    let gap = if wide < 600.0 { 18.0 } else { 32.0 };
    let room = (sizes::content(wide) - (many - 1.0) * gap) / many;
    let side = if compact { 120.0_f64 } else { 152.0 }.min(room);
    let (heading_size, heading_high) = if wide < 600.0 {
        (28.0, 36.0)
    } else if compact {
        (36.0, 46.0)
    } else {
        (48.0, 58.0)
    };
    let under = if compact { 38.0 } else { 46.0 };
    let button_gap = if compact { 38.0 } else { 46.0 };
    let button_room = if manage {
        button_gap + MANAGE_HIGH
    } else {
        0.0
    };
    let block = heading_high + under + side + NAME_GAP + NAME_HIGH + button_room;
    if side >= 88.0 && block + 2.0 * sizes::BAR_HIGH <= high {
        let top = (high - block) / 2.0;
        let line = many * side + (many - 1.0) * gap;
        let from = (wide - line) / 2.0;
        let faces_y = top + heading_high + under;
        return Stand {
            heading: Rect::new(sizes::margin(wide), top, sizes::content(wide), heading_high),
            heading_size,
            faces: (0..count)
                .map(|place| Rect::new(from + place as f64 * (side + gap), faces_y, side, side))
                .collect(),
            button: faces_y + side + NAME_GAP + NAME_HIGH + button_gap,
        };
    }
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
        heading: Rect::new(
            sizes::margin(wide),
            sizes::BAR_HIGH - 12.0,
            sizes::content(wide),
            40.0,
        ),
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
            (rect.high * 0.32).max(26.0),
            600,
        )
        .middle()
        .displayed(),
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
    let name_at = Rect::new(
        rect.x - 8.0,
        rect.bottom() + NAME_GAP,
        rect.wide + 16.0,
        NAME_HIGH,
    );
    scene.add(
        Part::words(name_at, Ink::Text, profile.name.clone(), 18.0, 500)
            .middle()
            .opacity(0.92),
    );
    if profile.has_pin {
        let lock = Rect::new(rect.right() - 34.0, rect.y + 10.0, 24.0, 24.0);
        scene.add(Part::plate(lock, Ink::Background, Corner::Button).opacity(0.66));
        scene.add(Part::glyph(
            Rect::new(lock.x + 6.0, lock.y + 6.0, 12.0, 12.0),
            Ink::Text,
            Glyph::Lock,
        ));
    }
    if profile.kids {
        let words = surface.text("profile.badge.kids");
        let badge_w = (words.chars().count() as f64 * 8.0 + 18.0).clamp(46.0, rect.wide - 12.0);
        let badge = Rect::new(
            rect.right() - badge_w - 10.0,
            rect.bottom() - 32.0,
            badge_w,
            22.0,
        );
        scene.add(Part::plate(badge, Ink::Background, Corner::ChipEnd).opacity(0.72));
        scene.add(Part::words(badge, Ink::Text, words, 12.0, 600).middle());
    }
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
    let side = 40.0;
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
    scene.add(
        Part::words(
            Rect::new(
                rect.x - 8.0,
                rect.bottom() + NAME_GAP,
                rect.wide + 16.0,
                NAME_HIGH,
            ),
            Ink::Text,
            words,
            18.0,
            500,
        )
        .middle()
        .opacity(0.74),
    );
}

/// The card that makes one more profile: its name, and whether it is a child's.
fn adder(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let inset = if wide < 600.0 { 20.0 } else { 32.0 };
    let (_, head_high) = sizes::row_title(wide);
    let (_, line_high) = sizes::body_type(wide);
    let pill = sizes::pill(wide);
    let gap = 16.0;
    let card = middle_card(
        scene,
        head_high + line_high + 3.0 * pill + 3.0 * gap + 2.0 * inset,
    );
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += cards::heading(scene, at, &surface.text("profile.add")) + gap;
    at.y += cards::field(surface, scene, at, Field::ProfileName, "profile.name") + gap;
    let words = surface.text("profile.add.kids");
    let row = Rect::new(at.x, at.y, at.wide, pill);
    let track = Rect::new(row.right() - 46.0, row.y + (pill - 26.0) / 2.0, 46.0, 26.0);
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
        Rect::new(row.x, row.y, row.wide - 62.0, row.high),
        Ink::Text,
        words,
        16.0,
        500,
    ));
    scene.add(if surface.new_kids {
        Part::plate(track, Ink::Accent, Corner::Button)
    } else {
        Part::plate(track, Ink::Text, Corner::Button).opacity(0.22)
    });
    let knob = if surface.new_kids {
        track.right() - 23.0
    } else {
        track.x + 3.0
    };
    scene.add(Part::plate(
        Rect::new(knob, track.y + 3.0, 20.0, 20.0),
        Ink::Text,
        Corner::Button,
    ));
    at.y += pill + gap;
    pair(
        surface,
        scene,
        at,
        (Ink::Text, Ink::Background),
        Ask::Local(LocalMove::SaveProfile),
        LocalMove::CloseProfile,
    );
}

/// A card this tall over the faces, in the middle of the window.
fn middle_card(scene: &mut Scene, high: f64) -> Rect {
    let wide = scene.window.wide;
    let card_wide = sizes::content(wide).min(480.0);
    let card = Rect::new(
        (wide - card_wide) / 2.0,
        ((scene.window.high - high) / 2.0).max(sizes::BAR_HIGH),
        card_wide,
        high,
    );
    scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.10, 1.0));
    card
}

/// Yes and no, side by side across this column.
fn pair(
    surface: &Surface,
    scene: &mut Scene,
    at: Rect,
    (ink, on): (Ink, Ink),
    yes: Ask,
    no: LocalMove,
) {
    let gap = 16.0;
    let half = (at.wide - gap) / 2.0;
    cards::button(
        scene,
        Rect::new(at.x, at.y, half, 0.0),
        ink,
        on,
        &surface.text("common.done"),
        yes,
    );
    cards::button(
        scene,
        Rect::new(at.x + half + gap, at.y, half, 0.0),
        Ink::Raised,
        Ink::Text,
        &surface.text("common.cancel"),
        Ask::Local(no),
    );
}

/// The card that asks for a PIN, over the faces.
fn pin(surface: &Surface, scene: &mut Scene, profile: &str) {
    let wide = scene.window.wide;
    let inset = if wide < 600.0 { 20.0 } else { 32.0 };
    let gap = 24.0;
    let words = surface.text("profile.pin.enter");
    let inside = sizes::content(wide).min(480.0) - 2.0 * inset;
    let words_high = 28.0 * door::lines(&words, 20.0, inside);
    let high = words_high + door::BOX_HIGH + sizes::pill(wide) + 2.0 * gap + 2.0 * inset;
    let card = middle_card(scene, high);
    let mut at = Rect::new(card.x + inset, card.y + inset, inside, words_high);
    scene.add(
        Part::words(at, Ink::Text, words, 20.0, 600)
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
    cards::button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("common.done"),
        Ask::Act(Action::EnterProfile {
            profile: profile.to_owned(),
            pin: Some(surface.text_in(Field::Pin).to_owned()),
        }),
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
        .opacity(0.78)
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
            800,
        )
        .displayed()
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
        let pencil = if surface.managing { 0.0 } else { 25.0 };
        let words_w = about_wide(&words, 15.0) * 1.02;
        let button_w = (words_w + pencil + 48.0).min(sizes::content(wide));
        let button = Rect::new((wide - button_w) / 2.0, at.button, button_w, MANAGE_HIGH);
        let (plate, on) = if surface.managing {
            (
                Part::plate(button, Ink::Text, Corner::Button),
                Ink::Background,
            )
        } else {
            (
                Part::plate(button, Ink::Text, Corner::Button).opacity(0.14),
                Ink::Text,
            )
        };
        scene.add(
            plate
                .touched(Touch::Does(Ask::Local(LocalMove::ManageProfiles)))
                .saying(words.clone()),
        );
        if surface.managing {
            scene.add(Part::words(button, on, words, 15.0, 600).middle());
        } else {
            scene.add(Part::glyph(
                Rect::new(button.x + 24.0, button.y + 15.0, 16.0, 16.0),
                on,
                Glyph::Edit,
            ));
            scene.add(Part::words(
                Rect::new(
                    button.x + 24.0 + pencil,
                    button.y,
                    button.wide - 36.0 - pencil,
                    button.high,
                ),
                on,
                words,
                15.0,
                600,
            ));
        }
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
    use super::super::reading::english;
    use super::super::scene::Field;
    use super::super::tests::a_profile;
    use super::super::{Ask, Face, Surface, Window, sizes};
    use super::face_at;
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
            profiles: Some(ProfileList { profiles }),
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
        surface.write(Field::Pin, "1234");
        let scene = surface.draw(window);
        for part in &scene.parts {
            assert!(
                part.text() != Some("1234"),
                "the PIN is drawn where anyone can read it"
            );
        }
        assert!(scene.says("\u{2022}"));
        let asks = surface.press(window, &book["common.done"]);
        assert_eq!(
            asks,
            vec![Ask::Act(Action::EnterProfile {
                profile: "p-Ada".to_owned(),
                pin: Some("1234".to_owned()),
            })]
        );
        // And it is gone from the surface the moment it was sent.
        assert_eq!(surface.text_in(Field::Pin), "");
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
