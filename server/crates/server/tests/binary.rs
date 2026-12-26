//! The real binary as a process, on the sample set, on 127.0.0.1. Nothing outside this machine is
//! called, and the process ends with the test.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use contract::error::{ErrorBody, ErrorCode};
use contract::hello::{Hello, Ready, ServiceState};
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use serde_json::Value;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("server_binary_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Ends the process however the test ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    listener.local_addr().expect("address").port()
}

fn serve(pairs: &[(&str, String)]) -> Running {
    let mut command = Command::new(env!("CARGO_BIN_EXE_server"));
    command
        .env_clear()
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in pairs {
        command.env(name, value);
    }
    Running(command.spawn().expect("the binary starts"))
}

async fn ready(port: u16) -> Ready {
    let started = Instant::now();
    loop {
        let address = format!("http://127.0.0.1:{port}/v1/ready");
        if let Ok(answer) = reqwest::get(&address).await {
            assert_eq!(
                answer
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok()),
                Some(PROTOBUF_MEDIA_TYPE)
            );
            let bytes = answer.bytes().await.expect("bytes");
            return Ready::decode_proto(&bytes).expect("protobuf Ready");
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the server did not answer"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn h68_the_process_serves_ready_and_hello_on_the_sample_with_the_build_named() {
    let dir = folder("serve");
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let port = free_port();
    let _server = serve(&[
        ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
        ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
        ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
        ("BUILD_ID", String::from("process-test")),
        ("BRAND_NAME", String::from("Sample")),
    ]);
    let answer = ready(port).await;
    assert_eq!(answer.build, "process-test");
    assert_eq!(answer.index, ServiceState::Degraded);
    assert!(!answer.data_hash.is_empty());
    let hello_res = reqwest::get(format!("http://127.0.0.1:{port}/v1/hello"))
        .await
        .unwrap();
    assert_eq!(
        hello_res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some(PROTOBUF_MEDIA_TYPE)
    );
    let hello = Hello::decode_proto(&hello_res.bytes().await.unwrap()).expect("protobuf Hello");
    assert_eq!(hello.brand.name, "Sample");
    assert!(hello.features.accounts_required);
}

#[tokio::test]
async fn server_reports_local_open_films_without_a_finder_service() {
    let dir = folder("open_films");
    std::fs::create_dir_all(&dir).unwrap();
    let films = dir.join("films.json");
    for (text, expected) in [
        (
            r#"[{"title":"movie:100","url":"https://open.example/test.m3u8","kind":"hls","licence":"CC BY"}]"#,
            "ready",
        ),
        ("[]", "degraded"),
        ("invalid list", "degraded"),
    ] {
        std::fs::write(&films, text).unwrap();
        let port = free_port();
        let _server = serve(&[
            ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
            ("OPEN_FILMS_FILE", films.display().to_string()),
            ("OPERATOR_TOKEN", String::from("local-operator-test")),
        ]);
        ready(port).await;
        let health: Value = reqwest::Client::new()
            .get(format!("http://127.0.0.1:{port}/internal/health"))
            .bearer_auth("local-operator-test")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(health["finder"]["configured"], true);
        assert_eq!(health["finder"]["configured_count"], 1);
        assert_eq!(
            health["finder"]["finders"][0]["address"],
            "open-films (local)"
        );
        assert_eq!(health["finder"]["finders"][0]["state"], expected);
    }
}

#[test]
fn config_probe_accepts_local_video_with_authenticated_remote_subtitles() {
    let probe = |token| {
        let mut process = Command::new(env!("CARGO_BIN_EXE_server"));
        process
            .env_clear()
            .arg("--check-config")
            .env("SERVER_LISTEN", "127.0.0.1:0")
            .env("OPEN_FILMS_FILE", "/operator/films.json")
            .env("SUBTITLE_URLS", "http://127.0.0.1:13");
        if token {
            process.env("FINDER_TOKEN", "subtitle-service-test");
        }
        process.output().unwrap().status.success()
    };
    assert!(probe(true));
    assert!(!probe(false));
}

#[tokio::test]
async fn s213_a_server_with_no_settings_says_so_and_stops_with_no_address() {
    let output = Command::new(env!("CARGO_BIN_EXE_server"))
        .env_clear()
        .output()
        .expect("the binary runs");
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("SERVER_LISTEN"), "{text}");
}

#[tokio::test]
async fn s151_a_set_refused_at_start_leaves_titles_off_and_the_server_up() {
    let dir = folder("refused");
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    std::fs::write(dir.join("vectors.keys"), [0u8; 4]).unwrap();
    let port = free_port();
    let _server = serve(&[
        ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
        ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
        ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
    ]);
    let answer = ready(port).await;
    assert_eq!(answer.index, ServiceState::Down);
    assert_eq!(answer.data_hash, "");
}

#[tokio::test]
async fn h63_h64_with_no_signing_key_the_set_is_not_served_and_the_server_stays_up() {
    let dir = folder("unsigned");
    let manifest = server_catalog::sample::write_sample(&dir);
    assert!(dir.join("manifest.sig").exists(), "the sample is signed");
    let port = free_port();
    let _server = serve(&[
        ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
        ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
        ("BUILD_ID", String::from("no-keys")),
    ]);
    let answer = ready(port).await;
    assert_eq!(answer.build, "no-keys", "the server answers");
    assert_eq!(answer.index, ServiceState::Down, "no set is in use");
    assert_eq!(answer.data_hash, "", "no set is in use");
    let titles = reqwest::get(format!(
        "http://127.0.0.1:{port}/v1/public/titles/movie/{}",
        server_catalog::sample::special::SHARED_ID
    ))
    .await
    .unwrap();
    assert_ne!(
        titles.status(),
        reqwest::StatusCode::OK,
        "a set that cannot be checked serves no title"
    );
}

#[test]
fn h63_h64_a_command_with_no_signing_key_refuses_and_says_which_setting() {
    let dir = folder("unsigned_command");
    let manifest = server_catalog::sample::write_sample(&dir);
    let index = dir.join("index.bin");
    for args in [["index", "build"], ["check", "pages"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_server"))
            .env_clear()
            .env("DATA_MANIFEST", &manifest)
            .env("INDEX_PATH", &index)
            .args(args)
            .output()
            .expect("the binary runs");
        assert!(!output.status.success(), "{args:?} read an unchecked set");
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("DATA_PUBLIC_KEYS"), "{args:?}: {text}");
    }
    assert!(!index.exists(), "no index was built from an unchecked set");
}

#[test]
fn s138_the_index_builds_from_the_command_and_the_page_check_prints() {
    let dir = folder("index");
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let index = dir.join("index.bin");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_server"))
            .env_clear()
            .env("DATA_MANIFEST", &manifest)
            .env("DATA_PUBLIC_KEYS", &keys)
            .env("INDEX_PATH", &index)
            .args(args)
            .output()
            .expect("the binary runs")
    };
    assert!(run(&["index", "build"]).status.success());
    assert!(
        server_catalog::index::read_stamp(&index).is_some(),
        "the index has its stamp"
    );
    let check = run(&["check", "pages"]);
    assert!(check.status.success());
    let text = String::from_utf8_lossy(&check.stdout);
    assert!(text.contains("adult movie film.dramas"), "{text}");
    assert!(run(&["nonsense"]).stderr.len() > 10);
}

#[test]
fn config_probe_checks_limits_without_connecting_or_echoing_values() {
    let probe = |key: &str, value: &str| {
        Command::new(env!("CARGO_BIN_EXE_server"))
            .env_clear()
            .arg("--check-config")
            .env("SERVER_LISTEN", "127.0.0.1:0")
            .env("DATABASE_URL", "no-connection-should-be-made")
            .env(key, value)
            .output()
            .unwrap()
    };
    assert!(probe("STREAMS_RAYON_THREADS", "2").status.success());
    for (key, value) in [
        ("STREAMS_RAYON_THREADS", "0"),
        ("STREAMS_BCRYPT_CONCURRENCY", "65"),
        ("MAX_IN_FLIGHT_REQUESTS", "secret-placeholder"),
        ("SERVER_LISTEN", "invalid listen address"),
        ("FINDER_TOKEN", "secret-placeholder"),
        ("DATA_MANIFEST", "missing-keys"),
    ] {
        let out = probe(key, value);
        assert!(!out.status.success());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains(key));
        assert!(!error.contains("secret-placeholder"));
        assert!(!String::from_utf8_lossy(&out.stdout).contains("secret-placeholder"));
    }
}

#[tokio::test]
async fn live_binary_enforces_protobuf_on_api_routes_and_keeps_ops_health_json() {
    let dir = folder("proto_shell");
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let port = free_port();
    let operator = "shell-ops-token-123";
    let _server = serve(&[
        ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
        ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
        ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
        ("OPERATOR_TOKEN", operator.to_owned()),
        ("BRAND_NAME", String::from("ShellTest")),
    ]);
    let _ = ready(port).await;
    let client = reqwest::Client::new();

    // Even when a client asks for JSON and tries to spoof x-streams-dev-json, production /v1/*
    // always answers application/x-protobuf.
    let hello = client
        .get(format!("http://127.0.0.1:{port}/v1/hello"))
        .header("accept", "application/json")
        .header("x-streams-dev-json", "1")
        .send()
        .await
        .expect("hello");
    assert_eq!(hello.status(), reqwest::StatusCode::OK);
    assert_eq!(
        hello
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some(PROTOBUF_MEDIA_TYPE)
    );
    let parsed_hello = Hello::decode_proto(&hello.bytes().await.expect("bytes")).expect("proto");
    assert_eq!(parsed_hello.brand.name, "ShellTest");

    // JSON POST on /v1/* is refused with 415 Unsupported Media Type + Protobuf ErrorBody.
    let refused = client
        .post(format!("http://127.0.0.1:{port}/v1/auth/password"))
        .header("api-version", contract::version::WIRE_VERSION)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(r#"{"email":"a@b.test","password":"secret"}"#)
        .send()
        .await
        .expect("sign_in");
    assert_eq!(
        refused.status(),
        reqwest::StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
    assert_eq!(
        refused
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some(PROTOBUF_MEDIA_TYPE)
    );
    let err = ErrorBody::decode_proto(&refused.bytes().await.expect("bytes")).expect("proto err");
    assert_eq!(err.code, ErrorCode::BadRequest);
    assert_eq!(err.label, "error.media_type");

    // /internal/health remains JSON for operators.
    let health = client
        .get(format!("http://127.0.0.1:{port}/internal/health"))
        .header("authorization", format!("Bearer {operator}"))
        .send()
        .await
        .expect("health");
    assert_eq!(health.status(), reqwest::StatusCode::OK);
    assert_eq!(
        health
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json")
    );
    let json: Value = health.json().await.expect("health json");
    assert_eq!(json["catalogue"]["loaded"], true);
}
