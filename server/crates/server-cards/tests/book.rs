//! The book beside a made up picture service.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use server_cards::{Book, Service, Title};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

const LIST: &str = r#"{"backdrops": [{"file_path": "/calm.jpg", "aspect_ratio": 1.778, "width": 1920}],
    "logos": [{"file_path": "/name.png", "iso_639_1": "en", "aspect_ratio": 3.3, "width": 900}]}"#;

/// What was asked for, and how many times.
#[derive(Default)]
struct Asked {
    of: Mutex<HashMap<String, usize>>,
    in_order: Mutex<Vec<String>>,
    without_the_token: AtomicUsize,
}

impl Asked {
    fn times(&self, path: &str) -> usize {
        self.of.lock().unwrap().get(path).copied().unwrap_or(0)
    }
}

/// Title 1 has pictures, title 2 is not known, title 3 finds the service busy.
async fn service() -> (String, Arc<Asked>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Asked::default());
    let seen = asked.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let Ok(byte) = socket.read_u8().await else {
                        return;
                    };
                    head.push(byte);
                }
                let head = String::from_utf8(head).unwrap().to_lowercase();
                let path = head.split(' ').nth(1).unwrap().to_owned();
                let path = path.split('?').next().unwrap().to_owned();
                if path.ends_with("/images") && !head.contains("authorization: bearer word") {
                    seen.without_the_token.fetch_add(1, Ordering::Relaxed);
                }
                seen.in_order.lock().unwrap().push(path.clone());
                *seen.of.lock().unwrap().entry(path.clone()).or_default() += 1;
                let (status, body): (_, &[u8]) = match path.as_str() {
                    "/3/movie/1/images" | "/3/tv/1/images" => ("200 OK", LIST.as_bytes()),
                    "/t/w300/calm.jpg" => ("200 OK", include_bytes!("made/right.jpg")),
                    "/t/w185/name.png" => ("200 OK", include_bytes!("made/white.png")),
                    "/3/movie/3/images" => ("503 Busy", b""),
                    _ => ("404 Not Found", b""),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body).await;
            });
        }
    });
    (address, asked)
}

fn book(address: &str, path: Option<std::path::PathBuf>) -> Arc<Book> {
    let lists = format!("{address}/3");
    let files = format!("{address}/t/w780");
    Book::open(Service::new(&lists, "word", &files).unwrap(), path)
}

const FILM: Title = Title {
    series: false,
    id: 1,
};

async fn until(what: impl Fn() -> bool) {
    for _ in 0..400 {
        if what() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("it did not happen");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_title_nobody_chose_for_has_its_card_the_next_time_it_is_asked_for() {
    let (address, asked) = service().await;
    let book = book(&address, None);
    // However many pages ask at once, it is worked out once.
    for _ in 0..50 {
        assert!(book.find(FILM).is_none(), "a page never waits for one");
    }
    until(|| book.find(FILM).is_some()).await;
    let card = book.find(FILM).unwrap();
    assert_eq!((&*card.picture, &*card.logo), ("/calm.jpg", "/name.png"));
    assert!(card.valid());
    assert_eq!(asked.times("/3/movie/1/images"), 1);
    assert_eq!(asked.without_the_token.load(Ordering::Relaxed), 0);
    // A series with the same number is another title.
    assert!(
        book.find(Title {
            series: true,
            id: 1
        })
        .is_none()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_title_with_no_pictures_is_remembered_and_a_busy_service_is_not_taken_for_an_answer() {
    let (address, asked) = service().await;
    let book = book(&address, None);
    let (unknown, busy) = (Title { id: 2, ..FILM }, Title { id: 3, ..FILM });
    assert!(book.find(unknown).is_none() && book.find(busy).is_none());
    until(|| book.known() == 1 && asked.times("/3/movie/3/images") == 1).await;
    for _ in 0..50 {
        assert!(book.find(unknown).is_none() && book.find(busy).is_none());
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(asked.times("/3/movie/2/images"), 1, "the answer is kept");
    assert_eq!(
        asked.times("/3/movie/3/images"),
        1,
        "it is left alone a while"
    );
    assert_eq!(book.known(), 1, "and nothing is written down for it");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cards_are_there_at_once_after_a_start_and_a_spoiled_line_costs_one_title() {
    let (address, asked) = service().await;
    let folder = std::env::temp_dir().join(format!("cards-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("cards.jsonl");
    let _ = std::fs::remove_file(&path);
    let first = book(&address, Some(path.clone()));
    let both = [false, true].map(|series| Title { series, id: 1 });
    first.ahead(both).await;
    until(|| {
        first.known() == 2 && std::fs::read_to_string(&path).is_ok_and(|t| t.lines().count() == 2)
    })
    .await;
    drop(first);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"series\":false,\"id\":9,\"da");
    std::fs::write(&path, text).unwrap();

    let second = book(&address, Some(path));
    assert_eq!(second.known(), 2);
    assert!(second.find(FILM).is_some());
    second.ahead(both).await;
    assert_eq!(
        asked.times("/3/movie/1/images"),
        1,
        "nothing is asked for again"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_title_seen_now_goes_before_the_ones_nobody_asked_for() {
    let (address, asked) = service().await;
    let book = book(&address, None);
    let ahead = book.clone();
    let many = (100..3_000).map(|id| Title { id, ..FILM });
    tokio::spawn(async move { ahead.ahead(many).await });
    until(|| asked.in_order.lock().unwrap().len() > 20).await;
    let before = asked.in_order.lock().unwrap().len();
    assert!(book.find(FILM).is_none());
    until(|| asked.times("/3/movie/1/images") == 1).await;
    let order = asked.in_order.lock().unwrap().clone();
    let at = order.iter().position(|path| path == "/3/movie/1/images");
    let waited = at.unwrap().saturating_sub(before);
    assert!(waited < 200, "{waited} others went first");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_that_lacks_a_card_holds_until_something_is_found() {
    let (address, _) = service().await;
    let book = book(&address, None);
    let before = book.before();
    assert!(book.lacks(before).nothing(), "nothing was asked about");
    assert!(book.find(FILM).is_none());
    let lacks = book.lacks(before);
    assert!(!lacks.nothing());
    assert!(
        book.still_holds(lacks),
        "making it again would change nothing"
    );
    until(|| book.find(FILM).is_some()).await;
    until(|| !book.still_holds(lacks)).await;
    let before = book.before();
    assert!(book.find(FILM).is_some());
    assert!(book.lacks(before).nothing(), "it is whole now");
}
