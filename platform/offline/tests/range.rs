use contract::TitleKey;
use offline::downloads::{
    AcceptedMediaRange, DownloadError, DownloadRequest, DownloadSnapshotError, DownloadState,
    DownloadStore, MediaRangeError, MediaRangeResponse, RightsPolicy,
};

const URL: &str = "https://media.example/asset.mp4";
const TAG: &str = "\"edition-a\"";

fn store(expiry: Option<u64>) -> DownloadStore {
    let mut store = DownloadStore::new(100);
    store
        .enqueue(
            DownloadRequest {
                id: "job".into(),
                title: TitleKey::parse("movie:42").unwrap(),
                episode: None,
                media_url: URL.into(),
                total_bytes: 8,
                rights: RightsPolicy {
                    downloadable: true,
                    expires_at_ms: expiry,
                },
                subtitles: Vec::new(),
            },
            1,
        )
        .unwrap();
    store
}

fn headers(range: &str) -> MediaRangeResponse<'_> {
    MediaRangeResponse {
        status: 206,
        effective_url: URL,
        content_range: Some(range),
        etag: Some(TAG),
        content_encoding: None,
    }
}

fn first(store: &DownloadStore) -> AcceptedMediaRange {
    store
        .plan_media_range("job", 4, 2)
        .unwrap()
        .accept(headers("bytes 0-3/8"))
        .unwrap()
}

#[test]
fn first_get_pins_the_asset_and_a_restarted_transfer_only_fetches_the_tail() {
    let mut original = store(Some(100));
    let plan = original.plan_media_range("job", 4, 2).unwrap();
    assert_eq!(plan.url(), URL);
    assert_eq!(plan.range_header(), "bytes=0-3");
    assert_eq!(plan.if_match(), None);
    let accepted = plan.accept(headers("bytes 0-3/8")).unwrap();
    assert_eq!((accepted.offset(), accepted.bytes()), (0, 4));
    assert_eq!(original.get("job").unwrap().downloaded_bytes, 0);
    original.commit_media_range(accepted, 4, 3).unwrap();
    assert_eq!(
        original.advance_chunk("job", 1, 4),
        Err(DownloadError::IntegrityFailure)
    );

    let snapshot = original.snapshot("profile-a").unwrap();
    let mut mislabeled: serde_json::Value = serde_json::from_slice(&snapshot).unwrap();
    assert_eq!(mislabeled["version"], 2);
    mislabeled["version"] = 1.into();
    assert_eq!(
        DownloadStore::new(100).restore_snapshot(
            "profile-a",
            &serde_json::to_vec(&mislabeled).unwrap(),
            5,
            |_| true
        ),
        Err(DownloadSnapshotError::InvalidJob)
    );
    mislabeled["version"] = 2.into();
    mislabeled["jobs"][0]
        .as_object_mut()
        .unwrap()
        .remove("media_validator");
    assert_eq!(
        DownloadStore::new(100).restore_snapshot(
            "profile-a",
            &serde_json::to_vec(&mislabeled).unwrap(),
            5,
            |_| true
        ),
        Err(DownloadSnapshotError::InvalidJob)
    );
    let mut restarted = DownloadStore::new(100);
    assert_eq!(
        restarted.restore_snapshot("profile-b", &snapshot, 5, |_| true),
        Err(DownloadSnapshotError::ProfileMismatch)
    );
    restarted
        .restore_snapshot("profile-a", &snapshot, 5, |job| job.downloaded_bytes == 4)
        .unwrap();
    assert_eq!(restarted.get("job").unwrap().state, DownloadState::Paused);
    restarted.resume("job", 6).unwrap();
    let plan = restarted.plan_media_range("job", 50, 7).unwrap();
    assert_eq!(plan.range_header(), "bytes=4-7");
    assert_eq!(plan.if_match(), Some(TAG));
    let accepted = plan.accept(headers("bytes 4-7/8")).unwrap();
    restarted.commit_media_range(accepted, 4, 8).unwrap();
    assert_eq!(
        restarted.complete("job", 9).unwrap().state,
        DownloadState::Completed
    );

    let mut reset = DownloadStore::new(100);
    assert_eq!(
        reset
            .restore_snapshot("profile-a", &snapshot, 5, |_| false)
            .unwrap(),
        ["job"]
    );
    reset.resume("job", 6).unwrap();
    let plan = reset.plan_media_range("job", 4, 7).unwrap();
    assert_eq!(plan.range_header(), "bytes=0-3");
    assert_eq!(plan.if_match(), None);
}

#[test]
fn a_changed_entity_wrong_range_or_wrong_resource_never_advances_the_checkpoint() {
    let mut store = store(None);
    let accepted = first(&store);
    store.commit_media_range(accepted, 4, 3).unwrap();
    let expected = headers("bytes 4-7/8");
    let cases = [
        (
            MediaRangeResponse {
                status: 412,
                ..expected
            },
            MediaRangeError::EntityChanged,
        ),
        (
            MediaRangeResponse {
                etag: Some("\"next\""),
                ..expected
            },
            MediaRangeError::EntityChanged,
        ),
        (
            MediaRangeResponse {
                etag: Some("W/\"edition-a\""),
                ..expected
            },
            MediaRangeError::InvalidValidator,
        ),
        (
            MediaRangeResponse {
                etag: Some("\"a\", \"b\""),
                ..expected
            },
            MediaRangeError::InvalidValidator,
        ),
        (
            MediaRangeResponse {
                etag: None,
                ..expected
            },
            MediaRangeError::MissingValidator,
        ),
        (
            MediaRangeResponse {
                status: 200,
                content_range: None,
                ..expected
            },
            MediaRangeError::UnexpectedStatus(200),
        ),
        (
            MediaRangeResponse {
                content_range: Some("bytes 0-3/8"),
                ..expected
            },
            MediaRangeError::WrongContentRange,
        ),
        (
            MediaRangeResponse {
                content_range: Some("bytes 4-7/9"),
                ..expected
            },
            MediaRangeError::WrongContentRange,
        ),
        (
            MediaRangeResponse {
                content_range: Some("bytes 4-7/*"),
                ..expected
            },
            MediaRangeError::WrongContentRange,
        ),
        (
            MediaRangeResponse {
                effective_url: "https://media.example/replacement.mp4",
                ..expected
            },
            MediaRangeError::WrongResource,
        ),
        (
            MediaRangeResponse {
                content_encoding: Some("gzip"),
                ..expected
            },
            MediaRangeError::EncodedResponse,
        ),
    ];
    for (response, error) in cases {
        assert_eq!(
            store
                .plan_media_range("job", 4, 4)
                .unwrap()
                .accept(response)
                .unwrap_err(),
            error
        );
        assert_eq!(store.get("job").unwrap().downloaded_bytes, 4);
    }
}

#[test]
fn commit_rejects_truncated_expired_replayed_or_foreign_transfers() {
    let mut origin = store(Some(10));
    let mut separate = store(Some(10));
    assert_eq!(
        separate.commit_media_range(first(&origin), 4, 3),
        Err(MediaRangeError::StalePlan)
    );
    assert_eq!(
        origin.commit_media_range(first(&origin), 3, 3),
        Err(MediaRangeError::InvalidLength)
    );
    assert_eq!(
        origin.commit_media_range(first(&origin), 5, 3),
        Err(MediaRangeError::InvalidLength)
    );
    let duplicate = first(&origin);
    origin.commit_media_range(first(&origin), 4, 4).unwrap();
    assert_eq!(
        origin.commit_media_range(duplicate, 4, 4),
        Err(MediaRangeError::StalePlan)
    );
    let pending = origin
        .plan_media_range("job", 4, 5)
        .unwrap()
        .accept(headers("bytes 4-7/8"))
        .unwrap();
    assert_eq!(
        origin.commit_media_range(pending, 4, 10),
        Err(MediaRangeError::Store(DownloadError::Expired))
    );
    assert_eq!(origin.get("job").unwrap().downloaded_bytes, 4);
}

#[test]
fn a_full_length_200_is_usable_only_if_the_plan_covers_the_entire_asset() {
    let mut store = store(None);
    let response = MediaRangeResponse {
        status: 200,
        content_range: None,
        ..headers("")
    };
    assert_eq!(
        store
            .plan_media_range("job", 4, 2)
            .unwrap()
            .accept(response)
            .unwrap_err(),
        MediaRangeError::UnexpectedStatus(200)
    );
    let plan = store.plan_media_range("job", 8, 2).unwrap();
    let accepted = plan.accept(response).unwrap();
    store.commit_media_range(accepted, 8, 3).unwrap();
    store.complete("job", 4).unwrap();
    assert_eq!(store.get("job").unwrap().downloaded_bytes, 8);

    let mut legacy = self::store(None);
    legacy.advance_chunk("job", 4, 2).unwrap();
    assert!(matches!(
        legacy.plan_media_range("job", 4, 3),
        Err(MediaRangeError::MissingValidator)
    ));
}

#[cfg(feature = "chunk-integrity")]
#[test]
fn authenticated_range_is_checked_before_write_and_cannot_downgrade() {
    use offline::downloads::ChunkEnvelope;
    let mut store = store(None);
    let key = [7; 32];
    let envelope = ChunkEnvelope::seal("job", &key, 0, 0, [1; 16], b"abcd").unwrap();
    assert!(matches!(
        store.authenticate_media_range(first(&store), &envelope, &key, b"zxyz", 2),
        Err(MediaRangeError::Store(DownloadError::IntegrityFailure))
    ));
    let verified = store
        .authenticate_media_range(first(&store), &envelope, &key, b"abcd", 2)
        .unwrap();
    assert_eq!(
        (verified.offset(), verified.payload()),
        (0, b"abcd".as_slice())
    );
    assert_eq!(store.get("job").unwrap().downloaded_bytes, 0);
    store
        .commit_authenticated_media_range(verified, 4, 3)
        .unwrap();
    let next = |store: &DownloadStore| {
        store
            .plan_media_range("job", 4, 4)
            .unwrap()
            .accept(headers("bytes 4-7/8"))
            .unwrap()
    };
    assert_eq!(
        store.commit_media_range(next(&store), 4, 4),
        Err(MediaRangeError::Store(DownloadError::IntegrityFailure))
    );

    let envelope = ChunkEnvelope::seal("job", &key, 1, 4, [2; 16], b"efgh").unwrap();
    assert_eq!(
        store.verify_and_advance_chunk("job", &envelope, &key, b"efgh", 4),
        Err(DownloadError::IntegrityFailure)
    );
    let verified = store
        .authenticate_media_range(next(&store), &envelope, &key, b"efgh", 4)
        .unwrap();
    store
        .commit_authenticated_media_range(verified, 4, 5)
        .unwrap();
    assert_eq!(store.complete("job", 6).unwrap().next_chunk_index, 2);
}

#[test]
fn loopback_resume_only_requests_bytes_missing_after_a_durable_checkpoint() {
    use std::io::{BufRead, BufReader, Read, Seek, Write};
    use std::net::{TcpListener, TcpStream};

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let url = format!("http://{address}/object");
    let origin = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for (part, bytes) in [(0, b"abcd"), (4, b"efgh")] {
            let (mut stream, _) = listener.accept().unwrap();
            let lines: Vec<String> = BufReader::new(&mut stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect();
            assert_eq!(lines[0], "GET /object HTTP/1.1");
            assert!(lines.contains(&format!("Range: bytes={part}-{}", part + 3)));
            assert_eq!(
                lines.iter().any(|line| line == &format!("If-Match: {TAG}")),
                part != 0
            );
            write!(stream,
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {part}-{}/8\r\nETag: {TAG}\r\nContent-Length: 4\r\nConnection: close\r\n\r\n",
                part + 3
            ).unwrap();
            stream.write_all(bytes).unwrap();
            requests.push(lines);
        }
        requests
    });

    let file = std::env::temp_dir().join(format!("offline-range-test-{}", std::process::id()));
    let mut output = std::fs::File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&file)
        .unwrap();
    let mut store = DownloadStore::new(100);
    store
        .enqueue(
            DownloadRequest {
                id: "job".into(),
                title: TitleKey::parse("movie:42").unwrap(),
                episode: None,
                media_url: url.clone(),
                total_bytes: 8,
                rights: RightsPolicy {
                    downloadable: true,
                    expires_at_ms: Some(100),
                },
                subtitles: Vec::new(),
            },
            1,
        )
        .unwrap();
    for checkpoint in 0..2 {
        let plan = store.plan_media_range("job", 4, 2).unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        write!(
            stream,
            "GET /object HTTP/1.1\r\nHost: {address}\r\nRange: {}\r\nAccept-Encoding: identity\r\n",
            plan.range_header()
        )
        .unwrap();
        if let Some(tag) = plan.if_match() {
            write!(stream, "If-Match: {tag}\r\n").unwrap();
        }
        write!(stream, "Connection: close\r\n\r\n").unwrap();
        let mut response = BufReader::new(stream);
        let mut head = String::new();
        let mut lines = Vec::new();
        while response.read_line(&mut head).unwrap() != 0 && head != "\r\n" {
            lines.push(head.trim_end().to_owned());
            head.clear();
        }
        let header = |name: &str| lines.iter().find_map(|line| line.strip_prefix(name));
        let accepted = plan
            .accept(MediaRangeResponse {
                status: lines[0].split(' ').nth(1).unwrap().parse().unwrap(),
                effective_url: &url,
                content_range: header("Content-Range: "),
                etag: header("ETag: "),
                content_encoding: header("Content-Encoding: "),
            })
            .unwrap();
        let len = accepted.bytes();
        let mut bytes = Vec::new();
        response.take(len + 1).read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes.len() as u64, len);
        assert_eq!(output.metadata().unwrap().len(), accepted.offset());
        output.write_all(&bytes).unwrap();
        output.sync_all().unwrap();
        store.commit_media_range(accepted, len, 2).unwrap();

        if checkpoint == 0 {
            let snapshot = store.snapshot("profile-a").unwrap();
            let mut reopened = DownloadStore::new(100);
            reopened
                .restore_snapshot("profile-a", &snapshot, 2, |job| {
                    output.metadata().unwrap().len() == job.downloaded_bytes
                })
                .unwrap();
            reopened.resume("job", 2).unwrap();
            store = reopened;
        }
    }
    assert_eq!(store.complete("job", 3).unwrap().downloaded_bytes, 8);
    output.rewind().unwrap();
    let mut body = Vec::new();
    output.read_to_end(&mut body).unwrap();
    assert_eq!(body, b"abcdefgh");
    assert_eq!(origin.join().unwrap().len(), 2);
    drop(output);
    std::fs::remove_file(file).unwrap();
}
