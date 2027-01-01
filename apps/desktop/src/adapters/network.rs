//! The network port, on reqwest over rustls.

use std::io::Read;
use std::time::Duration;

use contract::core_msg::{HttpMethod, NoAnswerReason};
use flate2::read::GzDecoder;
use reqwest::header::{ACCEPT_ENCODING, ACCEPT_LANGUAGE, CONTENT_ENCODING, HeaderMap, HeaderValue};
use reqwest::{Client, Method};
use tokio::runtime::Handle;

use crate::ports::{Answer, Call, Done, ETAG, Network};

/// Cap on an opened gzip response body (64 MiB), so a crafted or corrupt stream cannot exhaust
/// memory.
const MAX_GZIP_BODY: usize = 64 * 1024 * 1024;

pub struct HttpNetwork {
    client: Client,
    runtime: Handle,
}

impl HttpNetwork {
    /// A client on this runtime.
    ///
    /// # Errors
    /// The TLS backend of this machine could not be made ready.
    pub fn new(runtime: Handle) -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: Client::builder().default_headers(spoken()).build()?,
            runtime,
        })
    }
}

/// Default headers for API calls: the machine's languages (so the server picks the right region
/// and age marks) and `accept-encoding: gzip`. We decode gzip here rather than enabling reqwest's
/// workspace-shared `gzip` feature so byte-range downloads stay plain.
fn spoken() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
    if let Some(value) = accepted(&languages()).and_then(|line| HeaderValue::from_str(&line).ok()) {
        headers.insert(ACCEPT_LANGUAGE, value);
    }
    headers
}

fn is_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(CONTENT_ENCODING)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(','))
        .any(|token| {
            let word = token.trim();
            word.eq_ignore_ascii_case("gzip") || word.eq_ignore_ascii_case("x-gzip")
        })
}

fn open_gzip(encoded: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut decoder = GzDecoder::new(encoded);
    let mut out = Vec::new();
    decoder
        .by_ref()
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut out)
        .ok()?;
    if out.len() > limit {
        return None;
    }
    Some(out)
}

/// The machine's languages, best first.
fn languages() -> Vec<String> {
    #[cfg(target_os = "macos")]
    if let Ok(said) = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
    {
        let said = String::from_utf8_lossy(&said.stdout);
        let found: Vec<String> = said
            .split(['(', ')', ',', '"', '\n'])
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| {
            let place = value.split(['.', '@']).next().unwrap_or_default();
            place.replace('_', "-")
        })
        .find(|value| !matches!(value.as_str(), "" | "C" | "POSIX"))
        .into_iter()
        .collect()
}

/// These languages as one header line, each a tenth less wanted than the one before it.
fn accepted(languages: &[String]) -> Option<String> {
    let line: Vec<String> = languages
        .iter()
        .take(6)
        .enumerate()
        .map(|(place, language)| match place {
            0 => language.clone(),
            place => format!("{language};q=0.{}", 10 - place),
        })
        .collect();
    (!line.is_empty()).then(|| line.join(", "))
}

/// The method word reqwest wants. Anything this build does not know reads as a GET, which is the
/// one method that changes nothing.
fn method_of(method: HttpMethod) -> Method {
    match method {
        HttpMethod::Post => Method::POST,
        HttpMethod::Put => Method::PUT,
        HttpMethod::Patch => Method::PATCH,
        HttpMethod::Delete => Method::DELETE,
        _ => Method::GET,
    }
}

/// Why no answer came. reqwest 0.12 tells a timeout and a failure to connect apart and says no
/// more, so `Tls` and `ClockWrong` are never reported from here: a certificate a machine refuses
/// arrives as `Offline`. Naming it wrongly would be worse than naming it broadly.
fn reason_of(error: &reqwest::Error) -> NoAnswerReason {
    if error.is_timeout() {
        NoAnswerReason::Timeout
    } else {
        NoAnswerReason::Offline
    }
}

impl Network for HttpNetwork {
    fn send(&self, call: Call, done: Done) {
        let client = self.client.clone();
        self.runtime.spawn(async move {
            let Call {
                method,
                url,
                headers,
                body,
                deadline_ms,
            } = call;
            // The deadline covers reading the answer as well as reaching the server: a server that
            // sends its headers at once and then stalls would otherwise hold a call open for ever.
            let card_page = url.split_once("/v1/").is_some_and(|(_, path)| {
                path.starts_with("screens/")
                    || path.starts_with("more/")
                    || path == "search"
                    || path.starts_with("search?")
                    || (path.starts_with("titles/") && !path.contains("/seasons/"))
            });
            let mut request = client
                .request(method_of(method), url)
                .timeout(Duration::from_millis(u64::from(deadline_ms)));
            for (name, value) in &headers {
                request = request.header(name, value);
            }
            if card_page {
                request = request.header(
                    contract::screen::CARD_ART_HEADER,
                    contract::screen::CARD_ART_COMPACT,
                );
            }
            // The media type is the core's, in `headers`: this host's handle sends protobuf.
            if let Some(body) = body {
                request = request.body(body);
            }
            let answer = match request.send().await {
                Err(error) => Answer::NoReply {
                    reason: reason_of(&error),
                },
                Ok(reply) => {
                    let status = u32::from(reply.status().as_u16());
                    let gzipped = is_gzip(reply.headers());
                    let etag = reply
                        .headers()
                        .get(ETAG)
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_owned);
                    match reply.bytes().await {
                        Ok(body) => {
                            if gzipped && !body.is_empty() {
                                match open_gzip(&body, MAX_GZIP_BODY) {
                                    Some(opened) => Answer::Reply {
                                        status,
                                        etag,
                                        body: opened,
                                    },
                                    // A gzip stream that fails to open or exceeds the cap is not a
                                    // usable answer, the same as a truncated body.
                                    None => Answer::NoReply {
                                        reason: NoAnswerReason::Offline,
                                    },
                                }
                            } else {
                                Answer::Reply {
                                    status,
                                    etag,
                                    body: body.to_vec(),
                                }
                            }
                        }
                        // The status reached this host and the body did not, which is not an
                        // answer: half an answer read as one would be kept as a page.
                        Err(error) => Answer::NoReply {
                            reason: reason_of(&error),
                        },
                    }
                }
            };
            done(answer);
        });
    }

    /// Nothing here watches the connection yet. Every path a desktop has for it is an OS call
    /// behind another dependency, so this says nothing rather than guessing, and a caller that
    /// learns of a change elsewhere can still hand the core an `EventBody::Network` event itself.
    fn watch(&self, _changed: Box<dyn Fn(bool) + Send + Sync + 'static>) {}
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Write;
    use std::sync::mpsc;
    use std::time::Duration;

    use contract::core_msg::{HttpMethod, NoAnswerReason};
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::{HttpNetwork, open_gzip};
    use crate::ports::{Answer, Call, Network};

    #[test]
    fn the_machine_s_languages_are_said_best_first() {
        let line = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            super::accepted(&words)
        };
        assert_eq!(line(&["en-GB"]).as_deref(), Some("en-GB"));
        assert_eq!(line(&["en-GB", "ar"]).as_deref(), Some("en-GB, ar;q=0.9"));
        assert_eq!(line(&[]), None);
    }

    fn gzip_bytes(plain: &[u8]) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(plain).expect("write gzip");
        encoder.finish().expect("finish gzip")
    }

    #[test]
    fn gzip_limit_rejects_bodies_over_the_cap() {
        let encoded = gzip_bytes(&[b'a'; 64]);
        assert_eq!(open_gzip(&encoded, 64).map(|b| b.len()), Some(64));
        assert_eq!(open_gzip(&encoded, 63), None);
    }

    #[test]
    fn api_calls_send_gzip_open_valid_bodies_keep_etag_and_reject_broken_gzip() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let plain_payload = b"{\"ok\":true,\"items\":[1,2,3]}".to_vec();
        let gzipped_payload = gzip_bytes(&plain_payload);
        let broken_payload = b"not-a-gzip-stream".to_vec();

        let addr = runtime.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind local test server");
            let addr = listener.local_addr().expect("local addr");
            let plain_copy = plain_payload.clone();
            let gzip_copy = gzipped_payload.clone();
            let broken_copy = broken_payload.clone();
            tokio::spawn(async move {
                for _ in 0..3 {
                    let Ok((mut stream, _)) = listener.accept().await else {
                        break;
                    };
                    let mut buf = [0_u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");
                    let asked_gzip = req.lines().any(|line| {
                        line.split_once(':').is_some_and(|(k, v)| {
                            k.eq_ignore_ascii_case("accept-encoding")
                                && v.to_ascii_lowercase().contains("gzip")
                        })
                    });
                    let (headers, body): (String, &[u8]) = if !asked_gzip {
                        (
                            "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                                .to_owned(),
                            &[],
                        )
                    } else {
                        match path {
                            "/gzip" => (
                                format!(
                                    "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nETag: \"v1-gz\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    gzip_copy.len()
                                ),
                                &gzip_copy,
                            ),
                            "/plain" => (
                                format!(
                                    "HTTP/1.1 200 OK\r\nETag: \"v1-plain\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    plain_copy.len()
                                ),
                                &plain_copy,
                            ),
                            _ => (
                                format!(
                                    "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nETag: \"v1-bad\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    broken_copy.len()
                                ),
                                &broken_copy,
                            ),
                        }
                    };
                    let _ = stream.write_all(headers.as_bytes()).await;
                    let _ = stream.write_all(body).await;
                    let _ = stream.shutdown().await;
                }
            });
            addr
        });

        let network = HttpNetwork::new(runtime.handle().clone()).expect("http network");
        let fetch = |path: &str| -> Answer {
            let (tx, rx) = mpsc::channel();
            network.send(
                Call {
                    method: HttpMethod::Get,
                    url: format!("http://{addr}{path}"),
                    headers: BTreeMap::new(),
                    body: None,
                    deadline_ms: 5_000,
                },
                Box::new(move |answer| {
                    let _ = tx.send(answer);
                }),
            );
            rx.recv_timeout(Duration::from_secs(5))
                .expect("network reply")
        };

        match fetch("/gzip") {
            Answer::Reply { status, etag, body } => {
                assert_eq!(status, 200);
                assert_eq!(etag.as_deref(), Some("\"v1-gz\""));
                assert_eq!(body, plain_payload);
            }
            Answer::NoReply { reason } => panic!("expected gzip reply, got NoReply({reason:?})"),
        }
        match fetch("/plain") {
            Answer::Reply { status, etag, body } => {
                assert_eq!(status, 200);
                assert_eq!(etag.as_deref(), Some("\"v1-plain\""));
                assert_eq!(body, plain_payload);
            }
            Answer::NoReply { reason } => panic!("expected plain reply, got NoReply({reason:?})"),
        }
        match fetch("/broken") {
            Answer::NoReply { reason } => assert_eq!(reason, NoAnswerReason::Offline),
            Answer::Reply { status, .. } => {
                panic!("expected NoReply for broken gzip, got status {status}")
            }
        }
    }
}
