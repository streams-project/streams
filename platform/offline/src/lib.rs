#![no_std]
#![forbid(unsafe_code)]
//! Optional layer around the core: keeps commands until the server has them and screens for when
//! the network is gone. The host steps the layer and the layer steps the core, with the same
//! message shape. The core marks each http effect command, cacheable or plain; this layer takes
//! the first two and passes the rest on. Tokens stay in the core: a kept command goes out through
//! `Action::Request`, so nothing here ever holds one.

extern crate alloc;

pub mod cache;
#[cfg(any(test, feature = "chunk-integrity"))]
pub mod downloads;
pub mod queue;
pub mod saved;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use cache::{Cache, EntryExt as _, Index, Waiter, key_of};
use contract::Body;
use contract::command::{Changes, CommandAnswer, CommandBatch};
use contract::core_msg::{
    Action, BodyTarget, CoreConfig, CoreIn, CoreInTag, CoreOut, CoreOutTag, Effect, EffectBody,
    Event, EventBody, HttpClass, HttpMethod, NoAnswerReason, ScreenBody, SessionState, SessionView,
    StoreOp, View,
};
use contract::error::{ErrorBody, ErrorCode};
use contract::kept::KeptDownloads;
use contract::play::DownloadGrant;
use contract::version::WireDate;
use core_rules::net::{Next, problem_of_status, route_of};
use core_rules::{BadMessage, Core, Step, Wire};
use queue::{Admitted, Hold, Kept, KeptExt as _, Queue, SESSION_MAX};
use saved::{Answer, Saved};

/// False in a build for a page, which has no files to keep: nothing below it is then linked, and a
/// television does not fetch it.
const KEEPS_DOWNLOADS: bool = cfg!(feature = "saved");

/// What the host tells the layer at start.
pub use contract::core_msg::LayerConfig as Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    New,
    Loading,
    Ready,
}

/// What an effect of this layer is waiting for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Own {
    /// The keys of kept commands, as a handle on this wire named them.
    QueueList(Wire),
    /// One kept command, on this wire.
    QueueItem(Wire),
    /// The index, on this wire.
    Index(Wire),
    /// The list of downloads.
    Saved,
    Write,
    /// An http effect of the core, taken for the cache, by key and scope.
    Fetch {
        key: String,
        scope: Option<String>,
        /// The route table's name of the answer's type, for its `ttl_s`.
        response: &'static str,
    },
    /// A kept body being read.
    Body {
        key: String,
        stale: bool,
    },
    Flush,
    Pull {
        scope: String,
    },
    /// A grant for the download that is asking.
    Grant,
}

#[derive(Default)]
struct Merged {
    effects: Vec<Effect>,
    view: View,
    unsupported: Vec<String>,
}

impl Merged {
    fn view(&mut self, view: View) {
        macro_rules! newest {
            ($($part:ident),+) => {
                $(if view.$part.is_some() {
                    self.view.$part = view.$part;
                })+
            };
        }
        newest!(
            session,
            device_sign_in,
            route,
            gate,
            play,
            profiles,
            hello,
            account,
            downloads
        );
    }
}

fn done(id: String, status: u32, body: Option<Body>) -> Event {
    Event {
        id: Some(id),
        body: EventBody::HttpDone {
            status,
            headers: BTreeMap::new(),
            body,
        },
    }
}

fn fetch_headers(etag: Option<String>, headers: &mut BTreeMap<String, String>) {
    if let Some(etag) = etag {
        headers.insert(String::from("If-None-Match"), etag);
    }
}

fn encode(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            kept.push(char::from(byte));
        } else {
            kept.push_str(&format!("%{byte:02X}"));
        }
    }
    kept
}

/// The layer around anything that takes the core's message shape.
pub struct Layer<S: Step> {
    inner: S,
    config: Config,
    phase: Phase,
    durable: bool,
    next_id: u64,
    own: BTreeMap<String, Own>,
    waiting: Vec<Event>,
    loaded: Vec<Kept>,
    queue: Queue,
    cache: Cache,
    saved: Saved,
    /// The account everything kept belongs to.
    owner: Option<String>,
    scope: Option<String>,
    pulling: bool,
    inner_wake: Option<u64>,
    /// The wire of the core inside, which every body this layer reads or writes is on.
    wire: Wire,
}

impl<S: Step> Layer<S> {
    pub fn new(inner: S, config: Config) -> Self {
        Self {
            inner,
            durable: config.storage_bytes > 0,
            config,
            phase: Phase::New,
            next_id: 0,
            own: BTreeMap::new(),
            waiting: Vec::new(),
            loaded: Vec::new(),
            queue: Queue::default(),
            cache: Cache::default(),
            saved: Saved::default(),
            owner: None,
            scope: None,
            pulling: false,
            inner_wake: None,
            wire: Wire::Proto,
        }
    }

    /// The same layer around a core whose bodies are on `wire`.
    #[must_use]
    pub fn on(mut self, wire: Wire) -> Self {
        self.wire = wire;
        self.cache.wire = wire;
        self.queue = core::mem::take(&mut self.queue).on(wire);
        self
    }

    fn id(&mut self) -> String {
        self.next_id += 1;
        format!("l{}", self.next_id)
    }

    fn store(&mut self, op: StoreOp, key: String, value: Option<Body>, own: Own, out: &mut Merged) {
        let id = self.id();
        self.own.insert(id.clone(), own);
        out.effects.push(Effect {
            id,
            body: EffectBody::Store {
                op,
                key: Some(key),
                value,
            },
        });
    }

    fn write(&mut self, key: String, value: Body, out: &mut Merged) {
        if self.durable {
            self.store(StoreOp::Put, key, Some(value), Own::Write, out);
        }
    }

    fn delete(&mut self, key: String, out: &mut Merged) {
        if self.durable {
            self.store(StoreOp::Delete, key, None, Own::Write, out);
        }
    }

    fn write_index(&mut self, out: &mut Merged) {
        if let Some(body) = self.wire.write(&self.cache.index) {
            self.write(String::from(self.wire.index_key()), body, out);
        }
    }

    /// Ask for what this wire keeps, and for what an earlier wire kept, which is read once.
    fn load_from(&mut self, wire: Wire, out: &mut Merged) {
        let prefix = String::from(wire.queue_prefix());
        self.store(StoreOp::List, prefix, None, Own::QueueList(wire), out);
        let index = String::from(wire.index_key());
        self.store(StoreOp::Get, index, None, Own::Index(wire), out);
    }

    fn load(&mut self, out: &mut Merged) {
        if !self.durable || (self.config.downloads_only && !KEEPS_DOWNLOADS) {
            self.phase = Phase::Ready;
            return;
        }
        self.phase = Phase::Loading;
        if KEEPS_DOWNLOADS {
            let saved = String::from(saved::KEY);
            self.store(StoreOp::Get, saved, None, Own::Saved, out);
        }
        if self.config.downloads_only {
            return;
        }
        self.load_from(self.wire, out);
        if let Some(earlier) = self.wire.earlier() {
            self.load_from(earlier, out);
        }
    }

    /// A command an earlier wire kept: written again on this handle's wire, and its earlier copy
    /// deleted. It is the viewer's action, so it is never dropped by the move.
    fn move_kept(&mut self, earlier: Wire, kept: &mut Kept, out: &mut Merged) {
        if let Some(body) = self.wire.write(&*kept) {
            kept.bytes = u64::try_from(body.len()).unwrap_or(u64::MAX);
            self.write(self.queue.key_of(kept), body, out);
            self.delete(kept.key_on(earlier), out);
        }
    }

    fn load_step(&mut self, event: Event, out: &mut Merged) {
        let own = event.id.as_deref().and_then(|id| self.own.remove(id));
        match (own, event.body) {
            (Some(Own::QueueList(wire)), EventBody::StoreDone { keys, .. }) => {
                for key in keys {
                    self.store(StoreOp::Get, key, None, Own::QueueItem(wire), out);
                }
            }
            (Some(Own::QueueItem(wire)), EventBody::StoreDone { value, .. }) => {
                let text = value.unwrap_or_default();
                if let Some(mut kept) = wire.read::<Kept>(text.as_bytes()) {
                    kept.bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
                    if wire != self.wire {
                        self.move_kept(wire, &mut kept, out);
                    }
                    self.loaded.push(kept);
                }
            }
            (Some(Own::Index(wire)), EventBody::StoreDone { value, .. }) => {
                if let Some(index) = value.and_then(|text| wire.read::<Index>(text.as_bytes())) {
                    if wire == self.wire {
                        self.cache.index = index;
                    } else {
                        // Pages an earlier wire kept are not converted: they are only copies,
                        // and their bodies are on that wire. They and their index go.
                        for entry in index.entries.into_values() {
                            self.delete(entry.store_key, out);
                        }
                        self.delete(String::from(wire.index_key()), out);
                    }
                }
            }
            (Some(Own::Saved), EventBody::StoreDone { value, .. }) if KEEPS_DOWNLOADS => {
                let kept = value.and_then(|text| self.wire.read(text.as_bytes()));
                self.saved.load(kept.unwrap_or_default());
            }
            (Some(_), EventBody::Unsupported) => {
                self.durable = false;
                self.own.clear();
            }
            (Some(_), _) => {}
            (None, body) => self.waiting.push(Event { id: event.id, body }),
        }
        if self.phase == Phase::Loading && self.own.is_empty() {
            self.queue.load(core::mem::take(&mut self.loaded));
            self.phase = Phase::Ready;
        }
    }

    /// Step the inner core until it has nothing more to answer.
    fn pump(&mut self, input: (u64, u64), mut events: Vec<Event>, out: &mut Merged) {
        loop {
            let result = self.inner.step(CoreIn {
                contract: WireDate::current(),
                tag: CoreInTag::default(),
                now_ms: input.0,
                mono_ms: input.1,
                events,
            });
            self.inner_wake = result.next_wake_ms;
            out.unsupported.extend(result.unsupported);
            let mut answers = Vec::new();
            for effect in result.effects {
                self.take_effect(input.1, effect, &mut answers, out);
            }
            if let Some(view) = result.view {
                if let Some(session) = &view.session {
                    self.watch_session(session, input.1, &mut answers, out);
                }
                out.view(view);
            }
            if answers.is_empty() {
                return;
            }
            events = answers;
        }
    }

    fn take_effect(
        &mut self,
        mono_ms: u64,
        effect: Effect,
        answers: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        if self.config.downloads_only {
            out.effects.push(effect);
            return;
        }
        let Effect { id, body } = effect;
        match body {
            EffectBody::Http {
                class: HttpClass::Command,
                body: Some(text),
                method,
                path,
                headers,
                deadline_ms,
                to,
                scope,
            } => match self.wire.read::<CommandBatch>(text.as_bytes()) {
                Some(batch) => {
                    let mut all = true;
                    for op in batch.ops {
                        all &= self.keep(op, scope.clone(), mono_ms, out);
                    }
                    if all {
                        answers.push(done(id, 202, None));
                    } else {
                        // An op the store had no room for is not kept, so the batch cannot be
                        // answered as taken. The core drops a failed command and the next
                        // heartbeat carries the newer position.
                        answers.push(Event {
                            id: Some(id),
                            body: EventBody::HttpFailed {
                                reason: NoAnswerReason::Cancelled,
                            },
                        });
                    }
                }
                None => out.effects.push(Effect {
                    id,
                    body: EffectBody::Http {
                        method,
                        path,
                        headers,
                        body: Some(text),
                        deadline_ms,
                        class: HttpClass::Plain,
                        to,
                        scope,
                    },
                }),
            },
            EffectBody::Http {
                class: HttpClass::Cacheable,
                method,
                path,
                mut headers,
                body,
                deadline_ms,
                to,
                scope,
            } => {
                let key = key_of(scope.as_deref(), &path);
                let waiter = Waiter { id: id.clone(), to };
                if let Some(waiters) = self.cache.waiting.get_mut(&key) {
                    waiters.push(waiter);
                    return;
                }
                self.cache.waiting.insert(key.clone(), vec![waiter]);
                let entry = self.cache.index.entries.get(&key).cloned();
                if let Some(entry) = entry.filter(|_| self.durable) {
                    if entry.fresh(&self.config.boot_id, mono_ms) {
                        let wait = Own::Body { key, stale: false };
                        self.store(StoreOp::Get, entry.store_key, None, wait, out);
                        return;
                    }
                    fetch_headers(entry.etag, &mut headers);
                }
                let scope_kept = scope.clone();
                let response = route_of(method, &path).map_or("", |route| route.response);
                self.own.insert(
                    id.clone(),
                    Own::Fetch {
                        key,
                        scope: scope_kept,
                        response,
                    },
                );
                out.effects.push(Effect {
                    id,
                    body: EffectBody::Http {
                        method,
                        path,
                        headers,
                        body,
                        deadline_ms,
                        class: HttpClass::Cacheable,
                        to: BodyTarget::Core,
                        scope,
                    },
                });
            }
            other => out.effects.push(Effect { id, body: other }),
        }
    }

    /// Keep one op, or refuse it. False when it was not kept, so the answer can say so.
    fn keep(
        &mut self,
        op: contract::command::CommandOp,
        scope: Option<String>,
        mono_ms: u64,
        out: &mut Merged,
    ) -> bool {
        let Some(planned) = self.queue.plan(op, scope, &self.config.boot_id, mono_ms) else {
            return false;
        };
        // The cap bounds what the store holds, so with no store every op is held for the session
        // and goes out on the next batch. With a store, an op that cannot be written is held for
        // the session only when nothing else would ever send it again: a rating, a list change,
        // a hide, a setting, a reminder or a cleared history is sent once, and refusing it here
        // loses it although a device with no layer at all would have delivered it this session.
        // A position is refused instead, because the next heartbeat carries a newer one, and
        // because an op that reported as kept while counting nothing against the cap would leave
        // the cap bounding nothing. Session-held ops are counted and capped at `SESSION_MAX`.
        let need = self.queue.need(&planned);
        let hold = if !self.durable {
            Hold::Session
        } else if self.make_room(need, out) {
            Hold::Stored
        } else if planned.only_chance() && self.queue.session_held() < SESSION_MAX {
            Hold::Session
        } else {
            self.queue.release(planned);
            return false;
        };
        let Admitted {
            kept,
            text,
            replaced,
        } = self.queue.admit(planned, hold);
        if let Some(key) = replaced {
            self.delete(key, out);
        }
        if let Some(text) = text {
            self.write(self.queue.key_of(&kept), text, out);
        }
        true
    }

    /// Clear room under the byte cap by dropping kept pages. False when it cannot fit.
    fn make_room(&mut self, need: u64, out: &mut Merged) -> bool {
        let cap = self.config.storage_bytes;
        let queued = self.queue.bytes();
        while self.cache.bytes() + queued + need > cap {
            match self.cache.evict_one() {
                Some(store_key) => self.delete(store_key, out),
                None => return queued + need <= cap,
            }
        }
        true
    }

    fn watch_session(
        &mut self,
        session: &SessionView,
        mono_ms: u64,
        answers: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        // A sign in by another account clears what the last one left.
        let other_account =
            self.owner.is_some() && session.user_id.is_some() && session.user_id != self.owner;
        if session.state == SessionState::SignedOut || other_account {
            self.wipe(out);
        }
        self.owner.clone_from(&session.user_id);
        if session.scope == self.scope {
            // The core says so again once it is sure of the profile: a batch refused for that goes
            // again, a little later each time it is refused.
            if let Some(scope) = session.scope.as_deref()
                && self.queue.idle()
                && self.queue.has_ops(scope)
            {
                self.queue.failed(mono_ms);
            }
            return;
        }
        self.scope.clone_from(&session.scope);
        self.pulling = false;
        // What was asked for before may be answered for whoever is here now, so it is not kept.
        // The core has dropped a batch it had not sent, and its ops wait for their own profile.
        let here = &session.scope;
        self.own.retain(|_, own| match own {
            Own::Flush | Own::Pull { .. } | Own::Grant => false,
            Own::Fetch { scope, .. } => scope.is_none() || scope == here,
            _ => true,
        });
        self.cache.forget_waiting(here.as_deref());
        self.queue.wait(None, mono_ms);
        if KEEPS_DOWNLOADS {
            self.saved.enter(session.scope.as_deref());
        }
        if let Some(scope) = session.scope.clone() {
            if self.queue.has_ops(&scope) {
                self.queue.flush_now(mono_ms);
            }
            self.pull(&scope, answers);
        }
    }

    /// Sign out cleanup. Hello and other answers with no scope stay.
    fn wipe(&mut self, out: &mut Merged) {
        let queued = self.queue.clear();
        let bodies = self.cache.clear_scoped();
        if KEEPS_DOWNLOADS {
            let mut orders = Vec::new();
            self.saved.clear(&mut orders);
            self.order(orders, out);
        }
        let changed = !queued.is_empty() || !bodies.is_empty();
        for key in queued.into_iter().chain(bodies) {
            self.delete(key, out);
        }
        if changed {
            self.write_index(out);
        }
    }

    fn pull(&mut self, scope: &str, events: &mut Vec<Event>) {
        if self.pulling || self.config.downloads_only {
            return;
        }
        let path = match self.cache.index.cursors.get(scope) {
            Some(cursor) => format!("/v1/changes?cursor={}", encode(cursor)),
            None => String::from("/v1/changes"),
        };
        self.pulling = true;
        let id = self.id();
        self.own.insert(
            id.clone(),
            Own::Pull {
                scope: String::from(scope),
            },
        );
        events.push(Event {
            id: Some(id),
            body: EventBody::Action {
                action: Action::Request {
                    method: HttpMethod::Get,
                    path,
                    body: None,
                },
            },
        });
    }

    /// The event that sends the next batch through the core, if one can go.
    fn flush_event(&mut self, mono_ms: u64) -> Option<Event> {
        let scope = self.scope.clone()?;
        let batch = self.queue.batch(&scope, &self.config.boot_id, mono_ms)?;
        let body = self.wire.write(&batch)?;
        let id = self.id();
        self.own.insert(id.clone(), Own::Flush);
        Some(Event {
            id: Some(id),
            body: EventBody::Action {
                action: Action::Request {
                    method: HttpMethod::Post,
                    path: String::from("/v1/commands"),
                    body: Some(body),
                },
            },
        })
    }

    /// Hand the host what to do with its files.
    fn order(&mut self, orders: Vec<EffectBody>, out: &mut Merged) {
        for body in orders {
            let id = self.id();
            out.effects.push(Effect { id, body });
        }
    }

    /// Bring the store, the screens and the server up to date with the list of downloads. With no
    /// store there is no list to keep, so there are no downloads and no screen is told of any.
    fn settle_saved(&mut self, input: (u64, u64), out: &mut Merged) {
        if !KEEPS_DOWNLOADS || !self.durable {
            return;
        }
        self.saved.expire(input.0);
        if let Some((_, ask)) = self
            .scope
            .is_some()
            .then(|| self.saved.next_ask(input.1))
            .flatten()
        {
            let id = self.id();
            self.own.insert(id.clone(), Own::Grant);
            let request = Event {
                id: Some(id),
                body: EventBody::Action {
                    action: Action::Request {
                        method: HttpMethod::Post,
                        path: String::from("/v1/downloads"),
                        body: self.wire.write(&ask),
                    },
                },
            };
            self.pump(input, vec![request], out);
        }
        if core::mem::take(&mut self.saved.write)
            && let Some(body) = self.wire.write::<KeptDownloads>(self.saved.kept())
        {
            self.write(String::from(saved::KEY), body, out);
        }
        if core::mem::take(&mut self.saved.show) {
            out.view.downloads = Some(self.saved.view(self.scope.as_deref()));
        }
    }

    /// What the server said to a request for a grant. Only words that are about the title take a
    /// file away: a server in trouble, or one that is switched off, says nothing about it.
    fn grant_answer(&self, body: &EventBody) -> Answer {
        let EventBody::HttpDone { status, body, .. } = body else {
            return Answer::Later(None);
        };
        let text = body.as_ref().map_or(&[][..], Body::as_bytes);
        if (200..300).contains(status) {
            return self
                .wire
                .read::<DownloadGrant>(text)
                .map_or(Answer::Failed, Answer::Grant);
        }
        let error = self.wire.read::<ErrorBody>(text);
        let retry = error.as_ref().and_then(|error| error.retry_after_s);
        match problem_of_status(*status, retry).map(|problem| problem.next()) {
            Some(Next::Wait { after_ms }) => Answer::Later(Some(after_ms)),
            Some(Next::Stop) => match error.map(|error| error.code) {
                Some(ErrorCode::NoSource | ErrorCode::NoLongerAvailable | ErrorCode::Refused) => {
                    Answer::Refused
                }
                // Asked for in another profile, which says nothing of the film.
                Some(ErrorCode::Conflict) => Answer::Later(None),
                _ => Answer::Failed,
            },
            _ => Answer::Later(None),
        }
    }

    fn answer_waiters(
        &mut self,
        key: &str,
        status: u32,
        text: Option<&Body>,
        stale: bool,
        events: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        for waiter in self.cache.waiting.remove(key).unwrap_or_default() {
            let Some(text) = text else {
                events.push(done(waiter.id, status, None));
                continue;
            };
            if waiter.to == BodyTarget::Screen {
                let id = self.id();
                out.effects.push(Effect {
                    id,
                    body: EffectBody::View {
                        notice: None,
                        body: Some(ScreenBody {
                            request: waiter.id.clone(),
                            body: text.clone(),
                            stale,
                        }),
                    },
                });
                events.push(done(waiter.id, status, None));
            } else {
                events.push(done(waiter.id, status, Some(text.clone())));
            }
        }
    }

    /// Hand the same no answer to everyone waiting.
    fn fail_waiters(&mut self, key: &str, reason: NoAnswerReason, events: &mut Vec<Event>) {
        for waiter in self.cache.waiting.remove(key).unwrap_or_default() {
            events.push(Event {
                id: Some(waiter.id),
                body: EventBody::HttpFailed { reason },
            });
        }
    }

    fn read_kept(&mut self, key: String, stale: bool, out: &mut Merged) -> bool {
        let Some(store_key) = self
            .cache
            .index
            .entries
            .get(&key)
            .filter(|_| self.durable)
            .map(|entry| entry.store_key.clone())
        else {
            return false;
        };
        self.store(StoreOp::Get, store_key, None, Own::Body { key, stale }, out);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn fetch_done(
        &mut self,
        mono_ms: u64,
        key: String,
        scope: Option<String>,
        response: &str,
        status: u32,
        headers: BTreeMap<String, String>,
        body: Option<Body>,
        events: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        if status == 304 {
            self.cache.renewed(&key, mono_ms, &self.config.boot_id);
            self.write_index(out);
            if self.read_kept(key.clone(), false, out) {
                return;
            }
            self.fail_waiters(&key, NoAnswerReason::Offline, events);
            return;
        }
        if !(200..300).contains(&status) {
            // failures are forgotten and go on as they came
            for waiter in self.cache.waiting.remove(&key).unwrap_or_default() {
                events.push(Event {
                    id: Some(waiter.id),
                    body: EventBody::HttpDone {
                        status,
                        headers: headers.clone(),
                        body: body.clone(),
                    },
                });
            }
            return;
        }
        let Some(text) = body else {
            self.answer_waiters(&key, status, None, false, events, out);
            return;
        };
        let ttl_s = self.wire.ttl_s(response, text.as_bytes());
        let bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
        if self.durable && self.make_room(bytes, out) {
            let etag = headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("etag"))
                .map(|(_, value)| value.clone());
            let entry = cache::Entry::new(
                u64::from(ttl_s) * 1_000,
                mono_ms,
                &self.config.boot_id,
                etag,
                bytes,
            );
            let store_key = self.cache.stored(key.clone(), scope, entry);
            self.write(store_key, text.clone(), out);
            self.write_index(out);
        }
        self.answer_waiters(&key, status, Some(&text), false, events, out);
    }

    fn fetch_failed(
        &mut self,
        key: String,
        reason: NoAnswerReason,
        events: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        if !self.read_kept(key.clone(), true, out) {
            self.fail_waiters(&key, reason, events);
        }
    }

    fn body_read(
        &mut self,
        key: String,
        stale: bool,
        value: Option<Body>,
        events: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        match value {
            Some(text) => self.answer_waiters(&key, 200, Some(&text), stale, events, out),
            None => {
                self.cache.forget(&key);
                self.write_index(out);
                self.fail_waiters(&key, NoAnswerReason::Offline, events);
            }
        }
    }

    fn flush_answer(&mut self, mono_ms: u64, body: &EventBody, out: &mut Merged) {
        match body {
            EventBody::HttpDone { status, body, .. } => {
                let text = body.as_ref().map_or(&[][..], Body::as_bytes);
                let error = self.wire.read::<ErrorBody>(text);
                let retry = error.and_then(|error| error.retry_after_s);
                match problem_of_status(*status, retry).map(|problem| problem.next()) {
                    None => match self.wire.read::<CommandAnswer>(text) {
                        Some(answer) => {
                            for key in self.queue.acknowledge(&answer.answers, mono_ms) {
                                self.delete(key, out);
                            }
                        }
                        None => self.queue.failed(mono_ms),
                    },
                    Some(Next::Retry) => self.queue.failed(mono_ms),
                    Some(Next::Wait { after_ms }) => self.queue.wait(Some(after_ms), mono_ms),
                    // the core refreshes and sends it again under this id
                    Some(Next::SignIn) => {}
                    Some(_) => self.queue.wait(None, mono_ms),
                }
            }
            EventBody::HttpFailed { .. } => self.queue.failed(mono_ms),
            EventBody::Unsupported | EventBody::Cancelled => self.queue.failed(mono_ms),
            _ => {}
        }
    }

    fn pull_answer(
        &mut self,
        scope: &str,
        body: &EventBody,
        events: &mut Vec<Event>,
        out: &mut Merged,
    ) {
        self.pulling = false;
        let EventBody::HttpDone {
            status,
            body: Some(text),
            ..
        } = body
        else {
            return;
        };
        if !(200..300).contains(status) {
            return;
        }
        let Some(changes) = self.wire.read::<Changes>(text.as_bytes()) else {
            return;
        };
        // Changes never enter the queue, so a server row cannot echo back.
        if !changes.changes.is_empty() {
            self.cache.mark_stale(scope);
        }
        let moved = self.cache.index.cursors.get(scope) != Some(&changes.cursor.0);
        self.cache
            .index
            .cursors
            .insert(String::from(scope), changes.cursor.0);
        self.write_index(out);
        if changes.has_more && moved && self.scope.as_deref() == Some(scope) {
            self.pull(scope, events);
        }
    }

    fn forget(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            self.own.remove(id);
        }
    }

    /// Handle one event from the host. Events for the core go on `events`.
    fn take_event(
        &mut self,
        input: (u64, u64),
        event: Event,
        events: &mut Vec<Event>,
        flush_after: &mut bool,
        out: &mut Merged,
    ) {
        let mono_ms = input.1;
        let own = event.id.as_deref().and_then(|id| self.own.get(id)).cloned();
        match own {
            Some(Own::Write) => {
                // A write is requested, not promised. Only `Unsupported` is read, and it says the
                // host has no store at all; every other answer, a failed single write included, is
                // forgotten here. So "kept" means the op is in the queue and a `Put` went out for
                // it, never that the store took it: the contract has no wire form for one failed
                // write (see the `SecretFailed` gap the hosts asked for).
                self.forget(event.id.as_deref());
                if matches!(event.body, EventBody::Unsupported) {
                    self.durable = false;
                }
            }
            Some(Own::Body { key, stale }) => {
                self.forget(event.id.as_deref());
                let value = match event.body {
                    EventBody::StoreDone { value, .. } => value,
                    _ => None,
                };
                self.body_read(key, stale, value, events, out);
            }
            Some(Own::Fetch {
                key,
                scope,
                response,
            }) => {
                self.forget(event.id.as_deref());
                match event.body {
                    EventBody::HttpDone {
                        status,
                        headers,
                        body,
                    } => self.fetch_done(
                        mono_ms, key, scope, response, status, headers, body, events, out,
                    ),
                    EventBody::HttpFailed { reason } => {
                        self.fetch_failed(key, reason, events, out);
                    }
                    _ => self.fail_waiters(&key, NoAnswerReason::Cancelled, events),
                }
            }
            Some(Own::Flush) => {
                // After a 401 the core sends it again under this same id.
                if !refused_token(&event.body) {
                    self.forget(event.id.as_deref());
                }
                self.flush_answer(mono_ms, &event.body, out);
                events.push(without_body(event));
            }
            Some(Own::Pull { scope }) => {
                if !refused_token(&event.body) {
                    self.forget(event.id.as_deref());
                    self.pull_answer(&scope, &event.body, events, out);
                }
                events.push(without_body(event));
            }
            Some(Own::Grant) if KEEPS_DOWNLOADS => {
                // After a 401 the core sends it again under this same id.
                if !refused_token(&event.body) {
                    self.forget(event.id.as_deref());
                    let mut orders = Vec::new();
                    let answer = self.grant_answer(&event.body);
                    self.saved.answered(mono_ms, answer, &mut orders);
                    self.order(orders, out);
                }
                events.push(without_body(event));
            }
            Some(_) => {}
            None => match &event.body {
                EventBody::Action {
                    action: Action::Download { .. } | Action::DownloadsWifiOnly { .. },
                }
                | EventBody::Transfer { .. }
                    if KEEPS_DOWNLOADS =>
                {
                    self.take_download(event.body, out);
                }
                EventBody::Action {
                    action: Action::SignOut { .. } | Action::EnterProfile { .. },
                } if !self.config.downloads_only => {
                    // The core saves the position before the session or profile moves, so that
                    // save joins the queue and goes in the last batch of this profile.
                    events.push(Event {
                        id: None,
                        body: EventBody::Action {
                            action: Action::Stop,
                        },
                    });
                    self.pump(input, core::mem::take(events), out);
                    if let Some(flush) = self.flush_event(mono_ms) {
                        events.push(flush);
                    }
                    events.push(event);
                }
                // A hidden page can be killed with no further event, as a suspended app can.
                EventBody::Suspend | EventBody::Visibility { visible: false } => {
                    *flush_after = true;
                    events.push(event);
                }
                // a network return or a play press cuts any wait
                EventBody::Network { online: true }
                | EventBody::Action {
                    action: Action::Play { .. },
                } => {
                    *flush_after = true;
                    self.saved.cut_wait();
                    events.push(event);
                }
                // Focus: a page says visible and a phone says resume.
                EventBody::Resume | EventBody::Visibility { visible: true } => {
                    if let Some(scope) = self.scope.clone() {
                        self.pull(&scope, events);
                    }
                    self.saved.cut_wait();
                    events.push(event);
                }
                _ => events.push(event),
            },
        }
    }

    fn take_download(&mut self, body: EventBody, out: &mut Merged) {
        let mut orders = Vec::new();
        match body {
            EventBody::Transfer { key, state, bytes } => {
                self.saved.report(key, state, bytes, &mut orders);
            }
            EventBody::Action {
                action: Action::DownloadsWifiOnly { on },
            } => self.saved.wifi_only(on, &mut orders),
            EventBody::Action {
                action:
                    Action::Download {
                        op,
                        title,
                        episode,
                        card,
                    },
            } => {
                if let Some(scope) = self.scope.clone().filter(|_| self.durable) {
                    self.saved
                        .take(&scope, op, title, episode, card, &mut orders);
                }
            }
            _ => {}
        }
        self.order(orders, out);
    }

    fn run(&mut self, input: (u64, u64), incoming: Vec<Event>, out: &mut Merged) {
        let mut events = Vec::new();
        let mut flush_after = false;
        for event in incoming {
            self.take_event(input, event, &mut events, &mut flush_after, out);
        }
        self.pump(input, events, out);
        let mono_ms = input.1;
        if flush_after || self.queue.flush_due(mono_ms) {
            match self.flush_event(mono_ms) {
                Some(flush) => self.pump(input, vec![flush], out),
                None => {
                    if !self.queue.sending() {
                        self.queue.stop_waiting();
                    }
                }
            }
        }
        self.settle_saved(input, out);
    }
}

const fn refused_token(body: &EventBody) -> bool {
    matches!(body, EventBody::HttpDone { status: 401, .. })
}

/// A good answer to a prepared request is the layer's. The core reads only an error body.
fn without_body(event: Event) -> Event {
    let Event { id, body } = event;
    let body = match body {
        EventBody::HttpDone {
            status, headers, ..
        } if (200..300).contains(&status) => EventBody::HttpDone {
            status,
            headers,
            body: None,
        },
        other => other,
    };
    Event { id, body }
}

/// One running core, alone or inside the layer. Bridges hold this, so the choice lives here and
/// the core never learns of it.
pub enum Machine {
    Alone(Box<Core>),
    Layered(Box<Layer<Core>>),
}

impl Machine {
    /// Start from a config. Its `layer` turns the layer on.
    ///
    /// # Errors
    /// A bad seed.
    pub fn open(start: CoreConfig) -> Result<Self, BadMessage> {
        Self::open_with(start, Wire::Proto)
    }

    /// Start from a config, with every body on `wire` (decision 82). Its `layer` turns the layer
    /// on.
    ///
    /// # Errors
    /// A bad seed.
    pub fn open_with(start: CoreConfig, wire: Wire) -> Result<Self, BadMessage> {
        let layer = start.layer.clone();
        let core = Box::new(Core::open_with(start, wire)?);
        Ok(match layer {
            Some(config) => Self::Layered(Box::new(Layer::new(*core, config).on(wire))),
            None => Self::Alone(core),
        })
    }
}

impl Step for Machine {
    fn step(&mut self, input: CoreIn) -> CoreOut {
        match self {
            Self::Alone(core) => core.step(input),
            Self::Layered(layer) => layer.step(input),
        }
    }
}

impl<S: Step> Step for Layer<S> {
    fn step(&mut self, input: CoreIn) -> CoreOut {
        let times = (input.now_ms, input.mono_ms);
        let mut out = Merged::default();
        if self.phase == Phase::New {
            self.load(&mut out);
        }
        let mut events = input.events;
        if self.phase == Phase::Loading {
            for event in events {
                self.load_step(event, &mut out);
            }
            events = Vec::new();
            if self.phase == Phase::Ready {
                events = core::mem::take(&mut self.waiting);
            }
        }
        if self.phase == Phase::Ready {
            self.run(times, events, &mut out);
        }
        let wake = [
            self.inner_wake,
            self.queue.next_wake(),
            self.saved
                .next_wake()
                .filter(|_| KEEPS_DOWNLOADS && self.durable && self.scope.is_some()),
        ]
        .into_iter()
        .flatten()
        .min();
        CoreOut {
            contract: WireDate::current(),
            tag: CoreOutTag::default(),
            effects: out.effects,
            view: (out.view != View::default()).then_some(out.view),
            next_wake_ms: wake,
            unsupported: out.unsupported,
        }
    }
}
