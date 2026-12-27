//! Deterministic local 127.0.0.1 HTTP fault suite for `FileDownloads`.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use contract::play::DownloadGrant;
use contract::{EpisodeRef, TitleKey};
use desktop::{FileDownloads, SavedDownload};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug)]
struct RecordedRequest {
    path: String,
    range: Option<String>,
    if_match: Option<String>,
}

struct ServerReply {
    status: u16,
    reason: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    drop_after_body: bool,
}

impl ServerReply {
    fn ok(etag: Option<&str>, body: Vec<u8>) -> Self {
        let mut headers = vec![("Content-Length".to_owned(), body.len().to_string())];
        if let Some(tag) = etag {
            headers.push(("ETag".to_owned(), tag.to_owned()));
        }
        Self {
            status: 200,
            reason: "OK",
            headers,
            body,
            drop_after_body: false,
        }
    }

    fn partial_drop(etag: Option<&str>, declared_total: usize, prefix: Vec<u8>) -> Self {
        let mut headers = vec![("Content-Length".to_owned(), declared_total.to_string())];
        if let Some(tag) = etag {
            headers.push(("ETag".to_owned(), tag.to_owned()));
        }
        Self {
            status: 200,
            reason: "OK",
            headers,
            body: prefix,
            drop_after_body: true,
        }
    }
}

struct TestServer {
    port: u16,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl TestServer {
    fn start<F>(handler: F) -> Self
    where
        F: Fn(&RecordedRequest) -> ServerReply + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1");
        let port = listener.local_addr().expect("local addr").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let handler = Arc::new(handler);

        let reqs_bg = Arc::clone(&requests);
        let stop_bg = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                if stop_bg.load(Ordering::SeqCst) {
                    break;
                }
                let Some(req) = read_http_request(&mut stream) else {
                    continue;
                };
                reqs_bg.lock().expect("lock requests").push(req.clone());
                let reply = handler(&req);
                write_http_reply(&mut stream, &reply);
            }
        });

        Self {
            port,
            requests,
            stop,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("lock requests").clone()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn read_http_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
    let cloned = stream.try_clone().ok()?;
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).ok()? == 0 {
        return None;
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_owned();
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    Some(RecordedRequest {
        path,
        range: headers.get("range").cloned(),
        if_match: headers.get("if-match").cloned(),
    })
}

fn write_http_reply(stream: &mut TcpStream, reply: &ServerReply) {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nConnection: close\r\n",
        reply.status, reply.reason
    );
    for (name, value) in &reply.headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    if !reply.body.is_empty() {
        let _ = stream.write_all(&reply.body);
    }
    let _ = stream.flush();
    if reply.drop_after_body {
        let _ = stream.shutdown(Shutdown::Both);
    }
}

fn test_root(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("downloads-fault")
        .join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create test root");
    path
}

fn new_downloads(root: &Path, port: u16) -> FileDownloads {
    FileDownloads::new(root).allow_loopback_http(port)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_millis() as u64
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let mut out = String::with_capacity(64);
    for byte in hasher.finalize() {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn deterministic_bytes(size: usize, seed: u8) -> Vec<u8> {
    (0..size)
        .map(|idx| ((idx.wrapping_mul(31)).wrapping_add(usize::from(seed)) & 0xFF) as u8)
        .collect()
}

fn parse_range_start(range: Option<&str>) -> usize {
    let raw = range.expect("expected Range header on resume");
    let inner = raw
        .strip_prefix("bytes=")
        .and_then(|rest| rest.strip_suffix('-'))
        .unwrap_or_else(|| panic!("unexpected Range header: {raw}"));
    inner
        .parse::<usize>()
        .unwrap_or_else(|_| panic!("invalid Range start: {raw}"))
}

fn grant_for(
    title: TitleKey,
    payload: &[u8],
    path: &str,
    episode: Option<EpisodeRef>,
) -> DownloadGrant {
    DownloadGrant {
        title,
        episode,
        profile_id: "profile-a".to_owned(),
        url: format!("https://mock.local{path}"),
        total_bytes: payload.len() as u64,
        sha256: sha256_hex(payload),
        expires_at_ms: now_ms() + 600_000,
    }
}

fn file_path_from_uri(uri: &str) -> PathBuf {
    let raw_path = uri
        .strip_prefix("file://")
        .unwrap_or_else(|| panic!("expected file:// URI, got {uri}"));
    PathBuf::from(raw_path)
}

fn count_ext(folder: &Path, suffix: &str) -> usize {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(suffix))
        .count()
}

#[test]
fn happy_path_save_verify_reopen_and_library_listing() {
    let root = test_root("happy");
    let movie_bytes = deterministic_bytes(64 * 1024, 1);
    let ep_bytes = deterministic_bytes(32 * 1024, 2);

    let movie_srv = movie_bytes.clone();
    let ep_srv = ep_bytes.clone();
    let server = TestServer::start(move |req| {
        let body = if req.path == "/ep.mp4" {
            ep_srv.clone()
        } else {
            movie_srv.clone()
        };
        ServerReply::ok(Some("\"happy-1\""), body)
    });

    let dl = new_downloads(&root, server.port);
    let movie_title = TitleKey::parse("movie:27205").unwrap();
    let ep_title = TitleKey::parse("tv:1396").unwrap();
    let ep_ref = EpisodeRef {
        season: 1,
        episode: 2,
    };

    assert!(dl.download(
        "profile-a",
        &grant_for(movie_title, &movie_bytes, "/movie.mp4", None),
        None
    ));
    assert!(dl.download(
        "profile-a",
        &grant_for(ep_title, &ep_bytes, "/ep.mp4", Some(ep_ref.clone())),
        Some("Cat's in the Bag"),
    ));

    let movie_uri = dl
        .ready("profile-a", movie_title, None)
        .expect("movie ready");
    assert!(movie_uri.starts_with("file:///"));
    let saved_bytes = std::fs::read(file_path_from_uri(&movie_uri)).expect("read saved media");
    assert_eq!(sha256_hex(&movie_bytes), sha256_hex(&saved_bytes));

    let listed = dl.list("profile-a");
    assert_eq!(
        listed,
        vec![
            SavedDownload {
                title: movie_title,
                episode: None,
                label: None,
                bytes: movie_bytes.len() as u64,
            },
            SavedDownload {
                title: ep_title,
                episode: Some(ep_ref),
                label: Some("Cat's in the Bag".to_owned()),
                bytes: ep_bytes.len() as u64,
            },
        ]
    );

    // Reject insecure http:// or credentialed URLs even with loopback test transport.
    let mut bad_http = grant_for(movie_title, &movie_bytes, "/movie.mp4", None);
    bad_http.url = "http://mock.local/movie.mp4".to_owned();
    assert!(!dl.download("profile-a", &bad_http, None));

    let mut bad_userinfo = grant_for(movie_title, &movie_bytes, "/movie.mp4", None);
    bad_userinfo.url = "https://user:pass@mock.local/movie.mp4".to_owned();
    assert!(!dl.download("profile-a", &bad_userinfo, None));

    // Expired grants are purged cleanly.
    let purged = dl.purge_expired(now_ms() + 1_200_000);
    assert_eq!(purged, 2);
    assert!(dl.list("profile-a").is_empty());
}

#[test]
fn mid_transfer_drop_persists_resume_checkpoint_and_resumes_with_range_and_if_match() {
    let root = test_root("resume-ok");
    let payload = deterministic_bytes(1_400_000, 11);
    let calls = Arc::new(AtomicUsize::new(0));

    let calls_srv = Arc::clone(&calls);
    let payload_srv = payload.clone();
    let server = TestServer::start(move |req| {
        let attempt = calls_srv.fetch_add(1, Ordering::SeqCst) + 1;
        if attempt == 1 {
            ServerReply::partial_drop(
                Some("\"strong-v1\""),
                payload_srv.len(),
                payload_srv[..1_150_000].to_vec(),
            )
        } else {
            let offset = parse_range_start(req.range.as_deref());
            assert!(
                offset >= 1_048_576 && offset < payload_srv.len(),
                "checkpoint offset should be >= 1 MiB, got {offset}"
            );
            assert_eq!(req.if_match.as_deref(), Some("\"strong-v1\""));
            let remaining = &payload_srv[offset..];
            ServerReply {
                status: 206,
                reason: "Partial Content",
                headers: vec![
                    ("ETag".to_owned(), "\"strong-v1\"".to_owned()),
                    ("Content-Length".to_owned(), remaining.len().to_string()),
                    (
                        "Content-Range".to_owned(),
                        format!(
                            "bytes {offset}-{}/{}",
                            payload_srv.len() - 1,
                            payload_srv.len()
                        ),
                    ),
                ],
                body: remaining.to_vec(),
                drop_after_body: false,
            }
        }
    });

    let dl = new_downloads(&root, server.port);
    let title = TitleKey::parse("movie:603").unwrap();
    let grant = grant_for(title, &payload, "/matrix.mp4", None);

    assert!(!dl.download("profile-a", &grant, Some("The Matrix")));
    assert_eq!(dl.ready("profile-a", title, None), None);
    assert_eq!(count_ext(dl.folder(), ".part"), 1);
    assert_eq!(count_ext(dl.folder(), ".resume"), 1);

    assert!(dl.download("profile-a", &grant, Some("The Matrix")));
    assert_eq!(server.requests().len(), 2);
    let uri = dl
        .ready("profile-a", title, None)
        .expect("ready after resume");
    let saved = std::fs::read(file_path_from_uri(&uri)).expect("read resumed file");
    assert_eq!(sha256_hex(&payload), sha256_hex(&saved));
    assert_eq!(count_ext(dl.folder(), ".part"), 0);
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);
}

#[test]
fn wrong_content_range_or_unexpected_200_on_resume_discards_partial_safely() {
    let root = test_root("bad-range");
    let payload = deterministic_bytes(1_300_000, 23);
    let calls = Arc::new(AtomicUsize::new(0));

    let calls_srv = Arc::clone(&calls);
    let payload_srv = payload.clone();
    let server = TestServer::start(
        move |req| match calls_srv.fetch_add(1, Ordering::SeqCst) + 1 {
            1 => ServerReply::partial_drop(
                Some("\"v1\""),
                payload_srv.len(),
                payload_srv[..1_120_000].to_vec(),
            ),
            2 => {
                // Wrong 206 Content-Range must discard .part and .resume.
                let offset = parse_range_start(req.range.as_deref());
                let remaining = &payload_srv[offset..];
                ServerReply {
                    status: 206,
                    reason: "Partial Content",
                    headers: vec![
                        ("ETag".to_owned(), "\"v1\"".to_owned()),
                        ("Content-Length".to_owned(), remaining.len().to_string()),
                        (
                            "Content-Range".to_owned(),
                            format!("bytes 0-{}/{}", payload_srv.len() - 1, payload_srv.len()),
                        ),
                    ],
                    body: remaining.to_vec(),
                    drop_after_body: false,
                }
            }
            3 => {
                // Fresh attempt after discard (must NOT send Range), drop again to test 200-on-resume.
                assert_eq!(req.range, None);
                ServerReply::partial_drop(
                    Some("\"v1\""),
                    payload_srv.len(),
                    payload_srv[..1_120_000].to_vec(),
                )
            }
            4 => {
                // Unexpected 200 OK instead of 206 Partial Content must discard .part and .resume.
                assert!(req.range.is_some());
                ServerReply::ok(Some("\"v1\""), payload_srv.clone())
            }
            _ => {
                // Next retry starts cleanly from byte 0 with no Range and succeeds.
                assert_eq!(req.range, None);
                ServerReply::ok(Some("\"v1\""), payload_srv.clone())
            }
        },
    );

    let dl = new_downloads(&root, server.port);
    let title = TitleKey::parse("movie:101").unwrap();
    let grant = grant_for(title, &payload, "/media.mp4", None);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 1);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 0);
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 1);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 0);
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);

    assert!(dl.download("p1", &grant, None));
    assert_eq!(server.requests().len(), 5);
    let uri = dl
        .ready("p1", title, None)
        .expect("ready after clean retry");
    assert_eq!(
        sha256_hex(&payload),
        sha256_hex(&std::fs::read(file_path_from_uri(&uri)).expect("read saved"))
    );
}

#[test]
fn strong_etag_change_412_or_mismatched_etag_discards_partial_cleanly() {
    let root = test_root("etag-change");
    let payload = deterministic_bytes(1_250_000, 31);
    let calls = Arc::new(AtomicUsize::new(0));

    let calls_srv = Arc::clone(&calls);
    let payload_srv = payload.clone();
    let server = TestServer::start(
        move |req| match calls_srv.fetch_add(1, Ordering::SeqCst) + 1 {
            1 => ServerReply::partial_drop(
                Some("\"old-etag\""),
                payload_srv.len(),
                payload_srv[..1_100_000].to_vec(),
            ),
            2 => {
                assert_eq!(req.if_match.as_deref(), Some("\"old-etag\""));
                ServerReply {
                    status: 412,
                    reason: "Precondition Failed",
                    headers: vec![("Content-Length".to_owned(), "0".to_owned())],
                    body: Vec::new(),
                    drop_after_body: false,
                }
            }
            3 => {
                assert_eq!(req.range, None);
                ServerReply::partial_drop(
                    Some("\"old-etag-2\""),
                    payload_srv.len(),
                    payload_srv[..1_100_000].to_vec(),
                )
            }
            _ => {
                let offset = parse_range_start(req.range.as_deref());
                assert_eq!(req.if_match.as_deref(), Some("\"old-etag-2\""));
                let remaining = &payload_srv[offset..];
                ServerReply {
                    status: 206,
                    reason: "Partial Content",
                    headers: vec![
                        ("ETag".to_owned(), "\"new-etag-3\"".to_owned()),
                        ("Content-Length".to_owned(), remaining.len().to_string()),
                        (
                            "Content-Range".to_owned(),
                            format!(
                                "bytes {offset}-{}/{}",
                                payload_srv.len() - 1,
                                payload_srv.len()
                            ),
                        ),
                    ],
                    body: remaining.to_vec(),
                    drop_after_body: false,
                }
            }
        },
    );

    let dl = new_downloads(&root, server.port);
    let grant = grant_for(
        TitleKey::parse("movie:202").unwrap(),
        &payload,
        "/media.mp4",
        None,
    );

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".resume"), 1);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 0);
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".resume"), 1);

    assert!(!dl.download("p1", &grant, None));
    assert_eq!(count_ext(dl.folder(), ".part"), 0);
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);
}

#[test]
fn weak_or_missing_etag_allows_full_download_and_refuses_partial_resume() {
    let root = test_root("weak-etag");
    let payload = deterministic_bytes(1_200_000, 41);
    let calls = Arc::new(AtomicUsize::new(0));

    let calls_srv = Arc::clone(&calls);
    let payload_srv = payload.clone();
    let server = TestServer::start(
        move |req| match calls_srv.fetch_add(1, Ordering::SeqCst) + 1 {
            1 => ServerReply::partial_drop(
                Some("W/\"weak-1\""),
                payload_srv.len(),
                payload_srv[..1_100_000].to_vec(),
            ),
            2 => {
                assert_eq!(req.range, None);
                assert_eq!(req.if_match, None);
                ServerReply::ok(None, payload_srv.clone())
            }
            _ => {
                assert_eq!(req.range, None);
                ServerReply::ok(Some("W/\"weak-2\""), payload_srv.clone())
            }
        },
    );

    let dl = new_downloads(&root, server.port);
    let t1 = TitleKey::parse("movie:301").unwrap();
    let t2 = TitleKey::parse("movie:302").unwrap();

    assert!(!dl.download("p1", &grant_for(t1, &payload, "/m1.mp4", None), None));
    assert_eq!(count_ext(dl.folder(), ".resume"), 0);

    assert!(dl.download("p1", &grant_for(t1, &payload, "/m1.mp4", None), None));
    assert!(dl.download("p1", &grant_for(t2, &payload, "/m2.mp4", None), None));
    let reqs = server.requests();
    assert_eq!(reqs.len(), 3);
    assert!(
        reqs.iter()
            .all(|req| req.range.is_none() && req.if_match.is_none())
    );
}

#[test]
fn app_restart_fresh_instance_resumes_and_lists_properly() {
    let root = test_root("restart");
    let done_payload = deterministic_bytes(16 * 1024, 51);
    let resume_payload = deterministic_bytes(1_300_000, 52);
    let resume_calls = Arc::new(AtomicUsize::new(0));

    let done_srv = done_payload.clone();
    let resume_srv = resume_payload.clone();
    let calls_srv = Arc::clone(&resume_calls);
    let server = TestServer::start(move |req| {
        if req.path == "/done.mp4" {
            ServerReply::ok(Some("\"done-etag\""), done_srv.clone())
        } else if calls_srv.fetch_add(1, Ordering::SeqCst) == 0 {
            ServerReply::partial_drop(
                Some("\"restart-etag\""),
                resume_srv.len(),
                resume_srv[..1_100_000].to_vec(),
            )
        } else {
            let offset = parse_range_start(req.range.as_deref());
            assert!(offset >= 1_048_576 && offset < resume_srv.len());
            assert_eq!(req.if_match.as_deref(), Some("\"restart-etag\""));
            let remaining = &resume_srv[offset..];
            ServerReply {
                status: 206,
                reason: "Partial Content",
                headers: vec![
                    ("ETag".to_owned(), "\"restart-etag\"".to_owned()),
                    ("Content-Length".to_owned(), remaining.len().to_string()),
                    (
                        "Content-Range".to_owned(),
                        format!(
                            "bytes {offset}-{}/{}",
                            resume_srv.len() - 1,
                            resume_srv.len()
                        ),
                    ),
                ],
                body: remaining.to_vec(),
                drop_after_body: false,
            }
        }
    });

    let done_title = TitleKey::parse("movie:401").unwrap();
    let resume_title = TitleKey::parse("movie:402").unwrap();

    // First process instance.
    let first = new_downloads(&root, server.port);
    assert!(first.download(
        "profile-a",
        &grant_for(done_title, &done_payload, "/done.mp4", None),
        Some("Done Film"),
    ));
    assert!(!first.download(
        "profile-a",
        &grant_for(resume_title, &resume_payload, "/resume.mp4", None),
        Some("Resume Film"),
    ));
    drop(first);

    // Simulated cold restart: brand-new FileDownloads instance on the same directory.
    let restarted = new_downloads(&root, server.port);
    let before_resume = restarted.list("profile-a");
    assert_eq!(before_resume.len(), 1);
    assert_eq!(before_resume[0].title, done_title);
    assert!(restarted.ready("profile-a", done_title, None).is_some());
    assert_eq!(restarted.ready("profile-a", resume_title, None), None);

    assert!(restarted.download(
        "profile-a",
        &grant_for(resume_title, &resume_payload, "/resume.mp4", None),
        Some("Resume Film"),
    ));
    assert_eq!(restarted.list("profile-a").len(), 2);
    assert!(restarted.ready("profile-a", resume_title, None).is_some());
    let reqs = server.requests();
    assert!(parse_range_start(reqs.last().expect("last request").range.as_deref()) >= 1_048_576);
}

#[test]
fn profile_switch_isolates_unfinished_and_completed_downloads_strictly() {
    let root = test_root("profile-isolation");
    let done_payload = deterministic_bytes(24 * 1024, 61);
    let part_payload = deterministic_bytes(1_250_000, 62);
    let part_calls = Arc::new(AtomicUsize::new(0));

    let done_srv = done_payload.clone();
    let part_srv = part_payload.clone();
    let calls_srv = Arc::clone(&part_calls);
    let server = TestServer::start(move |req| {
        if req.path == "/a-done.mp4" {
            ServerReply::ok(Some("\"a-done\""), done_srv.clone())
        } else if calls_srv.fetch_add(1, Ordering::SeqCst) == 0 {
            ServerReply::partial_drop(
                Some("\"a-part\""),
                part_srv.len(),
                part_srv[..1_100_000].to_vec(),
            )
        } else {
            // Profile B requesting the same title/grant must NOT send Range from Profile A's .resume.
            assert_eq!(req.range, None);
            assert_eq!(req.if_match, None);
            ServerReply::ok(Some("\"a-part\""), part_srv.clone())
        }
    });

    let dl = new_downloads(&root, server.port);
    let completed_title = TitleKey::parse("movie:501").unwrap();
    let shared_title = TitleKey::parse("movie:502").unwrap();
    let shared_grant = grant_for(shared_title, &part_payload, "/shared.mp4", None);

    assert!(dl.download(
        "profile-a",
        &grant_for(completed_title, &done_payload, "/a-done.mp4", None),
        Some("A Done"),
    ));
    assert!(!dl.download("profile-a", &shared_grant, Some("A Partial")));

    // Profile B cannot see, play, or resume Profile A's completed or partial downloads.
    assert!(dl.list("profile-b").is_empty());
    assert_eq!(dl.ready("profile-b", completed_title, None), None);
    assert_eq!(dl.ready("profile-b", shared_title, None), None);

    // Profile B downloading the same grant starts from 0 and leaves Profile A isolated.
    assert!(dl.download("profile-b", &shared_grant, Some("B Complete")));
    assert_eq!(dl.list("profile-b").len(), 1);
    assert!(dl.ready("profile-b", shared_title, None).is_some());
    assert_eq!(dl.ready("profile-a", shared_title, None), None);
    assert_eq!(dl.list("profile-a").len(), 1);
    assert_eq!(count_ext(dl.folder(), ".part"), 1);
    assert_eq!(count_ext(dl.folder(), ".resume"), 1);
    assert_eq!(server.requests().last().expect("last request").range, None);
}

#[test]
fn delete_removes_media_meta_part_and_resume_cleanly_and_corrupt_sha_deletes_partial() {
    let root = test_root("delete-and-corrupt");
    let done_payload = deterministic_bytes(16 * 1024, 71);
    let part_payload = deterministic_bytes(1_250_000, 72);
    let corrupt_payload = deterministic_bytes(16 * 1024, 73);

    let done_srv = done_payload.clone();
    let part_srv = part_payload.clone();
    let corrupt_srv = corrupt_payload.clone();
    let server = TestServer::start(move |req| match req.path.as_str() {
        "/done.mp4" => ServerReply::ok(Some("\"d\""), done_srv.clone()),
        "/part.mp4" => ServerReply::partial_drop(
            Some("\"p\""),
            part_srv.len(),
            part_srv[..1_100_000].to_vec(),
        ),
        _ => ServerReply::ok(Some("\"corrupt\""), corrupt_srv.clone()),
    });

    let dl = new_downloads(&root, server.port);
    let t_done = TitleKey::parse("movie:601").unwrap();
    let t_part = TitleKey::parse("movie:602").unwrap();
    let t_corrupt = TitleKey::parse("movie:603").unwrap();

    assert!(dl.download(
        "p1",
        &grant_for(t_done, &done_payload, "/done.mp4", None),
        Some("Done"),
    ));
    assert!(!dl.download(
        "p1",
        &grant_for(t_part, &part_payload, "/part.mp4", None),
        Some("Part"),
    ));

    // Corrupt SHA-256 download must fail and delete poisoned .part/.resume.
    let corrupt_grant = DownloadGrant {
        title: t_corrupt,
        episode: None,
        profile_id: "p1".to_owned(),
        url: "https://mock.local/corrupt.mp4".to_owned(),
        total_bytes: corrupt_payload.len() as u64,
        sha256: "0".repeat(64),
        expires_at_ms: now_ms() + 600_000,
    };
    assert!(!dl.download("p1", &corrupt_grant, Some("Corrupt")));

    assert!(dl.remove("p1", t_done, None));
    assert!(dl.remove("p1", t_part, None));
    assert_eq!(dl.ready("p1", t_done, None), None);
    assert!(dl.list("p1").is_empty());

    let leftover: Vec<String> = std::fs::read_dir(dl.folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            name.ends_with(".media")
                || name.ends_with(".meta")
                || name.ends_with(".part")
                || name.ends_with(".resume")
                || name.ends_with(".resume.tmp")
        })
        .collect();
    assert!(
        leftover.is_empty(),
        "expected no leftover download files, found {leftover:?}"
    );
}
