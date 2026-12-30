//! Compressed bodies kept by what they hold. An answer's `ETag` is the hash of its body, so two
//! answers with one tag are one body, and pressing it again only spends the processor: the
//! same home page read twice, or the same title page read by a hundred viewers, is pressed once.

use std::io::Write as _;

use axum::body::{Body, Bytes, HttpBody as _, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::{CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};
use moka::sync::Cache;

use crate::answer::accepts_brotli;

/// Memory for kept bodies.
const KEPT_BYTES: u64 = 32 * 1024 * 1024;
/// What an entry costs beside its body.
const ENTRY_BYTES: usize = 160;
/// A smaller body gains less than its header costs.
const LEAST: u64 = 256;
/// A larger one is a file, not an answer.
const MOST: u64 = 4 * 1024 * 1024;
/// The level the router presses other answers at.
const QUALITY: i32 = 4;
/// Two to this many bytes is the window, enough for the largest page.
const WINDOW: i32 = 19;

/// Pressed bodies by the hash in their tag and by their type.
#[derive(Clone)]
pub struct Pressed(Cache<(HeaderValue, HeaderValue), Bytes>);

impl Default for Pressed {
    fn default() -> Self {
        Self(
            Cache::builder()
                .max_capacity(KEPT_BYTES)
                .weigher(|_, body: &Bytes| {
                    u32::try_from(ENTRY_BYTES + body.len()).unwrap_or(u32::MAX)
                })
                .build(),
        )
    }
}

impl std::fmt::Debug for Pressed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pressed")
    }
}

impl Pressed {
    /// The body of these headers, pressed. The copy of a tagged one is kept. None when pressing
    /// it is not worth it.
    #[must_use]
    pub fn small(&self, headers: &HeaderMap, raw: &Bytes) -> Option<Bytes> {
        if !(LEAST..=MOST).contains(&(raw.len() as u64)) {
            return None;
        }
        let (Some(tag), Some(kind)) = (headers.get(ETAG), headers.get(CONTENT_TYPE)) else {
            return press(raw);
        };
        let key = (tag.clone(), kind.clone());
        if let Some(small) = self.0.get(&key) {
            return Some(small);
        }
        let small = press(raw)?;
        self.0.insert(key, small.clone());
        Some(small)
    }
}

fn press(raw: &[u8]) -> Option<Bytes> {
    let mut out = Vec::with_capacity(raw.len() / 3);
    let mut writer = brotli::CompressorWriter::with_params(
        &mut out,
        16 * 1024,
        &brotli::enc::BrotliEncoderParams {
            quality: QUALITY,
            lgwin: WINDOW,
            size_hint: raw.len(),
            ..Default::default()
        },
    );
    writer.write_all(raw).ok()?;
    writer.flush().ok()?;
    drop(writer);
    Some(Bytes::from(out))
}

/// Press a tagged answer, or send the copy kept of it. Any other answer is left to the layer
/// outside this one.
pub async fn layer(State(kept): State<Pressed>, request: Request, next: Next) -> Response {
    let wanted = accepts_brotli(request.headers());
    let response = next.run(request).await;
    let headers = response.headers();
    let (Some(tag), Some(kind)) = (headers.get(ETAG), headers.get(CONTENT_TYPE)) else {
        return response;
    };
    let size = response.body().size_hint().exact();
    if !wanted
        || response.status() != StatusCode::OK
        || headers.contains_key(CONTENT_ENCODING)
        || !size.is_some_and(|size| (LEAST..=MOST).contains(&size))
    {
        return response;
    }
    let key = (tag.clone(), kind.clone());
    let (mut parts, body) = response.into_parts();
    let small = match kept.0.get(&key) {
        Some(small) => small,
        None => {
            let Ok(raw) = to_bytes(body, usize::MAX).await else {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            };
            let Some(small) = kept.small(&parts.headers, &raw) else {
                return Response::from_parts(parts, Body::from(raw));
            };
            small
        }
    };
    parts.headers.remove(CONTENT_LENGTH);
    parts
        .headers
        .insert(CONTENT_ENCODING, HeaderValue::from_static("br"));
    parts
        .headers
        .append(VARY, HeaderValue::from_static("accept-encoding"));
    Response::from_parts(parts, Body::from(small))
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::http::header::ACCEPT_ENCODING;
    use axum::middleware::from_fn_with_state;
    use axum::routing::get;
    use tower::ServiceExt as _;

    use super::*;

    fn text(word: &str) -> String {
        format!("a page about {word} ").repeat(80)
    }

    /// Two pages with a tag each, one that says nobody may keep it, and one too small to press.
    fn app(kept: &Pressed) -> Router {
        let tagged = |tag: &'static str, body: String| {
            get(move || {
                let body = body.clone();
                async move {
                    (
                        [(ETAG, tag), (CONTENT_TYPE, "application/x-protobuf")],
                        body,
                    )
                }
            })
        };
        Router::new()
            .route("/one", tagged("\"one\"", text("one")))
            .route("/two", tagged("\"two\"", text("two")))
            .route("/small", tagged("\"small\"", String::from("small")))
            .route("/never", get(|| async { text("a secret") }))
            .layer(from_fn_with_state(kept.clone(), layer))
    }

    async fn ask(app: &Router, path: &str, encoding: &str) -> (Option<String>, Vec<u8>) {
        let request = Request::builder()
            .uri(path)
            .header(ACCEPT_ENCODING, encoding)
            .body(Body::empty())
            .unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        let encoding = answer.headers().get(CONTENT_ENCODING);
        let encoding = encoding.map(|value| value.to_str().unwrap().to_owned());
        let length = answer.headers().get(CONTENT_LENGTH).cloned();
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        if let Some(length) = length {
            assert_eq!(length.to_str().unwrap(), body.len().to_string());
        }
        (encoding, body.to_vec())
    }

    fn open(small: &[u8]) -> String {
        let mut out = Vec::new();
        brotli::BrotliDecompress(&mut &small[..], &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[tokio::test]
    async fn a_body_is_pressed_once_and_never_sent_for_another() {
        let kept = Pressed::default();
        let app = app(&kept);
        for _ in 0..2 {
            for word in ["one", "two"] {
                let (encoding, body) = ask(&app, &format!("/{word}"), "gzip, br").await;
                assert_eq!(encoding.as_deref(), Some("br"));
                assert!(body.len() < text(word).len() / 4);
                assert_eq!(open(&body), text(word));
            }
        }
        kept.0.run_pending_tasks();
        assert_eq!(kept.0.entry_count(), 2);
    }

    #[tokio::test]
    async fn an_untagged_a_small_and_an_unwanted_one_are_left_alone() {
        let kept = Pressed::default();
        let app = app(&kept);
        assert_eq!(ask(&app, "/never", "br").await.0, None);
        assert_eq!(ask(&app, "/small", "br").await.0, None);
        assert_eq!(ask(&app, "/one", "gzip").await.0, None);
        assert_eq!(ask(&app, "/one", "br;q=0").await.0, None);
        kept.0.run_pending_tasks();
        assert_eq!(kept.0.entry_count(), 0);
    }
}
