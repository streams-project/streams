//! Account & Settings hierarchy following `09-account-settings-hierarchy-desktop-web.md`.
//!
//! Splits desktop settings cleanly behind a left sidebar (Account / Overview, Playback & Languages,
//! Devices, Security & Account Deletion, plus quick links to Downloads and Help Centre). Kids
//! profiles never see account/security/devices controls, and destructive actions (`DELETE /v1/account`,
//! device removals, sign out everywhere, clear history) require explicit confirmation plus step-up
//! identity confirmation (`/v1/auth/confirm`) whenever the server returns `ErrorCode::StepUpRequired`.

use contract::address;
use contract::core_msg::Action;

use super::cards;
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::{Ask, LocalMove, Surface, sizes};

/// Active section in the desktop settings hierarchy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Overview,
    Playback,
    Devices,
    Security,
}

/// Pending destructive confirmation shown inline before dispatching the mutation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    ClearHistory,
    SignOutEverywhere,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
}

/// Action automatically retried after `/v1/auth/confirm` succeeds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepUpRetry {
    LoadDevices,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
}

/// Effective tab respecting fail-closed Kids and signed-out permissions.
fn effective_tab(surface: &Surface) -> SettingsTab {
    if surface.active_profile_is_adult() {
        surface.settings_tab
    } else {
        SettingsTab::Playback
    }
}

/// How far the page can be scrolled: what drawing it comes to, so no second sum can disagree.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let mut scene = Scene::new(surface.face(), window);
    body(surface, &mut scene) + surface.down + 2.0 * sizes::ROW_GAP
}

/// A row of the grouped card, and the least room its words keep from the card's edge.
const ROW: f64 = 60.0;
const TALL_ROW: f64 = 76.0;
const ROOMY_ROW: f64 = 88.0;
const PAD: f64 = 22.0;
/// How far a row's words stand in from a glyph's own edge.
const GLYPH_ROOM: f64 = 38.0;
/// The picture of a roomy row, and how far its words stand in.
const FACE: f64 = 40.0;
const FACE_ROOM: f64 = 56.0;

/// One place in the list down the side. The open one stands on a quiet plate, in full white.
fn rail_row(scene: &mut Scene, rect: Rect, glyph: Glyph, label: &str, active: bool, ask: Ask) {
    let ink = if active { Ink::Text } else { Ink::Muted };
    scene.add(
        Part::plate(rect, Ink::Text, Corner::Field)
            .opacity(if active { 0.10 } else { 0.01 })
            .touched(Touch::Does(ask))
            .saying(label),
    );
    scene.add(Part::glyph(
        Rect::new(rect.x + 16.0, rect.y + (rect.high - 22.0) / 2.0, 22.0, 22.0),
        ink,
        glyph,
    ));
    scene.add(Part::words(
        Rect::new(rect.x + 54.0, rect.y, rect.wide - 66.0, rect.high),
        ink,
        label,
        16.0,
        if active { 600 } else { 500 },
    ));
}

/// The same places across the top of a window with no room for a list down the side.
fn tab(scene: &mut Scene, rect: Rect, label: &str, active: bool, ask: Ask) {
    scene.add(
        Part::plate(rect, Ink::Text, Corner::Button)
            .opacity(if active { 0.18 } else { 0.01 })
            .touched(Touch::Does(ask))
            .saying(label),
    );
    scene.add(
        Part::words(
            rect,
            if active { Ink::Text } else { Ink::Muted },
            label,
            14.0,
            if active { 600 } else { 400 },
        )
        .middle(),
    );
}

/// What stands at the far end of a row.
pub(super) enum End {
    Nothing,
    /// It goes somewhere.
    Onward,
    /// It is the one chosen.
    Chosen,
    /// It is on, or off.
    Switch(bool),
    /// A fact, which nothing here changes.
    Value(String),
    /// A button of its own, for a row that is not one.
    Button(String, Ask),
}

pub(super) struct Row {
    label: String,
    under: Option<String>,
    glyph: Option<Glyph>,
    /// Who the row is about: their letter, and the picture over it.
    face: Option<(String, String)>,
    /// A row of its page's own few, with more air and larger words.
    roomy: bool,
    ink: Ink,
    end: End,
    says: Option<String>,
    ask: Option<Ask>,
}

impl Row {
    pub(super) fn new(label: String, end: End, ask: Option<Ask>) -> Self {
        Self {
            label,
            under: None,
            glyph: None,
            face: None,
            roomy: false,
            ink: Ink::Text,
            end,
            says: None,
            ask,
        }
    }

    pub(super) fn under(mut self, words: String) -> Self {
        self.under = Some(words).filter(|said| !said.is_empty());
        self
    }

    pub(super) fn glyph(mut self, glyph: Glyph) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub(super) fn face(mut self, letter: String, picture: String) -> Self {
        self.face = Some((letter, picture));
        self
    }

    pub(super) fn roomy(mut self) -> Self {
        self.roomy = true;
        self
    }

    fn high(&self) -> f64 {
        if self.roomy {
            ROOMY_ROW
        } else if self.under.is_some() {
            TALL_ROW
        } else {
            ROW
        }
    }
}

/// The quiet words over a group.
pub(super) fn section(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, words: String) {
    scene.add(Part::words(
        Rect::new(x, *y, wide, 24.0),
        Ink::Muted,
        words,
        15.0,
        600,
    ));
    *y += 36.0;
}

/// Rows that belong together, on one card with a hairline between each two.
pub(super) fn group(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, rows: Vec<Row>) {
    if rows.is_empty() {
        return;
    }
    let high: f64 = rows.iter().map(Row::high).sum();
    cards::list(scene, Rect::new(x, *y, wide, high));
    for (place, row) in rows.into_iter().enumerate() {
        let at = Rect::new(x, *y, wide, row.high());
        *y += at.high;
        let room = match (row.roomy, row.glyph) {
            (true, _) => FACE_ROOM,
            (false, Some(_)) => GLYPH_ROOM,
            (false, None) => 0.0,
        };
        let text_x = at.x + PAD + room;
        if place > 0 {
            let from = if row.roomy { at.x + PAD } else { text_x };
            cards::hairline(scene, from, at.y, at.right() - PAD - from);
        }
        if let Some(ask) = row.ask {
            let says = row.says.unwrap_or_else(|| row.label.clone());
            scene.add(
                Part::plate(
                    Rect::new(at.x + 4.0, at.y + 4.0, at.wide - 8.0, at.high - 8.0),
                    Ink::Raised,
                    Corner::CompactCard,
                )
                .opacity(0.01)
                .touched(Touch::Does(ask))
                .saying(says),
            );
        }
        if let Some(glyph) = row.glyph {
            scene.add(Part::glyph(
                Rect::new(
                    at.x + PAD - if row.roomy { -9.0 } else { 2.0 },
                    at.y + (at.high - 22.0) / 2.0,
                    22.0,
                    22.0,
                ),
                Ink::Text,
                glyph,
            ));
        }
        if let Some((letter, picture)) = row.face {
            let face = Rect::new(at.x + PAD, at.y + (at.high - FACE) / 2.0, FACE, FACE);
            scene.add(Part::plate(face, Ink::Accent, Corner::Face));
            scene.add(Part::words(face, Ink::AccentText, letter, 18.0, 600).middle());
            scene.add(Part::picture(face, Corner::Face, picture));
        }
        let right = at.right() - PAD;
        let taken = match row.end {
            End::Nothing => 0.0,
            End::Onward => {
                scene.add(Part::glyph(
                    Rect::new(right - 15.0, at.y + (at.high - 16.0) / 2.0, 16.0, 16.0),
                    Ink::Muted,
                    Glyph::ChevronRight,
                ));
                28.0
            }
            End::Chosen => {
                scene.add(Part::glyph(
                    Rect::new(right - 18.0, at.y + (at.high - 18.0) / 2.0, 18.0, 18.0),
                    Ink::Text,
                    Glyph::Check,
                ));
                30.0
            }
            End::Switch(on) => {
                let track = Rect::new(right - 44.0, at.y + (at.high - 26.0) / 2.0, 44.0, 26.0);
                scene.add(
                    Part::plate(
                        track,
                        if on { Ink::Accent } else { Ink::Text },
                        Corner::Button,
                    )
                    .opacity(if on { 1.0 } else { 0.22 }),
                );
                let knob = if on {
                    track.right() - 23.0
                } else {
                    track.x + 3.0
                };
                scene.add(Part::plate(
                    Rect::new(knob, track.y + 3.0, 20.0, 20.0),
                    Ink::Text,
                    Corner::Button,
                ));
                60.0
            }
            End::Value(words) => {
                let room = (at.wide * 0.6).max(80.0);
                scene.add(
                    Part::words(
                        Rect::new(right - room, at.y, room, at.high),
                        Ink::Muted,
                        words,
                        16.0,
                        400,
                    )
                    .ending(),
                );
                room + 12.0
            }
            End::Button(words, ask) => {
                let button_w = (words.chars().count() as f64 * 7.6 + 32.0).clamp(88.0, 180.0);
                let button = Rect::new(
                    right - button_w,
                    at.y + (at.high - 34.0) / 2.0,
                    button_w,
                    34.0,
                );
                scene.add(
                    Part::plate(button, Ink::Raised, Corner::Button)
                        .touched(Touch::Does(ask))
                        .saying(words.clone()),
                );
                scene.add(Part::words(button, Ink::Text, words, 13.5, 500).middle());
                button_w + 16.0
            }
        };
        let words_w = (right - taken - text_x).max(40.0);
        let size = if row.roomy { 18.0 } else { 16.5 };
        if let Some(under) = row.under {
            let top = at.y + (at.high - 48.0) / 2.0;
            scene.add(Part::words(
                Rect::new(text_x, top, words_w, 24.0),
                row.ink,
                row.label,
                size,
                500,
            ));
            scene.add(Part::words(
                Rect::new(text_x, top + 25.0, words_w, 20.0),
                Ink::Muted,
                under,
                14.0,
                400,
            ));
        } else {
            scene.add(Part::words(
                Rect::new(text_x, at.y, words_w, at.high),
                row.ink,
                row.label,
                size,
                500,
            ));
        }
    }
    *y += 28.0;
}

/// Something that cannot be taken back: red words on their own, with no box to invite a press.
fn grave_link(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, label: String, ask: Ask) {
    let at = Rect::new(
        x,
        *y,
        (label.chars().count() as f64 * 9.2 + 2.0 * PAD).min(wide),
        44.0,
    );
    scene.add(
        Part::plate(at, Ink::Join, Corner::Button)
            .opacity(0.01)
            .touched(Touch::Does(ask))
            .saying(label.clone()),
    );
    scene.add(Part::words(
        Rect::new(at.x + PAD, at.y, at.wide - PAD, at.high),
        Ink::Join,
        label,
        16.5,
        600,
    ));
    *y += at.high;
}

/// The question before something that cannot be taken back, in the place it was asked from.
fn confirm_card(
    surface: &Surface,
    scene: &mut Scene,
    x: f64,
    wide: f64,
    y: &mut f64,
    prompt_key: &str,
    danger: bool,
) {
    let card = Rect::new(x, *y, wide, 124.0);
    scene.add(Part::plate(card, Ink::Raised, Corner::Card).border(Ink::Text, 0.10, 1.0));
    scene.add(
        Part::words(
            Rect::new(card.x + PAD, card.y + 18.0, card.wide - 2.0 * PAD, 40.0),
            Ink::Text,
            surface.text(prompt_key),
            15.5,
            500,
        )
        .leading(20.0),
    );
    let button_w = ((card.wide - 2.0 * PAD - 10.0) / 2.0).clamp(88.0, 132.0);
    let done = Rect::new(card.x + PAD, card.bottom() - 54.0, button_w, 38.0);
    let (ink, on) = if danger {
        (Ink::Join, Ink::JoinText)
    } else {
        (Ink::Text, Ink::Background)
    };
    scene.add(
        Part::plate(done, ink, Corner::Button)
            .touched(Touch::Does(Ask::Local(LocalMove::ConfirmProceed)))
            .saying(surface.text("common.done")),
    );
    scene.add(Part::words(done, on, surface.text("common.done"), 14.0, 600).middle());
    let cancel = Rect::new(done.right() + 10.0, done.y, button_w, 38.0);
    scene.add(
        Part::plate(cancel, Ink::Text, Corner::Button)
            .opacity(0.10)
            .touched(Touch::Does(Ask::Local(LocalMove::ConfirmCancel)))
            .saying(surface.text("common.cancel")),
    );
    scene.add(Part::words(cancel, Ink::Text, surface.text("common.cancel"), 14.0, 500).middle());
    *y += card.high + 28.0;
}

fn step_up_modal(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, wide, high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.78)
        .touched(Touch::Does(Ask::Local(LocalMove::StepUpCancel)))
        .saying(surface.text("common.cancel")),
    );
    let pill = sizes::pill(wide);
    let (_, head_high) = sizes::row_title(wide);
    let (_, line_high) = sizes::body_type(wide);
    let inset = sizes::hero_inset(wide);
    let err_h = if surface.step_up_error {
        line_high + sizes::GUTTER
    } else {
        0.0
    };
    let card_h =
        head_high + err_h + (line_high + pill) + pill * 2.0 + sizes::GUTTER * 5.0 + inset * 2.0;
    let card = cards::card(scene, card_h);
    scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.12, 1.0));
    let mut at = Rect::new(
        card.x + inset,
        card.y + inset,
        (card.wide - 2.0 * inset).max(0.0),
        0.0,
    );
    at.y += cards::heading(scene, at, &surface.text("settings.confirm_identity")) + sizes::GUTTER;
    if surface.step_up_error {
        let key = if surface.step_up_use_code {
            "error.code"
        } else {
            "error.sign_in"
        };
        at.y += cards::line(scene, at, Ink::Join, &surface.text(key)) + sizes::GUTTER;
    }
    if surface.step_up_use_code {
        at.y += cards::field(surface, scene, at, Field::StepUpCode, "signin.code") + sizes::GUTTER;
    } else {
        at.y += cards::field(surface, scene, at, Field::StepUpPassword, "signin.password")
            + sizes::GUTTER;
    }
    at.y += cards::button(
        scene,
        at,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("common.done"),
        Ask::Local(LocalMove::StepUpSubmit),
    ) + sizes::GUTTER;

    let half = ((at.wide - sizes::GUTTER) / 2.0).max(80.0);
    let alt_label = if surface.step_up_use_code {
        surface.text("signin.password")
    } else {
        surface.text("signin.code.send")
    };
    cards::button(
        scene,
        Rect::new(at.x, at.y, half, pill),
        Ink::Raised,
        Ink::Text,
        &alt_label,
        Ask::Local(LocalMove::StepUpToggleCode),
    );
    cards::button(
        scene,
        Rect::new(at.x + half + sizes::GUTTER, at.y, half, pill),
        Ink::Raised,
        Ink::Text,
        &surface.text("common.cancel"),
        Ask::Local(LocalMove::StepUpCancel),
    );
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let _ = body(surface, scene);
    if surface.active_profile_is_adult() && surface.step_up_open {
        step_up_modal(surface, scene);
    }
}

/// The places a viewer may open here. A child, and a viewer who is not signed in, has one.
fn places(adult: bool) -> Vec<(SettingsTab, Glyph, &'static str)> {
    if adult {
        vec![
            (SettingsTab::Overview, Glyph::Settings, "settings.title"),
            (SettingsTab::Playback, Glyph::Play, "settings.playback"),
            (SettingsTab::Devices, Glyph::Device, "settings.devices"),
            (SettingsTab::Security, Glyph::Person, "settings.account"),
        ]
    } else {
        vec![(SettingsTab::Playback, Glyph::Play, "settings.playback")]
    }
}

/// The list down the side, and the open place beside it. Returns where the lower of the two ends.
fn body(surface: &Surface, scene: &mut Scene) -> f64 {
    let wide = scene.window.wide;
    let total = sizes::content(wide).min(1080.0);
    let left = ((wide - total) / 2.0).max(sizes::margin(wide));
    let top = sizes::BAR_HIGH + 40.0 - surface.down;
    let adult = surface.active_profile_is_adult();
    let open = effective_tab(surface);
    let go = |which| Ask::Local(LocalMove::SettingsTab(which));

    if wide < 840.0 {
        let tabs = places(adult);
        let count = tabs.len() as f64;
        let each = ((total - (count - 1.0) * 6.0) / count).clamp(64.0, 200.0);
        let mut x = left;
        for (which, _, key) in tabs {
            let at = Rect::new(x, top - 12.0, each, 38.0);
            tab(scene, at, &surface.text(key), open == which, go(which));
            x += each + 6.0;
        }
        return place(surface, scene, open, left, total, top + 50.0);
    }

    let rail = 248.0;
    let step = 60.0;
    let mut y = top - 6.0;
    for (which, glyph, key) in places(adult) {
        let at = Rect::new(left, y, rail, 56.0);
        rail_row(
            scene,
            at,
            glyph,
            &surface.text(key),
            open == which,
            go(which),
        );
        y += step;
    }
    y += 8.0;
    cards::hairline(scene, left + 16.0, y, rail - 32.0);
    y += 12.0;
    if surface.signed_in() {
        rail_row(
            scene,
            Rect::new(left, y, rail, 56.0),
            Glyph::Download,
            &surface.text("downloads.title"),
            false,
            Ask::Local(LocalMove::OpenDownloads),
        );
        y += step;
    }
    rail_row(
        scene,
        Rect::new(left, y, rail, 56.0),
        Glyph::Help,
        &surface.text("menu.help"),
        false,
        Ask::Go(address::HELP.to_owned()),
    );
    y += 56.0;
    let x = left + rail + 48.0;
    place(surface, scene, open, x, total - rail - 48.0, top).max(y)
}

/// One open place: its name, and its groups.
fn place(
    surface: &Surface,
    scene: &mut Scene,
    open: SettingsTab,
    x: f64,
    wide: f64,
    mut y: f64,
) -> f64 {
    let adult = surface.active_profile_is_adult();
    let heading = match open {
        SettingsTab::Playback if adult => "settings.playback",
        SettingsTab::Overview | SettingsTab::Playback => "settings.title",
        SettingsTab::Devices => "settings.devices",
        SettingsTab::Security => "settings.account",
    };
    scene.add(
        Part::words(
            Rect::new(x, y, wide, 48.0),
            Ink::Text,
            surface.text(heading),
            if scene.window.wide < 840.0 {
                28.0
            } else {
                40.0
            },
            700,
        )
        .displayed(),
    );
    y += 74.0;
    match open {
        SettingsTab::Overview => overview(surface, scene, x, wide, &mut y),
        SettingsTab::Playback => playback(surface, scene, x, wide, &mut y),
        SettingsTab::Devices => devices(surface, scene, x, wide, &mut y),
        SettingsTab::Security => security(surface, scene, x, wide, &mut y),
    }
    y
}

fn overview(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let text = |key: &str| surface.text(key);
    let email = surface
        .session
        .as_ref()
        .and_then(|session| session.email.clone())
        .unwrap_or_default();
    section(scene, x, wide, y, text("settings.account"));
    let mut rows = Vec::new();
    if !email.is_empty() {
        let row = Row::new(text("settings.account_email"), End::Value(email), None);
        rows.push(row.glyph(Glyph::Person));
    }
    let switch = Some(Ask::Go(address::PROFILES.to_owned()));
    rows.push(Row::new(text("menu.switch"), End::Onward, switch).glyph(Glyph::Refresh));
    group(scene, x, wide, y, rows);

    if let Some(words) = surface.words_or("settings.quick_links", "Quick Links") {
        section(scene, x, wide, y, words);
    }
    let to = |which| Some(Ask::Local(LocalMove::SettingsTab(which)));
    group(
        scene,
        x,
        wide,
        y,
        vec![
            Row::new(
                text("settings.playback"),
                End::Onward,
                to(SettingsTab::Playback),
            )
            .glyph(Glyph::Play)
            .under(text("settings.languages")),
            Row::new(
                text("settings.devices"),
                End::Onward,
                to(SettingsTab::Devices),
            )
            .glyph(Glyph::Device)
            .under(text("settings.pair_tv")),
            Row::new(
                text("downloads.title"),
                End::Onward,
                Some(Ask::Local(LocalMove::OpenDownloads)),
            )
            .glyph(Glyph::Download),
            Row::new(
                text("menu.help"),
                End::Onward,
                Some(Ask::Go(address::HELP.to_owned())),
            )
            .glyph(Glyph::Help)
            .under(text("help.centre.hint")),
        ],
    );
    *y -= 12.0;
    grave_link(
        scene,
        x,
        wide,
        y,
        text("settings.delete_account"),
        Ask::Local(LocalMove::SettingsTab(SettingsTab::Security)),
    );
}

fn playback(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    section(scene, x, wide, y, surface.text("settings.languages"));
    let spoken = [
        ("en", "English"),
        ("ar", "العربية"),
        ("es", "Español"),
        ("fr", "Français"),
    ];
    let rows = spoken
        .into_iter()
        .map(|(code, name)| {
            let end = if surface.lang() == code {
                End::Chosen
            } else {
                End::Nothing
            };
            let ask = Ask::Local(LocalMove::Speak(code.to_owned()));
            Row::new(name.to_owned(), end, Some(ask))
        })
        .collect();
    group(scene, x, wide, y, rows);

    section(scene, x, wide, y, surface.text("settings.playback"));
    let switch = |key: &str, on: bool, ask: LocalMove| {
        let label = surface.text(key);
        let state = surface.text(if on { "settings.on" } else { "settings.off" });
        let mut row = Row::new(label, End::Switch(on), Some(Ask::Local(ask)));
        // A switch is a colour and a side. A reader is told which.
        row.says = Some(format!("{}: {state}", row.label));
        row
    };
    group(
        scene,
        x,
        wide,
        y,
        vec![
            switch(
                "settings.autoplay_next",
                surface.autoplay_next,
                LocalMove::ToggleAutoplayNext,
            ),
            switch(
                "settings.autoplay_previews",
                surface.autoplay_previews,
                LocalMove::ToggleAutoplayPreviews,
            ),
        ],
    );

    let mut rows = Vec::new();
    if surface.signed_in() {
        rows.push(
            Row::new(
                surface.text("settings.clear_history"),
                End::Onward,
                Some(Ask::Local(LocalMove::AskConfirm(
                    ConfirmAction::ClearHistory,
                ))),
            )
            .glyph(Glyph::Trash),
        );
    }
    if !surface.active_profile_is_adult() {
        rows.push(
            Row::new(
                surface.text("menu.help"),
                End::Onward,
                Some(Ask::Go(address::HELP.to_owned())),
            )
            .glyph(Glyph::Help),
        );
    }
    group(scene, x, wide, y, rows);
    if surface.confirm_action == Some(ConfirmAction::ClearHistory) {
        *y -= 14.0;
        confirm_card(
            surface,
            scene,
            x,
            wide,
            y,
            "settings.clear_history.ask",
            false,
        );
    }
}

fn devices(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    group(
        scene,
        x,
        wide,
        y,
        vec![
            Row::new(
                surface.text("settings.pair_tv"),
                End::Onward,
                Some(Ask::Go(address::ACTIVATE.to_owned())),
            )
            .glyph(Glyph::Plus),
        ],
    );
    if surface.devices.is_empty() && !surface.devices_loaded {
        scene.add(Part::words(
            Rect::new(x, *y, wide, 24.0),
            Ink::Muted,
            surface.text("say.loading"),
            14.5,
            400,
        ));
        *y += 34.0;
    }
    let rows = surface
        .devices
        .iter()
        .map(|device| {
            let end = if device.current {
                End::Chosen
            } else {
                End::Button(
                    surface.text("settings.device_remove"),
                    Ask::Local(LocalMove::AskConfirm(ConfirmAction::RemoveDevice(
                        device.id.clone(),
                    ))),
                )
            };
            Row::new(device.name.clone(), end, None).glyph(Glyph::Device)
        })
        .collect();
    group(scene, x, wide, y, rows);
    match &surface.confirm_action {
        Some(ConfirmAction::RemoveDevice(_)) => {
            confirm_card(
                surface,
                scene,
                x,
                wide,
                y,
                "settings.device_remove.ask",
                true,
            );
        }
        Some(ConfirmAction::RemoveOtherDevices) => confirm_card(
            surface,
            scene,
            x,
            wide,
            y,
            "settings.devices_sign_out_others.ask",
            true,
        ),
        _ if surface.devices.iter().any(|device| !device.current) => {
            *y -= 12.0;
            grave_link(
                scene,
                x,
                wide,
                y,
                surface.text("settings.devices_sign_out_others"),
                Ask::Local(LocalMove::AskConfirm(ConfirmAction::RemoveOtherDevices)),
            );
        }
        _ => {}
    }
}

fn security(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let mut rows = Vec::new();
    if let Some(email) = surface
        .session
        .as_ref()
        .and_then(|session| session.email.clone())
    {
        let row = Row::new(
            surface.text("settings.account_email"),
            End::Value(email),
            None,
        );
        rows.push(row.glyph(Glyph::Person));
    }
    rows.push(
        Row::new(
            surface.text("help.app_version"),
            End::Value(env!("CARGO_PKG_VERSION").to_owned()),
            None,
        )
        .glyph(Glyph::Info),
    );
    group(scene, x, wide, y, rows);

    group(
        scene,
        x,
        wide,
        y,
        vec![
            Row::new(
                surface.text("menu.sign_out"),
                End::Onward,
                Some(Ask::Act(Action::SignOut { everywhere: false })),
            )
            .glyph(Glyph::Back),
            Row::new(
                surface.text("settings.sign_out_everywhere"),
                End::Onward,
                Some(Ask::Local(LocalMove::AskConfirm(
                    ConfirmAction::SignOutEverywhere,
                ))),
            )
            .glyph(Glyph::Device),
        ],
    );
    if surface.confirm_action == Some(ConfirmAction::SignOutEverywhere) {
        *y -= 14.0;
        confirm_card(
            surface,
            scene,
            x,
            wide,
            y,
            "settings.sign_out_everywhere.ask",
            true,
        );
    }
    // `DELETE /v1/account`, asked about here and then behind the step-up the server wants.
    if surface.confirm_action == Some(ConfirmAction::DeleteAccount) {
        confirm_card(
            surface,
            scene,
            x,
            wide,
            y,
            "settings.delete_account.ask",
            true,
        );
    } else {
        *y -= 12.0;
        grave_link(
            scene,
            x,
            wide,
            y,
            surface.text("settings.delete_account"),
            Ask::Local(LocalMove::AskConfirm(ConfirmAction::DeleteAccount)),
        );
    }
}

#[cfg(test)]
mod tests {
    use contract::account::ProfileList;
    use contract::core_msg::{
        Action, HttpMethod, RouteTarget, SessionState, SessionView, Target, View,
    };
    use contract::error::ErrorBody;
    use contract::screen::ScreenName;

    use super::super::reading::{english, on_the_wire};
    use super::super::scene::Field;
    use super::super::tests::a_profile;
    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn};

    fn settings_surface(kids: bool) -> Surface {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Settings),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some(if kids { "p-Bo" } else { "p-Ada" }.to_owned()),
                scope: Some(if kids { "u-1/p-Bo" } else { "u-1/p-Ada" }.to_owned()),
                ended: None,
            }),
            profiles: Some(ProfileList {
                profiles: vec![a_profile("Ada", false, false), a_profile("Bo", true, false)],
            }),
            ..View::default()
        });
        let _ = surface.apply(&turn);
        surface
    }

    #[test]
    fn account_deletion_handles_confirmation_step_up_and_final_sign_out() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = settings_surface(false);

        // Open Security tab from sidebar, click Delete account, confirm.
        let _ = surface.press(window, &book["settings.account"]);
        assert!(surface.draw(window).says(&book["settings.delete_account"]));
        let _ = surface.press(window, &book["settings.delete_account"]);
        assert!(
            surface
                .draw(window)
                .says(&book["settings.delete_account.ask"])
        );

        let del_asks = surface.press(window, &book["common.done"]);
        assert_eq!(del_asks.len(), 1);
        assert!(matches!(
            &del_asks[0],
            Ask::Request {
                method: HttpMethod::Delete,
                path,
                ..
            } if path == "/v1/account"
        ));

        // Server demands step-up (403 StepUpRequired).
        let mut step_up_reply = Turn::default();
        step_up_reply.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 403,
            elapsed_ms: 5,
            body: on_the_wire::<ErrorBody>(
                r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"test"}"#,
            ),
        });
        let _ = surface.apply(&step_up_reply);
        let scene = surface.draw(window);
        assert!(scene.says(&book["settings.confirm_identity"]));

        // Secret password is never rendered into the scene.
        let pw = "correct-horse-battery";
        surface.write(Field::StepUpPassword, pw);
        let masked = surface.draw(window);
        assert!(!masked.says(pw));
        assert!(masked.says(&"\u{2022}".repeat(pw.chars().count())));

        // Submitting step-up calls POST /v1/auth/confirm and clears password immediately.
        let confirm_asks = surface.press(window, &book["common.done"]);
        assert!(matches!(
            confirm_asks.first(),
            Some(Ask::Request {
                method: HttpMethod::Post,
                path,
                ..
            }) if path == "/v1/auth/confirm"
        ));
        assert_eq!(surface.text_in(Field::StepUpPassword), "");

        // Confirmation succeeds -> automatically retries DELETE /v1/account.
        let mut confirm_ok = Turn::default();
        confirm_ok.replies.push(Reply {
            request: "surface.stepup.confirm".to_owned(),
            status: 200,
            elapsed_ms: 5,
            body: Vec::new(),
        });
        let retry_asks = surface.apply(&confirm_ok);
        assert!(
            retry_asks.iter().any(|a| matches!(
                a,
                Ask::Request {
                    method: HttpMethod::Delete,
                    path,
                    ..
                } if path == "/v1/account"
            )),
            "after step-up 200, DELETE /v1/account must retry automatically: {retry_asks:?}"
        );

        // Final DELETE /v1/account 200 -> signs out everywhere.
        let mut deleted = Turn::default();
        deleted.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 200,
            elapsed_ms: 5,
            body: Vec::new(),
        });
        let final_asks = surface.apply(&deleted);
        assert_eq!(
            final_asks,
            vec![Ask::Act(Action::SignOut { everywhere: true })]
        );
    }

    #[test]
    fn cold_start_without_profiles_and_gate_switch_stay_fail_closed() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        // Cold start: signed in with a profile id, but /v1/profiles has not arrived yet.
        let mut cold = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Settings),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-Bo".to_owned()),
                scope: Some("u-1/p-Bo".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = cold.apply(&turn);
        let scene = cold.draw(window);
        assert!(!scene.says(&book["settings.delete_account"]));
        assert!(!scene.says(&book["settings.devices"]));

        // Adult opens step-up modal, then idle gate switches to Kids: modal and secrets clear.
        let mut adult = settings_surface(false);
        let _ = adult.press(window, &book["settings.account"]);
        let _ = adult.press(window, &book["settings.delete_account"]);
        let _ = adult.press(window, &book["common.done"]);
        let mut step_up = Turn::default();
        step_up.replies.push(Reply {
            request: "surface.account.delete".to_owned(),
            status: 403,
            elapsed_ms: 5,
            body: on_the_wire::<ErrorBody>(
                r#"{"code":"step_up_required","label":"settings.confirm_identity","build":"test"}"#,
            ),
        });
        let _ = adult.apply(&step_up);
        adult.write(Field::StepUpPassword, "top-secret");
        let mut gate_turn = Turn::default();
        gate_turn.views.push(View {
            gate: Some(contract::core_msg::GateView { ask: true }),
            ..View::default()
        });
        let _ = adult.apply(&gate_turn);
        assert_eq!(adult.text_in(Field::StepUpPassword), "");
        let mut kids_turn = Turn::default();
        kids_turn.views.push(View {
            gate: Some(contract::core_msg::GateView { ask: false }),
            session: Some(SessionView {
                state: SessionState::SignedIn,
                user_id: Some("u-1".to_owned()),
                email: Some("ada@example.test".to_owned()),
                expires_at_ms: None,
                profile: Some("p-Bo".to_owned()),
                scope: Some("u-1/p-Bo".to_owned()),
                ended: None,
            }),
            ..View::default()
        });
        let _ = adult.apply(&kids_turn);
        let after = adult.draw(window);
        assert!(!after.says(&book["settings.confirm_identity"]));
        assert!(!after.says(&book["settings.delete_account"]));
    }

    #[test]
    fn kids_profile_never_sees_account_devices_or_delete_account() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let surface = settings_surface(true);
        let scene = surface.draw(window);
        assert!(scene.says(&book["settings.title"]));
        assert!(!scene.says(&book["settings.delete_account"]));
        assert!(!scene.says(&book["settings.devices"]));
        assert!(!scene.says(&book["settings.pair_tv"]));
        assert!(!scene.says(&book["settings.sign_out_everywhere"]));
        assert!(scene.outside().is_empty());
    }

    #[test]
    fn every_label_settings_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "common.cancel",
            "common.done",
            "downloads.title",
            "error.code",
            "error.sign_in",
            "help.app_version",
            "help.centre.hint",
            "menu.help",
            "menu.sign_out",
            "menu.switch",
            "nav.home",
            "say.loading",
            "settings.account",
            "settings.title",
            "settings.account_email",
            "settings.autoplay_next",
            "settings.autoplay_previews",
            "settings.clear_history",
            "settings.clear_history.ask",
            "settings.confirm_identity",
            "settings.delete_account",
            "settings.delete_account.ask",
            "settings.device_remove",
            "settings.device_remove.ask",
            "settings.devices",
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            "settings.languages",
            "settings.off",
            "settings.on",
            "settings.pair_tv",
            "settings.playback",
            "settings.sign_out_everywhere",
            "settings.sign_out_everywhere.ask",
            "settings.title",
            "signin.code",
            "signin.code.send",
            "signin.password",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }

    /// Settings has its own list of places, so the bar over it does not offer a second.
    #[test]
    fn settings_has_one_set_of_places_to_go() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = settings_surface(false);
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "nav".to_owned(),
            body: on_the_wire::<contract::screen::Nav>(
                r#"{"ttl_s":60,"items":[{"id":"films","label":"Films","screen":"films"}]}"#,
            )
            .into(),
            stale: false,
        });
        let _ = surface.apply(&turn);
        let scene = surface.draw(window);
        assert!(!scene.says("Films"));
        assert!(!scene.says(&book["nav.search"]));
        // The bar's own way back is the only one.
        let back = scene.parts.iter().filter(|p| p.says == book["common.back"]);
        assert_eq!(back.count(), 1);
        // The lockup is still the way home, and there is one of it.
        let home = scene.parts.iter().filter(|p| p.says == book["nav.home"]);
        assert_eq!(home.count(), 1);
        assert!(scene.outside().is_empty());
        let _ = surface.open_downloads();
        assert!(
            surface.draw(window).says("Films"),
            "other pages keep the menu"
        );
    }

    /// A switch says which way it is, and a press turns it.
    #[test]
    fn a_switch_says_whether_it_is_on() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let mut surface = settings_surface(false);
        let _ = surface.press(window, &book["settings.playback"]);
        let on = format!(
            "{}: {}",
            book["settings.autoplay_next"], book["settings.on"]
        );
        let off = format!(
            "{}: {}",
            book["settings.autoplay_next"], book["settings.off"]
        );
        assert!(surface.draw(window).says(&on));
        assert_eq!(surface.press(window, &on).len(), 1);
        let scene = surface.draw(window);
        assert!(scene.says(&off) && !scene.says(&on));
    }
}
