//! Sign in. Every route answers the same shape, tokens leave once, and no answer says whether an
//! address has an account.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use contract::account::{
    CodeSend, CodeSent, CodeSignIn, Confirm, Confirmed, DeviceCode, DeviceCodeRequest,
    DeviceDecision, DevicePoll, DeviceTokenAnswer, DeviceTokenRequest, Done, PasswordSignIn,
    RecoveryFinish, RecoveryStart, RefreshRequest, SignUp, SignedIn as SignedInWire,
};
use ed25519_dalek::{Signature, VerifyingKey};
use rand::RngCore as _;
use serde::{Deserialize, Serialize};
use server_accounts::flows::{DEVICE_CODE_S, DEVICE_POLL_S};
use server_accounts::{
    DevicePollState, Door, NewWebAuthnChallenge, NewWebAuthnCredential, SignUpAsk, SignedIn,
    WebAuthnError, WebAuthnPurpose,
};
use server_domain::{DoorError, IssuedTokens, SessionId};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::answer::{Body, Keep, send, send_json};
use crate::caller::{Caller, ClientOrigin};
use crate::deadline;
use crate::error::{ApiError, ApiResult};
use crate::routes::account::PasskeyView;
use crate::state::Shared;

fn door(state: &Shared) -> ApiResult<&Door> {
    state.door.as_ref().ok_or_else(|| ApiError::off("accounts"))
}

fn wire(found: SignedIn) -> SignedInWire {
    let SignedIn {
        identity, tokens, ..
    } = found;
    let IssuedTokens {
        access,
        refresh,
        expires_in,
    } = tokens;
    SignedInWire {
        user_id: identity.account.to_string(),
        email: identity.email,
        access_token: access,
        refresh_token: refresh,
        expires_in,
    }
}

/// `POST /v1/auth/password`.
pub async fn password(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<PasswordSignIn>,
) -> ApiResult<Response> {
    let mut found = deadline::store(door(&state)?.password_sign_in(
        &asked.email,
        &asked.password,
        from.as_origin(),
    ))
    .await?;
    state
        .mint_access_if_hybrid(
            found.session,
            found.identity.account,
            None,
            from.ip(),
            &mut found.tokens,
        )
        .await;
    send(&headers, &wire(found), Keep::Never)
}

/// `POST /v1/auth/code`.
pub async fn send_code(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<CodeSend>,
) -> ApiResult<Response> {
    let expires_in = deadline::store(door(&state)?.send_code(&asked.email, &from.address)).await?;
    send(&headers, &CodeSent { expires_in }, Keep::Never)
}

/// `POST /v1/auth/code/verify`.
pub async fn verify_code(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<CodeSignIn>,
) -> ApiResult<Response> {
    let mut found =
        deadline::store(door(&state)?.code_sign_in(&asked.email, &asked.code, from.as_origin()))
            .await?;
    state
        .mint_access_if_hybrid(
            found.session,
            found.identity.account,
            None,
            from.ip(),
            &mut found.tokens,
        )
        .await;
    send(&headers, &wire(found), Keep::Never)
}

/// `POST /v1/auth/signup`. The answer is the same for an address that has an account and one that
/// has none, so no tokens come back here: the device signs in with the password it just chose.
pub async fn sign_up(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<SignUp>,
) -> ApiResult<Response> {
    let new = SignUpAsk {
        email: &asked.email,
        password: &asked.password,
        first_name: &asked.first_name,
        last_name: &asked.last_name,
    };
    deadline::store(door(&state)?.sign_up(&new, from.as_origin())).await?;
    send(&headers, &Done { done: true }, Keep::Never)
}

/// `POST /v1/auth/refresh`. A failed store answers 503 and the device keeps its tokens.
pub async fn refresh(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<RefreshRequest>,
) -> ApiResult<Response> {
    let refresh_sid = asked
        .refresh_token
        .split_once('.')
        .and_then(|(id, _)| SessionId::parse(id).ok());
    let result = deadline::store(door(&state)?.refresh_for(&asked.refresh_token)).await;
    let (account, mut tokens) = match result {
        Ok(pair) => pair,
        Err(err) => {
            if err == ApiError::from(DoorError::SessionEnded)
                && let Some(sid) = refresh_sid
            {
                state.revoke_session_now(sid);
            }
            return Err(err);
        }
    };
    if let Some(sid) = refresh_sid {
        state
            .mint_access_if_hybrid(sid, account, None, from.ip(), &mut tokens)
            .await;
    }
    let answer = SignedInWire {
        user_id: account.to_string(),
        email: String::new(),
        access_token: tokens.access,
        refresh_token: tokens.refresh,
        expires_in: tokens.expires_in,
    };
    send(&headers, &answer, Keep::Never)
}

/// `POST /v1/auth/confirm`: a step up holds for its window, and a refresh never renews it.
pub async fn confirm(
    State(state): State<Shared>,
    Caller(member): Caller,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<Confirm>,
) -> ApiResult<Response> {
    let valid_s = deadline::store(door(&state)?.confirm(
        &member,
        asked.password.as_deref(),
        asked.code.as_deref(),
        &from.address,
    ))
    .await?;
    send(&headers, &Confirmed { valid_s }, Keep::Never)
}

/// `POST /v1/auth/recovery/start`.
pub async fn recovery_start(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<RecoveryStart>,
) -> ApiResult<Response> {
    deadline::store(door(&state)?.recovery_start(&asked.email, &from.address)).await?;
    send(&headers, &Done { done: true }, Keep::Never)
}

/// `POST /v1/auth/recovery/finish`.
pub async fn recovery_finish(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<RecoveryFinish>,
) -> ApiResult<Response> {
    deadline::store(door(&state)?.recovery_finish(
        &asked.email,
        &asked.code,
        &asked.new_password,
        &from.address,
    ))
    .await?;
    send(&headers, &Done { done: true }, Keep::Never)
}

/// `POST /v1/auth/device/code`. The screen shows the code even when it shows a QR code.
pub async fn device_code(
    State(state): State<Shared>,
    headers: HeaderMap,
    Body(asked): Body<DeviceCodeRequest>,
) -> ApiResult<Response> {
    let site = state
        .config
        .site_address
        .as_deref()
        .ok_or_else(|| ApiError::off("device_sign_in"))?;
    let started = deadline::store(door(&state)?.device_start(&asked.device_name)).await?;
    let verification_uri = format!("{}/activate", site.trim_end_matches('/'));
    let answer = DeviceCode {
        verification_uri_complete: format!("{verification_uri}?code={}", started.user_code),
        verification_uri,
        device_code: started.device_code,
        user_code: started.user_code,
        expires_in: DEVICE_CODE_S,
        interval: DEVICE_POLL_S,
    };
    send(&headers, &answer, Keep::Never)
}

/// `POST /v1/auth/device/token`.
pub async fn device_token(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<DeviceTokenRequest>,
) -> ApiResult<Response> {
    let poll = |word| DeviceTokenAnswer {
        signed_in: None,
        poll: Some(word),
    };
    let answer = match deadline::store(door(&state)?.device_poll(&asked.device_code)).await? {
        DevicePollState::Pending => poll(DevicePoll::AuthorizationPending),
        DevicePollState::SlowDown => poll(DevicePoll::SlowDown),
        DevicePollState::Denied => poll(DevicePoll::AccessDenied),
        DevicePollState::Expired => poll(DevicePoll::ExpiredToken),
        DevicePollState::Approved(mut found) => {
            state
                .mint_access_if_hybrid(
                    found.session,
                    found.identity.account,
                    None,
                    from.ip(),
                    &mut found.tokens,
                )
                .await;
            DeviceTokenAnswer {
                signed_in: Some(wire(*found)),
                poll: None,
            }
        }
    };
    send(&headers, &answer, Keep::Never)
}

/// `POST /v1/auth/device/approve`.
pub async fn device_approve(
    State(state): State<Shared>,
    Caller(member): Caller,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<DeviceDecision>,
) -> ApiResult<Response> {
    deadline::store(door(&state)?.device_approve(&member, &asked.user_code, &from.address)).await?;
    send(&headers, &Done { done: true }, Keep::Never)
}

/// `POST /v1/auth/device/deny`.
pub async fn device_deny(
    State(state): State<Shared>,
    Caller(member): Caller,
    from: ClientOrigin,
    headers: HeaderMap,
    Body(asked): Body<DeviceDecision>,
) -> ApiResult<Response> {
    deadline::store(door(&state)?.device_deny(&member, &asked.user_code, &from.address)).await?;
    send(&headers, &Done { done: true }, Keep::Never)
}

const PASSKEY_CHALLENGE_TTL_S: u64 = 300;

#[derive(Debug, Default, Deserialize)]
pub struct PasskeyStartAsk {
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PasskeyChallengeWire {
    pub challenge: String,
    pub rp_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyRegisterFinishAsk {
    pub challenge: String,
    pub credential_id: String,
    pub public_key: String,
    pub signature: String,
    #[serde(default)]
    pub sign_count: u32,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub transports: Vec<String>,
    #[serde(default)]
    pub aaguid: Option<Uuid>,
    #[serde(default)]
    pub backup_eligible: bool,
    #[serde(default)]
    pub backup_state: bool,
    #[serde(default)]
    pub authenticator_data: Option<String>,
    #[serde(default)]
    pub client_data_json: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyLoginFinishAsk {
    pub challenge: String,
    pub credential_id: String,
    pub signature: String,
    #[serde(default)]
    pub sign_count: u32,
    #[serde(default)]
    pub authenticator_data: Option<String>,
    #[serde(default)]
    pub client_data_json: Option<String>,
}

fn decode_b64(raw: &str, field: &'static str) -> ApiResult<Vec<u8>> {
    let bytes = URL_SAFE_NO_PAD
        .decode(raw)
        .or_else(|_| URL_SAFE.decode(raw))
        .or_else(|_| STANDARD.decode(raw))
        .map_err(|_| ApiError::bad(field))?;
    if bytes.is_empty() {
        return Err(ApiError::bad(field));
    }
    Ok(bytes)
}

fn map_webauthn_err(err: WebAuthnError) -> ApiError {
    match err {
        WebAuthnError::NotFound
        | WebAuthnError::ChallengeInvalid
        | WebAuthnError::SignCountRegression => DoorError::Unauthorized.into(),
        WebAuthnError::Duplicate => ApiError::refused("passkey_exists"),
        WebAuthnError::InvalidInput => ApiError::bad("passkey"),
        WebAuthnError::Unavailable => DoorError::Unavailable { retry_after_s: 2 }.into(),
    }
}

/// What the authenticator signed, and whether it says it checked who the person is.
fn build_signed_payload(
    challenge: &[u8],
    rp_id: &str,
    sign_count: u32,
    expected_client_type: &str,
    authenticator_data_b64: Option<&str>,
    client_data_json_b64: Option<&str>,
) -> ApiResult<(Vec<u8>, bool)> {
    match (authenticator_data_b64, client_data_json_b64) {
        (Some(auth_b64), Some(client_b64)) => {
            let auth_data = decode_b64(auth_b64, "authenticator_data")?;
            let client_json = decode_b64(client_b64, "client_data_json")?;
            if auth_data.len() < 37 {
                return Err(ApiError::bad("authenticator_data"));
            }
            let expected_rp_hash = Sha256::digest(rp_id.as_bytes());
            if auth_data[..32] != expected_rp_hash[..] {
                return Err(DoorError::Unauthorized.into());
            }
            if auth_data[32] & 0x01 == 0 {
                return Err(DoorError::Unauthorized.into());
            }
            let count_in_auth =
                u32::from_be_bytes([auth_data[33], auth_data[34], auth_data[35], auth_data[36]]);
            if count_in_auth != sign_count {
                return Err(DoorError::Unauthorized.into());
            }
            let parsed: serde_json::Value = serde_json::from_slice(&client_json)
                .map_err(|_| ApiError::bad("client_data_json"))?;
            let cd_type = parsed
                .get("type")
                .and_then(|v| v.as_str())
                .ok_or_else(|| ApiError::bad("client_data_json"))?;
            let cd_challenge = parsed
                .get("challenge")
                .and_then(|v| v.as_str())
                .ok_or_else(|| ApiError::bad("client_data_json"))?;
            if cd_type != expected_client_type
                || decode_b64(cd_challenge, "client_data_json")? != challenge
            {
                return Err(DoorError::Unauthorized.into());
            }
            let cd_hash = Sha256::digest(&client_json);
            let mut msg = Vec::with_capacity(auth_data.len() + cd_hash.len());
            msg.extend_from_slice(&auth_data);
            msg.extend_from_slice(&cd_hash);
            Ok((msg, auth_data[32] & 0x04 != 0))
        }
        (None, None) => {
            let mut msg = Vec::with_capacity(challenge.len() + rp_id.len() + 6);
            msg.extend_from_slice(challenge);
            msg.push(b'|');
            msg.extend_from_slice(rp_id.as_bytes());
            msg.push(b'|');
            msg.extend_from_slice(&sign_count.to_be_bytes());
            // This form carries no word about the person.
            Ok((msg, false))
        }
        _ => Err(ApiError::bad("webauthn")),
    }
}

fn verify_ed25519_sig(public_key: &[u8], signature: &[u8], msg: &[u8]) -> ApiResult<()> {
    let pk_bytes: [u8; 32] = public_key
        .try_into()
        .map_err(|_| ApiError::bad("public_key"))?;
    let vk = VerifyingKey::from_bytes(&pk_bytes).map_err(|_| ApiError::bad("public_key"))?;
    let sig = Signature::from_slice(signature).map_err(|_| DoorError::Unauthorized)?;
    vk.verify_strict(msg, &sig)
        .map_err(|_| ApiError::from(DoorError::Unauthorized))
}

/// `POST /v1/auth/passkeys/register/start`.
pub async fn passkey_register_start(
    State(state): State<Shared>,
    Caller(member): Caller,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let d = door(&state)?;
    deadline::store(d.require_not_kids(&member)).await?;
    d.require_step_up(&member)?;
    let mut challenge = vec![0u8; 32];
    rand::rng().fill_bytes(&mut challenge);
    let now = state.clock.now_ms();
    let created = deadline::store(async {
        state
            .webauthn
            .create_challenge(&NewWebAuthnChallenge {
                user_id: Some(member.account()),
                purpose: WebAuthnPurpose::Registration,
                challenge: challenge.clone(),
                rp_id: state.webauthn_rp_id.clone(),
                expires_at_ms: now.saturating_add(PASSKEY_CHALLENGE_TTL_S * 1000),
                created_at_ms: now,
            })
            .await
            .map_err(map_webauthn_err)
    })
    .await?;
    let answer = PasskeyChallengeWire {
        challenge: URL_SAFE_NO_PAD.encode(created.challenge),
        rp_id: created.rp_id,
        user_id: Some(member.account().to_string()),
        expires_in: PASSKEY_CHALLENGE_TTL_S,
    };
    send_json(&headers, &answer, Keep::Never)
}

/// `POST /v1/auth/passkeys/register/finish`.
pub async fn passkey_register_finish(
    State(state): State<Shared>,
    Caller(member): Caller,
    headers: HeaderMap,
    axum::Json(asked): axum::Json<PasskeyRegisterFinishAsk>,
) -> ApiResult<Response> {
    let d = door(&state)?;
    deadline::store(d.require_not_kids(&member)).await?;
    d.require_step_up(&member)?;
    let challenge_bytes = decode_b64(&asked.challenge, "challenge")?;
    let credential_id = decode_b64(&asked.credential_id, "credential_id")?;
    let public_key = decode_b64(&asked.public_key, "public_key")?;
    let signature = decode_b64(&asked.signature, "signature")?;
    if public_key.len() != 32 {
        return Err(ApiError::bad("public_key"));
    }
    let (msg, _) = build_signed_payload(
        &challenge_bytes,
        &state.webauthn_rp_id,
        asked.sign_count,
        "webauthn.create",
        asked.authenticator_data.as_deref(),
        asked.client_data_json.as_deref(),
    )?;
    verify_ed25519_sig(&public_key, &signature, &msg)?;

    let now = state.clock.now_ms();
    let consumed = deadline::store(async {
        state
            .webauthn
            .consume_challenge(
                &challenge_bytes,
                WebAuthnPurpose::Registration,
                &state.webauthn_rp_id,
                now,
            )
            .await
            .map_err(map_webauthn_err)
    })
    .await?;
    if consumed.user_id != Some(member.account()) {
        return Err(DoorError::Unauthorized.into());
    }

    let created = deadline::store(async {
        state
            .webauthn
            .insert_credential(&NewWebAuthnCredential {
                user_id: member.account(),
                credential_id,
                public_key_cose: public_key,
                sign_count: asked.sign_count,
                transports: asked.transports,
                aaguid: asked.aaguid,
                backup_eligible: asked.backup_eligible,
                backup_state: asked.backup_state,
                label: asked.label,
                created_at_ms: now,
            })
            .await
            .map_err(map_webauthn_err)
    })
    .await?;

    send_json(&headers, &PasskeyView::from(created), Keep::Never)
}

/// `POST /v1/auth/passkeys/login/start`.
pub async fn passkey_login_start(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
) -> ApiResult<Response> {
    door(&state)?.meter_call(&from.address)?;
    let mut challenge = vec![0u8; 32];
    rand::rng().fill_bytes(&mut challenge);
    let now = state.clock.now_ms();
    let created = deadline::store(async {
        state
            .webauthn
            .create_challenge(&NewWebAuthnChallenge {
                user_id: None,
                purpose: WebAuthnPurpose::Authentication,
                challenge,
                rp_id: state.webauthn_rp_id.clone(),
                expires_at_ms: now.saturating_add(PASSKEY_CHALLENGE_TTL_S * 1000),
                created_at_ms: now,
            })
            .await
            .map_err(map_webauthn_err)
    })
    .await?;
    let answer = PasskeyChallengeWire {
        challenge: URL_SAFE_NO_PAD.encode(created.challenge),
        rp_id: created.rp_id,
        user_id: None,
        expires_in: PASSKEY_CHALLENGE_TTL_S,
    };
    send_json(&headers, &answer, Keep::Never)
}

/// `POST /v1/auth/passkeys/login/finish`.
pub async fn passkey_login_finish(
    State(state): State<Shared>,
    from: ClientOrigin,
    headers: HeaderMap,
    axum::Json(asked): axum::Json<PasskeyLoginFinishAsk>,
) -> ApiResult<Response> {
    let challenge_bytes = decode_b64(&asked.challenge, "challenge")?;
    let cred_bytes = decode_b64(&asked.credential_id, "credential_id")?;
    let sig_bytes = decode_b64(&asked.signature, "signature")?;
    let now = state.clock.now_ms();

    let _consumed = deadline::store(async {
        state
            .webauthn
            .consume_challenge(
                &challenge_bytes,
                WebAuthnPurpose::Authentication,
                &state.webauthn_rp_id,
                now,
            )
            .await
            .map_err(map_webauthn_err)
    })
    .await?;

    let cred = deadline::store(async {
        state
            .webauthn
            .find_credential_by_id(&cred_bytes)
            .await
            .map_err(map_webauthn_err)
    })
    .await?
    .ok_or(DoorError::Unauthorized)?;

    let (msg, checked) = build_signed_payload(
        &challenge_bytes,
        &state.webauthn_rp_id,
        asked.sign_count,
        "webauthn.get",
        asked.authenticator_data.as_deref(),
        asked.client_data_json.as_deref(),
    )?;
    verify_ed25519_sig(&cred.public_key_cose, &sig_bytes, &msg)?;

    deadline::store(async {
        state
            .webauthn
            .update_sign_count(&cred_bytes, asked.sign_count, now)
            .await
            .map_err(map_webauthn_err)
    })
    .await?;

    let mut found =
        deadline::store(door(&state)?.passkey_sign_in(cred.user_id, checked, from.as_origin()))
            .await?;
    state
        .mint_access_if_hybrid(
            found.session,
            found.identity.account,
            None,
            from.ip(),
            &mut found.tokens,
        )
        .await;
    send(&headers, &wire(found), Keep::Never)
}
