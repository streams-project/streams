//! Dual-speak `application/x-protobuf` + `application/json` tests for `finder-service`.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use contract::finder::{
    CacheScope, FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource,
};
use contract::hello::ServiceState;
use contract::play::AttemptKind;
use contract::{TitleKey, TitleKind};
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use finder_service::{
    FINDER_PROTOCOL_HEADER, FINDER_PROTOCOL_VERSION, Failed, Finder, Provider, Settings, router,
};
use tower::ServiceExt;

struct StubProvider;

#[async_trait]
impl Provider for StubProvider {
    fn name(&self) -> &str {
        "stub"
    }

    async fn find(&self, _request: &FindRequest) -> Result<Vec<FoundSource>, Failed> {
        Ok(vec![FoundSource {
            url: String::from("https://films.example/open.m3u8"),
            kind: AttemptKind::Hls,
            group: String::from("open"),
            headers: BTreeMap::new(),
            verified: true,
            container: Some(String::from("ts")),
            height: Some(1080),
            audio: vec![String::from("en")],
            key_system: None,
            ttl_s: Some(86_400),
            cache_scope: Some(CacheScope::Shared),
        }])
    }
}

fn app() -> axum::Router {
    let settings = Settings {
        build: String::from("finder-test"),
        tokens: vec![String::from("tok-secret")],
        ..Settings::default()
    };
    router(Arc::new(Finder::new(
        settings,
        vec![Arc::new(StubProvider)],
    )))
}

#[tokio::test]
async fn finder_service_dual_speaks_protobuf_and_json() {
    let req_val = FindRequest {
        title: TitleKey::new(TitleKind::Movie, 550).unwrap(),
        episode: None,
        name: String::from("Sample Film"),
        year: Some(2024),
        budget_ms: 2_000,
        imdb_id: None,
        original_language: None,
        is_anime: None,
        other_names: Vec::new(),
        runtime_min: None,
    };

    // 1. Protobuf request + Accept: protobuf -> protobuf FindAnswer with cache metadata preserved.
    let proto_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/find")
        .header(header::AUTHORIZATION, "Bearer tok-secret")
        .header(header::CONTENT_TYPE, PROTOBUF_MEDIA_TYPE)
        .header(header::ACCEPT, PROTOBUF_MEDIA_TYPE)
        .body(Body::from(
            req_val.encode_proto().expect("encode FindRequest"),
        ))
        .unwrap();
    let proto_res = app().oneshot(proto_req).await.unwrap();
    assert_eq!(proto_res.status(), StatusCode::OK);
    assert_eq!(
        proto_res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some(PROTOBUF_MEDIA_TYPE)
    );
    assert_eq!(
        proto_res
            .headers()
            .get(FINDER_PROTOCOL_HEADER)
            .and_then(|v| v.to_str().ok()),
        Some(FINDER_PROTOCOL_VERSION)
    );
    let proto_bytes = to_bytes(proto_res.into_body(), usize::MAX).await.unwrap();
    let answer = FindAnswer::decode_proto(&proto_bytes).expect("decode FindAnswer");
    assert_eq!(answer.outcome, FindOutcome::Found);
    assert_eq!(answer.sources.len(), 1);
    assert_eq!(answer.sources[0].ttl_s, Some(86_400));
    assert_eq!(answer.sources[0].cache_scope, Some(CacheScope::Shared));

    // 2. JSON request is refused with 415 Unsupported Media Type (decision 82, D7).
    let json_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/find")
        .header(header::AUTHORIZATION, "Bearer tok-secret")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&req_val).unwrap()))
        .unwrap();
    let json_res = app().oneshot(json_req).await.unwrap();
    assert_eq!(json_res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 3. /v1/health always returns protobuf even without Accept.
    let health_req = Request::builder()
        .method(Method::GET)
        .uri("/v1/health")
        .body(Body::empty())
        .unwrap();
    let health_res = app().oneshot(health_req).await.unwrap();
    assert_eq!(health_res.status(), StatusCode::OK);
    assert_eq!(
        health_res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some(PROTOBUF_MEDIA_TYPE)
    );
    assert_eq!(
        health_res
            .headers()
            .get(FINDER_PROTOCOL_HEADER)
            .and_then(|v| v.to_str().ok()),
        Some(FINDER_PROTOCOL_VERSION)
    );
    let health_bytes = to_bytes(health_res.into_body(), usize::MAX).await.unwrap();
    let health = FinderHealth::decode_proto(&health_bytes).expect("proto FinderHealth");
    assert_eq!(health.build, "finder-test");
    assert_eq!(health.state, ServiceState::Ready);

    // 4. Malformed protobuf body returns 400 Bad Request.
    let bad_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/find")
        .header(header::AUTHORIZATION, "Bearer tok-secret")
        .header(header::CONTENT_TYPE, PROTOBUF_MEDIA_TYPE)
        .header(header::ACCEPT, PROTOBUF_MEDIA_TYPE)
        .body(Body::from(vec![0xff, 0xff, 0xff]))
        .unwrap();
    let bad_res = app().oneshot(bad_req).await.unwrap();
    assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);
}
