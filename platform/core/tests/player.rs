//! Pure rules of the player. Whole sessions run in kit/core with the layer on and off.

use std::collections::BTreeMap;

use contract::play::{Attempt, AttemptKind};
use platform_core::player::{host_of, next_attempt};

fn attempt(url: &str, group: &str, kind: AttemptKind) -> Attempt {
    Attempt {
        id: url.to_string(),
        url: url.to_string(),
        kind,
        group: group.to_string(),
        headers: BTreeMap::new(),
        verified: true,
        container: None,
        codecs: Vec::new(),
        height: None,
        bitrate: None,
        audio: Vec::new(),
        expires_at_ms: None,
        key: None,
    }
}

#[test]
fn c17_c28_c84_c98_a_failed_host_and_its_groups_streams_are_skipped() {
    let list = [
        attempt("https://a.example/1/2160", "g1", AttemptKind::Hls),
        attempt("https://a.example/1/1080", "g1", AttemptKind::Hls),
        attempt("https://b.example/s/1", "g1", AttemptKind::Hls),
        attempt("https://c.example/embed/1", "g2", AttemptKind::Embed),
        attempt("https://d.example/m/1", "g2", AttemptKind::Embed),
    ];
    assert_eq!(next_attempt(&list, 0), Some(3));
    // an embed that fails moves to the next embed of the same group on another host
    assert_eq!(next_attempt(&list, 3), Some(4));
    assert_eq!(next_attempt(&list, 4), None);
}

#[test]
fn c28_an_embed_of_the_failed_group_stays_eligible_on_another_host() {
    let list = [
        attempt("https://a.example/1", "g1", AttemptKind::Hls),
        attempt("https://b.example/1", "g1", AttemptKind::Hls),
        attempt("https://c.example/1", "g1", AttemptKind::Embed),
    ];
    assert_eq!(next_attempt(&list, 0), Some(2));
}

#[test]
fn c28_there_is_no_wrap_around() {
    let list = [
        attempt("https://a.example/1", "g1", AttemptKind::Hls),
        attempt("https://b.example/1", "g2", AttemptKind::Hls),
    ];
    assert_eq!(next_attempt(&list, 1), None);
    assert_eq!(next_attempt(&list, 9), None);
}

#[test]
fn c84_host_compare_is_case_insensitive_and_stops_at_the_first_slash() {
    assert_eq!(host_of("https://A.Example:8443/x/y"), "a.example:8443");
    assert_eq!(host_of("nonsense"), "");
    let list = [
        attempt("https://a.example/1", "g1", AttemptKind::Hls),
        attempt("https://A.EXAMPLE/2", "g2", AttemptKind::Hls),
        attempt("https://b.example/3", "g2", AttemptKind::File),
    ];
    assert_eq!(next_attempt(&list, 0), Some(2));
}

mod device_profiles {
    use std::collections::BTreeMap;

    use contract::play::{Attempt, AttemptKind};
    use platform_core::player::{AdaptivePolicy, DevicePlaybackProfile};

    fn attempt(
        id: &str,
        kind: AttemptKind,
        height: Option<u32>,
        bitrate: Option<u32>,
        container: Option<&str>,
    ) -> Attempt {
        Attempt {
            id: String::from(id),
            url: format_url(id),
            kind,
            group: String::from("grp"),
            headers: BTreeMap::new(),
            verified: true,
            container: container.map(String::from),
            codecs: Vec::new(),
            height,
            bitrate,
            audio: Vec::new(),
            expires_at_ms: None,
            key: None,
        }
    }

    fn format_url(id: &str) -> String {
        let mut s = String::from("https://cdn.example.org/");
        s.push_str(id);
        s
    }

    #[test]
    fn device_profile_hints_and_budgets() {
        assert_eq!(
            DevicePlaybackProfile::from_device_hint("android", "tv"),
            DevicePlaybackProfile::ConstrainedTv
        );
        assert_eq!(
            DevicePlaybackProfile::from_device_hint("android", "phone"),
            DevicePlaybackProfile::Mobile
        );
        assert_eq!(
            DevicePlaybackProfile::from_device_hint("web", "browser"),
            DevicePlaybackProfile::Web
        );
        assert_eq!(
            DevicePlaybackProfile::from_device_hint("desktop", "desktop"),
            DevicePlaybackProfile::Desktop
        );

        let tv = DevicePlaybackProfile::ConstrainedTv.budget();
        assert_eq!(tv.max_height, Some(1080));
        assert_eq!(tv.max_bitrate_kbps, Some(12_000));
        assert_eq!(tv.target_forward_buffer_ms, 15_000);
        assert_eq!(
            tv.adaptive_policy,
            AdaptivePolicy::PreferAdaptiveWithinBudget
        );

        let desktop = DevicePlaybackProfile::Desktop.budget();
        assert_eq!(desktop.max_height, None);
        assert_eq!(desktop.max_bitrate_kbps, None);
        assert_eq!(desktop.adaptive_policy, AdaptivePolicy::Unrestricted);
    }

    #[test]
    fn constrained_tv_filters_4k_and_high_bitrate_and_prefers_adaptive() {
        let tv = DevicePlaybackProfile::ConstrainedTv.budget();
        let desktop = DevicePlaybackProfile::Desktop.budget();

        let candidates = vec![
            attempt(
                "4k-file",
                AttemptKind::File,
                Some(2160),
                Some(25_000_000),
                Some("mkv"),
            ),
            attempt(
                "hd-mkv",
                AttemptKind::File,
                Some(1080),
                Some(8_000_000),
                Some("mkv"),
            ),
            attempt(
                "hd-mp4",
                AttemptKind::File,
                Some(1080),
                Some(8_000_000),
                Some("mp4"),
            ),
            attempt(
                "hd-hls",
                AttemptKind::Hls,
                Some(1080),
                Some(6_000_000),
                None,
            ),
            attempt(
                "over-bitrate-1080",
                AttemptKind::File,
                Some(1080),
                Some(18_000_000),
                Some("mp4"),
            ),
        ];

        let tv_filtered = tv.filter_attempts(&candidates);
        let tv_ids: Vec<&str> = tv_filtered.iter().map(|a| a.id.as_str()).collect();
        // 4k-file and over-bitrate-1080 are filtered out; HLS comes first, then mp4 before mkv.
        assert_eq!(tv_ids, vec!["hd-hls", "hd-mp4", "hd-mkv"]);

        // Desktop keeps all 5 attempts unrestricted, preferring mkv before mp4.
        let desk_filtered = desktop.filter_attempts(&candidates);
        assert_eq!(desk_filtered.len(), 5);
        assert_eq!(desk_filtered[0].id, "4k-file");

        // Fallback when only 4K streams exist picks lowest resolution/bitrate rather than failing empty.
        let only_4k = vec![
            attempt(
                "4k-high",
                AttemptKind::File,
                Some(2160),
                Some(40_000_000),
                Some("mkv"),
            ),
            attempt(
                "4k-low",
                AttemptKind::File,
                Some(2160),
                Some(20_000_000),
                Some("mp4"),
            ),
        ];
        assert!(tv.filter_attempts(&only_4k).is_empty());
        let fallback = tv.select_attempts_with_fallback(&only_4k);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].id, "4k-low");
    }
}
