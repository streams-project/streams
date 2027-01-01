//! Wide cards that are worked out while the server runs. An answer kept from before a card was found
//! gives way to one that has it, and is used again as long as there is nothing new to show.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::{Method, StatusCode, Uri};
use axum::response::IntoResponse as _;
use common::{Answer, Harness, call, get, harness, member};
use contract::screen::{CARD_ART_COMPACT, CARD_ART_HEADER};
use serde_json::{Value, json};
use server_cards::{Book, Service};
use tokio::sync::watch;

const LIST: &str = r#"{"backdrops": [{"file_path": "/calm.jpg", "aspect_ratio": 1.778, "width": 1920}],
    "logos": [{"file_path": "/name.png", "iso_639_1": "en", "aspect_ratio": 3.3, "width": 900}]}"#;

/// A picture service that has pictures for one title in ten, and says nothing until it may.
async fn pictures() -> (String, watch::Sender<bool>) {
    let (may, told) = watch::channel(false);
    let answer = move |uri: Uri| {
        let mut told = told.clone();
        async move {
            told.wait_for(|may| *may).await.unwrap();
            match uri.path() {
                "/t/w300/calm.jpg" => {
                    include_bytes!("../../server-cards/tests/made/right.jpg").into_response()
                }
                "/t/w185/name.png" => {
                    include_bytes!("../../server-cards/tests/made/white.png").into_response()
                }
                path if path.ends_with("0/images") => LIST.into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer);
    tokio::spawn(async move { axum::serve(listener, app).await });
    (address, may)
}

async fn server() -> (Harness, watch::Sender<bool>) {
    let (address, may) = pictures().await;
    let mut server = harness(&[
        ("ACCOUNTS_REQUIRED", "false"),
        ("VISITOR_TIER", "15"),
        ("IMAGE_BASE", "https://images.host.example/t/p"),
    ]);
    let lists = format!("{address}/3");
    let files = format!("{address}/t/w780");
    let book = Book::open(Service::new(&lists, "word", &files).unwrap(), None);
    let state = Arc::get_mut(&mut server.state).expect("one owner");
    state.with_cards(book);
    (server, may)
}

async fn ask(server: &Harness, path: &str, token: Option<&str>, compact: bool) -> Answer {
    let mut ask = get(path).header("client-class", "web");
    if compact {
        ask = ask.header(CARD_ART_HEADER, CARD_ART_COMPACT);
    }
    if let Some(token) = token {
        ask = ask.token(token);
    }
    let answer = ask.on(&server.state).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    answer
}

fn cards(body: &Value) -> usize {
    match body {
        Value::Object(of) => {
            usize::from(of.contains_key("card")) + of.values().map(cards).sum::<usize>()
        }
        Value::Array(of) => of.iter().map(cards).sum(),
        _ => 0,
    }
}

/// Ask until the answer has cards. An answer that is merely kept lasts far longer than this waits.
async fn with_cards(server: &Harness, path: &str, token: Option<&str>) -> Answer {
    for _ in 0..200 {
        let answer = ask(server, path, token, true).await;
        if cards(&answer.body) > 0 {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{path} never had a card");
}

const MAY_BE_KEPT: &str = "public, max-age=30, stale-while-revalidate=60";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_visitor_sees_the_cards_as_soon_as_they_are_found() {
    let (server, may) = server().await;
    for path in ["/v1/screens/home", "/v1/titles/movie/100"] {
        let first = ask(&server, path, None, true).await;
        assert_eq!(cards(&first.body), 0, "a page never waits for a card");
        assert_ne!(
            first.headers["cache-control"], MAY_BE_KEPT,
            "what lacks cards is soon asked for again"
        );
        // An app that draws no cards lacks nothing.
        let plain = ask(&server, path, None, false).await;
        assert_eq!(plain.headers["cache-control"], MAY_BE_KEPT);
    }
    may.send(true).unwrap();
    for path in ["/v1/screens/home", "/v1/titles/movie/100"] {
        with_cards(&server, path, None).await;
        // Once every card is in, the answer may be kept as before.
        let mut whole = false;
        for _ in 0..200 {
            let answer = ask(&server, path, None, true).await;
            whole = answer.headers["cache-control"] == MAY_BE_KEPT;
            if whole {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(whole, "{path}");
        assert_eq!(
            cards(&ask(&server, path, None, false).await.body),
            0,
            "an app that draws none is sent none"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_sees_the_cards_as_soon_as_they_are_found() {
    let (server, may) = server().await;
    let (_, token) = member(&server.door).await;
    let list = get("/v1/profiles").token(&token).on(&server.state).await;
    let id = list.body["profiles"][0]["id"].as_str().unwrap().to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{id}/enter"))
        .token(&token)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK);
    let paths = ["/v1/screens/home", "/v1/titles/movie/100"];
    for path in paths {
        let first = ask(&server, path, Some(&token), true).await;
        assert_eq!(cards(&first.body), 0);
    }
    may.send(true).unwrap();
    for path in paths {
        with_cards(&server, path, Some(&token)).await;
    }
}
