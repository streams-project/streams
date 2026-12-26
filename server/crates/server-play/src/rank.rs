//! One ranking, here and nowhere else. A finder returns facts with no order. Unknown facts are
//! tried and fail over, so the filter uses only what is known.

use std::collections::{BTreeMap, VecDeque};

use contract::client::CapabilityCard;
use contract::driver::{KeyDelivery, KeySystem};
use contract::finder::FoundSource;
use contract::play::{Attempt, AttemptKind};
use sha2::{Digest, Sha256};

use crate::health::HostSummary;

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
        AttemptKind::Hls | AttemptKind::Dash => 2,
        AttemptKind::File => 1,
        _ => 0,
    }
}

/// Extract the lowercased host of an `https://` URL for health lookup and diversity bucketing.
#[must_use]
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, after)| after);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    let host = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or(host_port)
            .trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };
    host.to_ascii_lowercase()
}

/// Minimum play attempts before a host is soft-demoted by reachability telemetry.
const DEMOTE_MIN_TRIES: i64 = 5;

/// Compute soft host demotion penalties (`1` = failing host, absent/`0` = healthy or unknown)
/// from today's playback health rollups. A host is demoted when `tries >= 5` and at least 60% of
/// tries failed or ended without a first frame.
#[must_use]
pub fn host_penalties_from(summaries: &[HostSummary]) -> BTreeMap<String, u8> {
    let mut totals: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for row in summaries {
        let host = row.host.trim().to_ascii_lowercase();
        if host.is_empty() {
            continue;
        }
        let entry = totals.entry(host).or_insert((0, 0));
        entry.0 += row.tries;
        entry.1 += row.failures_total() + row.ended_without_picture;
    }
    totals
        .into_iter()
        .filter_map(|(host, (tries, bad))| {
            (tries >= DEMOTE_MIN_TRIES && bad.saturating_mul(10) >= tries.saturating_mul(6))
                .then_some((host, 1u8))
        })
        .collect()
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

/// Interleave sources round-robin across distinct `(host, group)` buckets inside each
/// `(kind_rank, host_penalty, audio_score)` tier so one provider cannot monopolize all attempt
/// slots before diverse hosts/groups are tried. Preserves relative order when buckets are distinct.
fn interleave_tiers(
    sorted: Vec<FoundSource>,
    viewing: &Viewing,
    host_penalties: &BTreeMap<String, u8>,
) -> Vec<FoundSource> {
    let tier_of = |s: &FoundSource| -> (u8, u8, u8) {
        let penalty = host_penalties.get(&host_of(&s.url)).copied().unwrap_or(0);
        (kind_rank(s.kind), penalty, audio_score(&s.audio, viewing))
    };

    let mut out = Vec::with_capacity(sorted.len());
    let mut idx = 0;
    while idx < sorted.len() {
        let tier = tier_of(&sorted[idx]);
        let start = idx;
        while idx < sorted.len() && tier_of(&sorted[idx]) == tier {
            idx += 1;
        }
        // Group this contiguous tier into ordered `(host, group)` buckets.
        let mut bucket_keys: Vec<(String, String)> = Vec::new();
        let mut buckets: Vec<VecDeque<FoundSource>> = Vec::new();
        for source in &sorted[start..idx] {
            let key = (host_of(&source.url), source.group.clone());
            if let Some(pos) = bucket_keys.iter().position(|k| k == &key) {
                buckets[pos].push_back(source.clone());
            } else {
                bucket_keys.push(key);
                let mut q = VecDeque::new();
                q.push_back(source.clone());
                buckets.push(q);
            }
        }
        loop {
            let mut progressed = false;
            for bucket in &mut buckets {
                if let Some(item) = bucket.pop_front() {
                    out.push(item);
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }
    }
    out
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
    rank_with_health(sources, card, viewing, salt, &BTreeMap::new())
}

/// Ranked attempts incorporating soft host-failure demotion and host-diversity interleaving.
#[must_use]
pub fn rank_with_health(
    sources: Vec<FoundSource>,
    card: Option<&CapabilityCard>,
    viewing: &Viewing,
    salt: &str,
    host_penalties: &BTreeMap<String, u8>,
) -> (Vec<Attempt>, u32) {
    let total = sources.len();
    let mut kept: Vec<FoundSource> = sources
        .into_iter()
        .filter(|s| keep_for(s, card, viewing))
        .collect();
    let dropped = u32::try_from(total - kept.len()).unwrap_or(u32::MAX);
    let height = |source: &FoundSource| source.height.unwrap_or(ADAPTIVE_RANK);
    kept.sort_by_key(|source| {
        let penalty = host_penalties
            .get(&host_of(&source.url))
            .copied()
            .unwrap_or(0);
        (
            std::cmp::Reverse(kind_rank(source.kind)),
            penalty,
            std::cmp::Reverse(audio_score(&source.audio, viewing)),
            std::cmp::Reverse(height(source)),
        )
    });
    let interleaved = interleave_tiers(kept, viewing, host_penalties);
    let attempts = interleaved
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
            let expires_at_ms = net_guard::url_expiry_ms(&source.url);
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
                expires_at_ms,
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

    #[test]
    fn dash_ranks_equal_to_hls_and_ahead_of_file() {
        let sources = vec![
            source(
                "https://file.example/a.mp4",
                AttemptKind::File,
                Some(1080),
                &["fr"],
            ),
            source(
                "https://dash.example/a.mpd",
                AttemptKind::Dash,
                Some(1080),
                &["fr"],
            ),
            source(
                "https://hls.example/a.m3u8",
                AttemptKind::Hls,
                Some(720),
                &["fr"],
            ),
        ];
        let (attempts, _) = rank(sources, None, &viewing(), "salt");
        let urls: Vec<&str> = attempts.iter().map(|a| a.url.as_str()).collect();
        assert_eq!(urls[0], "https://dash.example/a.mpd");
        assert_eq!(urls[1], "https://hls.example/a.m3u8");
        assert_eq!(urls[2], "https://file.example/a.mp4");
    }

    #[test]
    fn host_diversity_interleaves_providers_within_same_tier() {
        let mut s_alpha_one = source(
            "https://alpha.example/1.m3u8",
            AttemptKind::Hls,
            Some(1080),
            &["fr"],
        );
        s_alpha_one.group = String::from("alpha");
        let mut s_alpha_two = source(
            "https://alpha.example/2.m3u8",
            AttemptKind::Hls,
            Some(1080),
            &["fr"],
        );
        s_alpha_two.group = String::from("alpha");
        let mut s_alpha_three = source(
            "https://alpha.example/3.m3u8",
            AttemptKind::Hls,
            Some(720),
            &["fr"],
        );
        s_alpha_three.group = String::from("alpha");
        let mut s_beta_one = source(
            "https://beta.example/1.m3u8",
            AttemptKind::Hls,
            Some(720),
            &["fr"],
        );
        s_beta_one.group = String::from("beta");

        let (attempts, _) = rank(
            vec![s_alpha_one, s_alpha_two, s_alpha_three, s_beta_one],
            None,
            &viewing(),
            "salt",
        );
        let urls: Vec<&str> = attempts.iter().map(|a| a.url.as_str()).collect();
        assert_eq!(urls[0], "https://alpha.example/1.m3u8");
        assert_eq!(
            urls[1], "https://beta.example/1.m3u8",
            "diverse host promoted to slot two"
        );
        assert_eq!(urls[2], "https://alpha.example/2.m3u8");
        assert_eq!(urls[3], "https://alpha.example/3.m3u8");
    }

    #[test]
    fn reachability_soft_demotes_consistently_failing_hosts_without_dropping_them() {
        let summaries = vec![
            HostSummary {
                class: String::from("web"),
                host: String::from("flaky.example"),
                days: 1,
                tries: 10,
                starts: 2,
                first_frame_ms_sum: 2000,
                rebuffers: 0,
                ended_without_picture: 3,
                failures: vec![(String::from("segment"), 5)],
            },
            HostSummary {
                class: String::from("web"),
                host: String::from("steady.example"),
                days: 1,
                tries: 10,
                starts: 9,
                first_frame_ms_sum: 9000,
                rebuffers: 0,
                ended_without_picture: 0,
                failures: vec![(String::from("segment"), 1)],
            },
        ];
        let penalties = host_penalties_from(&summaries);
        assert_eq!(penalties.get("flaky.example"), Some(&1));
        assert!(!penalties.contains_key("steady.example"));

        let sources = vec![
            source(
                "https://flaky.example/4k.m3u8",
                AttemptKind::Hls,
                Some(2160),
                &["fr"],
            ),
            source(
                "https://steady.example/hd.m3u8",
                AttemptKind::Hls,
                Some(720),
                &["fr"],
            ),
        ];
        let (attempts, _) = rank_with_health(sources, None, &viewing(), "salt", &penalties);
        assert_eq!(
            attempts.len(),
            2,
            "demoted host stays eligible for failover"
        );
        assert_eq!(attempts[0].url, "https://steady.example/hd.m3u8");
        assert_eq!(attempts[1].url, "https://flaky.example/4k.m3u8");
    }
}
