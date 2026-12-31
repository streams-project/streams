//! The manifest gate on the generated sample.

use server_catalog::manifest::{DatasetManifest, ManifestError, role};
use server_catalog::sample::{
    KIDS_CHANNELS_FILE, SAMPLE_DIMS, SAMPLE_KIDS_CHANNELS, sample_titles, sample_trust,
    sign_sample, special, write_sample,
};
use server_catalog::{DataSet, DataSlot, DataTrust, SwapError, item_key};

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("manifest_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Change the manifest and sign it again, as a data builder writing a new set would. A test that
/// means to break the signature edits the file itself.
fn rewrite(path: &std::path::Path, change: impl FnOnce(&mut DatasetManifest)) {
    let (mut manifest, _) = DatasetManifest::read(path).unwrap();
    change(&mut manifest);
    std::fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    sign_sample(path);
}

#[test]
fn h63_the_sample_loads_through_its_manifest() {
    let manifest = write_sample(&folder("good"));
    let set = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert_eq!(set.catalog.len(), sample_titles().len());
    assert_eq!(set.dims(), SAMPLE_DIMS);
    assert!(set.dropped.is_empty());
    assert_eq!(set.data_hash.len(), 64);
    let film = &set.catalog[&item_key("movie", special::SHARED_ID)];
    let series = &set.catalog[&item_key("tv", special::SHARED_ID)];
    assert_eq!(
        (film.title.as_str(), series.title.as_str()),
        ("Twin Film", "Twin Series")
    );
}

#[test]
fn h64_a_wrong_file_swap_is_refused() {
    let dir = folder("swap");
    let manifest = write_sample(&dir);
    let mut bytes = std::fs::read(dir.join("vectors.bin")).unwrap();
    bytes[0] ^= 1;
    std::fs::write(dir.join("vectors.bin"), bytes).unwrap();
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::WrongHash(_)))
    ));
}

#[test]
fn s219_a_copy_keeps_working_because_hashes_decide_and_not_file_times() {
    let dir = folder("copy");
    let manifest = write_sample(&dir);
    let copy = folder("copy_target");
    std::fs::create_dir_all(&copy).unwrap();
    for name in [
        "catalog.db",
        "vectors.bin",
        "vectors.keys",
        "profiles.jsonl",
        KIDS_CHANNELS_FILE,
        "manifest.json",
        // a copied set carries its signature, or the copy cannot be checked
        "manifest.sig",
    ] {
        std::fs::copy(dir.join(name), copy.join(name)).unwrap();
    }
    assert!(manifest.exists());
    assert!(DataSet::load(&copy.join("manifest.json"), &sample_trust()).is_ok());
}

#[test]
fn h63_a_row_count_that_does_not_fit_the_vectors_is_refused() {
    let dir = folder("shape");
    let manifest = write_sample(&dir);
    rewrite(&manifest, |m| m.row_count += 1);
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::WrongShape(..)))
    ));
}

#[test]
fn h63_an_unknown_schema_and_a_missing_role_are_refused() {
    let dir = folder("schema");
    let manifest = write_sample(&dir);
    rewrite(&manifest, |m| m.schema_version = 99);
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::Schema(99)))
    ));
    let dir = folder("role");
    let manifest = write_sample(&dir);
    rewrite(&manifest, |m| {
        m.files.remove(role::VECTOR_KEYS);
    });
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::MissingRole(_)))
    ));
}

#[test]
fn h69_a_bad_optional_file_is_left_out_and_the_set_loads() {
    let dir = folder("optional");
    let manifest = write_sample(&dir);
    std::fs::write(dir.join("profiles.jsonl"), "changed").unwrap();
    let set = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert_eq!(set.dropped.len(), 1);
    assert!(set.files.get(role::PROFILES).is_none());
    assert!(!set.profiles.has_profiles());
}

/// The children's channel names come from the set and from nowhere else. A set that names no such
/// file keeps the rest of the rule and says the channel clause is off; a set whose copy was
/// tampered with is refused outright, because the builder marks the file required.
#[test]
fn h69_a_set_that_names_no_children_channels_loads_with_that_clause_off() {
    let manifest = write_sample(&folder("channels"));
    let set = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert_eq!(set.kids_channels.len(), SAMPLE_KIDS_CHANNELS.len());
    assert!(set.kids_channels.holds(SAMPLE_KIDS_CHANNELS[0]));

    let manifest = write_sample(&folder("channels_absent"));
    rewrite(&manifest, |m| {
        m.files.remove(role::KIDS_CHANNELS);
    });
    let set = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert!(set.kids_channels.is_empty());
    assert!(
        set.dropped.contains(&role::KIDS_CHANNELS.to_owned()),
        "the loss is named: {:?}",
        set.dropped
    );

    let dir = folder("channels_changed");
    let manifest = write_sample(&dir);
    std::fs::write(dir.join(KIDS_CHANNELS_FILE), "[]").unwrap();
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(
            ManifestError::WrongSize(_) | ManifestError::WrongHash(_)
        ))
    ));
}

#[test]
fn s151_a_refused_reload_keeps_the_last_good_set() {
    let dir = folder("reload");
    let manifest = write_sample(&dir);
    let slot = DataSlot::open(&manifest, sample_trust()).unwrap();
    assert!(!slot.reload(|_| {}).unwrap());
    let hash = slot.load().data_hash.clone();
    rewrite(&manifest, |m| m.dataset_version = String::from("sample-2"));
    std::fs::write(dir.join("vectors.keys"), [0u8; 4]).unwrap();
    assert!(slot.reload(|_| {}).is_err());
    assert_eq!(slot.load().data_hash, hash);
    assert_eq!(slot.load().manifest.dataset_version, "sample-1");
}

#[test]
fn s151_h62_a_set_built_before_the_one_in_service_is_refused() {
    let dir = folder("older");
    let manifest = write_sample(&dir);
    let slot = DataSlot::open(&manifest, sample_trust()).unwrap();
    let hash = slot.load().data_hash.clone();
    let built = slot.load().manifest.built_at_ms;
    // an earlier set, signed as a data builder would sign it, installed at the same path
    rewrite(&manifest, |m| {
        m.dataset_version = String::from("sample-0");
        m.built_at_ms = built - 1;
    });
    assert!(matches!(slot.reload(|_| {}), Err(SwapError::Older { .. })));
    assert_eq!(slot.load().data_hash, hash);
    assert_eq!(slot.load().manifest.dataset_version, "sample-1");
    // The same build time is a new manifest around the same export, so that set still goes in.
    rewrite(&manifest, |m| {
        m.dataset_version = String::from("sample-2");
        m.built_at_ms = built;
    });
    assert!(slot.reload(|_| {}).unwrap());
    assert_eq!(slot.load().manifest.dataset_version, "sample-2");
}

#[test]
fn s142_s138_the_index_opens_only_on_its_own_data_set() {
    let dir = folder("index");
    let manifest = write_sample(&dir);
    let set = DataSet::load(&manifest, &sample_trust()).unwrap();
    let path = dir.join("nearest.index");
    assert!(!set.open_index(&path), "no index yet");
    let row = set.vectors.get_f32(0);
    let exact = set.nearest(&row, 5);
    set.build_index(&path).unwrap();
    assert_eq!(
        set.index.load().as_ref().map(|i| i.len()),
        Some(set.catalog.len())
    );
    let by_index = set.nearest(&row, 5);
    // the index is approximate, so the two paths share what they find, not every place
    let own = set.vectors.ids[0];
    for found in [&exact, &by_index] {
        assert!(found.iter().any(|hit| hit.0 == own), "a title finds itself");
        assert!(
            found.windows(2).all(|pair| pair[0].1 >= pair[1].1),
            "both rank by one score"
        );
    }
    // Another data set, same files: the stamp names the old manifest hash.
    rewrite(&manifest, |m| m.dataset_version = String::from("sample-2"));
    let other = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert!(!other.open_index(&path));
    let reopened = DataSet::load(&manifest, &sample_trust()).unwrap();
    reopened.build_index(&path).unwrap();
    assert!(reopened.open_index(&path));
    // A damaged index file no longer matches its stamp.
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    let fresh = DataSet::load(&manifest, &sample_trust()).unwrap();
    assert!(!fresh.open_index(&path));
}

#[test]
fn h70_a_catalogue_with_no_text_index_is_refused_at_load() {
    let dir = folder("no_text_index");
    let manifest = write_sample(&dir);
    let db = dir.join("catalog.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("DROP TABLE catalog_fts;").unwrap();
    drop(conn);
    rewrite(&manifest, |m| {
        let entry = m.files.get_mut(server_catalog::role::CATALOG).unwrap();
        entry.sha256 = server_catalog::manifest::sha256_file(&db).unwrap();
        entry.bytes = std::fs::metadata(&db).unwrap().len();
    });
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Load(_))
    ));
}

#[test]
fn s151_the_sample_reads_its_seeds_events_and_fresh_list() {
    let dir = folder("extras");
    let set = DataSet::load(&write_sample(&dir), &sample_trust()).unwrap();
    assert_eq!(set.seeds.seeds.len(), 12);
    assert!(!set.fresh.items.is_empty());
    assert_eq!(set.events.all().len(), 2);
    assert!(set.dropped.is_empty());
}

fn signed(dir: &std::path::Path, manifest: &std::path::Path, key: &ed25519_dalek::SigningKey) {
    use base64::Engine;
    use ed25519_dalek::Signer;
    let signature = key.sign(&std::fs::read(manifest).unwrap());
    let text = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    let body = serde_json::json!({ "algorithm": "ed25519", "key_id": "x", "signature": text });
    std::fs::write(dir.join("manifest.sig"), body.to_string()).unwrap();
}

#[test]
fn h63_h64_tmc6_a_held_key_refuses_an_unsigned_or_wrongly_signed_set() {
    let dir = folder("signed");
    let manifest = write_sample(&dir);
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let trust = DataTrust::from_keys(vec![key.verifying_key().to_bytes()]);
    std::fs::remove_file(dir.join("manifest.sig")).unwrap();
    assert!(matches!(
        DataSet::load(&manifest, &trust),
        Err(SwapError::Manifest(ManifestError::Signature))
    ));
    signed(&dir, &manifest, &key);
    assert!(DataSet::load(&manifest, &trust).is_ok());
    let other = ed25519_dalek::SigningKey::from_bytes(&[8; 32]);
    signed(&dir, &manifest, &other);
    assert!(DataSet::load(&manifest, &trust).is_err());
    signed(&dir, &manifest, &key);
    let text = std::fs::read(&manifest).unwrap();
    std::fs::write(&manifest, [text.as_slice(), b" "].concat()).unwrap();
    assert!(
        DataSet::load(&manifest, &trust).is_err(),
        "the signature covers the bytes"
    );
}

#[test]
fn h63_h64_with_no_key_every_set_is_refused_and_the_last_good_one_keeps_serving() {
    let dir = folder("no_keys");
    let manifest = write_sample(&dir);
    // The sample is signed, so only the missing key can refuse it.
    assert!(dir.join("manifest.sig").exists());
    assert!(DataSet::load(&manifest, &sample_trust()).is_ok());
    for empty in [DataTrust::default(), DataTrust::from_keys(Vec::new())] {
        assert!(
            matches!(
                DataSet::load(&manifest, &empty),
                Err(SwapError::Manifest(ManifestError::NoKeys))
            ),
            "a trust with no key must refuse a set, signed or not"
        );
    }
    assert!(matches!(
        DataSlot::open(&manifest, DataTrust::default()),
        Err(SwapError::Manifest(ManifestError::NoKeys))
    ));
    assert_eq!(
        DataTrust::from_key_files(&[]),
        Err(ManifestError::NoKeys),
        "an unset DATA_PUBLIC_KEYS holds no key"
    );
    // A set that loses its signature is refused on reload, and the set in use stays.
    let slot = DataSlot::open(&manifest, sample_trust()).unwrap();
    let hash = slot.load().data_hash.clone();
    rewrite(&manifest, |m| m.dataset_version = String::from("sample-2"));
    std::fs::remove_file(dir.join("manifest.sig")).unwrap();
    assert!(matches!(
        slot.reload(|_| {}),
        Err(SwapError::Manifest(ManifestError::Signature))
    ));
    assert_eq!(slot.load().data_hash, hash);
    assert_eq!(slot.load().manifest.dataset_version, "sample-1");
}

#[test]
fn h63_h64_tmc6_a_pem_public_key_reads() {
    let key = ed25519_dalek::SigningKey::from_bytes(&[9; 32]);
    use base64::Engine;
    let mut der = vec![
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    der.extend_from_slice(&key.verifying_key().to_bytes());
    let body = base64::engine::general_purpose::STANDARD.encode(der);
    let pem = format!("-----BEGIN PUBLIC KEY-----\n{body}\n-----END PUBLIC KEY-----\n");
    assert_eq!(
        DataTrust::from_pem(&[pem]).unwrap(),
        DataTrust::from_keys(vec![key.verifying_key().to_bytes()])
    );
}

#[test]
fn h63_a_key_scheme_or_a_path_outside_the_set_is_refused() {
    let dir = folder("scheme");
    let manifest = write_sample(&dir);
    rewrite(&manifest, |m| m.key_scheme = String::from("other"));
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::KeyScheme(_)))
    ));
    let dir = folder("outside");
    let manifest = write_sample(&dir);
    rewrite(&manifest, |m| {
        m.files.get_mut(role::FRESH).unwrap().path = String::from("../secret");
    });
    assert!(matches!(
        DataSet::load(&manifest, &sample_trust()),
        Err(SwapError::Manifest(ManifestError::OutsideSet(_)))
    ));
}

#[test]
fn h65_a_failing_index_search_is_counted_and_the_exact_scan_answers_with_the_same_ranking() {
    let dir = folder("failing");
    let set = DataSet::load(&write_sample(&dir), &sample_trust()).unwrap();
    set.build_index(&dir.join("nearest.index")).unwrap();
    assert!(set.index_healthy());
    let wrong_width = vec![0.5f32; SAMPLE_DIMS + 1];
    let found = set.nearest(&wrong_width, 3);
    assert_eq!(found.len(), 3);
    assert!(
        !set.index_healthy(),
        "a broken index does not pass for ready"
    );
}

#[test]
fn scoped_neighbours_rank_only_eligible_vectors_by_final_score() {
    let manifest = write_sample(&folder("scoped-neighbours"));
    let mut set = DataSet::load(&manifest, &sample_trust()).unwrap();
    let mut keys: Vec<_> = set.catalog.keys().copied().collect();
    keys.sort_unstable();
    let [first, second, excluded, zero] = [keys[0], keys[1], keys[2], keys[3]];
    set.vectors = std::sync::Arc::new(server_catalog::vectors::VectorStore::from_parts(
        [0.25, 0.0, 0.75, 0.0, 1.0, 0.0, 0.0, 0.0]
            .into_iter()
            .map(half::f16::from_f32)
            .collect(),
        vec![first, second, excluded, zero],
        2,
    ));
    let query = [1.0, 0.0];
    let mut expected = vec![
        (
            first,
            server_catalog::quality::rerank_score(0.25, set.catalog[&first].popularity),
        ),
        (
            second,
            server_catalog::quality::rerank_score(0.75, set.catalog[&second].popularity),
        ),
    ];
    expected.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let scope = set.scope_neighbours([second, zero, first], 2).unwrap();
    assert_eq!(scope.top(&query, 1), vec![expected[0].0]);
    assert_eq!(
        scope.top(&query, 4),
        expected.into_iter().map(|(key, _)| key).collect::<Vec<_>>()
    );
    assert!(scope.top(&query, 0).is_empty());
    assert!(scope.top(&[0.0], 10).is_empty());
    assert!(set.scope_neighbours([first, second], 1).is_none());
    assert!(set.scope_neighbours([first], 0).is_none());
    assert!(
        set.scope_neighbours([], 2)
            .unwrap()
            .top(&query, 10)
            .is_empty()
    );
}

#[test]
fn fixed_taxonomy_rows_reuse_index_results_and_rebuild_a_corrupt_sidecar() {
    use server_catalog::TAXONOMY_PREFIX_DEPTH;
    use server_catalog::taxonomy::{TaxonomyEntry, TaxonomyStore};

    let dir = folder("fixed_rows");
    let manifest = write_sample(&dir);
    let index_path = dir.join("semantic.usearch");
    let sidecar = dir.join("semantic.usearch.rows");
    let load = |row: usize| {
        let mut set = DataSet::load(&manifest, &sample_trust()).unwrap();
        let make_entry = |row| TaxonomyEntry {
            title: format!("Entry {row}"),
            media_type: "both".into(),
            kind: "theme".into(),
            season: None,
            keywords: Vec::new(),
            lgbtq_central: false,
            event: String::new(),
            vibe_query: String::new(),
            embedding: set.vectors.get_f32(row),
            centered: Vec::new(),
        };
        let adult = TaxonomyStore::from_raw(vec![make_entry(row)]);
        let kids = TaxonomyStore::from_raw(vec![make_entry(row + 1)]);
        set.taxonomy = adult;
        set.kids_taxonomy = kids;
        set
    };

    let first = load(0);
    let cold = first.taxonomy_candidates(&first.taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
    let next_cold = first.taxonomy_candidates(&first.taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
    assert!(!std::sync::Arc::ptr_eq(&cold, &next_cold));
    first.build_index(&index_path).unwrap();
    let assert_rows = |set: &DataSet| {
        for taxonomy in [&set.taxonomy, &set.kids_taxonomy] {
            let expected = set
                .nearest(&taxonomy.entries[0].embedding, TAXONOMY_PREFIX_DEPTH)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>();
            let one = set.taxonomy_candidates(taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
            let two = set.taxonomy_candidates(taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
            assert!(!expected.is_empty());
            assert_eq!(&*one, expected);
            assert!(std::sync::Arc::ptr_eq(&one, &two));
            let depth = 7;
            let other: Vec<_> = set
                .nearest(&taxonomy.entries[0].embedding, depth)
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            assert_eq!(&*set.taxonomy_candidates(taxonomy, 0, depth), other);
        }
    };
    assert_rows(&first);
    let bytes = std::fs::read(&sidecar).unwrap();
    // Give the artifact an unmistakably old timestamp so a rewrite cannot
    // pass this check on a filesystem with coarse timestamp precision.
    std::fs::OpenOptions::new()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000))
        .unwrap();
    let modified = std::fs::metadata(&sidecar).unwrap().modified().unwrap();
    let reopened = load(0);
    assert!(reopened.open_index(&index_path));
    assert_rows(&reopened);
    let still_modified = std::fs::metadata(&sidecar).unwrap().modified().unwrap();
    assert_eq!(
        still_modified, modified,
        "the sidecar was reopened without rewriting"
    );

    let mut corrupt = bytes.clone();
    *corrupt.last_mut().unwrap() ^= 1;
    std::fs::write(&sidecar, corrupt).unwrap();
    let repaired = load(0);
    assert!(repaired.open_index(&index_path));
    assert_rows(&repaired);
    assert_eq!(std::fs::read(&sidecar).unwrap(), bytes);

    // A new row vocabulary of the same shape cannot reuse a previous sidecar.
    let changed = load(2);
    assert!(changed.open_index(&index_path));
    assert_rows(&changed);
    assert_ne!(std::fs::read(&sidecar).unwrap()[8..40], bytes[8..40]);

    let cached = changed.taxonomy_candidates(&changed.taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
    changed.index.store(None);
    let fallback = changed.taxonomy_candidates(&changed.taxonomy, 0, TAXONOMY_PREFIX_DEPTH);
    assert!(!std::sync::Arc::ptr_eq(&cached, &fallback));
}

#[test]
#[ignore = "synthetic timing experiment"]
fn replay_fixed_taxonomy_workload() {
    use std::hint::black_box;
    use std::time::Instant;

    use server_catalog::TAXONOMY_PREFIX_DEPTH;
    use server_catalog::taxonomy::{TaxonomyEntry, TaxonomyStore};

    let dir = folder("fixed_row_replay");
    let manifest = write_sample(&dir);
    let index_path = dir.join("semantic.usearch");
    let load = || {
        let mut set = DataSet::load(&manifest, &sample_trust()).unwrap();
        set.kids_taxonomy = TaxonomyStore::from_raw(
            (0..64)
                .map(|row| TaxonomyEntry {
                    title: format!("Entry {row}"),
                    media_type: "both".into(),
                    kind: "theme".into(),
                    season: None,
                    keywords: Vec::new(),
                    lgbtq_central: false,
                    event: String::new(),
                    vibe_query: String::new(),
                    embedding: set.vectors.get_f32(row),
                    centered: Vec::new(),
                })
                .collect(),
        );
        set
    };
    let initial = load();
    let started = Instant::now();
    initial.build_index(&index_path).unwrap();
    let build_with_rows = started.elapsed();
    let rows_bytes = std::fs::metadata(dir.join("semantic.usearch.rows"))
        .unwrap()
        .len();

    let opened = load();
    let started = Instant::now();
    assert!(opened.open_index(&index_path));
    let reopen_with_rows = started.elapsed();

    let queries = 4096;
    let mut baseline = Vec::new();
    let mut compiled = Vec::new();
    let live_filter = |key: u32, visit: u32| (key ^ visit).is_multiple_of(3);
    for _ in 0..3 {
        let started = Instant::now();
        let mut expected = 0;
        for n in 0..queries {
            let row = n as usize % opened.kids_taxonomy.entries.len();
            for (key, _) in opened.nearest(
                &opened.kids_taxonomy.entries[row].embedding,
                TAXONOMY_PREFIX_DEPTH,
            ) {
                if live_filter(key, n) {
                    expected += u64::from(key);
                }
            }
        }
        baseline.push(started.elapsed());
        let started = Instant::now();
        let mut actual = 0;
        for n in 0..queries {
            let row = n as usize % opened.kids_taxonomy.entries.len();
            for &key in opened
                .taxonomy_candidates(&opened.kids_taxonomy, row, TAXONOMY_PREFIX_DEPTH)
                .iter()
            {
                if live_filter(key, n) {
                    actual += u64::from(key);
                }
            }
        }
        compiled.push(started.elapsed());
        assert_eq!(black_box(actual), black_box(expected));
    }
    baseline.sort();
    compiled.sort();
    eprintln!(
        "{} vectors, {} fixed queries, {queries} request queries per trial, {rows_bytes} sidecar bytes; build with rows {build_with_rows:?}, reopen {reopen_with_rows:?}, runtime medians {:?} vs {:?}",
        opened.vectors.n_vecs,
        opened.kids_taxonomy.entries.len(),
        baseline[1],
        compiled[1],
    );
}
