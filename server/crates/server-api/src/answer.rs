//! How a good answer leaves: protobuf on `/v1/*` by default (decision 82, D7), with optional
//! JSON inspection when `DEV_JSON=true`, cache headers per route kind, `Vary: Accept`, and an ETag
//! per encoded representation where a client may hold it.

use axum::body::Bytes;
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use contract::error::ErrorCode;
use contract_proto::convert::{ConvertError, PROTOBUF_MEDIA_TYPE, ProtoWire};
use serde::Serialize;
use server_rules::answer::Cleared;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::page_wire::Paged;
use crate::pressed::{Way, brotli, gzip};
use crate::state::Shared;

/// Internal header stamped exclusively by `guard` (after stripping any client-supplied value) when
/// `DEV_JSON=true` and the caller did not ask for protobuf.
pub(crate) const DEV_JSON_HEADER: &str = "x-streams-dev-json";

pub(crate) fn wants_dev_json(headers: &HeaderMap) -> bool {
    headers.contains_key(DEV_JSON_HEADER)
}

/// Who may keep an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Anyone, for this many seconds.
    Public(u32),
    /// Anyone, for `max_age` seconds plus `swr` stale-while-revalidate seconds.
    PublicSwr { max_age: u32, swr: u32 },
    /// The client only, and it asks again with its ETag.
    Private,
    /// Nobody: tokens and account answers.
    Never,
}

/// One pre-serialized representation paired with its `ETag`, and pressed each way a client may read.
#[derive(Clone, Debug)]
pub struct PreEncodedVariant {
    pub raw: Bytes,
    pub gzip: Option<Bytes>,
    pub br: Option<Bytes>,
    pub etag: HeaderValue,
    pub content_type: HeaderValue,
}

/// Pre-encoded protobuf (production default) and JSON (`DEV_JSON=true`) representations for O(1)
/// zero-copy cache hits.
#[derive(Clone, Debug)]
pub struct PreEncodedResponse {
    pub proto: Option<PreEncodedVariant>,
    pub json: PreEncodedVariant,
}

/// Alias kept for existing cache fields.
pub type CachedSlice = PreEncodedResponse;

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

fn compute_etag_header(body: &[u8]) -> HeaderValue {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(body);
    let mut buf = [0u8; 26];
    buf[0] = b'"';
    for (i, &b) in digest.iter().take(12).enumerate() {
        buf[1 + i * 2] = HEX[(b >> 4) as usize];
        buf[2 + i * 2] = HEX[(b & 0x0f) as usize];
    }
    buf[25] = b'"';
    HeaderValue::from_bytes(&buf).unwrap_or_else(|_| HeaderValue::from_static("\"0\""))
}

/// True when the client says it holds the body of this tag.
pub(crate) fn holds(request: &HeaderMap, tag: &HeaderValue) -> bool {
    request
        .get(IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(',')
                .any(|one| one.trim().as_bytes() == tag.as_bytes())
        })
}

fn cache_control_header(keep: Keep) -> Option<HeaderValue> {
    match keep {
        Keep::Public(300) => Some(HeaderValue::from_static("public, max-age=300")),
        Keep::Public(3600) => Some(HeaderValue::from_static("public, max-age=3600")),
        Keep::Public(seconds) => HeaderValue::from_str(&format!("public, max-age={seconds}")).ok(),
        Keep::PublicSwr {
            max_age: 30,
            swr: 60,
        } => Some(HeaderValue::from_static(
            "public, max-age=30, stale-while-revalidate=60",
        )),
        Keep::PublicSwr {
            max_age: 3600,
            swr: 60,
        } => Some(HeaderValue::from_static(
            "public, max-age=3600, stale-while-revalidate=60",
        )),
        Keep::PublicSwr { max_age, swr } => HeaderValue::from_str(&format!(
            "public, max-age={max_age}, stale-while-revalidate={swr}"
        ))
        .ok(),
        Keep::Private => Some(HeaderValue::from_static("private, no-cache")),
        Keep::Never => Some(HeaderValue::from_static("no-store")),
    }
}

/// Name the request headers a `public` answer was made from, beyond those of its encoding, so a
/// held copy is not handed to a request it was not made for.
#[must_use]
pub fn varying(mut response: Response, names: &'static str) -> Response {
    response
        .headers_mut()
        .append(VARY, HeaderValue::from_static(names));
    response
}

fn finish_response(
    request: &HeaderMap,
    body: Vec<u8>,
    content_type: &'static str,
    keep: Keep,
    vary_accept: bool,
) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    if vary_accept {
        headers.insert(VARY, HeaderValue::from_static("Accept"));
    }
    if let Some(value) = cache_control_header(keep) {
        headers.insert(CACHE_CONTROL, value);
    }
    if keep == Keep::Never {
        return (StatusCode::OK, headers, body).into_response();
    }
    let tag = compute_etag_header(&body);
    headers.insert(ETAG, tag.clone());
    if holds(request, &tag) {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    (StatusCode::OK, headers, body).into_response()
}

/// How much work pressing a kept answer is worth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effort {
    /// None: this is the copy a developer reads.
    None,
    /// Kept for a while, among many like it.
    Once,
    /// The same for everyone, and seldom changed.
    Most,
}

/// The gzip level and the Brotli quality of a body pressed once for everyone. The levels above
/// these take ten times as long for a tenth less.
const MOST_GZIP: u32 = 9;
const MOST_BROTLI: i32 = 9;
/// The gzip level of a body kept among many like it.
const ONCE_GZIP: u32 = 6;

fn preencode_variant(
    raw: Vec<u8>,
    content_type: &'static str,
    effort: Effort,
) -> PreEncodedVariant {
    let raw = Bytes::from(raw);
    PreEncodedVariant {
        gzip: match effort {
            Effort::None => None,
            Effort::Once => gzip(&raw, ONCE_GZIP),
            Effort::Most => gzip(&raw, MOST_GZIP),
        },
        br: (effort == Effort::Most)
            .then(|| brotli(&raw, MOST_BROTLI))
            .flatten(),
        etag: compute_etag_header(&raw),
        content_type: HeaderValue::from_static(content_type),
        raw,
    }
}

fn preencoded(proto: Vec<u8>, json: Vec<u8>, effort: Effort) -> PreEncodedResponse {
    PreEncodedResponse {
        proto: Some(preencode_variant(proto, PROTOBUF_MEDIA_TYPE, effort)),
        json: preencode_variant(json, "application/json", Effort::None),
    }
}

/// Serialize a public contract value once, as protobuf pressed hard and as JSON, so that sending it
/// copies nothing.
///
/// # Errors
/// Returns `ApiError` if serialization fails.
pub fn encode_precompressed<T: Serialize + ProtoWire>(value: &T) -> ApiResult<PreEncodedResponse> {
    let proto = value
        .encode_proto()
        .map_err(|_| ApiError::bad("unwritable"))?;
    let json = serde_json::to_vec(value).map_err(|_| ApiError::bad("unwritable"))?;
    Ok(preencoded(proto, json, Effort::Most))
}

/// Serialize a rule-cleared value once, as pressed protobuf and as JSON, for the visitors it is the
/// same for.
///
/// # Errors
/// Returns `ApiError` if serialization fails.
pub fn encode_cleared_precompressed<T: Cleared>(value: &T) -> ApiResult<PreEncodedResponse>
where
    T::Wire: ProtoWire,
{
    let proto = value
        .cleared_wire()
        .encode_proto()
        .map_err(|_| ApiError::bad("unwritable"))?;
    let json = serde_json::to_vec(value).map_err(|_| ApiError::bad("unwritable"))?;
    Ok(preencoded(proto, json, Effort::Once))
}

/// The same for a page, from tiles written before.
///
/// # Errors
/// Returns `ApiError` if serialization fails.
pub(crate) fn encode_page_precompressed<T: Paged>(page: &T) -> ApiResult<PreEncodedResponse> {
    let proto = page.written().map_err(|_| ApiError::bad("unwritable"))?;
    let json = serde_json::to_vec(page).map_err(|_| ApiError::bad("unwritable"))?;
    Ok(preencoded(proto, json, Effort::Once))
}

/// Send a pre-encoded, pre-compressed [`PreEncodedResponse`] with `O(1)` `Bytes` refcount clone,
/// `Vary: Accept, Accept-Encoding`, `ETag`, `Cache-Control`, and `304 Not Modified` handling.
#[must_use]
pub fn send_cached_slice(request: &HeaderMap, slice: &PreEncodedResponse, keep: Keep) -> Response {
    let variant = if wants_dev_json(request) {
        &slice.json
    } else {
        slice.proto.as_ref().unwrap_or(&slice.json)
    };
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, variant.content_type.clone());
    if let Some(value) = cache_control_header(keep) {
        headers.insert(CACHE_CONTROL, value);
    }
    headers.insert(VARY, HeaderValue::from_static("Accept, Accept-Encoding"));
    if keep != Keep::Never {
        headers.insert(ETAG, variant.etag.clone());
        if holds(request, &variant.etag) {
            return (StatusCode::NOT_MODIFIED, headers).into_response();
        }
    }
    for (way, small) in [(Way::Brotli, &variant.br), (Way::Gzip, &variant.gzip)] {
        if let Some(small) = small
            && way.read_by(request)
        {
            way.mark(&mut headers);
            return (StatusCode::OK, headers, small.clone()).into_response();
        }
    }
    (StatusCode::OK, headers, variant.raw.clone()).into_response()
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
    send_as(request, value, || value.encode_proto(), keep)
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
    send_as(request, value, || value.cleared_wire().encode_proto(), keep)
}

/// The same for a page, from tiles written before.
///
/// # Errors
/// The page could not be written.
pub(crate) fn send_page<T: Paged>(
    request: &HeaderMap,
    page: &T,
    keep: Keep,
) -> ApiResult<Response> {
    send_as(request, page, || page.written(), keep)
}

fn send_as<T: Serialize>(
    request: &HeaderMap,
    value: &T,
    proto: impl FnOnce() -> Result<Vec<u8>, ConvertError>,
    keep: Keep,
) -> ApiResult<Response> {
    let (body, kind) = if wants_dev_json(request) {
        (serde_json::to_vec(value).ok(), "application/json")
    } else {
        (proto().ok(), PROTOBUF_MEDIA_TYPE)
    };
    let body = body.ok_or_else(|| ApiError::bad("unwritable"))?;
    Ok(finish_response(request, body, kind, keep, true))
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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use axum::http::header::{ACCEPT_ENCODING, CONTENT_ENCODING, VARY};
    use tower::ServiceExt as _;

    use super::*;

    #[derive(Serialize)]
    struct SamplePayload {
        items: Vec<String>,
        note: String,
    }

    fn large_sample() -> SamplePayload {
        SamplePayload {
            items: (0..120)
                .map(|i| format!("sample-catalog-item-description-{i:04}-repeated-text"))
                .collect(),
            note: String::from(
                "Repeated text for realistic Brotli compression ratio verification.",
            ),
        }
    }

    #[tokio::test]
    async fn preencoded_serves_br_raw_and_304_without_double_compression() {
        let sample = large_sample();
        let json_raw = serde_json::to_vec(&sample).unwrap();
        let slice = PreEncodedResponse {
            proto: None,
            json: preencode_variant(json_raw, "application/json", Effort::Most),
        };
        let br = slice.json.br.as_ref().expect("br bytes precomputed");
        assert!(br.len() < slice.json.raw.len());

        let mut br_req = HeaderMap::new();
        br_req.insert(ACCEPT_ENCODING, HeaderValue::from_static("gzip, br"));
        let resp_br = send_cached_slice(&br_req, &slice, Keep::Public(300));
        assert_eq!(resp_br.status(), StatusCode::OK);
        assert_eq!(resp_br.headers().get(CONTENT_ENCODING).unwrap(), "br");
        assert_eq!(
            resp_br.headers().get(VARY).unwrap(),
            "Accept, Accept-Encoding"
        );
        let body_br = axum::body::to_bytes(resp_br.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body_br, *br);

        // The layer around every route leaves a pressed body as it is.
        let app = axum::Router::new()
            .route(
                "/",
                axum::routing::get({
                    let slice = slice.clone();
                    move |headers: HeaderMap| async move {
                        send_cached_slice(&headers, &slice, Keep::Public(300))
                    }
                }),
            )
            .layer(axum::middleware::from_fn_with_state(
                crate::pressed::Pressed::default(),
                crate::pressed::layer,
            ));
        for (reads, way, body) in [
            ("br", "br", br),
            ("gzip", "gzip", slice.json.gzip.as_ref().unwrap()),
        ] {
            let request = axum::http::Request::builder()
                .uri("/")
                .header(ACCEPT_ENCODING, reads)
                .body(axum::body::Body::empty())
                .unwrap();
            let sent = app.clone().oneshot(request).await.unwrap();
            assert_eq!(sent.headers().get(CONTENT_ENCODING).unwrap(), way);
            let sent = axum::body::to_bytes(sent.into_body(), usize::MAX).await;
            assert_eq!(sent.unwrap(), *body);
        }

        // q=0 refuses br and gets raw identity bytes.
        let mut q0_req = HeaderMap::new();
        q0_req.insert(ACCEPT_ENCODING, HeaderValue::from_static("br;q=0"));
        let resp_raw = send_cached_slice(&q0_req, &slice, Keep::Public(300));
        assert_eq!(resp_raw.status(), StatusCode::OK);
        assert!(resp_raw.headers().get(CONTENT_ENCODING).is_none());
        let body_raw = axum::body::to_bytes(resp_raw.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body_raw, slice.json.raw);

        // If-None-Match yields 304 Not Modified with empty body.
        let mut etag_req = HeaderMap::new();
        etag_req.insert(IF_NONE_MATCH, slice.json.etag.clone());
        let resp_304 = send_cached_slice(&etag_req, &slice, Keep::Public(300));
        assert_eq!(resp_304.status(), StatusCode::NOT_MODIFIED);
    }

    #[tokio::test]
    async fn microbench_preencoded_vs_serialize_and_compress_br() {
        let sample = large_sample();
        let json_raw = serde_json::to_vec(&sample).unwrap();
        let slice = PreEncodedResponse {
            proto: None,
            json: preencode_variant(json_raw, "application/json", Effort::Most),
        };
        let mut req_headers = HeaderMap::new();
        req_headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("br"));
        let iters = 200usize;

        let t0 = Instant::now();
        let mut uncached_bytes = 0usize;
        for _ in 0..iters {
            let raw = Bytes::from(serde_json::to_vec(&sample).unwrap());
            let br = brotli(&raw, MOST_BROTLI).unwrap();
            uncached_bytes += br.len();
        }
        let uncached_ns = t0.elapsed().as_nanos() / iters as u128;

        let t1 = Instant::now();
        let mut cached_bytes = 0usize;
        for _ in 0..iters {
            let resp = send_cached_slice(&req_headers, &slice, Keep::Public(300));
            cached_bytes += resp.headers().len();
        }
        let cached_ns = t1.elapsed().as_nanos() / iters as u128;

        assert!(uncached_bytes > 0 && cached_bytes > 0);
        eprintln!(
            "BENCH preencoded_br iters={iters} serialize_plus_br_ns={uncached_ns} cached_hit_ns={cached_ns} raw_bytes={} br_bytes={}",
            slice.json.raw.len(),
            slice.json.br.as_ref().map_or(0, Bytes::len),
        );
    }
}
