//! Operator health endpoint (`GET /internal/health`) gating, live snapshot, and privacy tests.

mod common;

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::{Harness, call, get, harness, harness_no_data, harness_play_with};
use contract::finder::{FindAnswer, FindOutcome, FinderHealth, FoundSource};
use contract::hello::ServiceState;
use contract::play::AttemptKind;
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use serde_json::json;
use server_play::{HttpFinder, MemoryFinder, MemoryPlayLog, Play};

/// The token the tests that read the page are given.
const OPERATOR: &str = "ops-test-token-value";

fn loopback_v4() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 41000)
}

fn loopback_v6() -> SocketAddr {
    SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 41001)
}

fn remote_v4() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 42)), 41002)
}

fn source(url: &str) -> FoundSource {
    FoundSource {
        url: url.to_owned(),
        kind: AttemptKind::Hls,
        group: String::from("a-provider"),
        headers: BTreeMap::new(),
        verified: true,
        container: None,
        height: None,
        audio: Vec::new(),
        key_system: None,
        ttl_s: None,
        cache_scope: None,
    }
}

async fn enter_profile(server: &Harness) -> String {
    let (_, token) = common::member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let id = list.body["profiles"][0]["id"].as_str().unwrap().to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{id}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    token
}

async fn mock_finder_health(health: FinderHealth) -> String {
    let body = health.encode_proto().expect("encode FinderHealth");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind port");
    let address = format!("http://{}", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut stream, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut ignored = [0u8; 4096];
                let _ = stream.read(&mut ignored).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {PROTOBUF_MEDIA_TYPE}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(&body).await;
                let _ = stream.flush().await;
            });
        }
    });
    address
}

#[tokio::test]
async fn internal_health_is_off_without_an_operator_token_even_from_this_machine() {
    // A front program on the same machine makes every visitor look local, so being local proves
    // nothing. With no token configured the page is not there for anybody.
    let server = harness(&[("CLIENT_ADDRESS_HEADER", "x-forwarded-for")]);

    for peer in [
        None,
        Some(loopback_v4()),
        Some(loopback_v6()),
        Some(remote_v4()),
    ] {
        let mut asked = get("/internal/health").no_version();
        if let Some(peer) = peer {
            asked = asked.peer(peer);
        }
        let answer = asked.on(&server.state).await;
        assert_eq!(
            answer.status,
            StatusCode::NOT_FOUND,
            "{peer:?}: {}",
            answer.body
        );
    }
}

#[tokio::test]
async fn internal_health_enforces_operator_token_when_configured() {
    let server = harness(&[("OPERATOR_TOKEN", "ops-secret-token-value")]);

    let missing_even_from_loopback = get("/internal/health")
        .no_version()
        .peer(loopback_v4())
        .on(&server.state)
        .await;
    assert_eq!(missing_even_from_loopback.status, StatusCode::UNAUTHORIZED);
    assert_eq!(missing_even_from_loopback.code(), "unauthorized");

    let wrong = get("/internal/health")
        .no_version()
        .token("wrong-token-value")
        .peer(loopback_v4())
        .on(&server.state)
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);

    let valid = get("/internal/health")
        .no_version()
        .token("ops-secret-token-value")
        .on(&server.state)
        .await;
    assert_eq!(valid.status, StatusCode::OK, "{}", valid.body);
}

#[tokio::test]
async fn internal_health_reports_live_rollups_catalogue_index_finders_and_schema() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![source("https://edge-ok.example/stream.m3u8")],
        job: None,
    }));
    let mut server = harness_play_with(finder, &[("OPERATOR_TOKEN", OPERATOR)]);
    let log = Arc::new(MemoryPlayLog::default());
    Arc::get_mut(&mut server.state)
        .expect("one owner")
        .keep_play_log(log);

    // Before building index, catalogue is loaded with degraded index.
    let before = get("/internal/health")
        .no_version()
        .token(OPERATOR)
        .on(&server.state)
        .await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body);
    assert_eq!(before.body["status"], "degraded");
    assert_eq!(before.body["catalogue"]["loaded"], true);
    assert_eq!(before.body["catalogue"]["index"], "degraded");
    assert_eq!(before.body["catalogue"]["index_loaded"], false);
    assert_eq!(before.body["finder"]["state"], "ready");

    // Build HNSW index on the loaded set; index state transitions to ready.
    let index_path = common::folder("index").join("hnsw.bin");
    server
        .state
        .data
        .as_ref()
        .expect("dataset")
        .load()
        .build_index(&index_path)
        .expect("index builds");

    // Post real play health events through /v1/play/{id}/events.
    let token = enter_profile(&server).await;
    let started_play = call(Method::POST, "/v1/play")
        .token(&token)
        .json(json!({ "title": "movie:100" }))
        .on(&server.state)
        .await;
    assert_eq!(started_play.status, StatusCode::OK, "{}", started_play.body);
    let play_id = started_play.body["play_id"].as_str().unwrap().to_owned();

    let events_answer = call(Method::POST, &format!("/v1/play/{play_id}/events"))
        .token(&token)
        .header("client-class", "tv")
        .json(json!({
            "events": [
                { "name": "failure", "at_ms": 0, "host": "bad.example", "failure": "segment" },
                { "name": "ended", "at_ms": 500, "host": "bad.example" },
                { "name": "first_frame", "at_ms": 1000, "host": "edge-ok.example", "first_frame_ms": 1200 },
                { "name": "rebuffer", "at_ms": 5000, "host": "edge-ok.example" },
                { "name": "rebuffer", "at_ms": 9000, "host": "edge-ok.example" },
                { "name": "ended", "at_ms": 20000, "host": "edge-ok.example" }
            ]
        }))
        .on(&server.state)
        .await;
    assert_eq!(
        events_answer.status,
        StatusCode::OK,
        "{}",
        events_answer.body
    );

    let after = get("/internal/health")
        .no_version()
        .token(OPERATOR)
        .on(&server.state)
        .await;
    assert_eq!(after.status, StatusCode::OK, "{}", after.body);
    assert_eq!(after.body["status"], "ready");
    assert_eq!(after.body["build"]["id"], "test-build");
    assert_eq!(
        after.body["build"]["wire_max"],
        contract::version::WIRE_VERSION
    );
    assert_eq!(
        after.body["schema"]["manifest_schema_expected"],
        server_catalog::manifest::SCHEMA_VERSION
    );
    assert_eq!(
        after.body["schema"]["manifest_schema_loaded"],
        server_catalog::manifest::SCHEMA_VERSION
    );
    assert_eq!(
        after.body["schema"]["key_scheme_loaded"],
        server_catalog::manifest::KEY_SCHEME
    );
    assert_eq!(after.body["schema"]["database_connected"], true);
    assert_eq!(after.body["schema"]["play_log_active"], true);

    assert_eq!(after.body["catalogue"]["index"], "ready");
    assert_eq!(after.body["catalogue"]["index_loaded"], true);
    assert_eq!(after.body["catalogue"]["index_errors"], 0);
    assert!(
        !after.body["catalogue"]["data_hash"]
            .as_str()
            .unwrap()
            .is_empty()
    );

    let hosts = after.body["reachability"]["hosts"].as_array().unwrap();
    assert_eq!(hosts.len(), 2);
    let ok_host = hosts
        .iter()
        .find(|row| row["host"] == "edge-ok.example")
        .expect("edge-ok host");
    assert_eq!(ok_host["class"], "tv");
    assert_eq!(ok_host["days"], 1);
    assert_eq!(ok_host["tries"], 1);
    assert_eq!(ok_host["starts"], 1);
    assert_eq!(ok_host["first_frame_ms_sum"], 1200);
    assert_eq!(ok_host["mean_start_ms"], 1200);
    assert_eq!(ok_host["rebuffers"], 2);
    assert_eq!(ok_host["ended_without_picture"], 0);
    assert_eq!(ok_host["failures_total"], 0);
    assert_eq!(ok_host["failures"], json!({}));

    let bad_host = hosts
        .iter()
        .find(|row| row["host"] == "bad.example")
        .expect("bad host");
    assert_eq!(bad_host["tries"], 1);
    assert_eq!(bad_host["starts"], 0);
    assert_eq!(bad_host["mean_start_ms"], json!(null));
    assert_eq!(bad_host["ended_without_picture"], 1);
    assert_eq!(bad_host["failures_total"], 1);
    assert_eq!(bad_host["failures"]["segment"], 1);
}

#[tokio::test]
async fn internal_health_reports_dark_and_down_http_finders_and_missing_catalogue() {
    let ready_addr = mock_finder_health(FinderHealth {
        build: String::from("f-ok"),
        state: ServiceState::Ready,
        slots: vec![contract::finder::SlotHealth {
            name: String::from("alpha"),
            state: ServiceState::Ready,
            consecutive_failures: Some(0),
            resting_remaining_s: None,
        }],
    })
    .await;
    let dark_addr = mock_finder_health(FinderHealth {
        build: String::from("f-dark"),
        state: ServiceState::Degraded,
        slots: Vec::new(),
    })
    .await;
    let dead_addr = String::from("http://127.0.0.1:1");
    let joined = format!("{ready_addr},{dark_addr},{dead_addr}");
    let mut server = harness_no_data(&[
        ("OPERATOR_TOKEN", OPERATOR),
        ("FINDER_URLS", joined.as_str()),
        ("FINDER_TOKEN", "finder-secret-never-shown"),
    ]);
    let http = HttpFinder::new(
        &[ready_addr.clone(), dark_addr.clone(), dead_addr.clone()],
        "finder-secret-never-shown",
    )
    .expect("http finder");
    Arc::get_mut(&mut server.state).expect("one owner").play = Some(Play::new(Arc::new(http)));

    let answer = get("/internal/health")
        .no_version()
        .token(OPERATOR)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["status"], "down");
    assert_eq!(answer.body["catalogue"]["loaded"], false);
    assert_eq!(answer.body["catalogue"]["index"], "down");
    assert_eq!(answer.body["finder"]["state"], "degraded");
    assert_eq!(answer.body["finder"]["configured_count"], 3);
    assert_eq!(answer.body["finder"]["dark_or_degraded"], 1);
    assert_eq!(answer.body["finder"]["down"], 1);
    let probes = answer.body["finder"]["finders"].as_array().unwrap();
    assert_eq!(probes.len(), 3);
    let ready_probe = probes
        .iter()
        .find(|p| p["address"] == ready_addr)
        .expect("ready finder probe");
    assert_eq!(ready_probe["slots"][0]["name"], "alpha");
    assert_eq!(ready_probe["slots"][0]["state"], "ready");
    let dark_probe = probes
        .iter()
        .find(|p| p["address"] == dark_addr)
        .expect("dark finder probe");
    assert_eq!(dark_probe["dark_or_resting"], true);
    assert_eq!(dark_probe["build"], "f-dark");
}

#[tokio::test]
async fn internal_health_omits_account_profile_and_secret_data() {
    let finder = Arc::new(MemoryFinder::answering(FindAnswer {
        outcome: FindOutcome::Found,
        sources: vec![source("https://cdn.example/video.m3u8")],
        job: None,
    }));
    let mut custom = harness(&[
        ("OPERATOR_TOKEN", "op-secret-do-not-leak"),
        ("FINDER_URLS", "http://127.0.0.1:41999"),
        ("FINDER_TOKEN", "finder-secret-do-not-leak"),
        ("DRM_LICENSE_ADDRESS", "https://drm.example/key"),
        ("DRM_TOKEN", "drm-secret-do-not-leak"),
        ("MAIL_HOOK_SECRET", "v1,whsec_c2FtcGxlLXNlY3JldA=="),
        ("DATABASE_URL", "postgres://postgres:dbpass@127.0.0.1/db"),
    ]);
    let log = Arc::new(MemoryPlayLog::default());
    {
        let state = Arc::get_mut(&mut custom.state).expect("one owner");
        state.play = Some(Play::new(finder));
        state.keep_play_log(log);
    }

    let (account_id, token) = common::member(&custom.door).await;
    let profiles = get("/v1/profiles").token(&token).on(&custom.state).await;
    let profile_id = profiles.body["profiles"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let profile_name = profiles.body["profiles"][0]["name"]
        .as_str()
        .unwrap()
        .to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{profile_id}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&custom.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    let played = call(Method::POST, "/v1/play")
        .token(&token)
        .json(json!({ "title": "movie:100" }))
        .on(&custom.state)
        .await;
    assert_eq!(played.status, StatusCode::OK, "{}", played.body);
    let play_id = played.body["play_id"].as_str().unwrap();
    let logged = call(Method::POST, &format!("/v1/play/{play_id}/events"))
        .token(&token)
        .json(json!({
            "events": [{ "name": "first_frame", "at_ms": 0, "host": "cdn.example", "first_frame_ms": 400 }]
        }))
        .on(&custom.state)
        .await;
    assert_eq!(logged.status, StatusCode::OK, "{}", logged.body);

    let answer = get("/internal/health")
        .no_version()
        .token("op-secret-do-not-leak")
        .on(&custom.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(
        answer.body["reachability"]["hosts"][0]["host"],
        "cdn.example"
    );
    let text = answer.body.to_string();
    for forbidden in [
        account_id.to_string().as_str(),
        profile_id.as_str(),
        profile_name.as_str(),
        "example.test",
        "Test",
        "Person",
        "op-secret-do-not-leak",
        "finder-secret-do-not-leak",
        "drm-secret-do-not-leak",
        "c2FtcGxlLXNlY3JldA",
        "dbpass",
    ] {
        assert!(!text.contains(forbidden), "leaked {forbidden} in {text}");
    }
    let off = answer.body["features_off"].as_array().unwrap();
    assert!(
        !off.iter().any(|entry| entry["feature"] == "drm"),
        "drm is configured and must not be reported off: {off:?}"
    );
}

#[tokio::test]
async fn internal_health_reports_drm_off_when_unconfigured() {
    let server = harness(&[("OPERATOR_TOKEN", OPERATOR)]);
    let answer = get("/internal/health")
        .no_version()
        .token(OPERATOR)
        .on(&server.state)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let off = answer.body["features_off"].as_array().unwrap();
    assert!(
        off.iter().any(|entry| entry["feature"] == "drm"),
        "drm should be listed in features_off when unconfigured: {off:?}"
    );
}

#[tokio::test]
async fn metrics_require_operator_access_and_count_shed_requests_at_the_configured_limit() {
    let metrics = || get("/internal/metrics").no_version();
    assert_eq!(
        metrics().on(&harness(&[]).state).await.status,
        StatusCode::NOT_FOUND
    );
    let server = harness(&[
        ("OPERATOR_TOKEN", OPERATOR),
        ("MAX_IN_FLIGHT_REQUESTS", "1"),
    ]);
    assert_eq!(
        metrics().token("wrong").on(&server.state).await.status,
        StatusCode::UNAUTHORIZED
    );
    let slot = server.state.in_flight.try_acquire().unwrap();
    let shed = get("/v1/search").on(&server.state).await;
    assert_eq!(shed.status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(shed.headers.contains_key("retry-after"));
    drop(slot);
    let answer = metrics().token(OPERATOR).on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.headers["cache-control"], "no-store");
    assert_eq!(answer.body["max_in_flight_requests"], 1);
    let search = &answer.body["route_groups"]["search"];
    assert_eq!(search["requests"], 1);
    assert_eq!(search["errors_5xx"], 1);
    assert!(!answer.body.to_string().contains(OPERATOR));
}
