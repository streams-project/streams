//! Builds requests by path, attaches tokens only for the server's own routes, sorts problems by
//! what the screen does next and marks each effect command, cacheable or plain.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use contract::Body;
use contract::api::{self, Auth, PROFILE_HEADER};
use contract::core_msg::{BodyTarget, EffectBody, HttpClass, HttpMethod, NoAnswerReason};
use contract::version::{API_VERSION_HEADER, WIRE_VERSION};

use crate::config::{self, Config};
use crate::wire::Wire;

/// How long the host may spend on one request.
pub const REQUEST_DEADLINE_MS: u32 = 60_000;

const BACKOFF_FIRST_MS: u64 = 2_000;
const BACKOFF_MAX_MS: u64 = 60_000;
const BUDGET_DEFAULT_S: u32 = 300;
const BUDGET_MIN_S: u32 = 30;
const BUDGET_MAX_S: u32 = 600;

/// Wait before each try: 2 s, doubling, at most 60 s, back to 2 s after a success.
#[derive(Clone, Copy, Debug, Default)]
pub struct Backoff {
    wait_ms: u64,
}

impl Backoff {
    pub(crate) const fn new() -> Self {
        Self { wait_ms: 0 }
    }

    /// The wait before the next try.
    pub fn next_wait(&mut self) -> u64 {
        self.wait_ms = match self.wait_ms {
            0 => BACKOFF_FIRST_MS,
            wait => (wait * 2).min(BACKOFF_MAX_MS),
        };
        self.wait_ms
    }

    pub const fn reset(&mut self) {
        self.wait_ms = 0;
    }
}

/// A budget wait is the server's value clamped to 30 to 600 s, 300 s when it gave none.
#[must_use]
pub fn budget_wait_ms(retry_after_s: Option<u32>) -> u64 {
    let seconds = retry_after_s
        .unwrap_or(BUDGET_DEFAULT_S)
        .clamp(BUDGET_MIN_S, BUDGET_MAX_S);
    u64::from(seconds) * 1_000
}

/// What went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// No answer arrived.
    Offline,
    /// The server was slow or broke: a timeout, or a status of 500 or more.
    Slow,
    /// The server asked for a wait.
    Budget { wait_ms: u64 },
    /// The server refused this request. Asking again gives the same answer.
    Failed,
    /// The token was refused.
    SignedOut,
}

/// What the screen does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Next {
    Retry,
    Wait { after_ms: u64 },
    Stop,
    SignIn,
}

impl Problem {
    #[must_use]
    pub const fn next(self) -> Next {
        match self {
            Self::Offline | Self::Slow => Next::Retry,
            Self::Budget { wait_ms } => Next::Wait { after_ms: wait_ms },
            Self::Failed => Next::Stop,
            Self::SignedOut => Next::SignIn,
        }
    }

    /// True when the same request may work later without anyone doing anything.
    #[must_use]
    pub const fn is_transient(self) -> bool {
        matches!(self, Self::Offline | Self::Slow | Self::Budget { .. })
    }

    /// Label key a screen draws.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Offline => "problem-offline",
            Self::Slow => "problem-slow",
            Self::Budget { .. } => "problem-busy",
            Self::Failed => "problem-failed",
            Self::SignedOut => "problem-signed-out",
        }
    }
}

/// Every status is data: this only says what a status means.
#[must_use]
pub fn problem_of_status(status: u32, retry_after_s: Option<u32>) -> Option<Problem> {
    match status {
        200..=399 => None,
        401 => Some(Problem::SignedOut),
        429 => Some(Problem::Budget {
            wait_ms: budget_wait_ms(retry_after_s),
        }),
        500.. => Some(Problem::Slow),
        _ => Some(Problem::Failed),
    }
}

/// An error from the host means no answer arrived.
#[must_use]
pub const fn problem_of_failure(reason: NoAnswerReason) -> Problem {
    match reason {
        NoAnswerReason::Timeout => Problem::Slow,
        _ => Problem::Offline,
    }
}

const fn method_word(method: HttpMethod) -> &'static str {
    match method {
        HttpMethod::Get => "GET",
        HttpMethod::Post => "POST",
        HttpMethod::Put => "PUT",
        HttpMethod::Patch => "PATCH",
        HttpMethod::Delete => "DELETE",
        _ => "",
    }
}

/// The contract route a request goes to, by method and path (a query is ignored).
#[must_use]
pub fn route_of(method: HttpMethod, path: &str) -> Option<&'static api::Route> {
    let path = path.split('?').next().unwrap_or(path);
    api::find(method_word(method), path)
}

/// Marks a request. The contract's route table is the one home of what may be kept.
#[must_use]
pub fn class_of(method: HttpMethod, path: &str) -> HttpClass {
    match route_of(method, path) {
        Some(route) if route.name == "sendCommands" => HttpClass::Command,
        Some(route) if route.cacheable => HttpClass::Cacheable,
        _ => HttpClass::Plain,
    }
}

/// What an answer is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Hello,
    Refresh,
    /// A sign in, with the serial of the account action that sent it. Tokens are taken whatever
    /// the serial is, because a session the server opened is one the viewer asked for.
    SignIn(u32),
    /// Any other account action, with the same serial.
    Account(u32),
    /// Device sign in, with the serial of the sign in that sent it.
    DeviceCode(u32),
    DevicePoll(u32),
    SignOut,
    Card,
    /// The profiles, for the picker.
    Profiles,
    /// The same list, asked for to learn which of them the session is in.
    Active,
    Enter,
    Page,
    Play(u32),
    More(u32),
    Marks(u32),
    Subtitles(u32),
    /// What a finished play did at its hosts. Nothing comes back but `done`.
    Events,
    /// A command the core sends on its own, such as a place in a film.
    Command,
    /// A command the viewer gave. When it does not get through, they are told.
    Press,
    /// Prepared by whoever sent `Action::Request`. The answer is theirs.
    Passed,
}

/// One request.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub method: HttpMethod,
    pub path: String,
    pub body: Option<Body>,
    pub to: BodyTarget,
    pub purpose: Purpose,
    /// The profile it was made in, on a route that acts for one. It says so whenever it is sent.
    pub profile: Option<String>,
}

impl Request {
    pub(crate) fn new(method: HttpMethod, path: impl Into<String>, purpose: Purpose) -> Self {
        Self {
            method,
            path: path.into(),
            body: None,
            to: BodyTarget::Core,
            purpose,
            profile: None,
        }
    }

    pub(crate) fn with_body(mut self, body: Body) -> Self {
        self.body = Some(body);
        self
    }

    pub(crate) const fn for_screen(mut self) -> Self {
        self.to = BodyTarget::Screen;
        self
    }

    /// True when the route takes a token. Only the contract's routes ever get one.
    pub(crate) fn takes_token(&self) -> bool {
        route_of(self.method, &self.path).is_some_and(|route| !matches!(route.auth, Auth::Open))
    }

    /// True when the server acts for the profile in use.
    pub(crate) fn acts_for_profile(&self) -> bool {
        route_of(self.method, &self.path).is_some_and(|route| route.auth == Auth::Profile)
    }

    /// True for a batch of commands. An older server does not look at the profile it is meant for
    /// and writes it to whichever one the session is in when it arrives.
    pub(crate) fn is_batch(&self) -> bool {
        self.path == "/v1/commands"
    }

    fn class(&self) -> HttpClass {
        if self.purpose == Purpose::Passed {
            HttpClass::Plain
        } else {
            class_of(self.method, &self.path)
        }
    }
}

/// A request on its way.
pub(crate) struct Pending {
    pub request: Request,
    /// Which token it carried.
    pub serial: u32,
    /// True after a 401 sent it again.
    pub retried: bool,
}

/// A request waiting for a fresh token.
pub(crate) struct Held {
    pub id: String,
    pub request: Request,
    pub retried: bool,
    /// True for a batch waiting for a switch of profile to end, and not for a token.
    pub parked: bool,
}

/// Ids, requests on their way and the headers every request carries.
pub(crate) struct Net {
    headers: BTreeMap<String, String>,
    /// Media type of every body this handle sends.
    media: &'static str,
    next_id: u64,
    pending: BTreeMap<String, Pending>,
    held: Vec<Held>,
}

impl Net {
    pub(crate) fn new(config: &Config, wire: Wire) -> Self {
        let mut headers = BTreeMap::new();
        headers.insert(API_VERSION_HEADER.to_string(), WIRE_VERSION.to_string());
        for (name, value) in config::client_headers(config) {
            headers.insert(name.to_string(), value);
        }
        headers.insert("Accept".to_string(), wire.media().to_string());
        Self {
            headers,
            media: wire.media(),
            next_id: 0,
            pending: BTreeMap::new(),
            held: Vec::new(),
        }
    }

    pub(crate) fn new_id(&mut self) -> String {
        self.next_id += 1;
        format!("e{}", self.next_id)
    }

    /// The effect for a request. `token` is `Some` only when the route takes one.
    pub(crate) fn effect(
        &self,
        request: &Request,
        token: Option<&str>,
        scope: Option<&str>,
    ) -> EffectBody {
        let class = request.class();
        let mut headers = self.headers.clone();
        if request.body.is_some() {
            headers.insert("Content-Type".to_string(), self.media.to_string());
        }
        if let Some(token) = token.filter(|token| !token.is_empty()) {
            headers.insert("Authorization".to_string(), format!("Bearer {token}"));
        }
        if let Some(profile) = &request.profile {
            headers.insert(PROFILE_HEADER.to_string(), profile.clone());
        }
        EffectBody::Http {
            method: request.method,
            path: request.path.clone(),
            headers,
            body: request.body.clone(),
            deadline_ms: REQUEST_DEADLINE_MS,
            class,
            to: request.to,
            scope: if matches!(class, HttpClass::Plain) {
                None
            } else {
                scope.map(ToString::to_string)
            },
        }
    }

    pub(crate) fn track(&mut self, id: String, pending: Pending) {
        self.pending.insert(id, pending);
    }

    pub(crate) fn take(&mut self, id: &str) -> Option<Pending> {
        self.pending.remove(id)
    }

    /// A switch of profile goes to the front, so a batch behind it still finds it on its way when
    /// the held requests are sent in turn.
    pub(crate) fn hold(&mut self, held: Held) {
        let first = held.request.purpose == Purpose::Enter;
        let at = if first { 0 } else { self.held.len() };
        self.held.insert(at, held);
    }

    pub(crate) fn take_held(&mut self) -> Vec<Held> {
        core::mem::take(&mut self.held)
    }

    fn on_its_way(&self, named: fn(&Request) -> bool) -> bool {
        self.pending.values().any(|sent| named(&sent.request))
            || self.held.iter().any(|held| named(&held.request))
    }

    /// True while the server may still get, or have got, a batch it has not answered. One that waits
    /// for a switch to end is not in its way.
    pub(crate) fn sending_batch(&self) -> bool {
        self.pending.values().any(|sent| sent.request.is_batch())
            || (self.held.iter()).any(|held| !held.parked && held.request.is_batch())
    }

    /// True while the server is asked which profile the session is in.
    pub(crate) fn asking(&self) -> bool {
        self.on_its_way(|request| request.purpose == Purpose::Active)
    }

    /// True while a switch of profile has no answer.
    pub(crate) fn switching(&self) -> bool {
        self.on_its_way(|request| request.purpose == Purpose::Enter)
    }

    /// Forget what waits to be sent for the profile that was left. True when the viewer had asked
    /// for some of it.
    pub(crate) fn forget_profile(&mut self) -> bool {
        let before = self.take_held();
        let pressed = |held: &Held| held.request.purpose == Purpose::Press;
        let missed = before.iter().any(pressed);
        for held in before {
            if !held.request.acts_for_profile() {
                self.hold(held);
            }
        }
        missed
    }

    /// Forget these, sent or not: an answer that still comes is nobody's.
    pub(crate) fn forget(&mut self, these: fn(&Request) -> bool) {
        self.held.retain(|held| !these(&held.request));
        self.pending.retain(|_, sent| !these(&sent.request));
    }

    /// Forget everything that belongs to the session that ended.
    pub(crate) fn forget_session(&mut self) {
        self.held.clear();
        // A renewal takes no token and still belongs to the session: its answer would open it again.
        self.pending.retain(|_, pending| {
            !pending.request.takes_token() && pending.request.purpose != Purpose::Refresh
        });
    }
}
