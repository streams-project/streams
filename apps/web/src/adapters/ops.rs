//! Operator health port adapter: fetches `/internal/health` and keeps an operator token in
//! session storage for the duration of the tab.

use std::collections::BTreeMap;

use contract::hello::ServiceState;
use serde_json::Value;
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

fn state_of(value: Option<&Value>) -> ServiceState {
    value
        .cloned()
        .and_then(|v| serde_json::from_value::<ServiceState>(v).ok())
        .unwrap_or(ServiceState::Unknown)
}

fn string_at(obj: &Value, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn opt_string_at(obj: &Value, key: &str) -> Option<String> {
    obj.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn u64_at(obj: &Value, key: &str) -> u64 {
    obj.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn i64_at(obj: &Value, key: &str) -> i64 {
    obj.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn bool_at(obj: &Value, key: &str) -> bool {
    obj.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn parse_snapshot(text: &str) -> Option<HealthSnapshot> {
    let root: Value = serde_json::from_str(text).ok()?;
    let build_v = root.get("build")?;
    let schema_v = root.get("schema")?;
    let cat_v = root.get("catalogue")?;
    let finder_v = root.get("finder")?;
    let reach_v = root.get("reachability")?;

    let dropped_files = cat_v
        .get("dropped_files")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();

    let finders = finder_v
        .get("finders")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|probe| FinderProbe {
                    address: string_at(probe, "address"),
                    state: state_of(probe.get("state")),
                    build: opt_string_at(probe, "build"),
                    dark_or_resting: bool_at(probe, "dark_or_resting"),
                })
                .collect()
        })
        .unwrap_or_default();

    let hosts = reach_v
        .get("hosts")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|row| {
                    let failures = row
                        .get("failures")
                        .and_then(Value::as_object)
                        .map(|map| {
                            map.iter()
                                .filter_map(|(k, v)| v.as_i64().map(|count| (k.clone(), count)))
                                .collect()
                        })
                        .unwrap_or_default();
                    ReachabilityHost {
                        class: string_at(row, "class"),
                        host: string_at(row, "host"),
                        days: u64_at(row, "days"),
                        tries: i64_at(row, "tries"),
                        starts: i64_at(row, "starts"),
                        first_frame_ms_sum: i64_at(row, "first_frame_ms_sum"),
                        mean_start_ms: row.get("mean_start_ms").and_then(Value::as_i64),
                        rebuffers: i64_at(row, "rebuffers"),
                        ended_without_picture: i64_at(row, "ended_without_picture"),
                        failures_total: i64_at(row, "failures_total"),
                        failures,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let features_off = root
        .get("features_off")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|off| OffFeature {
                    feature: string_at(off, "feature"),
                    reason: string_at(off, "reason"),
                })
                .collect()
        })
        .unwrap_or_default();

    Some(HealthSnapshot {
        status: state_of(root.get("status")),
        build: BuildState {
            id: string_at(build_v, "id"),
            wire_min: string_at(build_v, "wire_min"),
            wire_max: string_at(build_v, "wire_max"),
        },
        schema: SchemaState {
            manifest_schema_expected: u64_at(schema_v, "manifest_schema_expected"),
            manifest_schema_loaded: schema_v
                .get("manifest_schema_loaded")
                .and_then(Value::as_u64),
            key_scheme_expected: string_at(schema_v, "key_scheme_expected"),
            key_scheme_loaded: opt_string_at(schema_v, "key_scheme_loaded"),
            database_configured: bool_at(schema_v, "database_configured"),
            database_connected: bool_at(schema_v, "database_connected"),
            play_log_active: bool_at(schema_v, "play_log_active"),
            accounts_required: bool_at(schema_v, "accounts_required"),
            visitor_tier: opt_string_at(schema_v, "visitor_tier"),
        },
        catalogue: CatalogueState {
            loaded: bool_at(cat_v, "loaded"),
            data_hash: string_at(cat_v, "data_hash"),
            data_age_s: u64_at(cat_v, "data_age_s"),
            dataset_version: opt_string_at(cat_v, "dataset_version"),
            as_of: opt_string_at(cat_v, "as_of"),
            row_count: cat_v.get("row_count").and_then(Value::as_u64),
            index: state_of(cat_v.get("index")),
            index_loaded: bool_at(cat_v, "index_loaded"),
            index_errors: u64_at(cat_v, "index_errors"),
            dropped_files,
        },
        finder: FinderState {
            state: state_of(finder_v.get("state")),
            configured: bool_at(finder_v, "configured"),
            live_enabled: bool_at(finder_v, "live_enabled"),
            configured_count: u64_at(finder_v, "configured_count"),
            dark_or_degraded: u64_at(finder_v, "dark_or_degraded"),
            down: u64_at(finder_v, "down"),
            finders,
        },
        reachability: ReachabilityState {
            available: bool_at(reach_v, "available"),
            day: string_at(reach_v, "day"),
            hosts,
        },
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
