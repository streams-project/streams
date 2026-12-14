//! Keys for comparing playback addresses without changing the URL sent to a player.

use std::collections::BTreeMap;

/// Recognisable signed query schemes use their original URL bytes as the key.
fn signed_query(query: &str) -> bool {
    query.split('&').any(|part| {
        let name = part
            .split('=')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        name.starts_with("x-amz-")
            || name.starts_with("x-goog-")
            || matches!(
                name.as_str(),
                "exp"
                    | "expires"
                    | "hdnts"
                    | "hdnea"
                    | "sig"
                    | "signature"
                    | "token"
                    | "auth"
                    | "auth_token"
                    | "policy"
                    | "key-pair-id"
            )
    })
}

fn tracking(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("utm_")
        || matches!(
            name.as_str(),
            "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "ref_src"
        )
}

/// Normalize ordinary HTTP(S) source keys. Keep remaining query order and syntax because repeated
/// parameters and flags can change the resource. A fragment can select a clip or an embedded route.
/// This key is for comparison only and must never be used as a playback address.
#[must_use]
pub fn canonical_url_key(raw: &str) -> String {
    let raw = raw.trim();
    let (address, fragment) = raw
        .split_once('#')
        .map_or((raw, None), |(a, b)| (a, Some(b)));
    let (base, query) = address
        .split_once('?')
        .map_or((address, None), |(a, b)| (a, Some(b)));
    let Some((scheme, rest)) = base.split_once("://") else {
        return raw.to_owned();
    };
    let (scheme, port) = if scheme.eq_ignore_ascii_case("https") {
        ("https", ":443")
    } else if scheme.eq_ignore_ascii_case("http") {
        ("http", ":80")
    } else {
        return raw.to_owned();
    };
    let end = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    if authority.contains('@') || authority.is_empty() || query.is_some_and(signed_query) {
        return raw.to_owned();
    }

    let mut key = String::with_capacity(raw.len());
    key.push_str(scheme);
    key.push_str("://");
    key.push_str(
        &authority
            .strip_suffix(port)
            .unwrap_or(authority)
            .to_ascii_lowercase(),
    );
    key.push_str(path);
    if let Some(query) = query {
        let mut separator = '?';
        for part in query.split('&') {
            let name = part.split('=').next().unwrap_or_default();
            if !tracking(name) {
                key.push(separator);
                key.push_str(part);
                separator = '&';
            }
        }
    }
    if let Some(fragment) = fragment {
        key.push('#');
        key.push_str(fragment);
    }
    key
}

/// Request identity includes headers that can select a different resource or grant access.
#[derive(PartialEq, Eq, Hash)]
pub struct MediaRequestKey {
    url: String,
    headers: BTreeMap<String, String>,
}

impl MediaRequestKey {
    #[must_use]
    pub fn new(url: &str, headers: &BTreeMap<String, String>) -> Self {
        Self {
            url: canonical_url_key(url),
            headers: headers.clone(),
        }
    }

    #[must_use]
    pub fn url_key(&self) -> &str {
        &self.url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_request_and_client_distinctions_while_dropping_tracking() {
        assert_eq!(
            canonical_url_key("HTTPS://CDN.example:443/v?a=1&utm_source=feed"),
            "https://cdn.example/v?a=1"
        );
        for (a, b) in [
            ("?v=low&v=high", "?v=high&v=low"),
            ("?preview", "?preview="),
            ("?sig=one&utm_source=feed", "?sig=one"),
            ("#t=0,30", "#t=30,60"),
        ] {
            assert_ne!(
                canonical_url_key(&format!("https://cdn.example/v{a}")),
                canonical_url_key(&format!("https://cdn.example/v{b}"))
            );
        }
        assert_eq!(
            canonical_url_key("https://User:Case@CDN.example:443/v"),
            "https://User:Case@CDN.example:443/v"
        );
    }
}
