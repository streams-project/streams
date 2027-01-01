//! An answer kept from before is sent again only while everything it was made from still holds.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use std::cell::Cell;
use std::sync::Arc;

use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::IntoResponse as _;
use common::{Harness, call, get, harness, member};
use contract::client::DeviceClass;
use contract::screen::ScreenName;
use serde_json::{Value, json};
use server_api::caller::Watching;
use server_api::error::ApiError;
use server_api::reuse::{self, Asked, Reuse};
use server_api::{AppState, Config, Shared};
use server_library::{KeptLibrary, Library, LibraryStore, MemoryLibrary};

async fn send(state: &Shared, method: Method, path: &str, token: &str, body: Value) {
    let sent = call(method, path).token(token).json(body).on(state).await;
    assert_eq!(sent.status, StatusCode::OK, "{path}: {}", sent.body);
}

/// The ids of an account's profiles, the grown up one first.
async fn profiles(state: &Shared, token: &str) -> [String; 2] {
    let list = get("/v1/profiles").token(token).on(state).await;
    [false, true].map(|kids| {
        let all = list.body["profiles"].as_array().unwrap();
        let one = all.iter().find(|one| one["kids"] == kids).unwrap();
        one["id"].as_str().unwrap().to_owned()
    })
}

async fn enter(state: &Shared, token: &str, id: &str) {
    let path = format!("/v1/profiles/{id}/enter");
    send(state, Method::POST, &path, token, json!({})).await;
}

async fn watching(server: &Harness, token: &str) -> Watching {
    let member = server.door.member(token).await.expect("a member");
    let scope = server.door.scope(&member).await.expect("a profile");
    Watching { member, scope }
}

/// Asks one question as whoever holds this token, and says whether the answer had to be made.
async fn makes(server: &Harness, token: &str) -> bool {
    makes_for(server, &watching(server, token).await).await
}

async fn makes_for(server: &Harness, who: &Watching) -> bool {
    let made = Cell::new(false);
    let answer = reuse::answer(
        &server.state,
        &HeaderMap::new(),
        Some(who),
        &server.state.data.as_ref().unwrap().load(),
        Asked::Screen(ScreenName::Home, None, DeviceClass::Unknown, false),
        async |_| {
            made.set(true);
            Ok("an answer".into_response())
        },
    )
    .await;
    assert_eq!(answer.expect("an answer").status(), StatusCode::OK);
    made.get()
}

#[tokio::test]
async fn an_answer_is_made_again_when_anything_it_was_made_from_moves() {
    let dir = common::folder("reuse_live");
    let live = dir.join("live.json");
    let live_text = live.to_string_lossy().into_owned();
    let server = harness(&[("LIVE_SETTINGS", live_text.as_str())]);
    let (_, token) = member(&server.door).await;
    let (_, other) = member(&server.door).await;
    let [grown_up, kids] = profiles(&server.state, &token).await;
    let [stranger, _] = profiles(&server.state, &other).await;
    enter(&server.state, &token, &grown_up).await;
    enter(&server.state, &other, &stranger).await;

    assert!(makes(&server, &token).await);
    assert!(!makes(&server, &token).await, "nothing moved");
    assert!(makes(&server, &other).await, "never another person's");
    assert!(!makes(&server, &token).await, "a reader moves nothing");

    let saved = json!({ "ops": [{ "op_id": "a", "command": "list", "title": "movie:100",
        "in_list": true }] });
    send(&server.state, Method::POST, "/v1/commands", &token, saved).await;
    assert!(makes(&server, &token).await, "the list");
    assert!(!makes(&server, &token).await);

    let reached = json!({ "ops": [{ "op_id": "b", "command": "position", "title": "movie:101",
        "position_s": 900, "duration_s": 6000 }] });
    send(&server.state, Method::POST, "/v1/commands", &token, reached).await;
    assert!(makes(&server, &token).await, "a position");

    let words = json!({ "ops": [{ "op_id": "c", "command": "setting", "key": "ui_language",
        "value": "fr" }] });
    send(&server.state, Method::POST, "/v1/commands", &token, words).await;
    assert!(makes(&server, &token).await, "the language");

    let path = format!("/v1/profiles/{grown_up}/limits");
    let limits = json!({ "age_rating": "12", "blocked_titles": [] });
    send(&server.state, Method::PUT, &path, &token, limits).await;
    assert!(makes(&server, &token).await, "the age limit");
    let limits = json!({ "age_rating": "12", "blocked_titles": ["A Name"] });
    send(&server.state, Method::PUT, &path, &token, limits).await;
    assert!(makes(&server, &token).await, "a blocked name");

    for personal in [true, false] {
        let consent = json!({ "personal": personal });
        send(&server.state, Method::PUT, "/v1/consent", &token, consent).await;
        assert!(makes(&server, &token).await, "consent {personal}");
        assert!(!makes(&server, &token).await);
    }

    enter(&server.state, &token, &kids).await;
    assert!(makes(&server, &token).await, "another profile");
    enter(&server.state, &token, &grown_up).await;

    std::fs::write(&live, r#"{"blocked_rows":["drama evenings"]}"#).unwrap();
    get("/v1/nav").token(&token).on(&server.state).await;
    assert!(makes(&server, &token).await, "what the operator says");
    assert!(!makes(&server, &token).await);

    let who = watching(&server, &token).await;
    server.clock.advance_ms(6 * 3_600_000);
    assert!(makes_for(&server, &who).await, "the time of day");
}

#[tokio::test]
async fn a_failure_is_not_kept_and_a_copy_the_client_holds_is_not_sent_again() {
    let server = harness(&[]);
    let (_, token) = member(&server.door).await;
    let [grown_up, _] = profiles(&server.state, &token).await;
    enter(&server.state, &token, &grown_up).await;
    let who = watching(&server, &token).await;
    let set = server.state.data.as_ref().unwrap().load();
    for _ in 0..2 {
        let asked = Asked::Unread;
        let none = HeaderMap::new();
        let refused = async |_: &HeaderMap| Err(ApiError::not_found());
        let answer = reuse::answer(&server.state, &none, Some(&who), &set, asked, refused).await;
        assert!(answer.is_err());
    }
    assert_eq!(
        get("/v1/notifications/count")
            .token(&token)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );

    let home = |held: Option<String>| {
        let ask = get("/v1/screens/home").token(&token);
        match held {
            Some(tag) => ask.header("if-none-match", &tag),
            None => ask,
        }
    };
    let first = home(None).on(&server.state).await;
    let tag = first.headers["etag"].to_str().unwrap().to_owned();
    for _ in 0..2 {
        let held = home(Some(tag.clone())).on(&server.state).await;
        assert_eq!(held.status, StatusCode::NOT_MODIFIED);
        assert!(held.bytes.is_empty());
    }
    let pressed = home(None)
        .header("accept-encoding", "br, gzip")
        .on(&server.state)
        .await;
    assert_eq!(pressed.headers["content-encoding"], "gzip");
    assert!(pressed.bytes.len() < first.bytes.len());
    let again = home(None).on(&server.state).await;
    assert_eq!(again.body, first.body);
    assert!(!again.headers.contains_key("content-encoding"));
}

/// Two people get one page of a title until one of them does something with it, and a name one of
/// them blocks is gone for that one alone.
#[tokio::test]
async fn people_who_did_the_same_share_a_title_page_and_nothing_else() {
    const PAGE: &str = "/v1/titles/movie/100";
    let server = harness(&[]);
    let mut people = Vec::new();
    for _ in 0..2 {
        let (_, token) = member(&server.door).await;
        let [grown_up, _] = profiles(&server.state, &token).await;
        enter(&server.state, &token, &grown_up).await;
        people.push((token, grown_up));
    }
    let [(one, id), (two, _)] = &people[..] else {
        unreachable!("two people");
    };
    let page = async |token: &String| get(PAGE).token(token).on(&server.state).await;
    let plain = page(one).await;
    assert_eq!(page(two).await.body, plain.body);

    let ops = json!({ "ops": [
        { "op_id": "a", "command": "list", "title": "movie:100", "in_list": true },
        { "op_id": "b", "command": "rate", "title": "movie:100", "rating": "love" },
        { "op_id": "c", "command": "position", "title": "movie:100",
            "position_s": 777, "duration_s": 6000 },
    ] });
    send(&server.state, Method::POST, "/v1/commands", one, ops).await;
    let mine = page(one).await.body;
    assert_eq!(mine["rating"], "love");
    assert_eq!(mine["resume"]["position_s"], 777);
    assert_eq!(page(two).await.body, plain.body);

    let path = format!("/v1/profiles/{id}/limits");
    let limits = json!({ "age_rating": "18", "blocked_titles": [plain.body["name"]] });
    send(&server.state, Method::PUT, &path, one, limits).await;
    assert_eq!(page(one).await.status, StatusCode::FORBIDDEN);
    assert_eq!(page(two).await.body, plain.body);
    let found = |body: &Value| body.to_string().contains("movie:100\"");
    let word = plain.body["name"].as_str().unwrap();
    let word = word.split(' ').next().unwrap();
    let search = async |token: &String| {
        let path = format!("/v1/search?q={word}");
        get(&path).token(token).on(&server.state).await.body
    };
    assert!(found(&search(two).await));
    assert!(!found(&search(one).await));
    assert!(found(&search(two).await));
}

/// Cursors carry the mark of the server that wrote them, so two servers never agree on them.
fn without_cursors(value: Value) -> Value {
    match value {
        Value::Object(map) => map
            .into_iter()
            .filter(|(name, _)| name != "cursor")
            .map(|(name, value)| (name, without_cursors(value)))
            .collect(),
        Value::Array(all) => all.into_iter().map(without_cursors).collect(),
        other => other,
    }
}

/// Two servers over one library and one set. The first keeps answers and the second keeps none.
/// Whatever is written, both say the same.
#[tokio::test]
async fn a_server_that_keeps_answers_says_what_one_that_keeps_none_says() {
    const PATHS: [&str; 19] = [
        "/v1/nav",
        "/v1/screens/home",
        "/v1/screens/films",
        "/v1/screens/series",
        "/v1/screens/new",
        "/v1/screens/my-list",
        "/v1/screens/mine",
        "/v1/titles/movie/100",
        "/v1/titles/movie/101",
        "/v1/titles/tv/100",
        "/v1/titles/tv/100/seasons/1",
        "/v1/search?q=a",
        "/v1/search?q=the",
        "/v1/search/suggest",
        "/v1/search/suggest?q=",
        "/v1/search/suggest?q=th",
        "/v1/notifications",
        "/v1/notifications/count",
        "/v1/changes",
    ];
    let base = harness(&[]);
    let rows: Arc<dyn LibraryStore> = Arc::new(Arc::new(MemoryLibrary::default()));
    let server = |library: Arc<dyn LibraryStore>, keeps: bool| {
        let settings = [("BUILD_ID", "test-build"), ("DEV_JSON", "true")];
        let mut state = AppState::new(
            Config::from_pairs(&settings),
            Some(base.door.clone()),
            base.state.data.clone(),
            Some(Library::new(library, base.clock.clone())),
        );
        state.clock = base.clock.clone();
        if !keeps {
            state.reuse = Reuse::nothing();
        }
        Arc::new(state)
    };
    let keeps = server(Arc::new(KeptLibrary::new(rows.clone(), 1 << 20)), true);
    let fresh = server(rows, false);
    let (_, token) = member(&base.door).await;
    let [grown_up, kids] = profiles(&keeps, &token).await;
    enter(&keeps, &token, &grown_up).await;

    let page = get("/v1/titles/movie/100").token(&token).on(&fresh).await;
    let name = page.body["name"].as_str().expect("a name").to_owned();

    let mut dice = 7_u64;
    let mut roll = |sides: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (dice >> 33) % sides
    };
    for round in 0..60 {
        // The door counts what one address asks in a minute, and asks for the password again when
        // limits are changed five minutes after it was given.
        base.clock.advance_ms(4_000);
        let title = format!("movie:{}", 100 + roll(6));
        let op = format!("op-{round}");
        let command = match roll(9) {
            0 => json!({ "command": "list", "title": title, "in_list": roll(3) > 0 }),
            1 => json!({ "command": "rate", "title": title, "rating": "love" }),
            2 | 3 => json!({ "command": "position", "title": title,
                "position_s": 100 + roll(5900), "duration_s": 6000 }),
            4 => json!({ "command": "hide", "title": title }),
            5 => json!({ "command": "remind", "title": title, "on": roll(2) == 0 }),
            6 => json!({ "command": "setting", "key": "ui_language",
                "value": if roll(2) == 0 { "fr" } else { "en" } }),
            7 => {
                let id = if roll(3) == 0 { &kids } else { &grown_up };
                enter(&keeps, &token, id).await;
                Value::Null
            }
            _ => {
                // A device in the children's profile may not change these.
                enter(&keeps, &token, &grown_up).await;
                let limits = json!({ "age_rating": if roll(2) == 0 { "12" } else { "18" },
                    "blocked_titles": if roll(2) == 0 { vec![&name] } else { Vec::new() } });
                let path = format!("/v1/profiles/{grown_up}/limits");
                send(&keeps, Method::PUT, &path, &token, limits).await;
                Value::Null
            }
        };
        if let Value::Object(mut one) = command {
            one.insert(String::from("op_id"), json!(op));
            let batch = json!({ "ops": [one] });
            let sent = call(Method::POST, "/v1/commands").token(&token).json(batch);
            assert_eq!(sent.on(&keeps).await.status, StatusCode::OK);
        }
        for path in PATHS {
            for _ in 0..2 {
                let kept = get(path).token(&token).on(&keeps).await;
                let made = get(path).token(&token).on(&fresh).await;
                assert_eq!(kept.status, made.status, "{path} in round {round}");
                assert_eq!(
                    without_cursors(kept.body),
                    without_cursors(made.body),
                    "{path} in round {round}"
                );
            }
        }
    }
}
