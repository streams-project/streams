//! Bodies made small, each once. An answer's `ETag` is the hash of its body, so two answers with
//! one tag are one body, and pressing it again only spends the processor: the same home page read
//! twice, or the same title page read by a hundred viewers, is pressed once.
//!
//! What is made for one viewer is pressed with gzip at a low level: every client reads it, and it
//! takes a third of the work Brotli takes for a body a fifteenth larger. What stays the same for
//! everyone is worth pressing hard with Brotli, once.

use std::cell::RefCell;
use std::io::Write as _;

use axum::body::{Body, Bytes, HttpBody as _, to_bytes};
use axum::extract::{Request, State};
use axum::http::header::{
    ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG, VARY,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};
use flate2::{Compress, Compression, FlushCompress, Status};
use moka::sync::Cache;

/// Memory for kept bodies.
const KEPT_BYTES: u64 = 32 * 1024 * 1024;
/// What an entry costs beside its body.
const ENTRY_BYTES: usize = 160;
/// A smaller body gains less than its header costs.
const LEAST: usize = 256;
/// A larger one is a file, not an answer.
const MOST: usize = 4 * 1024 * 1024;
/// The gzip level that costs least for its size on these answers.
const QUICK: u32 = 2;
/// Two to this many bytes is gzip's largest window.
const GZIP_WINDOW: u8 = 15;
/// Two to this many bytes is Brotli's window, enough for the largest file of the website.
const BROTLI_WINDOW: i32 = 22;

/// How a body was made small, by the name HTTP gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Gzip,
    Brotli,
}

impl Way {
    const fn name(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Brotli => "br",
        }
    }

    /// True when the client says it reads this.
    #[must_use]
    pub fn read_by(self, request: &HeaderMap) -> bool {
        request
            .get_all(ACCEPT_ENCODING)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .any(|one| {
                let mut pieces = one.split(';').map(str::trim);
                let named = pieces
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case(self.name()));
                let refused = |piece: &str| {
                    let weight = piece
                        .strip_prefix("q=")
                        .or_else(|| piece.strip_prefix("Q="));
                    weight.is_some_and(|weight| {
                        weight
                            .trim()
                            .parse::<f32>()
                            .is_ok_and(|weight| weight <= 0.0)
                    })
                };
                named && !pieces.any(refused)
            })
    }

    /// Say in the headers that the body was pressed this way.
    pub(crate) fn mark(self, headers: &mut HeaderMap) {
        headers.remove(CONTENT_LENGTH);
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static(self.name()));
    }
}

/// Say in the headers that the body depends on what the client reads.
pub(crate) fn depends(headers: &mut HeaderMap) {
    headers.append(VARY, HeaderValue::from_static("accept-encoding"));
}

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
    /// The body of these headers, pressed with gzip. The copy of a tagged one is kept. None when
    /// pressing it is not worth it.
    #[must_use]
    pub fn small(&self, headers: &HeaderMap, raw: &[u8]) -> Option<Bytes> {
        if !(LEAST..=MOST).contains(&raw.len()) {
            return None;
        }
        let (Some(tag), Some(kind)) = (headers.get(ETAG), headers.get(CONTENT_TYPE)) else {
            return gzip(raw, QUICK);
        };
        let key = (tag.clone(), kind.clone());
        if let Some(small) = self.0.get(&key) {
            return Some(small);
        }
        let small = gzip(raw, QUICK)?;
        self.0.insert(key, small.clone());
        Some(small)
    }
}

thread_local! {
    /// The tables gzip works in take longer to clear than a small answer takes to press.
    static TABLES: RefCell<Option<(u32, Compress)>> = const { RefCell::new(None) };
}

/// This body in gzip, or none when that is not smaller.
#[must_use]
pub fn gzip(raw: &[u8], level: u32) -> Option<Bytes> {
    TABLES.with_borrow_mut(|tables| {
        if tables
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != level)
        {
            let level_of = Compression::new(level);
            let made = Compress::new_gzip(level_of, GZIP_WINDOW);
            *tables = Some((level, made));
        }
        let (_, press) = tables.as_mut()?;
        press.reset();
        // One that does not fit in as many bytes as it had is not worth sending.
        let mut out = Vec::with_capacity(raw.len());
        let end = press.compress_vec(raw, &mut out, FlushCompress::Finish);
        matches!(end, Ok(Status::StreamEnd)).then(|| Bytes::copy_from_slice(&out))
    })
}

/// This body in Brotli at a quality from 0 to 11, or none when that is not smaller.
#[must_use]
pub fn brotli(raw: &[u8], quality: i32) -> Option<Bytes> {
    let mut out = Vec::with_capacity(raw.len() / 3);
    let mut writer = brotli::CompressorWriter::with_params(
        &mut out,
        16 * 1024,
        &brotli::enc::BrotliEncoderParams {
            quality,
            lgwin: BROTLI_WINDOW,
            size_hint: raw.len(),
            ..Default::default()
        },
    );
    writer.write_all(raw).ok()?;
    writer.flush().ok()?;
    drop(writer);
    (out.len() < raw.len()).then(|| Bytes::from(out))
}

/// Pictures and films are pressed already, and a stream of events must not be held back.
pub(crate) fn worth_it(kind: &HeaderValue) -> bool {
    let kind = kind.as_bytes();
    let pressed = [&b"image/"[..], b"video/", b"audio/", b"text/event-stream"];
    !pressed.iter().any(|one| kind.starts_with(one)) || kind.starts_with(b"image/svg")
}

/// Press an answer, or send the copy kept of it.
pub async fn layer(State(kept): State<Pressed>, request: Request, next: Next) -> Response {
    let wanted = Way::Gzip.read_by(request.headers());
    let mut response = next.run(request).await;
    let headers = response.headers();
    let size = response.body().size_hint().exact();
    let size = size.and_then(|size| usize::try_from(size).ok());
    if response.status() != StatusCode::OK
        || headers.contains_key(CONTENT_ENCODING)
        || !headers.get(CONTENT_TYPE).is_some_and(worth_it)
        || !size.is_some_and(|size| (LEAST..=MOST).contains(&size))
    {
        return response;
    }
    depends(response.headers_mut());
    if !wanted {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let Ok(raw) = to_bytes(body, MOST).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(small) = kept.small(&parts.headers, &raw) else {
        return Response::from_parts(parts, Body::from(raw));
    };
    Way::Gzip.mark(&mut parts.headers);
    Response::from_parts(parts, Body::from(small))
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::middleware::from_fn_with_state;
    use axum::routing::get;
    use tower::ServiceExt as _;

    use super::*;

    fn text(word: &str) -> String {
        format!("a page about {word} ").repeat(80)
    }

    /// Two pages with a tag each, one that says nobody may keep it, one too small to press and a
    /// picture.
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
            .route(
                "/picture",
                get(|| async { ([(CONTENT_TYPE, "image/webp")], text("a picture")) }),
            )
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
        let mut out = String::new();
        let mut reader = flate2::read::GzDecoder::new(small);
        std::io::Read::read_to_string(&mut reader, &mut out).unwrap();
        out
    }

    #[tokio::test]
    async fn a_body_is_pressed_once_and_never_sent_for_another() {
        let kept = Pressed::default();
        let app = app(&kept);
        for _ in 0..2 {
            for word in ["one", "two"] {
                let (encoding, body) = ask(&app, &format!("/{word}"), "gzip, br").await;
                assert_eq!(encoding.as_deref(), Some("gzip"));
                assert!(body.len() < text(word).len() / 4);
                assert_eq!(open(&body), text(word));
            }
        }
        kept.0.run_pending_tasks();
        assert_eq!(kept.0.entry_count(), 2);
    }

    #[tokio::test]
    async fn an_untagged_one_is_pressed_and_not_kept_and_the_rest_are_left_alone() {
        let kept = Pressed::default();
        let app = app(&kept);
        let (encoding, body) = ask(&app, "/never", "gzip").await;
        assert_eq!(encoding.as_deref(), Some("gzip"));
        assert_eq!(open(&body), text("a secret"));
        assert_eq!(ask(&app, "/small", "gzip").await.0, None);
        assert_eq!(ask(&app, "/picture", "gzip").await.0, None);
        assert_eq!(ask(&app, "/one", "br").await.0, None);
        assert_eq!(ask(&app, "/one", "gzip;q=0").await.0, None);
        kept.0.run_pending_tasks();
        assert_eq!(kept.0.entry_count(), 0);
    }

    #[test]
    fn many_sizes_in_a_row_open_to_what_they_were() {
        let mut state = 9_u32;
        for size in [300, 70_000, 12, 5000, 200_000, 257] {
            let raw: Vec<u8> = (0..size)
                .map(|at: u32| {
                    state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    if at.is_multiple_of(3) {
                        (state >> 16) as u8 & 15
                    } else {
                        b'a'
                    }
                })
                .collect();
            for level in [2, 9] {
                let Some(small) = gzip(&raw, level) else {
                    assert_eq!(size, 12);
                    continue;
                };
                let mut out = Vec::new();
                let mut reader = flate2::read::GzDecoder::new(&small[..]);
                std::io::Read::read_to_end(&mut reader, &mut out).unwrap();
                assert_eq!(out, raw);
            }
        }
    }
}
