//! A request may say which profile it is meant for. The server compares, and never picks by it.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use axum::http::{Method, StatusCode};
use common::{Answer, Harness, call, get, harness, member};
use contract::api::PROFILE_HEADER;
use serde_json::json;
use server_catalog::sample::special;
use server_domain::{AccountStore as _, ProfileId};

const SETTINGS: &str = "/v1/profiles/me/settings";

async fn enter(server: &Harness, token: &str, profile: &str) {
    let entered = call(Method::POST, &format!("/v1/profiles/{profile}/enter"))
        .token(token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
}

/// The server, a token, and the grown up and the Kids profile of its account.
async fn signed_in() -> (Harness, String, String, String) {
    let server = harness(&[]);
    let (_, token) = member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let id = |kids: bool| {
        let all = list.body["profiles"].as_array().unwrap();
        let found = all.iter().find(|row| row["kids"] == kids).unwrap();
        found["id"].as_str().unwrap().to_owned()
    };
    let (main, kids) = (id(false), id(true));
    (server, token, main, kids)
}

fn is_another_profile(answer: &Answer) {
    assert_eq!(answer.status, StatusCode::CONFLICT, "{}", answer.body);
    assert_eq!(answer.code(), "conflict");
}

#[tokio::test]
async fn a_request_for_another_profile_reads_and_changes_nothing() {
    let (server, token, main, kids) = signed_in().await;
    enter(&server, &token, &kids).await;
    let read = |meant: &str| get(SETTINGS).token(&token).header(PROFILE_HEADER, meant);
    is_another_profile(&read(&main).on(&server.state).await);
    assert_eq!(read(&kids).on(&server.state).await.status, StatusCode::OK);
    let silent = get(SETTINGS).token(&token).on(&server.state).await;
    assert_eq!(silent.status, StatusCode::OK, "an app that says nothing");
    let odd = read("nobody").on(&server.state).await;
    assert_eq!(odd.status, StatusCode::BAD_REQUEST, "{}", odd.body);

    let ops = json!({ "ops": [{ "op_id": "a", "command": "list", "title": "movie:106",
        "in_list": true }] });
    let send = |meant: &str| {
        call(Method::POST, "/v1/commands")
            .token(&token)
            .header(PROFILE_HEADER, meant)
            .json(ops.clone())
    };
    is_another_profile(&send(&main).on(&server.state).await);
    let changes = async || {
        let read = get("/v1/changes").token(&token).on(&server.state).await;
        read.body["changes"].as_array().unwrap().len()
    };
    assert_eq!(changes().await, 0);
    // The same ops still count as new for the profile they were meant for.
    enter(&server, &token, &main).await;
    let done = send(&main).on(&server.state).await;
    assert_eq!(
        done.body["answers"][0]["outcome"], "applied",
        "{}",
        done.body
    );
    assert_eq!(changes().await, 1);
}

#[tokio::test]
async fn a_session_in_no_profile_says_so_whatever_was_meant() {
    let (server, token, main, _) = signed_in().await;
    let read = get(SETTINGS).token(&token).header(PROFILE_HEADER, &main);
    let answer = read.on(&server.state).await;
    assert_eq!(answer.code(), "profile_required", "{}", answer.body);
}

#[tokio::test]
async fn the_list_of_profiles_names_the_one_in_use() {
    let (server, token, _, kids) = signed_in().await;
    // About the account, so what the request was meant for does not matter.
    let list = async || {
        let list = get("/v1/profiles")
            .token(&token)
            .header(PROFILE_HEADER, "x");
        list.on(&server.state).await.body
    };
    assert!(list().await.get("active").is_none());
    enter(&server, &token, &kids).await;
    assert_eq!(list().await["active"], kids.as_str());
}

/// Another server wrote the switch, and this one has not heard of it yet.
async fn switched_elsewhere(server: &Harness, token: &str, profile: &str) {
    let session = server.door.member(token).await.unwrap().session_id();
    let profile = ProfileId::parse(profile).unwrap();
    let written = server.store.set_active_profile(session, profile, 1).await;
    written.unwrap();
}

#[tokio::test]
async fn a_switch_this_server_has_not_heard_of_is_found_out_by_what_was_meant() {
    let (server, token, main, kids) = signed_in().await;
    enter(&server, &token, &main).await;
    let grown_up = format!("/v1/titles/movie/{}", special::ADULT_FLAG);
    let read = |meant: &str| get(&grown_up).token(&token).header(PROFILE_HEADER, meant);
    assert_eq!(read(&main).on(&server.state).await.status, StatusCode::OK);
    switched_elsewhere(&server, &token, &kids).await;
    let shown = read(&kids).on(&server.state).await;
    assert_eq!(shown.status, StatusCode::FORBIDDEN, "{}", shown.body);
    assert_eq!(
        shown.code(),
        "refused",
        "as the Kids profile, not as another one"
    );
}

#[tokio::test]
async fn the_account_is_shut_as_soon_as_a_kids_profile_is_entered_anywhere() {
    let (server, token, main, kids) = signed_in().await;
    enter(&server, &token, &main).await;
    let devices = get("/v1/devices").token(&token).on(&server.state).await;
    assert_eq!(devices.status, StatusCode::OK);
    switched_elsewhere(&server, &token, &kids).await;
    let devices = get("/v1/devices").token(&token).on(&server.state).await;
    assert_eq!(devices.status, StatusCode::FORBIDDEN, "{}", devices.body);
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    assert_eq!(list.body["active"], kids.as_str());
}

/// The chooser opens over the profile in use, and its routes ask for no profile.
#[tokio::test]
async fn the_chooser_keeps_to_a_child_as_soon_as_a_kids_profile_is_entered_anywhere() {
    let server = harness(&[("IMAGE_BASE", "https://images.host.example/t/w780")]);
    let (_, token) = member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let id = |kids: bool| {
        let all = list.body["profiles"].as_array().unwrap();
        let found = all.iter().find(|row| row["kids"] == kids).unwrap();
        found["id"].as_str().unwrap().to_owned()
    };
    let (main, kids) = (id(false), id(true));
    let limited = call(Method::PUT, &format!("/v1/profiles/{kids}/limits"))
        .token(&token)
        .json(json!({ "age_rating": "U", "blocked_titles": [] }))
        .on(&server.state)
        .await;
    assert_eq!(limited.status, StatusCode::OK, "{}", limited.body);

    let (feature, limits) = (
        format!("/v1/profiles/{main}/feature"),
        format!("/v1/profiles/{main}/limits"),
    );
    let read = async |path: &str| get(path).token(&token).on(&server.state).await;
    let chooser = async || {
        let gate = read("/v1/profiles/gate").await.body["titles"].clone();
        let feature = read(&feature).await.body["title"].clone();
        (gate, feature, read(&limits).await.status)
    };
    // What a child sees, learnt on a server that knows where the session is.
    enter(&server, &token, &kids).await;
    let for_a_child = chooser().await;
    assert_eq!(for_a_child.2, StatusCode::FORBIDDEN);
    enter(&server, &token, &main).await;
    let before = chooser().await;
    assert_ne!(before.0, for_a_child.0);
    assert_ne!(before.1, for_a_child.1);
    assert_eq!(before.2, StatusCode::OK);

    switched_elsewhere(&server, &token, &kids).await;
    let after = chooser().await;
    assert_eq!(after.0, for_a_child.0, "the pictures of the chooser");
    assert_eq!(after.1, for_a_child.1, "the title beside a profile");
    assert_eq!(after.2, for_a_child.2, "the limits of the grown up");
    // And back: a grown up is not kept to a child's pictures either.
    switched_elsewhere(&server, &token, &main).await;
    assert_eq!(chooser().await, before);
}
