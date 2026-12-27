//! The way in: the landing and sign in.
//!
//! The shell resolves the server address before opening the host, so this surface draws no server
//! address screen.
//!
//! What is **not** here, named rather than left to be noticed: joining. `door::Join` on the web is
//! a form of five fields that creates an account, and the keys for it are not all in `strings/`
//! either (`apps/web/src/surfaces/door.rs` says which two are missing). This surface draws the way
//! in for someone who has an account; the way to make one arrives with those keys.

use contract::address;

use super::scene::{Corner, Field, Ink, Mark, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, SignInMode, Surface, sizes};

/// How many gaps of running text a card holds between its parts: the gutter the reference
/// measured between two stacked pills.
const GAP: f64 = sizes::GUTTER;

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

/// A box a viewer types into: its name above it, the plate, and what is in it.
///
/// A secret field never puts what was typed into the scene. It draws one mark per character, so a
/// painter, a screen capture and a test all see the same thing a shoulder does.
pub(super) fn field(
    surface: &Surface,
    scene: &mut Scene,
    rect: Rect,
    which: Field,
    label: &str,
) -> f64 {
    let wide = scene.window.wide;
    let (body_size, line_high) = sizes::body_type(wide);
    let label_size = body_size.min(14.5);
    let input_size = body_size.min(16.0);
    let high = sizes::pill(wide);
    scene.add(Part::words(
        Rect::new(rect.x, rect.y, rect.wide, line_high),
        Ink::Muted,
        surface.text(label),
        label_size,
        500,
    ));
    let box_at = Rect::new(rect.x, rect.y + line_high, rect.wide, high);
    scene.add(
        Part::plate(box_at, Ink::Raised, Corner::Field)
            .border(
                if surface.caret == Some(which) {
                    Ink::Accent
                } else {
                    Ink::Text
                },
                if surface.caret == Some(which) {
                    0.85
                } else {
                    0.14
                },
                if surface.caret == Some(which) {
                    1.5
                } else {
                    1.0
                },
            )
            .touched(Touch::Field(which))
            .saying(surface.text(label)),
    );
    let typed = surface.text_in(which);
    let shown = if which.secret() {
        "\u{2022}".repeat(typed.chars().count())
    } else {
        typed.to_owned()
    };
    let inside = Rect::new(
        box_at.x + 12.0,
        box_at.y + (high - 22.0) / 2.0,
        (box_at.wide - 24.0).max(0.0),
        22.0,
    );
    if !shown.is_empty() {
        scene.add(Part::words(
            inside,
            Ink::Text,
            shown.clone(),
            input_size,
            400,
        ));
    }
    if surface.caret == Some(which) {
        scene.add(Part {
            rect: inside,
            ink: Ink::Accent,
            corner: Corner::Square,
            mark: Mark::Caret {
                after: shown,
                size: input_size,
            },
            touch: None,
            says: String::new(),
            focused: false,
            alpha: 1.0,
            border: None,
        });
    }
    line_high + high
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

/// How tall a card of this many lines, fields and buttons is.
fn stack(wide: f64, headings: f64, lines: f64, fields: f64, buttons: f64) -> f64 {
    let (_, line_high) = sizes::body_type(wide);
    let (_, head_high) = sizes::row_title(wide);
    let parts = headings + lines + fields + buttons;
    headings * head_high
        + lines * line_high
        + fields * (line_high + sizes::pill(wide))
        + buttons * sizes::pill(wide)
        + (parts - 1.0).max(0.0) * GAP
        + 2.0 * sizes::hero_inset(wide)
}

/// The landing: only reached when accounts are required (`platform/core/src/routes.rs` routes `/`
/// straight to Home when accounts are off), so it offers sign-in and account creation and never a
/// guest Home button.
pub(super) fn landing(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let join_words = surface.text("door.join");
    let help_words = surface.text("door.help");
    let mut buttons = 1.0;
    if !join_words.is_empty() {
        buttons += 1.0;
    }
    if !help_words.is_empty() {
        buttons += 1.0;
    }
    let high = stack(wide, 1.0, 0.0, 0.0, buttons);
    let card = card(scene, high);
    let inset = sizes::hero_inset(wide);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += heading(scene, at, &surface.text("door.watch")) + GAP;
    at.y += button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("door.sign_in"),
        Ask::Go(address::SIGN_IN.to_owned()),
    ) + GAP;
    if !join_words.is_empty() {
        at.y += button(
            scene,
            at,
            Ink::Join,
            Ink::JoinText,
            &join_words,
            Ask::Go(address::SIGN_IN.to_owned()),
        ) + GAP;
    }
    if !help_words.is_empty() {
        button(
            scene,
            at,
            Ink::Raised,
            Ink::Text,
            &help_words,
            Ask::Go(address::HELP.to_owned()),
        );
    }
}

/// Sign in, email-code sign-in, password recovery, and account creation.
pub(super) fn sign_in(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let (field_count, btn_count) = match surface.sign_in_mode {
        SignInMode::Password => (2.0, 4.0),
        SignInMode::EmailCode => (2.0, 2.0),
        SignInMode::RecoveryEmail => (1.0, 2.0),
        SignInMode::RecoveryFinish => (3.0, 2.0),
        SignInMode::Join => (3.0, 2.0),
    };
    let high = stack(wide, 1.0, 0.0, field_count, btn_count);
    let card = card(scene, high);
    let inset = sizes::hero_inset(wide);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    let title_key = match surface.sign_in_mode {
        SignInMode::RecoveryEmail | SignInMode::RecoveryFinish => "signin.reset_password",
        SignInMode::Join => "door.join",
        SignInMode::Password | SignInMode::EmailCode => "door.sign_in",
    };
    at.y += heading(scene, at, &surface.text(title_key)) + GAP;

    match surface.sign_in_mode {
        SignInMode::Password => {
            at.y += field(surface, scene, at, Field::Email, "signin.email") + GAP;
            at.y += field(surface, scene, at, Field::Password, "signin.password") + GAP;
            at.y += button(
                scene,
                at,
                Ink::Accent,
                Ink::AccentText,
                &surface.text("door.sign_in"),
                surface.sign_in_submit_ask(),
            ) + GAP;
            at.y += button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("signin.code.send"),
                Ask::Local(LocalMove::SignInMode(SignInMode::EmailCode)),
            ) + GAP;
            at.y += button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("signin.forgot"),
                Ask::Local(LocalMove::SignInMode(SignInMode::RecoveryEmail)),
            ) + GAP;
            button(
                scene,
                at,
                Ink::Join,
                Ink::JoinText,
                &surface.text("door.join"),
                Ask::Local(LocalMove::SignInMode(SignInMode::Join)),
            );
        }
        SignInMode::EmailCode => {
            at.y += field(surface, scene, at, Field::Email, "signin.email") + GAP;
            at.y += field(surface, scene, at, Field::Code, "signin.code") + GAP;
            at.y += button(
                scene,
                at,
                Ink::Accent,
                Ink::AccentText,
                &surface.text("door.sign_in"),
                surface.sign_in_submit_ask(),
            ) + GAP;
            button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("signin.password"),
                Ask::Local(LocalMove::SignInMode(SignInMode::Password)),
            );
        }
        SignInMode::RecoveryEmail => {
            at.y += field(surface, scene, at, Field::Email, "signin.email") + GAP;
            at.y += button(
                scene,
                at,
                Ink::Accent,
                Ink::AccentText,
                &surface.text("signin.reset_password"),
                surface.sign_in_submit_ask(),
            ) + GAP;
            button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("door.sign_in"),
                Ask::Local(LocalMove::SignInMode(SignInMode::Password)),
            );
        }
        SignInMode::RecoveryFinish => {
            at.y += field(surface, scene, at, Field::Email, "signin.email") + GAP;
            at.y += field(surface, scene, at, Field::Code, "signin.code") + GAP;
            at.y += field(
                surface,
                scene,
                at,
                Field::NewPassword,
                "signin.new_password",
            ) + GAP;
            at.y += button(
                scene,
                at,
                Ink::Accent,
                Ink::AccentText,
                &surface.text("signin.reset_password"),
                surface.sign_in_submit_ask(),
            ) + GAP;
            button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("door.sign_in"),
                Ask::Local(LocalMove::SignInMode(SignInMode::Password)),
            );
        }
        SignInMode::Join => {
            at.y += field(surface, scene, at, Field::Name, "settings.account_name") + GAP;
            at.y += field(surface, scene, at, Field::Email, "signin.email") + GAP;
            at.y += field(surface, scene, at, Field::Password, "signin.password") + GAP;
            at.y += button(
                scene,
                at,
                Ink::Join,
                Ink::JoinText,
                &surface.text("door.join"),
                surface.sign_in_submit_ask(),
            ) + GAP;
            button(
                scene,
                at,
                Ink::Raised,
                Ink::Text,
                &surface.text("door.sign_in"),
                Ask::Local(LocalMove::SignInMode(SignInMode::Password)),
            );
        }
    }
}

/// Approve or refuse a television/device sign-in code (`Face::Activate`).
pub(super) fn activate(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    if let Some(done_key) = surface.device_done {
        let high = stack(wide, 1.0, 0.0, 0.0, 1.0);
        let card = card(scene, high);
        let inset = sizes::hero_inset(wide);
        let mut at = Rect::new(
            card.x + inset,
            card.y + inset,
            (card.wide - 2.0 * inset).max(0.0),
            0.0,
        );
        at.y += heading(scene, at, &surface.text(done_key)) + GAP;
        button(
            scene,
            at,
            Ink::Accent,
            Ink::AccentText,
            &surface.text("nav.home"),
            Ask::Go(address::HOME.to_owned()),
        );
        return;
    }
    let high = stack(wide, 1.0, 0.0, 1.0, 2.0);
    let card = card(scene, high);
    let inset = sizes::hero_inset(wide);
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += heading(scene, at, &surface.text("signin.step2")) + GAP;
    at.y += field(surface, scene, at, Field::Code, "signin.code") + GAP;
    at.y += button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("common.done"),
        surface.device_decision_ask(true),
    ) + GAP;
    button(
        scene,
        at,
        Ink::Raised,
        Ink::Text,
        &surface.text("common.cancel"),
        surface.device_decision_ask(false),
    );
}

#[cfg(test)]
mod tests {
    use super::super::reading::{english, source};
    use super::super::scene::{Field, Mark};
    use super::super::tests::route;
    use super::super::{Ask, Face, Surface, Window};
    use crate::host::Turn;
    use contract::core_msg::{Action, Target, View};
    use contract::hello::Hello;

    /// Every window the reference measured, so a screen is checked at the widths the layout steps
    /// at and not only at a comfortable one.
    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    fn hello(accounts_required: bool) -> Hello {
        let mut parsed: Hello = serde_json::from_str(&source(
            "platform/contract/fixtures/2026-11-05/valid/Hello.basic.json",
        ))
        .expect("Hello.basic.json reads");
        parsed.features.accounts_required = accounts_required;
        parsed
    }

    fn apply_hello(surface: &mut Surface, accounts_required: bool) {
        let mut turn = Turn::default();
        turn.views.push(View {
            hello: Some(hello(accounts_required)),
            ..View::default()
        });
        surface.apply(&turn);
    }

    #[test]
    fn the_landing_offers_sign_in_and_never_draws_a_home_button() {
        let book = english();
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = Surface::new();
            route(&mut surface, Target::Start);
            apply_hello(&mut surface, true);
            let scene = surface.draw(window);
            assert_eq!(scene.face, Face::Door, "at {wide}");
            assert!(scene.says(&book["door.watch"]), "at {wide}");
            assert!(scene.says(&book["door.sign_in"]), "at {wide}");
            assert!(
                !scene.says(&book["nav.home"]),
                "door must never offer a guest Home button at {wide}"
            );
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let asks = surface.press(window, &book["door.sign_in"]);
            assert_eq!(
                asks,
                vec![Ask::Go(contract::address::SIGN_IN.to_owned())],
                "at {wide}"
            );
        }
    }

    #[test]
    fn signing_in_sends_what_was_typed_and_never_draws_the_password() {
        let book = english();
        let secret = "correct horse battery";
        for (wide, high) in WINDOWS {
            let window = Window::new(wide, high);
            let mut surface = Surface::new();
            route(&mut surface, Target::SignIn);
            surface.write(Field::Email, "ada@example.test");
            surface.write(Field::Password, secret);
            let scene = surface.draw(window);
            assert!(scene.says(&book["signin.email"]), "at {wide}");
            assert!(scene.says(&book["signin.password"]), "at {wide}");
            assert!(scene.says("ada@example.test"), "at {wide}");
            // The whole point of a secret field: no part of the scene carries the password, and
            // one mark is drawn per character instead.
            for part in &scene.parts {
                if let Mark::Words { text, .. } = &part.mark {
                    assert!(!text.contains(secret), "the password is drawn at {wide}");
                    assert!(!text.contains("battery"), "part of it is drawn at {wide}");
                }
            }
            assert!(
                scene.says(&"\u{2022}".repeat(secret.chars().count())),
                "the password is not marked at {wide}"
            );
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
            let asks = surface.press(window, &book["door.sign_in"]);
            assert_eq!(
                asks,
                vec![Ask::Act(Action::SignIn {
                    email: "ada@example.test".to_owned(),
                    password: secret.to_owned(),
                })],
                "at {wide}"
            );
        }
    }

    /// A password stops being held the moment it has been sent.
    #[test]
    fn a_password_does_not_outlive_the_press_that_sent_it() {
        let mut surface = Surface::new();
        route(&mut surface, Target::SignIn);
        surface.write(Field::Email, "ada@example.test");
        surface.write(Field::Password, "hunter2");
        surface.submit();
        assert_eq!(surface.text_in(Field::Password), "");
        // The email stays: it is not a secret, and a refused sign in should not make a viewer
        // type their address again.
        assert_eq!(surface.text_in(Field::Email), "ada@example.test");
    }

    /// Every label these two screens name is one `strings/en.json` really carries. A screen that
    /// started naming a key no server has would draw a blank control, which is what this refuses.
    #[test]
    fn every_label_the_door_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "common.cancel",
            "common.done",
            "door.join",
            "door.sign_in",
            "door.watch",
            "nav.home",
            "settings.account_name",
            "signin.code",
            "signin.code.send",
            "signin.email",
            "signin.forgot",
            "signin.new_password",
            "signin.password",
            "signin.reset_password",
            "signin.step2",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn sign_in_supports_email_code_password_recovery_and_join_journeys() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = Surface::new();
        route(&mut surface, Target::SignIn);

        // Email-code journey requires non-empty email before sending code, then verifies code.
        surface.write(Field::Email, "viewer@example.test");
        let send_asks = surface.press(window, &book["signin.code.send"]);
        assert_eq!(
            send_asks,
            vec![Ask::Act(Action::SendCode {
                email: "viewer@example.test".to_owned(),
            })]
        );
        surface.write(Field::Code, "123-456");
        let verify_asks = surface.press(window, &book["door.sign_in"]);
        assert_eq!(
            verify_asks,
            vec![Ask::Act(Action::SignInCode {
                email: "viewer@example.test".to_owned(),
                code: "123456".to_owned(),
            })]
        );

        // Switch back to Password, then into Join and submit signup request.
        let _ = surface.press(window, &book["signin.password"]);
        let _ = surface.press(window, &book["door.join"]);
        surface.write(Field::Name, "Ada Lovelace");
        surface.write(Field::Password, "secret1234");
        let join_asks = surface.press(window, &book["door.join"]);
        assert_eq!(join_asks.len(), 1);
        assert!(matches!(
            &join_asks[0],
            Ask::Request { path, .. } if path == "/v1/auth/signup"
        ));
        assert_eq!(
            surface.text_in(Field::Password),
            "",
            "signup must clear typed password immediately"
        );
    }
}
