use contract::{EpisodeRef, TitleKey, TitleKind};
use offline::downloads::{
    ChunkEnvelope, ChunkKeyMetadata, DownloadError, DownloadRequest, DownloadState, DownloadStore,
    DownloadSubtitleTrack, RightsPolicy, SubtitleFormat, verify_chunk_integrity,
};

fn movie(id: u32) -> TitleKey {
    TitleKey::new(TitleKind::Movie, id).unwrap()
}

fn tv(id: u32) -> TitleKey {
    TitleKey::new(TitleKind::Tv, id).unwrap()
}

fn sample_req(id: &str, total_bytes: u64, rights: RightsPolicy) -> DownloadRequest {
    DownloadRequest {
        id: id.into(),
        title: movie(27205),
        episode: None,
        media_url: format!("https://cdn.example.org/{id}.mp4"),
        total_bytes,
        rights,
        subtitles: vec![
            DownloadSubtitleTrack {
                lang: "en".into(),
                format: SubtitleFormat::Vtt,
                url: format!("https://cdn.example.org/{id}.en.vtt"),
                total_bytes: 200,
                downloaded_bytes: 0,
            },
            DownloadSubtitleTrack {
                lang: "de".into(),
                format: SubtitleFormat::Srt,
                url: format!("https://cdn.example.org/{id}.de.srt"),
                total_bytes: 300,
                downloaded_bytes: 0,
            },
        ],
    }
}

#[test]
fn rejects_non_downloadable_and_already_expired_media() {
    let mut store = DownloadStore::new(10_000);

    let denied = sample_req(
        "job-no-rights",
        1_000,
        RightsPolicy {
            downloadable: false,
            expires_at_ms: Some(50_000),
        },
    );
    assert_eq!(
        store.enqueue(denied, 1_000),
        Err(DownloadError::NotPermitted)
    );

    let expired = sample_req(
        "job-expired",
        1_000,
        RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(1_000),
        },
    );
    assert_eq!(store.enqueue(expired, 1_000), Err(DownloadError::Expired));
    assert_eq!(store.used_bytes(), 0);
}

#[test]
fn chunk_progress_sidecars_pause_resume_and_complete() {
    let mut store = DownloadStore::new(10_000);
    let mut req = sample_req(
        "ep-1",
        1_500,
        RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(100_000),
        },
    );
    req.title = tv(1396);
    req.episode = Some(EpisodeRef {
        season: 1,
        episode: 2,
    });

    let job = store.enqueue(req, 1_000).unwrap();
    assert_eq!(job.state, DownloadState::Queued);
    assert_eq!(job.reserved_bytes(), 2_000);
    assert_eq!(store.used_bytes(), 2_000);

    store.start("ep-1", 1_100).unwrap();
    store.advance_chunk("ep-1", 1_000, 1_200).unwrap();
    store.advance_subtitle_chunk("ep-1", 0, 200, 1_250).unwrap();
    assert_eq!(store.get("ep-1").unwrap().progress_percent(), 60);

    // Pause preserves progress; premature complete or chunk while paused fails.
    store.pause("ep-1", 1_300).unwrap();
    assert_eq!(store.get("ep-1").unwrap().state, DownloadState::Paused);
    assert!(matches!(
        store.advance_chunk("ep-1", 100, 1_350),
        Err(DownloadError::InvalidTransition {
            from: DownloadState::Paused,
            ..
        })
    ));

    store.resume("ep-1", 1_400).unwrap();
    assert_eq!(
        store.complete("ep-1", 1_450),
        Err(DownloadError::IncompleteTransfer)
    );

    // Overflowing chunk is rejected.
    assert_eq!(
        store.advance_chunk("ep-1", 600, 1_460),
        Err(DownloadError::ChunkOverflow)
    );

    // Finish remaining media and second subtitle track.
    store.advance_chunk("ep-1", 500, 1_500).unwrap();
    store.advance_subtitle_chunk("ep-1", 1, 300, 1_550).unwrap();
    let done = store.complete("ep-1", 1_600).unwrap();
    assert_eq!(done.state, DownloadState::Completed);
    assert_eq!(done.progress_percent(), 100);
    assert_eq!(done.completed_at_ms, Some(1_600));
}

#[test]
fn byte_budget_enforcement_cancel_and_lru_eviction() {
    // Strict budget mode refuses when full; cancelling frees space.
    let mut strict = DownloadStore::new(3_000);
    let rights = RightsPolicy {
        downloadable: true,
        expires_at_ms: None,
    };
    strict.enqueue(sample_req("a", 1_500, rights), 10).unwrap(); // 2_000 bytes
    assert_eq!(
        strict.enqueue(sample_req("b", 1_000, rights), 20), // needs 1_500, only 1_000 left
        Err(DownloadError::BudgetExceeded {
            needed: 1_500,
            available: 1_000,
        })
    );
    strict.cancel("a", 30).unwrap();
    assert_eq!(strict.used_bytes(), 0);
    strict.enqueue(sample_req("b", 1_000, rights), 40).unwrap();
    assert_eq!(strict.used_bytes(), 1_500);

    // LRU eviction mode evicts oldest Completed job, never active Paused/Downloading jobs.
    let mut lru = DownloadStore::new(4_000).with_lru_eviction(true);
    let mut j1 = sample_req("old-done", 1_500, rights);
    j1.subtitles.clear();
    let mut j2 = sample_req("new-done", 1_500, rights);
    j2.subtitles.clear();
    let mut j3 = sample_req("active-paused", 1_000, rights);
    j3.subtitles.clear();
    let mut j4 = sample_req("incoming", 1_500, rights);
    j4.subtitles.clear();

    lru.enqueue(j1, 100).unwrap();
    lru.start("old-done", 101).unwrap();
    lru.advance_chunk("old-done", 1_500, 102).unwrap();
    lru.complete("old-done", 103).unwrap();

    lru.enqueue(j2, 200).unwrap();
    lru.start("new-done", 201).unwrap();
    lru.advance_chunk("new-done", 1_500, 202).unwrap();
    lru.complete("new-done", 203).unwrap();

    lru.enqueue(j3, 300).unwrap();
    lru.pause("active-paused", 305).unwrap();

    // Touch old-done so new-done becomes the LRU victim!
    lru.touch("old-done", 400).unwrap();

    lru.enqueue(j4, 500).unwrap();
    assert!(lru.get("new-done").is_none());
    assert!(lru.get("old-done").is_some());
    assert!(lru.get("active-paused").is_some());
    assert!(lru.get("incoming").is_some());
    assert_eq!(lru.used_bytes(), 4_000);
}

#[test]
fn purge_expired_sweeps_expired_jobs_and_releases_budget() {
    let mut store = DownloadStore::new(5_000);
    let mut expiring = sample_req(
        "exp-1",
        1_500,
        RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(10_000),
        },
    );
    expiring.subtitles.clear();

    let mut permanent = sample_req(
        "perm-1",
        1_000,
        RightsPolicy {
            downloadable: true,
            expires_at_ms: None,
        },
    );
    permanent.subtitles.clear();

    store.enqueue(expiring, 1_000).unwrap();
    store.enqueue(permanent, 1_000).unwrap();
    assert_eq!(store.used_bytes(), 2_500);

    let purged = store.purge_expired(10_000);
    assert_eq!(purged, vec![String::from("exp-1")]);
    assert_eq!(store.get("exp-1").unwrap().state, DownloadState::Expired);
    assert_eq!(store.used_bytes(), 1_000);
    assert_eq!(store.resume("exp-1", 10_001), Err(DownloadError::Expired));
    assert_eq!(store.prune_terminal(), 1);
    assert!(store.get("exp-1").is_none());
    assert_eq!(
        SubtitleFormat::from_path("https://cdn.example.org/a.vtt?t=1"),
        Some(SubtitleFormat::Vtt)
    );
    assert_eq!(
        SubtitleFormat::from_path("sub.SRT"),
        Some(SubtitleFormat::Srt)
    );
}

#[test]
fn chunk_envelope_authenticates_chunks_and_detects_tampering() {
    let meta = ChunkKeyMetadata {
        key_id: "k-1".into(),
        nonce_prefix: [0x11; 16],
    };
    assert_eq!(meta.key_id, "k-1");

    let key = [0x42u8; 32];
    let other_key = [0x43u8; 32];
    let payload = b"0123456789abcdef-video-segment";
    let mut env = ChunkEnvelope::seal("ep-1", &key, 0, 0, meta.nonce_prefix, payload).unwrap();

    // Independent Python hmac.digest vector for the v1 framing.
    assert_eq!(
        env.tag,
        [
            228, 138, 32, 252, 25, 46, 189, 45, 179, 99, 238, 14, 141, 104, 131, 26, 244, 106, 111,
            242, 247, 226, 168, 24, 203, 120, 154, 60, 136, 37, 116, 179
        ]
    );
    verify_chunk_integrity(&env, &key, payload).expect("valid chunk verifies");
    assert_eq!(
        verify_chunk_integrity(&env, &other_key, payload),
        Err(DownloadError::IntegrityFailure)
    );
    assert_eq!(
        ChunkEnvelope::seal("ep-1", &[0u8; 32], 0, 0, meta.nonce_prefix, payload),
        Err(DownloadError::InvalidChunkKey)
    );

    // Payload tampering, length mismatch, chunk swapping, and offset spoofing all fail.
    let mut tampered = *payload;
    tampered[5] ^= 0x01;
    assert_eq!(
        verify_chunk_integrity(&env, &key, &tampered),
        Err(DownloadError::IntegrityFailure)
    );
    assert_eq!(
        verify_chunk_integrity(&env, &key, &payload[..10]),
        Err(DownloadError::IntegrityFailure)
    );

    env.chunk_index = 1;
    assert_eq!(
        verify_chunk_integrity(&env, &key, payload),
        Err(DownloadError::IntegrityFailure)
    );
    env.chunk_index = 0;

    // Integrate with DownloadStore: tampered or cross-job chunks never advance progress.
    let mut store = DownloadStore::new(10_000);
    let req = sample_req(
        "ep-1",
        2 * payload.len() as u64,
        RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(100_000),
        },
    );
    store.enqueue(req, 1_000).unwrap();
    store.start("ep-1", 1_100).unwrap();

    assert_eq!(
        store.verify_and_advance_chunk("ep-1", &env, &key, &tampered, 1_200),
        Err(DownloadError::IntegrityFailure)
    );
    assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, 0);

    let wrong_job = ChunkEnvelope::seal("ep-2", &key, 0, 0, meta.nonce_prefix, payload).unwrap();
    assert_eq!(
        store.verify_and_advance_chunk("ep-1", &wrong_job, &key, payload, 1_210),
        Err(DownloadError::IntegrityFailure)
    );

    let job = store
        .verify_and_advance_chunk("ep-1", &env, &key, payload, 1_220)
        .unwrap();
    assert_eq!(job.downloaded_bytes, payload.len() as u64);
    let offset = job.downloaded_bytes;
    for (index, start) in [(0, 0), (1, 0), (2, offset), (1, offset + 1)] {
        let invalid =
            ChunkEnvelope::seal("ep-1", &key, index, start, meta.nonce_prefix, payload).unwrap();
        assert_eq!(
            store.verify_and_advance_chunk("ep-1", &invalid, &key, payload, 1_230),
            Err(DownloadError::IntegrityFailure)
        );
    }
    assert_eq!(
        store.advance_chunk("ep-1", offset, 1_240),
        Err(DownloadError::IntegrityFailure)
    );
    assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, offset);
    let next = ChunkEnvelope::seal("ep-1", &key, 1, offset, meta.nonce_prefix, payload).unwrap();
    store
        .verify_and_advance_chunk("ep-1", &next, &key, payload, 1_250)
        .unwrap();
    assert_eq!(store.get("ep-1").unwrap().downloaded_bytes, 2 * offset);
}
