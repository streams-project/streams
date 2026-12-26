//! Dual-speak `application/x-protobuf` + `application/json` route, error, ETag/`Vary: Accept`,
//! refusal, and concurrent mixed-codec stress tests.
#![allow(clippy::disallowed_types)] // a test reads answers as a client does

mod common;

use axum::http::{Method, StatusCode, header};
use common::{call, get, harness, harness_with_auth};
use contract::account::{
    AccountExport, Done, PasswordSignIn, ProfileEnter, ProfileEntered, ProfileList, SignUp,
    SignedIn,
};
use contract::command::{Changes, Command, CommandAnswer, CommandBatch, CommandOp};
use contract::error::{ErrorBody, ErrorCode};
use contract::hello::{Hello, LanguageList, Ready, Strings};
use contract::notification::Notifications;
use contract::play::PlayRequest;
use contract::screen::{Nav, Screen};
use contract::{TitleKey, TitleKind};
use contract_proto::contract as p;
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use contract_proto::prost::Message as _;

fn content_type(headers: &axum::http::HeaderMap) -> &str {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

fn vary_has_accept(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get_all(header::VARY)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|val| {
            val.split(',')
                .any(|part| part.trim().eq_ignore_ascii_case("accept"))
        })
}

#[tokio::test]
async fn hello_ready_languages_and_strings_dual_speak_identically() {
    let strings_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../strings")
        .to_string_lossy()
        .into_owned();
    let server = harness(&[
        ("BRAND_NAME", "Proto Test"),
        ("SUPPORT_EMAIL", "help@proto.example"),
        ("STRINGS_DIR", &strings_dir),
    ]);

    // /v1/hello
    let json_res = get("/v1/hello").no_version().on(&server.state).await;
    let proto_res = get("/v1/hello")
        .no_version()
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(json_res.status, StatusCode::OK);
    assert_eq!(proto_res.status, StatusCode::OK);
    assert_eq!(content_type(&json_res.headers), "application/json");
    assert_eq!(content_type(&proto_res.headers), PROTOBUF_MEDIA_TYPE);
    assert!(
        vary_has_accept(&json_res.headers),
        "JSON response must set Vary: Accept"
    );
    assert!(
        vary_has_accept(&proto_res.headers),
        "protobuf response must set Vary: Accept"
    );
    let hello_json: Hello = serde_json::from_slice(&json_res.bytes).expect("json Hello");
    let hello_proto = Hello::decode_proto(&proto_res.bytes).expect("proto Hello");
    assert_eq!(hello_proto, hello_json);
    assert!(
        proto_res.bytes.len() < json_res.bytes.len(),
        "protobuf Hello ({}) should be smaller than JSON ({})",
        proto_res.bytes.len(),
        json_res.bytes.len()
    );

    // /v1/ready
    let ready_json: Ready =
        serde_json::from_slice(&get("/v1/ready").no_version().on(&server.state).await.bytes)
            .expect("json Ready");
    let ready_proto_res = get("/v1/ready")
        .no_version()
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(content_type(&ready_proto_res.headers), PROTOBUF_MEDIA_TYPE);
    let ready_proto = Ready::decode_proto(&ready_proto_res.bytes).expect("proto Ready");
    assert_eq!(ready_proto, ready_json);

    // /v1/languages
    let langs_json: LanguageList =
        serde_json::from_slice(&get("/v1/languages").on(&server.state).await.bytes)
            .expect("json LanguageList");
    let langs_proto_res = get("/v1/languages")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(content_type(&langs_proto_res.headers), PROTOBUF_MEDIA_TYPE);
    let langs_proto =
        LanguageList::decode_proto(&langs_proto_res.bytes).expect("proto LanguageList");
    assert_eq!(langs_proto, langs_json);

    // /v1/strings/en
    let str_json: Strings =
        serde_json::from_slice(&get("/v1/strings/en").on(&server.state).await.bytes)
            .expect("json Strings");
    let str_proto_res = get("/v1/strings/en")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(content_type(&str_proto_res.headers), PROTOBUF_MEDIA_TYPE);
    let str_proto = Strings::decode_proto(&str_proto_res.bytes).expect("proto Strings");
    assert_eq!(str_proto, str_json);
}

#[tokio::test]
async fn etag_and_vary_isolate_json_and_protobuf_representations() {
    let server = harness(&[]);

    let json_first = get("/v1/hello").on(&server.state).await;
    let proto_first = get("/v1/hello")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    let json_tag = json_first.headers[header::ETAG]
        .to_str()
        .unwrap()
        .to_owned();
    let proto_tag = proto_first.headers[header::ETAG]
        .to_str()
        .unwrap()
        .to_owned();
    assert_ne!(json_tag, proto_tag, "JSON and protobuf ETags must differ");

    // Same representation + same ETag -> 304 Not Modified.
    let json_304 = get("/v1/hello")
        .header("if-none-match", &json_tag)
        .on(&server.state)
        .await;
    assert_eq!(json_304.status, StatusCode::NOT_MODIFIED);

    let proto_304 = get("/v1/hello")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .header("if-none-match", &proto_tag)
        .on(&server.state)
        .await;
    assert_eq!(proto_304.status, StatusCode::NOT_MODIFIED);

    // Cross-representation ETag must NOT trigger 304.
    let proto_with_json_tag = get("/v1/hello")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .header("if-none-match", &json_tag)
        .on(&server.state)
        .await;
    assert_eq!(proto_with_json_tag.status, StatusCode::OK);
    assert_eq!(
        content_type(&proto_with_json_tag.headers),
        PROTOBUF_MEDIA_TYPE
    );
    Hello::decode_proto(&proto_with_json_tag.bytes).expect("valid protobuf Hello");

    let json_with_proto_tag = get("/v1/hello")
        .header("if-none-match", &proto_tag)
        .on(&server.state)
        .await;
    assert_eq!(json_with_proto_tag.status, StatusCode::OK);
    assert_eq!(
        content_type(&json_with_proto_tag.headers),
        "application/json"
    );
}

#[tokio::test]
async fn auth_profiles_screens_commands_changes_and_export_round_trip_in_protobuf() {
    let server = harness_with_auth(&[]);

    // 1. Sign up purely in protobuf.
    let signup = SignUp {
        email: String::from("proto@example.test"),
        password: String::from("a-very-strong-password"),
        first_name: String::from("Ada"),
        last_name: String::from("Proto"),
    };
    let signed_up = call(Method::POST, "/v1/auth/signup")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(signup.encode_proto().expect("encode SignUp"))
        .on(&server.state)
        .await;
    assert_eq!(signed_up.status, StatusCode::OK);
    assert_eq!(content_type(&signed_up.headers), PROTOBUF_MEDIA_TYPE);
    assert!(
        Done::decode_proto(&signed_up.bytes)
            .expect("decode Done")
            .done
    );

    // 2. Sign in with password purely in protobuf.
    let signin = PasswordSignIn {
        email: String::from("proto@example.test"),
        password: String::from("a-very-strong-password"),
    };
    let signed_in_res = call(Method::POST, "/v1/auth/password")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(signin.encode_proto().expect("encode PasswordSignIn"))
        .on(&server.state)
        .await;
    assert_eq!(signed_in_res.status, StatusCode::OK);
    let signed_in = SignedIn::decode_proto(&signed_in_res.bytes).expect("decode SignedIn");
    let token = signed_in.access_token;

    // 3. List profiles in protobuf and enter main profile in protobuf.
    let profiles_res = get("/v1/profiles")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(profiles_res.status, StatusCode::OK);
    let profiles = ProfileList::decode_proto(&profiles_res.bytes).expect("ProfileList");
    assert!(!profiles.profiles.is_empty());
    let profile_id = &profiles.profiles[0].id;

    let entered_res = call(Method::POST, &format!("/v1/profiles/{profile_id}/enter"))
        .token(&token)
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(
            ProfileEnter { pin: None }
                .encode_proto()
                .expect("encode ProfileEnter"),
        )
        .on(&server.state)
        .await;
    assert_eq!(entered_res.status, StatusCode::OK);
    let entered = ProfileEntered::decode_proto(&entered_res.bytes).expect("ProfileEntered");
    assert_eq!(entered.profile.id, *profile_id);

    // 4. Nav + Cleared Screen match JSON identically.
    let nav_json: Nav =
        serde_json::from_slice(&get("/v1/nav").token(&token).on(&server.state).await.bytes)
            .expect("json Nav");
    let nav_proto_res = get("/v1/nav")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(content_type(&nav_proto_res.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        Nav::decode_proto(&nav_proto_res.bytes).expect("proto Nav"),
        nav_json
    );

    let screen_json: Screen = serde_json::from_slice(
        &get("/v1/screens/home")
            .token(&token)
            .on(&server.state)
            .await
            .bytes,
    )
    .expect("json Screen");
    let screen_proto_res = get("/v1/screens/home")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(content_type(&screen_proto_res.headers), PROTOBUF_MEDIA_TYPE);
    let screen_proto = Screen::decode_proto(&screen_proto_res.bytes).expect("proto Screen");
    assert_eq!(screen_proto, screen_json);

    // 5. Commands + Changes + Notifications in protobuf.
    let first_tile = screen_proto
        .sections
        .iter()
        .flat_map(|s| s.tiles.iter())
        .next()
        .expect("a tile on home")
        .title;
    let batch = CommandBatch {
        ops: vec![CommandOp {
            op_id: String::from("proto-op-1"),
            age_ms: Some(0),
            command: Command::List {
                title: first_tile,
                in_list: true,
            },
        }],
    };
    let cmd_res = call(Method::POST, "/v1/commands")
        .token(&token)
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(batch.encode_proto().expect("encode CommandBatch"))
        .on(&server.state)
        .await;
    assert_eq!(cmd_res.status, StatusCode::OK);
    let cmd_ans = CommandAnswer::decode_proto(&cmd_res.bytes).expect("CommandAnswer");
    assert_eq!(cmd_ans.answers.len(), 1);

    let changes_res = get("/v1/changes")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(changes_res.status, StatusCode::OK);
    let changes = Changes::decode_proto(&changes_res.bytes).expect("Changes");
    assert!(!changes.changes.is_empty());

    let notif_res = get("/v1/notifications")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(notif_res.status, StatusCode::OK);
    let _ = Notifications::decode_proto(&notif_res.bytes).expect("Notifications");

    // 6. AccountExport in protobuf (step-up is already fresh from password sign-in).
    let export_res = get("/v1/account/export")
        .token(&token)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(export_res.status, StatusCode::OK);
    assert_eq!(content_type(&export_res.headers), PROTOBUF_MEDIA_TYPE);
    let export = AccountExport::decode_proto(&export_res.bytes).expect("AccountExport");
    assert_eq!(export.account.email, "proto@example.test");
}

#[tokio::test]
async fn malformed_and_invalid_protobuf_bodies_and_guard_errors_return_protobuf_error_bodies() {
    let server = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "15")]);

    // 1. Guard 400 (missing Api-Version) with Accept: protobuf -> protobuf ErrorBody.
    let no_ver = get("/v1/profiles")
        .no_version()
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(no_ver.status, StatusCode::BAD_REQUEST);
    assert_eq!(content_type(&no_ver.headers), PROTOBUF_MEDIA_TYPE);
    let err = ErrorBody::decode_proto(&no_ver.bytes).expect("proto ErrorBody");
    assert_eq!(err.code, ErrorCode::BadRequest);
    assert_eq!(err.build, "test-build");

    // 2. Guard 409 (old wire date) with Accept: protobuf -> protobuf ErrorBody + Notice.
    let old_ver = get("/v1/profiles")
        .no_version()
        .header("api-version", "2000-01-01")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(old_ver.status, StatusCode::CONFLICT);
    assert_eq!(content_type(&old_ver.headers), PROTOBUF_MEDIA_TYPE);
    let err = ErrorBody::decode_proto(&old_ver.bytes).expect("proto ErrorBody");
    assert_eq!(err.code, ErrorCode::UpgradeRequired);
    assert!(err.notice.is_some());

    // 3. 404 NotFound with Accept: protobuf -> protobuf ErrorBody.
    let missing = get("/v1/does-not-exist")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(content_type(&missing.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        ErrorBody::decode_proto(&missing.bytes)
            .expect("proto ErrorBody")
            .code,
        ErrorCode::NotFound
    );

    // 4. Truncated / garbage protobuf body -> 400 BadRequest as protobuf ErrorBody.
    let bad_bytes = call(Method::POST, "/v1/auth/password")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(vec![0xff, 0xff, 0xff])
        .on(&server.state)
        .await;
    assert_eq!(bad_bytes.status, StatusCode::BAD_REQUEST);
    assert_eq!(content_type(&bad_bytes.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        ErrorBody::decode_proto(&bad_bytes.bytes)
            .expect("proto ErrorBody")
            .code,
        ErrorCode::BadRequest
    );

    // 5. Structurally valid wire bytes violating schema constraint (missing required field / bad TitleKey) -> 400.
    let empty_password_signin = p::PasswordSignIn {
        email: Some("a@b.test".into()),
        password: None,
    }
    .encode_to_vec();
    let missing_field = call(Method::POST, "/v1/auth/password")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(empty_password_signin)
        .on(&server.state)
        .await;
    assert_eq!(missing_field.status, StatusCode::BAD_REQUEST);
    assert_eq!(content_type(&missing_field.headers), PROTOBUF_MEDIA_TYPE);

    // Invalid TitleKey (10-digit id) on /v1/play -> 400 (after signing in with a profile).
    let (_, token) = common::member(&server.door).await;
    let profiles: ProfileList = serde_json::from_slice(
        &get("/v1/profiles")
            .token(&token)
            .on(&server.state)
            .await
            .bytes,
    )
    .unwrap();
    let pid = &profiles.profiles[0].id;
    let _ = call(Method::POST, &format!("/v1/profiles/{pid}/enter"))
        .token(&token)
        .json(serde_json::json!({}))
        .on(&server.state)
        .await;

    let bad_play = p::PlayRequest {
        title: Some(p::TitleKey {
            kind: p::TitleKind::Movie as i32,
            id: 9_999_999_999,
        }),
        episode: None,
    }
    .encode_to_vec();
    let bad_play_res = call(Method::POST, "/v1/play")
        .token(&token)
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .bytes(bad_play)
        .on(&server.state)
        .await;
    assert_eq!(bad_play_res.status, StatusCode::BAD_REQUEST);
    assert_eq!(content_type(&bad_play_res.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        ErrorBody::decode_proto(&bad_play_res.bytes)
            .expect("proto ErrorBody")
            .code,
        ErrorCode::BadRequest
    );

    // Silence unused imports kept for clarity.
    let _ = PlayRequest {
        title: TitleKey::new(TitleKind::Movie, 1).unwrap(),
        episode: None,
    };
}

#[tokio::test]
async fn concurrent_mixed_json_and_protobuf_stress_has_zero_cross_format_leaks() {
    let server = harness(&[("ACCOUNTS_REQUIRED", "false"), ("VISITOR_TIER", "15")]);
    let json_hello_tag = get("/v1/hello").on(&server.state).await.headers[header::ETAG]
        .to_str()
        .unwrap()
        .to_owned();
    let proto_hello_tag = get("/v1/hello")
        .header("accept", PROTOBUF_MEDIA_TYPE)
        .on(&server.state)
        .await
        .headers[header::ETAG]
        .to_str()
        .unwrap()
        .to_owned();

    let mut set = tokio::task::JoinSet::new();
    for i in 0..64_usize {
        let state = server.state.clone();
        let jtag = json_hello_tag.clone();
        let ptag = proto_hello_tag.clone();
        set.spawn(async move {
            match i % 4 {
                0 => {
                    let res = get("/v1/hello")
                        .header("accept", PROTOBUF_MEDIA_TYPE)
                        .header("if-none-match", &jtag)
                        .on(&state)
                        .await;
                    assert_eq!(res.status, StatusCode::OK);
                    assert_eq!(content_type(&res.headers), PROTOBUF_MEDIA_TYPE);
                    Hello::decode_proto(&res.bytes).expect("valid proto Hello");
                }
                1 => {
                    let res = get("/v1/hello")
                        .header("if-none-match", &ptag)
                        .on(&state)
                        .await;
                    assert_eq!(res.status, StatusCode::OK);
                    assert_eq!(content_type(&res.headers), "application/json");
                    let _: Hello = serde_json::from_slice(&res.bytes).expect("valid json Hello");
                }
                2 => {
                    let res = get("/v1/screens/home")
                        .header("accept", PROTOBUF_MEDIA_TYPE)
                        .on(&state)
                        .await;
                    assert_eq!(res.status, StatusCode::OK);
                    assert_eq!(content_type(&res.headers), PROTOBUF_MEDIA_TYPE);
                    Screen::decode_proto(&res.bytes).expect("valid proto Screen");
                }
                _ => {
                    let res = call(Method::POST, "/v1/auth/password")
                        .header("content-type", PROTOBUF_MEDIA_TYPE)
                        .header("accept", PROTOBUF_MEDIA_TYPE)
                        .bytes(vec![0xde, 0xad, 0xbe, 0xef])
                        .on(&state)
                        .await;
                    assert_eq!(res.status, StatusCode::BAD_REQUEST);
                    assert_eq!(content_type(&res.headers), PROTOBUF_MEDIA_TYPE);
                    assert_eq!(
                        ErrorBody::decode_proto(&res.bytes)
                            .expect("valid proto ErrorBody")
                            .code,
                        ErrorCode::BadRequest
                    );
                }
            }
        });
    }
    while let Some(joined) = set.join_next().await {
        joined.expect("task did not panic");
    }
}

#[tokio::test]
async fn production_mode_speaks_protobuf_only_on_api_routes_and_keeps_json_on_export_and_ops() {
    // Default Config has DEV_JSON=false.
    assert!(!server_api::Config::from_pairs(&[]).dev_json);

    let server = harness_with_auth(&[
        ("DEV_JSON", "false"),
        ("ACCOUNTS_REQUIRED", "false"),
        ("VISITOR_TIER", "15"),
        ("OPERATOR_TOKEN", "ops-secret"),
    ]);

    // 1. /v1/hello and /v1/screens/home return protobuf even when Accept: application/json or a
    //    spoofed internal dev header is sent.
    for path in ["/v1/hello", "/v1/screens/home"] {
        let res = get(path)
            .header("accept", "application/json")
            .header("x-streams-dev-json", "1")
            .on(&server.state)
            .await;
        assert_eq!(res.status, StatusCode::OK, "{path}");
        assert_eq!(content_type(&res.headers), PROTOBUF_MEDIA_TYPE, "{path}");
    }
    let hello_res = get("/v1/hello").no_version().on(&server.state).await;
    assert_eq!(content_type(&hello_res.headers), PROTOBUF_MEDIA_TYPE);
    Hello::decode_proto(&hello_res.bytes).expect("production Hello is protobuf");

    // 2. Guard errors return protobuf ErrorBody even with no Accept header.
    let no_ver = get("/v1/profiles").no_version().on(&server.state).await;
    assert_eq!(no_ver.status, StatusCode::BAD_REQUEST);
    assert_eq!(content_type(&no_ver.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        ErrorBody::decode_proto(&no_ver.bytes)
            .expect("production ErrorBody")
            .code,
        ErrorCode::BadRequest
    );

    // 3. JSON POST bodies on /v1/* are refused with 415 Unsupported Media Type + protobuf ErrorBody.
    let json_post = call(Method::POST, "/v1/auth/password")
        .json(serde_json::json!({"email": "a@b.test", "password": "secret-password"}))
        .on(&server.state)
        .await;
    assert_eq!(json_post.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(content_type(&json_post.headers), PROTOBUF_MEDIA_TYPE);
    assert_eq!(
        ErrorBody::decode_proto(&json_post.bytes)
            .expect("415 ErrorBody")
            .code,
        ErrorCode::BadRequest
    );

    // 4. Protobuf sign-up + sign-in succeeds in production mode.
    let signup = SignUp {
        email: String::from("prod@example.test"),
        password: String::from("a-very-strong-password"),
        first_name: String::from("Ada"),
        last_name: String::from("Prod"),
    };
    let signed_up = call(Method::POST, "/v1/auth/signup")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .bytes(signup.encode_proto().expect("SignUp"))
        .on(&server.state)
        .await;
    assert_eq!(signed_up.status, StatusCode::OK);
    assert_eq!(content_type(&signed_up.headers), PROTOBUF_MEDIA_TYPE);

    let signin = PasswordSignIn {
        email: String::from("prod@example.test"),
        password: String::from("a-very-strong-password"),
    };
    let signed_in = call(Method::POST, "/v1/auth/password")
        .header("content-type", PROTOBUF_MEDIA_TYPE)
        .bytes(signin.encode_proto().expect("PasswordSignIn"))
        .on(&server.state)
        .await;
    assert_eq!(signed_in.status, StatusCode::OK);
    let token = SignedIn::decode_proto(&signed_in.bytes)
        .expect("SignedIn")
        .access_token;

    // 5. /v1/account/export keeps its full GDPR JSON export when Accept is not protobuf,
    //    and /internal/health keeps its operator JSON snapshot.
    let export_json = get("/v1/account/export")
        .token(&token)
        .on(&server.state)
        .await;
    assert_eq!(export_json.status, StatusCode::OK);
    assert_eq!(content_type(&export_json.headers), "application/json");
    assert_eq!(export_json.body["account"]["email"], "prod@example.test");

    let ops = get("/internal/health")
        .no_version()
        .token("ops-secret")
        .on(&server.state)
        .await;
    assert_eq!(ops.status, StatusCode::OK);
    assert_eq!(content_type(&ops.headers), "application/json");
}
