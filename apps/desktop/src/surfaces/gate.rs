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

use super::door;
use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// The letter that stands in for a picture of a person: the first of their name.
fn letter(name: &str) -> String {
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
const NAME_GAP: f64 = 14.0;

/// One gathered line where it fits, and the page's grid where it does not.
fn stand(window: super::Window, count: usize, manage: bool) -> Stand {
    let (wide, high) = (window.wide, window.high);
    let many = count.max(1) as f64;
    let small = wide < 600.0;
    let gap = if small { 18.0 } else { 36.0 };
    let room = (sizes::content(wide) - (many - 1.0) * gap) / many;
    let side = (wide * 0.125).clamp(112.0, 184.0).min(room);
    let (heading_size, heading_high) = if small { (28.0, 36.0) } else { (44.0, 54.0) };
    let under = if small { 28.0 } else { 44.0 };
    let button_room = if manage { 48.0 + 44.0 } else { 0.0 };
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
            button: faces_y + side + NAME_GAP + NAME_HIGH + 48.0,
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

/// The picture a profile wears.
fn wears(place: usize, profile: &Profile) -> String {
    profile
        .avatar
        .as_deref()
        .filter(|address| !address.trim().is_empty())
        .map_or_else(|| default_avatar_uri(place, profile.kids), str::to_owned)
}

/// One profile: the face, the name under it, a lock where it has a PIN, and the child's mark. While
/// the profiles are being managed a press opens the profile's name instead of the profile.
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
        Part::plate(rect, ink, Corner::Card)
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
    scene.add(Part::picture(rect, Corner::Card, wears(place, profile)));
    if managing {
        scene.add(Part::plate(rect, Ink::Background, Corner::Card).opacity(0.56));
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

/// The card that changes one profile: its name, and the end of it.
fn editor(surface: &Surface, scene: &mut Scene, profile: &Profile) {
    let wide = scene.window.wide;
    let inset = if wide < 600.0 { 20.0 } else { 32.0 };
    let (_, head_high) = sizes::row_title(wide);
    let (_, line_high) = sizes::body_type(wide);
    let pill = sizes::pill(wide);
    let gap = 16.0;
    let ends = surface.can_delete(profile);
    let high = if surface.deleting {
        head_high + line_high + pill + 2.0 * gap + 2.0 * inset
    } else {
        head_high
            + line_high
            + 2.0 * pill
            + 2.0 * gap
            + if ends { gap + 28.0 } else { 0.0 }
            + 2.0 * inset
    };
    let card_wide = sizes::content(wide).min(480.0);
    let card = Rect::new(
        (wide - card_wide) / 2.0,
        ((scene.window.high - high) / 2.0).max(sizes::BAR_HIGH),
        card_wide,
        high,
    );
    scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.10, 1.0));
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    let half = Rect::new(at.x, 0.0, (at.wide - gap) / 2.0, 0.0);
    let pair = |scene: &mut Scene, y: f64, ink: Ink, on: Ink, yes: Ask, no: LocalMove| {
        let left = Rect::new(half.x, y, half.wide, 0.0);
        door::button(scene, left, ink, on, &surface.text("common.done"), yes);
        let right = Rect::new(half.x + half.wide + gap, y, half.wide, 0.0);
        door::button(
            scene,
            right,
            Ink::Raised,
            Ink::Text,
            &surface.text("common.cancel"),
            Ask::Local(no),
        );
    };
    if surface.deleting {
        at.y += door::heading(scene, at, &surface.text("profile.delete.ask")) + gap;
        at.y += door::line(scene, at, Ink::Muted, &profile.name) + gap;
        let yes = Ask::Local(LocalMove::DeleteProfile);
        pair(
            scene,
            at.y,
            Ink::Join,
            Ink::JoinText,
            yes,
            LocalMove::KeepProfile,
        );
        return;
    }
    at.y += door::heading(scene, at, &surface.text("profile.edit")) + gap;
    at.y += door::field(surface, scene, at, Field::ProfileName, "profile.name") + gap;
    let yes = Ask::Local(LocalMove::SaveProfile);
    pair(
        scene,
        at.y,
        Ink::Text,
        Ink::Background,
        yes,
        LocalMove::CloseProfile,
    );
    at.y += pill + gap;
    if ends {
        let words = surface.text("profile.delete");
        let link = Rect::new(at.x, at.y, at.wide, 40.0);
        scene.add(
            Part::plate(link, Ink::Join, Corner::Button)
                .opacity(0.01)
                .touched(Touch::Does(Ask::Local(LocalMove::AskDeleteProfile)))
                .saying(words.clone()),
        );
        scene.add(Part::words(link, Ink::Join, words, 15.0, 600).middle());
    }
}

/// The card that asks for a PIN, over the faces.
fn pin(surface: &Surface, scene: &mut Scene, profile: &str) {
    let wide = scene.window.wide;
    let (_, line_high) = sizes::body_type(wide);
    let (_, head_high) = sizes::row_title(wide);
    let high = head_high
        + line_high
        + (line_high + sizes::pill(wide))
        + sizes::pill(wide)
        + 3.0 * sizes::GUTTER
        + 2.0 * sizes::hero_inset(wide);
    let card = door::card(scene, high);
    let inset = sizes::hero_inset(wide);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += door::heading(scene, at, &surface.text("say.pin")) + sizes::GUTTER;
    at.y += door::line(scene, at, Ink::Muted, &surface.text("profile.pin.enter")) + sizes::GUTTER;
    at.y += door::field(surface, scene, at, Field::Pin, "say.pin") + sizes::GUTTER;
    door::button(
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
    let wide = scene.window.wide;
    let high = scene.window.high;
    // The brand's own light from above the page, and gone by the time it reaches the faces.
    scene.add(Part::scrim(
        Rect::new(0.0, 0.0, wide, (high * 0.62).max(240.0)),
        Ink::Accent,
        Corner::Square,
        ScrimDir::Glow,
        0.22,
        0.0,
    ));
    let mut lockup = Part::plate(
        Rect::new(
            sizes::margin(wide),
            (sizes::BAR_HIGH - 24.0) / 2.0,
            122.0,
            24.0,
        ),
        Ink::Text,
        Corner::Square,
    );
    lockup.mark = Mark::Lockup;
    scene.add(lockup);

    let manage = surface.may_manage_profiles();
    let at = stand(scene.window, surface.profiles.len(), manage);
    scene.add(
        Part::words(
            at.heading,
            Ink::Text,
            surface.text(if surface.managing {
                "profiles.manage"
            } else {
                "profiles.choose"
            }),
            at.heading_size,
            700,
        )
        .displayed()
        .middle(),
    );
    for (place, (profile, face)) in surface.profiles.iter().zip(&at.faces).enumerate() {
        person(surface, scene, place, profile, *face);
    }
    if manage {
        let words = surface.text(if surface.managing {
            "common.done"
        } else {
            "profiles.manage"
        });
        let button_w = (words.chars().count() as f64 * 8.4 + 52.0).clamp(120.0, 280.0);
        let button = Rect::new((wide - button_w) / 2.0, at.button, button_w, 44.0);
        let mut plate = Part::plate(
            button,
            if surface.managing {
                Ink::Text
            } else {
                Ink::Raised
            },
            Corner::Button,
        )
        .touched(Touch::Does(Ask::Local(LocalMove::ManageProfiles)))
        .saying(words.clone());
        if !surface.managing {
            plate = plate.opacity(0.55).border(Ink::Text, 0.22, 1.0);
        }
        scene.add(plate);
        let on = if surface.managing {
            Ink::Background
        } else {
            Ink::Text
        };
        scene.add(Part::words(button, on, words, 15.0, 600).middle());
    }
    if let Some(profile) = &surface.locked {
        veil(surface, scene, LocalMove::CancelPin);
        pin(surface, scene, profile);
    } else if let Some(profile) = surface.edited_profile() {
        veil(surface, scene, LocalMove::CloseProfile);
        editor(surface, scene, profile);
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
    use contract::account::{ProfileList, ProfileUpdate};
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
            assert!(scene.says(&book["profiles.choose"]), "at {wide}");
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
        assert!(scene.says("\u{2022}\u{2022}\u{2022}\u{2022}"));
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
            "profile.badge.kids",
            "profile.delete",
            "profile.delete.ask",
            "profile.edit",
            "profile.name",
            "profile.pin.enter",
            "profiles.choose",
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

    /// The button under the faces really changes a profile: its name goes to the server, and the
    /// list the server then has is the one that is drawn.
    #[test]
    fn a_profile_is_renamed_from_the_picker() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        let edit = format!("{}: Leo", book["profile.edit"]);
        assert!(
            surface.press(window, &edit).is_empty(),
            "managing entered a profile"
        );
        assert!(surface.draw(window).says("Leo"));
        surface.write(Field::ProfileName, "nora");
        let asks = surface.key("Enter");
        let [
            Ask::Request {
                method, path, body, ..
            },
        ] = asks.as_slice()
        else {
            panic!("one request renames a profile: {asks:?}");
        };
        assert_eq!(
            (*method, path.as_str()),
            (HttpMethod::Patch, "/v1/profiles/p-Leo")
        );
        let sent: ProfileUpdate = WIRE
            .read(&body.as_ref().expect("a body").0)
            .expect("an update");
        assert_eq!(sent.name.as_deref(), Some("Leonora"));
        assert_eq!(sent.kids, None, "only the name was changed");

        let asks = answer(&mut surface, "surface.profile.save", 200, Vec::new());
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/profiles"))
        );
        let list = ProfileList {
            profiles: vec![a_profile("Leonora", false, false)],
        };
        answer(
            &mut surface,
            "surface.profiles",
            200,
            WIRE.write(&list).expect("list").0,
        );
        let scene = surface.draw(window);
        assert!(scene.says("Leonora") && !scene.says(&book["profile.name"]));
    }

    /// Deleting asks first, and is not offered for the account's first profile or the one watching.
    #[test]
    fn a_profile_is_deleted_only_after_the_question_and_never_the_first_one() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        surface.press(window, &format!("{}: Ada", book["profile.edit"]));
        assert!(!surface.draw(window).says(&book["profile.delete"]));
        surface.key("Escape");
        surface.press(window, &format!("{}: Leo", book["profile.edit"]));
        assert!(surface.press(window, &book["profile.delete"]).is_empty());
        assert!(surface.draw(window).says(&book["profile.delete.ask"]));
        assert!(
            surface.key("Enter").is_empty(),
            "Enter alone deleted a profile"
        );
        let asks = surface.press(window, &book["common.done"]);
        assert!(
            matches!(
                asks.as_slice(),
                [Ask::Request { method: HttpMethod::Delete, path, .. }] if path == "/v1/profiles/p-Leo"
            ),
            "{asks:?}"
        );

        let mut watching = signed_in(Some("p-Leo"));
        watching.press(window, &book["profiles.manage"]);
        watching.press(window, &format!("{}: Leo", book["profile.edit"]));
        assert!(!watching.draw(window).says(&book["profile.delete"]));
    }

    /// Escape steps back one thing at a time, and a child is never offered the button.
    #[test]
    fn managing_is_left_a_step_at_a_time_and_is_not_a_child_s() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = signed_in(None);
        surface.press(window, &book["profiles.manage"]);
        surface.press(window, &format!("{}: Leo", book["profile.edit"]));
        surface.key("Escape");
        assert!(!surface.draw(window).says(&book["profile.name"]));
        assert!(!surface.draw(window).says(&book["profiles.choose"]));
        surface.key("Escape");
        assert!(surface.draw(window).says(&book["profiles.choose"]));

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
