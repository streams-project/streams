use contract::{EpisodeRef, TitleKey, TitleKind};
#[cfg(feature = "chunk-integrity")]
use offline::downloads::ChunkEnvelope;
use offline::downloads::{
    DownloadError, DownloadRequest, DownloadSnapshotError, DownloadState, DownloadStore,
    DownloadSubtitleTrack, MAX_DOWNLOAD_SNAPSHOT_BYTES, RightsPolicy, SubtitleFormat,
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
fn grant_admission_pins_profile_expiry_and_digest() {
    let grant =
        |profile_id: &str, expires_at_ms: u64, sha256: &str| contract::play::DownloadGrant {
            title: movie(27205),
            episode: None,
            profile_id: profile_id.into(),
            url: "https://cdn.example.org/granted.mp4".into(),
            total_bytes: 3,
            sha256: sha256.into(),
            expires_at_ms,
        };
    let mut store = DownloadStore::new(100);
    assert_eq!(
        store.enqueue_grant(
            "bad-profile".into(),
            grant("other", 100, &"0".repeat(64)),
            "active",
            1
        ),
        Err(DownloadError::InvalidGrant)
    );
    assert_eq!(
        store.enqueue_grant(
            "expired".into(),
            grant("active", 1, &"0".repeat(64)),
            "active",
            1
        ),
        Err(DownloadError::Expired)
    );
    assert_eq!(
        store.enqueue_grant(
            "bad-digest".into(),
            grant("active", 100, &"A".repeat(64)),
            "active",
            1
        ),
        Err(DownloadError::InvalidGrant)
    );
    let job = store
        .enqueue_grant(
            "granted".into(),
            grant("active", 100, &"0".repeat(64)),
            "active",
            1,
        )
        .unwrap();
    assert_eq!(
        job.expected_sha256(),
        Some("0000000000000000000000000000000000000000000000000000000000000000")
    );
    assert_eq!(
        store.snapshot("other-profile"),
        Err(DownloadSnapshotError::ProfileMismatch)
    );
}

#[cfg(feature = "chunk-integrity")]
#[test]
fn grant_digest_must_verify_before_completion_and_survives_snapshot() {
    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let grant = contract::play::DownloadGrant {
        title: movie(27205),
        episode: None,
        profile_id: "active".into(),
        url: "https://cdn.example.org/granted.mp4".into(),
        total_bytes: 3,
        sha256: digest.into(),
        expires_at_ms: 100,
    };
    let mut store = DownloadStore::new(100);
    store
        .enqueue_grant("granted".into(), grant, "active", 1)
        .unwrap();
    let second_grant = contract::play::DownloadGrant {
        title: movie(27205),
        episode: None,
        profile_id: "active".into(),
        url: "https://cdn.example.org/other.mp4".into(),
        total_bytes: 3,
        sha256: digest.into(),
        expires_at_ms: 100,
    };
    store
        .enqueue_grant("other".into(), second_grant, "active", 1)
        .unwrap();
    store.start("granted", 2).unwrap();
    store.advance_chunk("granted", 3, 3).unwrap();
    store.start("other", 2).unwrap();
    store.advance_chunk("other", 3, 3).unwrap();
    assert_eq!(
        store.complete("granted", 4),
        Err(DownloadError::IntegrityFailure)
    );
    let bytes = store.snapshot("active").unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("\"version\":3"));
    let mut mismatched_profile = String::from_utf8(bytes.clone()).unwrap();
    let active_profile_field = "\"profile_id\":\"active\"";
    let header_profile = mismatched_profile.find(active_profile_field).unwrap();
    mismatched_profile.replace_range(
        header_profile..header_profile + active_profile_field.len(),
        "\"profile_id\":\"other\"",
    );
    let mut wrong_profile_store = DownloadStore::new(100);
    assert_eq!(
        wrong_profile_store.restore_snapshot("other", mismatched_profile.as_bytes(), 5, |_| true),
        Err(DownloadSnapshotError::ProfileMismatch)
    );
    let mut restored = DownloadStore::new(100);
    restored
        .restore_snapshot("active", &bytes, 5, |_| true)
        .unwrap();
    restored.resume("granted", 6).unwrap();
    let mut verifier = restored.sha256_verifier("granted").unwrap();
    verifier.update(b"abc");
    assert_eq!(
        restored.verify_media_sha256("other", verifier, 7),
        Err(DownloadError::IntegrityFailure)
    );
    let mut verifier = restored.sha256_verifier("granted").unwrap();
    verifier.update(b"ab");
    assert_eq!(
        restored.verify_media_sha256("granted", verifier, 7),
        Err(DownloadError::IntegrityFailure)
    );
    let mut verifier = restored.sha256_verifier("granted").unwrap();
    verifier.update(b"abc");
    restored
        .verify_media_sha256("granted", verifier, 7)
        .unwrap();
    assert_eq!(
        restored.complete("granted", 8).unwrap().state,
        DownloadState::Completed
    );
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

fn allowed() -> RightsPolicy {
    RightsPolicy {
        downloadable: true,
        expires_at_ms: None,
    }
}

#[test]
fn snapshot_pauses_interrupted_transfers_and_reconciles_completed_files() {
    let mut source = DownloadStore::new(10_000);
    for id in ["active", "completed", "missing"] {
        source
            .enqueue(sample_req(id, 1_000, allowed()), 10)
            .unwrap();
        source.start(id, 11).unwrap();
        source.advance_subtitle_chunk(id, 0, 200, 12).unwrap();
        if id == "active" {
            source.advance_chunk(id, 250, 13).unwrap();
        } else {
            source.advance_chunk(id, 1_000, 13).unwrap();
            source.advance_subtitle_chunk(id, 1, 300, 14).unwrap();
            source.complete(id, 15).unwrap();
        }
    }
    let bytes = source.snapshot("profile-a").unwrap();
    let mut restored = DownloadStore::new(9_000);
    let mut reconciled = Vec::new();
    let cleanup = restored
        .restore_snapshot("profile-a", &bytes, 20, |job| {
            reconciled.push(job.id.clone());
            job.id != "missing"
        })
        .unwrap();
    assert_eq!(cleanup, ["missing"]);
    assert_eq!(reconciled, ["active", "completed", "missing"]);
    assert_eq!(restored.max_bytes(), 9_000);
    assert_eq!(restored.used_bytes(), 4_500);
    let active = restored.get("active").unwrap();
    assert_eq!(active.state, DownloadState::Paused);
    assert_eq!(active.downloaded_bytes, 250);
    assert_eq!(active.subtitles[0].downloaded_bytes, 200);
    assert!(restored.advance_chunk("active", 750, 21).is_err());
    restored.resume("active", 21).unwrap();
    assert_eq!(
        restored
            .advance_chunk("active", 750, 22)
            .unwrap()
            .downloaded_bytes,
        1_000
    );
    assert_eq!(
        restored.get("completed").unwrap(),
        source.get("completed").unwrap()
    );
    let missing = restored.get("missing").unwrap();
    assert_eq!(missing.state, DownloadState::Paused);
    assert_eq!(missing.downloaded_total_bytes(), 0);
    assert_eq!(missing.completed_at_ms, None);
}

#[test]
fn restore_checks_expiry_and_current_quota_before_reconciling_files() {
    let mut source = DownloadStore::new(10_000);
    source
        .enqueue(
            sample_req(
                "expiring",
                1_000,
                RightsPolicy {
                    expires_at_ms: Some(100),
                    ..allowed()
                },
            ),
            10,
        )
        .unwrap();
    source
        .enqueue(sample_req("live", 1_000, allowed()), 10)
        .unwrap();
    source
        .enqueue(sample_req("cancelled", 1_000, allowed()), 10)
        .unwrap();
    source.cancel("cancelled", 11).unwrap();
    let bytes = source.snapshot("profile-a").unwrap();
    let mut restored = DownloadStore::new(1_500);
    restored
        .enqueue(sample_req("current", 100, allowed()), 10)
        .unwrap();
    assert_eq!(
        restored.restore_snapshot("profile-a", &bytes, 99, |_| panic!("over quota")),
        Err(DownloadSnapshotError::QuotaExceeded)
    );
    assert_eq!(restored.jobs().count(), 1);
    assert!(restored.get("current").is_some());

    let cleanup = restored
        .restore_snapshot("profile-a", &bytes, 100, |job| {
            assert_eq!(job.id, "live");
            true
        })
        .unwrap();
    assert_eq!(cleanup, ["cancelled", "expiring"]);
    assert_eq!(
        restored.get("expiring").unwrap().state,
        DownloadState::Expired
    );
    assert_eq!(restored.used_bytes(), 1_500);
    assert!(restored.get("current").is_none());

    // A crash during cleanup can leave files for entries that were already terminal on disk.
    let bytes = restored.snapshot("profile-a").unwrap();
    assert_eq!(
        restored
            .restore_snapshot("profile-a", &bytes, 101, |_| true)
            .unwrap(),
        cleanup
    );
}

#[test]
fn restore_refuses_wrong_profile_version_and_invalid_jobs_without_replacement() {
    let mut store = DownloadStore::new(5_000);
    store
        .enqueue(sample_req("live", 1_000, allowed()), 10)
        .unwrap();
    let bytes = store.snapshot("profile-a").unwrap();
    assert_eq!(
        store.restore_snapshot("profile-b", &bytes, 11, |_| panic!("different profile")),
        Err(DownloadSnapshotError::ProfileMismatch)
    );
    assert_eq!(
        store.restore_snapshot(
            "profile-a",
            br#"{"version":99,"new_format":true}"#,
            11,
            |_| { panic!("unsupported version") }
        ),
        Err(DownloadSnapshotError::UnsupportedVersion(99))
    );
    assert_eq!(
        store.restore_snapshot(
            "profile-a",
            &vec![b' '; MAX_DOWNLOAD_SNAPSHOT_BYTES + 1],
            11,
            |_| panic!("oversized bytes"),
        ),
        Err(DownloadSnapshotError::TooLarge)
    );

    let snapshot: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let mut tampered = snapshot.clone();
    tampered["jobs"][0]["rights"]["downloadable"] = false.into();
    let mut incomplete = snapshot.clone();
    incomplete["jobs"][0]["state"] = "completed".into();
    incomplete["jobs"][0]["completed_at_ms"] = 11.into();
    let mut chunk_index = snapshot.clone();
    chunk_index["jobs"][0]["next_chunk_index"] = 1.into();
    let mut sidecar_overflow = snapshot.clone();
    sidecar_overflow["jobs"][0]["subtitles"][1]["downloaded_bytes"] = 301.into();
    let mut reservation_overflow = snapshot.clone();
    reservation_overflow["jobs"][0]["total_bytes"] = u64::MAX.into();
    for invalid in [
        tampered,
        incomplete,
        chunk_index,
        sidecar_overflow,
        reservation_overflow,
    ] {
        assert_eq!(
            store.restore_snapshot(
                "profile-a",
                &serde_json::to_vec(&invalid).unwrap(),
                11,
                |_| panic!("invalid job"),
            ),
            Err(DownloadSnapshotError::InvalidJob)
        );
    }
    let mut duplicate = snapshot.clone();
    duplicate["jobs"]
        .as_array_mut()
        .unwrap()
        .push(snapshot["jobs"][0].clone());
    assert_eq!(
        store.restore_snapshot(
            "profile-a",
            &serde_json::to_vec(&duplicate).unwrap(),
            11,
            |_| panic!("duplicate job"),
        ),
        Err(DownloadSnapshotError::DuplicateJob)
    );
    assert_eq!(store.snapshot("profile-a").unwrap(), bytes);
}

#[test]
fn enqueue_rejects_reservation_overflow_at_maximum_quota() {
    let mut store = DownloadStore::new(u64::MAX);
    assert_eq!(
        store.enqueue(sample_req("overflow", u64::MAX, allowed()), 10),
        Err(DownloadError::InvalidTotalBytes)
    );
    let mut full = sample_req("full", u64::MAX, allowed());
    full.subtitles.clear();
    store.enqueue(full, 11).unwrap();
    assert_eq!(
        store.enqueue(sample_req("more", 1_000, allowed()), 12),
        Err(DownloadError::BudgetExceeded {
            needed: 1_500,
            available: 0,
        })
    );
}

#[cfg(feature = "chunk-integrity")]
#[test]
fn authenticated_chunks_resume_from_the_durable_checkpoint() {
    let key = [7; 32];
    let mut request = sample_req("verified", 4, allowed());
    request.subtitles.clear();
    let mut store = DownloadStore::new(10);
    store.enqueue(request, 1).unwrap();
    let first = ChunkEnvelope::seal("verified", &key, 0, 0, [1; 16], b"ab").unwrap();
    let next = ChunkEnvelope::seal("verified", &key, 1, 2, [2; 16], b"cd").unwrap();
    store
        .verify_and_advance_chunk("verified", &first, &key, b"ab", 2)
        .unwrap();
    let bytes = store.snapshot("profile-a").unwrap();

    let mut restored = DownloadStore::new(10);
    restored
        .restore_snapshot("profile-a", &bytes, 3, |job| {
            assert_eq!(job.downloaded_bytes, 2);
            assert_eq!(job.next_chunk_index, 1);
            true
        })
        .unwrap();
    restored.resume("verified", 4).unwrap();
    assert_eq!(
        restored.verify_and_advance_chunk("verified", &first, &key, b"ab", 5),
        Err(DownloadError::IntegrityFailure)
    );
    restored
        .verify_and_advance_chunk("verified", &next, &key, b"cd", 6)
        .unwrap();
    restored.complete("verified", 7).unwrap();

    restored
        .restore_snapshot("profile-a", &bytes, 8, |_| false)
        .unwrap();
    assert_eq!(restored.get("verified").unwrap().next_chunk_index, 0);
    restored.resume("verified", 9).unwrap();
    restored
        .verify_and_advance_chunk("verified", &first, &key, b"ab", 10)
        .unwrap();
}
