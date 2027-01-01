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
mod captions;
mod cards;
mod door;
mod downloads;
mod gate;
mod help;
mod letters;
mod more;
mod notifications;
mod peek;
mod profile;
mod report;
pub mod scene;
mod search;
mod settings;
pub mod sizes;
mod title;
mod watch;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use contract::Body;
use contract::account::{
    CodeSend, Confirm, DeviceList, DeviceSession, Profile, ProfileCreate, ProfileList,
};
use contract::command::{Command, SettingKey};
use contract::core_msg::{
    AccountStep, AccountStepState, AccountStepView, Action, DeviceSignInView, HttpMethod,
    PlayState, PlayView, RouteTarget, SessionState, SessionView, Target, View,
};
use contract::driver::{DriverEvent, Track};
use contract::error::{ErrorBody, ErrorCode, Notice};
use contract::hello::{Hello, Strings, TextDirection};
use contract::help::{HelpArticle, HelpHome, HelpPolicy, HelpResults};
use contract::notification::{NoticeItem, NotificationCount, NotificationRead, Notifications};
use contract::play::{
    Cue, DownloadGrant, DownloadGrantRequest, SubtitleBody, TimeWindow, WindowKind,
};
use contract::screen::{Nav, NavItem, PublicTitles, Screen, ScreenName, Season, TitleDetail};
use contract::{EpisodeRef, TitleKey};

use crate::host::{Turn, WIRE};
pub use captions::Caption;
pub use downloads::{DownloadItem, DownloadStatus};
pub use report::ReportMove;
pub use scene::Ticket;
pub use scene::{Corner, Glyph, Ink, Letters, Mark, Part, Rect, ScrimDir, Touch};
use scene::{Field, Scene};
pub use settings::{ConfirmAction, SettingsMove, SettingsTab, StepUpRetry};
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
const SEASON_PREFIX: &str = "surface.season:";
const FACTS_PREFIX: &str = "surface.facts:";
const SEARCH_PREFIX: &str = "surface.search:";
const SEARCH_NAMES_PREFIX: &str = "surface.search.names:";
const SEARCH_OFFERED_PREFIX: &str = "surface.search.offered:";
const DOOR_WALL_ID: &str = "surface.door.wall";
const DOWNLOAD_GRANT_PREFIX: &str = "surface.download.grant:";
const NOTIFICATIONS_PREFIX: &str = "surface.notifications:";
const NOTIFICATIONS_MORE_PREFIX: &str = "surface.notifications.more:";
const NOTIFICATIONS_COUNT_PREFIX: &str = "surface.notifications.count:";
const NOTIFICATIONS_READ_ID: &str = "surface.notifications.read";
const HELP_HOME_ID: &str = "surface.help.home";
const GAMES_SCREEN_ID: &str = "surface.games";
const HELP_ARTICLE_ID: &str = "surface.help.article";
const HELP_POLICY_ID: &str = "surface.help.policy";
const HELP_SEARCH_ID: &str = "surface.help.search";
const HELP_NET_CHECK_ID: &str = "surface.help.netcheck";
const DEVICES_LIST_ID: &str = "surface.devices.list";
const DEVICES_REMOVE_ONE_PREFIX: &str = "surface.devices.remove.one:";
const DEVICES_REMOVE_OTHERS_ID: &str = "surface.devices.remove.others";
const ACCOUNT_DELETE_ID: &str = "surface.account.delete";
const PROFILES_ID: &str = "surface.profiles";
const PROFILE_ADD_ID: &str = "surface.profile.add";
const PROFILE_DELETE_ID: &str = "surface.profile.delete";
const STEPUP_CONFIRM_ID: &str = "surface.stepup.confirm";
const STEPUP_CODE_ID: &str = "surface.stepup.code";

/// How long after the last key Search asks: the web's `SETTLE_MS` (`search.rs`), which is the
/// television's.
const SETTLE: Duration = Duration::from_millis(350);

/// The room kept above and below a part that keyboard focus brings into the window.
const FOCUS_CLEAR: f64 = 64.0;

/// The label a trouble falls back to when the one a refusal named has no words on this server.
const FAILED: &str = "problem-failed";

/// The pages of `Face::SignIn`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignInMode {
    #[default]
    Password,
    EmailCode,
    Phone,
    Join,
    RecoveryEmail,
    RecoveryFinish,
}

/// Internal state transition handled directly inside `Surface::does` without leaving the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalMove {
    Noop,
    /// Open the pages of signing in on this one, from the door.
    OpenSignIn(SignInMode),
    /// Turn to another of those pages.
    SignInMode(SignInMode),
    SignInSubmit,
    SignInBack,
    /// Ask for a code, or for another one.
    SendAgain(AccountStep),
    ShowPassword,
    /// Let the device that shows this code in, or do not.
    AnswerDevice(bool),
    Speak(String),
    ToggleAutoplayNext,
    ToggleAutoplayPreviews,
    ToggleProfileMenu,
    /// The list of genres over Films and Series.
    ToggleGenres,
    ToggleTracksPanel,
    ToggleSpeedPanel,
    /// Turn the sound off, or back to where it was.
    Mute,
    /// One step of the sound, up or down.
    Louder(bool),
    /// The sound at this many of a hundred.
    SoundAt(u8),
    DismissNotice,
    ToggleSeasonMenu,
    /// The languages at the foot of the door's pages.
    ToggleDoorLanguages,
    SelectSeason(u32),
    CancelPin,
    /// Turn choosing a profile into changing one, and back.
    ManageProfiles,
    /// Open one profile's own settings, from its pencil.
    EditProfile(String),
    /// Turn to another page of them.
    ProfilePage(profile::Page),
    ProfileUp,
    WearPicture(String),
    SpeakProfile(String),
    /// The one button of each page of a profile's lock.
    LockNext,
    AddProfile,
    ToggleNewKids,
    /// Leave a page that has no menu over it for the one it was opened from.
    LeavePage,
    /// Search for these words now: a suggestion that was pressed, or none to empty the field.
    SearchFor(String),
    /// Bring this suggestion to the start of the line of them.
    NamesFrom(usize),
    /// Bring up the three things a viewer can think of a title.
    Rate,
    /// Shut the title and go back to what it was opened from.
    CloseTitle,
    Report(ReportMove),
    CloseProfile,
    SaveProfile,
    AskDeleteProfile,
    KeepProfile,
    DeleteProfile,
    OpenDownloads,
    CloseDownloads,
    RequestDownload,
    OpenNotification {
        id: String,
        title: TitleKey,
        unread: bool,
    },
    ReloadNotifications,
    LoadMoreNotifications(String),
    OpenHelpArticle(String),
    OpenHelpPolicy(String),
    HelpBack,
    /// Open the folded part of the article at this place in it, or shut it.
    HelpFold(usize),
    ClearHelpSearch,
    CheckNetwork,
    SettingsTab(SettingsTab),
    Settings(SettingsMove),
    AskConfirm(ConfirmAction),
    ConfirmProceed,
    ConfirmCancel,
    StepUpSubmit,
    StepUpToggleCode,
    StepUpCancel,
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
    /// Download and verify a server-authorized direct media asset into the active profile scope.
    SaveDownload {
        scope: String,
        grant: DownloadGrant,
        label: Option<String>,
    },
    /// Open a verified offline download directly through the native player driver.
    PlayDownload {
        scope: String,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    },
    /// Remove a saved or partial download from local storage.
    DeleteDownload {
        scope: String,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    },
    /// Keep these words as a file of this name where the viewer's downloads are, and say whether
    /// that worked ([`Surface::file_saved`]).
    SaveFile { name: String, text: String },
    /// Play at this many of a hundred.
    Volume(u8),
    /// Refresh the list of verified downloads for `scope` from local storage.
    RefreshDownloads { scope: String },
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
    detail_season: Option<Season>,
    detail_season_num: Option<u32>,
    detail_season_menu_open: bool,
    door_languages_open: bool,
    /// The card that says something is wrong with a title.
    report: Option<report::Open>,
    loaded_season: Option<(TitleKey, u32)>,
    /// What the server says about a title that a page shows only as a name: the hero's synopsis and
    /// age mark, and a download's artwork. Neither a tile nor a saved file carries them.
    facts: BTreeMap<TitleKey, TitleDetail>,
    /// The titles already asked about, so each is asked about once.
    facts_asked: BTreeSet<TitleKey>,
    /// Which viewer and language the facts are for. It goes out with each question, so an answer
    /// meant for the profile that was left is not taken for the one that is in.
    facts_round: u32,
    notice: Option<Notice>,
    play: Option<PlayView>,
    position_ms: u64,
    duration_ms: u64,
    duration_known: bool,
    audio_tracks: Vec<Track>,
    text_tracks: Vec<Track>,
    loaded_subtitle: Option<String>,
    sidecar_cues: Vec<Cue>,
    failed_subtitles: BTreeSet<String>,
    sign_in_mode: SignInMode,
    /// The page the door opened, so Back from there is back to the door.
    sign_in_opened: SignInMode,
    /// Where the core says the last account action stands.
    account: Option<AccountStepView>,
    /// The code a phone approves, while the core keeps one.
    device: Option<DeviceSignInView>,
    /// The core was asked for that code and has not been told to stop.
    phone_asked: bool,
    /// When another code may be asked for.
    resend_at: Option<Instant>,
    password_shown: bool,
    /// The pictures behind the door, in the order they hang.
    wall: Vec<String>,
    wall_asked: bool,
    autoplay_next: bool,
    autoplay_previews: bool,
    profile_menu_open: bool,
    /// The first genre in view in the open list of them, or none while it is shut.
    genres_from: Option<usize>,
    tracks_panel_open: bool,
    speed_panel_open: bool,
    /// How loud it plays, of a hundred, and whether the sound is off.
    volume: u8,
    muted: bool,
    /// What comes up over a paused title nobody has touched for a while.
    pause: watch::PauseScreen,
    /// Offline downloads state (strictly profile-scoped; cleared on profile switch / sign-out).
    downloads_open: bool,
    download_scope_prefix: String,
    active_scope_key: Option<String>,
    saved_downloads: Vec<DownloadItem>,
    download_status: DownloadStatus,
    download_error: Option<String>,
    pending_download: Option<(String, TitleKey, Option<EpisodeRef>, String)>,
    /// Notifications state (`/v1/notifications`, `/v1/notifications/count`).
    unread_notifications: u32,
    notifications_count_for: Option<String>,
    notifications: Vec<NoticeItem>,
    notifications_cursor: Option<String>,
    notifications_has_more: bool,
    notifications_loaded: bool,
    notifications_error: Option<u32>,
    notifications_asking: bool,
    /// Help Centre state (`/v1/help`).
    help_home: Option<HelpHome>,
    help_loaded: bool,
    help_unavailable: bool,
    games_asking: bool,
    games_failed: bool,
    help_article: Option<HelpArticle>,
    help_policy: Option<HelpPolicy>,
    help_results: Option<HelpResults>,
    help_net_status: Option<String>,
    /// Which folded parts of the article in view are open.
    help_open: BTreeSet<usize>,
    /// The page that was asked for could not be read.
    help_missing: bool,
    /// Account Settings hierarchy, Devices, & Step-Up auth state.
    settings_tab: SettingsTab,
    devices: Vec<DeviceSession>,
    devices_loaded: bool,
    confirm_action: Option<ConfirmAction>,
    step_up_open: bool,
    step_up_use_code: bool,
    step_up_error: bool,
    step_up_retry: Option<StepUpRetry>,
    held: settings::Held,
    /// What is typed in each field. A secret field's text is here and never in a scene.
    typed: BTreeMap<Field, String>,
    caret: Option<Field>,
    focus: Option<usize>,
    last_window: Cell<Window>,
    /// The profile whose PIN is being asked for.
    locked: Option<String>,
    /// The profiles are being changed rather than chosen.
    managing: bool,
    /// The profile whose own settings are open, in the place of the faces.
    opened: Option<profile::Open>,
    /// The card over the faces is for a profile the account does not have yet, and whether it is a child's.
    adding: bool,
    new_kids: bool,
    /// How far the page of rows is scrolled, in pixels.
    down: f64,
    /// How far the title page over it is scrolled, in pixels.
    detail_down: f64,
    /// Last computed title scroll travel for `(layout_fingerprint, travel)` so wheel ticks reuse
    /// the height measured during draw instead of laying the whole page out twice per scroll step.
    detail_travel_cache: Cell<Option<(u64, f64)>>,
    search: search::Search,
    /// The page Search, Settings or Help was opened from, and how far down it was.
    came_from: Option<(String, f64)>,
    /// The page a title was opened from, which stays drawn until the title has come.
    under: Option<RouteTarget>,
    /// The way back out of the titles opened one from another: each address, and how far it was
    /// scrolled.
    trail: Vec<(String, f64)>,
    /// How far the page being gone back to was scrolled when it was left.
    returning: Option<f64>,
    /// Scroll motion and position by section id.
    paged: BTreeMap<String, browse::RowPaging>,
    /// The parts of this page and of its rows that were asked for, by cursor.
    more_asked: BTreeSet<String>,
    reduce_motion: bool,
    /// What the pointer has brought up over the page.
    peek: peek::Peek,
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
            detail_season: None,
            detail_season_num: None,
            detail_season_menu_open: false,
            door_languages_open: false,
            report: None,
            loaded_season: None,
            facts: BTreeMap::new(),
            facts_asked: BTreeSet::new(),
            facts_round: 0,
            notice: None,
            play: None,
            position_ms: 0,
            duration_ms: 0,
            duration_known: false,
            audio_tracks: Vec::new(),
            text_tracks: Vec::new(),
            loaded_subtitle: None,
            sidecar_cues: Vec::new(),
            failed_subtitles: BTreeSet::new(),
            sign_in_mode: SignInMode::Password,
            sign_in_opened: SignInMode::Password,
            account: None,
            device: None,
            phone_asked: false,
            resend_at: None,
            password_shown: false,
            wall: Vec::new(),
            wall_asked: false,
            autoplay_next: true,
            autoplay_previews: true,
            profile_menu_open: false,
            genres_from: None,
            tracks_panel_open: false,
            speed_panel_open: false,
            volume: 100,
            muted: false,
            pause: watch::PauseScreen::default(),
            downloads_open: false,
            download_scope_prefix: String::new(),
            active_scope_key: None,
            saved_downloads: Vec::new(),
            download_status: DownloadStatus::Idle,
            download_error: None,
            pending_download: None,
            unread_notifications: 0,
            notifications_count_for: None,
            notifications: Vec::new(),
            notifications_cursor: None,
            notifications_has_more: false,
            notifications_loaded: false,
            notifications_error: None,
            notifications_asking: false,
            help_home: None,
            help_loaded: false,
            help_unavailable: false,
            games_asking: false,
            games_failed: false,
            help_article: None,
            help_policy: None,
            help_results: None,
            help_net_status: None,
            help_open: BTreeSet::new(),
            help_missing: false,
            settings_tab: SettingsTab::Account,
            devices: Vec::new(),
            devices_loaded: false,
            confirm_action: None,
            step_up_open: false,
            step_up_use_code: false,
            step_up_error: false,
            step_up_retry: None,
            held: settings::Held::default(),
            typed: BTreeMap::new(),
            caret: None,
            focus: None,
            last_window: Cell::new(Window::new(1280.0, 800.0)),
            locked: None,
            managing: false,
            opened: None,
            adding: false,
            new_kids: false,
            down: 0.0,
            detail_down: 0.0,
            detail_travel_cache: Cell::new(None),
            search: search::Search::default(),
            came_from: None,
            under: None,
            trail: Vec::new(),
            returning: None,
            paged: BTreeMap::new(),
            more_asked: BTreeSet::new(),
            reduce_motion: false,
            peek: peek::Peek::default(),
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
        self.duration_known = true;
    }

    /// True when the active stream has a known duration of `0` (live stream).
    #[must_use]
    pub fn is_live_stream(&self) -> bool {
        self.duration_known && self.duration_ms == 0
    }

    /// Configure the server prefix used to scope offline downloads per `(server, profile_id)`.
    pub fn set_download_scope_prefix(&mut self, server: &str) {
        self.download_scope_prefix = server.trim().trim_end_matches('/').to_owned();
    }

    /// Active profile-scoped offline download key, or `None` when signed out / no profile chosen.
    #[must_use]
    pub fn active_download_scope(&self) -> Option<String> {
        let session = self
            .session
            .as_ref()
            .filter(|s| s.state == SessionState::SignedIn)?;
        let profile = session
            .profile
            .as_deref()
            .filter(|p| !p.trim().is_empty())?;
        let token = session
            .scope
            .as_deref()
            .filter(|sc| !sc.trim().is_empty())
            .unwrap_or(profile);
        if self.download_scope_prefix.is_empty() {
            Some(token.to_owned())
        } else {
            Some(format!("{}/{token}", self.download_scope_prefix))
        }
    }

    /// Replace the visible offline downloads list for the active profile.
    pub fn set_downloads(&mut self, items: Vec<DownloadItem>) {
        self.saved_downloads = items;
        if let Some(play) = &self.play
            && self.is_downloaded(play.title, play.episode.as_ref())
        {
            self.download_status = DownloadStatus::Downloaded;
        }
    }

    /// Deliver the completion result of a background `SaveDownload` transfer.
    pub fn set_download_result(
        &mut self,
        title: TitleKey,
        episode: Option<&EpisodeRef>,
        ok: bool,
        items: Vec<DownloadItem>,
    ) {
        self.saved_downloads = items;
        let matches_play = self
            .play
            .as_ref()
            .is_some_and(|p| p.title == title && p.episode.as_ref() == episode);
        if matches_play {
            self.download_status = if ok {
                DownloadStatus::Downloaded
            } else {
                DownloadStatus::Failed
            };
        }
        if !ok {
            self.notice = Some(Notice {
                label: "player.download_failed".to_owned(),
                text: String::new(),
                action_label: None,
                action_address: None,
            });
        }
    }

    /// Record an error opening a saved download (e.g., expired grant or removed file).
    pub fn set_download_open_error(&mut self) {
        self.download_error = Some("downloads.open_error".to_owned());
    }

    /// Open the offline Downloads library view and request a fresh listing for the active scope.
    pub fn open_downloads(&mut self) -> Vec<Ask> {
        self.downloads_open = true;
        self.download_error = None;
        self.down = 0.0;
        let Some(scope) = self.active_download_scope() else {
            return Vec::new();
        };
        let mut asks = vec![Ask::RefreshDownloads { scope }];
        asks.extend(self.ask_facts());
        asks
    }

    /// The titles the screen shows and knows only by name, each asked about once.
    fn ask_facts(&mut self) -> Vec<Ask> {
        let mut wanted = Vec::new();
        if self.downloads_open {
            wanted.extend(self.saved_downloads.iter().map(|item| item.title));
        } else if self.face() == Face::Browse {
            wanted.extend(self.screen.as_ref().and_then(browse::hero_title));
            wanted.extend(self.peek.title());
        } else if self.face() == Face::Watch {
            wanted.extend(self.play.as_ref().map(|play| play.title));
        }
        let round = self.facts_round;
        wanted
            .into_iter()
            .filter(|key| self.facts_asked.insert(*key))
            .map(|key| Ask::Read {
                id: format!("{FACTS_PREFIX}{round}:{key}"),
                path: format!("/v1/titles/{}/{}", key.kind().word(), key.id()),
            })
            .collect()
    }

    /// What the server has said about this title, or nothing yet.
    pub(super) fn facts_of(&self, title: TitleKey) -> Option<&TitleDetail> {
        self.facts
            .get(&title)
            .or_else(|| self.detail.as_ref().filter(|detail| detail.title == title))
    }

    /// Ask again about what was not answered, so one failed read is not for good.
    fn forget_unanswered_facts(&mut self) {
        let facts = &self.facts;
        self.facts_asked.retain(|key| facts.contains_key(key));
    }

    fn forget_facts(&mut self) {
        self.facts.clear();
        self.facts_asked.clear();
        self.facts_round = self.facts_round.wrapping_add(1);
    }

    fn on_a_title(&self) -> bool {
        self.route
            .as_ref()
            .is_some_and(|route| route.target == Target::Title)
    }

    /// The page of rows on the screen, which is the one a title was opened from while it is coming.
    fn page_behind(&self) -> Option<&RouteTarget> {
        if self.on_a_title() {
            self.under.as_ref()
        } else {
            self.route.as_ref()
        }
    }

    /// The address of what is open now, and how far down it is.
    pub(super) fn place(&self) -> (String, f64) {
        let Some(route) = self.route.as_ref() else {
            return (contract::address::HOME.to_owned(), 0.0);
        };
        match (route.target, route.title) {
            (Target::Title, Some(title)) => (title::address(title), self.detail_down),
            (Target::KidsHome, _) => (contract::address::KIDS.to_owned(), self.down),
            _ => {
                let screen = route.screen.unwrap_or(ScreenName::Home);
                let at = contract::address::of_screen(screen, route.genre.as_deref());
                (at, self.down)
            }
        }
    }

    /// The title page is up over the rows, and takes the wheel and the paging keys from them.
    fn title_page_open(&self) -> bool {
        self.face() == Face::Browse
            && !self.downloads_open
            && self.detail.is_some()
            && self.on_a_title()
    }

    /// True while the offline Downloads library view is open.
    #[must_use]
    pub const fn is_downloads_open(&self) -> bool {
        self.downloads_open
    }

    pub(super) fn is_downloaded(&self, title: TitleKey, episode: Option<&EpisodeRef>) -> bool {
        self.saved_downloads
            .iter()
            .any(|item| item.title == title && item.episode.as_ref() == episode)
    }

    /// Update the available audio and subtitle tracks reported by the driver.
    pub fn tracks(&mut self, audio: Vec<Track>, text: Vec<Track>) {
        self.audio_tracks = audio;
        self.text_tracks = text;
    }

    /// Handle a named keyboard key (`Tab`, `Shift+Tab`, `Escape`, `Enter`, ` `, `k`, `ArrowLeft`, `ArrowRight`).
    pub fn key(&mut self, key: &str) -> Vec<Ask> {
        self.stir();
        if key == "Escape" && self.peek_escape() {
            return Vec::new();
        }
        if self.peek.title().is_some() {
            // The card is the pointer's. The keyboard has the title's own page.
            self.shut_peek();
        }
        if key == "Tab" || key == "Shift+Tab" {
            self.step_focus(key == "Tab");
            self.rating_left_behind();
            return Vec::new();
        }
        if key == "Escape" {
            if self.tracks_panel_open {
                self.tracks_panel_open = false;
                self.focus = None;
                return Vec::new();
            }
            if self.speed_panel_open {
                self.speed_panel_open = false;
                self.focus = None;
                return Vec::new();
            }
            if self.profile_menu_open {
                self.profile_menu_open = false;
                self.focus = None;
                return Vec::new();
            }
            if self.genres_from.take().is_some() {
                self.focus = None;
                return Vec::new();
            }
            if self.step_up_open {
                self.step_up_open = false;
                self.step_up_error = false;
                self.step_up_use_code = false;
                self.step_up_retry = None;
                self.forget_secrets();
                self.caret = None;
                return Vec::new();
            }
            if self.downloads_open {
                self.downloads_open = false;
                return Vec::new();
            }
            if self.report.take().is_some() {
                self.focus = None;
                return Vec::new();
            }
            if self.detail_season_menu_open {
                self.detail_season_menu_open = false;
                self.focus = None;
                return Vec::new();
            }
            if self.door_languages_open {
                self.door_languages_open = false;
                self.focus = None;
                return Vec::new();
            }
            if self
                .route
                .as_ref()
                .is_some_and(|r| r.target == Target::Title)
            {
                return self.does(Ask::Local(LocalMove::CloseTitle));
            }
            if self.face() == Face::Browse
                && self.caret == Some(Field::Search)
                && !self.text_in(Field::Search).is_empty()
            {
                return self.does(Ask::Local(LocalMove::SearchFor(String::new())));
            }
        }
        let popup_open = self.popup_menu_open();
        let watch_modal = self.watch_modal_open();
        if popup_open && matches!(key, "ArrowDown" | "ArrowUp" | "ArrowLeft" | "ArrowRight") {
            let forward = matches!(key, "ArrowDown" | "ArrowRight");
            self.step_focus(forward);
            return Vec::new();
        }
        if self.title_page_open() && !popup_open && self.report.is_none() {
            let window = self.last_window.get();
            let page = window.high * 0.85;
            let by = match key {
                "ArrowDown" => Some(64.0),
                "ArrowUp" => Some(-64.0),
                "PageDown" => Some(page),
                "PageUp" => Some(-page),
                "Home" => Some(-f64::MAX),
                "End" => Some(f64::MAX),
                _ => None,
            };
            if let Some(by) = by {
                self.wheel(window, by);
                return Vec::new();
            }
        }
        if (key == "Enter"
            || (key == " " && self.caret.is_none() && (self.face() != Face::Watch || watch_modal)))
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
                    Touch::Scrub => Vec::new(),
                };
            }
        }
        match (self.face(), key) {
            // The card over the picture has the keys while it is up.
            (Face::Watch, _) if self.report.is_some() => Vec::new(),
            (Face::Watch, "Escape") => vec![Ask::Act(Action::Stop)],
            // Player menus and modals block playback shortcuts underneath them.
            (Face::Watch, _) if watch_modal => Vec::new(),
            (Face::Watch, "m") => self.does(Ask::Local(LocalMove::Mute)),
            (Face::Watch, "ArrowUp") => self.does(Ask::Local(LocalMove::Louder(true))),
            (Face::Watch, "ArrowDown") => self.does(Ask::Local(LocalMove::Louder(false))),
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
            (Face::Watch, "ArrowLeft" | "j") => {
                if self.is_live_stream() {
                    Vec::new()
                } else {
                    vec![Ask::Act(Action::Seek {
                        to_ms: self.position_ms.saturating_sub(10_000),
                    })]
                }
            }
            (Face::Watch, "ArrowRight" | "l") => {
                if self.is_live_stream() {
                    Vec::new()
                } else {
                    let next = self.position_ms.saturating_add(10_000);
                    let to_ms = if self.duration_ms > 0 {
                        next.min(self.duration_ms)
                    } else {
                        next
                    };
                    vec![Ask::Act(Action::Seek { to_ms })]
                }
            }
            (Face::Door, "Enter") if self.caret.is_some() => self.submit(),
            (Face::SignIn | Face::Gate | Face::Browse | Face::Activate, "Enter") => self.submit(),
            (Face::SignIn, "Escape") => self.does(Ask::Local(LocalMove::SignInBack)),
            (Face::Gate, "Escape") if self.locked.is_some() => {
                self.locked = None;
                self.notice = None;
                self.caret = None;
                self.forget_secrets();
                Vec::new()
            }
            (Face::Gate, "Escape") if self.opened.is_some() => {
                self.does(Ask::Local(LocalMove::ProfileUp))
            }
            (Face::Gate, "Escape") if self.adding => self.does(Ask::Local(LocalMove::CloseProfile)),
            (Face::Gate, "Escape") if self.managing => {
                self.does(Ask::Local(LocalMove::ManageProfiles))
            }
            _ => Vec::new(),
        }
    }

    fn popup_menu_open(&self) -> bool {
        self.tracks_panel_open
            || self.speed_panel_open
            || self.profile_menu_open
            || self.genres_from.is_some()
            || self.detail_season_menu_open
            || self.door_languages_open
    }

    fn watch_modal_open(&self) -> bool {
        self.report.is_some()
            || self.tracks_panel_open
            || self.speed_panel_open
            || self.play.as_ref().is_some_and(|play| {
                play.still_asking || play.state == contract::core_msg::PlayState::Failed
            })
    }

    fn step_focus(&mut self, forward: bool) {
        let scene = self.draw(self.last_window.get());
        let interactive: Vec<(usize, Touch)> = scene
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.reachable())
            .filter_map(|(idx, part)| part.touch.clone().map(|t| (idx, t)))
            .collect();
        if interactive.is_empty() {
            self.focus = None;
            return;
        }
        // From the line being typed in, when nothing was walked to yet.
        let typing = self.caret.map(Touch::Field);
        let from = interactive
            .iter()
            .position(|(idx, _)| Some(*idx) == self.focus)
            .or_else(|| {
                interactive
                    .iter()
                    .position(|(_, touch)| Some(touch) == typing.as_ref())
            });
        // Past either end of the genres in view the list moves, and the focus stays where it is.
        if self.genres_from.is_some()
            && from == Some(if forward { interactive.len() - 1 } else { 1 })
            && browse::turn_genres(self, scene.window, if forward { 1.0 } else { -1.0 })
        {
            return;
        }
        let next_pos = match from {
            None if forward => 0,
            None => interactive.len() - 1,
            Some(pos) if forward => (pos + 1) % interactive.len(),
            Some(pos) => (pos + interactive.len() - 1) % interactive.len(),
        };
        let (part_idx, touch) = &interactive[next_pos];
        self.focus = Some(*part_idx);
        if self.title_page_open() || (self.face() == Face::Gate && self.opened.is_some()) {
            // The part the focus lands on is brought into the window. The scrim behind the page
            // is as tall as the window and is always in it.
            let rect = scene.parts[*part_idx].rect;
            let window = scene.window;
            let by = if rect.high >= window.high {
                0.0
            } else if rect.y < FOCUS_CLEAR {
                rect.y - FOCUS_CLEAR
            } else {
                (rect.bottom() + FOCUS_CLEAR - window.high).max(0.0)
            };
            self.wheel(window, by);
        }
        self.caret = match touch {
            Touch::Field(field) => Some(*field),
            Touch::Does(_) | Touch::Scrub => None,
        };
        // A line being typed in is drawn with more parts than one that is not, so the part is
        // found again where it now stands.
        self.focus = self
            .draw(scene.window)
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.reachable())
            .nth(next_pos)
            .map(|(idx, _)| idx);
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
                        self.duration_known = true;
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
                self.turn_page(screen);
                self.down = 0.0;
                self.paged.clear();
                self.forget_unanswered_facts();
            } else if let Some(nav) = WIRE.read::<Nav>(page.body.as_bytes()) {
                self.nav = nav.items;
            }
        }
        for reply in &turn.replies {
            if self.more_answered(reply) {
                continue;
            }
            if let Some(asks) = self
                .profile_answered(reply)
                .or_else(|| self.settings_answered(reply))
                .or_else(|| self.report_answered(reply))
            {
                out_asks.extend(asks);
            } else if reply.request == WORDS
                && (200..300).contains(&reply.status)
                && let Some(strings) = WIRE.read::<Strings>(&reply.body)
            {
                if self.lang != strings.lang {
                    // A synopsis and an age mark arrive in the viewer's language.
                    self.forget_facts();
                }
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
                    let preferred = detail
                        .resume
                        .as_ref()
                        .and_then(|r| r.episode.as_ref())
                        .map(|e| e.season)
                        .filter(|n| detail.seasons.iter().any(|s| s.number == *n))
                        .or_else(|| detail.seasons.first().map(|s| s.number));
                    if self.detail.as_ref().map(|d| d.title) != Some(detail.title) {
                        self.detail_season_num = preferred;
                        self.detail_season = None;
                        self.loaded_season = None;
                    }
                    // The newest word on it, for a page that shows it by name.
                    if let Some(held) = self.facts.get_mut(&detail.title) {
                        held.clone_from(&detail);
                    }
                    self.detail = Some(detail);
                }
            } else if let Some(asked) = reply.request.strip_prefix(FACTS_PREFIX) {
                // Held only for the title and the viewer it was asked for. A refusal is silent,
                // because the page reads without it.
                if (200..300).contains(&reply.status)
                    && let Some(detail) = WIRE.read::<TitleDetail>(&reply.body)
                    && asked == format!("{}:{}", self.facts_round, detail.title)
                {
                    self.facts.insert(detail.title, detail);
                }
            } else if let Some(spec) = reply.request.strip_prefix(SEASON_PREFIX) {
                if (200..300).contains(&reply.status)
                    && let Some(season) = WIRE.read::<Season>(&reply.body)
                    && self.loaded_season.is_some_and(|(key, num)| {
                        spec == format!("{key}:{num}") && season.number == num
                    })
                {
                    self.detail_season = Some(season);
                }
            } else if self.search_answered(reply) {
            } else if reply.request == DOOR_WALL_ID {
                if (200..300).contains(&reply.status)
                    && let Some(found) = WIRE.read::<PublicTitles>(&reply.body)
                {
                    self.wall = door::wall_pictures(&found.titles);
                }
            } else if reply.request.starts_with(DOWNLOAD_GRANT_PREFIX) {
                let matches_pending = self
                    .pending_download
                    .as_ref()
                    .is_some_and(|(req_id, _, _, _)| req_id == &reply.request);
                if !matches_pending {
                    continue;
                }
                let Some((_, expected_title, expected_ep, expected_scope)) =
                    self.pending_download.take()
                else {
                    continue;
                };
                let current_scope = self.active_download_scope();
                let current_profile = self.session.as_ref().and_then(|s| s.profile.as_deref());
                if current_scope.as_deref() != Some(expected_scope.as_str()) {
                    continue;
                }
                if (200..300).contains(&reply.status)
                    && let Some(grant) = WIRE.read::<DownloadGrant>(&reply.body)
                    && current_profile == Some(grant.profile_id.as_str())
                    && grant.title == expected_title
                    && grant.episode == expected_ep
                {
                    let label = self
                        .detail
                        .as_ref()
                        .filter(|d| d.title == grant.title)
                        .map(|d| d.name.clone());
                    out_asks.push(Ask::SaveDownload {
                        scope: expected_scope,
                        grant,
                        label,
                    });
                } else {
                    self.download_status = DownloadStatus::Failed;
                    self.notice = Some(refusal_notice(
                        reply.status,
                        &reply.body,
                        "player.download_failed",
                    ));
                }
            } else if let Some(req_scope) = reply.request.strip_prefix(NOTIFICATIONS_COUNT_PREFIX) {
                if self.active_profile_is_adult()
                    && self.notifications_count_for.as_deref() == Some(req_scope)
                    && (200..300).contains(&reply.status)
                    && let Some(count) = WIRE.read::<NotificationCount>(&reply.body)
                {
                    self.unread_notifications = count.unread;
                }
            } else if let Some(req_scope) = reply
                .request
                .strip_prefix(NOTIFICATIONS_MORE_PREFIX)
                .or_else(|| reply.request.strip_prefix(NOTIFICATIONS_PREFIX))
            {
                if self.active_profile_is_adult()
                    && self.notifications_count_for.as_deref() == Some(req_scope)
                {
                    let is_more = reply.request.starts_with(NOTIFICATIONS_MORE_PREFIX);
                    self.notifications_asking = false;
                    self.notifications_loaded = true;
                    if (200..300).contains(&reply.status)
                        && let Some(feed) = WIRE.read::<Notifications>(&reply.body)
                    {
                        if is_more {
                            for item in feed.items {
                                if !self
                                    .notifications
                                    .iter()
                                    .any(|existing| existing.id == item.id)
                                {
                                    self.notifications.push(item);
                                }
                            }
                        } else {
                            self.notifications = feed.items;
                        }
                        self.notifications_error = None;
                        let next_cursor = feed.cursor.filter(|c| {
                            !c.trim().is_empty()
                                && (!is_more || self.notifications_cursor.as_ref() != Some(c))
                        });
                        self.notifications_has_more = feed.has_more && next_cursor.is_some();
                        self.notifications_cursor = if self.notifications_has_more {
                            next_cursor
                        } else {
                            None
                        };
                    } else {
                        self.notifications_error = Some(reply.status);
                        if !is_more {
                            self.notifications_has_more = false;
                            self.notifications_cursor = None;
                        }
                    }
                }
            } else if reply.request == NOTIFICATIONS_READ_ID {
                if self.active_profile_is_adult()
                    && let Some(key) = self.notifications_count_for.as_deref()
                {
                    out_asks.push(Ask::Read {
                        id: format!("{NOTIFICATIONS_COUNT_PREFIX}{key}"),
                        path: "/v1/notifications/count".to_owned(),
                    });
                }
            } else if reply.request == GAMES_SCREEN_ID {
                self.games_asking = false;
                if self.route.as_ref().and_then(|r| r.screen) == Some(ScreenName::Games) {
                    if (200..300).contains(&reply.status)
                        && let Some(screen) = WIRE.read::<Screen>(&reply.body)
                    {
                        self.turn_page(screen);
                        self.games_failed = false;
                    } else {
                        self.games_failed = true;
                        self.screen = Some(Screen {
                            name: ScreenName::Games,
                            sections: Vec::new(),
                            ttl_s: 0,
                            refresh_on: Vec::new(),
                            cursor: None,
                        });
                    }
                }
            } else if reply.request == HELP_HOME_ID {
                self.help_loaded = true;
                if (200..300).contains(&reply.status)
                    && let Some(home) = WIRE.read::<HelpHome>(&reply.body)
                {
                    self.help_home = Some(home);
                    self.help_unavailable = false;
                } else {
                    self.help_unavailable = true;
                }
            } else if reply.request == HELP_ARTICLE_ID {
                if (200..300).contains(&reply.status)
                    && let Some(article) = WIRE.read::<HelpArticle>(&reply.body)
                {
                    self.help_policy = None;
                    self.help_article = Some(article);
                    self.help_missing = false;
                } else {
                    self.help_missing = true;
                }
                self.help_open.clear();
                self.down = 0.0;
            } else if reply.request == HELP_POLICY_ID {
                if (200..300).contains(&reply.status)
                    && let Some(policy) = WIRE.read::<HelpPolicy>(&reply.body)
                {
                    self.help_article = None;
                    self.help_policy = Some(policy);
                    self.help_missing = false;
                } else {
                    self.help_missing = true;
                }
                self.help_open.clear();
                self.down = 0.0;
            } else if reply.request == HELP_SEARCH_ID {
                if (200..300).contains(&reply.status)
                    && let Some(found) = WIRE.read::<HelpResults>(&reply.body)
                {
                    self.help_article = None;
                    self.help_policy = None;
                    self.help_results = Some(found);
                }
            } else if reply.request == HELP_NET_CHECK_ID {
                if (200..300).contains(&reply.status) {
                    let ms = reply.elapsed_ms.max(1).to_string();
                    let ok = self
                        .filled("help.check.ok", "ms", &self.in_digits(&ms))
                        .unwrap_or_else(|| self.text("common.done"));
                    self.help_net_status = Some(ok);
                } else {
                    self.help_net_status = Some(self.text("help.check.fail"));
                }
            } else if reply.request == DEVICES_LIST_ID {
                if (200..300).contains(&reply.status)
                    && let Some(list) = WIRE.read::<DeviceList>(&reply.body)
                {
                    self.devices_loaded = true;
                    self.devices_failed(false);
                    self.devices = list.devices;
                } else if is_step_up_403(reply.status, &reply.body) {
                    self.devices_loaded = false;
                    self.open_step_up(StepUpRetry::LoadDevices);
                } else if reply.status != 401 {
                    // Asked for again when the place is opened again, and not on every turn.
                    self.devices_failed(true);
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if reply.request == DEVICES_REMOVE_OTHERS_ID
                || reply.request.starts_with(DEVICES_REMOVE_ONE_PREFIX)
            {
                if (200..300).contains(&reply.status) {
                    out_asks.push(Ask::Read {
                        id: DEVICES_LIST_ID.to_owned(),
                        path: "/v1/devices".to_owned(),
                    });
                } else if is_step_up_403(reply.status, &reply.body) {
                    let retry =
                        if let Some(id) = reply.request.strip_prefix(DEVICES_REMOVE_ONE_PREFIX) {
                            StepUpRetry::RemoveDevice(id.to_owned())
                        } else {
                            StepUpRetry::RemoveOtherDevices
                        };
                    self.open_step_up(retry);
                } else if reply.status != 401 {
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if reply.request == ACCOUNT_DELETE_ID {
                if (200..300).contains(&reply.status) {
                    self.confirm_action = None;
                    out_asks.push(Ask::Act(Action::SignOut { everywhere: true }));
                } else if is_step_up_403(reply.status, &reply.body) {
                    self.confirm_action = None;
                    self.open_step_up(StepUpRetry::DeleteAccount);
                } else if reply.status != 401 {
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if matches!(reply.request.as_str(), PROFILE_ADD_ID | PROFILE_DELETE_ID) {
                if (200..300).contains(&reply.status) {
                    self.close_profile();
                    out_asks.extend(self.back_from_faces());
                    out_asks.push(Ask::Read {
                        id: PROFILES_ID.to_owned(),
                        path: "/v1/profiles".to_owned(),
                    });
                } else if reply.status != 401 {
                    self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
                }
            } else if reply.request == PROFILES_ID {
                if self.signed_in()
                    && (200..300).contains(&reply.status)
                    && let Some(list) = WIRE.read::<ProfileList>(&reply.body)
                {
                    self.profiles = list.profiles;
                }
            } else if reply.request == STEPUP_CODE_ID {
                if (200..300).contains(&reply.status) {
                    self.step_up_use_code = true;
                    self.step_up_error = false;
                    self.caret = Some(Field::StepUpCode);
                } else {
                    self.step_up_error = true;
                }
            } else if reply.request == STEPUP_CONFIRM_ID {
                if (200..300).contains(&reply.status) {
                    self.step_up_open = false;
                    self.step_up_error = false;
                    self.step_up_use_code = false;
                    self.caret = None;
                    self.forget_secrets();
                    if let Some(retry) = self.step_up_retry.take() {
                        out_asks.extend(self.retry_asks(retry));
                    }
                } else {
                    self.step_up_error = true;
                }
            }
        }
        if let Some(notice) = turn.notices.last() {
            self.notice = Some(notice.clone());
        }
        if self.face() == Face::Door && !self.wall_asked {
            self.wall_asked = true;
            out_asks.push(Ask::Read {
                id: DOOR_WALL_ID.to_owned(),
                path: "/v1/public/trending".to_owned(),
            });
        }
        out_asks.extend(self.ask_door_languages());
        out_asks.extend(self.stop_phone());

        // Keep profile-scoped offline downloads, settings, & notifications strictly isolated.
        let scope_now = self.active_download_scope();
        if scope_now != self.active_scope_key {
            self.active_scope_key.clone_from(&scope_now);
            self.forget_facts();
            self.forget_search();
            self.saved_downloads.clear();
            self.download_status = DownloadStatus::Idle;
            self.download_error = None;
            self.pending_download = None;
            self.profile_menu_open = false;
            self.genres_from = None;
            self.devices.clear();
            self.devices_loaded = false;
            self.settings_tab = SettingsTab::Account;
            self.confirm_action = None;
            self.step_up_open = false;
            self.step_up_error = false;
            self.step_up_use_code = false;
            self.step_up_retry = None;
            let arrival = self.held.arrival.take();
            self.held = settings::Held::default();
            self.held.arrival = arrival;
            self.forget_secrets();
            self.notifications.clear();
            self.notifications_loaded = false;
            self.notifications_error = None;
            self.notifications_asking = false;
            self.notifications_cursor = None;
            self.notifications_has_more = false;
            if let Some(scope) = scope_now {
                out_asks.push(Ask::RefreshDownloads { scope });
            } else {
                self.downloads_open = false;
            }
        }

        let notif_key = if self.active_profile_is_adult() {
            self.active_download_scope()
                .or_else(|| self.session.as_ref().and_then(|s| s.profile.clone()))
        } else {
            None
        };
        if notif_key != self.notifications_count_for {
            self.notifications_count_for.clone_from(&notif_key);
            self.unread_notifications = 0;
            if let Some(key) = notif_key.as_deref() {
                out_asks.push(Ask::Read {
                    id: format!("{NOTIFICATIONS_COUNT_PREFIX}{key}"),
                    path: "/v1/notifications/count".to_owned(),
                });
            }
        }

        let active_screen = self.route.as_ref().and_then(|r| r.screen);
        if active_screen == Some(ScreenName::Notifications)
            && self.active_profile_is_adult()
            && !self.notifications_loaded
            && !self.notifications_asking
            && let Some(key) = self.notifications_count_for.as_deref()
        {
            self.notifications_asking = true;
            out_asks.push(Ask::Read {
                id: format!("{NOTIFICATIONS_PREFIX}{key}"),
                path: "/v1/notifications".to_owned(),
            });
            out_asks.push(Ask::Read {
                id: format!("{NOTIFICATIONS_COUNT_PREFIX}{key}"),
                path: "/v1/notifications/count".to_owned(),
            });
        }
        if active_screen == Some(ScreenName::Search) {
            out_asks.extend(self.offer_titles());
        }
        if active_screen == Some(ScreenName::Games)
            && !self.games_asking
            && !self.games_failed
            && self
                .screen
                .as_ref()
                .is_none_or(|screen| screen.name != ScreenName::Games)
        {
            self.games_asking = true;
            out_asks.push(Ask::Read {
                id: GAMES_SCREEN_ID.to_owned(),
                path: "/v1/screens/games".to_owned(),
            });
        }
        if active_screen == Some(ScreenName::Help) && !self.help_loaded {
            self.help_loaded = true;
            out_asks.push(Ask::Read {
                id: HELP_HOME_ID.to_owned(),
                path: format!("/v1/help?lang={}", url_encode(&self.lang)),
            });
        }
        if active_screen == Some(ScreenName::Settings) && !self.gate {
            out_asks.extend(self.settings_opened());
        }
        if self.face() == Face::Gate {
            out_asks.extend(self.arrive_at_faces());
        }
        if active_screen == Some(ScreenName::Settings)
            && self.settings_tab == SettingsTab::Devices
            && !self.devices_loaded
            && self.active_profile_is_adult()
        {
            self.devices_loaded = true;
            out_asks.push(Ask::Read {
                id: DEVICES_LIST_ID.to_owned(),
                path: "/v1/devices".to_owned(),
            });
        }
        let wanted_title = self
            .route
            .as_ref()
            .filter(|r| r.target == Target::Title)
            .and_then(|r| r.title);
        if wanted_title != self.loaded_detail {
            self.loaded_detail = wanted_title;
            self.detail_season = None;
            self.detail_season_num = None;
            self.detail_season_menu_open = false;
            self.loaded_season = None;
            if let Some(key) = wanted_title {
                out_asks.push(Ask::Read {
                    id: format!("{DETAIL_PREFIX}{key}"),
                    path: format!("/v1/titles/{}/{}", key.kind().word(), key.id()),
                });
            } else {
                self.detail = None;
            }
        }
        let wanted_season = wanted_title.and_then(|key| {
            let detail = self.detail.as_ref().filter(|d| d.title == key)?;
            if detail.seasons.is_empty() {
                return None;
            }
            let num = self
                .detail_season_num
                .filter(|n| detail.seasons.iter().any(|s| s.number == *n))
                .or_else(|| detail.seasons.first().map(|s| s.number))?;
            Some((key, num))
        });
        if wanted_season != self.loaded_season {
            self.loaded_season = wanted_season;
            self.detail_season = None;
            if let Some((key, num)) = wanted_season {
                out_asks.push(Ask::Read {
                    id: format!("{SEASON_PREFIX}{key}:{num}"),
                    path: format!(
                        "/v1/titles/{}/{}/seasons/{num}",
                        key.kind().word(),
                        key.id()
                    ),
                });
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
        out_asks.extend(self.ask_facts());
        out_asks
    }

    fn view(&mut self, view: &View) {
        if let Some(session) = &view.session {
            if self.session.as_ref().map(|s| (&s.state, &s.profile))
                != Some((&session.state, &session.profile))
            {
                self.forget_secrets();
            }
            // The page, the menu and the title of the profile before go with it. A title that
            // stays open is read again for the one who looks now.
            if self.session.as_ref().and_then(|s| s.scope.as_ref()) != session.scope.as_ref() {
                self.screen = None;
                self.nav.clear();
                self.detail = None;
                self.loaded_detail = None;
            }
            self.session = Some(session.clone());
        }
        if let Some(route) = &view.route {
            self.shut_peek();
            self.typed.remove(&Field::Code);
            if let Some(code) = &route.code {
                self.typed.insert(Field::Code, door::in_halves(code));
            }
            if route.target == Target::Activate {
                self.caret = Some(Field::Code);
            }
            if route.target != Target::SignIn {
                self.sign_in_mode = SignInMode::Password;
                self.sign_in_opened = SignInMode::Password;
                self.password_shown = false;
            }
            if route.screen == Some(ScreenName::Search) {
                self.caret = Some(Field::Search);
            } else if !matches!(route.target, Target::Title | Target::Watch) {
                self.leave_search();
            }
            let stands_alone = |screen: Option<ScreenName>| {
                matches!(
                    screen,
                    Some(ScreenName::Search | ScreenName::Settings | ScreenName::Help)
                )
            };
            if stands_alone(route.screen)
                && let Some(now) = &self.route
                && matches!(now.target, Target::Home | Target::KidsHome | Target::Screen)
                && !stands_alone(now.screen)
            {
                self.came_from = Some(self.place());
            }
            if route.screen != Some(ScreenName::Notifications) {
                self.notifications_loaded = false;
                self.notifications_asking = false;
                self.notifications_error = None;
            }
            if route.screen != Some(ScreenName::Games) {
                self.games_asking = false;
                self.games_failed = false;
            }
            if route.screen != Some(ScreenName::Help) {
                self.help_article = None;
                self.help_policy = None;
                self.help_results = None;
                self.help_missing = false;
                self.help_net_status = None;
                self.typed.remove(&Field::HelpSearch);
                if self.help_unavailable {
                    self.help_loaded = false;
                    self.help_unavailable = false;
                }
            }
            if route.screen != Some(ScreenName::Settings) {
                self.settings_left();
                self.confirm_action = None;
                self.step_up_open = false;
                self.step_up_error = false;
                self.step_up_retry = None;
            }
            if route.target != Target::Watch {
                self.tracks_panel_open = false;
                self.speed_panel_open = false;
            }
            // Settings opens on its first place, unless a profile was opened from another.
            if route.screen != Some(ScreenName::Settings) && route.target != Target::Profiles {
                self.settings_tab = SettingsTab::Account;
            }
            self.forget_secrets();
            self.leave_managing();
            self.profile_menu_open = false;
            self.genres_from = None;
            self.detail_season_menu_open = false;
            self.door_languages_open = false;
            self.report = None;
            self.downloads_open = false;
            let was_title = self.on_a_title();
            let back_to = self.returning.take();
            if route.target == Target::Title {
                // The page it was opened from stays behind it, where it was.
                if !was_title {
                    self.under.clone_from(&self.route);
                }
                self.detail_down = back_to.unwrap_or(0.0);
            } else {
                self.down = back_to.unwrap_or(0.0);
                self.detail_down = 0.0;
                self.under = None;
                self.trail.clear();
            }
            self.route = Some(route.clone());
            self.notice = None;
            self.focus = None;
            if route.target == Target::SignIn {
                self.caret = self.first_empty();
            }
        }
        if let Some(device) = &view.device_sign_in {
            self.device = Some(device.clone());
        }
        if let Some(account) = &view.account {
            self.account = Some(account.clone());
            self.follow_account(account);
        }
        if let Some(gate) = &view.gate {
            self.shut_peek();
            self.gate = gate.ask;
            self.forget_secrets();
            if gate.ask {
                self.profile_menu_open = false;
                self.downloads_open = false;
                self.confirm_action = None;
                self.step_up_open = false;
                self.step_up_error = false;
                self.step_up_use_code = false;
                self.step_up_retry = None;
            } else {
                self.locked = None;
                self.held.came_from = None;
            }
            self.leave_managing();
        }
        if let Some(profiles) = &view.profiles {
            self.profiles.clone_from(&profiles.profiles);
        }
        if let Some(hello) = &view.hello {
            self.hello = Some(hello.clone());
        }
        if let Some(play) = &view.play {
            let changed = self.play.as_ref().is_none_or(|prev| {
                prev.title != play.title
                    || prev.episode != play.episode
                    || prev.attempt != play.attempt
            });
            if changed {
                self.failed_subtitles.clear();
                self.position_ms = 0;
                self.duration_ms = 0;
                self.duration_known = false;
                self.download_status = if self.is_downloaded(play.title, play.episode.as_ref()) {
                    DownloadStatus::Downloaded
                } else {
                    DownloadStatus::Idle
                };
                self.pending_download = None;
            }
            self.play = Some(play.clone());
        }
        let paused = self.is_paused();
        self.pause.follow(paused, Instant::now());
    }

    fn is_paused(&self) -> bool {
        self.face() == Face::Watch
            && self
                .play
                .as_ref()
                .is_some_and(|play| play.state == PlayState::Paused)
    }

    /// Any touch takes the pause screen down and starts its wait again. True when it was up.
    pub(super) fn stir(&mut self) -> bool {
        self.pause.stir(Instant::now())
    }

    /// The screen, laid out for a window this size.
    #[must_use]
    pub fn draw(&self, window: Window) -> Scene {
        self.last_window.set(window);
        let mut scene = Scene::new(self.face(), window);
        scene.rtl = self.rtl;
        scene.lang.clone_from(&self.lang);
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
            Face::NotFound => self.message_page(
                "problem.not_found",
                "problem.not_found.help",
                Some("nav.home"),
                &mut scene,
            ),
            Face::Upgrade => {
                self.message_page("problem.upgrade", "problem.upgrade.help", None, &mut scene)
            }
            Face::Waiting => browse::waiting(self, &mut scene),
        }
        if let Some(notice) = self.notice.as_ref().filter(|_| !self.says_trouble_itself()) {
            self.notice_bar(notice, &mut scene);
        }
        if self.rtl {
            // What grows does it about the same place, seen from the other side.
            for over in &mut scene.overs {
                over.about.0 = window.wide - over.about.0;
            }
            for part in &mut scene.parts {
                // The wall leans one way on a page of either direction, as a picture does.
                // Film-time controls stay in place across every language.
                if !part.keep_x && part.rect.wide < window.wide && part.turn == 0.0 {
                    let across = window.wide - part.rect.x - part.rect.wide;
                    part.rect.x = if part.past { across } else { across.max(0.0) };
                }
                if !part.ltr
                    && let Mark::Scrim { dir, .. } = &mut part.mark
                {
                    *dir = match *dir {
                        ScrimDir::LeftToRight => ScrimDir::RightToLeft,
                        ScrimDir::RightToLeft => ScrimDir::LeftToRight,
                        other => other,
                    };
                }
            }
        }
        for part in &mut scene.parts {
            if let Some(Touch::Field(which)) = part.touch {
                let typed = self.text_in(which);
                let eye = matches!(
                    which,
                    Field::Password | Field::NewPassword | Field::StepUpPassword
                );
                let shown = if which.secret() && !(eye && self.password_shown) {
                    "\u{2022}".repeat(typed.chars().count())
                } else {
                    typed.to_owned()
                };
                part.field_value = Some(shown);
            }
        }
        if let Some(idx) = self.focus
            && let Some(part) = scene.parts.get_mut(idx)
            && part.touch.is_some()
        {
            part.focused = true;
        }
        peek::tip(self, &mut scene);
        scene
    }

    fn message_page(
        &self,
        heading_key: &str,
        help_key: &str,
        button_key: Option<&str>,
        scene: &mut Scene,
    ) {
        let wide = scene.window.wide;
        let high = scene.window.high;
        let heading = self.text(heading_key);
        let help = self.text(help_key);
        let max_heading = (wide - 64.0).max(0.0);
        let max_help = max_heading.min(460.0);
        let head_lines = letters::lines_of(&heading, 28.0, 700, max_heading, usize::MAX).max(1);
        let head_h = head_lines as f64 * 34.0;
        let help_lines = letters::lines_of(&help, 16.0, 400, max_help, usize::MAX).max(1);
        let help_h = help_lines as f64 * 24.0;
        let btn_h = if button_key.is_some() { 44.0 } else { 0.0 };
        let total = head_h
            + 16.0
            + help_h
            + if button_key.is_some() {
                16.0 + btn_h
            } else {
                0.0
            };
        let mut y = ((high - total) / 2.0).max(32.0);
        scene.add(
            Part::words(
                Rect::new((wide - max_heading) / 2.0, y, max_heading, head_h),
                Ink::Text,
                heading,
                28.0,
                700,
            )
            .leading(34.0)
            .middle(),
        );
        y += head_h + 16.0;
        scene.add(
            Part::words(
                Rect::new((wide - max_help) / 2.0, y, max_help, help_h),
                Ink::Muted,
                help,
                16.0,
                400,
            )
            .leading(24.0)
            .middle(),
        );
        if let Some(key) = button_key {
            y += help_h + 16.0;
            let label = self.text(key);
            let btn_w =
                (letters::wide_of(&label, 15.0, 600) + 56.0).clamp(96.0, max_heading.max(96.0));
            let rect = Rect::new((wide - btn_w) / 2.0, y, btn_w, btn_h);
            scene.add(
                Part::plate(rect, Ink::Text, Corner::Button)
                    .touched(Touch::Does(Ask::Go(contract::address::HOME.to_owned())))
                    .saying(label.clone()),
            );
            scene.add(
                Part::words(
                    Rect::new(
                        rect.x + 28.0,
                        rect.y + (btn_h - 20.0) / 2.0,
                        rect.wide - 56.0,
                        20.0,
                    ),
                    Ink::Background,
                    label,
                    15.0,
                    600,
                )
                .middle(),
            );
        }
    }

    /// A press at this place in a window this size.
    pub fn click(&mut self, window: Window, x: f64, y: f64) -> Vec<Ask> {
        if self.stir() {
            return Vec::new();
        }
        let scene = self.draw(window);
        let Some(idx) = scene.at(x, y) else {
            return Vec::new();
        };
        let part = &scene.parts[idx];
        let Some(touch) = part.touch.clone() else {
            return Vec::new();
        };
        match touch {
            Touch::Field(field) => {
                self.caret = Some(field);
                self.focus = None;
                Vec::new()
            }
            Touch::Does(ask) => self.does(ask),
            Touch::Scrub => {
                if self.duration_ms == 0 || part.rect.wide <= 0.0 {
                    return Vec::new();
                }
                // Film time runs left to right in every language.
                let frac = ((x - part.rect.x) / part.rect.wide).clamp(0.0, 1.0);
                let to_ms = (self.duration_ms as f64 * frac).round() as u64;
                vec![Ask::Act(Action::Seek { to_ms })]
            }
        }
    }

    /// What a viewer says about a title shows at once wherever it is, before the server has heard it.
    fn keep_what_was_said(&mut self, command: &Command) {
        if let Command::Hide { title: hidden } = command
            && let Some(screen) = self.screen.as_mut()
        {
            for section in &mut screen.sections {
                if section.kind == contract::screen::SectionKind::Continue {
                    section.tiles.retain(|tile| tile.title != *hidden);
                }
            }
        }
        for detail in self.detail.iter_mut().chain(self.facts.values_mut()) {
            match command {
                Command::List { title, in_list } if *title == detail.title => {
                    detail.in_list = *in_list;
                }
                Command::Rate { title, rating } if *title == detail.title => {
                    detail.rating = *rating;
                }
                Command::Remind { title, on } if *title == detail.title => {
                    detail.reminder_set = *on;
                }
                _ => {}
            }
        }
    }

    /// How loud it is heard.
    const fn heard(&self) -> u8 {
        if self.muted { 0 } else { self.volume }
    }

    fn sound(&self) -> Vec<Ask> {
        vec![Ask::Volume(self.heard())]
    }

    /// What an ask from a part really does. Most are handed to the shell as they are; the ones
    /// that only move this surface are taken here, so a shell never sees them.
    fn does(&mut self, ask: Ask) -> Vec<Ask> {
        let stays = matches!(
            &ask,
            Ask::Local(LocalMove::Noop | LocalMove::Rate)
                | Ask::Act(Action::Command {
                    command: Command::List { .. } | Command::Rate { .. } | Command::Remind { .. }
                })
        );
        if !stays {
            self.shut_peek();
        }
        match ask {
            Ask::Act(Action::EnterProfile { profile, pin: None })
                if self.profile_is_locked(&profile) =>
            {
                self.locked = Some(profile);
                self.notice = None;
                self.caret = Some(Field::Pin);
                Vec::new()
            }
            Ask::Page { section, on } => {
                if let Some(found) = self
                    .screen
                    .iter()
                    .flat_map(|screen| &screen.sections)
                    .find(|candidate| candidate.id == section)
                {
                    let across = sizes::across(self.last_window.get().wide) as usize;
                    let last = found.tiles.len().saturating_sub(across);
                    let page = self.paged.entry(section.clone()).or_default();
                    page.step(on, across, last, self.reduce_motion);
                    let first = page.goes_to();
                    return self.more_titles(&section, first, across);
                }
                Vec::new()
            }
            Ask::Local(LocalMove::Noop) => Vec::new(),
            Ask::Local(LocalMove::Mute) => {
                self.muted = !self.muted;
                self.sound()
            }
            Ask::Local(LocalMove::Louder(up)) => {
                let to = if up {
                    self.volume.saturating_add(10).min(100)
                } else {
                    self.volume.saturating_sub(10)
                };
                self.does(Ask::Local(LocalMove::SoundAt(to)))
            }
            Ask::Local(LocalMove::SoundAt(to)) => {
                self.volume = to.min(100);
                self.muted = self.volume == 0;
                self.sound()
            }
            Ask::Go(address) => {
                if address.starts_with(contract::address::TITLE) {
                    let here = self.place();
                    self.trail.push(here);
                }
                vec![Ask::Go(address)]
            }
            Ask::Local(LocalMove::LeavePage) => {
                let (address, down) = self
                    .came_from
                    .take()
                    .unwrap_or_else(|| (contract::address::HOME.to_owned(), 0.0));
                self.returning = Some(down);
                vec![Ask::Go(address)]
            }
            Ask::Local(LocalMove::SearchFor(words)) => {
                self.typed.insert(Field::Search, words);
                self.caret = Some(Field::Search);
                self.search_now()
            }
            Ask::Local(LocalMove::Rate) => {
                self.open_rating();
                Vec::new()
            }
            Ask::Local(LocalMove::NamesFrom(first)) => {
                self.search.names_from = first;
                Vec::new()
            }
            Ask::Local(LocalMove::CloseTitle) => {
                let (address, down) = self
                    .trail
                    .pop()
                    .unwrap_or_else(|| (contract::address::HOME.to_owned(), 0.0));
                self.returning = Some(down);
                vec![Ask::Go(address)]
            }
            Ask::Act(Action::Command { command }) => {
                self.keep_what_was_said(&command);
                vec![Ask::Act(Action::Command { command })]
            }
            Ask::Local(LocalMove::ToggleProfileMenu) => {
                self.profile_menu_open = !self.profile_menu_open;
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleGenres) => {
                self.genres_from = self.genres_from.is_none().then_some(0);
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleTracksPanel) => {
                self.tracks_panel_open = !self.tracks_panel_open;
                self.focus = None;
                if self.tracks_panel_open {
                    self.speed_panel_open = false;
                    self.report = None;
                }
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleSpeedPanel) => {
                self.speed_panel_open = !self.speed_panel_open;
                self.focus = None;
                if self.speed_panel_open {
                    self.tracks_panel_open = false;
                    self.report = None;
                }
                Vec::new()
            }
            Ask::Local(LocalMove::DismissNotice) => {
                self.notice = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleSeasonMenu) => {
                self.detail_season_menu_open = !self.detail_season_menu_open;
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleDoorLanguages) => {
                self.door_languages_open = !self.door_languages_open;
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::SelectSeason(num)) => {
                self.detail_season_menu_open = false;
                self.detail_season_num = Some(num);
                if let Some(detail) = self.detail.as_ref()
                    && detail.seasons.iter().any(|s| s.number == num)
                {
                    let key = detail.title;
                    if self.loaded_season != Some((key, num)) {
                        self.loaded_season = Some((key, num));
                        self.detail_season = None;
                        return vec![Ask::Read {
                            id: format!("{SEASON_PREFIX}{key}:{num}"),
                            path: format!(
                                "/v1/titles/{}/{}/seasons/{num}",
                                key.kind().word(),
                                key.id()
                            ),
                        }];
                    }
                }
                Vec::new()
            }
            Ask::Local(LocalMove::CancelPin) => {
                self.locked = None;
                self.notice = None;
                self.caret = None;
                self.forget_secrets();
                self.back_from_faces()
            }
            Ask::Local(LocalMove::ManageProfiles) => {
                let managing = !self.managing;
                self.leave_managing();
                self.managing = managing;
                Vec::new()
            }
            Ask::Local(LocalMove::EditProfile(id)) => {
                self.close_profile();
                self.open_profile(id)
            }
            Ask::Local(LocalMove::ProfilePage(page)) => {
                self.turn_profile(page);
                Vec::new()
            }
            Ask::Local(LocalMove::ProfileUp) => {
                self.profile_up();
                if self.opened.is_none() {
                    return self.back_from_faces();
                }
                Vec::new()
            }
            Ask::Local(LocalMove::WearPicture(picture)) => {
                self.wear_picture(picture);
                Vec::new()
            }
            Ask::Local(LocalMove::SpeakProfile(code)) => self.speak_profile(code),
            Ask::Local(LocalMove::LockNext) => self.lock_next(),
            Ask::Local(LocalMove::AddProfile) => {
                self.close_profile();
                self.adding = true;
                self.caret = Some(Field::ProfileName);
                self.notice = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ToggleNewKids) => {
                self.new_kids = !self.new_kids;
                Vec::new()
            }
            Ask::Local(LocalMove::CloseProfile) => {
                self.close_profile();
                self.notice = None;
                self.back_from_faces()
            }
            Ask::Local(LocalMove::SaveProfile) if self.opened.is_some() => self.save_profile(),
            Ask::Local(LocalMove::SaveProfile) => {
                let name = self.text_in(Field::ProfileName).trim().to_owned();
                if name.is_empty() {
                    self.notice = Some(Notice {
                        label: "error.name".to_owned(),
                        text: String::new(),
                        action_label: None,
                        action_address: None,
                    });
                    return Vec::new();
                }
                vec![Ask::Request {
                    id: PROFILE_ADD_ID.to_owned(),
                    method: HttpMethod::Post,
                    path: "/v1/profiles".to_owned(),
                    body: WIRE.write(&ProfileCreate {
                        name,
                        kids: self.new_kids,
                    }),
                }]
            }
            Ask::Local(LocalMove::AskDeleteProfile) => {
                let may = self
                    .opened_profile()
                    .is_some_and(|(_, _, profile)| self.can_delete(profile));
                if let Some(open) = &mut self.opened {
                    open.asking = may;
                }
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::KeepProfile) => {
                if let Some(open) = &mut self.opened {
                    open.asking = false;
                }
                self.focus = None;
                Vec::new()
            }
            Ask::Local(LocalMove::DeleteProfile) => {
                let Some((_, _, profile)) = self
                    .opened_profile()
                    .filter(|(open, _, profile)| open.asking && self.can_delete(profile))
                else {
                    return Vec::new();
                };
                vec![Ask::Request {
                    id: PROFILE_DELETE_ID.to_owned(),
                    method: HttpMethod::Delete,
                    path: format!("/v1/profiles/{}", url_encode(&profile.id)),
                    body: None,
                }]
            }
            Ask::Local(LocalMove::OpenSignIn(mode)) => {
                self.sign_in_opened = mode;
                self.sign_in_mode = mode;
                self.focus = None;
                vec![Ask::Go(contract::address::SIGN_IN.to_owned())]
            }
            Ask::Local(LocalMove::SignInMode(mode)) => self.turn_to(mode),
            Ask::Local(LocalMove::SignInBack) => match self.sign_in_mode {
                mode if mode == self.sign_in_opened || mode == SignInMode::Password => {
                    vec![Ask::Go(contract::address::START.to_owned())]
                }
                SignInMode::RecoveryFinish => self.turn_to(SignInMode::RecoveryEmail),
                _ => self.turn_to(SignInMode::Password),
            },
            Ask::Local(LocalMove::ShowPassword) => {
                self.password_shown = !self.password_shown;
                Vec::new()
            }
            Ask::Local(LocalMove::SignInSubmit) => {
                if let Some(empty) = self.first_empty() {
                    self.caret = Some(empty);
                    self.focus = None;
                    return Vec::new();
                }
                let action = self.sign_in_action();
                self.act_on_account(action)
            }
            Ask::Local(LocalMove::SendAgain(step)) => {
                let email = self.text_in(Field::Email).to_owned();
                if email.trim().is_empty() {
                    self.caret = Some(Field::Email);
                    self.focus = None;
                    return Vec::new();
                }
                self.act_on_account(Some(if step == AccountStep::StartRecovery {
                    Action::StartRecovery { email }
                } else {
                    Action::SendCode { email }
                }))
            }
            Ask::Local(LocalMove::AnswerDevice(yes)) => {
                let user_code = self.text_in(Field::Code).to_owned();
                self.act_on_account(Some(if yes {
                    Action::ApproveDevice { user_code }
                } else {
                    Action::DenyDevice { user_code }
                }))
            }
            Ask::Local(LocalMove::Speak(code)) => {
                self.door_languages_open = false;
                self.lang.clone_from(&code);
                self.help_loaded = false;
                self.help_unavailable = false;
                vec![Self::speak(&code)]
            }
            Ask::Local(LocalMove::ToggleAutoplayNext) => {
                self.autoplay_next = !self.autoplay_next;
                vec![Ask::Act(Action::Command {
                    command: Command::Setting {
                        key: SettingKey::AutoplayNext,
                        value: if self.autoplay_next { "true" } else { "false" }.to_owned(),
                    },
                })]
            }
            Ask::Local(LocalMove::ToggleAutoplayPreviews) => {
                self.autoplay_previews = !self.autoplay_previews;
                vec![Ask::Act(Action::Command {
                    command: Command::Setting {
                        key: SettingKey::AutoplayPreviews,
                        value: if self.autoplay_previews {
                            "true"
                        } else {
                            "false"
                        }
                        .to_owned(),
                    },
                })]
            }
            Ask::Local(LocalMove::OpenDownloads) => {
                self.profile_menu_open = false;
                self.open_downloads()
            }
            Ask::Local(LocalMove::CloseDownloads) => {
                self.downloads_open = false;
                self.download_error = None;
                Vec::new()
            }
            Ask::Local(LocalMove::RequestDownload) => {
                let Some(play) = self.play.as_ref() else {
                    return Vec::new();
                };
                let (Some(play_id), Some(attempt_id), Some(scope)) = (
                    play.download_play_id.as_deref(),
                    play.attempt.as_deref(),
                    self.active_download_scope(),
                ) else {
                    return Vec::new();
                };
                if play_id.is_empty()
                    || play_id.len() > 128
                    || !play_id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Vec::new();
                }
                let req_id = format!("{DOWNLOAD_GRANT_PREFIX}{play_id}:{attempt_id}");
                self.download_status = DownloadStatus::Downloading;
                self.pending_download =
                    Some((req_id.clone(), play.title, play.episode.clone(), scope));
                vec![Ask::Request {
                    id: req_id,
                    method: HttpMethod::Post,
                    path: format!("/v1/play/{play_id}/download"),
                    body: WIRE.write(&DownloadGrantRequest {
                        attempt_id: attempt_id.to_owned(),
                    }),
                }]
            }
            Ask::Local(LocalMove::OpenNotification { id, title, unread }) => {
                let mut out = Vec::new();
                if unread {
                    if let Some(end) = self.notifications.iter().position(|item| item.id == id) {
                        for item in &mut self.notifications[..=end] {
                            if item.unread {
                                self.unread_notifications =
                                    self.unread_notifications.saturating_sub(1);
                            }
                            item.unread = false;
                        }
                    }
                    out.push(Ask::Request {
                        id: NOTIFICATIONS_READ_ID.to_owned(),
                        method: HttpMethod::Post,
                        path: "/v1/notifications/read".to_owned(),
                        body: WIRE.write(&NotificationRead { up_to: id }),
                    });
                }
                out.push(Ask::Go(format!(
                    "{}{}-{}",
                    contract::address::TITLE,
                    title.kind().word(),
                    title.id()
                )));
                out
            }
            Ask::Local(LocalMove::ReloadNotifications) => {
                if self.notifications_asking {
                    return Vec::new();
                }
                let Some(key) = self.notifications_count_for.as_deref() else {
                    return Vec::new();
                };
                self.notifications_asking = true;
                self.notifications_error = None;
                vec![Ask::Read {
                    id: format!("{NOTIFICATIONS_PREFIX}{key}"),
                    path: "/v1/notifications".to_owned(),
                }]
            }
            Ask::Local(LocalMove::LoadMoreNotifications(cursor)) => {
                if self.notifications_asking || cursor.trim().is_empty() {
                    return Vec::new();
                }
                let Some(key) = self.notifications_count_for.as_deref() else {
                    return Vec::new();
                };
                self.notifications_asking = true;
                self.notifications_error = None;
                vec![Ask::Read {
                    id: format!("{NOTIFICATIONS_MORE_PREFIX}{key}"),
                    path: format!("/v1/notifications?cursor={}", url_encode(&cursor)),
                }]
            }
            Ask::Local(LocalMove::OpenHelpArticle(slug)) => vec![Ask::Read {
                id: HELP_ARTICLE_ID.to_owned(),
                path: format!(
                    "/v1/help/articles/{}?lang={}",
                    url_encode(&slug),
                    url_encode(&self.lang)
                ),
            }],
            Ask::Local(LocalMove::OpenHelpPolicy(id)) => vec![Ask::Read {
                id: HELP_POLICY_ID.to_owned(),
                path: format!(
                    "/v1/help/policies/{}?lang={}",
                    url_encode(&id),
                    url_encode(&self.lang)
                ),
            }],
            Ask::Local(LocalMove::HelpBack) => {
                if self.help_missing || self.help_article.is_some() || self.help_policy.is_some() {
                    self.help_article = None;
                    self.help_policy = None;
                    self.help_missing = false;
                } else {
                    self.help_results = None;
                    self.typed.remove(&Field::HelpSearch);
                }
                self.down = 0.0;
                Vec::new()
            }
            Ask::Local(LocalMove::HelpFold(at)) => {
                if !self.help_open.remove(&at) {
                    self.help_open.insert(at);
                }
                Vec::new()
            }
            Ask::Local(LocalMove::ClearHelpSearch) => {
                self.help_results = None;
                self.down = 0.0;
                Vec::new()
            }
            Ask::Local(LocalMove::CheckNetwork) => {
                self.help_net_status = None;
                vec![Ask::Read {
                    id: HELP_NET_CHECK_ID.to_owned(),
                    path: "/v1/hello".to_owned(),
                }]
            }
            Ask::Local(LocalMove::Settings(what)) => self.settings_does(what),
            Ask::Local(LocalMove::Report(what)) => self.report_does(what),
            Ask::Local(LocalMove::SettingsTab(tab)) => {
                self.settings_tab = tab;
                self.confirm_action = None;
                self.focus = None;
                self.settings_turned();
                self.down = 0.0;
                if tab == SettingsTab::Devices
                    && !self.devices_loaded
                    && self.active_profile_is_adult()
                {
                    self.devices_loaded = true;
                    return vec![Ask::Read {
                        id: DEVICES_LIST_ID.to_owned(),
                        path: "/v1/devices".to_owned(),
                    }];
                }
                Vec::new()
            }
            Ask::Local(LocalMove::AskConfirm(action)) => {
                self.confirm_action = Some(action);
                Vec::new()
            }
            Ask::Local(LocalMove::ConfirmCancel) => {
                self.confirm_action = None;
                Vec::new()
            }
            Ask::Local(LocalMove::ConfirmProceed) => {
                let Some(action) = self.confirm_action.take() else {
                    return Vec::new();
                };
                match action {
                    ConfirmAction::Transfer => self.transfer_ask(),
                    ConfirmAction::ClearHistory => {
                        self.history_cleared();
                        vec![Ask::Act(Action::Command {
                            command: Command::ClearHistory,
                        })]
                    }
                    ConfirmAction::SignOutEverywhere => {
                        vec![Ask::Act(Action::SignOut { everywhere: true })]
                    }
                    ConfirmAction::DeleteAccount => vec![Ask::Request {
                        id: ACCOUNT_DELETE_ID.to_owned(),
                        method: HttpMethod::Delete,
                        path: "/v1/account".to_owned(),
                        body: None,
                    }],
                    ConfirmAction::RemoveOtherDevices => vec![Ask::Request {
                        id: DEVICES_REMOVE_OTHERS_ID.to_owned(),
                        method: HttpMethod::Delete,
                        path: "/v1/devices".to_owned(),
                        body: None,
                    }],
                    ConfirmAction::RemoveDevice(id) => vec![Ask::Request {
                        id: format!("{DEVICES_REMOVE_ONE_PREFIX}{id}"),
                        method: HttpMethod::Delete,
                        path: format!("/v1/devices?id={}", url_encode(&id)),
                        body: None,
                    }],
                }
            }
            Ask::Local(LocalMove::StepUpToggleCode) => {
                self.forget_secrets();
                if self.step_up_use_code {
                    self.step_up_use_code = false;
                    self.step_up_error = false;
                    self.caret = Some(Field::StepUpPassword);
                    Vec::new()
                } else {
                    let email = self
                        .session
                        .as_ref()
                        .and_then(|s| s.email.clone())
                        .unwrap_or_default();
                    if email.trim().is_empty() {
                        self.step_up_error = true;
                        return Vec::new();
                    }
                    vec![Ask::Request {
                        id: STEPUP_CODE_ID.to_owned(),
                        method: HttpMethod::Post,
                        path: "/v1/auth/code".to_owned(),
                        body: WIRE.write(&CodeSend { email }),
                    }]
                }
            }
            Ask::Local(LocalMove::StepUpCancel) => {
                self.step_up_open = false;
                self.step_up_error = false;
                self.step_up_use_code = false;
                self.step_up_retry = None;
                self.caret = None;
                self.forget_secrets();
                Vec::new()
            }
            Ask::Local(LocalMove::StepUpSubmit) => {
                let payload = if self.step_up_use_code {
                    let code = normalize_code(self.text_in(Field::StepUpCode));
                    if code.is_empty() {
                        self.step_up_error = true;
                        return Vec::new();
                    }
                    Confirm {
                        password: None,
                        code: Some(code),
                    }
                } else {
                    let pw = self.text_in(Field::StepUpPassword).to_owned();
                    if pw.is_empty() {
                        self.step_up_error = true;
                        return Vec::new();
                    }
                    Confirm {
                        password: Some(pw),
                        code: None,
                    }
                };
                self.forget_secrets();
                self.typed.remove(&Field::StepUpCode);
                self.caret = None;
                vec![Ask::Request {
                    id: STEPUP_CONFIRM_ID.to_owned(),
                    method: HttpMethod::Post,
                    path: "/v1/auth/confirm".to_owned(),
                    body: WIRE.write(&payload),
                }]
            }
            Ask::Act(Action::SelectText { .. } | Action::SelectAudio { .. }) => {
                self.failed_subtitles.clear();
                self.tracks_panel_open = false;
                self.caret = None;
                vec![ask]
            }
            Ask::Act(Action::SetRate { .. }) => {
                self.speed_panel_open = false;
                self.caret = None;
                vec![ask]
            }
            // The card stays until the profile opens: a refusal is said in it, over empty boxes.
            Ask::Act(Action::EnterProfile { pin: Some(pin), .. })
                if self.asks_pin() && pin.chars().count() < self.pin_digits() =>
            {
                self.caret = Some(Field::Pin);
                Vec::new()
            }
            ask @ Ask::Act(Action::EnterProfile { pin: Some(_), .. }) if self.asks_pin() => {
                self.forget_secrets();
                self.notice = None;
                self.caret = Some(Field::Pin);
                vec![ask]
            }
            other => {
                self.profile_menu_open = false;
                self.genres_from = None;
                self.detail_season_menu_open = false;
                self.forget_secrets();
                self.caret = None;
                vec![other]
            }
        }
    }

    /// Whether the picker offers to change the profiles: to a member, and never from inside a
    /// child's profile.
    fn may_manage_profiles(&self) -> bool {
        self.signed_in()
            && !self
                .session
                .as_ref()
                .and_then(|session| session.profile.as_deref())
                .is_some_and(|id| self.profiles.iter().any(|p| p.id == id && p.kids))
    }

    /// The first profile of an account stays, and so does the one that is watching.
    fn can_delete(&self, profile: &Profile) -> bool {
        let watching = self.session.as_ref().and_then(|s| s.profile.as_deref());
        !profile.main && watching != Some(profile.id.as_str())
    }

    fn close_profile(&mut self) {
        self.opened = None;
        self.adding = false;
        self.new_kids = false;
        self.focus = None;
        if self.caret == Some(Field::ProfileName) {
            self.caret = None;
        }
        self.typed.remove(&Field::ProfileName);
        self.forget_secrets();
        self.down = 0.0;
    }

    fn leave_managing(&mut self) {
        self.close_profile();
        self.managing = false;
    }

    /// Whether the card for a profile's PIN is up.
    fn asks_pin(&self) -> bool {
        self.face() == Face::Gate && self.locked.is_some()
    }

    fn profile_is_locked(&self, id: &str) -> bool {
        self.profiles
            .iter()
            .any(|profile| profile.id == id && profile.has_pin)
    }

    /// One character typed into whichever field the caret is in. A character typed with the caret
    /// nowhere is dropped rather than going into the last field that had it. The last digit of a
    /// profile's PIN sends it.
    pub fn typed(&mut self, mark: char) -> Vec<Ask> {
        if mark.is_control() {
            return Vec::new();
        }
        let Some(field) = self.caret else {
            return Vec::new();
        };
        // A code and a PIN have a box for each digit and none for anything else.
        let boxes = match field {
            Field::Code if self.face() == Face::SignIn => Some(self.code_digits() as usize),
            Field::Pin => Some(self.pin_digits()),
            _ => None,
        };
        if let Some(boxes) = boxes {
            let full = self.text_in(field).chars().count() >= boxes;
            if full || !mark.is_numeric() {
                return Vec::new();
            }
        }
        self.typed.entry(field).or_default().push(mark);
        if field == Field::Search {
            self.search_soon();
        }
        if self.asks_pin() && self.text_in(Field::Pin).chars().count() >= self.pin_digits() {
            return self.submit();
        }
        Vec::new()
    }

    /// Backspace.
    pub fn rubbed(&mut self) {
        if let Some(field) = self.caret {
            self.typed.entry(field).or_default().pop();
            if field == Field::Search {
                self.search_soon();
            }
        }
    }

    /// Enter: what the screen that is up does with what has been typed. It needs no window,
    /// because what a key does is the screen's and not the layout's.
    pub fn submit(&mut self) -> Vec<Ask> {
        if self.step_up_open {
            return self.does(Ask::Local(LocalMove::StepUpSubmit));
        }
        let ask = match self.face() {
            Face::Door => Some(Ask::Local(LocalMove::OpenSignIn(SignInMode::Join))),
            Face::SignIn => Some(Ask::Local(LocalMove::SignInSubmit)),
            Face::Gate if self.adding => Some(Ask::Local(LocalMove::SaveProfile)),
            Face::Gate if self.opened.is_some() => {
                self.opened.as_ref().and_then(|open| match open.page {
                    profile::Page::Edit => Some(Ask::Local(LocalMove::SaveProfile)),
                    profile::Page::Password | profile::Page::Pin | profile::Page::PinAgain => {
                        Some(Ask::Local(LocalMove::LockNext))
                    }
                    _ => None,
                })
            }
            Face::Gate if self.text_in(Field::Pin).chars().count() < self.pin_digits() => {
                self.caret = self.locked.is_some().then_some(Field::Pin);
                None
            }
            Face::Gate => self.locked.clone().map(|profile| {
                Ask::Act(Action::EnterProfile {
                    profile,
                    pin: Some(self.text_in(Field::Pin).to_owned()),
                })
            }),
            Face::Activate => Some(Ask::Local(LocalMove::AnswerDevice(true))),
            Face::Browse
                if self
                    .route
                    .as_ref()
                    .is_some_and(|r| r.screen == Some(ScreenName::Search)) =>
            {
                return self.search_now();
            }
            Face::Browse
                if self
                    .route
                    .as_ref()
                    .is_some_and(|r| r.screen == Some(ScreenName::Settings)) =>
            {
                self.settings_submit()
            }
            Face::Browse
                if self
                    .route
                    .as_ref()
                    .is_some_and(|r| r.screen == Some(ScreenName::Help)) =>
            {
                Some(self.help_search_ask())
            }
            _ => None,
        };
        match ask {
            Some(ask) => self.does(ask),
            None => Vec::new(),
        }
    }

    pub(super) fn help_search_ask(&self) -> Ask {
        let trimmed = self.text_in(Field::HelpSearch).trim();
        if trimmed.is_empty() {
            return Ask::Local(LocalMove::ClearHelpSearch);
        }
        Ask::Read {
            id: HELP_SEARCH_ID.to_owned(),
            path: format!(
                "/v1/help/search?q={}&lang={}",
                url_encode(trimmed),
                url_encode(&self.lang)
            ),
        }
    }

    fn open_step_up(&mut self, retry: StepUpRetry) {
        self.step_up_open = true;
        self.step_up_error = false;
        self.step_up_use_code = false;
        self.step_up_retry = Some(retry);
        self.caret = Some(Field::StepUpPassword);
    }

    fn retry_asks(&mut self, retry: StepUpRetry) -> Vec<Ask> {
        vec![match retry {
            StepUpRetry::LoadDevices => Ask::Read {
                id: DEVICES_LIST_ID.to_owned(),
                path: "/v1/devices".to_owned(),
            },
            StepUpRetry::Export => return self.settings_does(SettingsMove::Export),
            StepUpRetry::Transfer => return self.transfer_ask(),
            StepUpRetry::DeleteAccount => Ask::Request {
                id: ACCOUNT_DELETE_ID.to_owned(),
                method: HttpMethod::Delete,
                path: "/v1/account".to_owned(),
                body: None,
            },
            StepUpRetry::RemoveOtherDevices => Ask::Request {
                id: DEVICES_REMOVE_OTHERS_ID.to_owned(),
                method: HttpMethod::Delete,
                path: "/v1/devices".to_owned(),
                body: None,
            },
            StepUpRetry::RemoveDevice(id) => Ask::Request {
                id: format!("{DEVICES_REMOVE_ONE_PREFIX}{id}"),
                method: HttpMethod::Delete,
                path: format!("/v1/devices?id={}", url_encode(&id)),
                body: None,
            },
        }]
    }

    /// Turn to another page of signing in. What was typed for the last one goes, and the address
    /// stays.
    fn turn_to(&mut self, mode: SignInMode) -> Vec<Ask> {
        self.forget_secrets();
        self.typed.remove(&Field::Code);
        self.sign_in_mode = mode;
        self.password_shown = false;
        self.notice = None;
        self.focus = None;
        self.down = 0.0;
        self.caret = self.first_empty();
        if mode == SignInMode::Phone {
            self.phone_asked = true;
            let device_name = match std::env::consts::OS {
                "macos" => "Mac",
                "windows" => "Windows",
                _ => "Linux",
            };
            return vec![Ask::Act(Action::DeviceSignIn {
                device_name: device_name.to_owned(),
            })];
        }
        self.stop_phone().into_iter().collect()
    }

    /// The core keeps a code only while the page that shows it is up, however it is left.
    fn stop_phone(&mut self) -> Option<Ask> {
        let shows = self.face() == Face::SignIn && self.sign_in_mode == SignInMode::Phone;
        if !self.phone_asked || shows {
            return None;
        }
        self.phone_asked = false;
        self.device = None;
        Some(Ask::Act(Action::DeviceSignInStop))
    }

    fn act_on_account(&mut self, action: Option<Action>) -> Vec<Ask> {
        let Some(action) = action.filter(|_| !self.sending()) else {
            return Vec::new();
        };
        self.notice = None;
        self.focus = None;
        self.caret = None;
        self.password_shown = false;
        self.forget_secrets();
        vec![Ask::Act(action)]
    }

    /// Moves on when the core says a code is on its way, and goes back to the line to try again
    /// when it says no.
    fn follow_account(&mut self, now: &AccountStepView) {
        match self.face() {
            Face::SignIn => {}
            Face::Activate if now.state == AccountStepState::Failed => {
                self.caret = Some(Field::Code);
                return;
            }
            _ => return,
        }
        match (now.state, now.step) {
            (
                AccountStepState::Done,
                step @ (AccountStep::SendCode | AccountStep::StartRecovery),
            ) => {
                self.sign_in_mode = if step == AccountStep::SendCode {
                    SignInMode::EmailCode
                } else {
                    SignInMode::RecoveryFinish
                };
                self.typed.remove(&Field::Code);
                self.notice = None;
                self.down = 0.0;
                self.resend_at = now
                    .resend_in
                    .map(|s| Instant::now() + Duration::from_secs(u64::from(s)));
                self.caret = self.first_empty();
            }
            (AccountStepState::Failed, step) => {
                if matches!(step, AccountStep::SignInCode | AccountStep::FinishRecovery) {
                    self.typed.remove(&Field::Code);
                }
                self.caret = self.first_empty();
            }
            _ => {}
        }
    }

    /// Whole seconds until another code may be asked for.
    pub(super) fn resend_left(&self) -> u64 {
        self.resend_at
            .map(|at| at.saturating_duration_since(Instant::now()))
            .map_or(0, |left| left.as_millis().div_ceil(1000) as u64)
    }

    /// How long until what is drawn changes with nothing happening: a countdown on screen.
    #[must_use]
    pub fn redraw_in(&self) -> Option<Duration> {
        let now = Instant::now();
        let due = self.search.due().map(|at| {
            at.saturating_duration_since(now)
                .max(Duration::from_millis(1))
        });
        let peek = self.peek.due().map(|at| {
            at.saturating_duration_since(now)
                .max(Duration::from_millis(1))
        });
        let paging = self
            .paged
            .values()
            .any(browse::RowPaging::moving)
            .then(|| Duration::from_millis(16));
        let pause = self.pause.due().map(|at| {
            at.saturating_duration_since(now)
                .max(Duration::from_millis(1))
        });
        [self.countdown(), due, peek, paging, pause]
            .into_iter()
            .flatten()
            .min()
    }

    /// What was waiting for this moment: the words in Search, once the typing has stopped, and what
    /// comes up under a pointer that has rested.
    pub fn tick(&mut self, now: Instant) -> Vec<Ask> {
        for page in self.paged.values_mut() {
            page.advance(now);
        }
        let mut asks = self.peek_tick(now);
        asks.extend(self.more_rows());
        let busy = self.tracks_panel_open || self.speed_panel_open || self.report.is_some();
        self.pause.tick(busy, now);
        if self.search.due().is_some_and(|at| at <= now) {
            asks.extend(self.search_now());
        }
        asks
    }

    /// Honor the window system's motion preference for the rows, including a move in progress.
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        self.reduce_motion = reduce;
        if reduce {
            for page in self.paged.values_mut() {
                page.finish();
            }
        }
    }

    /// How long until the count beside a code changes.
    fn countdown(&self) -> Option<Duration> {
        let counts = self.face() == Face::SignIn
            && matches!(
                self.sign_in_mode,
                SignInMode::EmailCode | SignInMode::RecoveryFinish
            );
        let left = self
            .resend_at
            .filter(|_| counts)?
            .saturating_duration_since(Instant::now());
        (!left.is_zero()).then(|| Duration::from_millis(u64::from(left.subsec_millis()).max(1) + 5))
    }

    /// The pages of signing in say what went wrong beside the lines it is about.
    fn says_trouble_itself(&self) -> bool {
        match self.face() {
            Face::SignIn => self.sign_in_mode != SignInMode::Phone,
            Face::Activate => true,
            Face::Gate => self.opened.is_some() || self.adding || self.locked.is_some(),
            // The player's own card gives the reason a title does not play.
            Face::Watch => self
                .play
                .as_ref()
                .is_some_and(|play| play.state == PlayState::Failed),
            _ => false,
        }
    }

    pub(super) fn trouble(&self) -> Option<String> {
        self.notice
            .as_ref()
            .map(|notice| self.said(notice))
            .filter(|said| !said.is_empty())
    }

    pub(super) fn code_digits(&self) -> u32 {
        self.hello
            .as_ref()
            .map_or(4, |hello| hello.limits.code_digits)
    }

    pub(super) fn code_minutes(&self) -> u32 {
        self.hello
            .as_ref()
            .map_or(15, |hello| hello.limits.code_valid_s / 60)
    }

    pub(super) fn password_min(&self) -> u32 {
        self.hello
            .as_ref()
            .map_or(8, |hello| hello.limits.password_min)
    }

    /// Whether the account has room for one more profile.
    pub(super) fn may_add_profile(&self) -> bool {
        self.may_manage_profiles()
            && self.profiles.len()
                < self
                    .hello
                    .as_ref()
                    .map_or(5, |hello| hello.limits.profiles_max as usize)
    }

    pub(super) fn signed_in(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.state == SessionState::SignedIn)
    }

    /// Fail-closed check: true only when signed in on a confirmed non-Kids profile.
    pub(super) fn active_profile_is_adult(&self) -> bool {
        if !self.signed_in()
            || self
                .route
                .as_ref()
                .is_some_and(|r| r.target == Target::KidsHome)
        {
            return false;
        }
        let Some(profile_id) = self.session.as_ref().and_then(|s| s.profile.as_deref()) else {
            return false;
        };
        self.profiles.iter().any(|p| p.id == profile_id && !p.kids)
    }

    /// The CLDR plural category a count takes in a language, matching `apps/web/src/surfaces/words.rs`
    /// and `Theme.kt`.
    #[must_use]
    pub(super) fn plural_of(n: u32, lang: &str) -> &'static str {
        let lang = lang.split('-').next().unwrap_or(lang);
        match lang {
            "ar" => match n {
                0 => "zero",
                1 => "one",
                2 => "two",
                _ if (3..=10).contains(&(n % 100)) => "few",
                _ if (11..=99).contains(&(n % 100)) => "many",
                _ => "other",
            },
            "ru" | "uk" => match (n % 10, n % 100) {
                (1, hundred) if hundred != 11 => "one",
                (2..=4, hundred) if !(12..=14).contains(&hundred) => "few",
                _ => "many",
            },
            "pl" => match (n, n % 10, n % 100) {
                (1, _, _) => "one",
                (_, 2..=4, hundred) if !(12..=14).contains(&hundred) => "few",
                _ => "many",
            },
            "he" | "iw" => match n {
                1 => "one",
                2 => "two",
                _ => "other",
            },
            "ja" | "ko" | "zh" => "other",
            "fa" => {
                if n == 1 {
                    "one"
                } else {
                    "other"
                }
            }
            "fr" | "pt" | "hi" => {
                if n <= 1 {
                    "one"
                } else {
                    "other"
                }
            }
            _ => {
                if n == 1 {
                    "one"
                } else {
                    "other"
                }
            }
        }
    }

    /// A counted string: `{base}.{form}` for the language's plural category, falling back through
    /// `other`, `many`, and `one`, with `{n}` filled in the active digit family.
    pub(super) fn counted(&self, base: &str, n: u32) -> Option<String> {
        let form = Self::plural_of(n, &self.lang);
        let digits = self.in_digits(&n.to_string());
        [form, "other", "many", "one"]
            .into_iter()
            .find_map(|kind| self.filled(&format!("{base}.{kind}"), "n", &digits))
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

    /// Parse a strict `YYYY-MM-DD` calendar day, verifying month and leap-year day bounds.
    pub(super) fn parse_iso_day(raw: &str) -> Option<(i32, u32, u32)> {
        let mut parts = raw.trim().split('-');
        let year_s = parts.next()?;
        let month_s = parts.next()?;
        let day_s = parts.next()?;
        if parts.next().is_some()
            || year_s.len() != 4
            || month_s.len() != 2
            || day_s.len() != 2
            || !year_s.bytes().all(|b| b.is_ascii_digit())
            || !month_s.bytes().all(|b| b.is_ascii_digit())
            || !day_s.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let year: i32 = year_s.parse().ok()?;
        let month: u32 = month_s.parse().ok()?;
        let day: u32 = day_s.parse().ok()?;
        let max_day = Self::days_in_month(year, month)?;
        (1..=max_day).contains(&day).then_some((year, month, day))
    }

    fn days_in_month(year: i32, month: u32) -> Option<u32> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        Some(match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        })
    }

    fn utc_today() -> (i32, u32, u32) {
        let days = i64::try_from(now_ms() / 86_400_000).unwrap_or(0) + 719_468;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let of_year = day - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let d = (of_year - (153 * month + 2) / 5 + 1) as u32;
        let m = if month < 10 { month + 3 } else { month - 9 } as u32;
        let y = (year + era * 400 + i64::from(m <= 2)) as i32;
        (y, m, d)
    }

    fn more_than_11_months_away(target: (i32, u32, u32), today: (i32, u32, u32)) -> bool {
        let total_months = today.0 * 12 + (today.1 as i32 - 1) + 11;
        let limit_year = total_months.div_euclid(12);
        let limit_month = (total_months.rem_euclid(12) + 1) as u32;
        let limit_day = today
            .2
            .min(Self::days_in_month(limit_year, limit_month).unwrap_or(28));
        target > (limit_year, limit_month, limit_day)
    }

    /// Format an ISO calendar day (`YYYY-MM-DD`) as `"29 December 2026"` (`en-GB`).
    /// Returns empty when the day cannot be read, never the raw ISO text.
    pub(super) fn format_iso_day(raw: &str) -> String {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let Some((year, month, day)) = Self::parse_iso_day(raw) else {
            return String::new();
        };
        format!("{day} {} {year}", MONTHS[(month - 1) as usize])
    }

    /// Format an ISO calendar day (`YYYY-MM-DD`) as `"29 December 2026"` (`en-GB`) in the active
    /// digit family. Returns empty when the day cannot be read, never the raw ISO text.
    pub(super) fn readable_day(&self, raw: &str) -> String {
        let formatted = Self::format_iso_day(raw);
        if formatted.is_empty() {
            formatted
        } else {
            self.in_digits(&formatted)
        }
    }

    /// Format an upcoming release day (`YYYY-MM-DD`) as `"14 January"`, adding the year only when
    /// it is more than 11 months after `today`. Returns `(formatted, includes_year)` or `None` when
    /// the day cannot be read.
    pub(super) fn readable_coming_day_from(
        &self,
        raw: &str,
        today: (i32, u32, u32),
    ) -> Option<(String, bool)> {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let (year, month, day) = Self::parse_iso_day(raw)?;
        let with_year = Self::more_than_11_months_away((year, month, day), today);
        let month_name = MONTHS[(month - 1) as usize];
        let plain = if with_year {
            format!("{day} {month_name} {year}")
        } else {
            format!("{day} {month_name}")
        };
        Some((self.in_digits(&plain), with_year))
    }

    pub(super) fn readable_coming_day(&self, raw: &str) -> Option<(String, bool)> {
        self.readable_coming_day_from(raw, Self::utc_today())
    }

    /// A wheel or a two finger drag on a page of rows, or on the title page over it.
    pub fn wheel(&mut self, window: Window, by: f64) {
        self.shut_peek();
        if self.face() == Face::SignIn {
            let travel = door::sign_in_travel(self, window);
            self.down = (self.down.min(travel) + by).clamp(0.0, travel);
            return;
        }
        if self.face() == Face::Gate && self.opened.is_some() {
            let travel = profile::travel(self, window);
            self.down = (self.down.min(travel) + by).clamp(0.0, travel);
            return;
        }
        if self.face() != Face::Browse {
            return;
        }
        if self.title_page_open() {
            let travel = title::travel(self, window);
            // From where the page really is: a shorter season can have pulled it up since.
            self.detail_down = (self.detail_down.min(travel) + by).clamp(0.0, travel);
            return;
        }
        if self.genres_from.is_some() {
            browse::turn_genres(self, window, by);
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
    fn said(&self, notice: &Notice) -> String {
        if notice.text.is_empty() {
            self.maybe_text(&notice.label)
                .or_else(|| self.maybe_text(FAILED))
                .unwrap_or_default()
        } else {
            notice.text.clone()
        }
    }

    fn notice_bar(&self, notice: &Notice, scene: &mut Scene) {
        let said = self.said(notice);
        if said.is_empty() {
            return;
        }
        let wide = scene.window.wide;
        let high = scene.window.high;
        let close = self.text("say.close");
        let close_w = if close.is_empty() {
            0.0
        } else {
            letters::wide_of(&close, 13.0, 500) + 16.0
        };
        let max_w = (wide - 32.0).max(0.0);
        let max_text = (max_w - 40.0 - close_w).max(0.0);
        let text_w = letters::wide_of(&said, 14.0, 500).min(max_text);
        let box_w = (text_w + close_w + 40.0).min(max_w);
        let box_h = 44.0;
        let bottom = if self.face() == Face::Watch {
            136.0
        } else {
            32.0
        };
        let rect = Rect::new(
            (wide - box_w) / 2.0,
            (high - bottom - box_h).max(16.0),
            box_w,
            box_h,
        );
        scene.add(Part::plate(rect, Ink::Raised, Corner::Button).border(Ink::Text, 0.12, 1.0));
        scene.add(Part::words(
            Rect::new(rect.x + 20.0, rect.y + 12.0, text_w, 20.0),
            Ink::Text,
            said,
            14.0,
            500,
        ));
        if !close.is_empty() {
            let btn = Rect::new(
                rect.right() - 20.0 - (close_w - 16.0),
                rect.y,
                close_w,
                box_h,
            );
            scene.add(
                Part::words(
                    Rect::new(btn.x, rect.y + 12.0, close_w - 16.0, 20.0),
                    Ink::Muted,
                    close.clone(),
                    13.0,
                    500,
                )
                .middle()
                .touched(Touch::Does(Ask::Local(LocalMove::DismissNotice)))
                .saying(close),
            );
        }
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

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn is_step_up_403(status: u32, body: &[u8]) -> bool {
    status == 403
        && WIRE
            .read::<ErrorBody>(body)
            .is_some_and(|err| err.code == ErrorCode::StepUpRequired)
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

    /// The page, the menu and the title of one profile are gone as soon as another is in use, and
    /// a title that stays open is read again for the one who looks now.
    #[test]
    fn nothing_of_the_profile_that_was_left_stays_on_screen() {
        let inside = |profile: &str| contract::core_msg::SessionView {
            state: contract::core_msg::SessionState::SignedIn,
            user_id: Some("u1".to_owned()),
            email: None,
            expires_at_ms: None,
            profile: Some(profile.to_owned()),
            scope: Some(format!("u1/{profile}")),
            ended: None,
        };
        let on_the_title: contract::core_msg::RouteTarget =
            serde_json::from_str(r#"{"target":"title","title":"movie:7"}"#).expect("a route");
        let page = |body| contract::core_msg::ScreenBody {
            request: "e1".to_owned(),
            body: contract::Body(body),
            stale: false,
        };
        let mut surface = Surface::new();
        let asks = surface.apply(&Turn {
            views: vec![View {
                session: Some(inside("p1")),
                route: Some(on_the_title),
                ..View::default()
            }],
            pages: vec![
                page(on_the_wire::<contract::screen::Screen>(
                    r#"{"name":"home","sections":[],"ttl_s":60,"refresh_on":[]}"#,
                )),
                page(on_the_wire::<contract::screen::Nav>(
                    r#"{"items":[{"id":"games","label":"Games","screen":"games"}],"ttl_s":60}"#,
                )),
            ],
            ..Turn::default()
        });
        let reads = |asks: &[Ask]| {
            let of =
                |ask: &&Ask| matches!(ask, Ask::Read { path, .. } if path == "/v1/titles/movie/7");
            asks.iter().filter(of).count()
        };
        assert_eq!(reads(&asks), 1);
        surface.apply(&Turn {
            replies: vec![Reply {
                request: "surface.detail:movie:7".to_owned(),
                status: 200,
                body: on_the_wire::<contract::screen::TitleDetail>(
                    r#"{"title":"movie:7","name":"For a grown up","in_list":true}"#,
                ),
                elapsed_ms: 1,
            }],
            ..Turn::default()
        });
        let holds = |surface: &Surface| {
            let (page, title) = (surface.screen.is_some(), surface.detail.is_some());
            (page, surface.nav.len(), title)
        };
        assert_eq!(holds(&surface), (true, 1, true));

        let switch = |profile: &str| Turn {
            views: vec![View {
                session: Some(inside(profile)),
                ..View::default()
            }],
            ..Turn::default()
        };
        surface.apply(&switch("p1"));
        assert_eq!(holds(&surface), (true, 1, true), "the same profile again");
        let asks = surface.apply(&switch("p2"));
        assert_eq!(holds(&surface), (false, 0, false));
        assert_eq!(reads(&asks), 1, "{asks:?}");
    }

    impl Surface {
        /// Type into a field, as a viewer does: put the caret in it first.
        pub fn write(&mut self, field: Field, text: &str) -> Vec<Ask> {
            self.caret = Some(field);
            text.chars().flat_map(|mark| self.typed(mark)).collect()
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
                active: None,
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
            elapsed_ms: 5,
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
        let scene = surface.draw(window);
        assert!(scene.says(&failed));
        let bar = scene
            .parts
            .iter()
            .find(|part| part.text() == Some(failed.as_str()))
            .expect("notice text");
        assert!(
            bar.rect.y > window.high * 0.75,
            "notice toast should sit near the bottom, not over the top bar: {:?}",
            bar.rect
        );
        let close = scene
            .parts
            .iter()
            .find(|part| part.says == english()["say.close"] && part.touch.is_some())
            .expect("close button on toast")
            .rect;
        assert!(
            surface
                .click(window, close.x + 1.0, close.y + 1.0)
                .is_empty()
        );
        assert!(!surface.draw(window).says(&failed));
    }

    #[test]
    fn not_found_and_upgrade_render_centered_full_screen_messages() {
        let mut surface = Surface::new();
        let window = Window::new(1440.0, 900.0);
        route(&mut surface, Target::NotFound);
        let scene = surface.draw(window);
        assert!(scene.says(&english()["problem.not_found"]));
        assert!(scene.says(&english()["problem.not_found.help"]));
        let home = scene
            .parts
            .iter()
            .find(|part| part.says == english()["nav.home"] && part.touch.is_some())
            .expect("Home pill on NotFound");
        assert!(
            (home.rect.x + home.rect.wide / 2.0 - window.wide / 2.0).abs() < 1.0,
            "Home pill should be centered"
        );
        assert_eq!(
            surface.click(window, home.rect.x + 4.0, home.rect.y + 4.0),
            vec![Ask::Go(contract::address::HOME.to_owned())]
        );

        route(&mut surface, Target::Upgrade);
        let upgrade = surface.draw(window);
        assert!(upgrade.says(&english()["problem.upgrade"]));
        assert!(upgrade.says(&english()["problem.upgrade.help"]));
        assert!(
            upgrade.parts.iter().all(|part| part.touch.is_none()),
            "Upgrade shows no navigation button"
        );
    }

    #[test]
    fn rtl_strings_mirror_scene_horizontally_and_tab_walks_focus_ring() {
        let mut surface = Surface::new();
        route(&mut surface, Target::SignIn);
        let window = Window::new(1280.0, 800.0);

        surface.caret = None;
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
            elapsed_ms: 5,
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
