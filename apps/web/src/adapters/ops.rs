//! Operator health port adapter: fetches `/internal/health` and keeps an operator token in
//! session storage for the duration of the tab.

use std::collections::BTreeMap;

use contract::hello::ServiceState;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortController, RequestInit, Response};

use crate::host::window;

const TOKEN_KEY: &str = "ops_token";
const HEALTH_PATH: &str = "/internal/health";
const DEADLINE_MS: i32 = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildState {
    pub id: String,
    pub wire_min: String,
    pub wire_max: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaState {
    pub manifest_schema_expected: u64,
    pub manifest_schema_loaded: Option<u64>,
    pub key_scheme_expected: String,
    pub key_scheme_loaded: Option<String>,
    pub database_configured: bool,
    pub database_connected: bool,
    pub play_log_active: bool,
    pub accounts_required: bool,
    pub visitor_tier: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueState {
    pub loaded: bool,
    pub data_hash: String,
    pub data_age_s: u64,
    pub dataset_version: Option<String>,
    pub as_of: Option<String>,
    pub row_count: Option<u64>,
    pub index: ServiceState,
    pub index_loaded: bool,
    pub index_errors: u64,
    pub dropped_files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinderProbe {
    pub address: String,
    pub state: ServiceState,
    pub build: Option<String>,
    pub dark_or_resting: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinderState {
    pub state: ServiceState,
    pub configured: bool,
    pub live_enabled: bool,
    pub configured_count: u64,
    pub dark_or_degraded: u64,
    pub down: u64,
    pub finders: Vec<FinderProbe>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachabilityHost {
    pub class: String,
    pub host: String,
    pub days: u64,
    pub tries: i64,
    pub starts: i64,
    pub first_frame_ms_sum: i64,
    pub mean_start_ms: Option<i64>,
    pub rebuffers: i64,
    pub ended_without_picture: i64,
    pub failures_total: i64,
    pub failures: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachabilityState {
    pub available: bool,
    pub day: String,
    pub hosts: Vec<ReachabilityHost>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffFeature {
    pub feature: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub status: ServiceState,
    pub build: BuildState,
    pub schema: SchemaState,
    pub catalogue: CatalogueState,
    pub finder: FinderState,
    pub reachability: ReachabilityState,
    pub features_off: Vec<OffFeature>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HealthReply {
    Ready(Box<HealthSnapshot>),
    Unauthorized,
    Unavailable(Option<u32>),
}

fn storage() -> Option<web_sys::Storage> {
    window().session_storage().ok().flatten()
}

pub fn saved_token() -> Option<String> {
    storage()?
        .get_item(TOKEN_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

pub fn has_token() -> bool {
    saved_token().is_some()
}

pub fn save_token(token: &str) {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some(store) = storage() {
        let _ = store.set_item(TOKEN_KEY, trimmed);
    }
}

pub fn clear_token() {
    if let Some(store) = storage() {
        let _ = store.remove_item(TOKEN_KEY);
    }
}

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.bytes.get(self.pos).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn string_slice(&mut self) -> Option<&'a str> {
        if !self.eat(b'"') {
            return None;
        }
        let start = self.pos;
        let mut escaped = false;
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                return std::str::from_utf8(&self.bytes[start - 1..self.pos]).ok();
            }
        }
        None
    }

    fn string(&mut self) -> Option<String> {
        let raw = self.string_slice()?;
        if !raw.contains('\\') {
            return Some(raw[1..raw.len() - 1].to_owned());
        }
        serde_json::from_str::<String>(raw).ok()
    }

    fn opt_string(&mut self) -> Option<Option<String>> {
        if self.eat_null() {
            Some(None)
        } else {
            self.string().map(Some)
        }
    }

    fn eat_null(&mut self) -> bool {
        self.ws();
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            true
        } else {
            false
        }
    }

    fn bool_val(&mut self) -> Option<bool> {
        self.ws();
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Some(true)
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Some(false)
        } else {
            None
        }
    }

    fn token(&mut self) -> Option<&'a str> {
        self.ws();
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t') {
                break;
            }
            self.pos += 1;
        }
        (self.pos > start)
            .then(|| std::str::from_utf8(&self.bytes[start..self.pos]).ok())
            .flatten()
    }

    fn u64_val(&mut self) -> Option<u64> {
        self.token()?.parse().ok()
    }

    fn opt_u64(&mut self) -> Option<Option<u64>> {
        if self.eat_null() {
            Some(None)
        } else {
            self.u64_val().map(Some)
        }
    }

    fn i64_val(&mut self) -> Option<i64> {
        self.token()?.parse().ok()
    }

    fn opt_i64(&mut self) -> Option<Option<i64>> {
        if self.eat_null() {
            Some(None)
        } else {
            self.i64_val().map(Some)
        }
    }

    fn service_state(&mut self) -> Option<ServiceState> {
        let raw = self.string_slice()?;
        Some(serde_json::from_str::<ServiceState>(raw).unwrap_or(ServiceState::Unknown))
    }

    fn skip(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => {
                self.string_slice()?;
            }
            b'{' => {
                self.object(|cur, _| cur.skip())?;
            }
            b'[' => {
                self.array(|cur| cur.skip())?;
            }
            _ => {
                self.token()?;
            }
        }
        Some(())
    }

    fn object(&mut self, mut on_field: impl FnMut(&mut Self, &str) -> Option<()>) -> Option<()> {
        if !self.eat(b'{') {
            return None;
        }
        if self.eat(b'}') {
            return Some(());
        }
        loop {
            let key = self.string()?;
            if !self.eat(b':') {
                return None;
            }
            on_field(self, &key)?;
            if self.eat(b',') {
                continue;
            }
            if self.eat(b'}') {
                return Some(());
            }
            return None;
        }
    }

    fn array(&mut self, mut on_item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        if !self.eat(b'[') {
            return None;
        }
        if self.eat(b']') {
            return Some(());
        }
        loop {
            on_item(self)?;
            if self.eat(b',') {
                continue;
            }
            if self.eat(b']') {
                return Some(());
            }
            return None;
        }
    }
}

fn parse_build(cur: &mut JsonCursor<'_>) -> Option<BuildState> {
    let mut out = BuildState {
        id: String::new(),
        wire_min: String::new(),
        wire_max: String::new(),
    };
    cur.object(|c, k| {
        match k {
            "id" => out.id = c.string()?,
            "wire_min" => out.wire_min = c.string()?,
            "wire_max" => out.wire_max = c.string()?,
            _ => c.skip()?,
        }
        Some(())
    })?;
    Some(out)
}

fn parse_schema(cur: &mut JsonCursor<'_>) -> Option<SchemaState> {
    let mut out = SchemaState {
        manifest_schema_expected: 0,
        manifest_schema_loaded: None,
        key_scheme_expected: String::new(),
        key_scheme_loaded: None,
        database_configured: false,
        database_connected: false,
        play_log_active: false,
        accounts_required: false,
        visitor_tier: None,
    };
    cur.object(|c, k| {
        match k {
            "manifest_schema_expected" => out.manifest_schema_expected = c.u64_val().unwrap_or(0),
            "manifest_schema_loaded" => out.manifest_schema_loaded = c.opt_u64()?,
            "key_scheme_expected" => out.key_scheme_expected = c.string()?,
            "key_scheme_loaded" => out.key_scheme_loaded = c.opt_string()?,
            "database_configured" => out.database_configured = c.bool_val().unwrap_or(false),
            "database_connected" => out.database_connected = c.bool_val().unwrap_or(false),
            "play_log_active" => out.play_log_active = c.bool_val().unwrap_or(false),
            "accounts_required" => out.accounts_required = c.bool_val().unwrap_or(false),
            "visitor_tier" => out.visitor_tier = c.opt_string()?,
            _ => c.skip()?,
        }
        Some(())
    })?;
    Some(out)
}

fn parse_catalogue(cur: &mut JsonCursor<'_>) -> Option<CatalogueState> {
    let mut out = CatalogueState {
        loaded: false,
        data_hash: String::new(),
        data_age_s: 0,
        dataset_version: None,
        as_of: None,
        row_count: None,
        index: ServiceState::Unknown,
        index_loaded: false,
        index_errors: 0,
        dropped_files: Vec::new(),
    };
    cur.object(|c, k| {
        match k {
            "loaded" => out.loaded = c.bool_val().unwrap_or(false),
            "data_hash" => out.data_hash = c.string()?,
            "data_age_s" => out.data_age_s = c.u64_val().unwrap_or(0),
            "dataset_version" => out.dataset_version = c.opt_string()?,
            "as_of" => out.as_of = c.opt_string()?,
            "row_count" => out.row_count = c.opt_u64()?,
            "index" => out.index = c.service_state()?,
            "index_loaded" => out.index_loaded = c.bool_val().unwrap_or(false),
            "index_errors" => out.index_errors = c.u64_val().unwrap_or(0),
            "dropped_files" => {
                c.array(|item| {
                    out.dropped_files.push(item.string()?);
                    Some(())
                })?;
            }
            _ => c.skip()?,
        }
        Some(())
    })?;
    Some(out)
}

fn parse_finder(cur: &mut JsonCursor<'_>) -> Option<FinderState> {
    let mut out = FinderState {
        state: ServiceState::Unknown,
        configured: false,
        live_enabled: false,
        configured_count: 0,
        dark_or_degraded: 0,
        down: 0,
        finders: Vec::new(),
    };
    cur.object(|c, k| {
        match k {
            "state" => out.state = c.service_state()?,
            "configured" => out.configured = c.bool_val().unwrap_or(false),
            "live_enabled" => out.live_enabled = c.bool_val().unwrap_or(false),
            "configured_count" => out.configured_count = c.u64_val().unwrap_or(0),
            "dark_or_degraded" => out.dark_or_degraded = c.u64_val().unwrap_or(0),
            "down" => out.down = c.u64_val().unwrap_or(0),
            "finders" => {
                c.array(|item| {
                    let mut probe = FinderProbe {
                        address: String::new(),
                        state: ServiceState::Unknown,
                        build: None,
                        dark_or_resting: false,
                    };
                    item.object(|p, pk| {
                        match pk {
                            "address" => probe.address = p.string()?,
                            "state" => probe.state = p.service_state()?,
                            "build" => probe.build = p.opt_string()?,
                            "dark_or_resting" => {
                                probe.dark_or_resting = p.bool_val().unwrap_or(false)
                            }
                            _ => p.skip()?,
                        }
                        Some(())
                    })?;
                    out.finders.push(probe);
                    Some(())
                })?;
            }
            _ => c.skip()?,
        }
        Some(())
    })?;
    Some(out)
}

fn parse_reachability(cur: &mut JsonCursor<'_>) -> Option<ReachabilityState> {
    let mut out = ReachabilityState {
        available: false,
        day: String::new(),
        hosts: Vec::new(),
    };
    cur.object(|c, k| {
        match k {
            "available" => out.available = c.bool_val().unwrap_or(false),
            "day" => out.day = c.string()?,
            "hosts" => {
                c.array(|item| {
                    let mut host = ReachabilityHost {
                        class: String::new(),
                        host: String::new(),
                        days: 0,
                        tries: 0,
                        starts: 0,
                        first_frame_ms_sum: 0,
                        mean_start_ms: None,
                        rebuffers: 0,
                        ended_without_picture: 0,
                        failures_total: 0,
                        failures: BTreeMap::new(),
                    };
                    item.object(|h, hk| {
                        match hk {
                            "class" => host.class = h.string()?,
                            "host" => host.host = h.string()?,
                            "days" => host.days = h.u64_val().unwrap_or(0),
                            "tries" => host.tries = h.i64_val().unwrap_or(0),
                            "starts" => host.starts = h.i64_val().unwrap_or(0),
                            "first_frame_ms_sum" => {
                                host.first_frame_ms_sum = h.i64_val().unwrap_or(0)
                            }
                            "mean_start_ms" => host.mean_start_ms = h.opt_i64()?,
                            "rebuffers" => host.rebuffers = h.i64_val().unwrap_or(0),
                            "ended_without_picture" => {
                                host.ended_without_picture = h.i64_val().unwrap_or(0)
                            }
                            "failures_total" => host.failures_total = h.i64_val().unwrap_or(0),
                            "failures" => {
                                h.object(|m, mk| {
                                    if let Some(v) = m.i64_val() {
                                        host.failures.insert(mk.to_owned(), v);
                                    }
                                    Some(())
                                })?;
                            }
                            _ => h.skip()?,
                        }
                        Some(())
                    })?;
                    out.hosts.push(host);
                    Some(())
                })?;
            }
            _ => c.skip()?,
        }
        Some(())
    })?;
    Some(out)
}

fn parse_snapshot(text: &str) -> Option<HealthSnapshot> {
    let mut cur = JsonCursor::new(text);
    let mut status = ServiceState::Unknown;
    let mut build = None;
    let mut schema = None;
    let mut catalogue = None;
    let mut finder = None;
    let mut reachability = None;
    let mut features_off = Vec::new();
    cur.object(|c, k| {
        match k {
            "status" => status = c.service_state()?,
            "build" => build = Some(parse_build(c)?),
            "schema" => schema = Some(parse_schema(c)?),
            "catalogue" => catalogue = Some(parse_catalogue(c)?),
            "finder" => finder = Some(parse_finder(c)?),
            "reachability" => reachability = Some(parse_reachability(c)?),
            "features_off" => {
                c.array(|item| {
                    let mut off = OffFeature {
                        feature: String::new(),
                        reason: String::new(),
                    };
                    item.object(|o, ok| {
                        match ok {
                            "feature" => off.feature = o.string()?,
                            "reason" => off.reason = o.string()?,
                            _ => o.skip()?,
                        }
                        Some(())
                    })?;
                    features_off.push(off);
                    Some(())
                })?;
            }
            _ => c.skip()?,
        }
        Some(())
    })?;
    cur.ws();
    if cur.pos != cur.bytes.len() {
        return None;
    }
    Some(HealthSnapshot {
        status,
        build: build?,
        schema: schema?,
        catalogue: catalogue?,
        finder: finder?,
        reachability: reachability?,
        features_off,
    })
}

/// Map an HTTP status and body from `GET /internal/health` to a [`HealthReply`].
#[must_use]
pub fn parse_health_reply(status: u32, body: &str) -> HealthReply {
    match status {
        200..300 => parse_snapshot(body).map_or(HealthReply::Unavailable(Some(status)), |snap| {
            HealthReply::Ready(Box::new(snap))
        }),
        401 => HealthReply::Unauthorized,
        _ => HealthReply::Unavailable(Some(status)),
    }
}

struct Deadline(Option<i32>);

impl Deadline {
    fn stops(ms: i32, abort: &AbortController) -> Self {
        let stop = abort.clone();
        let fire = Closure::once_into_js(move || stop.abort());
        Self(
            window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(fire.unchecked_ref(), ms)
                .ok(),
        )
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            window().clear_timeout_with_handle(handle);
        }
    }
}

async fn send(token: Option<&str>) -> HealthReply {
    let Ok(abort) = AbortController::new() else {
        return HealthReply::Unavailable(None);
    };
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_signal(Some(&abort.signal()));
    if let Some(token) = token.map(str::trim).filter(|t| !t.is_empty()) {
        let Ok(headers) = web_sys::Headers::new() else {
            return HealthReply::Unavailable(None);
        };
        let _ = headers.set("authorization", &format!("Bearer {token}"));
        init.set_headers(&headers);
    }
    let _deadline = Deadline::stops(DEADLINE_MS, &abort);
    let Ok(answer) = JsFuture::from(window().fetch_with_str_and_init(HEALTH_PATH, &init)).await
    else {
        return HealthReply::Unavailable(None);
    };
    let Ok(response) = answer.dyn_into::<Response>() else {
        return HealthReply::Unavailable(None);
    };
    let status = u32::from(response.status());
    let Ok(reading) = response.text() else {
        return HealthReply::Unavailable(Some(status));
    };
    let text = JsFuture::from(reading)
        .await
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_default();
    parse_health_reply(status, &text)
}

pub fn fetch_health(token: Option<String>, done: impl FnOnce(HealthReply) + 'static) {
    spawn_local(async move {
        let reply = send(token.as_deref()).await;
        done(reply);
    });
}

#[cfg(test)]
mod tests {
    use contract::hello::ServiceState;

    use super::{HealthReply, parse_health_reply};

    #[test]
    fn maps_auth_and_error_statuses_gracefully() {
        assert_eq!(parse_health_reply(401, "{}"), HealthReply::Unauthorized);
        // The server never refuses this route with 403: it answers 404 while it is off.
        assert_eq!(
            parse_health_reply(403, "{}"),
            HealthReply::Unavailable(Some(403))
        );
        assert_eq!(
            parse_health_reply(503, "{}"),
            HealthReply::Unavailable(Some(503))
        );
        assert_eq!(
            parse_health_reply(200, "not-json"),
            HealthReply::Unavailable(Some(200))
        );
    }

    #[test]
    fn parses_live_internal_health_snapshot() {
        let sample = r#"{
            "status": "degraded",
            "build": { "id": "b1", "wire_min": "2026-11-05", "wire_max": "2026-11-05" },
            "schema": {
                "manifest_schema_expected": 1,
                "manifest_schema_loaded": 1,
                "key_scheme_expected": "tmdb",
                "key_scheme_loaded": "tmdb",
                "database_configured": true,
                "database_connected": true,
                "play_log_active": true,
                "accounts_required": false,
                "visitor_tier": "pg"
            },
            "catalogue": {
                "loaded": true,
                "data_hash": "abc123",
                "data_age_s": 42,
                "dataset_version": "v1",
                "as_of": "2026-11-16",
                "row_count": 500,
                "index": "ready",
                "index_loaded": true,
                "index_errors": 0,
                "dropped_files": []
            },
            "finder": {
                "state": "degraded",
                "configured": true,
                "live_enabled": true,
                "configured_count": 2,
                "dark_or_degraded": 1,
                "down": 0,
                "finders": [
                    { "address": "http://127.0.0.1:9001", "state": "ready", "build": "f1", "dark_or_resting": false },
                    { "address": "http://127.0.0.1:9002", "state": "degraded", "dark_or_resting": true }
                ]
            },
            "reachability": {
                "available": true,
                "day": "2026-11-16",
                "hosts": [
                    {
                        "class": "web",
                        "host": "edge-ok.example",
                        "days": 1,
                        "tries": 4,
                        "starts": 3,
                        "first_frame_ms_sum": 1800,
                        "mean_start_ms": 600,
                        "rebuffers": 1,
                        "ended_without_picture": 0,
                        "failures_total": 1,
                        "failures": { "segment": 1 }
                    },
                    {
                        "class": "tv",
                        "host": "bad.example",
                        "days": 1,
                        "tries": 2,
                        "starts": 0,
                        "first_frame_ms_sum": 0,
                        "mean_start_ms": null,
                        "rebuffers": 0,
                        "ended_without_picture": 2,
                        "failures_total": 2,
                        "failures": { "manifest": 2 }
                    }
                ]
            },
            "features_off": [
                { "feature": "mail", "reason": "missing_secret" }
            ]
        }"#;
        let HealthReply::Ready(snap) = parse_health_reply(200, sample) else {
            panic!("expected HealthReply::Ready");
        };
        assert_eq!(snap.status, ServiceState::Degraded);
        assert_eq!(snap.build.id, "b1");
        assert_eq!(snap.schema.visitor_tier.as_deref(), Some("pg"));
        assert_eq!(snap.catalogue.row_count, Some(500));
        assert_eq!(snap.finder.finders.len(), 2);
        assert_eq!(snap.reachability.hosts.len(), 2);
        assert_eq!(snap.reachability.hosts[0].mean_start_ms, Some(600));
        assert_eq!(snap.reachability.hosts[1].mean_start_ms, None);
        assert_eq!(snap.reachability.hosts[0].failures.get("segment"), Some(&1));
        assert_eq!(snap.features_off.len(), 1);
        assert_eq!(snap.features_off[0].feature, "mail");
    }
}
