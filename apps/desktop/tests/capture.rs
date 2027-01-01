//! End-to-end visual & protocol harness driving the real `desktop` binary against an in-process
//! protobuf test server.
//!
//! Always validates signed-in Browse, Detail, Profiles, Watch (VOD + Live), Downloads,
//! Notifications, Help, and Settings through the real `desktop` binary; when `DESKTOP_CAPTURE_DIR`
//! is set on macOS, writes high-resolution PNG captures of every screen for visual inspection.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use contract::account::{
    DeviceList, DeviceSession, Profile, ProfileEntered, ProfileList, SignedIn,
};
use contract::client::DeviceClass;
use contract::hello::{BrandValues, Features, Hello, Limits, Strings, TextDirection};
use contract::help::{HelpGroup, HelpHome, HelpLink, HelpPolicyLink, HelpTopic};
use contract::notification::{NoticeItem, NoticeKind, NotificationCount, Notifications};
use contract::play::{
    AgeCard, Attempt, AttemptKind, Cue, DownloadGrant, PlayAnswer, SubtitleBody, SubtitleFile,
    SubtitleLanguage, SubtitleList, TimeWindow, WindowKind,
};
use contract::screen::{
    AgeMark, AgeTone, Badge, BadgeKind, CalendarDay, Episode, Image, ImageRole, Nav, NavItem,
    Resume, Screen, ScreenName, Season, SeasonSummary, Section, SectionKind, Tile, TitleDetail,
};
use contract::version::{VersionRange, WireDate};
use contract::{EpisodeRef, TitleKey, TitleKind};
use desktop::{FileDownloads, WIRE};
use sha2::{Digest, Sha256};

const ENGLISH_JSON: &str = include_str!("../../../strings/en.json");

fn encode<T: core_rules::wire::Wired>(value: &T) -> Vec<u8> {
    WIRE.write(value).expect("encode protobuf").0
}

fn spawn_mock_server() -> (u16, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1");
    let port = listener.local_addr().expect("addr").port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);

    let base = format!("http://127.0.0.1:{port}");
    // Serve real, repository-owned WebP scenery over the same HTTP path as catalogue art.
    let art = |name: &str| {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../platform/games/breakwater-3d/assets/scenes")
                .join(format!("bg_{name}.webp")),
        )
        .expect("catalogue test art")
    };
    let hero = art("relay_viaduct");
    let tile_a = art("ferry_cove");
    let tile_b = art("breakwater_bunker");
    let tile_c = art("pine_ridge");
    let tile_d = art("sea_caves");
    let poster_a = tile_a.clone();

    let wire_date = WireDate::default();
    let hello_bytes = Arc::new(encode(&Hello {
        contract: VersionRange {
            min: wire_date.clone(),
            max: wire_date,
        },
        client_min: Vec::new(),
        features: Features {
            accounts_required: false,
            games: true,
            clips: false,
            original_audio: true,
            visitor_tier: None,
        },
        limits: Limits {
            profiles_max: 5,
            profile_name_max: 24,
            pin_digits: 4,
            password_min: 8,
            step_up_s: 300,
            phone_digits_min: 7,
            phone_digits_max: 15,
            blocked_title_max: 100,
            blocked_titles_max: 100,
            name_max: 48,
            handle_min: 3,
            handle_max: 24,
            code_digits: 6,
            code_valid_s: 300,
            command_batch_max: 20,
        },
        playback: true,
        killed_builds: Vec::new(),
        rollouts: Vec::new(),
        moved: Vec::new(),
        start_deadline_ms: Vec::new(),
        brand: BrandValues {
            name: "Cinema".to_owned(),
            support_email: "help@cinema.example".to_owned(),
        },
        ttl_s: 300,
    }));

    let words_map: BTreeMap<String, String> =
        serde_json::from_str(ENGLISH_JSON).expect("parse en.json");
    let strings_bytes = Arc::new(encode(&Strings {
        lang: "en".to_owned(),
        dir: TextDirection::Ltr,
        texts: words_map,
    }));

    let nav_bytes = Arc::new(encode(&Nav {
        ttl_s: 60,
        items: vec![
            NavItem {
                id: "home".to_owned(),
                label: "Home".to_owned(),
                screen: ScreenName::Home,
                genre: None,
            },
            NavItem {
                id: "series".to_owned(),
                label: "Series".to_owned(),
                screen: ScreenName::Series,
                genre: None,
            },
            NavItem {
                id: "films".to_owned(),
                label: "Films".to_owned(),
                screen: ScreenName::Films,
                genre: None,
            },
            NavItem {
                id: "new".to_owned(),
                label: "New & Popular".to_owned(),
                screen: ScreenName::New,
                genre: None,
            },
            NavItem {
                id: "games".to_owned(),
                label: "Games".to_owned(),
                screen: ScreenName::Games,
                genre: None,
            },
            NavItem {
                id: "my-list".to_owned(),
                label: "My List".to_owned(),
                screen: ScreenName::MyList,
                genre: None,
            },
        ],
    }));

    let img = |role: ImageRole, path: &str| Image {
        role,
        url: format!("{base}{path}"),
        width: None,
    };

    let screen_bytes = Arc::new(encode(&Screen {
        name: ScreenName::Home,
        ttl_s: 60,
        refresh_on: Vec::new(),
        cursor: None,
        sections: vec![
            Section {
                id: "hero".to_owned(),
                kind: SectionKind::Hero,
                title: None,
                cursor: None,
                notice: None,
                tiles: vec![Tile {
                    title: TitleKey::new(TitleKind::Tv, 101).unwrap(),
                    name: "Midnight Meridian".to_owned(),
                    images: vec![img(ImageRole::Backdrop, "/img/hero.webp")],
                    badges: Vec::new(),
                    tags: vec![
                        "Series".to_owned(),
                        "Sci-Fi Thriller".to_owned(),
                        "2026".to_owned(),
                    ],
                    episode: Some(EpisodeRef {
                        season: 1,
                        episode: 1,
                    }),
                    percent: None,
                    card: None,
                }],
            },
            Section {
                id: "continue".to_owned(),
                kind: SectionKind::Continue,
                title: Some("Continue Watching".to_owned()),
                cursor: None,
                notice: None,
                tiles: vec![
                    Tile {
                        title: TitleKey::new(TitleKind::Movie, 201).unwrap(),
                        name: "Glass Horizon".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/a.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: None,
                        percent: Some(64),
                        card: None,
                    },
                    Tile {
                        title: TitleKey::new(TitleKind::Tv, 202).unwrap(),
                        name: "Night Shift".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/b.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: Some(EpisodeRef {
                            season: 1,
                            episode: 3,
                        }),
                        percent: Some(38),
                        card: None,
                    },
                    Tile {
                        title: TitleKey::new(TitleKind::Movie, 203).unwrap(),
                        name: "Crimson Tideway".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/c.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: None,
                        percent: Some(82),
                        card: None,
                    },
                    Tile {
                        title: TitleKey::new(TitleKind::Movie, 204).unwrap(),
                        name: "Amber Drift".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/d.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: None,
                        percent: Some(22),
                        card: None,
                    },
                    Tile {
                        title: TitleKey::new(TitleKind::Movie, 205).unwrap(),
                        name: "Quiet Harbor".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/hero.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: None,
                        percent: Some(46),
                        card: None,
                    },
                    Tile {
                        title: TitleKey::new(TitleKind::Movie, 206).unwrap(),
                        name: "Northwind".to_owned(),
                        images: vec![img(ImageRole::Still, "/img/a.webp")],
                        badges: Vec::new(),
                        tags: Vec::new(),
                        episode: None,
                        percent: Some(50),
                        card: None,
                    },
                ],
            },
            Section {
                id: "top10".to_owned(),
                kind: SectionKind::Ranked,
                title: Some("Top 10 Today".to_owned()),
                cursor: None,
                notice: None,
                tiles: (1..=6)
                    .map(|rank| Tile {
                        title: TitleKey::new(TitleKind::Movie, 300 + rank).unwrap(),
                        name: format!("Feature #{rank}"),
                        images: vec![img(ImageRole::Poster, "/img/poster.webp")],
                        badges: vec![Badge {
                            kind: BadgeKind::Ranked,
                            rank: Some(rank),
                        }],
                        tags: Vec::new(),
                        episode: None,
                        percent: None,
                        card: None,
                    })
                    .collect(),
            },
        ],
    }));

    let series = TitleDetail {
        title: TitleKey::new(TitleKind::Tv, 101).unwrap(),
        name: "Midnight Meridian".to_owned(),
        overview: Some(
            "When a deep-ocean relay station loses contact during a solar storm, a small crew uncovers a signal broadcast from twelve hours in the future."
                .to_owned(),
        ),
        year: Some(2026),
        runtime_min: None,
        genres: vec![
            "Sci-Fi".to_owned(),
            "Mystery".to_owned(),
            "Thriller".to_owned(),
        ],
        cast: Vec::new(),
        made_by: Vec::new(),
        age: Some(AgeMark {
            label: "16+".to_owned(),
            tone: AgeTone::Red,
        }),
        images: vec![img(ImageRole::Backdrop, "/img/hero.webp")],
        seasons: vec![
            SeasonSummary {
                number: 1,
                episode_count: 8,
            },
            SeasonSummary {
                number: 2,
                episode_count: 8,
            },
        ],
        more_like_this: Vec::new(),
        in_list: true,
        rating: None,
        resume: Some(Resume {
            episode: Some(EpisodeRef {
                season: 1,
                episode: 2,
            }),
            position_s: 640,
        }),
        available_from: None,
        reminder_set: false,
    };
    // A second title, so a download's artwork is its own and not the series'.
    let film_bytes = Arc::new(encode(&TitleDetail {
        title: TitleKey::new(TitleKind::Movie, 201).unwrap(),
        name: "Glass Horizon".to_owned(),
        overview: Some(
            "The last ferry of the season leaves a day early, and only one passenger knows why."
                .to_owned(),
        ),
        year: Some(2025),
        runtime_min: Some(112),
        age: Some(AgeMark {
            label: "PG-13".to_owned(),
            tone: AgeTone::Orange,
        }),
        images: vec![img(ImageRole::Backdrop, "/img/a.webp")],
        seasons: Vec::new(),
        resume: None,
        ..series.clone()
    }));
    let detail_bytes = Arc::new(encode(&series));

    let later = |number: u32, name: &str, overview: &str, minutes: u32, still: &str| Episode {
        number,
        name: name.to_owned(),
        overview: Some(overview.to_owned()),
        runtime_min: Some(minutes),
        images: vec![img(ImageRole::Still, still)],
        percent: None,
    };
    let season1_bytes = Arc::new(encode(&Season {
        number: 1,
        name: Some("Season 1".to_owned()),
        episodes: vec![
            Episode {
                number: 1,
                name: "Deep Water Relay".to_owned(),
                overview: Some(
                    "Station Three drops off the grid moments before an unexplained timestamp arrives on the backup acoustic line."
                        .to_owned(),
                ),
                runtime_min: Some(46),
                images: vec![img(ImageRole::Still, "/img/a.webp")],
                percent: Some(100),
            },
            Episode {
                number: 2,
                name: "Twelve Hours Ahead".to_owned(),
                overview: Some(
                    "Chief engineer Nadia traces the echo to a submerged cable vault while the solar storm cuts surface comms."
                        .to_owned(),
                ),
                runtime_min: Some(48),
                images: vec![img(ImageRole::Still, "/img/b.webp")],
                percent: Some(42),
            },
            Episode {
                number: 3,
                name: "Dead Reckoning".to_owned(),
                overview: Some(
                    "A second transmission warns of a hull breach on Deck C before the pressure sensors even register a drop."
                        .to_owned(),
                ),
                runtime_min: Some(51),
                images: vec![img(ImageRole::Still, "/img/c.webp")],
                percent: None,
            },
            Episode {
                number: 4,
                name: "The Meridian Drift".to_owned(),
                overview: Some(
                    "With oxygen reserves falling, the crew must decide whether to obey the future log or break the loop."
                        .to_owned(),
                ),
                runtime_min: Some(49),
                images: vec![img(ImageRole::Still, "/img/d.webp")],
                percent: None,
            },
            later(
                5,
                "Pressure Line",
                "A flooded corridor splits the crew, and both halves hear the same voice on the intercom.",
                47,
                "/img/b.webp",
            ),
            later(
                6,
                "Second Sunrise",
                "The storm breaks for eleven minutes, long enough to see who has been keeping the lamps lit.",
                50,
                "/img/hero.webp",
            ),
            later(
                7,
                "What the Buoy Heard",
                "Nadia plays the oldest recording backwards and finds her own shift report inside it.",
                44,
                "/img/c.webp",
            ),
            later(
                8,
                "Midnight Meridian",
                "At the hour the signal was sent, somebody has to stay behind and send it.",
                58,
                "/img/a.webp",
            ),
        ],
    }));

    let season2_bytes = Arc::new(encode(&Season {
        number: 2,
        name: Some("Season 2".to_owned()),
        episodes: vec![
            Episode {
                number: 1,
                name: "Cold Surface".to_owned(),
                overview: Some(
                    "Six months after the evacuation, an autonomous buoy begins repeating the station's final checksum."
                        .to_owned(),
                ),
                runtime_min: Some(52),
                images: vec![img(ImageRole::Still, "/img/d.webp")],
                percent: None,
            },
        ],
    }));

    let profiles = vec![
        Profile {
            id: "p-ada".to_owned(),
            name: "Ada".to_owned(),
            kids: false,
            main: true,
            has_pin: false,
            avatar: Some("/avatars/orange.webp".to_owned()),
            language: Some("en".to_owned()),
        },
        Profile {
            id: "p-grace".to_owned(),
            name: "Grace".to_owned(),
            kids: false,
            main: false,
            has_pin: true,
            avatar: Some("/avatars/sky.webp".to_owned()),
            language: Some("en".to_owned()),
        },
        Profile {
            id: "p-leo".to_owned(),
            name: "Leo".to_owned(),
            kids: false,
            main: false,
            has_pin: false,
            avatar: Some("/avatars/violet.webp".to_owned()),
            language: Some("en".to_owned()),
        },
        Profile {
            id: "p-kids".to_owned(),
            name: "Kids".to_owned(),
            kids: true,
            main: false,
            has_pin: false,
            avatar: Some("/avatars/moss.webp".to_owned()),
            language: Some("en".to_owned()),
        },
    ];
    let profiles_bytes = Arc::new(encode(&ProfileList {
        profiles: profiles.clone(),
        active: None,
    }));
    let entered_bytes = Arc::new(encode(&ProfileEntered {
        profile: profiles[0].clone(),
        home: ScreenName::Home,
    }));
    let signed_in_bytes = Arc::new(encode(&SignedIn {
        user_id: "u-1".to_owned(),
        email: "ada@cinema.example".to_owned(),
        access_token: "tok-access".to_owned(),
        refresh_token: "tok-refresh".to_owned(),
        expires_in: 3600,
    }));

    let notif_count_bytes = Arc::new(encode(&NotificationCount { unread: 3 }));
    let notif_list_bytes = Arc::new(encode(&Notifications {
        items: vec![
            NoticeItem {
                id: "n1".to_owned(),
                kind: NoticeKind::NewArrival,
                tile: Tile {
                    title: TitleKey::new(TitleKind::Tv, 101).unwrap(),
                    name: "Midnight Meridian".to_owned(),
                    images: vec![img(ImageRole::Backdrop, "/img/hero.webp")],
                    badges: Vec::new(),
                    tags: Vec::new(),
                    episode: None,
                    percent: None,
                    card: None,
                },
                date: CalendarDay::parse("2026-12-27").unwrap(),
                unread: true,
            },
            NoticeItem {
                id: "n2".to_owned(),
                kind: NoticeKind::NewSeason,
                tile: Tile {
                    title: TitleKey::new(TitleKind::Tv, 202).unwrap(),
                    name: "Night Shift".to_owned(),
                    images: vec![img(ImageRole::Still, "/img/b.webp")],
                    badges: Vec::new(),
                    tags: Vec::new(),
                    episode: None,
                    percent: None,
                    card: None,
                },
                date: CalendarDay::parse("2026-12-24").unwrap(),
                unread: true,
            },
            NoticeItem {
                id: "n3".to_owned(),
                kind: NoticeKind::Coming,
                tile: Tile {
                    title: TitleKey::new(TitleKind::Movie, 203).unwrap(),
                    name: "Crimson Tideway".to_owned(),
                    images: vec![img(ImageRole::Still, "/img/c.webp")],
                    badges: Vec::new(),
                    tags: Vec::new(),
                    episode: None,
                    percent: None,
                    card: None,
                },
                date: CalendarDay::parse("2027-01-12").unwrap(),
                unread: false,
            },
        ],
        cursor: None,
        has_more: false,
    }));

    let help_bytes = Arc::new(encode(&HelpHome {
        popular: vec![
            HelpLink {
                slug: "offline-downloads".to_owned(),
                title: "Watching titles offline with Downloads".to_owned(),
                summary: Some("Save direct-file titles to watch without a connection.".to_owned()),
            },
            HelpLink {
                slug: "subtitles-audio".to_owned(),
                title: "Subtitles, closed captions, and audio tracks".to_owned(),
                summary: Some("Switch language tracks or try alternate subtitle syncs.".to_owned()),
            },
        ],
        topics: vec![HelpTopic {
            id: "account".to_owned(),
            title: "Account & Profiles".to_owned(),
            groups: vec![HelpGroup {
                id: "security".to_owned(),
                title: "Privacy & Security".to_owned(),
                articles: vec![HelpLink {
                    slug: "profile-pin".to_owned(),
                    title: "Profile Lock PINs and Kids profiles".to_owned(),
                    summary: None,
                }],
            }],
        }],
        policies: vec![HelpPolicyLink {
            id: "privacy".to_owned(),
            title: "Privacy Statement".to_owned(),
        }],
    }));

    let devices_bytes = Arc::new(encode(&DeviceList {
        devices: vec![
            DeviceSession {
                id: "d-mac".to_owned(),
                name: "Desktop Studio".to_owned(),
                class: DeviceClass::Desktop,
                last_seen_ms: 1_798_396_000_000,
                current: true,
            },
            DeviceSession {
                id: "d-tv".to_owned(),
                name: "Living Room TV".to_owned(),
                class: DeviceClass::Tv,
                last_seen_ms: 1_798_390_000_000,
                current: false,
            },
        ],
    }));

    let play_vod_bytes = Arc::new(encode(&PlayAnswer {
        play_id: "play-vod-1".to_owned(),
        attempts: vec![Attempt {
            id: "att-1".to_owned(),
            url: format!("{base}/media/sample.mp4"),
            kind: AttemptKind::File,
            group: "g1".to_owned(),
            headers: BTreeMap::new(),
            verified: true,
            container: Some("mp4".to_owned()),
            codecs: Vec::new(),
            height: Some(1080),
            bitrate: None,
            audio: Vec::new(),
            expires_at_ms: None,
            key: None,
        }],
        start_at_ms: 0,
        age_card: Some(AgeCard {
            label: "16+".to_owned(),
            reasons: Vec::new(),
        }),
        audio_default: None,
        subtitle_default: Some("en".to_owned()),
        next_episode: Some(EpisodeRef {
            season: 1,
            episode: 2,
        }),
        autoplay_next: true,
        dropped: 0,
        more: false,
        episode: None,
    }));

    let play_live_bytes = Arc::new(encode(&PlayAnswer {
        play_id: "play-live-1".to_owned(),
        attempts: vec![Attempt {
            id: "live-1".to_owned(),
            url: format!("{base}/media/live.m3u8"),
            kind: AttemptKind::Hls,
            group: "live".to_owned(),
            headers: BTreeMap::new(),
            verified: true,
            container: None,
            codecs: Vec::new(),
            height: Some(1080),
            bitrate: None,
            audio: Vec::new(),
            expires_at_ms: None,
            key: None,
        }],
        start_at_ms: 0,
        age_card: None,
        audio_default: None,
        subtitle_default: None,
        next_episode: None,
        autoplay_next: false,
        dropped: 0,
        more: false,
        episode: None,
    }));

    let subs_bytes = Arc::new(encode(&SubtitleList {
        languages: vec![
            SubtitleLanguage {
                lang: "en".to_owned(),
                label: "en".to_owned(),
                files: vec![SubtitleFile {
                    id: "sub-en-1".to_owned(),
                    hearing_impaired: false,
                }],
            },
            SubtitleLanguage {
                lang: "ar".to_owned(),
                label: "ar".to_owned(),
                files: vec![SubtitleFile {
                    id: "sub-ar-1".to_owned(),
                    hearing_impaired: false,
                }],
            },
        ],
    }));

    let sub_body_bytes = Arc::new(encode(&SubtitleBody {
        cues: vec![Cue {
            start_ms: 0,
            end_ms: 600_000,
            text: "Signal lock confirmed on Meridian channel four.".to_owned(),
        }],
        last_end_ms: 600_000,
    }));

    let marks_bytes = Arc::new(encode(&contract::play::Marks {
        windows: vec![TimeWindow {
            kind: WindowKind::Intro,
            start_ms: 5_000,
            end_ms: 60_000,
            seek_to_ms: Some(62_000),
            text: None,
        }],
    }));

    let handle = std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            if stop_bg.load(Ordering::SeqCst) {
                break;
            }
            let Some((method, path)) = read_request(&mut stream) else {
                continue;
            };
            let (status, ct, body): (u16, &str, Vec<u8>) = match (method.as_str(), path.as_str()) {
                ("GET", "/v1/hello") => (200, "application/x-protobuf", (*hello_bytes).clone()),
                ("GET", p) if p.starts_with("/v1/strings/") => {
                    (200, "application/x-protobuf", (*strings_bytes).clone())
                }
                ("GET", "/v1/nav") => (200, "application/x-protobuf", (*nav_bytes).clone()),
                ("GET", p) if p.starts_with("/v1/screens/") => {
                    (200, "application/x-protobuf", (*screen_bytes).clone())
                }
                ("GET", p) if p.starts_with("/v1/titles/") && p.ends_with("/seasons/2") => {
                    (200, "application/x-protobuf", (*season2_bytes).clone())
                }
                ("GET", p) if p.starts_with("/v1/titles/") && p.contains("/seasons/") => {
                    (200, "application/x-protobuf", (*season1_bytes).clone())
                }
                ("GET", "/v1/titles/movie/201") => {
                    (200, "application/x-protobuf", (*film_bytes).clone())
                }
                ("GET", p) if p.starts_with("/v1/titles/") => {
                    (200, "application/x-protobuf", (*detail_bytes).clone())
                }
                ("POST", "/v1/auth/password") => {
                    (200, "application/x-protobuf", (*signed_in_bytes).clone())
                }
                ("GET", "/v1/profiles") => {
                    (200, "application/x-protobuf", (*profiles_bytes).clone())
                }
                ("POST", p) if p.starts_with("/v1/profiles/") && p.ends_with("/enter") => {
                    (200, "application/x-protobuf", (*entered_bytes).clone())
                }
                ("GET", "/v1/notifications/count") => {
                    (200, "application/x-protobuf", (*notif_count_bytes).clone())
                }
                ("GET", p) if p.starts_with("/v1/notifications") => {
                    (200, "application/x-protobuf", (*notif_list_bytes).clone())
                }
                ("GET", "/v1/help?lang=en") => {
                    (200, "application/x-protobuf", (*help_bytes).clone())
                }
                ("GET", "/v1/devices") => (200, "application/x-protobuf", (*devices_bytes).clone()),
                ("POST", "/v1/play") => (200, "application/x-protobuf", (*play_vod_bytes).clone()),
                ("GET", p) if p.starts_with("/v1/subtitles/sub-") => {
                    (200, "application/x-protobuf", (*sub_body_bytes).clone())
                }
                ("GET", p) if p.starts_with("/v1/subtitles") => {
                    (200, "application/x-protobuf", (*subs_bytes).clone())
                }
                ("POST", p) if p.ends_with("/marks") => {
                    (200, "application/x-protobuf", (*marks_bytes).clone())
                }
                ("GET", "/img/hero.webp") => (200, "image/webp", hero.clone()),
                ("GET", "/img/a.webp") => (200, "image/webp", tile_a.clone()),
                ("GET", "/img/b.webp") => (200, "image/webp", tile_b.clone()),
                ("GET", "/img/c.webp") => (200, "image/webp", tile_c.clone()),
                ("GET", "/img/d.webp") => (200, "image/webp", tile_d.clone()),
                ("GET", "/img/poster.webp") => (200, "image/webp", poster_a.clone()),
                ("GET", "/media/live.m3u8") => {
                    (200, "application/x-protobuf", (*play_live_bytes).clone())
                }
                _ => (200, "application/x-protobuf", Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status} OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });

    (port, stop, handle)
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String)> {
    let cloned = stream.try_clone().ok()?;
    let mut reader = BufReader::new(cloned);
    let mut first = String::new();
    if reader.read_line(&mut first).ok()? == 0 {
        return None;
    }
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }
    if content_len > 0 && content_len <= 1024 * 1024 {
        let mut body = vec![0u8; content_len];
        let _ = reader.read_exact(&mut body);
    }
    Some((method, path))
}

fn seed_downloads(data_dir: &Path, server: &str) {
    let payload_a = vec![0x42u8; 1_640_000];
    let payload_b = vec![0x77u8; 842_000];
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind download server");
    let dl_port = listener.local_addr().expect("addr").port();
    let p_a = payload_a.clone();
    let p_b = payload_b.clone();
    let dl_srv = std::thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut s, _)) = listener.accept() else {
                break;
            };
            let Some((_, path)) = read_request(&mut s) else {
                continue;
            };
            let body = if path.contains("ep") { &p_b } else { &p_a };
            let head = format!(
                "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(body);
        }
    });

    let sha = |b: &[u8]| -> String {
        let mut h = Sha256::new();
        h.update(b);
        h.finalize().iter().map(|x| format!("{x:02x}")).collect()
    };
    let expires = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
        + 86_400_000;
    let dl = FileDownloads::new(data_dir).allow_loopback_http(dl_port);
    // Core sets SessionView.scope to `u-1/p-ada` for user `u-1`, profile `p-ada`.
    let scope = format!("{server}/u-1/p-ada");
    assert!(dl.download(
        &scope,
        &DownloadGrant {
            title: TitleKey::new(TitleKind::Movie, 201).unwrap(),
            episode: None,
            profile_id: "p-ada".to_owned(),
            url: "https://cdn.example/glass-horizon.mp4".to_owned(),
            total_bytes: payload_a.len() as u64,
            sha256: sha(&payload_a),
            expires_at_ms: expires,
        },
        Some("Glass Horizon"),
    ));
    assert!(dl.download(
        &scope,
        &DownloadGrant {
            title: TitleKey::new(TitleKind::Tv, 101).unwrap(),
            episode: Some(EpisodeRef {
                season: 1,
                episode: 2,
            }),
            profile_id: "p-ada".to_owned(),
            url: "https://cdn.example/ep2.mp4".to_owned(),
            total_bytes: payload_b.len() as u64,
            sha256: sha(&payload_b),
            expires_at_ms: expires,
        },
        Some("Midnight Meridian"),
    ));
    let _ = dl_srv.join();
}

#[test]
fn desktop_binary_renders_all_primary_and_secondary_screens_end_to_end() {
    let (port, stop, handle) = spawn_mock_server();
    let server = format!("http://127.0.0.1:{port}");
    let data_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("desktop-e2e-capture");
    let _ = std::fs::remove_dir_all(&data_dir);
    std::fs::create_dir_all(&data_dir).expect("mkdir data_dir");
    seed_downloads(&data_dir, &server);

    let capture_dir = std::env::var_os("DESKTOP_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("mkdir capture_dir");
    }

    let bin = env!("CARGO_BIN_EXE_desktop");
    let mut script = String::new();
    // Sign in and pick profile Ada so signed-in top bar (Bell + Downloads + Avatar), Downloads,
    // Notifications, Settings (Account/Security), Help, Detail, Watch VOD, and Watch Live all render.
    script.push_str("go /login\n");
    script.push_str("press Email address\n");
    script.push_str("type ada@cinema.example\n");
    script.push_str("press Password\n");
    script.push_str("type secretpassword\n");
    script.push_str("press Sign In\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("01-profiles.png").display()));
    }
    // The keyboard's frame on a face, and the same picker while its profiles are being changed.
    script.push_str("key Tab\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("01b-profiles-focus.png").display()
        ));
    }
    script.push_str("press Manage Profiles\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("01c-profiles-manage.png").display()
        ));
    }
    script.push_str("press Edit profile: Leo\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("01d-profile-edit.png").display()
        ));
    }
    script.push_str("key Escape\n");
    script.push_str("press Done\n");
    script.push_str("press Ada\n");
    script.push_str("wait 500\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("02-browse.png").display()));
    }
    script.push_str("press Settings\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("11-profile-menu.png").display()
        ));
    }
    script.push_str("key Escape\n");
    script.push_str("go /title/tv-101\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("03-detail.png").display()));
    }
    // The rest of the season is under the fold, and the wheel brings it up.
    script.push_str("wheel 460\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("03b-detail-episodes.png").display()
        ));
    }
    script.push_str("go /title/movie-201\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("03c-detail-film.png").display()
        ));
    }
    script.push_str("downloads\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("04-downloads.png").display()));
    }
    script.push_str("go /notifications\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("05-notifications.png").display()
        ));
    }
    script.push_str("go /help\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("06-help.png").display()));
    }
    script.push_str("go /settings\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("07-settings-overview.png").display()
        ));
    }
    script.push_str("press Playback\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("07b-settings-playback.png").display()
        ));
    }
    script.push_str("press Devices\n");
    script.push_str("wait 400\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("07c-settings-devices.png").display()
        ));
    }
    script.push_str("press Account\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("08-settings-security.png").display()
        ));
    }
    script.push_str("go /watch/tv/101/1/1\n");
    script.push_str("wait 500\n");
    script.push_str("clock 25000 120000\n");
    script.push_str("audio en:English [Original]*,es:Español,fr:Français\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!("png {}\n", dir.join("09-watch-vod.png").display()));
    }
    script.push_str("press Audio & Subtitles\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("12-watch-tracks.png").display()
        ));
    }
    script.push_str("key Escape\n");
    script.push_str("clock 18000 0\n");
    if let Some(dir) = &capture_dir {
        script.push_str(&format!(
            "png {}\n",
            dir.join("10-watch-live.png").display()
        ));
    }
    script.push_str("quit\n");

    let mock_player = data_dir.join("mock_player.sh");
    std::fs::write(&mock_player, "#!/bin/sh\nsleep 10\n").expect("write mock player");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&mock_player, std::fs::Permissions::from_mode(0o755));
    }

    let mut child = Command::new(bin)
        .args([
            "--server",
            &server,
            "--data-dir",
            data_dir.to_str().expect("utf8 data_dir"),
            "--width",
            "1280",
            "--height",
            "800",
            "--interactive",
        ])
        .env("STREAMS_DESKTOP_PLAYER_BIN", &mock_player)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn desktop binary");

    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");

    let output = child.wait_with_output().expect("wait desktop");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "desktop binary exited {:?}: {stdout}",
        output.status
    );
    assert!(stdout.contains("face=Gate"), "expected Gate in {stdout}");
    assert!(
        stdout.contains("face=Browse"),
        "expected Browse in {stdout}"
    );
    assert!(stdout.contains("face=Watch"), "expected Watch in {stdout}");

    if let Some(dir) = &capture_dir {
        for file in [
            "01-profiles.png",
            "01b-profiles-focus.png",
            "01c-profiles-manage.png",
            "01d-profile-edit.png",
            "02-browse.png",
            "03-detail.png",
            "03b-detail-episodes.png",
            "03c-detail-film.png",
            "04-downloads.png",
            "05-notifications.png",
            "06-help.png",
            "07-settings-overview.png",
            "07b-settings-playback.png",
            "07c-settings-devices.png",
            "08-settings-security.png",
            "09-watch-vod.png",
            "10-watch-live.png",
            "11-profile-menu.png",
            "12-watch-tracks.png",
        ] {
            let p = dir.join(file);
            assert!(
                p.is_file() && std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 1000,
                "expected non-empty capture at {}",
                p.display()
            );
        }
    }

    stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(("127.0.0.1", port));
    let _ = handle.join();
    let _ = std::fs::remove_dir_all(&data_dir);
}
