//! Rules of the wire shapes. Each test names the behaviour or defect id it covers.

use contract::command::{Command, CommandBatch, Outcome, SettingKey};
use contract::core_msg::{CoreIn, CoreOut, Effect, EffectBody, Event, EventBody};
use contract::driver::{DriverCommand, DriverEvent, KeySystem};
use contract::error::{ErrorBody, ErrorCode};
use contract::finder::FoundSource;
use contract::hello::{BrandValues, Features};
use contract::play::{Attempt, AttemptKind};
use contract::screen::{Section, SectionKind};
use contract::version::{VersionFit, VersionRange, WireDate};
use contract::{EpisodeRef, TitleKey};
use serde_json::json;

fn date(text: &str) -> WireDate {
    WireDate::parse(text).unwrap()
}

fn attempt() -> serde_json::Value {
    json!({
        "id": "a1",
        "url": "https://media.example/a.m3u8",
        "kind": "hls",
        "group": "g1",
        "headers": {},
        "verified": true
    })
}

#[test]
fn h4_h119_s2_range_never_means_exact_equality() {
    let range = VersionRange {
        min: date("2026-01-01"),
        max: date("2026-11-05"),
    };
    assert_eq!(range.fit(&date("2026-06-01")), VersionFit::Supported);
    assert_eq!(range.fit(&date("2026-01-01")), VersionFit::Supported);
    assert_eq!(range.fit(&date("2026-11-05")), VersionFit::Supported);
    assert_eq!(range.fit(&date("2025-12-31")), VersionFit::TooOld);
    assert_eq!(range.fit(&date("2027-01-01")), VersionFit::Newer);
}

#[test]
fn h119_wire_date_refuses_other_shapes() {
    for text in [
        "",
        "2026",
        "2026-11",
        "2026-1-5",
        "20261105",
        "2026/11/05",
        "2026-11-0x",
    ] {
        assert!(WireDate::parse(text).is_err(), "{text:?} parsed");
    }
}

#[test]
fn c108_with_no_answer_accounts_are_required_and_games_are_off() {
    let features = Features::default();
    assert!(features.accounts_required);
    assert!(!features.games);
    let read: Features = serde_json::from_value(json!({})).unwrap();
    assert_eq!(read, features);
}

#[test]
fn c137_brand_is_a_value_filled_at_render_time() {
    let brand = BrandValues {
        name: "Sample".into(),
        support_email: "help@host.example".into(),
    };
    assert_eq!(
        brand.fill("{brand} answers at {support_email}. {brand}."),
        "Sample answers at help@host.example. Sample."
    );
}

#[test]
fn unknown_section_kind_reads_and_draws_as_a_plain_row() {
    let section: Section = serde_json::from_value(json!({
        "id": "s1",
        "kind": "kind_from_the_future",
        "title": "Row",
        "tiles": [{"title": "movie:1", "name": "One"}]
    }))
    .unwrap();
    assert_eq!(section.kind, SectionKind::Unknown);
    assert_eq!(section.kind.drawn_as(), SectionKind::Row);
    assert_eq!(section.tiles.len(), 1);
}

#[test]
fn unknown_attempt_kind_does_not_break_the_answer() {
    let mut value = attempt();
    value["kind"] = json!("kind_from_the_future");
    let read: Attempt = serde_json::from_value(value).unwrap();
    assert_eq!(read.kind, AttemptKind::Unknown);
}

#[test]
fn unknown_error_code_reads_as_unknown() {
    let body: ErrorBody = serde_json::from_value(json!({
        "code": "code_from_the_future",
        "label": "error.future",
        "build": "b1"
    }))
    .unwrap();
    assert_eq!(body.code, ErrorCode::Unknown);
}

#[test]
fn unknown_event_keeps_its_id_so_it_can_be_answered_unsupported() {
    let read: Event = serde_json::from_value(json!({
        "id": "e7",
        "type": "event_from_the_future",
        "payload": {"a": 1}
    }))
    .unwrap();
    assert_eq!(read.id.as_deref(), Some("e7"));
    assert_eq!(read.body, EventBody::Unknown);
}

#[test]
fn unknown_effect_kind_keeps_its_id() {
    let read: Effect = serde_json::from_value(json!({
        "id": "x1",
        "kind": "kind_from_the_future",
        "payload": 1
    }))
    .unwrap();
    assert_eq!(read.id, "x1");
    assert_eq!(read.body, EffectBody::Unknown);
}

#[test]
fn unknown_driver_event_kind_reads_as_unknown() {
    let read: DriverEvent = serde_json::from_value(json!({"kind": "later", "x": 1})).unwrap();
    assert_eq!(read, DriverEvent::Unknown);
}

#[test]
fn core_in_needs_its_date_its_type_and_both_clocks() {
    let good = json!({
        "contract": "2026-11-05",
        "type": "core_in",
        "now_ms": 1,
        "mono_ms": 2,
        "events": []
    });
    assert!(serde_json::from_value::<CoreIn>(good.clone()).is_ok());
    for field in ["contract", "type", "now_ms", "mono_ms", "events"] {
        let mut value = good.clone();
        value.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<CoreIn>(value).is_err(),
            "no {field}"
        );
    }
    let mut wrong = good;
    wrong["type"] = json!("core_out");
    assert!(serde_json::from_value::<CoreIn>(wrong).is_err());
}

#[test]
fn core_out_absent_view_means_no_change() {
    let out: CoreOut = serde_json::from_value(json!({
        "contract": "2026-11-05",
        "type": "core_out",
        "effects": []
    }))
    .unwrap();
    assert!(out.view.is_none());
    assert!(out.next_wake_ms.is_none());
}

#[test]
fn c16_every_required_attempt_field_is_required() {
    let good = attempt();
    assert!(serde_json::from_value::<Attempt>(good.clone()).is_ok());
    for field in ["id", "url", "kind", "group", "headers", "verified"] {
        let mut value = good.clone();
        value.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<Attempt>(value).is_err(),
            "no {field}"
        );
    }
}

#[test]
fn c16_optional_attempt_fields_are_optional_and_stay_out_when_unset() {
    let read: Attempt = serde_json::from_value(attempt()).unwrap();
    let back = serde_json::to_value(&read).unwrap();
    assert_eq!(back, attempt());
}

#[test]
fn c16_an_attempt_carries_no_provider_name() {
    let mut value = attempt();
    value["provider"] = json!("named");
    let read: Attempt = serde_json::from_value(value).unwrap();
    let back = serde_json::to_value(&read).unwrap();
    assert!(back.get("provider").is_none());
}

#[test]
fn c18_c63_list_and_rating_keep_their_own_version_and_time() {
    use contract::command::Change;
    let read: Change = serde_json::from_value(json!({
        "change": "title",
        "title": "tv:1001",
        "list": {"in_list": false, "version": 4, "changed_at_ms": 200},
        "rating": {"rating": "love", "version": 9, "changed_at_ms": 100}
    }))
    .unwrap();
    let Change::Title { list, rating, .. } = read else {
        panic!("not a title change");
    };
    assert!(!list.in_list);
    assert_eq!(rating.rating, Some(contract::Rating::Love));
    assert_ne!(list.version, rating.version);
    assert_ne!(list.changed_at_ms, rating.changed_at_ms);
}

#[test]
fn c18_c63_list_and_rate_commands_touch_one_field_each() {
    let list = serde_json::to_value(Command::List {
        title: TitleKey::parse("movie:1").unwrap(),
        in_list: false,
    })
    .unwrap();
    assert!(list.get("rating").is_none());
    let rate = serde_json::to_value(Command::Rate {
        title: TitleKey::parse("movie:1").unwrap(),
        rating: None,
    })
    .unwrap();
    assert!(rate.get("in_list").is_none());
}

#[test]
fn c64_hide_needs_no_episode_and_clear_history_needs_no_title() {
    let hide: Command =
        serde_json::from_value(json!({"command": "hide", "title": "tv:5"})).unwrap();
    assert_eq!(
        hide,
        Command::Hide {
            title: TitleKey::parse("tv:5").unwrap()
        }
    );
    let clear: Command = serde_json::from_value(json!({"command": "clear_history"})).unwrap();
    assert_eq!(clear, Command::ClearHistory);
}

#[test]
fn c64_c133_position_keeps_season_and_episode() {
    let read: Command = serde_json::from_value(json!({
        "command": "position",
        "title": "tv:5",
        "episode": {"season": 1, "episode": 3},
        "position_s": 61,
        "duration_s": 1200
    }))
    .unwrap();
    let Command::Position {
        episode,
        watch_session_id,
        intent,
        base_version,
        ..
    } = read
    else {
        panic!("not a position");
    };
    assert_eq!(
        episode,
        Some(EpisodeRef {
            season: 1,
            episode: 3
        })
    );
    assert_eq!(watch_session_id, None);
    assert_eq!(intent, None);
    assert_eq!(base_version, None);

    let with_session: Command = serde_json::from_value(json!({
        "command": "position",
        "title": "tv:5",
        "episode": {"season": 1, "episode": 3},
        "position_s": 0,
        "duration_s": 1200,
        "watch_session_id": "ws-phone-1",
        "intent": "restart",
        "base_version": 4
    }))
    .unwrap();
    let encoded = serde_json::to_value(&with_session).unwrap();
    assert_eq!(encoded["watch_session_id"], "ws-phone-1");
    assert_eq!(encoded["intent"], "restart");
    assert_eq!(encoded["base_version"], 4);
}

#[test]
fn h57_a_command_with_a_bare_id_does_not_parse() {
    let read = serde_json::from_value::<Command>(json!({
        "command": "list",
        "title": "550",
        "in_list": true
    }));
    assert!(read.is_err());
}

#[test]
fn s44_h61_age_is_optional_and_missing_means_unknown() {
    let batch: CommandBatch = serde_json::from_value(json!({
        "ops": [
            {"op_id": "1", "age_ms": 4000, "command": "clear_history"},
            {"op_id": "2", "command": "clear_history"}
        ]
    }))
    .unwrap();
    assert_eq!(batch.ops[0].age_ms, Some(4000));
    assert_eq!(batch.ops[1].age_ms, None);
    let back = serde_json::to_value(&batch).unwrap();
    assert!(back["ops"][1].get("age_ms").is_none());
}

#[test]
fn s193_s194_a_queued_setting_cannot_name_the_age_rating_or_blocked_titles() {
    for key in ["age_rating", "blocked_titles", "maturity"] {
        let read: Command = serde_json::from_value(json!({
            "command": "setting",
            "key": key,
            "value": "18"
        }))
        .unwrap();
        let Command::Setting { key, .. } = read else {
            panic!("not a setting");
        };
        assert_eq!(key, SettingKey::Unknown);
    }
}

#[test]
fn unknown_command_reads_as_unknown_and_keeps_its_op_id() {
    let batch: CommandBatch = serde_json::from_value(json!({
        "ops": [{"op_id": "9", "command": "command_from_the_future", "x": 1}]
    }))
    .unwrap();
    assert_eq!(batch.ops[0].op_id, "9");
    assert_eq!(batch.ops[0].command, Command::Unknown);
}

#[test]
fn outcome_words_are_the_three_the_note_names() {
    for (word, outcome) in [
        ("applied", Outcome::Applied),
        ("superseded", Outcome::Superseded),
        ("rejected", Outcome::Rejected),
    ] {
        assert_eq!(
            serde_json::from_value::<Outcome>(json!(word)).unwrap(),
            outcome
        );
    }
}

#[test]
fn every_route_is_found_by_its_own_path() {
    use contract::api::{ROUTES, find};
    for route in ROUTES {
        let path = route
            .path
            .replace("{kind}", "movie")
            .replace("{id}", "x1")
            .replace("{name}", "home")
            .replace("{lang}", "en")
            .replace("{n}", "2")
            .replace("{cursor}", "c")
            .replace("{file}", "f1")
            .replace("{job}", "j1");
        let found = find(route.method, &path).expect(route.path);
        assert_eq!(found.method, route.method);
    }
    assert_eq!(
        find("GET", "/v1/profiles/me/settings").map(|route| route.name),
        Some("getSettings"),
    );
    assert!(find("GET", "/v1/nowhere").is_none());
    assert!(find("GET", "/v1/profiles/").is_none());
    assert!(find("DELETE", "/v1/hello").is_none());
}

/// The routes a deployment that allows visitors answers with no token at all. Frozen by hand:
/// a route joining or leaving this list changes who may read the service without an account, so
/// it cannot happen as a side effect of editing the table.
///
/// 2026-12-28: the last six let a visitor play. `6c80782e` opened them in the table on 2026-12-26
/// and this list was not changed with it.
const OPEN_TO_VISITORS: [&str; 13] = [
    "getNav",
    "getScreen",
    "getMore",
    "getTitle",
    "getSeason",
    "search",
    "suggest",
    "play",
    "playMore",
    "playMarks",
    "playEvents",
    "listSubtitles",
    "getSubtitle",
];

#[test]
fn only_pages_and_playback_are_open_to_visitors_and_the_list_is_the_one_frozen_here() {
    use contract::api::{Auth, Group, ROUTES};
    let open: Vec<&str> = ROUTES
        .iter()
        .filter(|route| route.open_to_visitors)
        .map(|route| route.name)
        .collect();
    assert_eq!(
        open, OPEN_TO_VISITORS,
        "the routes a visitor may read changed: say so here, because four client families are \
         generated from this table"
    );
    for route in ROUTES.iter().filter(|route| route.open_to_visitors) {
        assert_eq!(
            route.auth,
            Auth::Profile,
            "{} is open to visitors and is not a profile route: the flag is the exception to \
             Auth::Profile and means nothing anywhere else",
            route.name
        );
        assert!(
            matches!(route.group, Group::Pages | Group::Play),
            "{} is open to visitors and is neither a page nor playback: a visitor browses and \
             watches, and keeps nothing",
            route.name
        );
        if matches!(route.group, Group::Pages) {
            assert_eq!(route.method, "GET", "{} is not a read", route.name);
            assert!(
                route.request.is_none(),
                "{} is a page open to visitors and takes a body",
                route.name
            );
        }
    }
}

/// An `Open` as the core builds it today: no key, because no stream needs one yet.
fn open() -> serde_json::Value {
    json!({
        "op": "open",
        "url": "https://media.example/a/master.m3u8",
        "headers": {},
        "start_at_ms": 0,
        "generation": 1
    })
}

#[test]
fn a_key_is_optional_on_open_and_an_open_without_one_reads_and_writes_back_the_same() {
    let read: DriverCommand = serde_json::from_value(open()).unwrap();
    let DriverCommand::Open { ref key, .. } = read else {
        panic!("not an open")
    };
    assert!(key.is_none());
    assert_eq!(serde_json::to_value(&read).unwrap(), open());
}

#[test]
fn a_key_delivery_names_a_path_and_the_type_has_nowhere_to_put_a_host() {
    let mut value = open();
    value["key"] = json!({
        "system": "widevine",
        "path": "/v1/key/widevine",
        "host": "https://licence.example",
        "url": "https://licence.example/v1/key"
    });
    let read: DriverCommand = serde_json::from_value(value).unwrap();
    let DriverCommand::Open { key: Some(key), .. } = read else {
        panic!("no key")
    };
    assert_eq!(key.system, KeySystem::Widevine);
    assert_eq!(key.path, "/v1/key/widevine");
    let back = serde_json::to_value(&key).unwrap();
    let fields: Vec<&str> = back
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(fields, ["path", "system"]);
}

#[test]
fn an_unknown_key_system_reads_as_unknown_and_never_fails() {
    let mut value = open();
    value["key"] = json!({"system": "system_from_the_future", "path": "/v1/key/later"});
    let read: DriverCommand = serde_json::from_value(value).unwrap();
    let DriverCommand::Open { key: Some(key), .. } = read else {
        panic!("no key")
    };
    assert_eq!(key.system, KeySystem::Unknown);
}

#[test]
fn dash_is_a_word_this_build_knows() {
    let mut value = attempt();
    value["kind"] = json!("dash");
    let read: Attempt = serde_json::from_value(value).unwrap();
    assert_eq!(read.kind, AttemptKind::Dash);
}

#[test]
fn an_attempt_bitrate_is_optional_and_is_bits_per_second() {
    let read: Attempt = serde_json::from_value(attempt()).unwrap();
    assert!(read.bitrate.is_none());
    let mut value = attempt();
    value["bitrate"] = json!(4_500_000);
    let read: Attempt = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(read.bitrate, Some(4_500_000));
    assert_eq!(serde_json::to_value(&read).unwrap(), value);
}

#[test]
fn an_attempt_key_is_optional_and_carries_only_a_path() {
    let read: Attempt = serde_json::from_value(attempt()).unwrap();
    assert!(read.key.is_none());
    let mut value = attempt();
    value["key"] = json!({
        "system": "fair_play",
        "path": "/v1/play/p1/key",
        "certificate_path": "/v1/play/p1/key/cert"
    });
    let read: Attempt = serde_json::from_value(value.clone()).unwrap();
    let key = read.key.as_ref().expect("key delivery");
    assert_eq!(key.system, KeySystem::FairPlay);
    assert_eq!(key.path, "/v1/play/p1/key");
    assert_eq!(
        key.certificate_path.as_deref(),
        Some("/v1/play/p1/key/cert")
    );
    assert_eq!(serde_json::to_value(&read).unwrap(), value);
}

#[test]
fn found_source_key_system_is_optional_and_unknown_reads_safely() {
    let base = json!({
        "url": "https://media.example/dash.mpd",
        "kind": "dash",
        "group": "g1",
        "headers": {},
        "verified": true
    });
    let clear: FoundSource = serde_json::from_value(base.clone()).unwrap();
    assert!(clear.key_system.is_none());

    let mut protected = base.clone();
    protected["key_system"] = json!("widevine");
    let widevine: FoundSource = serde_json::from_value(protected.clone()).unwrap();
    assert_eq!(widevine.key_system, Some(KeySystem::Widevine));
    assert_eq!(serde_json::to_value(&widevine).unwrap(), protected);

    let mut future = base;
    future["key_system"] = json!("future_drm");
    let unknown: FoundSource = serde_json::from_value(future).unwrap();
    assert_eq!(unknown.key_system, Some(KeySystem::Unknown));
}

#[test]
fn found_source_cache_metadata_is_optional_and_unknown_reads_safely() {
    use contract::finder::CacheScope;

    let base = json!({
        "url": "https://media.example/stream.m3u8",
        "kind": "hls",
        "group": "g1",
        "headers": {},
        "verified": true
    });
    let plain: FoundSource = serde_json::from_value(base.clone()).unwrap();
    assert_eq!(plain.ttl_s, None);
    assert_eq!(plain.cache_scope, None);

    let mut shared = base.clone();
    shared["ttl_s"] = json!(86_400);
    shared["cache_scope"] = json!("shared");
    let parsed: FoundSource = serde_json::from_value(shared.clone()).unwrap();
    assert_eq!(parsed.ttl_s, Some(86_400));
    assert_eq!(parsed.cache_scope, Some(CacheScope::Shared));
    assert_eq!(serde_json::to_value(&parsed).unwrap(), shared);

    let mut future = base;
    future["cache_scope"] = json!("future_scope");
    let unknown: FoundSource = serde_json::from_value(future).unwrap();
    assert_eq!(unknown.cache_scope, Some(CacheScope::Unknown));
}

#[test]
fn card_art_compact_url_selects_narrowest_width_and_uses_standard_defaults() {
    use contract::screen::{CardArt, ImageRole};

    let standard = CardArt {
        images: Vec::new(),
        picture: Some("https://images.example/w{width}/clean.jpg".into()),
        logo: Some("https://images.example/w{width}/mark.png".into()),
        picture_widths: Vec::new(),
        logo_widths: Vec::new(),
        left: 44,
        top: 60,
        wide: 300,
        high: 200,
        white: None,
    };
    assert_eq!(
        standard.compact_url(ImageRole::Backdrop, 230).as_deref(),
        Some("https://images.example/w500/clean.jpg")
    );
    assert_eq!(
        standard.compact_url(ImageRole::Backdrop, 640).as_deref(),
        Some("https://images.example/w780/clean.jpg")
    );
    assert_eq!(
        standard.compact_url(ImageRole::Backdrop, 1920).as_deref(),
        Some("https://images.example/w1280/clean.jpg")
    );
    assert_eq!(
        standard.compact_url(ImageRole::Logo, 72).as_deref(),
        Some("https://images.example/w92/mark.png")
    );
    assert_eq!(
        standard.compact_url(ImageRole::Logo, 140).as_deref(),
        Some("https://images.example/w154/mark.png")
    );
    assert_eq!(
        standard.compact_url(ImageRole::Logo, 800).as_deref(),
        Some("https://images.example/w500/mark.png")
    );
    assert_eq!(standard.compact_url(ImageRole::Poster, 300), None);

    let custom = CardArt {
        picture_widths: vec![780, 1280],
        logo_widths: vec![154, 300],
        ..standard
    };
    assert_eq!(
        custom.compact_url(ImageRole::Backdrop, 230).as_deref(),
        Some("https://images.example/w780/clean.jpg")
    );
    assert_eq!(
        custom.compact_url(ImageRole::Logo, 80).as_deref(),
        Some("https://images.example/w154/mark.png")
    );
}
