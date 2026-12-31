//! Integration tests for WS-5: `ht1` hybrid token auth + `RevocationCache`
//! and WebAuthn passkeys registration, login, clone detection, and management.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::http::{Method, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::{call, get, harness_with_auth};
use ed25519_dalek::{Signer as _, SigningKey};
use serde_json::json;
use server_accounts::{
    AccessDecision, DEFAULT_MAX_STALENESS_MS, KeyRing, MemoryRevocationSyncSource, RevocationCache,
    RevocationState, RevocationSyncSource,
};
use server_domain::{AccountId, Clock as _};
use sha2::{Digest as _, Sha256};

fn enable_hybrid(
    server: &mut common::Harness,
    primed: bool,
) -> (
    Arc<KeyRing>,
    Arc<RevocationCache>,
    Arc<MemoryRevocationSyncSource>,
) {
    let ring = Arc::new(KeyRing::from_secret_bytes(
        "k1",
        b"ws5-test-signing-secret-32bytes!",
    ));
    let cache = Arc::new(RevocationCache::new_unprimed(DEFAULT_MAX_STALENESS_MS));
    let sync = Arc::new(MemoryRevocationSyncSource::new());
    if primed {
        let rt = tokio::runtime::Handle::current();
        tokio::task::block_in_place(|| {
            rt.block_on(cache.bootstrap_from_store(sync.as_ref(), server.clock.now_ms()))
        })
        .expect("bootstrap");
    }
    let state = Arc::get_mut(&mut server.state).expect("single owner before tests");
    state.with_hybrid_auth(ring.clone(), cache.clone());
    state.with_revocation_sync(sync.clone());
    (ring, cache, sync)
}

/// The one route these tests probe the token check with while the account store is down: a
/// `Watching` route whose scope is already held, so it reads no account row.
const HELD: &str = "/v1/profiles/me/settings";

/// Enter the first profile and read `HELD` once, so its scope is held.
async fn hold_scope(server: &common::Harness, access: &str) {
    let profiles = get("/v1/profiles").token(access).on(&server.state).await;
    let id = profiles.body["profiles"][0]["id"].as_str().expect("id");
    let entered = call(Method::POST, &format!("/v1/profiles/{id}/enter"))
        .token(access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    let read = get(HELD).token(access).on(&server.state).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
}

async fn sign_up_and_in(
    server: &common::Harness,
    email: &str,
    peer: Option<SocketAddr>,
) -> (String, String) {
    let up = call(Method::POST, "/v1/auth/signup")
        .json(json!({
            "email": email,
            "password": "correct horse battery",
            "first_name": "Ada",
            "last_name": "Lovelace"
        }))
        .on(&server.state)
        .await;
    assert_eq!(up.status, StatusCode::OK);

    let mut req = call(Method::POST, "/v1/auth/password").json(json!({
        "email": email,
        "password": "correct horse battery"
    }));
    if let Some(addr) = peer {
        req = req.peer(addr);
    }
    let ans = req.on(&server.state).await;
    assert_eq!(ans.status, StatusCode::OK, "sign in failed: {:?}", ans.body);
    let access = ans.body["access_token"]
        .as_str()
        .expect("access")
        .to_owned();
    let refresh = ans.body["refresh_token"]
        .as_str()
        .expect("refresh")
        .to_owned();
    (access, refresh)
}

fn compact_payload(challenge_b64: &str, rp_id: &str, sign_count: u32) -> Vec<u8> {
    let challenge = URL_SAFE_NO_PAD
        .decode(challenge_b64)
        .expect("challenge b64");
    let mut msg = Vec::new();
    msg.extend_from_slice(&challenge);
    msg.push(b'|');
    msg.extend_from_slice(rp_id.as_bytes());
    msg.push(b'|');
    msg.extend_from_slice(&sign_count.to_be_bytes());
    msg
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_sign_in_and_in_memory_verification_with_zero_db_lookups() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (access, _refresh) = sign_up_and_in(&server, "hybrid@example.com", None).await;
    assert!(
        access.starts_with("ht1."),
        "expected ht1 token, got {access}"
    );

    // Prove ht1 is verified in memory with ZERO AccountStore lookups when store is down.
    hold_scope(&server, &access).await;
    server.store.set_down(true);
    let ok = get(HELD).token(&access).on(&server.state).await;
    assert_eq!(ok.status, StatusCode::OK);

    // An opaque bearer still hits AccountStore and fails closed with 503 when store is down.
    let opaque = get("/v1/account/passkeys")
        .token("opaque_token_that_needs_db_lookup_123456")
        .on(&server.state)
        .await;
    assert_eq!(opaque.status, StatusCode::SERVICE_UNAVAILABLE);

    // Bring store back up and confirm profile enter + Watching route still work with ht1.
    server.store.set_down(false);
    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    assert_eq!(profiles.status, StatusCode::OK);
    let profile_id = profiles.body["profiles"][0]["id"]
        .as_str()
        .expect("profile id")
        .to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{profile_id}/enter"))
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK);

    let home = get("/v1/screens/home")
        .token(&access)
        .on(&server.state)
        .await;
    assert_eq!(home.status, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_immediate_revocation_on_signout_password_change_and_profile_delete() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (access_a, _refresh_a) = sign_up_and_in(&server, "revoke@example.com", None).await;
    let signout = call(Method::POST, "/v1/auth/signout")
        .token(&access_a)
        .json(json!({ "everywhere": false }))
        .on(&server.state)
        .await;
    assert_eq!(signout.status, StatusCode::OK);

    // Signed-out ht1 token is rejected immediately in memory even with store down.
    server.store.set_down(true);
    let after_signout = get("/v1/account/passkeys")
        .token(&access_a)
        .on(&server.state)
        .await;
    assert_eq!(after_signout.status, StatusCode::UNAUTHORIZED);
    server.store.set_down(false);

    // Password change immediately bumps account epoch and revokes prior ht1 tokens across sessions.
    let (tok1, _) = sign_up_and_in_existing(&server, "revoke@example.com").await;
    let (tok2, _) = sign_up_and_in_existing(&server, "revoke@example.com").await;
    let pw = call(Method::POST, "/v1/account/password")
        .token(&tok1)
        .json(json!({ "new_password": "new correct horse battery" }))
        .on(&server.state)
        .await;
    assert_eq!(pw.status, StatusCode::OK);

    assert_eq!(
        get("/v1/account/passkeys")
            .token(&tok1)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get("/v1/profiles")
            .token(&tok2)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // Sign back in with new password, create a profile, then delete it -> revokes prior ht1 tokens.
    let ans = call(Method::POST, "/v1/auth/password")
        .json(json!({
            "email": "revoke@example.com",
            "password": "new correct horse battery"
        }))
        .on(&server.state)
        .await;
    assert_eq!(ans.status, StatusCode::OK);
    let tok3 = ans.body["access_token"].as_str().unwrap().to_owned();
    let refresh3 = ans.body["refresh_token"].as_str().unwrap().to_owned();

    let created = call(Method::POST, "/v1/profiles")
        .token(&tok3)
        .json(json!({ "name": "Guest", "kids": false }))
        .on(&server.state)
        .await;
    assert_eq!(created.status, StatusCode::OK);
    let guest_id = created.body["id"].as_str().unwrap().to_owned();

    let deleted = call(Method::DELETE, &format!("/v1/profiles/{guest_id}"))
        .token(&tok3)
        .on(&server.state)
        .await;
    assert_eq!(deleted.status, StatusCode::OK);

    // tok3 is now stale (old epoch) and fails immediately.
    assert_eq!(
        get("/v1/account/passkeys")
            .token(&tok3)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // Refresh issues a new ht1 at the bumped epoch that works immediately.
    let refreshed = call(Method::POST, "/v1/auth/refresh")
        .json(json!({ "refresh_token": refresh3 }))
        .on(&server.state)
        .await;
    assert_eq!(refreshed.status, StatusCode::OK);
    let tok4 = refreshed.body["access_token"].as_str().unwrap();
    assert!(tok4.starts_with("ht1."));
    assert_eq!(
        get("/v1/account/passkeys")
            .token(tok4)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
}

async fn sign_up_and_in_existing(server: &common::Harness, email: &str) -> (String, String) {
    let ans = call(Method::POST, "/v1/auth/password")
        .json(json!({
            "email": email,
            "password": "correct horse battery"
        }))
        .on(&server.state)
        .await;
    assert_eq!(ans.status, StatusCode::OK);
    (
        ans.body["access_token"].as_str().unwrap().to_owned(),
        ans.body["refresh_token"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_fail_closed_verify_with_db_when_unprimed_or_stale() {
    let mut server = harness_with_auth(&[]);
    let (ring, cache, sync) = enable_hybrid(&mut server, false);

    let (access, _) = sign_up_and_in(&server, "cold@example.com", None).await;
    assert!(access.starts_with("ht1."));

    // Unprimed cache routes to VerifyWithDb -> succeeds when store is up.
    assert_eq!(
        get("/v1/account/passkeys")
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );

    // The status below is also what a route that reads a row would say, so the decision itself is
    // held to "ask the database".
    assert!(matches!(
        cache.verify_and_check_with_ip(&ring, &access, server.clock.now_ms(), None),
        Ok(AccessDecision::VerifyWithDb(_))
    ));

    // Unprimed cache + store down -> fails closed (503, never trusts unprimed cache).
    server.store.set_down(true);
    assert_eq!(
        get("/v1/account/passkeys")
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    server.store.set_down(false);

    // Bootstrap cache -> now succeeds even with store down.
    cache
        .bootstrap_from_store(sync.as_ref(), server.clock.now_ms())
        .await
        .expect("bootstrap");
    hold_scope(&server, &access).await;
    server.store.set_down(true);
    assert_eq!(
        get(HELD).token(&access).on(&server.state).await.status,
        StatusCode::OK
    );

    // Advance clock beyond max_staleness_ms -> cache becomes stale -> VerifyWithDb fails closed (503).
    server.clock.advance_ms(DEFAULT_MAX_STALENESS_MS + 1);
    assert_eq!(
        get(HELD).token(&access).on(&server.state).await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_soft_subnet_binding_allows_slash24_churn_and_rejects_subnet_jump() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let peer_a: SocketAddr = "198.51.100.12:5000".parse().unwrap();
    let peer_same_24: SocketAddr = "198.51.100.240:5001".parse().unwrap();
    let peer_diff_24: SocketAddr = "198.51.101.12:5002".parse().unwrap();

    let (access, _) = sign_up_and_in(&server, "subnet@example.com", Some(peer_a)).await;
    assert!(access.starts_with("ht1."));

    assert_eq!(
        get("/v1/account/passkeys")
            .token(&access)
            .peer(peer_same_24)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get("/v1/account/passkeys")
            .token(&access)
            .peer(peer_diff_24)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn passkeys_register_list_login_clone_protection_and_cross_account_delete() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (tok_a, _) = sign_up_and_in(&server, "alice@example.com", None).await;
    let (tok_b, _) = sign_up_and_in(&server, "bob@example.com", None).await;

    // Generate deterministic Ed25519 keypair for Alice's authenticator.
    let sk = SigningKey::from_bytes(&[7u8; 32]);
    let pk_b64 = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
    let cred_id_b64 = URL_SAFE_NO_PAD.encode(b"alice-passkey-cred-1");

    // 1. Start passkey registration (authenticated).
    let reg_start = call(Method::POST, "/v1/auth/passkeys/register/start")
        .token(&tok_a)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(reg_start.status, StatusCode::OK);
    let reg_challenge = reg_start.body["challenge"].as_str().unwrap().to_owned();
    let rp_id = reg_start.body["rp_id"].as_str().unwrap().to_owned();
    assert_eq!(rp_id, "localhost");

    // 2. Finish passkey registration with Ed25519 signature.
    let reg_sig = sk.sign(&compact_payload(&reg_challenge, &rp_id, 0));
    let reg_finish = call(Method::POST, "/v1/auth/passkeys/register/finish")
        .token(&tok_a)
        .json(json!({
            "challenge": reg_challenge,
            "credential_id": cred_id_b64,
            "public_key": pk_b64,
            "signature": URL_SAFE_NO_PAD.encode(reg_sig.to_bytes()),
            "label": "MacBook Touch ID",
            "transports": ["internal"]
        }))
        .on(&server.state)
        .await;
    assert_eq!(reg_finish.status, StatusCode::OK, "{:?}", reg_finish.body);
    let passkey_uuid = reg_finish.body["id"].as_str().unwrap().to_owned();

    // 3. Replaying the same registration challenge fails.
    let replay_reg = call(Method::POST, "/v1/auth/passkeys/register/finish")
        .token(&tok_a)
        .json(json!({
            "challenge": reg_challenge,
            "credential_id": URL_SAFE_NO_PAD.encode(b"alice-passkey-cred-2"),
            "public_key": pk_b64,
            "signature": URL_SAFE_NO_PAD.encode(reg_sig.to_bytes()),
            "label": "Replay"
        }))
        .on(&server.state)
        .await;
    assert_eq!(replay_reg.status, StatusCode::UNAUTHORIZED);

    // 4. List passkeys is account-scoped.
    let list_a = get("/v1/account/passkeys")
        .token(&tok_a)
        .on(&server.state)
        .await;
    assert_eq!(list_a.status, StatusCode::OK);
    assert_eq!(list_a.body["passkeys"].as_array().unwrap().len(), 1);
    assert_eq!(list_a.body["passkeys"][0]["label"], "MacBook Touch ID");

    let list_b = get("/v1/account/passkeys")
        .token(&tok_b)
        .on(&server.state)
        .await;
    assert_eq!(list_b.status, StatusCode::OK);
    assert_eq!(list_b.body["passkeys"].as_array().unwrap().len(), 0);

    // 5. Bob cannot delete Alice's passkey.
    let cross_del = call(
        Method::DELETE,
        &format!("/v1/account/passkeys/{passkey_uuid}"),
    )
    .token(&tok_b)
    .on(&server.state)
    .await;
    assert_eq!(cross_del.status, StatusCode::NOT_FOUND);

    // 6. Login with passkey (start -> finish -> opens real session + ht1).
    let login_start = call(Method::POST, "/v1/auth/passkeys/login/start")
        .on(&server.state)
        .await;
    assert_eq!(login_start.status, StatusCode::OK);
    let login_chal = login_start.body["challenge"].as_str().unwrap().to_owned();
    let login_sig = sk.sign(&compact_payload(&login_chal, &rp_id, 5));

    let login_finish = call(Method::POST, "/v1/auth/passkeys/login/finish")
        .json(json!({
            "challenge": login_chal,
            "credential_id": cred_id_b64,
            "signature": URL_SAFE_NO_PAD.encode(login_sig.to_bytes()),
            "sign_count": 5
        }))
        .on(&server.state)
        .await;
    assert_eq!(
        login_finish.status,
        StatusCode::OK,
        "{:?}",
        login_finish.body
    );
    let passkey_access = login_finish.body["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(passkey_access.starts_with("ht1."));
    assert_eq!(login_finish.body["email"], "alice@example.com");

    // Resulting session authenticates account calls.
    let acct = get("/v1/account")
        .token(&passkey_access)
        .on(&server.state)
        .await;
    assert_eq!(acct.status, StatusCode::OK);
    assert_eq!(acct.body["email"], "alice@example.com");

    // 7. Bad signature is rejected.
    let bad_start = call(Method::POST, "/v1/auth/passkeys/login/start")
        .on(&server.state)
        .await;
    let bad_chal = bad_start.body["challenge"].as_str().unwrap().to_owned();
    let other_sk = SigningKey::from_bytes(&[99u8; 32]);
    let bad_sig = other_sk.sign(&compact_payload(&bad_chal, &rp_id, 6));
    let bad_finish = call(Method::POST, "/v1/auth/passkeys/login/finish")
        .json(json!({
            "challenge": bad_chal,
            "credential_id": cred_id_b64,
            "signature": URL_SAFE_NO_PAD.encode(bad_sig.to_bytes()),
            "sign_count": 6
        }))
        .on(&server.state)
        .await;
    assert_eq!(bad_finish.status, StatusCode::UNAUTHORIZED);

    // 8. Clone/replay sign_count regression (5 <= 5) is rejected.
    let clone_start = call(Method::POST, "/v1/auth/passkeys/login/start")
        .on(&server.state)
        .await;
    let clone_chal = clone_start.body["challenge"].as_str().unwrap().to_owned();
    let clone_sig = sk.sign(&compact_payload(&clone_chal, &rp_id, 5));
    let clone_finish = call(Method::POST, "/v1/auth/passkeys/login/finish")
        .json(json!({
            "challenge": clone_chal,
            "credential_id": cred_id_b64,
            "signature": URL_SAFE_NO_PAD.encode(clone_sig.to_bytes()),
            "sign_count": 5
        }))
        .on(&server.state)
        .await;
    assert_eq!(clone_finish.status, StatusCode::UNAUTHORIZED);

    // 9. Monotonic sign_count (6 > 5) with standard WebAuthn authenticator_data + client_data_json succeeds.
    let webauthn_start = call(Method::POST, "/v1/auth/passkeys/login/start")
        .on(&server.state)
        .await;
    let webauthn_chal = webauthn_start.body["challenge"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut auth_data = Vec::with_capacity(37);
    auth_data.extend_from_slice(&Sha256::digest(rp_id.as_bytes()));
    auth_data.push(0x01); // UP flag
    auth_data.extend_from_slice(&6u32.to_be_bytes());
    let client_json = serde_json::to_vec(&json!({
        "type": "webauthn.get",
        "challenge": webauthn_chal,
        "origin": "http://localhost"
    }))
    .unwrap();
    let mut signed_msg = auth_data.clone();
    signed_msg.extend_from_slice(&Sha256::digest(&client_json));
    let webauthn_sig = sk.sign(&signed_msg);

    let webauthn_finish = call(Method::POST, "/v1/auth/passkeys/login/finish")
        .json(json!({
            "challenge": webauthn_chal,
            "credential_id": cred_id_b64,
            "signature": URL_SAFE_NO_PAD.encode(webauthn_sig.to_bytes()),
            "sign_count": 6,
            "authenticator_data": URL_SAFE_NO_PAD.encode(&auth_data),
            "client_data_json": URL_SAFE_NO_PAD.encode(&client_json)
        }))
        .on(&server.state)
        .await;
    assert_eq!(
        webauthn_finish.status,
        StatusCode::OK,
        "{:?}",
        webauthn_finish.body
    );

    // 10. Alice deletes her passkey and list is empty.
    let del_ok = call(
        Method::DELETE,
        &format!("/v1/account/passkeys/{passkey_uuid}"),
    )
    .token(&tok_a)
    .on(&server.state)
    .await;
    assert_eq!(del_ok.status, StatusCode::OK);
    let after_del = get("/v1/account/passkeys")
        .token(&tok_a)
        .on(&server.state)
        .await;
    assert_eq!(after_del.body["passkeys"].as_array().unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_warm_watching_routes_execute_zero_store_lookups() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (access, _refresh) = sign_up_and_in(&server, "zerodb@example.com", None).await;
    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    assert_eq!(profiles.status, StatusCode::OK);
    let main_id = profiles.body["profiles"][0]["id"]
        .as_str()
        .expect("profile id")
        .to_owned();
    let entered = call(Method::POST, &format!("/v1/profiles/{main_id}/enter"))
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK);

    // First Watching/Reader calls read the rows once.
    let title_path = format!(
        "/v1/titles/movie/{}",
        server_catalog::sample::special::ADULT_FLAG
    );
    assert_eq!(
        get(&title_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get("/v1/screens/home")
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );

    // Now force AccountStore offline: warm ht1 Watching/Reader routes execute ZERO store lookups.
    server.store.set_down(true);
    for path in [&title_path, "/v1/titles/movie/106", "/v1/screens/home"] {
        let ans = get(path).token(&access).on(&server.state).await;
        assert_eq!(ans.status, StatusCode::OK, "expected 0-DB hit on {path}");
    }

    // A stale RevocationCache asks for nothing that was kept and fails closed to DB (503).
    server.clock.advance_ms(DEFAULT_MAX_STALENESS_MS + 1);
    assert_eq!(
        get(&title_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ht1_profile_limit_enter_and_delete_hold_from_the_next_request_on() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (access, refresh) = sign_up_and_in(&server, "scopeinval@example.com", None).await;
    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    let list = profiles.body["profiles"].as_array().unwrap();
    let main_id = list[0]["id"].as_str().unwrap().to_owned();
    let kids_id = list[1]["id"].as_str().unwrap().to_owned();

    // Enter main (18) profile and read with it.
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{main_id}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    let adult_path = format!(
        "/v1/titles/movie/{}",
        server_catalog::sample::special::ADULT_FLAG
    );
    assert_eq!(
        get(&adult_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );

    // 1. Entering Kids profile with the SAME ht1 token ends the main scope at once.
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{kids_id}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get(&adult_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // 2. Switch back to main, read with it, then lower main's age limit to PG.
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{main_id}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get(&adult_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    let set_limits = call(Method::PUT, &format!("/v1/profiles/{main_id}/limits"))
        .token(&access)
        .json(json!({ "age_rating": "PG", "blocked_titles": [] }))
        .on(&server.state)
        .await;
    assert_eq!(set_limits.status, StatusCode::OK);

    // Prior ht1 token is immediately rejected (401); refreshed ht1 sees PG limit (403).
    assert_eq!(
        get(&adult_path)
            .token(&access)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let refreshed = call(Method::POST, "/v1/auth/refresh")
        .json(json!({ "refresh_token": refresh }))
        .on(&server.state)
        .await;
    assert_eq!(refreshed.status, StatusCode::OK);
    let access2 = refreshed.body["access_token"].as_str().unwrap().to_owned();
    let refresh2 = refreshed.body["refresh_token"].as_str().unwrap().to_owned();
    assert_eq!(
        get(&adult_path)
            .token(&access2)
            .on(&server.state)
            .await
            .status,
        StatusCode::FORBIDDEN
    );

    // 3. Create 3rd profile, enter it and read with it, then delete it -> gone immediately.
    let guest = call(Method::POST, "/v1/profiles")
        .token(&access2)
        .json(json!({ "name": "TempGuest", "kids": false }))
        .on(&server.state)
        .await;
    assert_eq!(guest.status, StatusCode::OK);
    let guest_id = guest.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{guest_id}/enter"))
            .token(&access2)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get(&adult_path)
            .token(&access2)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        call(Method::DELETE, &format!("/v1/profiles/{guest_id}"))
            .token(&access2)
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        get(&adult_path)
            .token(&access2)
            .on(&server.state)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let refreshed2 = call(Method::POST, "/v1/auth/refresh")
        .json(json!({ "refresh_token": refresh2 }))
        .on(&server.state)
        .await;
    assert_eq!(refreshed2.status, StatusCode::OK);
    let access3 = refreshed2.body["access_token"].as_str().unwrap();
    let after_del_profile = get(&adult_path).token(access3).on(&server.state).await;
    assert_eq!(after_del_profile.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread")]
async fn passkeys_require_step_up_and_refuse_kids_sessions() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);

    let (access, _refresh) = sign_up_and_in(&server, "passkey-guard@example.com", None).await;
    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    let list = profiles.body["profiles"].as_array().unwrap();
    let main_id = list[0]["id"].as_str().unwrap().to_owned();
    let kids_id = list[1]["id"].as_str().unwrap().to_owned();

    // Register one passkey while fresh step-up is valid.
    let sk = SigningKey::from_bytes(&[11u8; 32]);
    let pk_b64 = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
    let cred_id_b64 = URL_SAFE_NO_PAD.encode(b"guard-cred-1");
    let start = call(Method::POST, "/v1/auth/passkeys/register/start")
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(start.status, StatusCode::OK);
    let chal = start.body["challenge"].as_str().unwrap().to_owned();
    let rp_id = start.body["rp_id"].as_str().unwrap().to_owned();
    let sig = sk.sign(&compact_payload(&chal, &rp_id, 0));
    let fin = call(Method::POST, "/v1/auth/passkeys/register/finish")
        .token(&access)
        .json(json!({
            "challenge": chal,
            "credential_id": cred_id_b64,
            "public_key": pk_b64,
            "signature": URL_SAFE_NO_PAD.encode(sig.to_bytes()),
            "label": "Guard Key"
        }))
        .on(&server.state)
        .await;
    assert_eq!(fin.status, StatusCode::OK);
    let passkey_uuid = fin.body["id"].as_str().unwrap().to_owned();

    // Enter Kids profile with the SAME ht1 token -> passkey registration & delete are refused (403).
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{kids_id}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    let kids_reg = call(Method::POST, "/v1/auth/passkeys/register/start")
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(kids_reg.status, StatusCode::FORBIDDEN);
    assert_eq!(kids_reg.body["label"], "error.kids_profile");

    let kids_del = call(
        Method::DELETE,
        &format!("/v1/account/passkeys/{passkey_uuid}"),
    )
    .token(&access)
    .on(&server.state)
    .await;
    assert_eq!(kids_del.status, StatusCode::FORBIDDEN);
    assert_eq!(kids_del.body["label"], "error.kids_profile");

    // Return to adult profile, advance clock past step-up window (keep session alive with refresh).
    assert_eq!(
        call(Method::POST, &format!("/v1/profiles/{main_id}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await
            .status,
        StatusCode::OK
    );
    server.clock.advance_ms(11 * 60 * 1000);
    let refreshed = call(Method::POST, "/v1/auth/refresh")
        .json(json!({ "refresh_token": _refresh }))
        .on(&server.state)
        .await;
    assert_eq!(refreshed.status, StatusCode::OK);
    let stale_step_up = refreshed.body["access_token"].as_str().unwrap();

    // Without fresh step-up, passkey register start and delete both require step-up (403).
    let no_step_reg = call(Method::POST, "/v1/auth/passkeys/register/start")
        .token(stale_step_up)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(no_step_reg.status, StatusCode::FORBIDDEN);
    assert_eq!(no_step_reg.body["label"], "error.step_up_required");

    let no_step_del = call(
        Method::DELETE,
        &format!("/v1/account/passkeys/{passkey_uuid}"),
    )
    .token(stale_step_up)
    .on(&server.state)
    .await;
    assert_eq!(no_step_del.status, StatusCode::FORBIDDEN);
    assert_eq!(no_step_del.body["label"], "error.step_up_required");
}

/// A database that does not take the end of the old tokens.
struct Refusing;

#[async_trait::async_trait]
impl RevocationSyncSource for Refusing {
    async fn fetch_revocation_state(&self, _now_ms: u64) -> Result<RevocationState, String> {
        Ok(RevocationState::default())
    }

    async fn bump_account_epoch(&self, _account: AccountId) -> Result<u64, String> {
        Err(String::from("not written"))
    }
}

/// Only this server would know that the old tokens ended, so the change is not called done.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_whose_end_of_old_tokens_was_not_written_is_not_reported_as_done() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);
    let state = Arc::get_mut(&mut server.state).expect("single owner before tests");
    state.with_revocation_sync(Arc::new(Refusing));
    let (access, _) = sign_up_and_in(&server, "unwritten@example.com", None).await;
    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    let main = profiles.body["profiles"][0]["id"].as_str().expect("id");
    let limits = json!({ "age_rating": "PG", "blocked_titles": [] });
    for (method, path, body) in [
        (Method::PUT, format!("/v1/profiles/{main}/limits"), limits),
        (
            Method::PUT,
            format!("/v1/profiles/{main}/pin"),
            json!({ "pin": "4821" }),
        ),
        (
            Method::POST,
            String::from("/v1/account/password"),
            json!({ "new_password": "new correct horse battery" }),
        ),
    ] {
        let answer = call(method, &path)
            .token(&access)
            .json(body)
            .on(&server.state)
            .await;
        assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
    }
}

/// Recovery is how an account is taken back, so a token a stranger already holds must stop there
/// and then, not when it lapses.
#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_ends_every_ht1_token_at_once() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);
    let email = "recovered@example.com";
    let (stolen, _) = sign_up_and_in(&server, email, None).await;
    assert!(stolen.starts_with("ht1."), "{stolen}");
    let before = get("/v1/profiles").token(&stolen).on(&server.state).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body);

    let finished = call(Method::POST, "/v1/auth/recovery/finish")
        .json(json!({
            "email": email,
            "code": server_accounts::auth::MEMORY_CODE,
            "new_password": "a brand new password"
        }))
        .on(&server.state)
        .await;
    assert_eq!(finished.status, StatusCode::OK, "{}", finished.body);

    let after = get("/v1/profiles").token(&stolen).on(&server.state).await;
    assert_eq!(after.status, StatusCode::UNAUTHORIZED, "{}", after.body);
}

/// Which profile a session is in lives on its row, not in the token. A Kids profile reads its own
/// limits and nobody else's, whichever kind of token it holds.
#[tokio::test(flavor = "multi_thread")]
async fn a_kids_profile_reads_its_own_limits_with_an_ht1_token() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);
    let (access, _) = sign_up_and_in(&server, "limits@example.com", None).await;
    assert!(access.starts_with("ht1."), "{access}");

    let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
    let id_of = |kids: bool| {
        profiles.body["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["kids"] == kids)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (kids, adult) = (id_of(true), id_of(false));
    let entered = call(Method::POST, &format!("/v1/profiles/{kids}/enter"))
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);

    let own = get(&format!("/v1/profiles/{kids}/limits"))
        .token(&access)
        .on(&server.state)
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    let other = get(&format!("/v1/profiles/{adult}/limits"))
        .token(&access)
        .on(&server.state)
        .await;
    assert_eq!(other.status, StatusCode::FORBIDDEN, "{}", other.body);
}

/// Decision 34: a Kids profile is refused account settings, and the list of passkeys is one,
/// whichever kind of token asks.
#[tokio::test(flavor = "multi_thread")]
async fn a_kids_profile_cannot_list_the_accounts_passkeys() {
    for hybrid in [false, true] {
        let mut server = harness_with_auth(&[]);
        if hybrid {
            enable_hybrid(&mut server, true);
        }
        let (access, _) = sign_up_and_in(&server, "passkeys@example.com", None).await;
        assert_eq!(access.starts_with("ht1."), hybrid, "{access}");
        let profiles = get("/v1/profiles").token(&access).on(&server.state).await;
        let kids = profiles.body["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["kids"] == true)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let entered = call(Method::POST, &format!("/v1/profiles/{kids}/enter"))
            .token(&access)
            .json(json!({}))
            .on(&server.state)
            .await;
        assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);

        let listed = get("/v1/account/passkeys")
            .token(&access)
            .on(&server.state)
            .await;
        assert_eq!(listed.status, StatusCode::FORBIDDEN, "{}", listed.body);
        assert_eq!(listed.body["label"], "error.kids_profile");
    }
}

/// Sign in with a passkey whose authenticator says this about the person: 0x01 somebody touched
/// it, 0x04 it checked who. The answer's access token.
async fn passkey_sign_in(
    server: &common::Harness,
    sk: &SigningKey,
    flags: u8,
    count: u32,
) -> String {
    let start = call(Method::POST, "/v1/auth/passkeys/login/start")
        .on(&server.state)
        .await;
    let challenge = start.body["challenge"].as_str().unwrap();
    let mut signed = Sha256::digest(b"localhost").to_vec();
    signed.push(flags);
    signed.extend_from_slice(&count.to_be_bytes());
    let data = URL_SAFE_NO_PAD.encode(&signed);
    let client = json!({
        "type": "webauthn.get", "challenge": challenge, "origin": "http://localhost"
    });
    let client = client.to_string();
    signed.extend_from_slice(&Sha256::digest(client.as_bytes()));
    let finish = call(Method::POST, "/v1/auth/passkeys/login/finish")
        .json(json!({
            "challenge": challenge,
            "credential_id": URL_SAFE_NO_PAD.encode(b"a-key"),
            "signature": URL_SAFE_NO_PAD.encode(sk.sign(&signed).to_bytes()),
            "sign_count": count,
            "authenticator_data": data,
            "client_data_json": URL_SAFE_NO_PAD.encode(client),
        }))
        .on(&server.state)
        .await;
    assert_eq!(finish.status, StatusCode::OK, "{}", finish.body);
    finish.body["access_token"].as_str().unwrap().to_owned()
}

/// Whoever holds a key that asks nothing of them may sign in with it. A password or an address is
/// changed only by somebody the key has checked.
#[tokio::test(flavor = "multi_thread")]
async fn a_passkey_that_did_not_check_the_person_is_no_fresh_proof() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);
    let (access, _) = sign_up_and_in(&server, "touch@example.com", None).await;
    let sk = SigningKey::from_bytes(&[8u8; 32]);
    let start = call(Method::POST, "/v1/auth/passkeys/register/start")
        .token(&access)
        .json(json!({}))
        .on(&server.state)
        .await;
    let challenge = start.body["challenge"].as_str().unwrap();
    let signature = sk.sign(&compact_payload(challenge, "localhost", 0));
    let made = call(Method::POST, "/v1/auth/passkeys/register/finish")
        .token(&access)
        .json(json!({
            "challenge": challenge,
            "credential_id": URL_SAFE_NO_PAD.encode(b"a-key"),
            "public_key": URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes()),
            "signature": URL_SAFE_NO_PAD.encode(signature.to_bytes()),
        }))
        .on(&server.state)
        .await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);

    for (flags, count, wanted) in [(0x01, 1, StatusCode::FORBIDDEN), (0x05, 2, StatusCode::OK)] {
        let access = passkey_sign_in(&server, &sk, flags, count).await;
        let changed = call(Method::POST, "/v1/account/password")
            .token(&access)
            .json(json!({ "new_password": "new correct horse battery" }))
            .on(&server.state)
            .await;
        assert_eq!(changed.status, wanted, "{}", changed.body);
    }
}

/// A database that does not say how new a token has to be.
struct Mute;

#[async_trait::async_trait]
impl RevocationSyncSource for Mute {
    async fn fetch_revocation_state(&self, _now_ms: u64) -> Result<RevocationState, String> {
        Err(String::from("no answer"))
    }
}

/// A signed token made on a guess could be too old for the next server, and a device whose fresh
/// token is refused signs itself out. The plain token of the same renewal always holds.
#[tokio::test(flavor = "multi_thread")]
async fn a_renewal_that_cannot_ask_how_new_a_token_must_be_gives_a_plain_one() {
    let mut server = harness_with_auth(&[]);
    enable_hybrid(&mut server, true);
    let (_, refresh) = sign_up_and_in(&server, "mute@example.com", None).await;
    let state = Arc::get_mut(&mut server.state).expect("single owner between requests");
    state.with_revocation_sync(Arc::new(Mute));
    let renewed = call(Method::POST, "/v1/auth/refresh")
        .json(json!({ "refresh_token": refresh }))
        .on(&server.state)
        .await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.body);
    let access = renewed.body["access_token"].as_str().unwrap();
    assert!(!access.starts_with("ht1."), "{access}");
    assert_eq!(renewed.body["expires_in"], 900);
    let read = get("/v1/profiles").token(access).on(&server.state).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
}
