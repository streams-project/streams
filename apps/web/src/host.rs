//! The host: it steps the core and performs each effect with what a browser has.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use contract::Body;
use contract::api::PROFILE_HEADER;
use contract::client::{CoreMode, DeviceClass, Form};
use contract::core_msg::{
    Action, BodyTarget, CoreConfig, CoreConfigTag, CoreIn, CoreOut, Effect, EffectBody, Event,
    EventBody, HttpMethod, SessionState, SessionView, Target, View,
};
use contract::screen::ScreenName;
use contract::version::WireDate;
use core_rules::wire::Wired;
use core_rules::{Core, Step, Wire};
use js_sys::Date;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::spawn_local;

use crate::adapters::{address, language, network, player, secrets, timers};
use crate::state::{CloseAction, Shared, TitleTrail};

/// A form's answer: the status, then the body.
type Reply = Box<dyn FnOnce(u32, Vec<u8>)>;

/// Activity counts at most this often, the same rate as the other three hosts.
const TOUCH_EVERY_MS: u64 = 10_000;

// Where a viewport stops being a phone, and where it stops being a tablet, come from
// `surfaces::sizes`: the core keys the profile gate's idle limit on the form, every page keys its
// margin on the class, and they are one pair of breakpoints rather than two that can drift.

pub struct Host {
    machine: Core,
    shared: Shared,
    pub timers: HashMap<String, timers::Timeout>,
    wake: Option<timers::Timeout>,
    replies: HashMap<String, Reply>,
    title_retries: HashSet<String>,
    next_ask: u64,
    last_touch_ms: Option<u64>,
    /// The profile language this run has already asked for, so a view that arrives again does not
    /// ask for the same words a second time. The phone's `matched` (`Host.kt:334-338`).
    matched: Option<String>,
    title_trail: TitleTrail,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// The host, for an adapter that keeps its own part of it.
pub fn with_host<T>(work: impl FnOnce(&mut Host) -> T) -> Option<T> {
    HOST.with_borrow_mut(|host| host.as_mut().map(work))
}

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a page runs in a window")
}

fn mono_ms() -> u64 {
    window().performance().map_or(0, |clock| clock.now() as u64)
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut digits = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        digits.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        digits.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
    }
    digits
}

fn seed() -> String {
    let mut bytes = [0u8; 16];
    window()
        .crypto()
        .expect("browser provides Web Crypto API")
        .get_random_values_with_u8_array(&mut bytes)
        .expect("crypto.getRandomValues fills 16 bytes");
    hex_bytes(&bytes)
}

/// The form this browser draws in. The contract says a browser on a phone is class web, form
/// phone, and the core's idle limit before the profile gate asks again keys on the form.
fn form_enum(width_px: f64) -> Form {
    match crate::surfaces::sizes::WidthClass::of(width_px) {
        crate::surfaces::sizes::WidthClass::Compact => Form::Phone,
        crate::surfaces::sizes::WidthClass::Medium => Form::Tablet,
        crate::surfaces::sizes::WidthClass::Expanded => Form::Desktop,
    }
}

#[cfg(test)]
fn form_of(width_px: f64) -> &'static str {
    crate::surfaces::sizes::WidthClass::of(width_px).form()
}

/// A width a browser will not give reads as a desktop, which is the shortest idle limit of the
/// three, so an unknown device is never left open for longer than a known one.
pub fn viewport_width() -> f64 {
    window()
        .inner_width()
        .ok()
        .and_then(|width| width.as_f64())
        .unwrap_or(f64::INFINITY)
}

fn sync_path(shared: Shared) {
    shared.path.set(address::pathname());
}

/// The wire this app speaks to the server, through the core and for every answer a screen reads
/// itself (decision 82). Protobuf: the core asks for it, and every body here is read and written
/// through the same seam the core uses.
pub const WIRE: Wire = Wire::Proto;

/// An answer a screen asked for, read on this app's wire.
pub fn read<T: Wired>(bytes: &[u8]) -> Option<T> {
    WIRE.read(bytes)
}

/// A request body, written on this app's wire.
pub fn write<T: Wired>(value: &T) -> Option<Body> {
    WIRE.write(value)
}

/// Open the core once and start it at the address the page was opened on.
pub fn start(shared: Shared) {
    let config = CoreConfig {
        contract: WireDate::current(),
        tag: CoreConfigTag::CoreConfig,
        class: DeviceClass::Web,
        form: form_enum(viewport_width()),
        mode: CoreMode::Local,
        app: String::from("web"),
        version: String::from(env!("CARGO_PKG_VERSION")),
        os: String::from("browser"),
        seed: seed(),
        card: None,
        layer: None,
    };
    let machine = Core::open_with(config, WIRE).expect("the seed is 32 hex digits");
    HOST.with_borrow_mut(|host| {
        *host = Some(Host {
            machine,
            shared,
            timers: HashMap::new(),
            wake: None,
            replies: HashMap::new(),
            title_retries: HashSet::new(),
            next_ask: 0,
            last_touch_ms: None,
            matched: None,
            title_trail: TitleTrail::default(),
        });
    });
    let back = Closure::<dyn FnMut()>::new(go_silently);
    window().set_onpopstate(Some(back.as_ref().unchecked_ref()));
    back.forget();
    listen();
    // Pass the opening address in the first step so a synchronously restored session settles on it
    // once instead of fetching `/v1/screens/home` twice (once on default `/` and once on `go`).
    let opened_at = address::current();
    let initial_depth = address::title_depth();
    with_host(|host| {
        host.title_trail
            .restore(initial_depth, address::is_title_path(&opened_at));
    });
    sync_path(shared);
    address::leave_ops(&opened_at);
    step(vec![event(EventBody::Address { address: opened_at })]);
    read_words(shared, &language::preferred());
}

/// Switch the active interface language and persist the viewer's choice across browser reloads.
pub fn choose_language(shared: Shared, lang: &str) {
    language::remember(lang);
    read_words(shared, lang);
}

/// The words of the interface, in a language, with the page told which way that language runs.
///
/// A language this server has no file for falls back to English, so a screen always has words. The
/// phone does exactly this at `apps/android/core/src/main/kotlin/streams/core/Host.kt:312-330`;
/// before today this host asked for `/v1/strings/en` and nothing else, so seventeen of the
/// eighteen languages the server carries were unreachable from a browser.
pub fn read_words(shared: Shared, lang: &str) {
    let path = format!("/v1/strings/{lang}");
    let asked = lang.to_owned();
    ask(HttpMethod::Get, &path, None, move |status, text| {
        if !(200..300).contains(&status) {
            if asked != language::DEFAULT {
                read_words(shared, language::DEFAULT);
            }
            return;
        }
        let Some(strings) = read::<contract::hello::Strings>(&text) else {
            return;
        };
        let rtl = strings.dir == contract::hello::TextDirection::Rtl;
        // Read before the texts are handed over, because `digits` is one of the texts and a screen
        // that drew between the two writes would write this language's words in the last one's
        // digits.
        let digits = strings
            .texts
            .get("language.digits")
            .cloned()
            .unwrap_or_default();
        shared.digits.set(digits);
        shared.lang.set(strings.lang.clone());
        shared.strings.set(strings.texts);
        language::speak(&strings.lang, rtl);
    });
}

/// A profile speaks its own language. `Host.kt:332-339`.
///
/// Only when the profile names one: `Profile.language` is absent until a viewer chooses, and a
/// profile with no choice keeps the language the browser asked for rather than being moved to
/// English.
///
/// Every read here is untracked, on purpose. `show` runs inside the one effect that starts the
/// core, so a tracked read in it would put the core's own start downstream of the state the core
/// had just written, and nothing else in `show` reads a signal at all - it only writes.
///
/// Measured rather than assumed, both ways, in Safari on 2026-11-12 against the contract's own fake
/// server: one page load makes five requests (hello, refresh, the words, the profiles, the notice
/// count), an idle page makes none, and `start` logs once. A build with these three reads tracking
/// behaves the same, so this is correctness by construction and not the fix for anything that was
/// seen to happen.
fn match_language(shared: Shared) {
    let active = shared
        .session
        .with_untracked(|session| session.as_ref().and_then(|session| session.profile.clone()));
    let Some(active) = active else { return };
    let wanted = shared.profiles.with_untracked(|profiles| {
        profiles
            .iter()
            .find(|profile| profile.id == active)
            .and_then(|profile| profile.language.clone())
    });
    let Some(wanted) = wanted else { return };
    if shared.lang.with_untracked(|lang| *lang == wanted) {
        return;
    }
    let again = HOST.with_borrow_mut(|host| match host.as_mut() {
        Some(host) => {
            let again = host.matched.as_deref() != Some(wanted.as_str());
            if again {
                host.matched = Some(wanted.clone());
            }
            again
        }
        None => false,
    });
    if again {
        read_words(shared, &wanted);
    }
}

/// True once a viewer is in an active signed-in session (not signed out or a visitor).
fn is_signed_in(session: Option<&SessionView>) -> bool {
    session.is_some_and(|s| s.state == SessionState::SignedIn)
}

/// The active profile id of a signed-in session, or `None` while signed out or on the profile gate.
fn active_profile(session: Option<&SessionView>) -> Option<&str> {
    let s = session.filter(|s| s.state == SessionState::SignedIn)?;
    s.profile.as_deref().filter(|id| !id.is_empty())
}

/// True when the signed-in active profile changes to a concrete profile (initial profile entry or
/// profile switch), avoiding premature requests at the profile gate and repeat polls on the same
/// profile.
fn should_count_notices(prev: Option<&SessionView>, next: Option<&SessionView>) -> bool {
    let Some(next_profile) = active_profile(next) else {
        return false;
    };
    active_profile(prev) != Some(next_profile)
}

/// How many notices are waiting, for the bell on the top bar. `GET /v1/notifications/count`.
pub fn count_notices(shared: Shared) {
    let Some(expected_profile) = shared
        .session
        .with_untracked(|session| active_profile(session.as_ref()).map(str::to_owned))
    else {
        return;
    };
    ask(
        HttpMethod::Get,
        "/v1/notifications/count",
        None,
        move |status, text| {
            if !(200..300).contains(&status) {
                return;
            }
            let still_same = shared.session.with_untracked(|session| {
                active_profile(session.as_ref()) == Some(expected_profile.as_str())
            });
            if !still_same {
                return;
            }
            if let Some(count) = read::<contract::notification::NotificationCount>(&text) {
                shared.unread.set(count.unread);
            }
        },
    );
}

fn go_silently() {
    if let Some(shared) = shared() {
        sync_path(shared);
    }
    let current = address::current();
    let restored = address::title_depth();
    with_host(|host| {
        host.title_trail
            .restore(restored, address::is_title_path(&current));
    });
    step(vec![event(EventBody::Address { address: current })]);
}

/// How closing the title pop-up should return to the browse page behind it.
pub fn title_close_action() -> CloseAction {
    with_host(|host| host.title_trail.close_action()).unwrap_or(CloseAction::Home)
}

/// What the page can tell the core about its own life. Without these the core never hears that the
/// viewer is still here, so the profile gate asks in the middle of a film, and it never hears the
/// network come back, so a waiting call sits out its whole backoff. The other three hosts send the
/// same three events.
fn listen() {
    let document = window().document().expect("a document");
    let shown = Closure::<dyn FnMut()>::new(|| {
        let document = window().document().expect("a document");
        step(vec![event(EventBody::Visibility {
            visible: !document.hidden(),
        })]);
    });
    let _ = document
        .add_event_listener_with_callback("visibilitychange", shown.as_ref().unchecked_ref());
    shown.forget();

    for (name, online) in [("online", true), ("offline", false)] {
        let moved = Closure::<dyn FnMut()>::new(move || {
            step(vec![event(EventBody::Network { online })]);
        });
        let _ = window().add_event_listener_with_callback(name, moved.as_ref().unchecked_ref());
        moved.forget();
    }

    for name in ["pointerdown", "keydown"] {
        let used = Closure::<dyn FnMut()>::new(touched);
        let _ = document.add_event_listener_with_callback(name, used.as_ref().unchecked_ref());
        used.forget();
    }
}

/// A press or a tap. The core only needs to hear this now and then.
fn touched() {
    let now = mono_ms();
    let due = HOST.with_borrow_mut(|host| match host.as_mut() {
        Some(host) => {
            let due = host
                .last_touch_ms
                .is_none_or(|last| now.saturating_sub(last) >= TOUCH_EVERY_MS);
            if due {
                host.last_touch_ms = Some(now);
            }
            due
        }
        None => false,
    });
    if due {
        step(vec![event(EventBody::Activity)]);
    }
}

/// Ask the core to open an address.
pub fn go(address: &str) {
    address::leave_ops(address);
    if let Some(shared) = shared() {
        sync_path(shared);
    }
    step(vec![event(EventBody::Address {
        address: address.to_owned(),
    })]);
}

/// Open the operator health console and move the core off any earlier route.
pub fn open_ops() {
    address::open_ops();
    if let Some(shared) = shared() {
        sync_path(shared);
    }
    step(vec![event(EventBody::Address {
        address: address::current(),
    })]);
}

/// Hand the core something the viewer asked for.
pub fn act(action: Action) {
    step(vec![event(EventBody::Action { action })]);
}

/// Send a prepared request, and hand its answer to `reply`, with status 0 when no answer came.
/// A 401 on the session's token is the core's to retry, so `reply` hears how that ended. If the
/// session ended instead it hears nothing, because the core has moved to sign in.
pub fn ask(
    method: HttpMethod,
    path: &str,
    body: Option<Body>,
    reply: impl FnOnce(u32, Vec<u8>) + 'static,
) {
    let id = HOST.with_borrow_mut(|host| {
        let host = host.as_mut().expect("the host started");
        host.next_ask += 1;
        let id = format!("ask-{}", host.next_ask);
        host.replies.insert(id.clone(), Box::new(reply));
        id
    });
    step(vec![Event {
        id: Some(id),
        body: EventBody::Action {
            action: Action::Request {
                method,
                path: path.to_owned(),
                body,
            },
        },
    }]);
}

/// Hand the core something the driver saw.
pub fn driver(generation: u32, event_body: contract::driver::DriverEvent) {
    step(vec![event(EventBody::Driver {
        generation,
        event: event_body,
    })]);
}

fn event(body: EventBody) -> Event {
    Event { id: None, body }
}

pub fn answer(id: String, body: EventBody) -> Event {
    Event { id: Some(id), body }
}

/// Run the core until nothing more can be answered at once.
pub fn step(mut events: Vec<Event>) {
    for _ in 0..64 {
        let input = CoreIn {
            contract: Default::default(),
            tag: Default::default(),
            now_ms: Date::now() as u64,
            mono_ms: mono_ms(),
            events,
        };
        let out = HOST.with_borrow_mut(|host| host.as_mut().map(|host| host.machine.step(input)));
        let Some(out) = out else { return };
        events = apply(out);
        if events.is_empty() {
            return;
        }
    }
}

fn shared() -> Option<Shared> {
    HOST.with_borrow(|host| host.as_ref().map(|host| host.shared))
}

fn apply(out: CoreOut) -> Vec<Event> {
    let CoreOut {
        effects,
        view,
        next_wake_ms,
        ..
    } = out;
    if let (Some(view), Some(shared)) = (view, shared()) {
        show(view, shared);
    }
    schedule_wake(next_wake_ms);
    let mut results = Vec::new();
    for effect in effects {
        perform(effect, &mut results);
    }
    results
}

fn show(view: View, shared: Shared) {
    let moved = view.session.is_some() || view.profiles.is_some();
    let was_signed_in = shared
        .session
        .with_untracked(|session| is_signed_in(session.as_ref()));
    let fetch_notices = shared
        .session
        .with_untracked(|prev| should_count_notices(prev.as_ref(), view.session.as_ref()));
    let profile_changed = view.session.as_ref().is_some_and(|next| {
        shared
            .session
            .with_untracked(|prev| active_profile(prev.as_ref()) != active_profile(Some(next)))
    });
    let scope_changed = view.session.as_ref().is_some_and(|next| {
        shared.session.with_untracked(|prev| {
            prev.as_ref().and_then(|session| session.scope.as_ref()) != next.scope.as_ref()
        })
    });
    let signed_out =
        view.session.as_ref().is_some() && was_signed_in && !is_signed_in(view.session.as_ref());
    if profile_changed || signed_out {
        shared.unread.set(0);
    }
    if scope_changed || profile_changed || signed_out {
        shared.title_request.set(None);
        shared.detail.set(None);
        // The page and the menu of the profile before go with it, and the next one's are waited for.
        shared.screen.set(None);
        shared.nav.set(Vec::new());
    }
    if signed_out {
        shared.play.set(None);
        shared.audio.set(Vec::new());
        shared.text.set(Vec::new());
        shared.clock.set(crate::state::Clock::default());
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host.as_mut() {
                host.matched = None;
            }
        });
    }
    if let Some(session) = view.session {
        let same = shared.session.with_untracked(|held| {
            held.as_ref()
                .is_some_and(|held| held.state == session.state && held.profile == session.profile)
        });
        if !same {
            shared.search.forget();
        }
        shared.session.set(Some(session));
    }
    if let Some(route) = view.route {
        let prev_route = shared.route.get_untracked();
        shared
            .search
            .follow(route.target, route.screen == Some(ScreenName::Search));
        // Search starts empty, and the last page stays up elsewhere until the next one arrives.
        if route.screen == Some(ScreenName::Search) {
            shared.screen.set(None);
        }
        if route.target != Target::Title
            || prev_route.as_ref().and_then(|prev| prev.title) != route.title
        {
            shared.title_request.set(None);
            shared.detail.set(None);
        }
        let watch_changed = route.target != contract::core_msg::Target::Watch
            || prev_route.as_ref().is_some_and(|prev| {
                prev.target == contract::core_msg::Target::Watch
                    && (prev.title != route.title || prev.episode != route.episode)
            });
        if watch_changed {
            shared.clock.set(crate::state::Clock::default());
            shared.audio.set(Vec::new());
            shared.text.set(Vec::new());
        }
        // A page that says its own trouble takes it along when it goes.
        if prev_route.is_some_and(|prev| {
            prev.target != route.target && crate::state::says_trouble_itself(prev.target)
        }) {
            shared.notice.set(None);
        }
        shared.route.set(Some(route));
    }
    if let Some(account) = view.account {
        shared.account.set(Some(account));
    }
    if let Some(gate) = view.gate {
        shared.gate.set(gate.ask);
    }
    if let Some(play) = view.play {
        shared.play.set(Some(play));
    }
    if let Some(list) = view.profiles {
        shared.profiles.set(list.profiles);
    }
    if let Some(hello) = view.hello {
        if !hello.brand.name.is_empty() {
            let document = window().document().expect("a document");
            document.set_title(&hello.brand.name);
        }
        shared.hello.set(Some(hello));
    }
    // Last, because it reads the session and the profiles this view may just have written.
    if moved {
        match_language(shared);
    }
    if fetch_notices {
        count_notices(shared);
    }
}

fn schedule_wake(next_wake_ms: Option<u64>) {
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host.as_mut() {
            host.wake = None;
        }
    });
    let Some(at) = next_wake_ms else { return };
    let after = at.saturating_sub(mono_ms()).min(60_000) as i32;
    let handle = timers::Timeout::set(after, || step(Vec::new()));
    HOST.with_borrow_mut(|host| {
        if let Some(host) = host.as_mut() {
            host.wake = handle;
        }
    });
}

fn perform(effect: Effect, results: &mut Vec<Event>) {
    let Effect { id, body } = effect;
    match body {
        EffectBody::Http {
            method,
            path,
            headers,
            body,
            deadline_ms,
            to,
            scope,
            ..
        } => {
            if to == BodyTarget::Screen && title_path(&path).is_some() {
                let retry = with_host(|host| host.title_retries.remove(&id)).unwrap_or_default();
                if !retry && let Some(shared) = shared() {
                    expect_title(shared, &id, &path, scope.as_deref());
                }
            }
            spawn_local(network::perform(
                id,
                method,
                path,
                headers,
                body,
                deadline_ms,
                network::Asked {
                    to,
                    scope: shared().and_then(scope_in_use),
                },
            ));
        }
        EffectBody::Secret { op, name, value } => {
            results.push(answer(id, secrets::perform(op, &name, value)));
        }
        EffectBody::Timer { op, after_ms } => timers::perform(id, op, after_ms),
        EffectBody::Player { command } => player::run(command),
        EffectBody::View { notice, .. } => {
            if let (Some(notice), Some(shared)) = (notice, shared()) {
                shared.notice.set(Some(notice));
            }
        }
        EffectBody::Open { target } => {
            address::write(&target, |pushed| {
                with_host(|host| host.title_trail.enter(target.target, pushed)).flatten()
            });
            if let Some(shared) = shared() {
                sync_path(shared);
            }
        }
        EffectBody::Log { code, detail, .. } => {
            let line = format!("{code} {}", detail.unwrap_or_default());
            web_sys::console::log_1(&line.into());
        }
        _ => results.push(answer(id, EventBody::Unsupported)),
    }
}

pub fn hand_reply(id: &str, status: u32, text: Vec<u8>) {
    let waiting =
        HOST.with_borrow_mut(|host| host.as_mut().and_then(|host| host.replies.remove(id)));
    if let Some(reply) = waiting {
        reply(status, text);
    }
}

pub fn title_path(path: &str) -> Option<&str> {
    path.strip_prefix("/v1/titles/")
        .or_else(|| path.strip_prefix("/v1/public/titles/"))
}

fn routed_title(shared: Shared) -> Option<contract::TitleKey> {
    shared.route.with_untracked(|route| {
        route
            .as_ref()
            .filter(|route| route.target == Target::Title)?
            .title
    })
}

fn scope_in_use(shared: Shared) -> Option<String> {
    shared
        .session
        .with_untracked(|session| session.as_ref().and_then(|session| session.scope.clone()))
}

/// Whether the screen that asked may hear the answer. A read made for a profile is nobody's once
/// another is in use; what is about the account, and what became of a change, is still said.
pub fn may_hear(
    method: HttpMethod,
    headers: &BTreeMap<String, String>,
    asked_in: Option<&str>,
) -> bool {
    shared().is_none_or(|shared| may_hear_in(shared, method, headers, asked_in))
}

fn may_hear_in(
    shared: Shared,
    method: HttpMethod,
    headers: &BTreeMap<String, String>,
    asked_in: Option<&str>,
) -> bool {
    method != HttpMethod::Get
        || !headers.contains_key(PROFILE_HEADER)
        || scope_in_use(shared).as_deref() == asked_in
}

fn expect_title(shared: Shared, id: &str, path: &str, scope: Option<&str>) {
    if scope_in_use(shared).as_deref() == scope
        && let Some(title) = routed_title(shared)
        && title_path(path) == Some(&format!("{}/{}", title.kind().word(), title.id()))
    {
        shared.title_request.set(Some(id.to_owned()));
    }
}

pub fn current_title_request(id: &str) -> bool {
    shared().is_some_and(|shared| {
        shared
            .title_request
            .with_untracked(|now| now.as_deref() == Some(id))
    })
}

pub fn retry_title_request(id: &str) {
    with_host(|host| host.title_retries.insert(id.to_owned()));
}

/// Keep a page the core asked for while `asked_in` was the scope in use.
pub fn keep_page(id: &str, path: &str, asked_in: Option<&str>, text: &[u8]) {
    let Some(shared) = shared() else { return };
    keep_page_for(shared, id, path, asked_in, text);
}

fn keep_page_for(shared: Shared, id: &str, path: &str, asked_in: Option<&str>, text: &[u8]) {
    // One that comes after another profile was entered is not for who looks now.
    if scope_in_use(shared).as_deref() != asked_in {
        return;
    }
    if path.starts_with("/v1/nav") {
        if let Some(nav) = read::<contract::screen::Nav>(text) {
            shared.nav.set(nav.items);
        }
    } else if path.starts_with("/v1/screens/") {
        shared.screen.set(read(text));
    } else if title_path(path).is_some()
        && shared
            .title_request
            .with_untracked(|now| now.as_deref() == Some(id))
    {
        let detail = read::<contract::screen::TitleDetail>(text);
        shared
            .detail
            .set(detail.filter(|detail| routed_title(shared) == Some(detail.title)));
    }
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{SessionState, SessionView};

    use super::{HttpMethod, PROFILE_HEADER, form_of, hex_bytes, should_count_notices};

    #[test]
    fn a_title_response_cannot_replace_another_titles_details() {
        use contract::core_msg::{RouteTarget, Target, View};
        use contract::screen::TitleDetail;
        use leptos::prelude::*;

        let owner = Owner::new();
        owner.with(|| {
            let shared = crate::state::Shared::new();
            let detail = |title| {
                serde_json::from_value::<TitleDetail>(
                    serde_json::json!({ "title": title, "name": title }),
                )
                .unwrap()
            };
            let change = |title: &TitleDetail| {
                super::show(
                    View {
                        route: Some(RouteTarget {
                            target: Target::Title,
                            title: Some(title.title),
                            screen: None,
                            genre: None,
                            episode: None,
                            next: None,
                            code: None,
                        }),
                        ..View::default()
                    },
                    shared,
                );
            };
            let request = |id: &str, title: &TitleDetail| {
                let path = format!("/v1/titles/movie/{}", title.title.id());
                super::expect_title(shared, id, &path, None);
            };
            let receive = |id: &str, title: &TitleDetail| {
                let path = format!("/v1/titles/movie/{}", title.title.id());
                let body = super::write(title).unwrap();
                super::keep_page_for(shared, id, &path, None, body.as_bytes());
            };

            let first = detail("movie:1");
            let second = detail("movie:2");
            let third = detail("movie:3");
            change(&first);
            request("first", &first);
            receive("first", &first);
            assert_eq!(shared.detail.get_untracked().unwrap().title, first.title);
            change(&second);
            request("second", &second);
            let pending = shared.detail.get_untracked();
            change(&third);
            request("third", &third);
            receive("third", &third);
            receive("second", &second);
            assert_eq!(
                shared.detail.get_untracked().unwrap().title,
                third.title,
                "the late response for the second title replaced the third"
            );
            assert!(
                pending.is_none(),
                "the first title stayed active during loading"
            );

            change(&first);
            request("first-again", &first);
            receive("first", &first);
            assert!(shared.detail.get_untracked().is_none());
            receive("first-again", &first);
            assert_eq!(shared.detail.get_untracked().unwrap().title, first.title);
        });
    }

    #[test]
    fn nothing_of_the_profile_that_was_left_is_drawn_after_the_switch() {
        use contract::core_msg::View;
        use contract::screen::{Nav, Screen};
        use leptos::prelude::*;

        let owner = Owner::new();
        owner.with(|| {
            let shared = crate::state::Shared::new();
            // The scope alone says who is here. A new profile would also count notices, which takes
            // a running host.
            let who = |scope: &str| {
                let mut session = session(SessionState::SignedIn, Some("p"));
                session.scope = Some(format!("u1/{scope}"));
                session
            };
            shared.session.set(Some(who("p1")));
            let inside = |scope: &str| {
                let session = who(scope);
                let view = View {
                    session: Some(session),
                    ..View::default()
                };
                super::show(view, shared);
            };
            let home: Screen = serde_json::from_value(serde_json::json!({
                "name": "home", "sections": [], "ttl_s": 60, "refresh_on": []
            }))
            .unwrap();
            let menu: Nav = serde_json::from_value(serde_json::json!({
                "items": [{"id": "games", "label": "Games", "screen": "games"}], "ttl_s": 60
            }))
            .unwrap();
            let arrive = |asked_in: &str| {
                let asked_in = Some(asked_in);
                let (home, menu) = (super::write(&home).unwrap(), super::write(&menu).unwrap());
                super::keep_page_for(shared, "a", "/v1/screens/home", asked_in, home.as_bytes());
                super::keep_page_for(shared, "b", "/v1/nav", asked_in, menu.as_bytes());
            };
            let drawn = || {
                let screen = shared.screen.with_untracked(Option::is_some);
                (screen, shared.nav.with_untracked(Vec::len))
            };
            arrive("u1/p1");
            assert_eq!(drawn(), (true, 1));
            inside("p1");
            assert_eq!(drawn(), (true, 1), "the same profile said again");
            inside("p2");
            assert_eq!(drawn(), (false, 0), "the page and menu of the one before");
            arrive("u1/p1");
            assert_eq!(drawn(), (false, 0), "a late answer for the one before");
            arrive("u1/p2");
            assert_eq!(drawn(), (true, 1));

            // A screen that reads for itself: only a read made for a profile is that profile's.
            let mine = |method, profile: Option<&str>, asked_in| {
                let named = profile.map(|id| (PROFILE_HEADER.to_owned(), id.to_owned()));
                super::may_hear_in(shared, method, &named.into_iter().collect(), Some(asked_in))
            };
            assert!(!mine(HttpMethod::Get, Some("p1"), "u1/p1"));
            assert!(mine(HttpMethod::Get, Some("p2"), "u1/p2"));
            assert!(mine(HttpMethod::Get, None, "u1/p1"), "of the account");
            assert!(mine(HttpMethod::Post, Some("p1"), "u1/p1"), "a change");
        });
    }

    fn session(state: SessionState, profile: Option<&str>) -> SessionView {
        SessionView {
            state,
            user_id: None,
            email: None,
            expires_at_ms: None,
            profile: profile.map(str::to_owned),
            scope: None,
            ended: None,
        }
    }

    #[test]
    fn a_browser_on_a_phone_draws_in_a_phone_s_form() {
        assert_eq!(form_of(390.0), "phone");
        assert_eq!(form_of(599.0), "phone");
        // Exactly 600 is a tablet, as `wide < 600` makes it on the phone surface. It was a phone
        // here until 2026-11-12, which gave a window of exactly that width two hours of idle
        // instead of forty minutes (`platform/core/src/gate.rs:15-16`).
        assert_eq!(form_of(600.0), "tablet");
        assert_eq!(form_of(839.0), "tablet");
        assert_eq!(form_of(840.0), "desktop");
        assert_eq!(form_of(1440.0), "desktop");
        // A width a browser would not give reads as the form with the shortest idle limit.
        assert_eq!(form_of(f64::INFINITY), "desktop");
    }

    #[test]
    fn notifications_count_polls_on_profile_entry_and_switch_not_gate() {
        let signed_out = session(SessionState::SignedOut, None);
        let at_gate = session(SessionState::SignedIn, None);
        let nora = session(SessionState::SignedIn, Some("p-nora"));
        let milo = session(SessionState::SignedIn, Some("p-milo"));

        assert!(!should_count_notices(None, None));
        assert!(!should_count_notices(None, Some(&signed_out)));
        // Entering SignedIn at the profile gate has no profile yet; must not poll prematurely.
        assert!(!should_count_notices(Some(&signed_out), Some(&at_gate)));
        // Picking Nora from the gate must fetch unread count.
        assert!(should_count_notices(Some(&at_gate), Some(&nora)));
        // Restoring a session already on Nora also fetches once.
        assert!(should_count_notices(None, Some(&nora)));
        // Steady-state updates on the same profile do not repeat-poll.
        assert!(!should_count_notices(Some(&nora), Some(&nora)));
        // Switching to another profile refreshes unread count for the new profile.
        assert!(should_count_notices(Some(&nora), Some(&milo)));
        // Leaving to the gate or signing out does not poll.
        assert!(!should_count_notices(Some(&nora), Some(&at_gate)));
        assert!(!should_count_notices(Some(&nora), Some(&signed_out)));
    }

    #[test]
    fn seed_hex_encodes_16_random_bytes_as_32_lowercase_hex_digits() {
        let bytes = [
            0x00, 0x0f, 0x10, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0x9a, 0xbc, 0xde,
            0xf0, 0xff,
        ];
        let encoded = hex_bytes(&bytes);
        assert_eq!(encoded, "000f10abcdef01234567899abcdef0ff");
        assert_eq!(encoded.len(), 32);
        assert!(encoded.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
