//! Tests for the reusable subtitle pack runtime, bounded zip extractor, and ASS -> WebVTT converter.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use contract::finder::FinderHealth;
use contract::hello::ServiceState;
use finder_service::Failed;
use finder_service::subtitle::{
    SubtitleOffer, SubtitleProvider, SubtitleQuery, SubtitleService, SubtitleSettings, router,
};
use finder_service::subtitle_ass::{ass_to_vtt, is_ass_or_ssa};
use finder_service::subtitle_zip::{ZipError, extract_subtitle_from_zip, matches_episode_filename};
use http_body_util::BodyExt;
use tower::ServiceExt;

struct MockSubProvider {
    name: &'static str,
    prefix: &'static str,
    offers: Vec<SubtitleOffer>,
    file_bytes: Vec<u8>,
    fail_rate_limit: bool,
    calls: AtomicU32,
}

#[async_trait]
impl SubtitleProvider for MockSubProvider {
    fn name(&self) -> &str {
        self.name
    }

    fn handles_locator(&self, locator: &str) -> bool {
        locator.starts_with(self.prefix)
    }

    async fn search(&self, _: &SubtitleQuery) -> Result<Vec<SubtitleOffer>, Failed> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_rate_limit {
            return Err(Failed::rate_limited(Duration::from_secs(30)));
        }
        Ok(self.offers.clone())
    }

    async fn fetch(&self, _: &str) -> Result<Vec<u8>, Failed> {
        Ok(self.file_bytes.clone())
    }
}

fn make_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, deflate) in entries {
        let local_offset = out.len() as u32;
        let (method, payload): (u16, Vec<u8>) = if *deflate {
            let mut enc =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            enc.write_all(data).unwrap();
            (8, enc.finish().unwrap())
        } else {
            (0, data.to_vec())
        };
        let name_bytes = name.as_bytes();
        // Local file header
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // time/date
        out.extend_from_slice(&0u32.to_le_bytes()); // crc
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&payload);

        // Central directory entry
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    // EOCD
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn ass_converter_strips_override_tags_and_drawings_into_webvtt() {
    let ass = "\
[Script Info]
Title: Test Anime

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.25,0:00:04.50,Default,,0,0,0,,{\\an8\\i1}Hello,\\Nworld!
Dialogue: 0,0:00:05.00,0:00:06.00,Signs,,0,0,0,,{\\p1}m 0 0 l 100 0 100 100{\\p0}
Dialogue: 0,0:00:07.00,0:00:09.10,Default,,0,0,0,,Second, line with comma
";
    assert!(is_ass_or_ssa(ass.as_bytes()));
    let vtt = ass_to_vtt(ass);
    assert!(vtt.starts_with("WEBVTT\n\n"), "{vtt}");
    assert!(
        vtt.contains("00:00:01.250 --> 00:00:04.500\nHello,\nworld!"),
        "{vtt}"
    );
    assert!(
        vtt.contains("00:00:07.000 --> 00:00:09.100\nSecond, line with comma"),
        "{vtt}"
    );
    assert!(!vtt.contains("m 0 0 l 100"), "drawing cue leaked: {vtt}");
}

#[test]
fn bounded_zip_extracts_matching_episode_and_rejects_zip_bomb() {
    let srt1 = b"1\n00:00:01,000 --> 00:00:02,000\nEp1\n";
    let srt2 = b"1\n00:00:01,000 --> 00:00:02,000\nEp2\n";
    let zip = make_zip(&[
        ("Show.S01E01.srt", srt1, true),
        ("Show.S01E02.srt", srt2, true),
    ]);
    let (name, bytes) = extract_subtitle_from_zip(&zip, Some((1, 2)), 1024).expect("extracted");
    assert_eq!(name, "Show.S01E02.srt");
    assert_eq!(bytes, srt2);

    // Zip bomb: 2 MiB of zeros compressed to a few KiB, extracted with 1024-byte cap.
    let bomb_data = vec![b'A'; 2_000_000];
    let mut bomb_zip = make_zip(&[("bomb.srt", &bomb_data, true)]);
    // Lie in the header's uncompressed_size (set to 10) to prove streaming cap catches lying headers too.
    let cd_pos = bomb_zip
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .unwrap();
    bomb_zip[cd_pos + 24..cd_pos + 28].copy_from_slice(&10u32.to_le_bytes());
    let res = extract_subtitle_from_zip(&bomb_zip, None, 1024);
    assert_eq!(res, Err(ZipError::TooLarge));

    assert!(matches_episode_filename("Show.S01E02.1080p.srt", 1, 2));
    assert!(!matches_episode_filename("Show.S01E12.1080p.srt", 1, 2));
    assert!(!matches_episode_filename("Show.S02E02.1080p.srt", 1, 2));
}

#[tokio::test]
async fn subtitle_routes_enforce_tokens_locator_ownership_ass_conversion_and_cache() {
    let ass_payload = b"[Script Info]\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,Hi\n";
    let p1 = Arc::new(MockSubProvider {
        name: "alpha",
        prefix: "alpha://",
        offers: vec![SubtitleOffer {
            locator: "alpha://sub/1".to_owned(),
            language: "en".to_owned(),
            hearing_impaired: false,
        }],
        file_bytes: ass_payload.to_vec(),
        fail_rate_limit: false,
        calls: AtomicU32::new(0),
    });
    let p2 = Arc::new(MockSubProvider {
        name: "beta",
        prefix: "beta://",
        offers: vec![],
        file_bytes: vec![],
        fail_rate_limit: true,
        calls: AtomicU32::new(0),
    });

    // No tokens -> 503 Service Unavailable (never accepts empty Bearer!).
    let off = router(Arc::new(SubtitleService::new(
        SubtitleSettings::default(),
        vec![p1.clone()],
    )));
    let r = off
        .oneshot(
            Request::get("/v1/search?title=movie:7")
                .header(header::AUTHORIZATION, "Bearer ")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::SERVICE_UNAVAILABLE);

    let cfg = SubtitleSettings {
        tokens: vec!["old".to_owned(), "new".to_owned()],
        cache_ttl: Duration::from_secs(60),
        ..SubtitleSettings::default()
    };
    let app = router(Arc::new(SubtitleService::new(
        cfg,
        vec![p1.clone(), p2.clone()],
    )));

    // Rotating token accepted; second search served from cache.
    for token in ["old", "new"] {
        let resp = app
            .clone()
            .oneshot(
                Request::get("/v1/search?title=movie:7&name=Test&year=2024&imdb_id=tt0000007")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["files"].as_array().unwrap().len(), 1);
    }
    assert_eq!(p1.calls.load(Ordering::SeqCst), 1, "cached search");
    assert_eq!(p2.calls.load(Ordering::SeqCst), 1, "rate-limited once");

    // Unowned locator refused with 400 Bad Request (no SSRF proxy).
    let bad = app
        .clone()
        .oneshot(
            Request::get("/v1/file?locator=http://169.254.169.254/latest/meta-data")
                .header(header::AUTHORIZATION, "Bearer new")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // Owned ASS locator fetched and converted to WebVTT automatically.
    let good = app
        .clone()
        .oneshot(
            Request::get("/v1/file?locator=alpha://sub/1")
                .header(header::AUTHORIZATION, "Bearer new")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(good.status(), StatusCode::OK);
    let text = String::from_utf8(
        good.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(text.starts_with("WEBVTT\n\n"), "{text}");
    assert!(text.contains("00:00:01.000 --> 00:00:03.000\nHi"), "{text}");

    // Health endpoint reports per-slot state (alpha Ready, beta Degraded/resting) and protocol header.
    let health_resp = app
        .oneshot(Request::get("/v1/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);
    assert_eq!(
        health_resp
            .headers()
            .get(finder_service::subtitle::SUBTITLE_PROTOCOL_HEADER)
            .and_then(|v| v.to_str().ok()),
        Some(finder_service::subtitle::SUBTITLE_PROTOCOL_VERSION)
    );
    let health: FinderHealth =
        serde_json::from_slice(&health_resp.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(health.state, ServiceState::Ready);
    assert_eq!(health.slots.len(), 2);
    assert_eq!(health.slots[0].state, ServiceState::Ready);
    assert_eq!(health.slots[1].state, ServiceState::Degraded);
}

#[tokio::test]
async fn subtitle_cache_isolates_queries_with_same_title_and_different_metadata() {
    struct MetaSubProvider(AtomicU32);
    #[async_trait]
    impl SubtitleProvider for MetaSubProvider {
        fn name(&self) -> &str {
            "meta-sub"
        }
        fn handles_locator(&self, locator: &str) -> bool {
            locator.starts_with("meta://")
        }
        async fn search(&self, query: &SubtitleQuery) -> Result<Vec<SubtitleOffer>, Failed> {
            let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
            if query.imdb_id.as_deref() == Some("tt0000999") {
                return Ok(vec![SubtitleOffer {
                    locator: format!("meta://hit/{n}"),
                    language: "en".to_owned(),
                    hearing_impaired: false,
                }]);
            }
            Ok(Vec::new())
        }
        async fn fetch(&self, _: &str) -> Result<Vec<u8>, Failed> {
            Ok(Vec::new())
        }
    }

    let prov = Arc::new(MetaSubProvider(AtomicU32::new(0)));
    let cfg = SubtitleSettings {
        cache_ttl: Duration::from_secs(60),
        negative_cache_ttl: Duration::from_secs(60),
        ..SubtitleSettings::default()
    };
    let svc = SubtitleService::new(cfg, vec![prov.clone()]);
    let title = contract::TitleKey::parse("movie:555").unwrap();

    // Cached miss for (title, name="Wrong") must NOT poison lookup for (title, imdb_id="tt0000999").
    let q_miss = SubtitleQuery {
        title,
        episode: None,
        name: Some("Wrong Film".to_owned()),
        year: Some(2020),
        imdb_id: Some("tt0000111".to_owned()),
        original_language: Some("en".to_owned()),
    };
    assert!(svc.search(&q_miss).await.is_empty());
    assert!(svc.search(&q_miss).await.is_empty());
    assert_eq!(prov.0.load(Ordering::SeqCst), 1, "negative cache hit");

    let q_hit = SubtitleQuery {
        imdb_id: Some("tt0000999".to_owned()),
        ..q_miss.clone()
    };
    let res = svc.search(&q_hit).await;
    assert_eq!(res.len(), 1);
    assert_eq!(
        prov.0.load(Ordering::SeqCst),
        2,
        "different imdb_id missed cache"
    );

    // Different name / year / original_language also miss cache independently.
    let q_diff_name = SubtitleQuery {
        name: Some("Another Film".to_owned()),
        ..q_hit.clone()
    };
    assert_eq!(svc.search(&q_diff_name).await.len(), 1);
    assert_eq!(prov.0.load(Ordering::SeqCst), 3);

    let q_diff_year = SubtitleQuery {
        year: Some(2021),
        ..q_hit.clone()
    };
    assert_eq!(svc.search(&q_diff_year).await.len(), 1);
    assert_eq!(prov.0.load(Ordering::SeqCst), 4);

    let q_diff_lang = SubtitleQuery {
        original_language: Some("de".to_owned()),
        ..q_hit.clone()
    };
    assert_eq!(svc.search(&q_diff_lang).await.len(), 1);
    assert_eq!(prov.0.load(Ordering::SeqCst), 5);
}
