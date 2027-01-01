//! The core, the server and the finder, each the real thing, as one system. The core goes through
//! the same boundary a device host calls, and every request it asks for goes over a real socket.

mod processes;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use contract::Body;
use contract::account::{
    DeviceCardAnswer, DeviceCode, DeviceDecision, DeviceTokenAnswer, Done, ProfileEntered,
    ProfileList, SignUp, SignedIn,
};
use contract::command::{Changes, CommandAnswer};
use contract::core_msg::{
    Action, BodyTarget, CoreConfig, CoreIn, CoreInTag, CoreOut, Effect, EffectBody, Event,
    EventBody, HttpMethod, NoAnswerReason,
};
use contract::error::ErrorBody;
use contract::hello::Hello;
use contract::kept::{KeptEntry, KeptIndex};
use contract::play::{Marks, MoreAttempts, PlayAnswer};
use contract::screen::{Nav, Screen, TitleDetail};
use contract::version::{WIRE_VERSION, WireDate};
use contract_proto::convert::ProtoWire as _;
use core_rules::Wire;
use core_rules::net::route_of;
use core_rules::wire::Wired;
use kit_core::boundary::Boundary;
use processes::{built, free_port, migrated, start, wait_for};
use serde_json::{Value, json};

const TOKEN: &str = "a-service-token-for-this-run-only";

/// A host in the plainest form: it drives the real ABI 2 C boundary over protobuf,
/// performs every effect for real, and writes down what it saw.
struct Host {
    driver: Boundary,
    wire: Wire,
    base: String,
    client: reqwest::Client,
    secrets: BTreeMap<String, Body>,
    began: Instant,
    pages: Vec<Value>,
    /// Screen bodies served straight from the offline layer's durable store (zero HTTP).
    cached_pages: Vec<Value>,
    routes: Vec<Value>,
    player: Vec<Value>,
    sent: Vec<String>,
    logs: Vec<String>,
    answers: Vec<String>,
    bodies: Vec<(String, Value)>,
    /// The media type of every answer that had a body.
    media: Vec<String>,
    /// The device's store, for the offline layer.
    store: BTreeMap<String, Body>,
    /// Method and path of each request, by effect id, so a kept page can be read.
    asked: BTreeMap<String, (HttpMethod, String)>,
    /// The next answer from an address that ends like this never arrives, though the server did
    /// what it was asked.
    lose: Option<&'static str>,
    view: Value,
    wake: Option<u64>,
}

impl Host {
    fn open(base: &str, class: &str, form: &str, seed: &str) -> Self {
        Self::opened(base, class, form, seed, None)
    }

    /// With the offline layer and a store of this many bytes.
    fn layered(base: &str, seed: &str, storage_bytes: u64) -> Self {
        let layer = json!({"boot_id": "boot-1", "storage_bytes": storage_bytes});
        Self::opened(base, "web", "desktop", seed, Some(layer))
    }

    fn opened(base: &str, class: &str, form: &str, seed: &str, layer: Option<Value>) -> Self {
        let mut config = json!({
            "app": "wired", "class": class, "contract": WIRE_VERSION, "form": form, "mode": "local",
            "os": "test", "seed": seed, "type": "core_config", "version": "1.0.0",
        });
        if let Some(layer) = layer {
            config["layer"] = layer;
        }
        let typed: CoreConfig = serde_json::from_value(config).expect("a config");
        let bytes = typed.encode_proto().expect("encoded config");
        let driver = Boundary::open(&bytes).expect("the core opens");
        Self {
            driver,
            wire: Wire::Proto,
            base: base.to_owned(),
            client: reqwest::Client::new(),
            secrets: BTreeMap::new(),
            began: Instant::now(),
            pages: Vec::new(),
            cached_pages: Vec::new(),
            routes: Vec::new(),
            player: Vec::new(),
            sent: Vec::new(),
            logs: Vec::new(),
            answers: Vec::new(),
            bodies: Vec::new(),
            media: Vec::new(),
            store: BTreeMap::new(),
            asked: BTreeMap::new(),
            lose: None,
            view: json!({}),
            wake: None,
        }
    }

    /// Step at each wake, as a host does, until this holds.
    async fn wake_until(&mut self, done: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        while !done(self) {
            assert!(
                began.elapsed() < Duration::from_secs(30),
                "still waiting. answers {:?} view {}",
                self.answers,
                self.view
            );
            let wake = self.wake.expect("the core asked to be woken");
            let mono = u64::try_from(self.began.elapsed().as_millis()).expect("millis");
            tokio::time::sleep(Duration::from_millis(wake.saturating_sub(mono))).await;
            self.step(Vec::new()).await;
        }
    }

    /// A screen's request, with its body written on this host's wire.
    async fn request<T: Wired>(&mut self, id: &str, method: HttpMethod, path: &str, body: &T) {
        let event = Event {
            id: Some(id.to_owned()),
            body: EventBody::Action {
                action: Action::Request {
                    method,
                    path: path.to_owned(),
                    body: Some(self.wire.write(body).expect("a body this wire can write")),
                },
            },
        };
        self.step_typed(vec![event]).await;
    }

    /// Every answer with a body came in this host's wire.
    fn spoke_only_its_wire(&self) {
        let wanted = self.wire.media();
        assert!(!self.media.is_empty());
        let other: Vec<&String> = self
            .media
            .iter()
            .filter(|m| !m.starts_with(wanted))
            .collect();
        assert!(other.is_empty(), "answers not in {wanted}: {other:?}");
    }

    /// The last answer from this path, as the JSON value it decodes to.
    fn last_body(&self, path: &str) -> Value {
        self.bodies
            .iter()
            .rev()
            .find(|(asked, _)| asked == path)
            .map(|(_, body)| body.clone())
            .unwrap_or_else(|| panic!("no answer from {path}: {:?}", self.answers))
    }

    fn core_step(&mut self, input: &CoreIn) -> CoreOut {
        let bytes = input.encode_proto().expect("an input");
        let output = self.driver.step(&bytes).expect("a step");
        CoreOut::decode_proto(&output).expect("the core's message")
    }

    async fn step(&mut self, events: Vec<Value>) {
        let events = events
            .into_iter()
            .map(|event| serde_json::from_value(event).expect("an event"))
            .collect();
        self.step_typed(events).await;
    }

    async fn step_typed(&mut self, mut events: Vec<Event>) {
        for _ in 0..64 {
            let mono = u64::try_from(self.began.elapsed().as_millis()).expect("millis");
            let input = CoreIn {
                contract: WireDate::current(),
                tag: CoreInTag::default(),
                now_ms: 1_793_836_800_000 + mono,
                mono_ms: mono,
                events,
            };
            let out = self.core_step(&input);
            assert!(out.unsupported.is_empty(), "{:?}", out.unsupported);
            let view = out.view.as_ref().map(serde_json::to_value);
            if let Some(Ok(Value::Object(parts))) = view {
                for (part, content) in parts {
                    self.view[part] = content;
                }
            }
            self.wake = out.next_wake_ms;
            events = Vec::new();
            for effect in out.effects {
                self.perform(effect, &mut events).await;
            }
            if events.is_empty() {
                return;
            }
        }
        panic!("the core never settled");
    }

    /// An answer as the JSON value it decodes to on the protobuf wire.
    fn read(&self, method: HttpMethod, path: &str, status: u16, bytes: &[u8]) -> Value {
        if bytes.is_empty() {
            return Value::Null;
        }
        let response = route_of(method, path).map_or("", |route| route.response);
        let name = if (200..300).contains(&status) {
            response
        } else {
            "ErrorBody"
        };
        proto_value(name, bytes)
    }

    async fn perform(&mut self, effect: Effect, results: &mut Vec<Event>) {
        let Effect { id, body } = effect;
        match body {
            EffectBody::Http {
                method,
                path,
                headers,
                body,
                to,
                ..
            } => {
                let word = serde_json::to_value(method).expect("method");
                let word = word.as_str().expect("a word").to_uppercase();
                self.sent.push(format!("{word} {path}"));
                self.asked.insert(id.clone(), (method, path.clone()));
                let mut request = self.client.request(
                    reqwest::Method::from_bytes(word.as_bytes()).expect("a method"),
                    format!("{}{path}", self.base),
                );
                // The core names the media type of its body, and what it accepts, in these.
                for (name, value) in &headers {
                    request = request.header(name, value);
                }
                if let Some(body) = body {
                    request = request.body(body.0);
                }
                let answer = request.send().await;
                let lost = self.lose.is_some_and(|end| path.ends_with(end));
                if lost {
                    self.lose = None;
                }
                let answer = match answer {
                    Ok(answer) if !lost => answer,
                    _ => {
                        results.push(Event {
                            id: Some(id),
                            body: EventBody::HttpFailed {
                                reason: NoAnswerReason::Offline,
                            },
                        });
                        return;
                    }
                };
                let status = answer.status().as_u16();
                let etag = answer
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                let media = answer
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                let bytes = answer.bytes().await.expect("a body").to_vec();
                if !bytes.is_empty() {
                    self.media.push(media.unwrap_or_default());
                }
                let value = self.read(method, &path, status, &bytes);
                self.bodies.push((path.clone(), value.clone()));
                self.answers.push(format!(
                    "{status} {path} {}",
                    value.to_string().chars().take(300).collect::<String>()
                ));
                let to_screen = to == BodyTarget::Screen && (200..300).contains(&status);
                if to_screen {
                    self.pages.push(value);
                }
                results.push(Event {
                    id: Some(id),
                    body: EventBody::HttpDone {
                        status: u32::from(status),
                        headers: etag
                            .map(|etag| ("etag".to_owned(), etag))
                            .into_iter()
                            .collect(),
                        body: (!to_screen && !bytes.is_empty()).then_some(Body(bytes)),
                    },
                });
            }
            EffectBody::Secret { op, name, value } => {
                let word = serde_json::to_value(op).expect("op");
                let mut answer = None;
                match word.as_str() {
                    Some("get") => answer = self.secrets.get(&name).cloned(),
                    Some("put") => {
                        self.secrets.insert(name, value.unwrap_or_default());
                    }
                    _ => {
                        self.secrets.remove(&name);
                    }
                }
                results.push(Event {
                    id: Some(id),
                    body: EventBody::SecretDone { value: answer },
                });
            }
            EffectBody::Store { op, key, value } => {
                let key = key.unwrap_or_default();
                let mut done = EventBody::StoreDone {
                    value: None,
                    keys: Vec::new(),
                };
                match serde_json::to_value(op).expect("op").as_str() {
                    Some("get") => {
                        done = EventBody::StoreDone {
                            value: self.store.get(&key).cloned(),
                            keys: Vec::new(),
                        };
                    }
                    Some("put") => {
                        self.store.insert(key, value.unwrap_or_default());
                    }
                    Some("delete") => {
                        self.store.remove(&key);
                    }
                    Some("list") => {
                        let keys = self.store.keys().filter(|k| k.starts_with(&key));
                        done = EventBody::StoreDone {
                            value: None,
                            keys: keys.cloned().collect(),
                        };
                    }
                    other => panic!("a store op this host does not know: {other:?}"),
                }
                results.push(Event {
                    id: Some(id),
                    body: done,
                });
            }
            EffectBody::Timer { .. } => {
                results.push(Event {
                    id: Some(id),
                    body: EventBody::Unsupported,
                });
            }
            EffectBody::Player { command } => {
                self.player
                    .push(serde_json::to_value(command).expect("command"));
            }
            EffectBody::Open { target } => {
                self.routes
                    .push(serde_json::to_value(target).expect("target"));
            }
            EffectBody::View { body, .. } => {
                if let Some(body) = body {
                    if let Some((method, path)) = self.asked.get(&body.request).cloned() {
                        let page = self.read(method, &path, 200, body.body.as_bytes());
                        self.pages.push(page);
                    } else {
                        // A cache hit in `platform/offline` answers directly from the durable
                        // store without emitting an `EffectBody::Http`, so `body.request` was
                        // never recorded in `self.asked`. Decode from the active route target.
                        let target = self.view["route"]["target"].as_str().unwrap_or("");
                        let path = match target {
                            "title" => "/v1/titles/movie/0",
                            // The menu is kept beside the page, and both may come at once.
                            _ if Screen::decode_proto(body.body.as_bytes()).is_err() => "/v1/nav",
                            _ => "/v1/screens/home",
                        };
                        let page = self.read(HttpMethod::Get, path, 200, body.body.as_bytes());
                        self.cached_pages.push(page.clone());
                        self.pages.push(page);
                    }
                }
            }
            EffectBody::Log { code, .. } => self.logs.push(code),
            other => panic!("an effect this host does not know: {other:?}"),
        }
    }
}

/// A protobuf answer as the JSON value of the contract type the route table names.
fn proto_value(name: &str, bytes: &[u8]) -> Value {
    macro_rules! read {
        ($($ty:ident),* $(,)?) => {
            match name {
                $(stringify!($ty) => serde_json::to_value(
                    $ty::decode_proto(bytes).unwrap_or_else(|e| panic!("{name}: {e:?}")),
                )
                .expect("a value"),)*
                other => panic!("this host reads no {other}"),
            }
        };
    }
    read!(
        Changes,
        CommandAnswer,
        DeviceCardAnswer,
        DeviceCode,
        DeviceTokenAnswer,
        Done,
        ErrorBody,
        Hello,
        Marks,
        MoreAttempts,
        Nav,
        PlayAnswer,
        ProfileEntered,
        ProfileList,
        Screen,
        SignedIn,
        TitleDetail,
    )
}

/// The first title key anywhere in a page.
fn join(email: &str, password: &str) -> SignUp {
    SignUp {
        email: email.to_owned(),
        password: password.to_owned(),
        first_name: "Ada".to_owned(),
        last_name: "Viewer".to_owned(),
    }
}

fn first_title(page: &Value) -> Option<Value> {
    match page {
        Value::String(text) if text.starts_with("movie:") || text.starts_with("tv:") => {
            Some(page.clone())
        }
        Value::Object(fields) => fields.values().find_map(first_title),
        Value::Array(items) => items.iter().find_map(first_title),
        _ => None,
    }
}

#[tokio::test]
async fn a_visitor_opens_the_app_sees_home_and_a_title_starts_playing() {
    let server_binary = built("server");
    let finder_binary = built("finder-open-films");
    let dir = std::env::temp_dir().join(format!("wired_{}_proto", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);

    // Every sample title gets an open film, so whichever title home leads with can play.
    let film = "https://films.example/open-film.m3u8";
    let list: Vec<Value> = (1..1000)
        .flat_map(|id| {
            ["movie", "tv"].map(|kind| json!({
            "title": format!("{kind}:{id}"), "url": film, "kind": "hls", "licence": "CC0-1.0",
        }))
        })
        .collect();
    let films = dir.join("films.json");
    std::fs::write(&films, Value::from(list).to_string()).expect("the film list");

    let database = migrated(&dir, &server_binary).await;

    let finder_port = free_port();
    let server_port = free_port();
    let _finder = start(
        &finder_binary,
        &[
            ("FINDER_BIND", format!("127.0.0.1:{finder_port}")),
            ("FINDER_SERVICE_TOKEN", String::from(TOKEN)),
            ("FINDER_FILMS", films.to_string_lossy().into_owned()),
        ],
    );
    let base = format!("http://127.0.0.1:{server_port}");
    let _server = start(
        &server_binary,
        &[
            ("SERVER_LISTEN", format!("127.0.0.1:{server_port}")),
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("ACCOUNTS_REQUIRED", String::from("false")),
            ("VISITOR_TIER", String::from("15")),
            ("FINDER_URLS", format!("http://127.0.0.1:{finder_port}")),
            ("FINDER_TOKEN", String::from(TOKEN)),
            ("BRAND_NAME", String::from("Wired")),
        ],
    );
    wait_for(&format!("http://127.0.0.1:{finder_port}/v1/health")).await;
    wait_for(&format!("{base}/v1/ready")).await;

    let mut host = Host::open(&base, "web", "desktop", "00112233445566778899aabbccddeeff");

    // The app opens, then the device asks for the address it was launched at.
    host.step(Vec::new()).await;
    host.step(vec![json!({"type": "address", "address": "/browse"})])
        .await;
    assert!(
        host.sent.iter().any(|line| line.ends_with("/v1/hello")),
        "{:?}",
        host.sent
    );
    assert!(
        !host.pages.is_empty(),
        "no page came back. sent {:?} logs {:?} routes {:?} view {}",
        host.sent,
        host.logs,
        host.routes,
        host.view
    );
    let title = first_title(host.pages.last().expect("home")).expect("a title on home");

    // In visitor mode (`ACCOUNTS_REQUIRED=false`), the real ABI-2 core plays a film directly
    // without signing in and reaches Playing without being kicked to SignIn.
    host.step(vec![json!({"type": "action", "action": {
        "action": "play", "title": "movie:100",
    }})])
    .await;
    assert!(
        host.answers
            .iter()
            .any(|line| line.starts_with("200 /v1/play")),
        "visitor play failed: {:?}",
        host.answers
    );
    let visitor_open = host
        .player
        .iter()
        .find(|cmd| cmd["op"] == "open")
        .cloned()
        .unwrap_or_else(|| panic!("no visitor open command: {:?}", host.player));
    assert_eq!(visitor_open["url"], film);
    let visitor_gen = visitor_open["generation"].as_u64().expect("generation");
    host.step(vec![json!({
        "type": "driver",
        "generation": visitor_gen,
        "event": {"kind": "first_frame"},
    })])
    .await;
    assert_eq!(host.view["play"]["state"], "playing");
    host.step(vec![
        json!({"type": "action", "action": {"action": "stop"}}),
    ])
    .await;
    host.player.clear();

    // This server has no SITE_ADDRESS, so its 503 reaches the core as off.
    host.step(vec![json!({"type": "action", "action": {
        "action": "device_sign_in", "device_name": "Wired TV",
    }})])
    .await;
    assert_eq!(
        host.view["device_sign_in"],
        json!({"state": "off"}),
        "{:?}",
        host.answers
    );

    // The visitor joins, signs in through the core, and enters the profile the account came with.
    let password = "a-password-for-this-run";
    let email = "viewer@example.test";
    host.request(
        "join-1",
        HttpMethod::Post,
        "/v1/auth/signup",
        &join(email, password),
    )
    .await;
    assert!(
        host.answers
            .iter()
            .any(|line| line.starts_with("200 /v1/auth/signup")),
        "{:?}",
        host.answers
    );
    host.step(vec![json!({"type": "action", "action": {
        "action": "sign_in", "email": email, "password": password,
    }})])
    .await;
    assert!(
        host.answers
            .iter()
            .any(|line| line.starts_with("200 /v1/auth/password")),
        "{:?}",
        host.answers
    );
    host.step(vec![json!({"type": "action", "id": "list-1", "action": {
        "action": "request", "method": "GET", "path": "/v1/profiles",
    }})])
    .await;
    let profiles = host.last_body("/v1/profiles");
    let profile = profiles["profiles"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("no profile in {profiles}"))
        .to_owned();
    host.step(vec![json!({"type": "action", "action": {
        "action": "enter_profile", "profile": profile,
    }})])
    .await;

    // The viewer presses play, and the finder's film reaches the player.
    host.step(vec![
        json!({"type": "action", "action": {"action": "play", "title": title}}),
    ])
    .await;
    assert!(
        host.sent.iter().any(|line| line.contains("/v1/play")),
        "play was not asked for. sent {:?} logs {:?} view {}",
        host.sent,
        host.logs,
        host.view
    );
    let opened = host.player.iter().find(|command| command["op"] == "open");
    let opened = opened.unwrap_or_else(|| {
        panic!(
            "nothing reached the player. answers {:?} player {:?} logs {:?} view {}",
            host.answers, host.player, host.logs, host.view
        )
    });
    assert!(opened.to_string().contains(film), "{opened}");

    // One film in progress is enough for Continue Watching, and it comes back on the next read.
    host.step(vec![
        json!({"type": "action", "action": {"action": "command", "command": {
            "command": "position", "title": title, "position_s": 61, "duration_s": 634,
        }}}),
    ])
    .await;
    host.step(vec![json!({"type": "address", "address": "/browse"})])
        .await;
    let sections = host.pages.last().expect("home again")["sections"].clone();
    let sections = sections.as_array().expect("sections");
    let resumed = sections
        .iter()
        .find(|section| section["kind"] == "continue")
        .unwrap_or_else(|| panic!("no continue row in {sections:?}"));
    assert_eq!(resumed["tiles"][0]["title"], title, "{resumed}");
    host.spoke_only_its_wire();

    drop(_server);
    drop(_finder);
    drop(database);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The phone is a second core behind the same boundary, and it approves the way any screen does:
/// a prepared request sent with its session's token.
async fn decide(phone: &mut Host, decision: &str, user_code: &Value) {
    let path = format!("/v1/auth/device/{decision}");
    let body = DeviceDecision {
        user_code: user_code.as_str().expect("a code").to_owned(),
    };
    phone
        .request(decision, HttpMethod::Post, &path, &body)
        .await;
    let wanted = format!("200 {path} ");
    assert!(
        phone.answers.iter().any(|line| line.starts_with(&wanted)),
        "{:?}",
        phone.answers
    );
}

#[tokio::test]
async fn a_tv_shows_a_code_a_phone_denies_then_approves_and_the_core_reaches_the_picker() {
    let server_binary = built("server");
    let dir = std::env::temp_dir().join(format!("wired_tv_{}_proto", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let database = migrated(&dir, &server_binary).await;
    let server_port = free_port();
    let base = format!("http://127.0.0.1:{server_port}");
    let site = "http://192.0.2.1:8080";
    let _server = start(
        &server_binary,
        &[
            ("SERVER_LISTEN", format!("127.0.0.1:{server_port}")),
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("SITE_ADDRESS", String::from(site)),
            ("BRAND_NAME", String::from("Wired")),
        ],
    );
    wait_for(&format!("{base}/v1/ready")).await;

    let mut phone = Host::open(&base, "web", "phone", "00112233445566778899aabbccddeeff");
    phone.step(Vec::new()).await;
    let (email, password) = ("viewer@example.test", "a-password-for-this-run");
    phone
        .request(
            "join-1",
            HttpMethod::Post,
            "/v1/auth/signup",
            &join(email, password),
        )
        .await;
    phone
        .step(vec![json!({"type": "action", "action": {
            "action": "sign_in", "email": email, "password": password,
        }})])
        .await;
    assert_eq!(phone.view["session"]["state"], "signed_in");

    let mut tv = Host::open(&base, "tv", "tv", "ffeeddccbbaa99887766554433221100");
    let press = json!({"type": "action", "action": {
        "action": "device_sign_in", "device_name": "Wired TV",
    }});
    tv.step(Vec::new()).await;
    tv.step(vec![
        json!({"type": "address", "address": "/login"}),
        press.clone(),
    ])
    .await;
    assert_eq!(tv.view["route"]["target"], "sign_in");
    let shown = tv.view["device_sign_in"].clone();
    let user_code = shown["user_code"].as_str().expect("a user code");
    assert_eq!(user_code.len(), 8, "{shown}");
    assert_eq!(
        shown,
        json!({
            "state": "waiting",
            "user_code": user_code,
            "verification_uri": format!("{site}/activate"),
            "verification_uri_complete": format!("{site}/activate?code={user_code}"),
            "expires_in": 900,
        })
    );
    let answer = tv.last_body("/v1/auth/device/code");
    let device_code = answer["device_code"].as_str().expect("a device code");

    // Nobody has answered, so the server says to wait.
    tv.wake_until(|tv| {
        tv.answers
            .iter()
            .any(|line| line.contains("authorization_pending"))
    })
    .await;
    assert_eq!(tv.view["device_sign_in"], shown);

    // The phone says no, and the next poll reads it.
    decide(&mut phone, "deny", &shown["user_code"]).await;
    tv.wake_until(|tv| tv.view["device_sign_in"]["state"] == "denied")
        .await;
    assert_eq!(tv.view["device_sign_in"], json!({"state": "denied"}));

    // A press brings a new code, and this time the phone says yes.
    tv.step(vec![press]).await;
    let shown = tv.view["device_sign_in"].clone();
    assert_eq!(shown["state"], "waiting");
    decide(&mut phone, "approve", &shown["user_code"]).await;
    tv.wake_until(|tv| tv.view["session"]["state"] == "signed_in")
        .await;
    assert_eq!(tv.view["session"]["email"], email);
    assert_eq!(tv.view["device_sign_in"], json!({"state": "idle"}));
    assert_eq!(tv.view["route"]["target"], "profiles", "{:?}", tv.routes);
    let profiles = tv.view["profiles"]["profiles"]
        .as_array()
        .expect("profiles");
    assert!(!profiles.is_empty(), "{}", tv.view);
    assert!(tv.secrets.contains_key(Wire::Proto.session_secret()));
    assert!(!tv.view.to_string().contains(device_code));
    tv.spoke_only_its_wire();
    phone.spoke_only_its_wire();

    drop(_server);
    drop(database);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_layered_core_keeps_home_for_its_ttl() {
    let wire = Wire::Proto;
    let server_binary = built("server");
    let dir = std::env::temp_dir().join(format!("wired_kept_{}_proto", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let database = migrated(&dir, &server_binary).await;
    let server_port = free_port();
    let base = format!("http://127.0.0.1:{server_port}");
    let _server = start(
        &server_binary,
        &[
            ("SERVER_LISTEN", format!("127.0.0.1:{server_port}")),
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("ACCOUNTS_REQUIRED", String::from("false")),
            ("VISITOR_TIER", String::from("15")),
            ("BRAND_NAME", String::from("Wired")),
        ],
    );
    wait_for(&format!("{base}/v1/ready")).await;

    let mut host = Host::layered(&base, "00112233445566778899aabbccddeeff", 4_000_000);
    // With `ACCOUNTS_REQUIRED=false` (`96fbcb2a`), startup routes `/` directly to Home and fetches
    // `/v1/screens/home` once over HTTP, caching it for its TTL.
    host.step(Vec::new()).await;
    let home_gets_initial = host
        .sent
        .iter()
        .filter(|s| s.as_str() == "GET /v1/screens/home")
        .count();
    assert_eq!(home_gets_initial, 1, "sent: {:?}", host.sent);

    // A second navigation to `/browse` within the TTL must hit the offline store directly (zero
    // additional `/v1/screens/home` HTTP requests) and still deliver a valid cached `Screen`.
    host.step(vec![json!({"type": "address", "address": "/browse"})])
        .await;
    let home_gets_after = host
        .sent
        .iter()
        .filter(|s| s.as_str() == "GET /v1/screens/home")
        .count();
    assert_eq!(
        home_gets_after, 1,
        "expected cache hit, sent: {:?}",
        host.sent
    );
    assert!(
        !host.cached_pages.is_empty(),
        "expected cached home screen delivery on second /browse"
    );
    let home = host.pages.last().cloned().expect("home came back");
    let ttl_s = home["ttl_s"].as_u64().expect("a page carries its ttl");
    assert!(ttl_s > 0, "{home}");

    // The index says how long each kept page stays good. It is kept on the handle's wire, under
    // the wire's own name (D1b).
    let index = host
        .store
        .get(wire.index_key())
        .expect("the layer wrote its index");
    let index: KeptIndex = wire
        .read(index.as_bytes())
        .expect("the index reads on its wire");
    let screens: Vec<&KeptEntry> = index
        .entries
        .iter()
        .filter(|(key, _)| key.contains("/v1/screens/"))
        .map(|(_, entry)| entry)
        .collect();
    assert!(!screens.is_empty(), "no screen was kept: {index:?}");
    for entry in &screens {
        assert_eq!(entry.ttl_ms, ttl_s * 1_000, "{entry:?}");
        assert!(entry.store_key.starts_with(wire.body_prefix()), "{entry:?}");
        let body = host.store.get(&entry.store_key).expect("the kept body");
        // Kept as it came: the bytes are a protobuf Screen.
        Screen::decode_proto(body.as_bytes()).expect("a protobuf screen");
    }
    host.spoke_only_its_wire();

    drop(_server);
    drop(database);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Opens the address a Play button on a series opens, and gives back what the server answered.
async fn press_play(host: &mut Host, address: &str) -> Value {
    host.step(vec![json!({"type": "address", "address": "/browse"})])
        .await;
    host.sent.clear();
    host.player.clear();
    host.step(vec![json!({"type": "address", "address": address})])
        .await;
    // The report of the play before this one may go first. Nothing is read to find the episode.
    let before_play = host.sent.iter().take_while(|line| *line != "POST /v1/play");
    let read: Vec<&String> = before_play.filter(|line| line.starts_with("GET")).collect();
    assert!(read.is_empty(), "asked first: {read:?}");
    host.last_body("/v1/play")
}

/// Watches what is open up to this second of 3000 and leaves, as a viewer does.
async fn watch_to(host: &mut Host, second: u64) {
    let open = host.player.iter().rev().find(|cmd| cmd["op"] == "open");
    let generation = open.expect("something is open")["generation"].clone();
    let event =
        |event: Value| json!({"type": "driver", "generation": generation.clone(), "event": event});
    host.step(vec![
        event(json!({"kind": "first_frame"})),
        event(json!({"kind": "position", "time_ms": second * 1_000, "duration_ms": 3_000_000})),
        json!({"type": "action", "action": {"action": "stop"}}),
    ])
    .await;
    let saved = host.last_body("/v1/commands");
    let outcomes: Vec<&Value> = saved["answers"]
        .as_array()
        .expect("answers")
        .iter()
        .collect();
    assert!(
        outcomes.iter().all(|answer| answer["outcome"] == "applied"),
        "{saved}"
    );
}

/// Play on a series with no episode in the address, the whole way: one request, the right
/// episode, and the place saved under it for the next press.
#[tokio::test]
async fn play_on_a_series_starts_the_right_episode_in_one_request() {
    let server_binary = built("server");
    let finder_binary = built("finder-open-films");
    let dir = std::env::temp_dir().join(format!("wired_series_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // The series with two episodes and a special, made one that a Kids profile may see.
    let manifest = server_catalog::sample::write_sample_changed(
        &dir,
        "UPDATE catalog SET genres = 'Kids' WHERE title_id = 9002 AND media_type = 'tv'",
    );
    let keys = server_catalog::sample::write_sample_key(&dir);
    let list: Vec<Value> = ["tv:9002", "tv:102"]
        .map(|title| {
            json!({"title": title, "url": "https://films.example/open-film.m3u8", "kind": "hls",
                "licence": "CC0-1.0", "every_episode": true, "verified": true})
        })
        .to_vec();
    let films = dir.join("films.json");
    std::fs::write(&films, Value::from(list).to_string()).expect("the film list");
    let database = migrated(&dir, &server_binary).await;
    let (finder_port, server_port) = (free_port(), free_port());
    let finder = start(
        &finder_binary,
        &[
            ("FINDER_BIND", format!("127.0.0.1:{finder_port}")),
            ("FINDER_SERVICE_TOKEN", String::from(TOKEN)),
            ("FINDER_FILMS", films.to_string_lossy().into_owned()),
        ],
    );
    let base = format!("http://127.0.0.1:{server_port}");
    let server = start(
        &server_binary,
        &[
            ("SERVER_LISTEN", format!("127.0.0.1:{server_port}")),
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("ACCOUNTS_REQUIRED", String::from("false")),
            ("VISITOR_TIER", String::from("15")),
            ("FINDER_URLS", format!("http://127.0.0.1:{finder_port}")),
            ("FINDER_TOKEN", String::from(TOKEN)),
            ("BRAND_NAME", String::from("Wired")),
        ],
    );
    wait_for(&format!("http://127.0.0.1:{finder_port}/v1/health")).await;
    wait_for(&format!("{base}/v1/ready")).await;

    let series = "/watch/tv/9002";
    let episode = |number: u32| json!({"season": 1, "episode": number});
    let mut host = Host::open(&base, "web", "desktop", "00112233445566778899aabbccddeeff");
    host.step(Vec::new()).await;

    // A visitor has no place in anything.
    let answer = press_play(&mut host, series).await;
    assert_eq!(answer["episode"], episode(1), "{answer}");
    assert_eq!(host.view["play"]["episode"], episode(1));
    let subtitles = "GET /v1/subtitles?title=tv:9002&episode=1:1".to_owned();
    assert!(host.sent.contains(&subtitles), "{:?}", host.sent);

    let (email, password) = ("viewer@example.test", "a-password-for-this-run");
    let new = join(email, password);
    host.request("join-1", HttpMethod::Post, "/v1/auth/signup", &new)
        .await;
    host.step(vec![json!({"type": "action", "action": {
        "action": "sign_in", "email": email, "password": password,
    }})])
    .await;
    host.step(vec![json!({"type": "action", "id": "list-1", "action": {
        "action": "request", "method": "GET", "path": "/v1/profiles",
    }})])
    .await;
    let profiles = host.last_body("/v1/profiles");
    let enter = |kids: bool| {
        let all = profiles["profiles"].as_array().expect("profiles");
        let found = all.iter().find(|one| one["kids"] == kids);
        let id = found.expect("the account came with both")["id"].clone();
        json!({"type": "action", "action": {"action": "enter_profile", "profile": id}})
    };
    host.step(vec![enter(false)]).await;

    // The second watched up to last time, then what the next press plays and where it starts.
    let steps = [
        (None, 1, 0, "never started"),
        (Some(600), 1, 600_000, "in progress"),
        (Some(2_990), 2, 0, "the first is finished"),
        (Some(2_990), 1, 0, "all of it is finished"),
    ];
    for (watched, number, start_at_ms, why) in steps {
        if let Some(second) = watched {
            watch_to(&mut host, second).await;
        }
        let answer = press_play(&mut host, series).await;
        assert_eq!(answer["episode"], episode(number), "{why}: {answer}");
        assert_eq!(host.view["play"]["episode"], episode(number), "{why}");
        let open = host.player.last().expect("the player was opened");
        assert_eq!(open["start_at_ms"], start_at_ms, "{why}: {open}");
        let next = answer.get("next_episode").cloned();
        assert_eq!(next, (number == 1).then(|| episode(2)), "{why}");
    }
    watch_to(&mut host, 700).await;

    // A Kids profile has its own place, and a series it may not see stays shut.
    host.step(vec![enter(true)]).await;
    let answer = press_play(&mut host, series).await;
    assert_eq!(answer["episode"], episode(1), "{answer}");
    assert_eq!(answer["start_at_ms"], 0, "not where the other profile is");
    watch_to(&mut host, 300).await;
    let refused = press_play(&mut host, "/watch/tv/102").await;
    assert_eq!(refused["code"], "refused", "{refused}");
    assert_eq!(host.view["play"]["state"], "failed");
    assert!(
        host.player.iter().all(|command| command["op"] != "open"),
        "{:?}",
        host.player
    );
    host.spoke_only_its_wire();

    drop(server);
    drop(finder);
    drop(database);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The server switches the profile and the answer is lost on the way. What was done before stays
/// with the profile it was done in, and the device finds out which one it is in.
#[tokio::test]
async fn a_switch_whose_answer_is_lost_moves_nobodys_list() {
    let server_binary = built("server");
    let dir = std::env::temp_dir().join(format!("wired_lost_{}_proto", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = server_catalog::sample::write_sample(&dir);
    let keys = server_catalog::sample::write_sample_key(&dir);
    let database = migrated(&dir, &server_binary).await;
    let port = free_port();
    let base = format!("http://127.0.0.1:{port}");
    let _server = start(
        &server_binary,
        &[
            ("SERVER_LISTEN", format!("127.0.0.1:{port}")),
            ("DATABASE_URL", database.url.clone()),
            ("DATA_MANIFEST", manifest.to_string_lossy().into_owned()),
            ("DATA_PUBLIC_KEYS", keys.to_string_lossy().into_owned()),
            ("BRAND_NAME", String::from("Wired")),
        ],
    );
    wait_for(&format!("{base}/v1/ready")).await;
    let mut host = Host::layered(&base, "00112233445566778899aabbccddeeff", 4_000_000);
    host.step(Vec::new()).await;
    let (email, password) = ("lost@example.test", "a-password-for-this-run");
    let join = join(email, password);
    host.request("join", HttpMethod::Post, "/v1/auth/signup", &join)
        .await;
    host.step(vec![json!({"type": "action", "action": {
        "action": "sign_in", "email": email, "password": password,
    }})])
    .await;
    let id = |host: &Host, kids: bool| {
        let all = host.view["profiles"]["profiles"]
            .as_array()
            .expect("profiles");
        let found = all.iter().find(|row| row["kids"] == kids);
        found.expect("a profile")["id"].clone()
    };
    let (main, kids) = (id(&host, false), id(&host, true));
    let enter = |profile: &Value| json!({"type": "action", "action": {"action": "enter_profile", "profile": profile}});
    host.step(vec![enter(&main)]).await;
    assert_eq!(host.view["session"]["profile"], main);

    // Pressed while the switch is on its way, so it belongs to the profile that is left.
    host.lose = Some("/enter");
    let press = json!({"type": "action", "action": {"action": "command", "command": {
        "command": "list", "title": "movie:106", "in_list": true,
    }}});
    host.step(vec![enter(&kids), press]).await;
    let pool = sqlx::PgPool::connect(&database.url).await.expect("a pool");
    let lists = async || {
        let sql = "select profile_id::text from title_state where in_list";
        let rows: Vec<String> = sqlx::query_scalar(sql)
            .fetch_all(&pool)
            .await
            .expect("lists");
        rows
    };
    // Past the wait a change makes before it is sent.
    tokio::time::sleep(Duration::from_secs(5)).await;
    host.step(Vec::new()).await;
    assert_eq!(
        lists().await,
        [""; 0],
        "in the list of the profile entered after it"
    );
    assert_eq!(host.view["session"]["profile"], kids, "where it is now");

    host.step(vec![enter(&main)]).await;
    host.step(Vec::new()).await;
    assert_eq!(lists().await, [main.as_str().expect("an id")]);
}
