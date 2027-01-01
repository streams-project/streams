//! The account pages: a list of places down the side, and the one that is open beside it.
//!
//! These are the web's own pages (`apps/web/src/surfaces/settings.rs`, and `.settings-frame` in its
//! style sheet), number for number, and the Mac draws them too (`MacSettings.swift`). Change the
//! style sheet first. A test here reads it and holds this file to it.
//!
//! A kids profile never sees the account, its devices or its profiles. What cannot be taken back is
//! asked about in its own place first, and the server may want to know who is asking
//! (`ErrorCode::StepUpRequired`), which [`step_up_modal`] answers.

use contract::account::{
    Account, AccountExport, Consent, DeviceSession, Profile, ProfileSettings, ProfileTransfer,
};
use contract::address;
use contract::command::{Command, SettingKey};
use contract::core_msg::{Action, HttpMethod};
use contract::hello::Language;

use super::captions::{COLOURS, Caption, GROUNDS, SIZES};
use super::letters::{lines_of, wide_of};
use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, ScrimDir, Touch};
use super::{
    Ask, FAILED, Face, LocalMove, Surface, Window, door, gate, is_step_up_403, refusal_notice,
    sizes, url_encode,
};
use crate::host::{Reply, WIRE};

/// The places of these pages, in the order the menu lists them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Account,
    Devices,
    Profiles,
    Playback,
    Languages,
    Subtitles,
    Privacy,
}

impl SettingsTab {
    /// The places a viewer has. A kids profile has no account and no devices, and a visitor has
    /// only the language.
    const fn shown(signed_in: bool, adult: bool) -> &'static [Self] {
        match (signed_in, adult) {
            (false, _) => &[Self::Languages],
            (true, false) => &[
                Self::Playback,
                Self::Languages,
                Self::Subtitles,
                Self::Privacy,
            ],
            (true, true) => &[
                Self::Account,
                Self::Devices,
                Self::Profiles,
                Self::Playback,
                Self::Languages,
                Self::Subtitles,
                Self::Privacy,
            ],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Account => "settings.account",
            Self::Devices => "settings.devices",
            Self::Profiles => "profiles.manage",
            Self::Playback => "settings.playback",
            Self::Languages => "settings.languages",
            Self::Subtitles => "settings.subtitles",
            Self::Privacy => "settings.privacy",
        }
    }

    const fn mark(self) -> Glyph {
        match self {
            Self::Account => Glyph::Person,
            Self::Devices => Glyph::Device,
            Self::Profiles => Glyph::Smile,
            Self::Playback => Glyph::Preview,
            Self::Languages => Glyph::Globe,
            Self::Subtitles => Glyph::Subtitles,
            Self::Privacy => Glyph::Lock,
        }
    }
}

/// What the page is asking about before it does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmAction {
    ClearHistory,
    SignOutEverywhere,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
    /// Move the chosen profile to the account of the address that was typed.
    Transfer,
}

/// The request that goes again once the account has said who it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepUpRetry {
    LoadDevices,
    DeleteAccount,
    RemoveOtherDevices,
    RemoveDevice(String),
    Export,
    Transfer,
}

/// What a press on these pages does here, besides what [`LocalMove`] already names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsMove {
    /// Open this profile's own page, or the card for a new one, and come back here from it.
    OpenProfile(String),
    /// From the menu under the viewer's picture: the faces to be changed, another profile to watch
    /// with, and the place that moves a profile to another account.
    ManageProfiles,
    Enter(String),
    OpenTransfer,
    AddProfile,
    Caption(Caption),
    Personal(bool),
    Export,
    /// Open the form that moves a profile, choose the profile, go on to the question, and shut it.
    MoveProfile,
    MoveFrom(String),
    MoveNext,
    MoveShut,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Moving {
    #[default]
    Shut,
    Form,
}

/// What another page sent the viewer to the page of faces for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Arrival {
    Profile(String),
    Add,
    /// This profile's lock, asking for its PIN.
    Enter(String),
    /// The faces, to be changed and not to be watched with.
    Manage,
}

/// What these pages have been told and what they are in the middle of.
#[derive(Clone, Debug, Default)]
pub(super) struct Held {
    /// What a visit has asked for: the languages, how this profile plays, and the account.
    asked: [bool; 3],
    account: Option<Account>,
    pub(super) languages: Vec<Language>,
    caption: Caption,
    devices_failed: bool,
    /// Whether rows may be put in order for this profile. The contract has no read for it, so
    /// neither answer shows as chosen until this page has set one.
    personal: Option<bool>,
    personal_trouble: Option<String>,
    exporting: bool,
    exported: bool,
    export_trouble: Option<String>,
    moving: Moving,
    from: Option<String>,
    to: String,
    move_trouble: Option<String>,
    moved: bool,
    cleared: bool,
    pub(super) arrival: Option<Arrival>,
    /// The page that opened a card or a profile on the faces, which leaving it comes back to.
    pub(super) came_from: Option<String>,
}

const ACCOUNT_ID: &str = "surface.settings.account";
const CHOICES_ID: &str = "surface.settings.choices";
const PERSONAL_PREFIX: &str = "surface.settings.personal:";
const EXPORT_ID: &str = "surface.settings.export";
const TRANSFER_PREFIX: &str = "surface.settings.transfer:";

fn read(id: &str, path: &str) -> Ask {
    Ask::Read {
        id: id.to_owned(),
        path: path.to_owned(),
    }
}

/// The profiles that may move: never the main one, and none when it is the only one. The server
/// refuses both, so offering them would be offering a refusal.
pub(super) fn transferable(profiles: &[Profile]) -> Vec<(usize, &Profile)> {
    profiles
        .iter()
        .enumerate()
        .filter(|(_, profile)| !profile.main)
        .collect()
}

/// An address worth sending: one `@` with something on each side, and no spaces. The server decides
/// whether an account has it.
fn plausible_email(raw: &str) -> Option<String> {
    let email = raw.trim();
    let (name, place) = email.split_once('@')?;
    let fits = !name.is_empty()
        && !place.is_empty()
        && !place.contains('@')
        && !email.chars().any(char::is_whitespace);
    fits.then(|| email.to_owned())
}

/// The calendar day of a moment, as `2026-12-29`.
fn day_of(at_ms: u64) -> String {
    // Days to a civil date, counting years from March so a leap day comes last.
    let days = i64::try_from(at_ms / 86_400_000).unwrap_or(0) + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (d, m) = (
        of_year - (153 * month + 2) / 5 + 1,
        if month < 10 { month + 3 } else { month - 9 },
    );
    format!("{:04}-{m:02}-{d:02}", year + era * 400 + i64::from(m <= 2))
}

impl Surface {
    /// What a visit to these pages needs, once a visit.
    pub(super) fn settings_opened(&mut self) -> Vec<Ask> {
        // Who is watching can arrive after the page is up.
        let may = [true, self.signed_in(), self.active_profile_is_adult()];
        let of = [
            (super::profile::LANGUAGES_ID, "/v1/languages"),
            (CHOICES_ID, "/v1/profiles/me/settings"),
            (ACCOUNT_ID, "/v1/account"),
        ];
        let mut asks = Vec::new();
        for ((asked, may), (id, path)) in self.held.asked.iter_mut().zip(may).zip(of) {
            if may && !*asked {
                *asked = true;
                asks.push(read(id, path));
            }
        }
        asks
    }

    /// The languages a page of the door can be put in, which its foot offers. Asked for once.
    pub(super) fn ask_door_languages(&mut self) -> Option<Ask> {
        let door = matches!(self.face(), Face::Door | Face::SignIn | Face::Activate);
        if !door || self.held.asked[0] || !self.held.languages.is_empty() {
            return None;
        }
        self.held.asked[0] = true;
        Some(read(super::profile::LANGUAGES_ID, "/v1/languages"))
    }

    /// The viewer went to another page: nothing asked here is still being asked, and the next visit
    /// reads again.
    pub(super) fn settings_left(&mut self) {
        let held = &mut self.held;
        held.asked = [false; 3];
        self.settings_turned();
    }

    /// Another place of these pages. A question asked on one is not still open when the viewer
    /// comes back to it.
    pub(super) fn settings_turned(&mut self) {
        let held = &mut self.held;
        held.exported = false;
        held.export_trouble = None;
        held.personal_trouble = None;
        held.moving = Moving::Shut;
        held.move_trouble = None;
        held.moved = false;
        held.cleared = false;
        self.typed.remove(&Field::TransferEmail);
        if self.caret == Some(Field::TransferEmail) {
            self.caret = None;
        }
    }

    pub(super) fn history_cleared(&mut self) {
        self.held.cleared = true;
    }

    pub(super) fn devices_failed(&mut self, failed: bool) {
        self.held.devices_failed = failed;
    }

    /// The faces are up. Open on them what these pages sent the viewer for.
    pub(super) fn arrive_at_faces(&mut self) -> Vec<Ask> {
        let Some(arrival) = self.held.arrival.take() else {
            return Vec::new();
        };
        self.managing = !matches!(arrival, Arrival::Enter(_));
        match arrival {
            Arrival::Profile(id) => self.open_profile(id),
            Arrival::Add => {
                self.adding = true;
                self.caret = Some(Field::ProfileName);
                Vec::new()
            }
            Arrival::Enter(id) => {
                self.locked = Some(id);
                self.notice = None;
                self.caret = Some(Field::Pin);
                Vec::new()
            }
            Arrival::Manage => Vec::new(),
        }
    }

    /// Leaving what another page opened on the faces comes back to that page.
    pub(super) fn back_from_faces(&mut self) -> Vec<Ask> {
        self.held
            .came_from
            .take()
            .map(Ask::Go)
            .into_iter()
            .collect()
    }

    pub(super) fn settings_does(&mut self, what: SettingsMove) -> Vec<Ask> {
        match what {
            SettingsMove::OpenProfile(id) => {
                self.held.arrival = Some(Arrival::Profile(id));
                self.held.came_from = Some(address::SETTINGS.to_owned());
                vec![Ask::Go(address::PROFILES.to_owned())]
            }
            SettingsMove::AddProfile => {
                self.held.arrival = Some(Arrival::Add);
                self.held.came_from = Some(address::SETTINGS.to_owned());
                vec![Ask::Go(address::PROFILES.to_owned())]
            }
            SettingsMove::ManageProfiles => {
                self.held.arrival = Some(Arrival::Manage);
                vec![Ask::Go(address::PROFILES.to_owned())]
            }
            SettingsMove::Enter(id) => {
                let locked = self.profiles.iter().any(|one| one.id == id && one.has_pin);
                if !locked {
                    return vec![Ask::Act(Action::EnterProfile {
                        profile: id,
                        pin: None,
                    })];
                }
                self.held.came_from = Some(self.place().0);
                self.held.arrival = Some(Arrival::Enter(id));
                vec![Ask::Go(address::PROFILES.to_owned())]
            }
            SettingsMove::OpenTransfer => {
                self.settings_tab = SettingsTab::Privacy;
                self.profile_menu_open = false;
                vec![Ask::Go(address::SETTINGS.to_owned())]
            }
            SettingsMove::Caption(caption) => {
                self.held.caption = caption;
                vec![Ask::Act(Action::Command {
                    command: Command::Setting {
                        key: SettingKey::SubtitleStyle,
                        value: caption.kept(),
                    },
                })]
            }
            SettingsMove::Personal(personal) => {
                self.held.personal_trouble = None;
                vec![Ask::Request {
                    id: format!("{PERSONAL_PREFIX}{personal}"),
                    method: HttpMethod::Put,
                    path: "/v1/consent".to_owned(),
                    body: WIRE.write(&Consent { personal }),
                }]
            }
            SettingsMove::Export => {
                if self.held.exporting {
                    return Vec::new();
                }
                self.held.exporting = true;
                self.held.exported = false;
                self.held.export_trouble = None;
                vec![read(EXPORT_ID, "/v1/account/export")]
            }
            SettingsMove::MoveProfile => {
                self.held.moving = Moving::Form;
                self.held.moved = false;
                self.held.move_trouble = None;
                Vec::new()
            }
            SettingsMove::MoveFrom(id) => {
                self.held.from = Some(id);
                Vec::new()
            }
            SettingsMove::MoveNext => {
                match plausible_email(self.text_in(Field::TransferEmail)) {
                    Some(email) => {
                        self.held.to = email;
                        self.held.move_trouble = None;
                        self.caret = None;
                        self.confirm_action = Some(ConfirmAction::Transfer);
                    }
                    None => {
                        self.held.move_trouble = Some("error.email".to_owned());
                        self.caret = Some(Field::TransferEmail);
                    }
                }
                Vec::new()
            }
            SettingsMove::MoveShut => {
                self.settings_turned();
                Vec::new()
            }
        }
    }

    /// The form that is up takes Enter.
    pub(super) fn settings_submit(&self) -> Option<Ask> {
        (self.held.moving == Moving::Form && self.confirm_action.is_none())
            .then_some(Ask::Local(LocalMove::Settings(SettingsMove::MoveNext)))
    }

    /// The profile the form shows as chosen: the viewer's own choice while it can still move, else
    /// the first that can.
    fn moving_from(&self) -> Option<&Profile> {
        let can = transferable(&self.profiles);
        can.iter()
            .find(|(_, profile)| self.held.from.as_ref() == Some(&profile.id))
            .or_else(|| can.first())
            .map(|(_, profile)| *profile)
    }

    pub(super) fn transfer_ask(&self) -> Vec<Ask> {
        let Some(profile) = self.moving_from() else {
            return Vec::new();
        };
        vec![Ask::Request {
            id: format!("{TRANSFER_PREFIX}{}", profile.id),
            method: HttpMethod::Post,
            path: format!("/v1/profiles/{}/transfer", url_encode(&profile.id)),
            body: WIRE.write(&ProfileTransfer {
                to_account_email: self.held.to.clone(),
            }),
        }]
    }

    /// Take an answer that belongs to these pages. None when it is some other answer.
    pub(super) fn settings_answered(&mut self, reply: &Reply) -> Option<Vec<Ask>> {
        let ok = (200..300).contains(&reply.status);
        let refused = |reply: &Reply| refusal_notice(reply.status, &reply.body, FAILED).label;
        if reply.request == ACCOUNT_ID {
            if ok {
                self.held.account = WIRE.read::<Account>(&reply.body);
            }
        } else if reply.request == CHOICES_ID {
            if let Some(kept) = WIRE.read::<ProfileSettings>(&reply.body).filter(|_| ok) {
                self.autoplay_next = kept.autoplay_next;
                self.autoplay_previews = kept.autoplay_previews;
                self.held.caption = Caption::read(&kept.subtitle_style);
            }
        } else if let Some(said) = reply.request.strip_prefix(PERSONAL_PREFIX) {
            if ok {
                self.held.personal = Some(said == "true");
            } else if reply.status != 401 {
                self.held.personal_trouble = Some(refused(reply));
            }
        } else if reply.request == EXPORT_ID {
            if is_step_up_403(reply.status, &reply.body) {
                self.held.exporting = false;
                self.open_step_up(StepUpRetry::Export);
            } else if ok
                && let Some(text) = WIRE
                    .read::<AccountExport>(&reply.body)
                    .and_then(|export| serde_json::to_string_pretty(&export).ok())
            {
                return Some(vec![Ask::SaveFile {
                    name: format!("account-export-{}.json", day_of(super::now_ms())),
                    text,
                }]);
            } else {
                self.held.exporting = false;
                self.held.export_trouble = Some(refused(reply));
            }
        } else {
            let id = reply.request.strip_prefix(TRANSFER_PREFIX)?;
            if ok {
                self.settings_turned();
                self.held.moved = true;
                self.held.from = None;
                self.profiles.retain(|profile| profile.id != id);
                // The profile that was watching belongs to another account now.
                let watching = self.session.as_ref().and_then(|s| s.profile.as_deref());
                if watching == Some(id) {
                    return Some(vec![Ask::Go(address::PROFILES.to_owned())]);
                }
            } else if is_step_up_403(reply.status, &reply.body) {
                self.open_step_up(StepUpRetry::Transfer);
            } else if reply.status != 401 {
                self.held.move_trouble = Some(refused(reply));
            }
        }
        Some(Vec::new())
    }

    /// The shell wrote the file, or could not.
    pub fn file_saved(&mut self, ok: bool) {
        self.held.exporting = false;
        self.held.exported = ok;
        self.held.export_trouble = (!ok).then(|| FAILED.to_owned());
    }
}

/// The place that is open: the one chosen, where this viewer has it, else the first they have.
fn open_place(surface: &Surface) -> SettingsTab {
    let shown = SettingsTab::shown(surface.signed_in(), surface.active_profile_is_adult());
    *shown
        .iter()
        .find(|place| **place == surface.settings_tab)
        .unwrap_or(&shown[0])
}

/// How far the page can be scrolled: what drawing it comes to, so no second sum can disagree.
pub(super) fn page_high(surface: &Surface, window: Window) -> f64 {
    let mut scene = Scene::new(surface.face(), window);
    body(surface, &mut scene) + surface.down + FOOT
}

/// Where the page starts under the bar, and what is under its last line.
pub(super) const TOP: f64 = 104.0;
pub(super) const FOOT: f64 = 64.0;
/// The menu's share of the block, and what stands between it and the page.
const MENU: f64 = 0.275;
pub(super) const BETWEEN: f64 = 32.0;
/// The block's share of the window, the least it may be and the most.
const BLOCK: (f64, f64, f64) = (0.775, 1000.0, 1350.0);
/// Under this the menu is a line over the page.
const BESIDE: f64 = 800.0;
/// The least a row is, and what is above and below its words.
const ROW: f64 = 80.0;
const PICK: f64 = 60.0;
const ROW_AIR: f64 = 24.0;
const PICK_AIR: f64 = 12.0;
/// A row's name and the line under it: size, line, and what is between them.
pub(super) const NAME: (f64, f64) = (18.0, 27.0);
pub(super) const UNDER: (f64, f64) = (14.0, 21.0);
const UNDER_GAP: f64 = 4.0;
const ICON: f64 = 24.0;
const FACE: f64 = 40.0;
pub(super) const GAP: f64 = 16.0;
/// Words that explain, and a heading over a second card.
pub(super) const SOFT: f64 = 0.7;
pub(super) const HEADING: f64 = 0.8;
/// How strong the quiet grey is as a line.
pub(super) const LINE: f64 = 0.4;

/// The page's own margins: the block, and the column the open place is in.
fn block(window: Window) -> Rect {
    let wide = sizes::content(window.wide).min((window.wide * BLOCK.0).max(BLOCK.1).min(BLOCK.2));
    Rect::new((window.wide - wide) / 2.0, TOP, wide, 0.0)
}

pub(super) const fn beside(window: Window) -> bool {
    window.wide >= BESIDE
}

/// What keeps a row's words from the edge of its card.
pub(super) fn inset(scene: &Scene) -> f64 {
    if beside(scene.window) { 24.0 } else { 16.0 }
}

/// What stands at the far end of a row.
pub(super) enum End {
    Nothing,
    /// It goes somewhere.
    Onward,
    /// It opens and shuts what is under it, which is open or not.
    Fold(bool),
    /// It is the one chosen.
    Chosen,
    /// It is on, or off.
    Switch(bool),
    /// A button of its own, for a row that is not one.
    Button(String, Ask),
    /// A few answers side by side: the words, whether it is the one, and what a press does.
    Choice(Vec<(String, bool, Ask)>),
}

pub(super) struct Row {
    label: String,
    /// A small mark after the name.
    beside: Option<Glyph>,
    under: Option<String>,
    /// The line under the name is this moment's day, in the viewer's own language.
    day: Option<u64>,
    glyph: Option<Glyph>,
    /// Who the row is about: their letter, and the picture over it.
    face: Option<(String, String)>,
    /// One of a list to pick from, which is lower.
    pick: bool,
    ticked: bool,
    end: End,
    says: Option<String>,
    ask: Option<Ask>,
}

impl Row {
    pub(super) fn new(label: String, end: End, ask: Option<Ask>) -> Self {
        Self {
            label,
            beside: None,
            under: None,
            day: None,
            glyph: None,
            face: None,
            pick: false,
            ticked: matches!(end, End::Chosen),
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

    pub(super) fn pick(mut self) -> Self {
        self.pick = true;
        self
    }

    pub(super) fn saying(mut self, words: String) -> Self {
        self.says = Some(words);
        self
    }

    /// The room the far end takes: how wide, and how high.
    fn end_room(&self) -> (f64, f64) {
        let (wide, high) = match &self.end {
            End::Nothing | End::Chosen => (0.0, 0.0),
            // The arrow's own drawing stops short of its box, which hangs out by that.
            End::Onward => (20.0 - 4.0, 20.0),
            End::Fold(_) => (20.0, 20.0),
            End::Switch(_) => (44.0, 26.0),
            End::Button(words, _) => (small_wide(words), 36.0),
            End::Choice(answers) => (
                answers
                    .iter()
                    .map(|(words, ..)| answer_wide(words))
                    .sum::<f64>()
                    + 8.0,
                44.0,
            ),
        };
        if !self.ticked {
            (wide, high)
        } else if wide > 0.0 {
            (wide + GAP + ICON, high.max(ICON))
        } else {
            (ICON, ICON)
        }
    }
}

pub(super) fn small_wide(words: &str) -> f64 {
    wide_of(words, 14.0, 500) + 32.0
}

fn answer_wide(words: &str) -> f64 {
    small_wide(words).max(84.0)
}

/// One thing in a card.
pub(super) enum Item<'a> {
    Row(Row),
    /// The question before something, in the place it was asked from.
    Confirm {
        prompt: &'static str,
        /// What the button that goes on says.
        label: &'static str,
        /// It cannot be taken back.
        grave: bool,
        yes: Ask,
        no: Ask,
    },
    /// What came of the row above it, or what went wrong with it.
    Note(String, Ink),
    /// The way to one more profile.
    Add,
    /// Which profile moves, and to whom.
    Transfer,
    /// What a row above it opened. It draws itself from the top of the box and says how high it is.
    Opened(DrawOpened<'a>),
}

type DrawOpened<'a> = Box<dyn FnOnce(&mut Scene, Rect) -> f64 + 'a>;

impl From<Row> for Item<'_> {
    fn from(row: Row) -> Self {
        Self::Row(row)
    }
}

/// Things that belong together, inside one line, with a hairline between each two. Leaves `y` at the
/// foot of the card.
pub(super) fn card(
    surface: &Surface,
    scene: &mut Scene,
    x: f64,
    wide: f64,
    y: &mut f64,
    items: Vec<Item<'_>>,
) {
    if items.is_empty() {
        return;
    }
    let (top, frame) = (*y, scene.parts.len());
    scene.add(Part::plate(
        Rect::new(x, top, wide, 0.0),
        Ink::Background,
        Corner::Card,
    ));
    let side = inset(scene);
    for (place, item) in items.into_iter().enumerate() {
        if place > 0 && !matches!(item, Item::Note(..) | Item::Opened(_)) {
            scene.add(
                Part::plate(
                    Rect::new(x + side, *y, wide - 2.0 * side, 1.0),
                    Ink::Quiet,
                    Corner::Square,
                )
                .opacity(LINE),
            );
        }
        let at = Rect::new(x, *y, wide, 0.0);
        *y += match item {
            Item::Row(row) => row_at(scene, at, row),
            Item::Confirm {
                prompt,
                label,
                grave,
                yes,
                no,
            } => confirm_at(surface, scene, at, (prompt, label, grave), yes, no),
            Item::Note(words, ink) => note_at(scene, at, words, ink),
            Item::Add => add_at(surface, scene, at),
            Item::Transfer => transfer_at(surface, scene, at),
            Item::Opened(draw) => draw(scene, at),
        };
    }
    scene.parts[frame] = Part::plate(
        Rect::new(x, top, wide, *y - top),
        Ink::Background,
        Corner::Card,
    )
    .opacity(0.0)
    .border(Ink::Quiet, LINE, 1.0);
}

/// Rows alone on a card, and what is under it.
pub(super) fn group(
    surface: &Surface,
    scene: &mut Scene,
    x: f64,
    wide: f64,
    y: &mut f64,
    rows: Vec<Row>,
) {
    if rows.is_empty() {
        return;
    }
    let items = rows.into_iter().map(Item::from).collect();
    card(surface, scene, x, wide, y, items);
    *y += BETWEEN;
}

/// How many lines these words take in a column this wide.
pub(super) fn lines(words: &str, size: f64, weight: u16, wide: f64) -> f64 {
    lines_of(words, size, weight, wide, usize::MAX) as f64
}

/// Words that wrap, on lines this high. Returns how high they are together.
pub(super) fn wrapped(
    scene: &mut Scene,
    at: Rect,
    words: String,
    (size, line, weight): (f64, f64, u16),
    alpha: f64,
) -> f64 {
    let high = line * lines(&words, size, weight, at.wide);
    scene.add(
        Part::words(
            Rect::new(at.x, at.y, at.wide, high),
            Ink::Text,
            words,
            size,
            weight,
        )
        .leading(line)
        .opacity(alpha),
    );
    high
}

/// A row, at the top of `at`. Returns how high it is.
fn row_at(scene: &mut Scene, at: Rect, row: Row) -> f64 {
    let side = inset(scene);
    let (air, least) = if row.pick {
        (PICK_AIR, PICK)
    } else {
        (ROW_AIR, ROW)
    };
    let picture = if row.face.is_some() { FACE } else { ICON };
    let room = if row.face.is_some() || row.glyph.is_some() {
        picture + GAP
    } else {
        0.0
    };
    let text_x = at.x + side + room;
    let (end_wide, end_high) = row.end_room();
    // A few answers do not fit beside their question in a narrow window, so they go under it.
    let below = matches!(row.end, End::Choice(_)) && scene.window.wide < 600.0;
    let taken = if end_wide > 0.0 && !below {
        end_wide + GAP
    } else {
        0.0
    };
    let words_wide = (at.right() - side - taken - text_x).max(40.0);
    let mark_room = if row.beside.is_some() { 24.0 } else { 0.0 };
    let name_high = NAME.1 * lines(&row.label, NAME.0, 500, words_wide - mark_room);
    let under_high = match (&row.under, row.day) {
        (Some(words), _) => UNDER_GAP + UNDER.1 * lines(words, UNDER.0, 400, words_wide),
        (None, Some(_)) => UNDER_GAP + UNDER.1,
        (None, None) => 0.0,
    };
    let text_high = name_high + under_high;
    let mut inside = text_high.max(if room > 0.0 { picture } else { 0.0 });
    if !below {
        inside = inside.max(end_high);
    }
    let first = (inside + 2.0 * air).max(least);
    let high = if below { first + GAP + end_high } else { first };
    let middle = at.y + first / 2.0;

    if let Some(ask) = row.ask {
        let says = row.says.clone().unwrap_or_else(|| row.label.clone());
        scene.add(
            Part::plate(
                Rect::new(at.x, at.y, at.wide, high),
                Ink::Text,
                Corner::Card,
            )
            .opacity(0.0)
            .touched(Touch::Does(ask))
            .saying(says),
        );
    }
    if let Some(glyph) = row.glyph {
        scene.add(Part::glyph(
            Rect::new(at.x + side, middle - ICON / 2.0, ICON, ICON),
            Ink::Text,
            glyph,
        ));
    }
    if let Some((letter, picture)) = row.face {
        face_at(
            scene,
            Rect::new(at.x + side, middle - FACE / 2.0, FACE, FACE),
            letter,
            picture,
        );
    }
    let top = middle - text_high / 2.0;
    if let Some(mark) = row.beside {
        let after = wide_of(&row.label, NAME.0, 500).min(words_wide - mark_room);
        scene.add(Part::glyph(
            Rect::new(
                text_x + after + 8.0,
                top + (NAME.1 - 16.0) / 2.0,
                16.0,
                16.0,
            ),
            Ink::Muted,
            mark,
        ));
    }
    wrapped(
        scene,
        Rect::new(text_x, top, words_wide - mark_room, 0.0),
        row.label,
        (NAME.0, NAME.1, 500),
        1.0,
    );
    let under = Rect::new(text_x, top + name_high + UNDER_GAP, words_wide, UNDER.1);
    if let Some(words) = row.under {
        wrapped(scene, under, words, (UNDER.0, UNDER.1, 400), SOFT);
    } else if let Some(moment) = row.day {
        let formatted = Surface::format_iso_day(&day_of(moment));
        if !formatted.is_empty() {
            scene.add(
                Part::words(under, Ink::Text, formatted, UNDER.0, 400)
                    .on_day(&moment.to_string())
                    .opacity(SOFT),
            );
        }
    }
    let mut right = at.right() - side;
    let end_y = if below {
        at.y + first - air + GAP
    } else {
        middle - end_high / 2.0
    };
    match row.end {
        End::Nothing | End::Chosen => {}
        End::Onward => {
            scene.add(Part::glyph(
                Rect::new(right + 4.0 - 20.0, middle - 10.0, 20.0, 20.0),
                Ink::Text,
                Glyph::ChevronRight,
            ));
            right -= 16.0 + GAP;
        }
        End::Fold(open) => {
            let mut mark = Part::glyph(
                Rect::new(right - 20.0, middle - 10.0, 20.0, 20.0),
                Ink::Text,
                Glyph::ChevronDown,
            );
            mark.turn = if open { 180.0 } else { 0.0 };
            scene.add(mark);
        }
        End::Switch(on) => switch(
            scene,
            Rect::new(right - 44.0, middle - 13.0, 44.0, 26.0),
            on,
        ),
        End::Button(words, ask) => {
            let button = Rect::new(right - end_wide, middle - 18.0, end_wide, 36.0);
            scene.add(
                Part::plate(button, Ink::Quiet, Corner::Button)
                    .opacity(LINE)
                    .touched(Touch::Does(ask))
                    .saying(words.clone()),
            );
            scene.add(Part::words(button, Ink::Text, words, 14.0, 500).middle());
        }
        End::Choice(answers) => {
            let track = if below {
                Rect::new(at.x + side, end_y, at.wide - 2.0 * side, 44.0)
            } else {
                Rect::new(right - end_wide, end_y, end_wide, 44.0)
            };
            scene.add(Part::plate(track, Ink::Text, Corner::Button).opacity(0.10));
            let each = (track.wide - 8.0) / answers.len().max(1) as f64;
            let mut x = track.x + 4.0;
            for (words, on, ask) in answers {
                let wide = if below { each } else { answer_wide(&words) };
                let button = Rect::new(x, track.y + 4.0, wide, 36.0);
                scene.add(
                    Part::plate(button, Ink::Text, Corner::Button)
                        .opacity(if on { 1.0 } else { 0.0 })
                        .touched(Touch::Does(ask))
                        .saying(format!("{}: {words}", scene_label(&row.says, &words))),
                );
                let ink = if on { Ink::Background } else { Ink::Text };
                scene.add(Part::words(button, ink, words, 14.0, 500).middle());
                x += wide;
            }
        }
    }
    if row.ticked {
        scene.add(Part::glyph(
            Rect::new(right - ICON, middle - ICON / 2.0, ICON, ICON),
            Ink::Text,
            Glyph::Check,
        ));
    }
    high
}

/// The question an answer belongs to, for a reader who hears one answer at a time.
fn scene_label<'a>(question: &'a Option<String>, answer: &'a str) -> &'a str {
    question.as_deref().unwrap_or(answer)
}

fn face_at(scene: &mut Scene, at: Rect, letter: String, picture: String) {
    scene.add(Part::plate(at, Ink::Accent, Corner::Face));
    scene.add(Part::words(at, Ink::AccentText, letter, 18.0, 600).middle());
    scene.add(Part::picture(at, Corner::Face, picture));
}

pub(super) fn switch(scene: &mut Scene, track: Rect, on: bool) {
    let (ink, alpha) = if on {
        (Ink::Accent, 1.0)
    } else {
        (Ink::Text, 0.24)
    };
    scene.add(Part::plate(track, ink, Corner::Button).opacity(alpha));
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
}

/// Two buttons side by side: what goes on, and the way out.
fn two(
    surface: &Surface,
    scene: &mut Scene,
    (x, y): (f64, f64),
    (label, ink, on): (&str, Ink, Ink),
    yes: Ask,
    no: Ask,
) {
    let mut x = x;
    for (key, ink, on, alpha, ask) in [
        (label, ink, on, 1.0, yes),
        ("common.cancel", Ink::Text, Ink::Text, 0.14, no),
    ] {
        let words = surface.text(key);
        let at = Rect::new(x, y, (wide_of(&words, 14.0, 600) + 40.0).max(120.0), 40.0);
        scene.add(
            Part::plate(at, ink, Corner::Button)
                .opacity(alpha)
                .touched(Touch::Does(ask))
                .saying(words.clone()),
        );
        scene.add(Part::words(at, on, words, 14.0, 600).middle());
        x = at.right() + 12.0;
    }
}

/// The question itself. A question that names a television has a second form for every other device,
/// under the same label with `_here` after it, and that one is asked wherever this server has it.
fn asked(surface: &Surface, prompt: &str) -> String {
    surface
        .maybe_text(&format!("{prompt}_here"))
        .unwrap_or_else(|| surface.text(prompt))
}

fn confirm_at(
    surface: &Surface,
    scene: &mut Scene,
    at: Rect,
    (prompt, label, grave): (&str, &str, bool),
    yes: Ask,
    no: Ask,
) -> f64 {
    let side = inset(scene);
    let line = Rect::new(at.x + side, at.y + 24.0, at.wide - 2.0 * side, 0.0);
    let words = wrapped(scene, line, asked(surface, prompt), (16.0, 24.0, 500), 1.0);
    let (ink, on) = if grave {
        (Ink::Join, Ink::JoinText)
    } else {
        (Ink::Text, Ink::Background)
    };
    let foot = 24.0 + words + 16.0;
    two(
        surface,
        scene,
        (line.x, at.y + foot),
        (label, ink, on),
        yes,
        no,
    );
    foot + 40.0 + 24.0
}

fn note_at(scene: &mut Scene, at: Rect, words: String, ink: Ink) -> f64 {
    let x = at.x + 64.0;
    let wide = at.right() - 24.0 - x;
    let high = UNDER.1 * lines(&words, UNDER.0, 400, wide);
    scene.add(
        Part::words(
            Rect::new(x, at.y - 12.0, wide, high),
            ink,
            words,
            UNDER.0,
            400,
        )
        .leading(UNDER.1)
        .opacity(if ink == Ink::Text { SOFT } else { 1.0 }),
    );
    high + 24.0 - 12.0
}

fn add_at(surface: &Surface, scene: &mut Scene, at: Rect) -> f64 {
    let side = inset(scene);
    let button = Rect::new(at.x + side, at.y + 24.0, at.wide - 2.0 * side, 48.0);
    let words = surface.text("profile.add");
    scene.add(
        Part::plate(button, Ink::Text, Corner::Button)
            .opacity(0.14)
            .touched(Touch::Does(Ask::Local(LocalMove::Settings(
                SettingsMove::AddProfile,
            ))))
            .saying(words.clone()),
    );
    scene.add(Part::words(button, Ink::Text, words, 16.0, 600).middle());
    let help = surface.text("profile.add.help");
    let high = UNDER.1 * lines(&help, UNDER.0, 400, button.wide);
    scene.add(
        Part::words(
            Rect::new(button.x, button.bottom() + 12.0, button.wide, high),
            Ink::Text,
            help,
            UNDER.0,
            400,
        )
        .middle()
        .leading(UNDER.1)
        .opacity(SOFT),
    );
    24.0 + 48.0 + 12.0 + high + 24.0
}

fn transfer_at(surface: &Surface, scene: &mut Scene, at: Rect) -> f64 {
    let side = inset(scene);
    let (x, wide) = (at.x + side, at.wide - 2.0 * side);
    let mut y = at.y + 24.0;
    y += wrapped(
        scene,
        Rect::new(x, y, wide, 0.0),
        surface.text("profiles.choose"),
        (UNDER.0, UNDER.1, 400),
        SOFT,
    ) + 8.0;
    let chosen = surface.moving_from().map(|profile| profile.id.clone());
    for (nth, (place, profile)) in transferable(&surface.profiles).into_iter().enumerate() {
        y += if nth > 0 { 4.0 } else { 0.0 };
        let row = Rect::new(x - 12.0, y, wide + 24.0, 56.0);
        scene.add(
            Part::plate(row, Ink::Text, Corner::Card)
                .opacity(0.0)
                .touched(Touch::Does(Ask::Local(LocalMove::Settings(
                    SettingsMove::MoveFrom(profile.id.clone()),
                ))))
                .saying(profile.name.clone()),
        );
        face_at(
            scene,
            Rect::new(x, y + 8.0, FACE, FACE),
            gate::letter(&profile.name),
            gate::wears(place, profile),
        );
        scene.add(Part::words(
            Rect::new(x + FACE + GAP, y, wide - FACE - 2.0 * GAP - ICON, 56.0),
            Ink::Text,
            profile.name.clone(),
            16.0,
            500,
        ));
        if chosen.as_ref() == Some(&profile.id) {
            scene.add(Part::glyph(
                Rect::new(x + wide - ICON, y + 16.0, ICON, ICON),
                Ink::Text,
                Glyph::Check,
            ));
        }
        y += row.high;
    }
    y += 24.0;
    door::entry(
        surface,
        scene,
        Rect::new(x, y, wide, door::FIELD_HIGH),
        Field::TransferEmail,
        "settings.transfer.email",
    );
    y += door::FIELD_HIGH;
    if let Some(label) = &surface.held.move_trouble {
        y += 12.0;
        y += trouble(surface, scene, Rect::new(x, y, wide, 0.0), label);
    }
    y += 16.0;
    two(
        surface,
        scene,
        (x, y),
        ("common.next", Ink::Text, Ink::Background),
        Ask::Local(LocalMove::Settings(SettingsMove::MoveNext)),
        Ask::Local(LocalMove::Settings(SettingsMove::MoveShut)),
    );
    y + 40.0 + 24.0 - at.y
}

fn trouble(surface: &Surface, scene: &mut Scene, at: Rect, label: &str) -> f64 {
    let words = refusal(surface, label);
    let high = UNDER.1 * lines(&words, UNDER.0, 400, at.wide);
    scene.add(
        Part::words(
            Rect::new(at.x, at.y, at.wide, high),
            Ink::Join,
            words,
            UNDER.0,
            400,
        )
        .leading(UNDER.1),
    );
    high
}

/// The words for a refusal: the server's label where this language has words for it, else the general
/// ones.
fn refusal(surface: &Surface, label: &str) -> String {
    surface
        .maybe_text(label)
        .unwrap_or_else(|| surface.text(FAILED))
}

/// What the server wants before it goes on: who is asking. The card is the one a new profile has.
fn step_up_modal(surface: &Surface, scene: &mut Scene) {
    let window = scene.window;
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, window.wide, window.high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.72)
        .touched(Touch::Does(Ask::Local(LocalMove::StepUpCancel)))
        .saying(surface.text("common.cancel")),
    );
    let gap = 16.0;
    let inside = sizes::content(window.wide).min(480.0) - 2.0 * gate::CARD_PAD;
    let title = surface.text("settings.confirm_identity");
    let title_high = 36.0 * lines(&title, 24.0, 600, inside);
    let wrong = surface.step_up_error.then(|| {
        surface.text(if surface.step_up_use_code {
            "error.code"
        } else {
            "error.sign_in"
        })
    });
    let wrong_high = wrong
        .as_deref()
        .map_or(0.0, |words| gate::wrong_high(words, inside));
    let wrong_room = if wrong.is_some() {
        wrong_high + gap
    } else {
        0.0
    };
    let high = 2.0 * gate::CARD_PAD
        + title_high
        + door::FIELD_HIGH
        + wrong_room
        + 48.0
        + 4.0
        + 24.0
        + 3.0 * gap;
    let at = gate::middle_card(scene, 480.0, high);
    let (x, mut y) = (at.x, at.y);
    scene.add(
        Part::words(
            Rect::new(x, y, inside, title_high),
            Ink::Text,
            title,
            24.0,
            600,
        )
        .leading(36.0),
    );
    y += title_high + gap;
    let (field, label) = if surface.step_up_use_code {
        (Field::StepUpCode, "signin.code")
    } else {
        (Field::StepUpPassword, "signin.password")
    };
    door::entry(
        surface,
        scene,
        Rect::new(x, y, inside, door::FIELD_HIGH),
        field,
        label,
    );
    y += door::FIELD_HIGH + gap;
    if let Some(words) = wrong {
        gate::say_wrong(scene, Rect::new(x, y, inside, wrong_high), words);
        y += wrong_room;
    }
    gate::answers(
        surface,
        scene,
        Rect::new(x, y, inside, 48.0),
        Ask::Local(LocalMove::StepUpSubmit),
        Ask::Local(LocalMove::StepUpCancel),
    );
    y += 48.0 + gap + 4.0;
    let other = surface.text(if surface.step_up_use_code {
        "signin.use_password"
    } else {
        "signin.use_code"
    });
    let other_wide = wide_of(&other, 16.0, 500) + 4.0;
    let link = Rect::new(x + (inside - other_wide) / 2.0, y, other_wide, 24.0);
    scene.add(
        Part::words(link, Ink::Text, other.clone(), 16.0, 500)
            .middle()
            .touched(Touch::Does(Ask::Local(LocalMove::StepUpToggleCode)))
            .saying(other),
    );
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let _ = body(surface, scene);
}

/// What stands over the page and its bar.
pub(super) fn draw_over(surface: &Surface, scene: &mut Scene) {
    if surface.active_profile_is_adult() && surface.step_up_open {
        step_up_modal(surface, scene);
    }
}

/// One line of the menu. The open one is in full white and heavier, which is all that marks it.
fn menu_line(scene: &mut Scene, at: Rect, line: (Glyph, &str), open: Option<bool>, ask: Ask) {
    let (glyph, words) = line;
    // The way back is smaller than the places and as white as the open one.
    let (size, weight, alpha) = match open {
        None => (14.0, 500, 1.0),
        Some(true) => (16.0, 700, 1.0),
        Some(false) => (16.0, 500, SOFT),
    };
    scene.add(
        Part::plate(at, Ink::Text, Corner::Field)
            .opacity(0.0)
            .touched(Touch::Does(ask))
            .saying(words),
    );
    let mut x = at.x + 12.0;
    if beside(scene.window) || open.is_none() {
        scene.add(
            Part::glyph(
                Rect::new(x, at.y + (at.high - ICON) / 2.0, ICON, ICON),
                Ink::Text,
                glyph,
            )
            .opacity(alpha),
        );
        x += ICON + 12.0;
    }
    if beside(scene.window) || open.is_some() {
        scene.add(
            Part::words(
                Rect::new(x, at.y, at.right() - 12.0 - x, at.high),
                Ink::Text,
                words,
                size,
                weight,
            )
            .opacity(alpha),
        );
    }
}

/// The menu, and the open place beside it. Returns where the lower of the two ends.
fn body(surface: &Surface, scene: &mut Scene) -> f64 {
    let window = scene.window;
    let block = block(window);
    let open = open_place(surface);
    let shown = SettingsTab::shown(surface.signed_in(), surface.active_profile_is_adult());
    let back = surface.text("common.back");
    let leave = Ask::Local(LocalMove::LeavePage);
    if !beside(window) {
        let mut x = block.x - 12.0;
        let y = 88.0 + 4.0 - surface.down;
        menu_line(
            scene,
            Rect::new(x, y, 48.0, 40.0),
            (Glyph::Back, &back),
            None,
            leave,
        );
        x += 52.0;
        for place in shown {
            let words = surface.text(place.label());
            let weight = if *place == open { 700 } else { 500 };
            let wide = wide_of(&words, 16.0, weight) + 26.0;
            // A place past the edge of a narrow window is reached from the first page's rows.
            if x + wide > window.wide {
                break;
            }
            menu_line(
                scene,
                Rect::new(x, y, wide, 40.0),
                (place.mark(), &words),
                Some(*place == open),
                Ask::Local(LocalMove::SettingsTab(*place)),
            );
            x += wide + 4.0;
        }
        return place(surface, scene, open, block, y + 40.0 + 4.0 + 16.0);
    }
    let menu = block.wide * MENU;
    let page = Rect::new(
        block.x + menu + BETWEEN,
        block.y,
        block.wide - menu - BETWEEN,
        0.0,
    );
    let foot = place(surface, scene, open, page, block.y - surface.down);
    // The menu stays where it is while the page beside it moves.
    let mut y = block.y;
    menu_line(
        scene,
        Rect::new(block.x, y, menu, 40.0),
        (Glyph::Back, &back),
        None,
        leave,
    );
    y += 40.0 + 16.0 + 8.0;
    for place in shown {
        menu_line(
            scene,
            Rect::new(block.x, y, menu, 40.0),
            (place.mark(), &surface.text(place.label())),
            Some(*place == open),
            Ask::Local(LocalMove::SettingsTab(*place)),
        );
        y += 48.0;
    }
    foot.max(y - 8.0 - surface.down)
}

/// The name of a page, and what is under it. Returns how high they are.
pub(super) fn heading(scene: &mut Scene, page: Rect, top: f64, words: String) -> f64 {
    let (size, line) = if beside(scene.window) {
        (40.0, 51.0)
    } else {
        (30.0, 38.0)
    };
    let high = line * lines(&words, size, 700, page.wide);
    scene.add(
        Part::words(
            Rect::new(page.x, top, page.wide, high),
            Ink::Text,
            words,
            size,
            700,
        )
        .leading(line)
        .displayed(),
    );
    high + 16.0
}

/// One open place: its name, and its cards. Returns where it ends.
fn place(surface: &Surface, scene: &mut Scene, open: SettingsTab, page: Rect, top: f64) -> f64 {
    let mut y = top + heading(scene, page, top, surface.text(open.label()));
    let (x, wide) = (page.x, page.wide);
    match open {
        SettingsTab::Account => account(surface, scene, x, wide, &mut y),
        SettingsTab::Devices => devices(surface, scene, x, wide, &mut y),
        SettingsTab::Profiles => profiles(surface, scene, x, wide, &mut y),
        SettingsTab::Playback => playback(surface, scene, x, wide, &mut y),
        SettingsTab::Languages => languages(surface, scene, x, wide, &mut y),
        SettingsTab::Subtitles => subtitles(surface, scene, x, wide, &mut y),
        SettingsTab::Privacy => privacy(surface, scene, x, wide, &mut y),
    }
    y
}

fn confirm(prompt: &'static str, grave: bool) -> Item<'static> {
    Item::Confirm {
        prompt,
        label: "common.done",
        grave,
        yes: Ask::Local(LocalMove::ConfirmProceed),
        no: Ask::Local(LocalMove::ConfirmCancel),
    }
}

fn asking(action: ConfirmAction) -> Option<Ask> {
    Some(Ask::Local(LocalMove::AskConfirm(action)))
}

/// The way to a television's code, which two places have.
fn tv_row(surface: &Surface) -> Row {
    Row::new(
        surface.text("settings.pair_tv"),
        End::Onward,
        Some(Ask::Go(address::ACTIVATE.to_owned())),
    )
    .glyph(Glyph::Screen)
}

fn account(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let name = surface
        .held
        .account
        .as_ref()
        .map(|held| format!("{} {}", held.first_name, held.last_name))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty());
    let email = surface
        .session
        .as_ref()
        .and_then(|session| session.email.clone())
        .unwrap_or_default();
    let mut rows: Vec<Item> = Vec::new();
    if let Some(name) = name {
        let row = Row::new(surface.text("settings.account_name"), End::Nothing, None);
        rows.push(row.under(name).glyph(Glyph::Person).into());
    }
    let row = Row::new(surface.text("settings.account_email"), End::Nothing, None);
    rows.push(row.under(email).glyph(Glyph::Mail).into());
    card(surface, scene, x, wide, y, rows);

    *y += 32.0;
    scene.add(
        Part::words(
            Rect::new(x, *y, wide, 27.0),
            Ink::Text,
            surface.text("settings.title"),
            18.0,
            400,
        )
        .opacity(HEADING),
    );
    *y += 27.0 + 16.0;
    let mut rows = vec![tv_row(surface).into()];
    for to in [
        SettingsTab::Devices,
        SettingsTab::Profiles,
        SettingsTab::Privacy,
    ] {
        let ask = Ask::Local(LocalMove::SettingsTab(to));
        rows.push(
            Row::new(surface.text(to.label()), End::Onward, Some(ask))
                .glyph(to.mark())
                .into(),
        );
    }
    card(surface, scene, x, wide, y, rows);

    *y += 24.0;
    if surface.confirm_action == Some(ConfirmAction::DeleteAccount) {
        let ask = vec![confirm("settings.delete_account.ask", true)];
        card(surface, scene, x, wide, y, ask);
        return;
    }
    let words = surface.text("settings.delete_account");
    let at = Rect::new(x, *y, (wide_of(&words, 18.0, 500) + 33.0).min(wide), 48.0);
    scene.add(
        Part::plate(at, Ink::Join, Corner::Field)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(LocalMove::AskConfirm(
                ConfirmAction::DeleteAccount,
            ))))
            .saying(words.clone()),
    );
    scene.add(Part::words(
        Rect::new(at.x + 16.0, at.y, at.wide - 32.0, at.high),
        Ink::Join,
        words,
        18.0,
        500,
    ));
    *y = at.bottom();
}

/// What a signed in device is called: the name it gave, else the word for a device, else the
/// brand's. A session opened by a password has an app's code for a name, which a viewer would not
/// know a device by, and the server states no kind for a listed one. The one in hand can say what it
/// is, as the browser and the Mac app do.
fn device_name(surface: &Surface, device: &DeviceSession) -> String {
    let given = device.name.trim();
    if !given.is_empty() && !["web", "apple", "desktop", "android", "tv"].contains(&given) {
        return given.to_owned();
    }
    device
        .current
        .then(|| system_name(std::env::consts::OS))
        .flatten()
        .map_or_else(|| surface.text("help.device"), str::to_owned)
}

/// The system this program runs on, by the name its own maker gives it.
fn system_name(os: &str) -> Option<&'static str> {
    match os {
        "macos" => Some("Mac"),
        "windows" => Some("Windows"),
        "linux" => Some("Linux"),
        _ => None,
    }
}

fn devices(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    if surface.devices.is_empty() {
        let words = surface.text(if surface.held.devices_failed {
            FAILED
        } else {
            "say.loading"
        });
        let line = Rect::new(x, *y, wide, 0.0);
        *y += wrapped(scene, line, words, (UNDER.0, UNDER.1, 400), SOFT);
    }
    let rows = surface
        .devices
        .iter()
        .map(|device| {
            let gone = ConfirmAction::RemoveDevice(device.id.clone());
            if surface.confirm_action.as_ref() == Some(&gone) {
                return confirm("settings.device_remove.ask", false);
            }
            let end = if device.current {
                End::Chosen
            } else {
                End::Button(
                    surface.text("settings.device_remove"),
                    Ask::Local(LocalMove::AskConfirm(gone)),
                )
            };
            let mut row = Row::new(device_name(surface, device), end, None).glyph(Glyph::Device);
            row.day = (device.last_seen_ms > 0).then_some(device.last_seen_ms);
            row.into()
        })
        .collect();
    card(surface, scene, x, wide, y, rows);
    *y += BETWEEN;
    let mut rows = vec![tv_row(surface).into()];
    let mut leave = |label: &str, prompt, action: ConfirmAction| {
        rows.push(if surface.confirm_action.as_ref() == Some(&action) {
            confirm(prompt, false)
        } else {
            Row::new(surface.text(label), End::Onward, asking(action))
                .glyph(Glyph::Leave)
                .into()
        });
    };
    if surface.devices.iter().any(|device| !device.current) {
        leave(
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            ConfirmAction::RemoveOtherDevices,
        );
    }
    leave(
        "settings.sign_out_everywhere",
        "settings.sign_out_everywhere.ask",
        ConfirmAction::SignOutEverywhere,
    );
    card(surface, scene, x, wide, y, rows);
}

fn profiles(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let watching = surface.session.as_ref().and_then(|s| s.profile.as_deref());
    let mut rows: Vec<Item> = Vec::new();
    for (place, profile) in surface.profiles.iter().enumerate() {
        let ask = LocalMove::Settings(SettingsMove::OpenProfile(profile.id.clone()));
        let mut row = Row::new(profile.name.clone(), End::Onward, Some(Ask::Local(ask)))
            .face(gate::letter(&profile.name), gate::wears(place, profile));
        if profile.kids {
            row = row.under(surface.text("profile.age.kids"));
        }
        row.beside = profile.has_pin.then_some(Glyph::Lock);
        row.ticked = watching == Some(profile.id.as_str());
        rows.push(row.into());
    }
    if surface.may_add_profile() {
        rows.push(Item::Add);
    }
    card(surface, scene, x, wide, y, rows);
}

fn playback(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let switch = |key: &str, glyph: Glyph, on: bool, ask: LocalMove| -> Item<'static> {
        let label = surface.text(key);
        let state = surface.text(if on { "settings.on" } else { "settings.off" });
        // A switch is a colour and a side. A reader is told which.
        let says = format!("{label}: {state}");
        Row::new(label, End::Switch(on), Some(Ask::Local(ask)))
            .glyph(glyph)
            .saying(says)
            .into()
    };
    let rows = vec![
        switch(
            "settings.autoplay_next",
            Glyph::Next,
            surface.autoplay_next,
            LocalMove::ToggleAutoplayNext,
        ),
        switch(
            "settings.autoplay_previews",
            Glyph::Preview,
            surface.autoplay_previews,
            LocalMove::ToggleAutoplayPreviews,
        ),
    ];
    card(surface, scene, x, wide, y, rows);
}

fn languages(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let rows = surface
        .held
        .languages
        .iter()
        .map(|language| {
            let end = if surface.lang() == language.code {
                End::Chosen
            } else {
                End::Nothing
            };
            let ask = Ask::Local(LocalMove::Speak(language.code.clone()));
            Row::new(language.name.clone(), end, Some(ask))
                .pick()
                .into()
        })
        .collect();
    card(surface, scene, x, wide, y, rows);
}

/// A row of a few answers, one of them chosen.
fn choice(
    surface: &Surface,
    glyph: Glyph,
    label: &str,
    answers: Vec<(&str, bool, SettingsMove)>,
) -> Row {
    let answers = answers
        .into_iter()
        .map(|(key, on, ask)| {
            let ask = Ask::Local(LocalMove::Settings(ask));
            (surface.text(key), on, ask)
        })
        .collect();
    let label = surface.text(label);
    Row::new(label.clone(), End::Choice(answers), None)
        .glyph(glyph)
        .saying(label)
}

fn subtitles(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let now = surface.held.caption;
    let sample = Rect::new(x, *y, wide, 180.0);
    scene.add(Part::plate(sample, Ink::Background, Corner::Card).border(Ink::Quiet, LINE, 1.0));
    scene.add(Part::scrim(
        Rect::new(
            sample.x + 1.0,
            sample.y + 1.0,
            sample.wide - 2.0,
            sample.high - 2.0,
        ),
        Ink::Raised,
        Corner::Card,
        ScrimDir::TopToBottom,
        1.0,
        0.0,
    ));
    let words = surface.text("settings.subtitle_preview");
    let size = [18.0, 24.0, 32.0][now.size];
    let (box_wide, box_high) = (
        wide_of(&words, size, 600) + 24.0,
        (size * 1.3).round() + 8.0,
    );
    let behind = Rect::new(
        sample.x + (sample.wide - box_wide) / 2.0,
        sample.y + (sample.high - box_high) / 2.0,
        box_wide,
        box_high,
    );
    if now.ground == 1 {
        scene.add(Part::plate(behind, Ink::Black, Corner::Face).opacity(0.9));
    }
    let ink = if now.colour == 1 {
        Ink::Yellow
    } else {
        Ink::Text
    };
    scene.add(Part::words(behind, ink, words, size, 600).middle());
    *y = sample.bottom() + BETWEEN;

    let pick = |answers: &[(&'static str, &'static str)],
                chosen: usize,
                change: fn(&mut Caption, usize)| {
        answers
            .iter()
            .enumerate()
            .map(|(at, (_, label))| {
                let mut next = now;
                change(&mut next, at);
                (*label, at == chosen, SettingsMove::Caption(next))
            })
            .collect()
    };
    let rows = vec![
        choice(
            surface,
            Glyph::Subtitles,
            "settings.subtitle_size",
            pick(&SIZES, now.size, |caption, at| caption.size = at),
        )
        .into(),
        choice(
            surface,
            Glyph::Edit,
            "settings.subtitle_color",
            pick(&COLOURS, now.colour, |caption, at| caption.colour = at),
        )
        .into(),
        choice(
            surface,
            Glyph::Screen,
            "settings.subtitle_background",
            pick(&GROUNDS, now.ground, |caption, at| caption.ground = at),
        )
        .into(),
    ];
    card(surface, scene, x, wide, y, rows);
}

fn privacy(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let held = &surface.held;
    let adult = surface.active_profile_is_adult();
    let to = |ask: SettingsMove| Some(Ask::Local(LocalMove::Settings(ask)));
    let wrong = |label: &Option<String>| {
        label
            .as_ref()
            .map(|label| Item::Note(refusal(surface, label), Ink::Join))
    };
    let personal = choice(
        surface,
        Glyph::Star,
        "settings.personal",
        vec![
            (
                "settings.on",
                held.personal == Some(true),
                SettingsMove::Personal(true),
            ),
            (
                "settings.off",
                held.personal == Some(false),
                SettingsMove::Personal(false),
            ),
        ],
    );
    let mut rows: Vec<Item> = vec![
        personal
            .under(surface.text("settings.personal.help"))
            .into(),
    ];
    rows.extend(wrong(&held.personal_trouble));
    if adult {
        rows.push(
            Row::new(
                surface.text("settings.export"),
                End::Onward,
                to(SettingsMove::Export).filter(|_| !held.exporting),
            )
            .under(surface.text("settings.export.help"))
            .glyph(Glyph::Download)
            .into(),
        );
        if held.exported {
            let done = surface.text("settings.export.done");
            rows.push(Item::Note(done, Ink::Text));
        }
        rows.extend(wrong(&held.export_trouble));
    }
    if adult && !transferable(&surface.profiles).is_empty() {
        let shut = held.moving == Moving::Shut;
        let (end, ask) = if shut {
            (End::Onward, to(SettingsMove::MoveProfile))
        } else {
            (End::Nothing, None)
        };
        rows.push(
            Row::new(surface.text("settings.transfer"), end, ask)
                .under(surface.text("settings.transfer.help"))
                .glyph(Glyph::Transfer)
                .into(),
        );
        if surface.confirm_action == Some(ConfirmAction::Transfer) {
            rows.push(confirm("settings.transfer.ask", false));
        } else if !shut {
            rows.push(Item::Transfer);
        }
    }
    // Said even when the profile that moved was the last one that could.
    if held.moved {
        let done = surface.text("settings.transfer.done");
        rows.push(Item::Note(done, Ink::Text));
    }
    rows.push(
        if surface.confirm_action == Some(ConfirmAction::ClearHistory) {
            confirm("settings.clear_history.ask", false)
        } else {
            Row::new(
                surface.text("settings.clear_history"),
                End::Onward,
                asking(ConfirmAction::ClearHistory),
            )
            .glyph(Glyph::History)
            .into()
        },
    );
    if held.cleared {
        rows.push(Item::Note(surface.text("settings.cleared"), Ink::Text));
    }
    card(surface, scene, x, wide, y, rows);
}

#[cfg(test)]
mod tests {
    use contract::account::ProfileList;
    use contract::core_msg::{RouteTarget, SessionState, SessionView, Target, View};
    use contract::error::ErrorBody;
    use contract::screen::ScreenName;

    use super::super::Face;
    use super::super::reading::{english, on_the_wire, source};
    use super::super::tests::a_profile;
    use super::*;
    use crate::host::Turn;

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
                active: None,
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

        // The account is the first place. Delete it from there, and confirm.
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
        assert!(scene.says(&book["settings.playback"]));
        assert!(!scene.says(&book["settings.account"]));
        assert!(!scene.says(&book["profiles.manage"]));
        assert!(!scene.says(&book["settings.delete_account"]));
        assert!(!scene.says(&book["settings.devices"]));
        assert!(!scene.says(&book["settings.pair_tv"]));
        assert!(!scene.says(&book["settings.sign_out_everywhere"]));
        assert!(scene.outside().is_empty());
    }

    #[test]
    fn every_label_settings_names_is_in_the_strings_file() {
        let page = include_str!("settings.rs");
        let page = page.split("#[cfg(test)]").next().expect("the page");
        let book = english();
        let named: Vec<&str> = page
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|word| {
                [
                    "common.",
                    "error.",
                    "help.",
                    "profile.",
                    "profiles.",
                    "say.",
                    "settings.",
                    "signin.",
                ]
                .iter()
                .any(|family| word.starts_with(family))
            })
            .collect();
        assert!(named.len() > 40, "read only {} labels", named.len());
        for label in named {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// The web's style sheet says how these pages are laid out, and this file only repeats it.
    #[test]
    fn the_numbers_are_the_style_sheet_s() {
        let sheet = source("apps/web/style.css");
        let from = sheet
            .find(".settings-frame {")
            .expect("the block of these pages");
        let block = &sheet[from..];
        let block = &block[..block.find("/* No room beside the page").expect("its end")];
        for (said, here) in [
            (
                "max(77.5vw, 1000px), 1350px)",
                BLOCK == (0.775, 1000.0, 1350.0),
            ),
            ("grid-template-columns: 27.5%", MENU == 0.275),
            ("column-gap: 32px", BETWEEN == 32.0),
            ("padding-top: 104px", TOP == 104.0),
            (
                "gap: 16px; width: 100%; min-height: 80px; padding: 24px;",
                (GAP, ROW, ROW_AIR) == (16.0, 80.0, 24.0),
            ),
            (
                ".settings-pick { min-height: 60px; padding-block: 12px; }",
                (PICK, PICK_AIR) == (60.0, 12.0),
            ),
            (
                "font-size: 18px; font-weight: 500; line-height: 27px;",
                NAME == (18.0, 27.0),
            ),
            (
                "font-size: 14px; font-weight: 400; line-height: 21px;",
                UNDER == (14.0, 21.0),
            ),
            ("min-width: 0; display: grid; gap: 4px;", UNDER_GAP == 4.0),
            (
                "width: 40px; height: 40px; border-radius: var(--radius-face)",
                FACE == 40.0,
            ),
        ] {
            assert!(
                block.contains(said),
                "the style sheet no longer says {said}"
            );
            assert!(here, "this file differs from {said}");
        }
    }

    /// 77.5 % of the window between 1000 and 1350, and never past the page's own margins.
    #[test]
    fn the_block_follows_the_window() {
        for (window, wide) in [(960.0, 888.0), (1440.0, 1116.0), (1920.0, 1350.0)] {
            let at = block(Window::new(window, 900.0));
            assert_eq!(at.wide, wide, "{window}");
            assert_eq!(at.x, (window - wide) / 2.0);
        }
    }

    /// A row is 80 high, 100 with a line under its name and 88 with a face.
    #[test]
    fn rows_are_as_high_as_what_is_in_them() {
        let high = |row: Row| {
            let mut scene = Scene::new(Face::Browse, Window::new(1440.0, 900.0));
            row_at(&mut scene, Rect::new(300.0, 200.0, 777.0, 0.0), row)
        };
        let row = || Row::new("Email".to_owned(), End::Onward, None);
        assert_eq!(high(row().glyph(Glyph::Mail)), 80.0);
        assert_eq!(high(row().under("ada@example.test".to_owned())), 100.0);
        assert_eq!(high(row().face("A".to_owned(), String::new())), 88.0);
        assert_eq!(high(row().pick()), 60.0);
        // Two lines under a name are two lines more, and never cut short.
        assert_eq!(high(row().under("word ".repeat(30))), 121.0);
    }

    fn answered<T: core_rules::wire::Wired + serde::de::DeserializeOwned>(
        surface: &mut Surface,
        request: &str,
        status: u32,
        json: Option<&str>,
    ) -> Vec<Ask> {
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: request.to_owned(),
            status,
            elapsed_ms: 5,
            body: json.map(on_the_wire::<T>).unwrap_or_default(),
        });
        surface.apply(&turn)
    }

    fn paths(asks: &[Ask]) -> Vec<&str> {
        asks.iter()
            .filter_map(|ask| match ask {
                Ask::Read { path, .. } | Ask::Request { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The server may want a password before it lists the devices, so nobody who came to change a
    /// language is asked for one.
    #[test]
    fn devices_are_asked_for_when_their_place_is_opened() {
        let window = Window::new(1440.0, 900.0);
        let mut surface = settings_surface(false);
        assert!(!surface.devices_loaded);
        let asks = surface.press(window, &english()["settings.devices"]);
        assert_eq!(paths(&asks), ["/v1/devices"]);
        // One that has failed is not asked for again on every turn.
        let _ = answered::<ErrorBody>(&mut surface, "surface.devices.list", 500, None);
        assert!(surface.draw(window).says(&english()["problem-failed"]));
        assert!(paths(&surface.apply(&Turn::default())).is_empty());
    }

    /// A session opened by a password is named by the app's code, which is no name for a device.
    #[test]
    fn a_device_is_called_by_a_name_a_viewer_knows() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = settings_surface(false);
        let _ = surface.press(window, &book["settings.devices"]);
        let _ = answered::<contract::account::DeviceList>(
            &mut surface,
            "surface.devices.list",
            200,
            Some(
                r#"{"devices":[
                    {"id":"1","name":"desktop","class":"desktop","last_seen_ms":1798545600000,"current":true},
                    {"id":"2","name":"Living room","class":"tv","last_seen_ms":0,"current":false},
                    {"id":"3","name":"web","class":"web","last_seen_ms":0,"current":false}
                ]}"#,
            ),
        );
        let scene = surface.draw(window);
        let current_name = system_name(std::env::consts::OS).unwrap_or(&book["help.device"]);
        assert!(
            scene.says(current_name)
                && scene.says(&book["help.device"])
                && scene.says("Living room")
        );
        assert!(!scene.says("desktop") && !scene.says("web"));
        assert!(scene.says("29 December 2026"), "the day it was last seen");
        assert!(!scene.says("2026-12-29"));
        assert!(scene.outside().is_empty());
    }

    #[test]
    fn a_day_is_the_calendar_s() {
        for (ms, day) in [
            (0, "1970-01-01"),
            (951_782_400_000, "2000-02-29"),
            (1_798_545_600_000, "2026-12-29"),
            (4_102_444_799_000, "2099-12-31"),
        ] {
            assert_eq!(day_of(ms), day);
        }
    }

    /// How subtitles look is read from the server, and one press keeps all three answers.
    #[test]
    fn a_subtitle_answer_is_kept_with_the_other_two() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = settings_surface(false);
        let _ = answered::<ProfileSettings>(
            &mut surface,
            CHOICES_ID,
            200,
            Some(
                r##"{"autoplay_next":false,"autoplay_previews":true,"subtitle_style":{"size":"2","color":"#ffff00","background":"none"}}"##,
            ),
        );
        assert!(
            !surface.autoplay_next,
            "the switch is where the server has it"
        );
        let _ = surface.press(window, &book["settings.subtitles"]);
        let black = format!(
            "{}: {}",
            book["settings.subtitle_background"], book["settings.bg_black"]
        );
        let asks = surface.press(window, &black);
        let Some(Ask::Act(Action::Command {
            command: Command::Setting { key, value },
        })) = asks.first()
        else {
            panic!("nothing kept: {asks:?}");
        };
        assert_eq!(*key, SettingKey::SubtitleStyle);
        assert_eq!(
            value,
            r##"{"size":"2","color":"#ffff00","background":"black"}"##
        );
    }

    /// The copy of the account goes to a file and says so, only once it is written.
    #[test]
    fn the_account_s_copy_is_written_to_a_file() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = settings_surface(false);
        let _ = surface.press(window, &book["settings.privacy"]);
        let asks = surface.press(window, &book["settings.export"]);
        assert_eq!(paths(&asks), ["/v1/account/export"]);
        let asks = answered::<AccountExport>(
            &mut surface,
            EXPORT_ID,
            200,
            Some(
                r#"{"account":{"id":"u-1","email":"ada@example.test","first_name":"Ada","last_name":"L"},"profiles":[],"devices":[]}"#,
            ),
        );
        let Some(Ask::SaveFile { name, text }) = asks.first() else {
            panic!("no file: {asks:?}");
        };
        assert!(name.starts_with("account-export-20") && name.ends_with(".json"));
        assert!(text.contains("ada@example.test"));
        assert!(!surface.draw(window).says(&book["settings.export.done"]));
        surface.file_saved(true);
        assert!(surface.draw(window).says(&book["settings.export.done"]));
    }

    /// Moving a profile takes a profile that can move, an address, and a yes.
    #[test]
    fn a_profile_moves_only_after_a_yes() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = settings_surface(false);
        surface.profiles[0].main = true;
        let _ = surface.press(window, &book["settings.privacy"]);
        let _ = surface.press(window, &book["settings.transfer"]);
        assert!(!surface.draw(window).says("Ada"), "the main profile stays");
        surface.write(Field::TransferEmail, "nobody");
        assert!(surface.press(window, &book["common.next"]).is_empty());
        assert!(surface.draw(window).says(&book["error.email"]));
        surface.write(Field::TransferEmail, "bo@example.test");
        assert!(surface.press(window, &book["common.next"]).is_empty());
        assert!(surface.draw(window).says(&book["settings.transfer.ask"]));
        let asks = surface.press(window, &book["common.done"]);
        assert_eq!(paths(&asks), ["/v1/profiles/p-Bo/transfer"]);
        let _ = answered::<ErrorBody>(&mut surface, "surface.settings.transfer:p-Bo", 200, None);
        assert_eq!(surface.profiles.len(), 1);
        assert!(surface.draw(window).says(&book["settings.transfer.done"]));
    }

    /// A press on a profile opens that profile's own page, and its arrow comes back here.
    #[test]
    fn a_profile_opened_from_here_comes_back_here() {
        let window = Window::new(1440.0, 900.0);
        let book = english();
        let mut surface = settings_surface(false);
        let _ = surface.press(window, &book["profiles.manage"]);
        assert_eq!(
            surface.press(window, "Bo"),
            [Ask::Go(address::PROFILES.to_owned())]
        );
        let mut turn = Turn::default();
        turn.views.push(View {
            gate: Some(contract::core_msg::GateView { ask: true }),
            ..View::default()
        });
        let _ = surface.apply(&turn);
        assert!(surface.draw(window).says(&book["profile.settings"]));
        assert_eq!(
            surface.press(window, &book["common.back"]),
            [Ask::Go(address::SETTINGS.to_owned())]
        );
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
        // The menu's own way back is the only one.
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

    #[test]
    fn a_question_that_names_a_television_is_asked_in_its_other_form_where_there_is_one() {
        let mut surface = settings_surface(false);
        let label = "settings.sign_out_everywhere.ask";
        surface.words.remove(&format!("{label}_here"));
        assert_eq!(asked(&surface, label), surface.text(label));
        surface
            .words
            .insert(format!("{label}_here"), "Sign out here?".into());
        assert_eq!(asked(&surface, label), "Sign out here?");
    }

    #[test]
    fn the_device_in_hand_is_named_by_its_system_and_another_by_the_word() {
        let surface = settings_surface(false);
        let mut device = DeviceSession {
            id: "d1".into(),
            name: "desktop".into(),
            class: contract::client::DeviceClass::Desktop,
            last_seen_ms: 0,
            current: true,
        };
        assert_eq!(system_name("macos"), Some("Mac"));
        assert_eq!(system_name("plan9"), None);
        let system = system_name(std::env::consts::OS).expect("a system with a name");
        assert_eq!(device_name(&surface, &device), system);
        device.current = false;
        assert_eq!(device_name(&surface, &device), surface.text("help.device"));
        device.name = "Living room".into();
        assert_eq!(device_name(&surface, &device), "Living room");
    }
}
