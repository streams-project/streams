//! How a good answer leaves: protobuf on `/v1/*` by default (decision 82, D7), with optional
//! JSON inspection when `DEV_JSON=true`, cache headers per route kind, `Vary: Accept`, and an ETag
//! per encoded representation where a client may hold it.

use axum::body::Bytes;
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use contract::error::ErrorCode;
use contract_proto::convert::{PROTOBUF_MEDIA_TYPE, ProtoWire};
use serde::Serialize;
use server_rules::answer::Cleared;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::state::Shared;

/// Internal header stamped exclusively by `guard` (after stripping any client-supplied value) when
/// `DEV_JSON=true` and the caller did not ask for protobuf.
pub(crate) const DEV_JSON_HEADER: &str = "x-streams-dev-json";

fn use_dev_json(headers: &HeaderMap) -> bool {
    headers.contains_key(DEV_JSON_HEADER)
}

/// Who may keep an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Anyone, for this many seconds.
    Public(u32),
    /// The client only, and it asks again with its ETag.
    Private,
    /// Nobody: tokens and account answers.
    Never,
}

/// True when the request's `Accept` header asks for `application/x-protobuf` (not rejected with `q=0`).
#[must_use]
pub(crate) fn wants_protobuf(headers: &HeaderMap) -> bool {
    headers
        .get_all(ACCEPT)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|item| {
            let mut parts = item.split(';');
            let media = parts.next().map(str::trim).unwrap_or("");
            if !media.eq_ignore_ascii_case(PROTOBUF_MEDIA_TYPE) {
                return false;
            }
            !parts.any(|param| {
                let mut kv = param.splitn(2, '=');
                let k = kv.next().map(str::trim).unwrap_or("");
                let v = kv.next().map(str::trim).unwrap_or("");
                k.eq_ignore_ascii_case("q") && v.parse::<f32>().is_ok_and(|q| q <= 0.0)
            })
        })
}

fn is_protobuf_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::trim)
        .is_some_and(|media| media.eq_ignore_ascii_case(PROTOBUF_MEDIA_TYPE))
}

fn finish_response(
    request: &HeaderMap,
    body: Vec<u8>,
    content_type: &'static str,
    keep: Keep,
    vary_accept: bool,
) -> Response {
    let policy = match keep {
        Keep::Public(seconds) => format!("public, max-age={seconds}"),
        Keep::Private => String::from("private, no-cache"),
        Keep::Never => String::from("no-store"),
    };
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    if vary_accept {
        headers.insert(VARY, HeaderValue::from_static("Accept"));
    }
    if let Ok(value) = HeaderValue::from_str(&policy) {
        headers.insert(CACHE_CONTROL, value);
    }
    if keep == Keep::Never {
        return (StatusCode::OK, headers, body).into_response();
    }
    let tag: String = Sha256::digest(&body)
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect();
    let tag = format!("\"{tag}\"");
    if let Ok(value) = HeaderValue::from_str(&tag) {
        headers.insert(ETAG, value);
    }
    let held = request
        .get(IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(',').any(|one| one.trim() == tag));
    if held {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    (StatusCode::OK, headers, body).into_response()
}

/// Send a contract wire value that holds no title, speaking protobuf in production (and JSON only
/// when `DEV_JSON=true` and the caller did not request protobuf).
///
/// # Errors
/// The value could not be written.
pub fn send<T: Serialize + ProtoWire>(
    request: &HeaderMap,
    value: &T,
    keep: Keep,
) -> ApiResult<Response> {
    if use_dev_json(request) {
        let body = serde_json::to_vec(value).map_err(|_| ApiError::bad("unwritable"))?;
        Ok(finish_response(
            request,
            body,
            "application/json",
            keep,
            true,
        ))
    } else {
        let body = value
            .encode_proto()
            .map_err(|_| ApiError::bad("unwritable"))?;
        Ok(finish_response(
            request,
            body,
            PROTOBUF_MEDIA_TYPE,
            keep,
            true,
        ))
    }
}

/// Send a value that passed the rules. Every answer holding a title or an image comes through
/// here, so a route cannot hand out a value the rules did not build.
///
/// # Errors
/// The value could not be written.
pub fn send_cleared<T: Cleared>(request: &HeaderMap, value: &T, keep: Keep) -> ApiResult<Response>
where
    T::Wire: ProtoWire,
{
    if use_dev_json(request) {
        let body = serde_json::to_vec(value).map_err(|_| ApiError::bad("unwritable"))?;
        Ok(finish_response(
            request,
            body,
            "application/json",
            keep,
            true,
        ))
    } else {
        let body = value
            .cleared_wire()
            .encode_proto()
            .map_err(|_| ApiError::bad("unwritable"))?;
        Ok(finish_response(
            request,
            body,
            PROTOBUF_MEDIA_TYPE,
            keep,
            true,
        ))
    }
}

/// Send a JSON-only payload (internal operator snapshots or extended GDPR JSON export).
///
/// # Errors
/// The value could not be written.
pub fn send_json<T: Serialize>(request: &HeaderMap, value: &T, keep: Keep) -> ApiResult<Response> {
    let body = serde_json::to_vec(value).map_err(|_| ApiError::bad("unwritable"))?;
    Ok(finish_response(
        request,
        body,
        "application/json",
        keep,
        true,
    ))
}

/// A contract request body (`application/x-protobuf` in production, or JSON when `DEV_JSON=true`).
/// A body that does not decode or fails schema validation is a bad request in the one error shape.
#[derive(Clone, Copy, Debug)]
pub struct Body<T>(pub T);

impl<T> axum::extract::FromRequest<Shared> for Body<T>
where
    T: serde::de::DeserializeOwned + ProtoWire,
{
    type Rejection = ApiError;

    async fn from_request(request: axum::extract::Request, state: &Shared) -> ApiResult<Self> {
        if is_protobuf_content_type(request.headers()) {
            let bytes = Bytes::from_request(request, state)
                .await
                .map_err(|_| ApiError::bad("body"))?;
            let value = T::decode_proto(&bytes).map_err(|_| ApiError::bad("body"))?;
            return Ok(Self(value));
        }
        if !state.config.dev_json {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                ErrorCode::BadRequest,
                "media_type",
            ));
        }
        let axum::Json(value) = axum::Json::<T>::from_request(request, state)
            .await
            .map_err(|_| ApiError::bad("body"))?;
        Ok(Self(value))
    }
}
