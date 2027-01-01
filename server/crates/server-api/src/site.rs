//! The website, served from a folder. Addresses under `/v1` go to the API and everything else to
//! the site, where an unknown path gets the page itself, because the core owns the addresses.

use std::path::Path;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, LAST_MODIFIED, LINK, RANGE,
};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use moka::sync::Cache;
use tokio::task::spawn_blocking;
use tower::{ServiceBuilder, ServiceExt};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::pressed::{Way, brotli, depends, gzip, worth_it};

/// Scripts come only from this site. Video and images may come from anywhere a finder or the data
/// set names, and hls.js builds its worker from a blob. The TV page runs under this same policy, so
/// a set below Chrome 97, which does not know 'wasm-unsafe-eval', shows that page's notice.
const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline'; img-src * data:; media-src * blob:; connect-src *; \
    worker-src blob:; frame-ancestors 'none'; base-uri 'none'";

const IMMUTABLE_CACHE: &str = "public, max-age=31536000, immutable";
const NO_CACHE: &str = "no-cache";

fn fixed(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

fn for_the_api(path: &str) -> bool {
    path == "/v1" || path.starts_with("/v1/") || path.starts_with("/internal/")
}

/// True when `path` ends with a fingerprinted hashed asset filename such as
/// `web-6024abd2093f6fb5_bg.wasm`, `web-6024abd2093f6fb5.js`, or `style-1e31faabb6fd8923.css`.
#[must_use]
pub fn is_hashed_asset(path: &str) -> bool {
    let filename = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, ext)) = filename.rsplit_once('.') else {
        return false;
    };
    if !matches!(
        ext,
        "js" | "mjs" | "css" | "wasm" | "woff2" | "woff" | "png" | "svg" | "jpg" | "webp" | "ico"
    ) {
        return false;
    }
    let stem = stem.strip_suffix("_bg").unwrap_or(stem);
    let Some((_, digest)) = stem.rsplit_once('-').or_else(|| stem.rsplit_once('.')) else {
        return false;
    };
    digest.len() >= 8 && digest.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Memory for pressed files.
const KEPT_BYTES: u64 = 32 * 1024 * 1024;
/// A smaller file gains less than its header costs.
const LEAST: u64 = 256;
/// A larger one is sent as it is.
const MOST: u64 = 16 * 1024 * 1024;
/// The Brotli quality and the gzip level the first visitor gets a file at, without a wait.
const FIRST_BROTLI: i32 = 5;
const FIRST_GZIP: u32 = 2;
/// Those of every visitor after. The program is a fifth smaller than at the first quality, and
/// takes seconds to press, once.
const BEST_BROTLI: i32 = 11;
const BEST_GZIP: u32 = 9;

/// One file as it was on the disk, and the way it is pressed.
type File = (String, Option<HeaderValue>, u64, Way);

/// The website's files, pressed once each and not for every visitor.
#[derive(Clone)]
struct Files(Cache<File, Bytes>);

impl Files {
    fn new() -> Self {
        let weigh = |file: &File, body: &Bytes| {
            u32::try_from(file.0.len() + body.len()).unwrap_or(u32::MAX)
        };
        let kept = Cache::builder().max_capacity(KEPT_BYTES).weigher(weigh);
        Self(kept.build())
    }

    /// This file pressed: the kept copy, or a quick one that a better one soon stands in for.
    fn small(&self, file: File, raw: Bytes) -> Bytes {
        let way = file.3;
        let first = || match way {
            Way::Brotli => brotli(&raw, FIRST_BROTLI),
            Way::Gzip => gzip(&raw, FIRST_GZIP),
        };
        let found = self.0.entry(file.clone());
        let found = found.or_insert_with(|| first().unwrap_or_default());
        if found.is_fresh() {
            let kept = self.0.clone();
            spawn_blocking(move || {
                let best = match way {
                    Way::Brotli => brotli(&raw, BEST_BROTLI),
                    Way::Gzip => gzip(&raw, BEST_GZIP),
                };
                if let Some(best) = best {
                    kept.insert(file, best);
                }
            });
        }
        found.into_value()
    }
}

/// True for an address with one spelling, so nobody can have one file pressed under many names.
fn plainly_named(path: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'/');
    path.bytes().all(plain) && !path.contains("//") && !path.contains("/.")
}

fn is_page(response: &Response) -> bool {
    let kind = response.headers().get(CONTENT_TYPE);
    kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"))
}

/// The answer with its file pressed the best way this visitor reads. The page itself is what every
/// unknown address gets, so it is small, pressed quickly and not kept by address.
async fn pressed(files: &Files, path: String, way: Option<Way>, response: Response) -> Response {
    // The body is read from the disk as it goes, so only the header tells its size.
    let size = response.headers().get(CONTENT_LENGTH);
    let size = size.and_then(|size| size.to_str().ok()?.parse().ok());
    let kind = response.headers().get(CONTENT_TYPE);
    let Some(size) = size.filter(|size: &u64| (LEAST..=MOST).contains(size)) else {
        return response;
    };
    let page = is_page(&response);
    if response.status() != StatusCode::OK
        || !kind.is_some_and(worth_it)
        || !(page || plainly_named(&path))
    {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    depends(&mut parts.headers);
    let Some(way) = way else {
        return Response::from_parts(parts, body);
    };
    let file = (path, parts.headers.get(LAST_MODIFIED).cloned(), size, way);
    let small = match files.0.get(&file) {
        // Pressed once already, for nothing.
        Some(small) if small.is_empty() => return Response::from_parts(parts, body),
        Some(small) => small,
        None => {
            let Ok(raw) = to_bytes(body, usize::MAX).await else {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            };
            let kept = files.clone();
            let whole = raw.clone();
            let press = move || match (page, way) {
                (false, _) => kept.small(file, raw),
                (true, Way::Brotli) => brotli(&raw, FIRST_BROTLI).unwrap_or_default(),
                (true, Way::Gzip) => gzip(&raw, FIRST_GZIP).unwrap_or_default(),
            };
            match spawn_blocking(press).await {
                Ok(small) if !small.is_empty() => small,
                _ => return Response::from_parts(parts, Body::from(whole)),
            }
        }
    };
    way.mark(&mut parts.headers);
    parts.headers.remove(ACCEPT_RANGES);
    Response::from_parts(parts, Body::from(small))
}

/// The `link` header that opens a line to the host of this address, or none when it has no host.
fn line_to(address: &str) -> Option<HeaderValue> {
    let (scheme, rest) = address.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let plain = |host: &str| {
        host.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
    };
    if !matches!(scheme, "https" | "http") || host.is_empty() || !plain(host) {
        return None;
    }
    HeaderValue::from_str(&format!("<{scheme}://{host}>; rel=preconnect")).ok()
}

/// The API with the website around it. This looks at the path alone: routing it through the
/// router again would add a captured value that every `Path` in the API would then read.
///
/// `pictures` is where the titles' pictures come from. The page names it, so the browser has the
/// line to it open before the first answer says which pictures to read.
pub fn with_site(api: Router, root: &Path, pictures: Option<&str>) -> Router {
    let line = pictures.and_then(line_to);
    let files = ServeDir::new(root).fallback(ServeFile::new(root.join("index.html")));
    let site = ServiceBuilder::new()
        .layer(fixed("content-security-policy", POLICY))
        .layer(fixed("x-content-type-options", "nosniff"))
        .layer(fixed("referrer-policy", "no-referrer"))
        .service(files);
    let kept = Files::new();
    api.layer(from_fn(move |request: Request, next: Next| {
        let site = site.clone();
        let kept = kept.clone();
        let line = line.clone();
        async move {
            let path = request.uri().path().to_owned();
            if for_the_api(&path) {
                next.run(request).await
            } else {
                let headers = request.headers();
                let whole = request.method() == Method::GET && !headers.contains_key(RANGE);
                let way = [Way::Brotli, Way::Gzip]
                    .into_iter()
                    .find(|way| way.read_by(headers));
                let mut response = site.oneshot(request).await.into_response();
                // A missing file gets the page, which must not be kept in the file's place.
                let page = is_page(&response);
                let lasting = response.status().is_success() && !page;
                if whole {
                    response = pressed(&kept, path.clone(), way, response).await;
                }
                let policy = if lasting && is_hashed_asset(&path) {
                    IMMUTABLE_CACHE
                } else {
                    NO_CACHE
                };
                response
                    .headers_mut()
                    .insert(CACHE_CONTROL, HeaderValue::from_static(policy));
                if page && let Some(line) = line {
                    response.headers_mut().insert(LINK, line);
                }
                response
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use axum::body::{Body, to_bytes};
    use axum::extract::Path as AxumPath;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use tower::ServiceExt;

    use super::*;

    fn folder() -> std::path::PathBuf {
        let name = format!(
            "site_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        let dir = std::env::temp_dir().join(name.replace(['(', ')'], ""));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "the page").unwrap();
        std::fs::write(dir.join("app.js"), "the script").unwrap();
        std::fs::write(dir.join("web-6024abd2093f6fb5.js"), "hashed script").unwrap();
        std::fs::write(dir.join("web-6024abd2093f6fb5_bg.wasm"), "wasmbytes").unwrap();
        std::fs::write(dir.join("style-1e31faabb6fd8923.css"), "body{}").unwrap();
        dir
    }

    fn app(root: &Path) -> Router {
        let api = Router::new()
            .route("/v1/hello", get(|| async { "the api" }))
            .route(
                "/v1/things/{id}",
                get(|AxumPath(id): AxumPath<String>| async move { id }),
            );
        with_site(api, root, Some("https://pictures.example/t/p/w780"))
    }

    async fn read(app: Router, path: &str) -> (StatusCode, String, bool) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let answer = app.oneshot(request).await.unwrap();
        let status = answer.status();
        let policy = answer.headers().contains_key("content-security-policy");
        let body = to_bytes(answer.into_body(), 4096).await.unwrap();
        (status, String::from_utf8_lossy(&body).into_owned(), policy)
    }

    #[tokio::test]
    async fn the_page_opens_a_line_to_the_pictures_and_nothing_else_does() {
        let dir = folder();
        for (path, wanted) in [
            ("/", true),
            ("/browse", true),
            ("/app.js", false),
            ("/v1/hello", false),
        ] {
            let request = Request::get(path).body(Body::empty()).unwrap();
            let answer = app(&dir).oneshot(request).await.unwrap();
            let line = answer.headers().get("link").map(|v| v.to_str().unwrap());
            let named = "<https://pictures.example>; rel=preconnect";
            assert_eq!(line, wanted.then_some(named), "{path}");
        }
    }

    #[test]
    fn a_line_is_named_only_for_a_plain_host() {
        assert!(line_to("http://127.0.0.1:8080/t/p").is_some());
        for bad in [
            "",
            "/t/p",
            "https://",
            "ftp://a.example",
            "https://a b/",
            "https://a>;x/",
            "https://me:pw@a.example/",
        ] {
            assert!(line_to(bad).is_none(), "{bad}");
        }
    }

    #[tokio::test]
    async fn api_addresses_reach_the_api_and_carry_no_page_policy() {
        let dir = folder();
        let (status, body, policy) = read(app(&dir), "/v1/hello").await;
        assert_eq!(
            (status, body.as_str(), policy),
            (StatusCode::OK, "the api", false)
        );
    }

    #[tokio::test]
    async fn an_api_address_with_a_value_in_it_keeps_exactly_that_value() {
        let dir = folder();
        let (status, body, _) = read(app(&dir), "/v1/things/abc").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "abc"));
    }

    #[tokio::test]
    async fn a_file_is_served_with_the_policy() {
        let dir = folder();
        let (status, body, policy) = read(app(&dir), "/app.js").await;
        assert_eq!(
            (status, body.as_str(), policy),
            (StatusCode::OK, "the script", true)
        );
    }

    #[tokio::test]
    async fn any_other_address_gets_the_page_so_a_deep_link_opens() {
        let dir = folder();
        for path in ["/", "/browse", "/title/movie-7", "/watch/tv/1/2/3"] {
            let (status, body, _) = read(app(&dir), path).await;
            assert_eq!(
                (status, body.as_str()),
                (StatusCode::OK, "the page"),
                "{path}"
            );
        }
    }

    /// What a visitor who reads `reads` is sent: how it was pressed, its policy and its bytes.
    async fn sent(app: &Router, path: &str, reads: &str) -> (String, String, Vec<u8>) {
        let request = Request::get(path).header("accept-encoding", reads);
        let request = request.body(Body::empty()).unwrap();
        let answer = app.clone().oneshot(request).await.unwrap();
        assert_eq!(answer.status(), StatusCode::OK);
        let said = |name: &str| {
            let value = answer.headers().get(name);
            value.map_or("", |value| value.to_str().unwrap()).to_owned()
        };
        let (way, policy) = (said("content-encoding"), said("cache-control"));
        let body = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (way, policy, body.to_vec())
    }

    fn unbrotli(small: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        brotli::BrotliDecompress(&mut &small[..], &mut out).unwrap();
        out
    }

    #[tokio::test]
    async fn a_file_is_pressed_once_the_best_way_a_visitor_reads_and_better_after() {
        let dir = folder();
        let lines: Vec<String> = (0..4000_u32)
            .map(|at| format!("let a{} = b{};", at.wrapping_mul(2_654_435_761), at % 97))
            .collect();
        let raw = lines.join("\n").into_bytes();
        std::fs::write(dir.join("web-aaaa0000bbbb1111.js"), &raw).unwrap();
        let app = app(&dir);
        let path = "/web-aaaa0000bbbb1111.js";

        let (way, policy, first) = sent(&app, path, "gzip, br").await;
        assert_eq!((way.as_str(), policy.as_str()), ("br", IMMUTABLE_CACHE));
        assert_eq!(unbrotli(&first), raw);
        let mut later = first.clone();
        for _ in 0..400 {
            later = sent(&app, path, "br").await.2;
            if later.len() < first.len() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(later.len() < first.len());
        assert_eq!(unbrotli(&later), raw);

        let (way, _, small) = sent(&app, path, "gzip").await;
        assert_eq!(way, "gzip");
        let mut out = Vec::new();
        let mut reader = flate2::read::GzDecoder::new(&small[..]);
        std::io::Read::read_to_end(&mut reader, &mut out).unwrap();
        assert_eq!(out, raw);
        assert_eq!(sent(&app, path, "identity").await.2, raw);
        // The same file under another spelling is sent, and not pressed again.
        let (way, _, other) = sent(&app, "/web-aaaa0000bbbb1111.j%73", "br").await;
        assert_eq!((way.as_str(), other), ("", raw));
    }

    #[tokio::test]
    async fn a_missing_file_s_page_is_never_kept_in_its_place() {
        let dir = folder();
        std::fs::write(dir.join("index.html"), "the page ".repeat(90)).unwrap();
        let app = app(&dir);
        let (way, policy, body) = sent(&app, "/web-0123456789abcdef.js", "br").await;
        assert_eq!((way.as_str(), policy.as_str()), ("br", NO_CACHE));
        assert_eq!(unbrotli(&body), "the page ".repeat(90).into_bytes());
    }

    #[tokio::test]
    async fn no_path_climbs_out_of_the_folder() {
        let dir = folder();
        let outside = dir.parent().unwrap().join("outside.txt");
        std::fs::write(&outside, "secret").unwrap();
        let (_, body, _) = read(app(&dir), "/../outside.txt").await;
        assert_ne!(body, "secret");
    }

    #[tokio::test]
    async fn an_unknown_api_address_is_not_answered_with_the_page() {
        let dir = folder();
        let (status, body, _) = read(app(&dir), "/v1/nothing").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_ne!(body, "the page");
    }

    #[tokio::test]
    async fn hashed_assets_get_immutable_cache_while_unhashed_and_html_stay_no_cache() {
        let dir = folder();
        let router = app(&dir);

        for hashed in [
            "/web-6024abd2093f6fb5.js",
            "/web-6024abd2093f6fb5_bg.wasm",
            "/style-1e31faabb6fd8923.css",
        ] {
            let resp = router
                .clone()
                .oneshot(Request::get(hashed).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{hashed}");
            assert_eq!(
                resp.headers()[CACHE_CONTROL],
                "public, max-age=31536000, immutable",
                "{hashed}"
            );
        }

        for unhashed in ["/", "/index.html", "/app.js", "/browse"] {
            let resp = router
                .clone()
                .oneshot(Request::get(unhashed).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{unhashed}");
            assert_eq!(resp.headers()[CACHE_CONTROL], "no-cache", "{unhashed}");
        }
    }
}
