//! The screens that come before a film: the door, who is watching, and rows.
//!
//! This family drew nothing until today. `DECISIONS.md` decision 2 said the pointer screens were
//! `apps/web`'s and this crate would add none; the owner has since decided the desktop is its own
//! app and not a web page in a frame, so the screens are here. What that decision does **not**
//! settle is which toolkit paints them, and a toolkit is architecture: it is a dependency the size
//! of the rest of this repository put together and it is hard to reverse. So nothing here paints.
//! These screens lay out into [`scene::Scene`] - rectangles, corners, colours by their brand role,
//! words, pictures and the caret - and a painter of forty lines turns a scene into whatever window
//! the owner picks. The surface is then the same surface under every answer to that question.
//!
//! Three things make that honest rather than a dodge:
//!
//! * Every measurement is the reference's. [`sizes`] reads `reference/netflix-on-the-web.md` in
//!   its own tests, at all 28 widths from 160 to 1920.
//! * Every word is `strings/`. This file holds the English file as its first words while waiting
//!   for a server to answer, and replaces all of them the moment `/v1/strings/{lang}` answers. No
//!   English is written into this crate.
//! * Every colour, corner and face is a **role**, resolved by the painter against `brand.json`.
//!   Nothing here is a hex colour or a radius, so there is no copy of the brand to drift.
//!
//! The ring holds: a screen reads a [`Turn`] and hands back [`Ask`]s. It reaches no port, no
//! adapter and no address of its own.

mod browse;
mod door;
mod gate;
pub mod scene;
pub mod sizes;
mod watch;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use contract::Body;
use contract::TitleKey;
use contract::account::{DeviceDecision, Profile, RecoveryFinish, RecoveryStart, SignUp};
use contract::core_msg::{
    Action, HttpMethod, PlayView, RouteTarget, SessionState, SessionView, Target, View,
};
use contract::driver::{DriverEvent, Track};
use contract::error::{ErrorBody, Notice};
use contract::hello::{Hello, Strings, TextDirection};
use contract::play::{Cue, SubtitleBody, TimeWindow, WindowKind};
use contract::screen::{Nav, NavItem, Screen, ScreenName, TitleDetail};

use crate::host::{Turn, WIRE};
pub use scene::{Corner, Ink, Letters, Mark, Part, Rect, Touch};
use scene::{Field, Scene};
pub use sizes::Window;

/// The words a screen has before any server has answered.
///
/// While waiting for the server's strings, the English file travels in the binary. It is the same
/// file `check_strings.py` holds every other language to, read at build time and never copied:
/// `server-pages/src/words.rs` does exactly this for the same reason. Every one of them is replaced
/// by `/v1/strings/{lang}` as soon as a server answers.
const FIRST_WORDS: &str = include_str!("../../../../strings/en.json");

/// The id this surface gives its own request for the words. A reply carries the id of the event
/// that asked, so the surface names its own and matches the answer by it.
const WORDS: &str = "surface.words";
const SUBTITLE_PREFIX: &str = "surface.subtitle:";
const DETAIL_PREFIX: &str = "surface.detail:";
const SEARCH_ID: &str = "surface.search";
const SIGNUP_ID: &str = "surface.signup";
const RECOVERY_START_ID: &str = "surface.recovery.start";
const RECOVERY_FINISH_ID: &str = "surface.recovery.finish";
const DEVICE_APPROVE_ID: &str = "surface.device.approve";
const DEVICE_DENY_ID: &str = "surface.device.deny";

/// The label a trouble falls back to when the one a refusal named has no words on this server.
const FAILED: &str = "problem-failed";

/// Sub-mode within `Face::SignIn` so viewers can sign in with password, request/verify an email
/// sign-in code, recover a forgotten password, or create an account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignInMode {
    #[default]
    Password,
    EmailCode,
    RecoveryEmail,
    RecoveryFinish,
    Join,
}

/// Internal state transition handled directly inside `Surface::does` without leaving the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalMove {
    SignInMode(SignInMode),
    Speak(String),
    ToggleAutoplayNext,
}

/// Which screen is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// The way in, before a name is given.
    Door,
    /// Sign in.
    SignIn,
    /// Who is watching.
    Gate,
    /// A page of rows.
    Browse,
    /// The picture, and the controls over it.
    Watch,
    /// Approve or refuse a device showing a code.
    Activate,
    /// The address matched nothing.
    NotFound,
    /// This build is too old for the server.
    Upgrade,
    /// The core has not said yet.
    Waiting,
}

/// What a screen asks the shell for. Nothing here performs anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Hand the core this action, as an event.
    Act(Action),
    /// Open this address, as an event the core routes.
    Go(String),
    /// Send this prepared GET request and hand the answer back under this id.
    Read { id: String, path: String },
    /// Send a prepared request of any HTTP method with an optional wire body and hand the answer
    /// back under this id.
    Request {
        id: String,
        method: HttpMethod,
        path: String,
        body: Option<Body>,
    },
    /// Move a row on by one page of tiles, or back by one. Nothing leaves this surface for it:
    /// where a row is is this surface's own, as the scroll of the page is, and a shell never sees
    /// one of these.
    Page { section: String, on: bool },
    /// Update internal surface state (sign-in mode, UI language request). Consumed inside `does`.
    Local(LocalMove),
}

/// Everything the core and the server have told these screens, and where the viewer is in them.
pub struct Surface {
    words: BTreeMap<String, String>,
    lang: String,
    rtl: bool,
    digits: String,
    hello: Option<Hello>,
    session: Option<SessionView>,
    route: Option<RouteTarget>,
    gate: bool,
    profiles: Vec<Profile>,
    nav: Vec<NavItem>,
    screen: Option<Screen>,
    detail: Option<TitleDetail>,
    loaded_detail: Option<TitleKey>,
    notice: Option<Notice>,
    play: Option<PlayView>,
    position_ms: u64,
    duration_ms: u64,
    audio_tracks: Vec<Track>,
    text_tracks: Vec<Track>,
    loaded_subtitle: Option<String>,
    sidecar_cues: Vec<Cue>,
    failed_subtitles: BTreeSet<String>,
    sign_in_mode: SignInMode,
    pending_auth: Option<(String, String)>,
    device_done: Option<&'static str>,
    autoplay_next: bool,
    /// What is typed in each field. A secret field's text is here and never in a scene.
    typed: BTreeMap<Field, String>,
    caret: Option<Field>,
    focus: Option<usize>,
    last_window: Cell<Window>,
    /// The profile whose PIN is being asked for.
    locked: Option<String>,
    /// How far the page of rows is scrolled, in pixels.
    down: f64,
    /// How many pages each row has been moved along, by its section id.
    paged: BTreeMap<String, u32>,
}

impl Default for Surface {
    fn default() -> Self {
        Self::new()
    }
}

impl Surface {
    /// A surface with the initial words from `strings/en.json`, waiting until the core's `View`
    /// routes to a screen.
    #[must_use]
    pub fn new() -> Self {
        let words: BTreeMap<String, String> = serde_json::from_str(FIRST_WORDS).unwrap_or_default();
        let rtl = words.get("language.dir").is_some_and(|d| d == "rtl");
        let digits = words
            .get("language.digits")
            .cloned()
            .unwrap_or_else(|| "latn".to_owned());
        Self {
            words,
            lang: String::from("en"),
            rtl,
            digits,
            hello: None,
            session: None,
            route: None,
            gate: false,
            profiles: Vec::new(),
            nav: Vec::new(),
            screen: None,
            detail: None,
            loaded_detail: None,
            notice: None,
            play: None,
            position_ms: 0,
            duration_ms: 0,
            audio_tracks: Vec::new(),
            text_tracks: Vec::new(),
            loaded_subtitle: None,
            sidecar_cues: Vec::new(),
            failed_subtitles: BTreeSet::new(),
            sign_in_mode: SignInMode::Password,
            pending_auth: None,
            device_done: None,
            autoplay_next: true,
            typed: BTreeMap::new(),
            caret: None,
            focus: None,
            last_window: Cell::new(Window::new(1280.0, 800.0)),
            locked: None,
            down: 0.0,
            paged: BTreeMap::new(),
        }
    }

    /// True when the active interface language flows right-to-left (`ar`, `fa`, `he`).
    #[must_use]
    pub const fn is_rtl(&self) -> bool {
        self.rtl
    }

    /// Active interface language tag (`"en"`, `"ar"`, etc.).
    #[must_use]
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// Which screen is up.
    #[must_use]
    pub fn face(&self) -> Face {
        if self.gate && !self.profiles.is_empty() {
            return Face::Gate;
        }
        match self.route.as_ref().map(|route| route.target) {
            Some(Target::Start) => Face::Door,
            Some(Target::SignIn) => Face::SignIn,
            Some(Target::Profiles) => Face::Gate,
            Some(Target::Home | Target::KidsHome | Target::Screen | Target::Title) => Face::Browse,
            Some(Target::Watch) => Face::Watch,
            Some(Target::Activate) => Face::Activate,
            Some(Target::NotFound) => Face::NotFound,
            Some(Target::Upgrade) => Face::Upgrade,
            None if self.play.is_some() => Face::Watch,
            _ => Face::Waiting,
        }
    }

    /// Record the player's current position in milliseconds so `TimeWindow` skip marks and
    /// overlays can be compared against player time.
    pub fn at(&mut self, position_ms: u64) {
        self.position_ms = position_ms;
    }

    /// Update both playback position and known duration in milliseconds.
    pub fn clock(&mut self, position_ms: u64, duration_ms: u64) {
        self.position_ms = position_ms;
        self.duration_ms = duration_ms;
    }

    /// Update the available audio and subtitle tracks reported by the driver.
    pub fn tracks(&mut self, audio: Vec<Track>, text: Vec<Track>) {
        self.audio_tracks = audio;
        self.text_tracks = text;
    }

    /// Handle a named keyboard key (`Tab`, `Shift+Tab`, `Escape`, `Enter`, ` `, `k`, `ArrowLeft`, `ArrowRight`).
    pub fn key(&mut self, key: &str) -> Vec<Ask> {
        if key == "Tab" || key == "Shift+Tab" {
            self.step_focus(key == "Tab");
            return Vec::new();
        }
        if key == "Escape"
            && self
                .route
                .as_ref()
                .is_some_and(|r| r.target == Target::Title)
        {
            return vec![Ask::Go(contract::address::HOME.to_owned())];
        }
        if (key == "Enter" || (key == " " && self.caret.is_none() && self.face() != Face::Watch))
            && let Some(idx) = self.focus
        {
            let scene = self.draw(self.last_window.get());
            if let Some(part) = scene.parts.get(idx)
                && let Some(touch) = part.touch.clone()
            {
                return match touch {
                    Touch::Field(field) => {
                        self.caret = Some(field);
                        if key == "Enter" {
                            self.submit()
                        } else {
                            Vec::new()
                        }
                    }
                    Touch::Does(ask) => self.does(ask),
                };
            }
        }
        match (self.face(), key) {
            (Face::Watch, "Escape") => vec![Ask::Act(Action::Stop)],
            (Face::Watch, " " | "k") => {
                let playing = self
                    .play
                    .as_ref()
                    .is_some_and(|p| p.state == contract::core_msg::PlayState::Playing);
                vec![Ask::Act(if playing {
                    Action::Pause
                } else {
                    Action::Unpause
                })]
            }
            (Face::Watch, "ArrowLeft") => vec![Ask::Act(Action::Seek {
                to_ms: self.position_ms.saturating_sub(10_000),
            })],
            (Face::Watch, "ArrowRight") => {
                let next = self.position_ms.saturating_add(10_000);
                let to_ms = if self.duration_ms > 0 {
                    next.min(self.duration_ms)
                } else {
                    next
                };
                vec![Ask::Act(Action::Seek { to_ms })]
            }
            (Face::SignIn | Face::Gate | Face::Browse | Face::Activate, "Enter") => self.submit(),
            (Face::Gate, "Escape") if self.locked.is_some() => {
                self.locked = None;
                self.caret = None;
                self.forget_secrets();
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn step_focus(&mut self, forward: bool) {
        let scene = self.draw(self.last_window.get());
        let interactive: Vec<(usize, Touch)> = scene
            .parts
            .iter()
            .enumerate()
            .filter_map(|(idx, part)| part.touch.clone().map(|t| (idx, t)))
            .collect();
        if interactive.is_empty() {
            self.focus = None;
            return;
        }
        let next_pos = match self
            .focus
            .and_then(|cur| interactive.iter().position(|(idx, _)| *idx == cur))
        {
            None if forward => 0,
            None => interactive.len() - 1,
            Some(pos) if forward => (pos + 1) % interactive.len(),
            Some(pos) => (pos + interactive.len() - 1) % interactive.len(),
        };
        let (part_idx, touch) = &interactive[next_pos];
        self.focus = Some(*part_idx);
        if let Touch::Field(field) = touch {
            self.caret = Some(*field);
        } else {
            self.caret = None;
        }
    }

    /// The player's last reported position in milliseconds.
    #[must_use]
    pub fn position_ms(&self) -> u64 {
        self.position_ms
    }

    /// The active `TimeWindow` of one of `kinds` covering `position_ms`.
    #[must_use]
    pub fn window_now(&self, kinds: &[WindowKind]) -> Option<&TimeWindow> {
        let play = self.play.as_ref()?;
        watch::window_now(&play.windows, self.position_ms, kinds)
    }

    /// Ask for the interface's words in this language. The shell knows which language the machine
    /// is in; this surface does not, and does not guess.
    #[must_use]
    pub fn speak(lang: &str) -> Ask {
        Ask::Read {
            id: WORDS.to_owned(),
            path: format!("/v1/strings/{lang}"),
        }
    }

    /// Take one turn of the core.
    ///
    /// Views are merged in order and a part that is absent did not change, which is the contract's
    /// own rule. Page bodies carry no path - `ScreenBody` holds the id of the request and the body
    /// and nothing else - so each is read as the two shapes this screen draws, a built page and a
    /// menu, and dropped when it is neither. The shapes do not overlap: a page has `name` and
    /// `sections`, a menu has `items`, and neither is optional in the contract.
    pub fn apply(&mut self, turn: &Turn) -> Vec<Ask> {
        let mut out_asks = Vec::new();
        for event in &turn.driver_events {
            match event {
                DriverEvent::Position {
                    time_ms,
                    duration_ms,
                    ..
                } => {
                    self.position_ms = *time_ms;
                    if let Some(dur) = duration_ms {
                        self.duration_ms = *dur;
                    }
                }
                DriverEvent::Tracks { audio, text } => {
                    self.tracks(audio.clone(), text.clone());
                }
                _ => {}
            }
        }
        for view in &turn.views {
            self.view(view);
        }
        for page in &turn.pages {
            if let Some(screen) = WIRE.read::<Screen>(page.body.as_bytes()) {
                self.screen = Some(screen);
                self.down = 0.0;
                self.paged.clear();
            } else if let Some(nav) = WIRE.read::<Nav>(page.body.as_bytes()) {
                self.nav = nav.items;
            }
        }
        for reply in &turn.replies {
            if reply.request == WORDS
                && (200..300).contains(&reply.status)
                && let Some(strings) = WIRE.read::<Strings>(&reply.body)
            {
                self.lang = strings.lang;
                self.rtl = strings.dir == TextDirection::Rtl
                    || strings
                        .texts
                        .get("language.dir")
                        .is_some_and(|d| d == "rtl");
                self.digits = strings
                    .texts
                    .get("language.digits")
                    .cloned()
                    .unwrap_or_else(|| "latn".to_owned());
                self.words = strings.texts;
            } else if let Some(file_id) = reply.request.strip_prefix(SUBTITLE_PREFIX) {
                if self.loaded_subtitle.as_deref() == Some(file_id) {
                    if (200..300).contains(&reply.status)
                        && let Some(body) = WIRE.read::<SubtitleBody>(&reply.body)
                    {
                        self.sidecar_cues = body.cues;
                    } else {
                        self.sidecar_cues.clear();
                        if reply.status == 422 {
                            self.failed_subtitles.insert(file_id.to_owned());
                            let has_untried = self
                                .play
                                .as_ref()
                                .and_then(|p| p.subtitles.as_ref())
                                .and_then(|s| {
                                    s.languages
                                        .iter()
                                        .find(|l| l.files.iter().any(|f| f.id == file_id))
                                })
                                .is_some_and(|lang| {
                                    lang.files.len() > 1
                                        && lang
                                            .files
                                            .iter()
                                            .any(|f| !self.failed_subtitles.contains(&f.id))
                                });
                            if has_untried {
                                out_asks.push(Ask::Act(Action::NextSubtitleFile));
                            }
                        }
                    }
                }
            } else if reply.request.starts_with(DETAIL_PREFIX) {
                if (200..300).contains(&reply.status)
                    && let Some(detail) = WIRE.read::<TitleDetail>(&reply.body)
                {
                    self.detail = Some(detail);
                }
            } else if reply.request == SEARCH_ID {
                if (200..300).contains(&reply.status)
                    && let Some(screen) = WIRE.read::<Screen>(&reply.body)
                {
                    self.screen = Some(screen);
                }
            } else if reply.request == SIGNUP_ID {
                if (200..300).contains(&reply.status) {
                    if let Some((email, password)) = self.pending_auth.take() {
                        self.sign_in_mode = SignInMode::Password;
                        out_asks.push(Ask::Act(Action::SignIn { email, password }));
                    }
                } else {
                    self.pending_auth = None;
                    self.notice = Some(refusal_notice(reply.status, &reply.body, "error.sign_up"));
                }
            } else if reply.request == RECOVERY_START_ID {
                if (200..300).contains(&reply.status) {
                    self.sign_in_mode = SignInMode::RecoveryFinish;
                } else {
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if reply.request == RECOVERY_FINISH_ID {
                if (200..300).contains(&reply.status) {
                    if let Some((email, password)) = self.pending_auth.take() {
                        self.sign_in_mode = SignInMode::Password;
                        out_asks.push(Ask::Act(Action::SignIn { email, password }));
                    }
                } else {
                    self.pending_auth = None;
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if reply.request == DEVICE_APPROVE_ID || reply.request == DEVICE_DENY_ID {
                if (200..300).contains(&reply.status) {
                    self.device_done = Some(if reply.request == DEVICE_APPROVE_ID {
                        "common.done"
                    } else {
                        "common.cancel"
                    });
                } else if reply.status != 401 {
                    self.notice = Some(refusal_notice(reply.status, &reply.body, "error.code"));
                }
            }
        }
        if let Some(notice) = turn.notices.last() {
            self.notice = Some(notice.clone());
        }
        let wanted_title = self
            .route
            .as_ref()
            .filter(|r| r.target == Target::Title)
            .and_then(|r| r.title);
        if wanted_title != self.loaded_detail {
            self.loaded_detail = wanted_title;
            if let Some(key) = wanted_title {
                out_asks.push(Ask::Read {
                    id: format!("{DETAIL_PREFIX}{key}"),
                    path: format!("/v1/titles/{}/{}", key.kind().word(), key.id()),
                });
            } else {
                self.detail = None;
            }
        }
        let wanted_sub = self
            .play
            .as_ref()
            .and_then(|p| p.active_subtitle_file.clone());
        if wanted_sub != self.loaded_subtitle {
            self.loaded_subtitle.clone_from(&wanted_sub);
            if let Some(file_id) = wanted_sub {
                out_asks.push(Ask::Read {
                    id: format!("{SUBTITLE_PREFIX}{file_id}"),
                    path: format!("/v1/subtitles/{}", url_encode(&file_id)),
                });
            } else {
                self.sidecar_cues.clear();
            }
        }
        out_asks
    }

    fn view(&mut self, view: &View) {
        if let Some(session) = &view.session {
            self.session = Some(session.clone());
        }
        if let Some(route) = &view.route {
            if let Some(code) = &route.code {
                self.typed.insert(Field::Code, normalize_code(code));
            }
            if route.target != Target::Activate {
                self.device_done = None;
            }
            if route.screen == Some(ScreenName::Search) {
                self.caret = Some(Field::Search);
            }
            self.route = Some(route.clone());
            self.notice = None;
            self.focus = None;
        }
        if let Some(gate) = &view.gate {
            self.gate = gate.ask;
            if !gate.ask {
                self.locked = None;
            }
        }
        if let Some(profiles) = &view.profiles {
            self.profiles.clone_from(&profiles.profiles);
        }
        if let Some(hello) = &view.hello {
            self.hello = Some(hello.clone());
        }
        if let Some(play) = &view.play {
            if self.play.as_ref().and_then(|p| p.attempt.as_deref()) != play.attempt.as_deref() {
                self.failed_subtitles.clear();
            }
            self.play = Some(play.clone());
        }
    }

    /// The screen, laid out for a window this size.
    #[must_use]
    pub fn draw(&self, window: Window) -> Scene {
        self.last_window.set(window);
        let mut scene = Scene::new(self.face(), window);
        scene.rtl = self.rtl;
        scene.add(Part::plate(
            Rect::new(0.0, 0.0, window.wide, window.high),
            Ink::Background,
            Corner::Square,
        ));
        match self.face() {
            Face::Door => door::landing(self, &mut scene),
            Face::SignIn => door::sign_in(self, &mut scene),
            Face::Gate => gate::draw(self, &mut scene),
            Face::Browse => browse::draw(self, &mut scene),
            Face::Watch => watch::draw(self, &mut scene),
            Face::Activate => door::activate(self, &mut scene),
            Face::NotFound => self.message_card("problem.not_found", "nav.home", &mut scene),
            Face::Upgrade => self.message_card("problem.upgrade", "common.back", &mut scene),
            Face::Waiting => browse::waiting(self, &mut scene),
        }
        if let Some(notice) = &self.notice {
            self.notice_bar(notice, &mut scene);
        }
        if self.rtl {
            for part in &mut scene.parts {
                if part.rect.wide < window.wide {
                    part.rect.x = (window.wide - part.rect.x - part.rect.wide).max(0.0);
                }
            }
        }
        if let Some(idx) = self.focus
            && let Some(part) = scene.parts.get_mut(idx)
            && part.touch.is_some()
        {
            part.focused = true;
        }
        scene
    }

    fn message_card(&self, heading_key: &str, button_key: &str, scene: &mut Scene) {
        let wide = scene.window.wide;
        let (_, head_high) = sizes::row_title(wide);
        let pill = sizes::pill(wide);
        let inset = sizes::hero_inset(wide);
        let card = door::card(scene, head_high + pill + sizes::GUTTER + 2.0 * inset);
        let mut at = Rect::new(
            card.x + inset,
            card.y + inset,
            (card.wide - 2.0 * inset).max(0.0),
            0.0,
        );
        at.y += door::heading(scene, at, &self.text(heading_key)) + sizes::GUTTER;
        door::button(
            scene,
            at,
            Ink::Accent,
            Ink::AccentText,
            &self.text(button_key),
            Ask::Go(contract::address::HOME.to_owned()),
        );
    }

    /// A press at this place in a window this size.
    pub fn click(&mut self, window: Window, x: f64, y: f64) -> Vec<Ask> {
        let Some(touch) = self.draw(window).touch(x, y).cloned() else {
            return Vec::new();
        };
        match touch {
            Touch::Field(field) => {
                self.caret = Some(field);
                Vec::new()
            }
            Touch::Does(ask) => self.does(ask),
        }
    }

    /// What an ask from a part really does. Most are handed to the shell as they are; the ones
    /// that only move this surface are taken here, so a shell never sees them.
    fn does(&mut self, ask: Ask) -> Vec<Ask> {
        match ask {
            Ask::Act(Action::EnterProfile { profile, pin: None })
                if self.profile_is_locked(&profile) =>
            {
                self.locked = Some(profile);
                self.caret = Some(Field::Pin);
                Vec::new()
            }
            Ask::Page { section, on } => {
                let at = self.paged.entry(section).or_insert(0);
                *at = if on { *at + 1 } else { at.saturating_sub(1) };
                Vec::new()
            }
            Ask::Local(LocalMove::SignInMode(mode)) => {
                self.sign_in_mode = mode;
                self.notice = None;
                self.focus = None;
                if mode == SignInMode::EmailCode {
                    let email = self.text_in(Field::Email).trim().to_owned();
                    if email.is_empty() {
                        self.sign_in_mode = SignInMode::Password;
                        self.notice = Some(Notice {
                            label: "error.email".to_owned(),
                            text: String::new(),
                            action_label: None,
                            action_address: None,
                        });
                        return Vec::new();
                    }
                    self.caret = Some(Field::Code);
                    return vec![Ask::Act(Action::SendCode { email })];
                }
                Vec::new()
            }
            Ask::Local(LocalMove::Speak(code)) => {
                self.lang.clone_from(&code);
                vec![Self::speak(&code)]
            }
            Ask::Local(LocalMove::ToggleAutoplayNext) => {
                self.autoplay_next = !self.autoplay_next;
                vec![Ask::Act(Action::Command {
                    command: contract::command::Command::Setting {
                        key: contract::command::SettingKey::AutoplayNext,
                        value: if self.autoplay_next { "true" } else { "false" }.to_owned(),
                    },
                })]
            }
            Ask::Request {
                ref id,
                method: HttpMethod::Post,
                ..
            } if id == SIGNUP_ID => {
                self.pending_auth = Some((
                    self.text_in(Field::Email).to_owned(),
                    self.text_in(Field::Password).to_owned(),
                ));
                self.forget_secrets();
                self.caret = None;
                vec![ask]
            }
            Ask::Request {
                ref id,
                method: HttpMethod::Post,
                ..
            } if id == RECOVERY_FINISH_ID => {
                self.pending_auth = Some((
                    self.text_in(Field::Email).to_owned(),
                    self.text_in(Field::NewPassword).to_owned(),
                ));
                self.forget_secrets();
                self.caret = None;
                vec![ask]
            }
            Ask::Act(Action::SelectText { .. }) => {
                self.failed_subtitles.clear();
                self.caret = None;
                vec![ask]
            }
            other => {
                self.forget_secrets();
                self.caret = None;
                vec![other]
            }
        }
    }

    fn profile_is_locked(&self, id: &str) -> bool {
        self.profiles
            .iter()
            .any(|profile| profile.id == id && profile.has_pin)
    }

    /// One character typed into whichever field the caret is in. A character typed with the caret
    /// nowhere is dropped rather than going into the last field that had it.
    pub fn typed(&mut self, mark: char) {
        if mark.is_control() {
            return;
        }
        if let Some(field) = self.caret {
            self.typed.entry(field).or_default().push(mark);
        }
    }

    /// Backspace.
    pub fn rubbed(&mut self) {
        if let Some(field) = self.caret {
            self.typed.entry(field).or_default().pop();
        }
    }

    /// Enter: what the screen that is up does with what has been typed. It needs no window,
    /// because what a key does is the screen's and not the layout's.
    pub fn submit(&mut self) -> Vec<Ask> {
        let ask = match self.face() {
            Face::SignIn => Some(self.sign_in_submit_ask()),
            Face::Gate => self.locked.clone().map(|profile| {
                Ask::Act(Action::EnterProfile {
                    profile,
                    pin: Some(self.text_in(Field::Pin).to_owned()),
                })
            }),
            Face::Activate => Some(self.device_decision_ask(true)),
            Face::Browse
                if self
                    .route
                    .as_ref()
                    .is_some_and(|r| r.screen == Some(ScreenName::Search)) =>
            {
                Some(self.search_submit_ask())
            }
            _ => None,
        };
        match ask {
            Some(ask) => self.does(ask),
            None => Vec::new(),
        }
    }

    pub(super) fn sign_in_submit_ask(&self) -> Ask {
        let email = self.text_in(Field::Email).trim().to_owned();
        match self.sign_in_mode {
            SignInMode::Password => Ask::Act(Action::SignIn {
                email: self.text_in(Field::Email).to_owned(),
                password: self.text_in(Field::Password).to_owned(),
            }),
            SignInMode::EmailCode => Ask::Act(Action::SignInCode {
                email,
                code: normalize_code(self.text_in(Field::Code)),
            }),
            SignInMode::RecoveryEmail => Ask::Request {
                id: RECOVERY_START_ID.to_owned(),
                method: HttpMethod::Post,
                path: "/v1/auth/recovery/start".to_owned(),
                body: WIRE.write(&RecoveryStart { email }),
            },
            SignInMode::RecoveryFinish => Ask::Request {
                id: RECOVERY_FINISH_ID.to_owned(),
                method: HttpMethod::Post,
                path: "/v1/auth/recovery/finish".to_owned(),
                body: WIRE.write(&RecoveryFinish {
                    email,
                    code: normalize_code(self.text_in(Field::Code)),
                    new_password: self.text_in(Field::NewPassword).to_owned(),
                }),
            },
            SignInMode::Join => {
                let (first_name, last_name) = split_full_name(self.text_in(Field::Name));
                Ask::Request {
                    id: SIGNUP_ID.to_owned(),
                    method: HttpMethod::Post,
                    path: "/v1/auth/signup".to_owned(),
                    body: WIRE.write(&SignUp {
                        email,
                        password: self.text_in(Field::Password).to_owned(),
                        first_name,
                        last_name,
                    }),
                }
            }
        }
    }

    pub(super) fn device_decision_ask(&self, approve: bool) -> Ask {
        let user_code = normalize_code(self.text_in(Field::Code));
        Ask::Request {
            id: (if approve {
                DEVICE_APPROVE_ID
            } else {
                DEVICE_DENY_ID
            })
            .to_owned(),
            method: HttpMethod::Post,
            path: (if approve {
                "/v1/auth/device/approve"
            } else {
                "/v1/auth/device/deny"
            })
            .to_owned(),
            body: WIRE.write(&DeviceDecision { user_code }),
        }
    }

    pub(super) fn search_submit_ask(&self) -> Ask {
        let q = url_encode(self.text_in(Field::Search).trim());
        Ask::Read {
            id: SEARCH_ID.to_owned(),
            path: format!("/v1/search?q={q}"),
        }
    }

    pub(super) fn signed_in(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.state == SessionState::SignedIn)
    }

    pub(super) fn active_profile_is_kids(&self) -> bool {
        let Some(profile_id) = self
            .session
            .as_ref()
            .filter(|s| s.state == SessionState::SignedIn)
            .and_then(|s| s.profile.as_deref())
        else {
            return false;
        };
        self.profiles.iter().any(|p| p.id == profile_id && p.kids)
    }

    /// Format plain ASCII digits using the active locale's digit family (`latn`, `arab`, `arabext`).
    #[must_use]
    pub(super) fn in_digits(&self, plain: &str) -> String {
        let base = match self.digits.as_str() {
            "arab" => 0x0660_u32,
            "arabext" => 0x06F0_u32,
            _ => return plain.to_owned(),
        };
        plain
            .chars()
            .map(|mark| match mark {
                '0'..='9' => char::from_u32(base + (mark as u32 - '0' as u32)).unwrap_or(mark),
                other => other,
            })
            .collect()
    }

    /// A wheel or a two finger drag on a page of rows.
    pub fn wheel(&mut self, window: Window, by: f64) {
        if self.face() != Face::Browse {
            return;
        }
        let page = browse::page_high(self, window);
        self.down = (self.down + by).clamp(0.0, (page - window.high).max(0.0));
    }

    /// What is typed in a field.
    fn text_in(&self, field: Field) -> &str {
        self.typed.get(&field).map_or("", String::as_str)
    }

    /// A secret stops being held the moment it has been sent. A viewer's password has no reason to
    /// outlive the press that submitted it, and a surface that keeps it keeps it for as long as
    /// the app is open.
    fn forget_secrets(&mut self) {
        self.typed.retain(|field, _| !field.secret());
    }

    /// The text of a label, as this server states it, or nothing where it has no such label. A
    /// screen whose whole point is its words draws none rather than inventing them.
    fn maybe_text(&self, label: &str) -> Option<String> {
        let text = self.words.get(label)?;
        Some(match &self.hello {
            Some(hello) => hello.brand.fill(text),
            None => text.clone(),
        })
    }

    /// The text of a label, or nothing at all. Empty rather than English.
    fn text(&self, label: &str) -> String {
        self.maybe_text(label).unwrap_or_default()
    }

    /// A label's words with one `{name}` filled in, or nothing where this server has no such
    /// label.
    ///
    /// The value is wrapped in U+2068 FIRST STRONG ISOLATE and U+2069 POP DIRECTIONAL ISOLATE, so
    /// a name, a number or a title keeps its own order inside a line that runs the other way.
    /// Nine of the eighteen languages need that and none of them can fix it afterwards. The rule
    /// is the phone's `Theme.kt:66` and the web's `words::fill`, and the test below reads the
    /// web's two characters rather than trusting that these are the same two.
    fn filled(&self, label: &str, name: &str, value: &str) -> Option<String> {
        Some(
            self.maybe_text(label)?
                .replace(&format!("{{{name}}}"), &format!("\u{2068}{value}\u{2069}")),
        )
    }

    /// What the core wants said, over whatever screen is up.
    fn notice_bar(&self, notice: &Notice, scene: &mut Scene) {
        let said = if notice.text.is_empty() {
            self.maybe_text(&notice.label)
                .or_else(|| self.maybe_text(FAILED))
                .unwrap_or_default()
        } else {
            notice.text.clone()
        };
        if said.is_empty() {
            return;
        }
        let wide = scene.window.wide;
        let margin = sizes::margin(wide);
        let rect = Rect::new(margin, margin, (wide - 2.0 * margin).max(0.0), 48.0);
        scene.add(Part::plate(rect, Ink::Surface, Corner::Panel));
        scene.add(Part::words(
            Rect::new(rect.x + 16.0, rect.y + 14.0, rect.wide - 32.0, 20.0),
            Ink::Text,
            said,
            16.0,
            400,
        ));
    }
}

/// The screen a nav item opens, for marking the one the viewer is on. Home and the kids' home
/// carry no screen name in the address, so they are read back off the target, exactly as
/// `apps/web/src/surfaces/browse.rs` reads them.
fn here(route: Option<&RouteTarget>, item: &NavItem) -> bool {
    let Some(route) = route else { return false };
    let screen = match route.target {
        Target::Home => Some(ScreenName::Home),
        Target::KidsHome => Some(ScreenName::Kids),
        _ => route.screen,
    };
    screen == Some(item.screen) && route.genre.as_deref() == item.genre.as_deref()
}

pub(super) fn normalize_code(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn split_full_name(typed: &str) -> (String, String) {
    let tidy: Vec<&str> = typed.split_whitespace().collect();
    match tidy.split_last() {
        Some((last, [])) => ((*last).to_owned(), String::new()),
        Some((last, first)) => (first.join(" "), (*last).to_owned()),
        None => (String::new(), String::new()),
    }
}

fn url_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let hi = char::from_digit(u32::from(byte >> 4), 16)
                .unwrap_or('0')
                .to_ascii_uppercase();
            let lo = char::from_digit(u32::from(byte & 15), 16)
                .unwrap_or('0')
                .to_ascii_uppercase();
            out.push('%');
            out.push(hi);
            out.push(lo);
        }
    }
    out
}

fn refusal_notice(status: u32, body: &[u8], fallback: &'static str) -> Notice {
    let label = match status {
        0 => "problem-offline".to_owned(),
        404 => "error.code".to_owned(),
        _ => WIRE
            .read::<ErrorBody>(body)
            .map_or_else(|| fallback.to_owned(), |err| err.label),
    };
    Notice {
        label,
        text: String::new(),
        action_label: None,
        action_address: None,
    }
}

fn is_raw_language_tag(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.is_ascii() || trimmed.contains(char::is_whitespace) {
        return false;
    }
    let normalized = trimmed.replace('_', "-");
    let mut parts = normalized.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|sub| {
        (2..=8).contains(&sub.len())
            && sub
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c.is_ascii_digit())
    })
}

pub(super) fn readable_language(code: &str, raw_label: &str) -> String {
    let trimmed_label = raw_label.trim();
    if !trimmed_label.is_empty() && !is_raw_language_tag(trimmed_label) {
        return trimmed_label.to_owned();
    }
    let lookup = |tag: &str| -> Option<&'static str> {
        let norm = tag.trim().replace('_', "-").to_ascii_lowercase();
        if norm.is_empty() {
            return None;
        }
        match norm.as_str() {
            "pt-br" => return Some("Português (Brasil)"),
            "pt-pt" => return Some("Português (Portugal)"),
            "zh-hans" | "zh-cn" | "zh-sg" => return Some("中文（简体）"),
            "zh-hant" | "zh-tw" | "zh-hk" => return Some("中文（繁體）"),
            "es-419" | "es-mx" => return Some("Español (Latinoamérica)"),
            "es-es" => return Some("Español (España)"),
            _ => {}
        }
        match norm.split('-').next().unwrap_or(norm.as_str()) {
            "ar" | "ara" => Some("العربية"),
            "cs" | "ces" | "cze" => Some("Čeština"),
            "da" | "dan" => Some("Dansk"),
            "de" | "deu" | "ger" => Some("Deutsch"),
            "el" | "ell" | "gre" => Some("Ελληνικά"),
            "en" | "eng" => Some("English"),
            "es" | "spa" => Some("Español"),
            "fa" | "fas" | "per" => Some("فارسی"),
            "fi" | "fin" => Some("Suomi"),
            "fr" | "fra" | "fre" => Some("Français"),
            "he" | "iw" | "heb" => Some("עברית"),
            "hi" | "hin" => Some("हिन्दी"),
            "hu" | "hun" => Some("Magyar"),
            "id" | "in" | "ind" => Some("Bahasa Indonesia"),
            "it" | "ita" => Some("Italiano"),
            "ja" | "jpn" => Some("日本語"),
            "ko" | "kor" => Some("한국어"),
            "nl" | "nld" | "dut" => Some("Nederlands"),
            "no" | "nb" | "nn" | "nor" | "nob" => Some("Norsk"),
            "pl" | "pol" => Some("Polski"),
            "pt" | "por" => Some("Português"),
            "ro" | "ron" | "rum" => Some("Română"),
            "ru" | "rus" => Some("Русский"),
            "sv" | "swe" => Some("Svenska"),
            "th" | "tha" => Some("ไทย"),
            "tr" | "tur" => Some("Türkçe"),
            "uk" | "ukr" => Some("Українська"),
            "vi" | "vie" => Some("Tiếng Việt"),
            "zh" | "zho" | "chi" => Some("中文"),
            _ => None,
        }
    };
    if !trimmed_label.is_empty()
        && let Some(named) = lookup(trimmed_label)
    {
        return named.to_owned();
    }
    let trimmed_code = code.trim();
    if let Some(named) = lookup(trimmed_code) {
        return named.to_owned();
    }
    if !trimmed_label.is_empty() {
        trimmed_label.to_owned()
    } else {
        trimmed_code.to_ascii_uppercase()
    }
}

/// What a test may read off this repository: the measurements' own source, the brand file and the
/// words. The model is `apps/web/src/surfaces/mod.rs`'s `tests_support`, and `numbers` is that
/// file's, so a number this surface took from a reference is read back out of the reference.
#[cfg(test)]
pub mod reading {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// A value written as JSON in a test, as the bytes the host's wire carries it in.
    pub fn on_the_wire<T: core_rules::wire::Wired + serde::de::DeserializeOwned>(
        json: &str,
    ) -> Vec<u8> {
        let value: T = serde_json::from_str(json).expect("the test's value reads");
        crate::host::WIRE.write(&value).expect("written").0
    }

    /// The repository, found by walking up: a test's working folder is not promised.
    pub fn repo_root() -> PathBuf {
        let mut here: Option<&Path> = Some(Path::new(env!("CARGO_MANIFEST_DIR")));
        while let Some(folder) = here {
            if folder.join("strings/en.json").is_file() {
                return folder.to_path_buf();
            }
            here = folder.parent();
        }
        panic!("no strings/en.json above {}", env!("CARGO_MANIFEST_DIR"));
    }

    /// One file of this repository, as text.
    pub fn source(relative: &str) -> String {
        let path = repo_root().join(relative);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} is not readable", path.display()))
    }

    /// The brand file, as a tree.
    pub fn brand() -> serde_json::Value {
        serde_json::from_str(&source("brand.json")).expect("brand.json reads")
    }

    /// Every word the English strings file has.
    pub fn english() -> BTreeMap<String, String> {
        serde_json::from_str(&source("strings/en.json")).expect("strings/en.json reads")
    }

    /// The same text with every run of whitespace, and the marker a comment repeats at the start
    /// of each line, as one space. `apps/web/src/surfaces/mod.rs:flat`, which exists so a shape
    /// may be written on one line and matched against prose that wrapped over three.
    #[must_use]
    pub fn flat(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut gap = text.starts_with(char::is_whitespace);
        for line in text.lines() {
            let bare = line.trim_start();
            let body = bare
                .strip_prefix("//")
                .or_else(|| bare.strip_prefix('*'))
                .unwrap_or(bare);
            for mark in body.chars() {
                if mark.is_whitespace() {
                    gap = true;
                    continue;
                }
                if gap {
                    out.push(' ');
                }
                gap = false;
                out.push(mark);
            }
            gap = true;
        }
        if !text.is_empty() && text.ends_with(char::is_whitespace) {
            out.push(' ');
        }
        out
    }

    /// The numbers a shape names, with one number between each neighbouring pair of pieces. The
    /// shape must occur exactly once: a shape that matches twice means the number has been copied,
    /// which is the drift this is for.
    pub fn numbers(parts: &[&str], text: &str, what: &str) -> Vec<f64> {
        assert!(
            parts.len() >= 2,
            "{what}: a shape needs a piece on each side"
        );
        let flat_text = flat(text);
        let pieces: Vec<String> = parts.iter().map(|part| flat(part)).collect();
        let marks: Vec<char> = flat_text.chars().collect();
        let mut found: Vec<Vec<f64>> = Vec::new();
        for start in 0..marks.len() {
            if let Some(read) = read_shape(&pieces, &marks, start) {
                found.push(read);
            }
        }
        assert_eq!(
            found.len(),
            1,
            "{what}: expected one {pieces:?}, found {}",
            found.len()
        );
        found.into_iter().next().expect("one match")
    }

    fn read_shape(pieces: &[String], marks: &[char], start: usize) -> Option<Vec<f64>> {
        let mut at = start;
        let mut read = Vec::new();
        for (place, piece) in pieces.iter().enumerate() {
            let wanted: Vec<char> = piece.chars().collect();
            if marks.len() < at + wanted.len() || marks[at..at + wanted.len()] != wanted[..] {
                return None;
            }
            at += wanted.len();
            if place + 1 == pieces.len() {
                break;
            }
            let from = at;
            let mut dotted = false;
            while at < marks.len() {
                let mark = marks[at];
                let joins = (mark == '.' && !dotted) || mark == '_';
                if mark.is_ascii_digit() {
                    at += 1;
                    continue;
                }
                if joins && at > from && marks.get(at + 1).is_some_and(char::is_ascii_digit) {
                    dotted |= mark == '.';
                    at += 1;
                    continue;
                }
                break;
            }
            if at == from {
                return None;
            }
            read.push(
                marks[from..at]
                    .iter()
                    .filter(|mark| **mark != '_')
                    .collect::<String>()
                    .parse()
                    .expect("digits parse"),
            );
        }
        Some(read)
    }
}

#[cfg(test)]
mod tests {
    use super::reading::on_the_wire;
    use super::reading::{english, source};
    use super::{Ask, Face, Field, Surface, Window};
    use crate::host::{Reply, Turn};
    use contract::core_msg::{GateView, Target, View};

    impl Surface {
        /// Type into a field, as a viewer does: put the caret in it first.
        pub fn write(&mut self, field: Field, text: &str) {
            self.caret = Some(field);
            for mark in text.chars() {
                self.typed(mark);
            }
        }

        /// Press the part that can be pressed and that says these words: its own words, or what
        /// a reader is told it is. A button's words and its plate are two parts, and it is the
        /// plate that carries the press, so the one that is pressed is found by what it says.
        pub fn press(&mut self, window: Window, words: &str) -> Vec<Ask> {
            let scene = self.draw(window);
            let part = scene
                .parts
                .iter()
                .rev()
                .find(|part| {
                    part.touch.is_some()
                        && (part.text() == Some(words) || part.says.contains(words))
                })
                .unwrap_or_else(|| panic!("no part says {words:?} on {:?}", scene.face));
            let (x, y) = (part.rect.x + 1.0, part.rect.y + 1.0);
            self.click(window, x, y)
        }
    }

    /// Give a surface a route, as the core does.
    pub fn route(surface: &mut Surface, target: Target) {
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(contract::core_msg::RouteTarget {
                target,
                screen: None,
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);
    }

    #[test]
    fn a_new_surface_waits_for_the_core_s_route() {
        let surface = Surface::new();
        assert_eq!(surface.face(), Face::Waiting);
    }

    #[test]
    fn the_core_s_route_decides_which_screen_is_up() {
        let mut surface = Surface::new();
        assert_eq!(surface.face(), Face::Waiting);
        for (target, face) in [
            (Target::Start, Face::Door),
            (Target::SignIn, Face::SignIn),
            (Target::Home, Face::Browse),
            (Target::Screen, Face::Browse),
            (Target::KidsHome, Face::Browse),
            (Target::Profiles, Face::Gate),
            (Target::Watch, Face::Watch),
            (Target::Wait, Face::Waiting),
        ] {
            route(&mut surface, target);
            assert_eq!(surface.face(), face, "{target:?}");
        }
    }

    /// The gate is over whatever page is up, which is what `GateView` means: the core asks who is
    /// watching without changing the address.
    #[test]
    fn the_gate_shows_over_the_page_the_viewer_was_on() {
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.views.push(View {
            gate: Some(GateView { ask: true }),
            profiles: Some(contract::account::ProfileList {
                profiles: vec![a_profile("Ada", false, false)],
            }),
            ..View::default()
        });
        surface.apply(&turn);
        assert_eq!(surface.face(), Face::Gate);
        let mut closed = Turn::default();
        closed.views.push(View {
            gate: Some(GateView { ask: false }),
            ..View::default()
        });
        surface.apply(&closed);
        assert_eq!(surface.face(), Face::Browse);
    }

    /// A profile for a test.
    pub fn a_profile(name: &str, kids: bool, pin: bool) -> contract::account::Profile {
        contract::account::Profile {
            id: format!("p-{name}"),
            name: name.to_owned(),
            kids,
            main: false,
            has_pin: pin,
            avatar: None,
            language: None,
        }
    }

    /// The words of the interface are replaced whole by the server's, and the request that asks
    /// for them carries the id this surface matches the answer by.
    #[test]
    fn the_server_s_words_replace_the_ones_the_binary_carries() {
        let mut surface = Surface::new();
        let Ask::Read { id, path } = Surface::speak("fr") else {
            panic!("the words are asked for by a read");
        };
        assert_eq!(path, "/v1/strings/fr");
        let before = surface.text("door.sign_in");
        assert!(!before.is_empty(), "the binary's own words are there");
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: id,
            status: 200,
            // Answers arrive on the host's wire.
            body: on_the_wire::<contract::hello::Strings>(
                r#"{"lang":"fr","dir":"ltr","texts":{"door.sign_in":"Se connecter"}}"#,
            ),
        });
        surface.apply(&turn);
        assert_eq!(surface.text("door.sign_in"), "Se connecter");
        // And a label this server does not carry draws nothing rather than falling back to the
        // English in the binary, which would put two languages on one screen.
        assert_eq!(surface.text("door.join"), "");
    }

    /// The words this surface starts with are the repository's own English file, not a copy of it.
    #[test]
    fn the_first_words_are_the_strings_file_itself() {
        let surface = Surface::new();
        let book = english();
        assert_eq!(surface.words.len(), book.len());
        for (label, text) in &book {
            assert_eq!(surface.words.get(label), Some(text), "{label}");
        }
        // And they are included from that file rather than written out here.
        let me = source("apps/desktop/src/surfaces/mod.rs");
        assert!(
            me.contains(r#"include_str!("../../../../strings/en.json")"#),
            "the first words stopped being the strings file"
        );
    }

    /// A filled value is isolated, with the same two characters the web surface uses, read out of
    /// that file. Without them a name inside an Arabic line is reordered by the paragraph and
    /// reads back wrong.
    #[test]
    fn a_filled_value_keeps_its_own_order_inside_the_line() {
        let mut surface = Surface::new();
        surface
            .words
            .insert("say.test".to_owned(), "{name}, locked".to_owned());
        let filled = surface
            .filled("say.test", "name", "Ada")
            .expect("the label");
        let web = source("apps/web/src/surfaces/words.rs");
        let isolate = |named: &str| {
            let marker = format!("const {named}: char = '\\u{{");
            let hex = web
                .split(&marker)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_else(|| panic!("the web surface no longer names {named}"));
            char::from_u32(u32::from_str_radix(hex, 16).expect("hex digits")).expect("a character")
        };
        assert_eq!(
            filled,
            format!(
                "{}Ada{}, locked",
                isolate("OPEN_ISOLATE"),
                isolate("CLOSE_ISOLATE")
            ),
            "the isolates here are not the web surface's"
        );
        assert!(surface.filled("no.such.label", "name", "Ada").is_none());
    }

    #[test]
    fn a_character_typed_with_the_caret_nowhere_goes_nowhere() {
        let mut surface = Surface::new();
        surface.typed('a');
        assert_eq!(surface.text_in(Field::Email), "");
        surface.rubbed();
        surface.write(Field::Email, "ada@example.test");
        assert_eq!(surface.text_in(Field::Email), "ada@example.test");
        surface.rubbed();
        assert_eq!(surface.text_in(Field::Email), "ada@example.tes");
    }

    /// A notice is drawn over whatever is up, and a notice with no words of its own falls back to
    /// a label this server has rather than to silence.
    #[test]
    fn a_notice_is_drawn_over_the_screen_and_always_says_something() {
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.notices.push(contract::error::Notice {
            label: "problem-offline".to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
        surface.apply(&turn);
        let window = Window::new(1440.0, 900.0);
        let said = english()["problem-offline"].clone();
        assert!(surface.draw(window).says(&said), "the notice is not drawn");
        // A label no server has still says something, because the fallback label is one every
        // language file carries.
        let mut unknown = Turn::default();
        unknown.notices.push(contract::error::Notice {
            label: "no.such.label".to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
        surface.apply(&unknown);
        let failed = english()[super::FAILED].clone();
        assert!(surface.draw(window).says(&failed));
    }

    #[test]
    fn rtl_strings_mirror_scene_horizontally_and_tab_walks_focus_ring() {
        let mut surface = Surface::new();
        route(&mut surface, Target::SignIn);
        let window = Window::new(1280.0, 800.0);

        surface.key("Tab");
        let focused_first = surface.draw(window);
        assert_eq!(
            focused_first.parts.iter().filter(|p| p.focused).count(),
            1,
            "Tab must mark one interactive part focused"
        );
        assert_eq!(surface.caret, Some(Field::Email));

        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: super::WORDS.to_owned(),
            status: 200,
            body: on_the_wire::<contract::hello::Strings>(
                r#"{"lang":"ar","dir":"rtl","texts":{"language.dir":"rtl","language.digits":"arab","door.sign_in":"تسجيل الدخول","signin.email":"البريد الإلكتروني","signin.password":"كلمة المرور"}}"#,
            ),
        });
        surface.apply(&turn);
        assert!(surface.is_rtl());
        assert_eq!(surface.in_digits("125"), "١٢٥");
        let rtl_scene = surface.draw(window);
        assert!(rtl_scene.rtl);
        assert!(rtl_scene.outside().is_empty());
    }
}
