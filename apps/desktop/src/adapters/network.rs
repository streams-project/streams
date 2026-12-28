//! The network port, on reqwest over rustls.

use std::time::Duration;

use contract::core_msg::{HttpMethod, NoAnswerReason};
use reqwest::header::{ACCEPT_LANGUAGE, HeaderMap, HeaderValue};
use reqwest::{Client, Method};
use tokio::runtime::Handle;

use crate::ports::{Answer, Call, Done, ETAG, Network};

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

/// The languages this machine is set to, as a browser says them. The server reads a region off
/// them, and with it which country's age marks a viewer knows.
fn spoken() -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(value) = accepted(&languages()).and_then(|line| HeaderValue::from_str(&line).ok()) {
        headers.insert(ACCEPT_LANGUAGE, value);
    }
    headers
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
            let mut request = client
                .request(method_of(method), url)
                .timeout(Duration::from_millis(u64::from(deadline_ms)));
            for (name, value) in &headers {
                request = request.header(name, value);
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
                    let etag = reply
                        .headers()
                        .get(ETAG)
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_owned);
                    match reply.bytes().await {
                        Ok(body) => Answer::Reply {
                            status,
                            etag,
                            body: body.to_vec(),
                        },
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
}
