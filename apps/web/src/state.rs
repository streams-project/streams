//! What the screens read. The host writes these, and no screen keeps its own copy.

use std::collections::BTreeMap;

use contract::account::Profile;
use contract::core_msg::{AccountStepView, PlayView, RouteTarget, SessionView, Target};
use contract::driver::Track;
use contract::error::Notice;
use contract::hello::Hello;
use contract::screen::{NavItem, Screen, Tile, TitleDetail};
use leptos::prelude::*;

/// Position of the playing title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub time_ms: u64,
    pub duration_ms: u64,
}

/// What closing the title pop-up via cross, Escape or scrim click should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// Step back `steps` history entries to return to the page behind the pop-up.
    Back(i32),
    /// The title was opened directly by its own URL: navigate to Home.
    Home,
}

/// Tracks how many title pop-up history entries sit above the browse page behind them.
///
/// Each pushed title entry records its depth in `history.state`, and `popstate` restores it so
/// clicking an earlier title in More Like This increments depth while browser Back and Forward
/// return to the exact depth of that entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TitleTrail {
    from_app: bool,
    depth: u32,
}

impl TitleTrail {
    /// Restore modal depth from the active browser history entry (initial load or `popstate`).
    pub fn restore(&mut self, depth: Option<u32>, is_title: bool) {
        if !is_title {
            self.from_app = true;
            self.depth = 0;
            return;
        }
        match depth.filter(|&d| d > 0) {
            Some(depth) => {
                self.from_app = true;
                self.depth = depth;
            }
            None => {
                self.from_app = false;
                self.depth = 0;
            }
        }
    }

    /// Record a route transition and return the modal depth to store on a newly pushed history
    /// entry (`pushed == true`).
    pub fn enter(&mut self, target: Target, pushed: bool) -> Option<u32> {
        if target != Target::Title {
            self.from_app = matches!(target, Target::Home | Target::KidsHome | Target::Screen);
            self.depth = 0;
            return None;
        }
        if pushed && self.from_app {
            self.depth = self.depth.saturating_add(1);
        }
        (self.from_app && self.depth > 0).then_some(self.depth)
    }

    #[must_use]
    pub fn close_action(&self) -> CloseAction {
        if self.from_app && self.depth > 0 {
            CloseAction::Back(i32::try_from(self.depth).unwrap_or(i32::MAX))
        } else {
            CloseAction::Home
        }
    }
}

/// The pages that say what went wrong themselves, beside the lines it is about.
pub const fn says_trouble_itself(page: Target) -> bool {
    matches!(page, Target::SignIn | Target::Activate)
}

/// What the search page holds. It is here and not in the page, which is built again when a title is
/// opened over it and when the viewer comes back.
#[derive(Clone, Copy, Debug)]
pub struct Search {
    /// What is in the field.
    pub text: RwSignal<String>,
    /// The words the results on the page are for.
    pub asked: RwSignal<String>,
    pub found: RwSignal<Option<Screen>>,
    /// What a page with nothing typed offers.
    pub offered: RwSignal<Vec<Tile>>,
    /// The number of the newest ask, so an older answer never lands on a newer one.
    pub round: RwSignal<u32>,
    /// True on the search page, and on a title opened from it.
    pub open: RwSignal<bool>,
}

impl Search {
    fn new() -> Self {
        Self {
            text: RwSignal::new(String::new()),
            asked: RwSignal::new(String::new()),
            found: RwSignal::new(None),
            offered: RwSignal::new(Vec::new()),
            round: RwSignal::new(0),
            open: RwSignal::new(false),
        }
    }

    /// Nothing typed and nothing found, and an answer still on its way is not wanted.
    pub fn clear(self) {
        self.round.update(|round| *round = round.wrapping_add(1));
        self.text.set(String::new());
        self.asked.set(String::new());
        self.found.set(None);
    }

    /// Another viewer's search starts with nothing of the last one's.
    pub fn forget(self) {
        self.clear();
        self.offered.set(Vec::new());
    }

    /// The page in view changed: a title, or a film played from one, keeps the search it came from.
    pub fn follow(self, target: Target, search: bool) {
        if matches!(target, Target::Title | Target::Watch) {
            return;
        }
        if !search {
            self.clear();
        }
        self.open.set(search);
    }
}

/// Every lasting thing the core or the server told this page.
#[derive(Clone, Copy, Debug)]
pub struct Shared {
    pub session: RwSignal<Option<SessionView>>,
    pub route: RwSignal<Option<RouteTarget>>,
    pub gate: RwSignal<bool>,
    pub play: RwSignal<Option<PlayView>>,
    pub profiles: RwSignal<Vec<Profile>>,
    pub hello: RwSignal<Option<Hello>>,
    pub nav: RwSignal<Vec<NavItem>>,
    pub screen: RwSignal<Option<Screen>>,
    pub search: Search,
    pub detail: RwSignal<Option<TitleDetail>>,
    pub title_request: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<Notice>>,
    /// Where the last thing asked about the account stands.
    pub account: RwSignal<Option<AccountStepView>>,
    /// The brand's own profile pictures, for a profile that has none of its own.
    pub faces: RwSignal<Vec<String>>,
    pub clock: RwSignal<Clock>,
    pub audio: RwSignal<Vec<Track>>,
    pub text: RwSignal<Vec<Track>>,
    /// Interface text by label, from the server.
    pub strings: RwSignal<BTreeMap<String, String>>,
    /// The language the words above are in, as the server named it. It decides plural forms, so a
    /// screen reads it rather than guessing from the browser: the two differ as soon as a viewer
    /// asks for a language this server does not have and the words fall back to English.
    pub lang: RwSignal<String>,
    /// Which digits this language writes, from its own `language.digits`.
    pub digits: RwSignal<String>,
    /// How many notices are waiting, for the bell. The phone's `seen.unreadNotifications`
    /// (`apps/android/surfaces/phone/.../browse/Home.kt:231`).
    pub unread: RwSignal<u32>,
    /// Current browser pathname, so `/ops` renders without colliding with core routes.
    pub path: RwSignal<String>,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            session: RwSignal::new(None),
            route: RwSignal::new(None),
            gate: RwSignal::new(false),
            play: RwSignal::new(None),
            profiles: RwSignal::new(Vec::new()),
            hello: RwSignal::new(None),
            nav: RwSignal::new(Vec::new()),
            screen: RwSignal::new(None),
            search: Search::new(),
            detail: RwSignal::new(None),
            title_request: RwSignal::new(None),
            notice: RwSignal::new(None),
            account: RwSignal::new(None),
            faces: RwSignal::new(Vec::new()),
            clock: RwSignal::new(Clock::default()),
            audio: RwSignal::new(Vec::new()),
            text: RwSignal::new(Vec::new()),
            strings: RwSignal::new(BTreeMap::new()),
            lang: RwSignal::new(String::new()),
            digits: RwSignal::new(String::new()),
            unread: RwSignal::new(0),
            path: RwSignal::new(String::from("/")),
        }
    }
}
