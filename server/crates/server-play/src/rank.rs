//! One ranking, here and nowhere else. A finder returns facts with no order. Unknown facts are
//! tried and fail over, so the filter uses only what is known.

use std::collections::BTreeMap;

use contract::client::CapabilityCard;
use contract::driver::{KeyDelivery, KeySystem};
use contract::finder::FoundSource;
use contract::play::{Attempt, AttemptKind};
use sha2::{Digest, Sha256};

/// Headers a player may be told to send. Anything else from a finder is dropped.
const ALLOWED_HEADERS: [&str; 3] = ["Referer", "Origin", "User-Agent"];

/// The height an adaptive master counts as: above 720, below 1080.
const ADAPTIVE_RANK: u32 = 800;

/// Who is watching what.
#[derive(Clone, Debug, Default)]
pub struct Viewing {
    pub language: String,
    pub original_language: String,
    /// Kids tiers get verified attempts only and never an embed.
    pub kids: bool,
    /// The operator allows embeds. Off by default and in store builds.
    pub embeds: bool,
    /// True when the server can hand out DRM licences. Off, no protected source is offered.
    pub drm: bool,
    /// True when the server offers a DRM certificate endpoint.
    pub drm_cert: bool,
}

/// How well a source's audio suits the viewer. A multi audio source, or the viewer's language,
/// is 4; the film's own language is 5; untagged is 2; anything else is 1. Whether a finder
/// called a source original no longer decides anything (defect in C14).
#[must_use]
pub fn audio_score(audio: &[String], viewing: &Viewing) -> u8 {
    let holds = |wanted: &str| {
        !wanted.is_empty() && audio.iter().any(|tag| tag.eq_ignore_ascii_case(wanted))
    };
    if holds(&viewing.original_language) {
        5
    } else if holds("multi") || holds(&viewing.language) {
        4
    } else if audio.is_empty() {
        2
    } else {
        1
    }
}

const fn kind_rank(kind: AttemptKind) -> u8 {
    match kind {
        AttemptKind::Hls => 2,
        AttemptKind::File => 1,
        _ => 0,
    }
}

/// The container a known address suffix shows.
fn suffix(url: &str) -> Option<&'static str> {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    if path.ends_with(".mkv") {
        Some("mkv")
    } else if path.ends_with(".webm") {
        Some("webm")
    } else {
        None
    }
}

/// True when this source may be offered to this viewer on this device.
#[must_use]
pub fn keep_for(source: &FoundSource, card: Option<&CapabilityCard>, viewing: &Viewing) -> bool {
    if source.url.trim().is_empty() || !source.url.starts_with("https://") {
        return false;
    }
    // The same deny table the outbound guard uses. A source address is fetched by the device, not
    // by this server, so this is the only place it can be judged at all.
    if !net_guard::public_address(&source.url) {
        return false;
    }
    if viewing.kids && (!source.verified || source.kind == AttemptKind::Embed) {
        return false;
    }
    if source.kind == AttemptKind::Embed && !viewing.embeds {
        return false;
    }
    if let Some(system) = source.key_system {
        if !viewing.drm || system == KeySystem::Unknown {
            return false;
        }
        let Some(card) = card else {
            return false;
        };
        if !card.key_systems.contains(&system) {
            return false;
        }
        if let Some(max) = card.secure_max_height
            && source.height.unwrap_or(0) > max
        {
            return false;
        }
    }
    let Some(card) = card else {
        return source.kind != AttemptKind::Embed;
    };
    if !card.attempt_kinds.contains(&source.kind) {
        return false;
    }
    let container = source.container.as_deref().or_else(|| suffix(&source.url));
    container.is_none_or(|name| {
        card.containers
            .iter()
            .any(|known| known.eq_ignore_ascii_case(name))
    })
}

/// The allowed headers of a source, with canonical names.
#[must_use]
pub fn usable_headers(headers: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            let allowed = ALLOWED_HEADERS
                .iter()
                .find(|known| known.eq_ignore_ascii_case(name))?;
            Some(((*allowed).to_owned(), value.clone()))
        })
        .collect()
}

/// An opaque group, so the core can skip a dead provider and no provider name reaches a device.
fn opaque_group(group: &str, salt: &str) -> String {
    let digest = Sha256::digest(format!("{salt}|{group}"));
    digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Ranked attempts from sources, best first. The sort is stable, so the tie order is the finder's
/// data order. Returns the attempts and how many the card removed.
#[must_use]
pub fn rank(
    sources: Vec<FoundSource>,
    card: Option<&CapabilityCard>,
    viewing: &Viewing,
    salt: &str,
) -> (Vec<Attempt>, u32) {
    let total = sources.len();
    let mut kept: Vec<FoundSource> = sources
        .into_iter()
        .filter(|s| keep_for(s, card, viewing))
        .collect();
    let dropped = u32::try_from(total - kept.len()).unwrap_or(u32::MAX);
    let height = |source: &FoundSource| source.height.unwrap_or(ADAPTIVE_RANK);
    kept.sort_by_key(|source| {
        (
            std::cmp::Reverse(kind_rank(source.kind)),
            std::cmp::Reverse(audio_score(&source.audio, viewing)),
            std::cmp::Reverse(height(source)),
        )
    });
    let attempts = kept
        .into_iter()
        .enumerate()
        .map(|(n, source)| {
            let key = source.key_system.map(|system| KeyDelivery {
                system,
                path: format!("/v1/play/{salt}/key"),
                headers: BTreeMap::new(),
                certificate_path: (system == KeySystem::FairPlay || viewing.drm_cert)
                    .then(|| format!("/v1/play/{salt}/key/cert")),
            });
            Attempt {
                id: format!("a{n}"),
                headers: usable_headers(&source.headers),
                group: opaque_group(&source.group, salt),
                url: source.url,
                kind: source.kind,
                verified: source.verified,
                container: source.container,
                codecs: Vec::new(),
                height: source.height,
                // Nothing fills this yet: a finder reports a `FoundSource`, which carries no bitrate.
                bitrate: None,
                audio: source.audio,
                expires_at_ms: None,
                key,
            }
        })
        .collect();
    (attempts, dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(url: &str, kind: AttemptKind, height: Option<u32>, audio: &[&str]) -> FoundSource {
        FoundSource {
            url: url.to_owned(),
            kind,
            group: String::from("one"),
            headers: BTreeMap::new(),
            verified: true,
            container: None,
            height,
            audio: audio.iter().map(ToString::to_string).collect(),
            key_system: None,
            ttl_s: None,
            cache_scope: None,
        }
    }

    fn viewing() -> Viewing {
        Viewing {
            language: String::from("en"),
            original_language: String::from("fr"),
            ..Viewing::default()
        }
    }

    #[test]
    fn c14_c81_audio_prefers_the_original_then_multi_or_viewer_then_untagged() {
        let v = viewing();
        let score = |tags: &[&str]| {
            let tags: Vec<String> = tags.iter().map(ToString::to_string).collect();
            audio_score(&tags, &v)
        };
        assert_eq!(score(&["FR"]), 5);
        assert_eq!(score(&["en"]), 4);
        assert_eq!(score(&["multi"]), 4);
        assert_eq!(score(&[]), 2);
        assert_eq!(score(&["de"]), 1);
    }

    #[test]
    fn h44_u1_direct_before_embed_then_audio_then_height_and_ties_keep_finder_order() {
        let v = Viewing {
            embeds: true,
            ..viewing()
        };
        let sources = vec![
            source(
                "https://a.example/e",
                AttemptKind::Embed,
                Some(2160),
                &["fr"],
            ),
            source(
                "https://b.example/m.mp4",
                AttemptKind::File,
                Some(1080),
                &["fr"],
            ),
            source(
                "https://c.example/1.m3u8",
                AttemptKind::Hls,
                Some(720),
                &["de"],
            ),
            source(
                "https://d.example/2.m3u8",
                AttemptKind::Hls,
                Some(720),
                &["fr"],
            ),
            source("https://e.example/3.m3u8", AttemptKind::Hls, None, &["fr"]),
            source("https://f.example/4.m3u8", AttemptKind::Hls, None, &["fr"]),
        ];
        let (attempts, dropped) = rank(sources, None, &v, "salt");
        let order: Vec<&str> = attempts.iter().map(|a| a.url.as_str()).collect();
        assert_eq!(dropped, 1, "no card means no embed");
        assert_eq!(
            order[0], "https://e.example/3.m3u8",
            "the adaptive master leads"
        );
        assert_eq!(
            order[1], "https://f.example/4.m3u8",
            "a tie keeps the data order"
        );
        assert_eq!(order[2], "https://d.example/2.m3u8");
        assert_eq!(order[3], "https://c.example/1.m3u8");
        assert_eq!(order[4], "https://b.example/m.mp4");
    }

    #[test]
    fn tmk7_tmk8_kids_get_verified_attempts_and_no_embed_whatever_the_card_says() {
        let card: CapabilityCard = serde_json::from_str(include_str!(
            "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.web.json"
        ))
        .unwrap();
        let v = Viewing {
            kids: true,
            embeds: true,
            ..viewing()
        };
        let mut unverified = source("https://a.example/1.m3u8", AttemptKind::Hls, None, &[]);
        unverified.verified = false;
        assert!(!keep_for(&unverified, Some(&card), &v));
        let embed = source("https://a.example/e", AttemptKind::Embed, None, &[]);
        assert!(!keep_for(&embed, Some(&card), &v));
        assert!(keep_for(
            &source("https://a.example/2.m3u8", AttemptKind::Hls, None, &[]),
            Some(&card),
            &v
        ));
    }

    #[test]
    fn s30_h41_an_embed_comes_only_with_the_operator_and_the_card() {
        let embed = source("https://a.example/e", AttemptKind::Embed, None, &[]);
        assert!(
            !keep_for(
                &embed,
                None,
                &Viewing {
                    embeds: true,
                    ..viewing()
                }
            ),
            "no card"
        );
        let mut card: CapabilityCard = serde_json::from_str(include_str!(
            "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.web.json"
        ))
        .unwrap();
        card.attempt_kinds = vec![AttemptKind::Hls, AttemptKind::Embed];
        assert!(
            !keep_for(&embed, Some(&card), &viewing()),
            "the operator left it off"
        );
        assert!(keep_for(
            &embed,
            Some(&card),
            &Viewing {
                embeds: true,
                ..viewing()
            }
        ));
    }

    #[test]
    fn h5_the_filter_uses_what_is_known_and_lets_the_unknown_try() {
        let mut card: CapabilityCard = serde_json::from_str(include_str!(
            "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.web.json"
        ))
        .unwrap();
        card.attempt_kinds = vec![AttemptKind::Hls, AttemptKind::File];
        card.containers = vec![String::from("mp4")];
        let v = viewing();
        assert!(!keep_for(
            &source("https://a.example/x.MKV?t=1", AttemptKind::File, None, &[]),
            Some(&card),
            &v
        ));
        assert!(keep_for(
            &source("https://a.example/stream", AttemptKind::File, None, &[]),
            Some(&card),
            &v
        ));
    }

    #[test]
    fn tmf8_an_address_that_is_not_https_never_reaches_a_device() {
        let v = viewing();
        assert!(!keep_for(
            &source("http://a.example/1.m3u8", AttemptKind::Hls, None, &[]),
            None,
            &v
        ));
        assert!(!keep_for(
            &source("  ", AttemptKind::Hls, None, &[]),
            None,
            &v
        ));
    }

    #[test]
    fn h10_h18_an_address_inside_the_machine_or_the_network_never_reaches_a_device() {
        let v = viewing();
        for url in [
            "https://127.0.0.1/1.m3u8",
            "https://127.0.0.1:8080/1.m3u8",
            "https://10.1.2.3/1.m3u8",
            "https://192.168.0.5/1.m3u8",
            "https://169.254.169.254/latest/meta-data",
            "https://[::1]/1.m3u8",
            "https://[fd00::1]/1.m3u8",
            "https://[::ffff:127.0.0.1]/1.m3u8",
        ] {
            assert!(
                !keep_for(&source(url, AttemptKind::Hls, None, &[]), None, &v),
                "{url} was kept"
            );
        }
        // A name is resolved on the device's own network, so it is not this layer's to judge.
        assert!(keep_for(
            &source("https://media.example/1.m3u8", AttemptKind::Hls, None, &[]),
            None,
            &v
        ));
    }

    #[test]
    fn tmt4_h80_only_three_headers_pass_and_h45_h81_no_provider_name_leaves() {
        let mut one = source("https://a.example/1.m3u8", AttemptKind::Hls, None, &[]);
        one.group = String::from("provider-name");
        one.headers
            .insert(String::from("referer"), String::from("https://b.example"));
        one.headers
            .insert(String::from("Authorization"), String::from("nope"));
        let (attempts, _) = rank(vec![one], None, &viewing(), "salt");
        assert_eq!(attempts[0].headers.len(), 1);
        assert!(attempts[0].headers.contains_key("Referer"));
        assert!(!attempts[0].group.contains("provider"));
    }

    #[test]
    fn protected_sources_require_matching_card_capability_and_secure_height() {
        let v = Viewing {
            drm: true,
            ..viewing()
        };
        let mut widevine_hd = source(
            "https://a.example/dash.mpd",
            AttemptKind::Dash,
            Some(1080),
            &[],
        );
        widevine_hd.container = Some(String::from("fmp4"));
        widevine_hd.key_system = Some(KeySystem::Widevine);

        let mut widevine_adaptive = source(
            "https://a.example/adaptive.mpd",
            AttemptKind::Dash,
            None,
            &[],
        );
        widevine_adaptive.container = Some(String::from("fmp4"));
        widevine_adaptive.key_system = Some(KeySystem::Widevine);

        let mut unknown_drm = widevine_adaptive.clone();
        unknown_drm.key_system = Some(KeySystem::Unknown);

        assert!(!keep_for(&widevine_hd, None, &v));

        let mut card: CapabilityCard = serde_json::from_str(include_str!(
            "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.tv_protected.json"
        ))
        .unwrap();
        card.attempt_kinds = vec![AttemptKind::Hls, AttemptKind::Dash];
        card.containers = vec![String::from("ts"), String::from("fmp4")];
        card.key_systems = vec![KeySystem::Widevine];
        card.secure_max_height = Some(720);

        assert!(!keep_for(&widevine_hd, Some(&card), &v));
        assert!(keep_for(&widevine_adaptive, Some(&card), &v));
        assert!(!keep_for(&unknown_drm, Some(&card), &v));

        let (attempts, dropped) = rank(
            vec![widevine_hd, widevine_adaptive.clone()],
            Some(&card),
            &v,
            "play-xyz",
        );
        assert_eq!(dropped, 1);
        assert_eq!(attempts.len(), 1);
        let key = attempts[0].key.as_ref().expect("assembled key delivery");
        assert_eq!(key.system, KeySystem::Widevine);
        assert_eq!(key.path, "/v1/play/play-xyz/key");
        assert!(key.headers.is_empty());
        assert_eq!(key.certificate_path, None);

        let (cert_attempts, _) = rank(
            vec![widevine_adaptive],
            Some(&card),
            &Viewing {
                drm_cert: true,
                ..v.clone()
            },
            "play-xyz",
        );
        assert_eq!(
            cert_attempts[0]
                .key
                .as_ref()
                .and_then(|k| k.certificate_path.as_deref()),
            Some("/v1/play/play-xyz/key/cert")
        );

        let mut fairplay = source(
            "https://a.example/fp.m3u8",
            AttemptKind::Hls,
            Some(720),
            &[],
        );
        fairplay.key_system = Some(KeySystem::FairPlay);
        card.key_systems = vec![KeySystem::FairPlay];
        let (fp_attempts, _) = rank(vec![fairplay], Some(&card), &v, "play-fp");
        let fp_key = fp_attempts[0].key.as_ref().expect("fairplay key");
        assert_eq!(fp_key.system, KeySystem::FairPlay);
        assert_eq!(fp_key.path, "/v1/play/play-fp/key");
        assert_eq!(
            fp_key.certificate_path.as_deref(),
            Some("/v1/play/play-fp/key/cert")
        );
    }

    #[test]
    fn a_protected_source_is_not_offered_while_drm_is_off() {
        let mut protected = source(
            "https://a.example/film.mpd",
            AttemptKind::Dash,
            Some(720),
            &[],
        );
        protected.container = Some(String::from("fmp4"));
        protected.key_system = Some(KeySystem::Widevine);
        let mut card: CapabilityCard = serde_json::from_str(include_str!(
            "../../../../platform/contract/fixtures/2026-11-05/valid/CapabilityCard.tv_protected.json"
        ))
        .unwrap();
        card.attempt_kinds = vec![AttemptKind::Dash];
        card.containers = vec![String::from("fmp4")];
        card.key_systems = vec![KeySystem::Widevine];
        card.secure_max_height = None;

        // The device could play it. The server has no licence to give, so offering it would only
        // fail at the licence step.
        assert!(!keep_for(&protected, Some(&card), &viewing()));
    }
}
