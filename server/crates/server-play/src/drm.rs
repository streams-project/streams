//! DRM licence and service-certificate delivery.
//!
//! Only operator-configured addresses reach the network through [`net_guard::Guard`], never a
//! client or finder value.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use net_guard::{Ask, Guard, Limits, Refusal};
use thiserror::Error;

/// Largest challenge accepted from a player on `POST /v1/play/{id}/key`.
pub const MAX_CHALLENGE_BYTES: usize = 256 * 1024;
/// Largest licence or certificate response read from an outside DRM server.
pub const MAX_DRM_BYTES: usize = 512 * 1024;

/// Answer from a DRM licence or certificate endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrmReply {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
}

/// Why a DRM request did not produce bytes.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum DrmError {
    #[error("the drm service did not answer")]
    Unavailable,
    #[error("the drm certificate endpoint is not configured")]
    NoCert,
    #[error("bad drm challenge")]
    Bad,
    #[error("drm response exceeded byte cap")]
    TooLarge,
    #[error("drm endpoint refused or failed validation")]
    UnsafeAddress,
    #[error("drm service refused ({0})")]
    Refused(u16),
}

/// Outside licence and optional certificate source.
#[async_trait]
pub trait DrmSource: Send + Sync {
    /// True when a certificate endpoint is configured.
    fn has_certificate(&self) -> bool {
        false
    }

    /// Exchange a key challenge for a licence payload.
    async fn licence(
        &self,
        challenge: &[u8],
        content_type: Option<&str>,
    ) -> Result<DrmReply, DrmError>;

    /// Read the service certificate.
    async fn certificate(&self) -> Result<DrmReply, DrmError>;
}

type DrmReplyResult = Result<DrmReply, DrmError>;

/// Scripted DRM source for tests.
#[derive(Debug)]
pub struct MemoryDrm {
    pub licence_reply: Mutex<DrmReplyResult>,
    pub cert_reply: Mutex<Option<Result<DrmReply, DrmError>>>,
    pub seen_challenges: Mutex<Vec<(Vec<u8>, Option<String>)>>,
    pub cert_calls: std::sync::atomic::AtomicUsize,
}

impl MemoryDrm {
    /// A scripted source returning fixed licence bytes and an optional certificate.
    #[must_use]
    pub fn fixed(licence: Vec<u8>, cert: Option<Vec<u8>>) -> Self {
        Self {
            licence_reply: Mutex::new(Ok(DrmReply {
                bytes: licence,
                content_type: Some(String::from("application/octet-stream")),
            })),
            cert_reply: Mutex::new(cert.map(|bytes| {
                Ok(DrmReply {
                    bytes,
                    content_type: Some(String::from("application/octet-stream")),
                })
            })),
            seen_challenges: Mutex::new(Vec::new()),
            cert_calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl DrmSource for MemoryDrm {
    fn has_certificate(&self) -> bool {
        self.cert_reply
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    async fn licence(
        &self,
        challenge: &[u8],
        content_type: Option<&str>,
    ) -> Result<DrmReply, DrmError> {
        self.seen_challenges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((challenge.to_vec(), content_type.map(str::to_owned)));
        self.licence_reply
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    async fn certificate(&self) -> Result<DrmReply, DrmError> {
        self.cert_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let guard = self
            .cert_reply
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone().unwrap_or(Err(DrmError::NoCert))
    }
}

/// DRM wrapper held in application state.
#[derive(Clone)]
pub struct Drm {
    source: Arc<dyn DrmSource>,
}

impl std::fmt::Debug for Drm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drm")
            .field("has_certificate", &self.has_certificate())
            .finish()
    }
}

impl Drm {
    /// Wrap a DRM source.
    #[must_use]
    pub fn new(source: Arc<dyn DrmSource>) -> Self {
        Self { source }
    }

    /// True when the configured source offers a certificate endpoint.
    #[must_use]
    pub fn has_certificate(&self) -> bool {
        self.source.has_certificate()
    }

    /// Forward a bounded challenge to the configured licence source.
    ///
    /// # Errors
    /// Returns [`DrmError::Bad`] when the challenge exceeds [`MAX_CHALLENGE_BYTES`], or
    /// propagates errors from the licence source.
    pub async fn licence(
        &self,
        challenge: &[u8],
        content_type: Option<&str>,
    ) -> Result<DrmReply, DrmError> {
        if challenge.len() > MAX_CHALLENGE_BYTES {
            return Err(DrmError::Bad);
        }
        self.source.licence(challenge, content_type).await
    }

    /// Fetch the service certificate.
    ///
    /// # Errors
    /// Returns [`DrmError::NoCert`] if no certificate endpoint is configured, or propagates
    /// errors from the licence source.
    pub async fn certificate(&self) -> Result<DrmReply, DrmError> {
        self.source.certificate().await
    }
}

fn clean_http_url(raw: &str) -> Result<String, DrmError> {
    let trimmed = raw.trim();
    if trimmed.chars().any(char::is_control) {
        return Err(DrmError::UnsafeAddress);
    }
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or(DrmError::UnsafeAddress)?;
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains(char::is_whitespace) || authority.starts_with(':')
    {
        return Err(DrmError::UnsafeAddress);
    }
    Ok(trimmed.to_owned())
}

const fn map_refusal(refusal: Refusal) -> DrmError {
    match refusal {
        Refusal::TooLarge => DrmError::TooLarge,
        Refusal::Address(_) | Refusal::NotAnAddress | Refusal::Hops => DrmError::UnsafeAddress,
        _ => DrmError::Unavailable,
    }
}

/// HTTP DRM client routed through [`net_guard::Guard`] for SSRF checks and response caps.
#[derive(Clone)]
pub struct HttpDrm {
    license_address: String,
    cert_address: Option<String>,
    token: Option<String>,
    guard: Guard,
}

impl std::fmt::Debug for HttpDrm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpDrm")
            .field("license_address", &self.license_address)
            .field("has_cert", &self.cert_address.is_some())
            .field("has_token", &self.token.is_some())
            .finish()
    }
}

impl HttpDrm {
    /// Build an HTTP client for operator-configured DRM endpoints.
    ///
    /// # Errors
    /// Returns [`DrmError::UnsafeAddress`] for malformed or non-HTTP(S) URLs, or
    /// [`DrmError::Unavailable`] if the HTTP client cannot be constructed.
    pub fn new(
        license_address: &str,
        cert_address: Option<&str>,
        token: Option<&str>,
    ) -> Result<Self, DrmError> {
        let license_address = clean_http_url(license_address)?;
        let cert_address = cert_address
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(clean_http_url)
            .transpose()?;

        let mut operator_hosts = vec![license_address.clone()];
        if let Some(cert) = &cert_address {
            operator_hosts.push(cert.clone());
        }
        let guard = Guard::new(Limits::fetch(MAX_DRM_BYTES), &operator_hosts)
            .map_err(|_| DrmError::Unavailable)?;

        let token = token
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        Ok(Self {
            license_address,
            cert_address,
            token,
            guard,
        })
    }

    async fn run(&self, ask: Ask) -> Result<DrmReply, DrmError> {
        let fetched = self.guard.fetch(&ask).await.map_err(map_refusal)?;
        if !fetched.ok() {
            return Err(DrmError::Refused(fetched.status));
        }
        Ok(DrmReply {
            bytes: fetched.bytes,
            content_type: None,
        })
    }
}

#[async_trait]
impl DrmSource for HttpDrm {
    fn has_certificate(&self) -> bool {
        self.cert_address.is_some()
    }

    async fn licence(
        &self,
        challenge: &[u8],
        _content_type: Option<&str>,
    ) -> Result<DrmReply, DrmError> {
        if challenge.len() > MAX_CHALLENGE_BYTES {
            return Err(DrmError::Bad);
        }
        let mut ask = Ask::post_json(&self.license_address, challenge.to_vec());
        if let Some(token) = &self.token {
            ask = ask.bearer(token);
        }
        self.run(ask).await
    }

    async fn certificate(&self) -> Result<DrmReply, DrmError> {
        let Some(url) = &self.cert_address else {
            return Err(DrmError::NoCert);
        };
        let mut ask = Ask::get(url);
        if let Some(token) = &self.token {
            ask = ask.bearer(token);
        }
        self.run(ask).await
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    async fn spawn_mock() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let port = listener.local_addr().expect("addr").port();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let mut total = 0usize;
                    let mut header_end = None;
                    while total < buf.len() {
                        let Ok(n) = socket.read(&mut buf[total..]).await else {
                            return;
                        };
                        if n == 0 {
                            break;
                        }
                        total += n;
                        if let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = Some(pos + 4);
                            break;
                        }
                    }
                    let Some(head_end) = header_end else {
                        return;
                    };
                    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                    let path = head
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("");
                    let mut content_length = 0usize;
                    let mut auth = None::<String>;
                    for line in head.lines().skip(1) {
                        if let Some((name, value)) = line.split_once(':') {
                            let lower = name.trim().to_ascii_lowercase();
                            let val = value.trim().to_owned();
                            if lower == "content-length" {
                                content_length = val.parse().unwrap_or(0);
                            } else if lower == "authorization" {
                                auth = Some(val);
                            }
                        }
                    }
                    while total < head_end + content_length {
                        let Ok(n) = socket.read(&mut buf[total..]).await else {
                            return;
                        };
                        if n == 0 {
                            break;
                        }
                        total += n;
                    }
                    let body = &buf[head_end..head_end + content_length];
                    let (status, reply): (&str, Vec<u8>) = match path {
                        "/license" => {
                            if auth.as_deref() != Some("Bearer top-secret") {
                                ("401 Unauthorized", Vec::new())
                            } else {
                                let mut out = Vec::from(b"LIC:");
                                out.extend_from_slice(body);
                                ("200 OK", out)
                            }
                        }
                        "/cert" => ("200 OK", b"CERT".to_vec()),
                        "/redirect" => {
                            let resp = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/secret\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = socket.write_all(resp.as_bytes()).await;
                            return;
                        }
                        "/huge" => ("200 OK", vec![b'x'; MAX_DRM_BYTES + 1]),
                        _ => ("404 Not Found", Vec::new()),
                    };
                    let head_resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        reply.len()
                    );
                    let _ = socket.write_all(head_resp.as_bytes()).await;
                    let _ = socket.write_all(&reply).await;
                });
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    #[test]
    fn non_http_urls_are_rejected_and_debug_hides_token() {
        assert_eq!(
            HttpDrm::new("file:///etc/passwd", None, None).unwrap_err(),
            DrmError::UnsafeAddress
        );
        assert_eq!(
            HttpDrm::new("not a url", None, None).unwrap_err(),
            DrmError::UnsafeAddress
        );
        assert_eq!(
            HttpDrm::new("https://", None, None).unwrap_err(),
            DrmError::UnsafeAddress
        );
        let drm = HttpDrm::new("https://licence.example/key", None, Some("sec")).unwrap();
        assert!(!format!("{drm:?}").contains("sec"));
    }

    #[tokio::test]
    async fn unconfigured_private_target_refused_by_guard_and_http_drm_enforces_caps() {
        // Non-configured 169.254.169.254 fails net_guard check when called through another port or guard.
        let mismatched_guard = Guard::new(Limits::fetch(MAX_DRM_BYTES), &[]).unwrap();
        let blocked = mismatched_guard
            .fetch(&Ask::get("http://169.254.169.254/latest/meta-data"))
            .await
            .unwrap_err();
        assert_eq!(map_refusal(blocked), DrmError::UnsafeAddress);

        let base = spawn_mock().await;
        let http = HttpDrm::new(
            &format!("{base}/license"),
            Some(&format!("{base}/cert")),
            Some("top-secret"),
        )
        .unwrap();
        let drm = Drm::new(Arc::new(http));
        assert!(drm.has_certificate());

        let licence = drm
            .licence(b"spc-body", Some("application/x-playback"))
            .await
            .expect("licence");
        assert_eq!(licence.bytes, b"LIC:spc-body");

        let cert = drm.certificate().await.expect("cert");
        assert_eq!(cert.bytes, b"CERT");

        let oversized_challenge = vec![0u8; MAX_CHALLENGE_BYTES + 1];
        assert_eq!(
            drm.licence(&oversized_challenge, None).await,
            Err(DrmError::Bad)
        );

        let redirecting = HttpDrm::new(&format!("{base}/redirect"), None, None).unwrap();
        assert_eq!(
            redirecting.licence(b"x", None).await,
            Err(DrmError::UnsafeAddress)
        );

        let huge = HttpDrm::new(
            &format!("{base}/license"),
            Some(&format!("{base}/huge")),
            None,
        )
        .unwrap();
        assert_eq!(huge.certificate().await, Err(DrmError::TooLarge));
    }
}
