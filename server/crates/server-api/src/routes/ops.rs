//! Operator health snapshot (`GET /internal/health`).
//!
//! Off unless `OPERATOR_TOKEN` is set, and then only for a request that carries it. A proper
//! operator setup and sign in is still to be designed. Never carries account, profile, or session identifiers.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use contract::error::ErrorCode;
use contract::hello::ServiceState;
use serde::Serialize;

use crate::answer::{Keep, send_json};
use crate::error::{ApiError, ApiResult};
use crate::guard::wire_range;
use crate::routes::start::ready_value;
use crate::state::Shared;

/// Top-level JSON snapshot returned by `GET /internal/health`.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct InternalHealth {
    pub status: ServiceState,
    pub build: BuildState,
    pub schema: SchemaState,
    pub catalogue: CatalogueState,
    pub finder: FinderState,
    pub reachability: ReachabilityState,
    pub features_off: Vec<OffFeature>,
}

/// Build and wire-contract version bounds.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct BuildState {
    pub id: String,
    pub wire_min: String,
    pub wire_max: String,
}

/// Data manifest schema and backing store connectivity state.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct SchemaState {
    pub manifest_schema_expected: u32,
    pub manifest_schema_loaded: Option<u32>,
    pub key_scheme_expected: &'static str,
    pub key_scheme_loaded: Option<String>,
    pub database_configured: bool,
    pub database_connected: bool,
    pub play_log_active: bool,
    pub accounts_required: bool,
    pub visitor_tier: Option<String>,
}

/// Loaded catalogue and vector index state.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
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

/// Playback finder configuration and probed endpoint health.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FinderState {
    pub state: ServiceState,
    pub configured: bool,
    pub live_enabled: bool,
    pub configured_count: usize,
    pub dark_or_degraded: usize,
    pub down: usize,
    pub finders: Vec<FinderProbe>,
}

/// Health of one configured finder endpoint.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FinderProbe {
    pub address: String,
    pub state: ServiceState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    pub dark_or_resting: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<contract::finder::SlotHealth>,
}

/// Today's playback reachability rollup across hosts and client classes.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ReachabilityState {
    pub available: bool,
    pub day: String,
    pub hosts: Vec<ReachabilityHost>,
}

/// One `(class, host)` rollup row from [`server_play::HostSummary`].
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ReachabilityHost {
    pub class: String,
    pub host: String,
    pub days: usize,
    pub tries: i64,
    pub starts: i64,
    pub first_frame_ms_sum: i64,
    pub mean_start_ms: Option<i64>,
    pub rebuffers: i64,
    pub ended_without_picture: i64,
    pub failures_total: i64,
    pub failures: BTreeMap<String, i64>,
}

/// A configured feature currently turned off and why.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct OffFeature {
    pub feature: &'static str,
    pub reason: String,
}

fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    (!token.is_empty() && !token.contains(char::is_whitespace)).then_some(token)
}

/// The page is off unless an operator token is configured. Being on this machine proves nothing: a
/// front program here makes every visitor look local.
fn authorize(state: &Shared, headers: &HeaderMap) -> ApiResult<()> {
    let Some(expected) = state.config.operator_token.as_deref() else {
        return Err(ApiError::not_found());
    };
    let given = bearer_token(headers).unwrap_or_default();
    if !same_bytes(given.as_bytes(), expected.as_bytes()) {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            ErrorCode::Unauthorized,
            "unauthorized",
        ));
    }
    Ok(())
}

/// `GET /internal/health`.
pub async fn health(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    authorize(&state, &headers)?;

    let ready = ready_value(&state);
    let set = state.data.as_ref().map(|slot| slot.load());
    let live = state.live.values();
    let wire = wire_range();

    let day = server_play::health::day_of(state.clock.now_ms());
    let (available, hosts) = match state.log_of_no_one() {
        Some(log) => {
            let summaries = log.health_summary(day).await;
            let hosts = summaries
                .into_iter()
                .map(|row| {
                    let mean_start_ms = row.mean_start_ms();
                    let failures_total = row.failures_total();
                    let failures: BTreeMap<String, i64> = row.failures.into_iter().collect();
                    ReachabilityHost {
                        class: row.class,
                        host: row.host,
                        days: row.days,
                        tries: row.tries,
                        starts: row.starts,
                        first_frame_ms_sum: row.first_frame_ms_sum,
                        mean_start_ms,
                        rebuffers: row.rebuffers,
                        ended_without_picture: row.ended_without_picture,
                        failures_total,
                        failures,
                    }
                })
                .collect();
            (true, hosts)
        }
        None => (false, Vec::new()),
    };

    let configured = state.config.playback_ready();
    let statuses = match &state.play {
        Some(play) => play.finder_health().await,
        None => Vec::new(),
    };
    let finders: Vec<FinderProbe> = statuses
        .into_iter()
        .map(|status| FinderProbe {
            address: status.address,
            dark_or_resting: status.state == ServiceState::Degraded,
            state: status.state,
            build: status.build,
            slots: status.slots,
        })
        .collect();
    let dark_or_degraded = finders
        .iter()
        .filter(|probe| probe.state == ServiceState::Degraded)
        .count();
    let down = finders
        .iter()
        .filter(|probe| probe.state == ServiceState::Down)
        .count();
    let finder_state = if !configured || state.play.is_none() {
        ServiceState::Down
    } else if !live.playback {
        ServiceState::Degraded
    } else if !finders.is_empty() && down == finders.len() {
        ServiceState::Down
    } else if dark_or_degraded > 0 || down > 0 {
        ServiceState::Degraded
    } else {
        ServiceState::Ready
    };

    let status = if ready.index == ServiceState::Down
        || (state.config.database_url.is_some() && state.door.is_none())
    {
        ServiceState::Down
    } else if ready.index == ServiceState::Degraded || finder_state != ServiceState::Ready {
        ServiceState::Degraded
    } else {
        ServiceState::Ready
    };

    let mut features_off: Vec<OffFeature> = state
        .config
        .off
        .iter()
        .map(|off| OffFeature {
            feature: off.feature,
            reason: off.reason.clone(),
        })
        .collect();
    if state.drm.is_none() && !features_off.iter().any(|off| off.feature == "drm") {
        features_off.push(OffFeature {
            feature: "drm",
            reason: String::from("DRM_LICENSE_ADDRESS could not be used"),
        });
    }

    let snapshot = InternalHealth {
        status,
        build: BuildState {
            id: ready.build,
            wire_min: wire.min.as_str().to_owned(),
            wire_max: wire.max.as_str().to_owned(),
        },
        schema: SchemaState {
            manifest_schema_expected: server_catalog::manifest::SCHEMA_VERSION,
            manifest_schema_loaded: set.as_ref().map(|s| s.manifest.schema_version),
            key_scheme_expected: server_catalog::manifest::KEY_SCHEME,
            key_scheme_loaded: set.as_ref().map(|s| s.manifest.key_scheme.clone()),
            database_configured: state.config.database_url.is_some(),
            database_connected: state.door.is_some(),
            play_log_active: available,
            accounts_required: state.config.accounts_required,
            visitor_tier: (!state.config.accounts_required)
                .then_some(state.config.visitor_tier)
                .flatten()
                .map(|tier| tier.as_str().to_owned()),
        },
        catalogue: CatalogueState {
            loaded: set.is_some(),
            data_hash: ready.data_hash,
            data_age_s: ready.data_age_s,
            dataset_version: set.as_ref().map(|s| s.manifest.dataset_version.clone()),
            as_of: set.as_ref().and_then(|s| s.manifest.as_of.clone()),
            row_count: set.as_ref().map(|s| s.manifest.row_count),
            index: ready.index,
            index_loaded: set.as_ref().is_some_and(|s| s.index.load().is_some()),
            index_errors: set
                .as_ref()
                .map_or(0, |s| s.index_errors.load(Ordering::Relaxed)),
            dropped_files: set.as_ref().map_or_else(Vec::new, |s| s.dropped.clone()),
        },
        finder: FinderState {
            state: finder_state,
            configured,
            live_enabled: live.playback,
            configured_count: state.config.finder_urls.len()
                + usize::from(state.config.open_films_path.is_some()),
            dark_or_degraded,
            down,
            finders,
        },
        reachability: ReachabilityState {
            available,
            day: day.to_string(),
            hosts,
        },
        features_off,
    };

    send_json(&headers, &snapshot, Keep::Never)
}

/// `GET /internal/metrics`: lock-free per-route-group request, 5xx error, and latency-bucket snapshot.
pub async fn metrics(State(state): State<Shared>, headers: HeaderMap) -> ApiResult<Response> {
    authorize(&state, &headers)?;
    let snapshot = state
        .metrics
        .snapshot(state.config.max_in_flight_requests());
    send_json(&headers, &snapshot, Keep::Never)
}
