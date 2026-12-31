//! Who is calling: the bearer token, the client headers and the one trusted address.

use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use contract::client::DeviceClass;
use server_accounts::{AccessDecision, Door, HybridClaims, Member, ProfileScope};
use server_domain::DoorError;
use server_rules::{RuleError, Viewer};

use crate::deadline;
use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// Shortest and longest token the door reads. Anything else counts as no token.
const TOKEN_MIN: usize = 20;
const TOKEN_MAX: usize = 4096;

/// The token of a request: `Bearer` or `bearer`, trimmed, 20 to 4,096 bytes, no spaces.
#[must_use]
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?
        .trim();
    let fits = (TOKEN_MIN..=TOKEN_MAX).contains(&token.len());
    (fits && !token.contains(char::is_whitespace)).then_some(token)
}

/// The class a client states. Unknown words read as `Unknown`.
#[must_use]
pub fn client_class(headers: &HeaderMap) -> DeviceClass {
    headers
        .get("client-class")
        .and_then(|value| value.to_str().ok())
        .and_then(|word| {
            serde_json::from_value(serde_json::Value::from(word.to_ascii_lowercase())).ok()
        })
        .unwrap_or(DeviceClass::Unknown)
}

/// Where a request comes from: the one header the front proxy sets, else the peer.
#[derive(Clone, Debug)]
pub struct ClientOrigin {
    pub address: String,
    pub device: String,
}

impl ClientOrigin {
    /// The form the door reads.
    #[must_use]
    pub fn as_origin(&self) -> server_accounts::Origin<'_> {
        server_accounts::Origin {
            address: &self.address,
            device: &self.device,
        }
    }

    /// Parse the trusted client IP if present.
    #[must_use]
    pub fn ip(&self) -> Option<std::net::IpAddr> {
        self.address.parse().ok()
    }
}

/// The address of a request.
#[must_use]
pub fn address_of(
    state: &Shared,
    parts_headers: &HeaderMap,
    peer: Option<std::net::IpAddr>,
) -> String {
    let header = state.config.address_header.as_deref().and_then(|name| {
        let value = parts_headers.get(name)?.to_str().ok()?;
        value.split(',').next().map(|first| first.trim().to_owned())
    });
    header
        .or_else(|| peer.map(|ip| ip.to_string()))
        .unwrap_or_else(|| String::from("?"))
}

/// Zero-allocation client IP extraction matching [`address_of`] header precedence.
#[must_use]
pub fn client_ip_of(
    state: &Shared,
    parts_headers: &HeaderMap,
    peer: Option<std::net::IpAddr>,
) -> Option<std::net::IpAddr> {
    if let Some(name) = state.config.address_header.as_deref()
        && let Some(raw) = parts_headers.get(name).and_then(|v| v.to_str().ok())
    {
        let first = raw.split(',').next().map(str::trim).unwrap_or_default();
        return first.parse().ok();
    }
    peer
}

impl FromRequestParts<Shared> for ClientOrigin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> ApiResult<Self> {
        let peer = parts
            .extensions
            .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
            .map(|info| info.0.ip());
        let device = parts
            .headers
            .get("client-app")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        Ok(Self {
            address: address_of(state, &parts.headers, peer),
            device: device.chars().take(120).collect(),
        })
    }
}

fn door(state: &Shared) -> ApiResult<&Door> {
    state.door.as_ref().ok_or_else(|| ApiError::off("accounts"))
}

async fn authenticate_ht1(
    parts: &Parts,
    state: &Shared,
    door: &Door,
    token: &str,
) -> ApiResult<Option<(HybridClaims, Member, bool)>> {
    if !token.starts_with("ht1.") {
        return Ok(None);
    }
    let Some((ring, cache)) = &state.hybrid_auth else {
        return Ok(None);
    };
    let peer = parts
        .extensions
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|info| info.0.ip());
    let ip = client_ip_of(state, &parts.headers, peer);
    let decision = cache
        .verify_and_check_with_ip(ring, token, state.clock.now_ms(), ip)
        .map_err(|_| DoorError::Unauthorized)?;
    match decision {
        AccessDecision::Verified(claims) => {
            // The snapshot knows accounts, not the one device that was signed out somewhere else.
            let member =
                deadline::store(door.member_known(claims.session_id, claims.account_id)).await?;
            Ok(Some((claims, member, true)))
        }
        AccessDecision::VerifyWithDb(claims) => {
            let member =
                deadline::store(door.member_by_session(claims.session_id, claims.account_id))
                    .await?;
            state.check_db_epoch_ok(&claims).await?;
            Ok(Some((claims, member, false)))
        }
    }
}

/// A signed in caller, with or without a profile.
#[derive(Clone, Debug)]
pub struct Caller(pub Member);

impl FromRequestParts<Shared> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> ApiResult<Self> {
        let door = door(state)?;
        let token = bearer(&parts.headers).ok_or(DoorError::Unauthorized)?;
        if let Some((_, member, _)) = authenticate_ht1(parts, state, door, token).await? {
            return Ok(Self(member));
        }
        Ok(Self(deadline::store(door.member(token)).await?))
    }
}

/// A caller with an active profile. A session with none is refused here, before any handler.
#[derive(Clone, Debug)]
pub struct Watching {
    pub member: Member,
    pub scope: ProfileScope,
}

impl FromRequestParts<Shared> for Watching {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> ApiResult<Self> {
        let door = door(state)?;
        let token = bearer(&parts.headers).ok_or(DoorError::Unauthorized)?;
        if let Some((claims, member, verified_locally)) =
            authenticate_ht1(parts, state, door, token).await?
        {
            if verified_locally {
                let profile_id = claims.profile_id.or_else(|| {
                    state.cached_session_profile(
                        claims.session_id,
                        claims.account_id,
                        claims.permission_epoch,
                    )
                });
                if let Some(pid) = profile_id
                    && let Some(cached) = state.cached_profile_scope(
                        claims.account_id,
                        pid,
                        claims.session_id,
                        claims.permission_epoch,
                    )
                {
                    return Ok(Self {
                        member: cached.member,
                        scope: cached.scope,
                    });
                }
                let scope = deadline::store(door.scope(&member)).await?;
                state.store_profile_scope(
                    claims.session_id,
                    claims.account_id,
                    claims.permission_epoch,
                    member.clone(),
                    scope.clone(),
                );
                return Ok(Self { member, scope });
            }
            let scope = deadline::store(door.scope(&member)).await?;
            return Ok(Self { member, scope });
        }
        let member = deadline::store(door.member(token)).await?;
        let scope = deadline::store(door.scope(&member)).await?;
        Ok(Self { member, scope })
    }
}

/// Build a [`Viewer`] from a verified [`ProfileScope`].
///
/// # Errors
/// The profile's age limit cannot be read.
pub(crate) fn viewer_of(scope: &ProfileScope) -> Result<Viewer, RuleError> {
    Viewer::of_parts(
        scope.age_limit(),
        scope.maturity(),
        scope.kind(),
        scope.blocked_names(),
    )
}

/// Whoever may read a title: a watching member, or a visitor where the deployer allows visitors.
#[derive(Clone, Debug)]
pub struct Reader {
    pub viewer: Viewer,
    /// None for a visitor.
    pub watching: Option<Watching>,
}

impl Reader {
    /// Whom an answer is kept for when it says nothing of the person who asked. Everyone at a tier
    /// sees the same, except one who blocked a name: that answer is theirs alone.
    #[must_use]
    pub fn apart(&self) -> Option<&Watching> {
        self.watching.as_ref().filter(|_| self.viewer.blocks_any())
    }
}

impl FromRequestParts<Shared> for Reader {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &Shared) -> ApiResult<Self> {
        let visitor = (!state.config.accounts_required)
            .then_some(state.config.visitor_tier)
            .flatten();
        if let (Some(tier), None) = (visitor, bearer(&parts.headers)) {
            return Ok(Self {
                viewer: Viewer::visitor(tier),
                watching: None,
            });
        }
        let watching = Watching::from_request_parts(parts, state).await?;
        Ok(Self {
            viewer: viewer_of(&watching.scope)?,
            watching: Some(watching),
        })
    }
}
