//! Whole play sessions through the message boundary. The pure parts are in player.rs; the rules
//! here need a session that is open and playing, so each test drives the core itself.

use std::collections::BTreeMap;

use contract::Body;
use contract::account::{ProfileEntered, SignedIn};
use contract::command::{Command, CommandBatch, PositionIntent, SettingKey};
use contract::core_msg::{
    CoreConfig, CoreIn, CoreInTag, CoreOut, EffectBody, Event, EventBody, PlayState,
};
use contract::play::{
    Marks, MoreAttempts, PlayAnswer, PlayEvent, PlayEventName, PlayEvents, WindowKind,
};
use contract::version::WireDate;
use contract_proto::convert::ProtoWire as _;
use platform_core::proto::step_proto;
use platform_core::{Core, Wire};
use serde_json::{Value, json};

const CONFIG: &str = r#"{"app":"a","class":"web","contract":"2026-11-05","form":"desktop",
  "mode":"local","os":"o","seed":"00112233445566778899aabbccddeeff","type":"core_config",
  "version":"1.0.0"}"#;

const FIRST: &str = "https://media1.example/a.mp4";
const SECOND: &str = "https://media2.example/b.mp4";

fn open_core() -> Core {
    let config: CoreConfig = serde_json::from_str(CONFIG).unwrap();
    Core::open_proto(&config.encode_proto().unwrap()).unwrap()
}

fn pb<T: platform_core::wire::Wired + serde::de::DeserializeOwned>(value: Value) -> Body {
    let typed: T = serde_json::from_value(value).unwrap();
    Wire::Proto.write(&typed).unwrap()
}

fn step(core: &mut Core, mono_ms: u64, events: Vec<Event>) -> CoreOut {
    let input = CoreIn {
        contract: WireDate::current(),
        tag: CoreInTag::default(),
        now_ms: 1_793_836_800_000_u64 + mono_ms,
        mono_ms,
        events,
    };
    let out = step_proto(core, &input.encode_proto().unwrap()).unwrap();
    CoreOut::decode_proto(&out).unwrap()
}

fn ev(value: Value) -> Event {
    serde_json::from_value(value).unwrap()
}

fn http_done(id: &str, status: u32, body: Option<Body>) -> Vec<Event> {
    vec![Event {
        id: Some(id.to_string()),
        body: EventBody::HttpDone {
            status,
            headers: BTreeMap::new(),
            body,
        },
    }]
}

/// Every command the core sent to the driver in this step, in order, as JSON for readable assertions.
fn player_ops(out: &CoreOut) -> Vec<Value> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Player { command } => Some(serde_json::to_value(command).unwrap()),
            _ => None,
        })
        .collect()
}

fn http_paths(out: &CoreOut) -> Vec<String> {
    out.effects
        .iter()
        .filter_map(|effect| match &effect.body {
            EffectBody::Http { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn effect_id(out: &CoreOut, path: &str) -> String {
    out.effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http { path: p, .. } if p == path => Some(effect.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request for {path} in {out:?}"))
}

/// Each attempt comes from another group, so the group skip rule leaves the second one standing.
fn attempt(id: &str, url: &str, group: &str) -> Value {
    json!({"id": id, "url": url, "kind": "hls", "group": group, "headers": {}, "verified": true})
}

fn open(generation: u32, start_at_ms: u64, url: &str) -> Value {
    json!({
        "op": "open",
        "url": url,
        "headers": {},
        "start_at_ms": start_at_ms,
        "generation": generation,
    })
}

fn driver(generation: u32, event: &Value) -> Vec<Event> {
    vec![ev(
        json!({"type": "driver", "generation": generation, "event": event}),
    )]
}

/// A position report. `video_width` of 0 is the driver saying the picture is gone.
fn position(time_ms: u64, video_width: u32) -> Value {
    json!({
        "kind": "position",
        "time_ms": time_ms,
        "duration_ms": 6_000_000,
        "video_width": video_width,
    })
}

fn action(id: &str, action: Value) -> Vec<Event> {
    vec![ev(json!({"id": id, "type": "action", "action": action}))]
}

fn play_view(out: &CoreOut) -> &contract::core_msg::PlayView {
    out.view
        .as_ref()
        .and_then(|v| v.play.as_ref())
        .expect("play view")
}

/// A play that is open on the first host, has shown a frame and sits at 10 s, with a second host
/// to move to.
fn playing() -> Core {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1"), attempt("two", SECOND, "g2")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    let out = step(&mut core, 2, http_done(&play, 200, Some(answer)));
    assert_eq!(player_ops(&out), [open(1, 0, FIRST)]);
    let out = step(&mut core, 3, driver(1, &json!({"kind": "first_frame"})));
    assert_eq!(play_view(&out).state, PlayState::Playing);
    // the viewer reaches 10 s with a picture
    step(&mut core, 4, driver(1, &position(10_000, 1_920)));
    core
}

/// A core that signed in and entered a profile, so a saved position can leave the core.
fn watching() -> Core {
    let mut core = open_core();
    let first = step(&mut core, 0, Vec::new());
    let kept = first.effects[1].id.clone();
    step(
        &mut core,
        1,
        vec![Event {
            id: Some(kept),
            body: EventBody::SecretDone { value: None },
        }],
    );
    let out = step(
        &mut core,
        2,
        action(
            "s1",
            json!({"action": "sign_in", "email": "a@b.example", "password": "x"}),
        ),
    );
    let sign_in = effect_id(&out, "/v1/auth/password");
    let tokens = pb::<SignedIn>(json!({
        "user_id": "u1",
        "email": "a@b.example",
        "access_token": "at",
        "refresh_token": "rt",
        "expires_in": 3_600,
    }));
    step(&mut core, 3, http_done(&sign_in, 200, Some(tokens)));
    let out = step(
        &mut core,
        4,
        action("p1", json!({"action": "enter_profile", "profile": "p1"})),
    );
    let enter = effect_id(&out, "/v1/profiles/p1/enter");
    let profile = json!({"id": "p1", "name": "A", "kids": false, "main": true, "has_pin": false});
    let entered = pb::<ProfileEntered>(json!({"profile": profile, "home": "home"}));
    step(&mut core, 5, http_done(&enter, 200, Some(entered)));
    core
}

#[test]
fn c30_p39_no_picture_moves_on_only_past_3_s_by_the_clock_and_2_5_s_of_video() {
    let mut core = playing();
    // the picture goes at 5 s by the clock, with the video at 10 s
    let first = step(&mut core, 5_000, driver(1, &position(10_000, 0)));
    assert!(player_ops(&first).is_empty(), "the rule has just started");
    // 5 s by the clock, but the video moved 2 s: sound with no picture is still playing
    let waiting = step(&mut core, 10_000, driver(1, &position(12_000, 0)));
    assert!(
        player_ops(&waiting).is_empty(),
        "2 s of video is not 2.5 s, so nothing moves yet"
    );
    // past both: the next host opens at the second the viewer was on
    let moved = step(&mut core, 10_001, driver(1, &position(12_600, 0)));
    assert_eq!(
        player_ops(&moved),
        [json!({"op": "close"}), open(2, 12_600, SECOND)]
    );
}

#[test]
fn c103_p35_a_failover_while_paused_opens_the_next_host_paused() {
    let mut core = playing();
    let held = step(&mut core, 5_000, action("a2", json!({"action": "pause"})));
    assert_eq!(player_ops(&held), [json!({"op": "pause"})]);
    assert_eq!(play_view(&held).state, PlayState::Paused);
    let moved = step(
        &mut core,
        6_000,
        driver(1, &json!({"kind": "error", "class": "network"})),
    );
    assert_eq!(
        player_ops(&moved),
        [
            json!({"op": "close"}),
            open(2, 10_000, SECOND),
            json!({"op": "pause"}),
        ],
        "a paused viewer, or one behind the picker, must not be made to watch again"
    );
}

#[test]
fn c103_p35_entering_a_profile_stops_what_plays() {
    let mut core = playing();
    let moved = step(
        &mut core,
        5_000,
        action("a3", json!({"action": "enter_profile", "profile": "p1"})),
    );
    assert_eq!(
        player_ops(&moved),
        [json!({"op": "close"})],
        "nothing plays on into another profile"
    );
    assert_eq!(play_view(&moved).state, PlayState::Ended);
    assert_eq!(
        http_paths(&moved),
        ["/v1/play/p1/events", "/v1/profiles/p1/enter"],
        "the play that was cut off still says what it saw at its host"
    );
}

#[test]
fn c32_c68_h42_nothing_is_saved_before_the_first_frame() {
    let mut core = watching();
    let out = step(
        &mut core,
        6,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    // the answer carries a position another device left
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 30_000,
        "dropped": 0,
        "more": false,
    }));
    let out = step(&mut core, 7, http_done(&play, 200, Some(answer)));
    assert_eq!(player_ops(&out), [open(1, 30_000, FIRST)]);
    // the viewer leaves before any frame, so this device saw nothing to save
    let out = step(&mut core, 8, action("a2", json!({"action": "stop"})));
    assert_eq!(player_ops(&out), [json!({"op": "close"})]);
    assert_eq!(
        http_paths(&out),
        ["/v1/play/p1/events"],
        "no position may go out, or the server's own value would be written back: {out:?}"
    );
    // The one thing that does go out is the play report, and this is the shape that says the
    // viewer left before the picture ever came: an end, and no first frame beside it.
    let events = reported(&out, "p1");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, PlayEventName::Ended);
    assert_eq!(events[0].host.as_deref(), Some("media1.example"));
}

#[test]
fn c58_a_skip_window_with_nothing_left_to_show_is_dropped() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action(
            "a1",
            json!({"action": "play", "title": "tv:9",
                   "episode": {"season": 1, "episode": 2}}),
        ),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "next_episode": {"season": 1, "episode": 3},
        "dropped": 0,
        "more": false,
    }));
    step(&mut core, 2, http_done(&play, 200, Some(answer)));
    step(&mut core, 3, driver(1, &json!({"kind": "first_frame"})));
    // a known length makes the core ask for the marks, series only
    let out = step(&mut core, 4, driver(1, &position(10_000, 1_920)));
    let marks = effect_id(&out, "/v1/play/p1/marks");
    // the recap runs 500 ms, so hiding its button 1 s early leaves nothing to show
    let windows = pb::<Marks>(json!({"windows": [
        {"kind": "recap", "start_ms": 1_000, "end_ms": 1_500},
        {"kind": "intro", "start_ms": 5_000, "end_ms": 20_000},
    ]}));
    let out = step(&mut core, 5, http_done(&marks, 200, Some(windows)));
    let shown = &play_view(&out).windows;
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].kind, WindowKind::Intro);
    assert_eq!(shown[0].end_ms, 19_000);
    assert_eq!(shown[0].seek_to_ms, Some(20_000));
}

#[test]
fn a_viewer_who_keeps_seeking_is_not_a_dead_source_but_a_stall_after_it_still_runs_out() {
    let mut core = playing();
    // the first seek stalls at 5 s, and with no more seeks the wait would end at 20 s
    step(&mut core, 5_000, driver(1, &json!({"kind": "stalled"})));
    step(
        &mut core,
        10_000,
        action("a", json!({"action": "seek", "to_ms": 100_000})),
    );
    step(
        &mut core,
        18_000,
        action("b", json!({"action": "seek", "to_ms": 200_000})),
    );
    let waiting = step(&mut core, 25_000, Vec::new());
    assert!(
        player_ops(&waiting).is_empty(),
        "the last seek was only 7 s ago"
    );
    // 15 s after the last seek the source really is gone
    let moved = step(&mut core, 33_001, Vec::new());
    assert_eq!(
        player_ops(&moved),
        [json!({"op": "close"}), open(2, 200_000, SECOND)]
    );
}

/// Starts this episode, as the address of an episode that follows would, up to its first frame.
fn episode_plays(
    core: &mut Core,
    mono_ms: u64,
    out: &CoreOut,
    generation: u32,
    next: u32,
) -> CoreOut {
    let play = effect_id(out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": format!("p{generation}"),
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "next_episode": {"season": 1, "episode": next},
        "autoplay_next": true,
        "dropped": 0,
        "more": false,
    }));
    step(core, mono_ms, http_done(&play, 200, Some(answer)));
    step(
        core,
        mono_ms + 1,
        driver(generation, &json!({"kind": "first_frame"})),
    )
}

#[test]
fn the_third_episode_in_a_row_with_nobody_there_waits_to_be_asked() {
    let mut core = watching();
    let mut out = step(
        &mut core,
        6,
        action(
            "a1",
            json!({"action": "play", "title": "tv:7", "episode": {"season": 1, "episode": 1}}),
        ),
    );
    let mut clock = 10;
    for episode in 1..=2 {
        episode_plays(&mut core, clock, &out, episode, episode + 1);
        out = step(
            &mut core,
            clock + 2,
            driver(episode, &json!({"kind": "ended"})),
        );
        assert!(!play_view(&out).still_asking, "episode {episode}");
        assert!(
            http_paths(&out).iter().any(|path| path == "/v1/play"),
            "episode {episode} moved on by itself: {out:?}"
        );
        clock += 10;
    }
    episode_plays(&mut core, clock, &out, 3, 4);
    let out = step(&mut core, clock + 2, driver(3, &json!({"kind": "ended"})));
    assert!(play_view(&out).still_asking, "{out:?}");
    assert!(http_paths(&out).is_empty(), "nothing starts: {out:?}");
}

/// A play that has shown a frame, from an answer with these languages.
fn playing_with(core: &mut Core, audio: Option<&str>, subtitles: Option<&str>) {
    let out = step(
        core,
        6,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "audio_default": audio,
        "subtitle_default": subtitles,
        "dropped": 0,
        "more": false,
    }));
    step(core, 7, http_done(&play, 200, Some(answer)));
    step(core, 8, driver(1, &json!({"kind": "first_frame"})));
}

fn tracks() -> Value {
    json!({
        "kind": "tracks",
        "audio": [{"id": "a1", "lang": "en", "selected": true}, {"id": "a2", "lang": "de"}],
        "text": [{"id": "t1", "lang": "en", "selected": true}, {"id": "t2", "lang": "fr-CA"}],
    })
}

#[test]
fn the_languages_a_profile_keeps_are_set_once_the_tracks_are_known() {
    let mut core = watching();
    playing_with(&mut core, Some("de"), Some("fr"));
    let out = step(&mut core, 9, driver(1, &tracks()));
    assert_eq!(
        player_ops(&out),
        [
            json!({"op": "select_audio", "track": "a2"}),
            json!({"op": "select_text", "track": "t2"}),
        ]
    );
    // the same report after the change is not a reason to set them again
    let again = step(&mut core, 10, driver(1, &tracks()));
    assert!(player_ops(&again).is_empty());
}

#[test]
fn with_no_language_kept_subtitles_stay_off_whatever_the_source_marks() {
    let mut core = watching();
    playing_with(&mut core, None, None);
    let out = step(&mut core, 9, driver(1, &tracks()));
    assert_eq!(player_ops(&out), [json!({"op": "select_text"})]);
}

#[test]
fn a_choice_in_the_player_is_kept_for_the_profile() {
    let mut core = watching();
    playing_with(&mut core, None, None);
    step(&mut core, 9, driver(1, &tracks()));
    let out = step(
        &mut core,
        10,
        action("a2", json!({"action": "select_audio", "track": "a2"})),
    );
    assert_eq!(
        player_ops(&out),
        [json!({"op": "select_audio", "track": "a2"})]
    );
    let batch: CommandBatch = request_body(&out, "/v1/commands");
    assert!(
        batch.ops.iter().any(|op| matches!(
            &op.command,
            Command::Setting { key: SettingKey::AudioLanguage, value } if value == "de"
        )),
        "{batch:?}"
    );
}

/// The body of the one request the core sent to `path`, decoded from protobuf.
fn request_body<T: platform_core::wire::Wired>(out: &CoreOut, path: &str) -> T {
    let body = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http {
                path: p,
                body: Some(body),
                ..
            } if p == path => Some(body),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no request with body for {path} in {out:?}"));
    Wire::Proto.read(body.as_bytes()).expect("a protobuf body")
}

/// Every event of a play report.
fn reported(out: &CoreOut, play_id: &str) -> Vec<PlayEvent> {
    let batch: PlayEvents = request_body(out, &format!("/v1/play/{play_id}/events"));
    batch.events
}

/// A finished play reports what it saw at its host and nothing about who watched it.
#[test]
fn a_finished_play_reports_its_start_delay_its_rebuffers_and_its_host() {
    let mut core = playing();
    // the picture stops twice and comes back, which is what a rebuffer is
    step(&mut core, 20_000, driver(1, &json!({"kind": "stalled"})));
    step(&mut core, 22_000, driver(1, &position(11_000, 1_920)));
    step(&mut core, 40_000, driver(1, &json!({"kind": "stalled"})));
    step(&mut core, 42_000, driver(1, &position(12_000, 1_920)));
    let out = step(&mut core, 50_000, action("a9", json!({"action": "stop"})));
    let events = reported(&out, "p1");
    let names: Vec<PlayEventName> = events.iter().map(|event| event.name).collect();
    assert_eq!(
        names,
        [
            PlayEventName::FirstFrame,
            PlayEventName::Rebuffer,
            PlayEventName::Rebuffer,
            PlayEventName::Ended,
        ]
    );
    assert!(
        events.iter().all(|event| {
            event.host.as_deref() == Some("media1.example")
                && event.attempt.as_deref() == Some("one")
        }),
        "every event names the host it is about: {events:?}"
    );
    // the frame came one step after the open, and the open is what the delay is measured from
    assert_eq!(events[0].first_frame_ms, Some(1));
}

/// Leaving twice reports once.
#[test]
fn a_play_reports_once_however_many_times_it_is_left() {
    let mut core = playing();
    let first = step(&mut core, 50_000, action("a9", json!({"action": "stop"})));
    assert!(
        http_paths(&first).contains(&"/v1/play/p1/events".to_owned()),
        "{first:?}"
    );
    let again = step(&mut core, 51_000, action("a10", json!({"action": "stop"})));
    assert!(
        !http_paths(&again).contains(&"/v1/play/p1/events".to_owned()),
        "a second stop must not report the same play twice: {again:?}"
    );
}

/// A failover keeps the error class of the host that broke, and an exit before the picture ever
/// came needs no word of its own: the report carries an end and no first frame.
#[test]
fn a_report_keeps_the_error_class_of_the_host_that_broke() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p9",
        "attempts": [attempt("one", FIRST, "g1"), attempt("two", SECOND, "g2")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    step(&mut core, 2, http_done(&play, 200, Some(answer)));
    // the first host breaks, the second is opened, and the viewer leaves before any frame
    step(
        &mut core,
        3,
        driver(1, &json!({"kind": "error", "class": "segment"})),
    );
    let out = step(&mut core, 9_000, action("a2", json!({"action": "stop"})));
    let events = reported(&out, "p9");
    let failure = events
        .iter()
        .find(|event| event.name == PlayEventName::Failure)
        .expect("the host that broke");
    assert_eq!(failure.failure, Some(contract::driver::ErrorClass::Segment));
    assert_eq!(failure.host.as_deref(), Some("media1.example"));
    assert!(
        !events
            .iter()
            .any(|event| event.name == PlayEventName::FirstFrame),
        "no frame ever came: {events:?}"
    );
    let ended = events
        .iter()
        .find(|event| event.name == PlayEventName::Ended)
        .expect("an end");
    assert_eq!(
        ended.host.as_deref(),
        Some("media2.example"),
        "it ended at the host it had moved to, which is where it gave up"
    );
}

#[test]
fn a_protected_attempt_forwards_key_delivery_to_open() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let mut protected = attempt("one", FIRST, "g1");
    protected["key"] = json!({
        "system": "fair_play",
        "path": "/v1/play/p9/key",
        "certificate_path": "/v1/play/p9/key/cert",
    });
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p9",
        "attempts": [protected],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    let out = step(&mut core, 2, http_done(&play, 200, Some(answer)));
    assert_eq!(
        player_ops(&out),
        [json!({
            "op": "open",
            "url": FIRST,
            "headers": {},
            "start_at_ms": 0,
            "generation": 1,
            "key": {
                "system": "fair_play",
                "path": "/v1/play/p9/key",
                "certificate_path": "/v1/play/p9/key/cert",
            },
        })]
    );
}

#[test]
fn a_key_error_fails_over_and_gives_up_honestly_when_exhausted() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let mut protected = attempt("one", FIRST, "g1");
    protected["key"] = json!({
        "system": "widevine",
        "path": "/v1/play/p10/key",
    });
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p10",
        "attempts": [protected, attempt("two", SECOND, "g2")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    step(&mut core, 2, http_done(&play, 200, Some(answer)));
    let failover = step(
        &mut core,
        3,
        driver(1, &json!({"kind": "error", "class": "key"})),
    );
    assert_eq!(
        player_ops(&failover),
        [json!({"op": "close"}), open(2, 0, SECOND)]
    );
    assert_eq!(play_view(&failover).state, PlayState::Switching);

    let exhausted = step(
        &mut core,
        4,
        driver(2, &json!({"kind": "error", "class": "key"})),
    );
    assert_eq!(play_view(&exhausted).state, PlayState::Failed);
    let notice = exhausted.effects.iter().find(|effect| {
        matches!(
            &effect.body,
            EffectBody::View { notice: Some(n), .. } if n.label == "play-failed"
        )
    });
    assert!(
        notice.is_some(),
        "expected play-failed notice in {exhausted:?}"
    );

    let stopped = step(&mut core, 5_000, action("a2", json!({"action": "stop"})));
    let events = reported(&stopped, "p10");
    let key_failures: Vec<&PlayEvent> = events
        .iter()
        .filter(|e| {
            e.name == PlayEventName::Failure && e.failure == Some(contract::driver::ErrorClass::Key)
        })
        .collect();
    assert_eq!(
        key_failures.len(),
        2,
        "expected two key failures in {events:?}"
    );
}

#[test]
fn an_expired_attempt_is_skipped_at_start_and_again_at_failover() {
    let mut core = open_core();
    step(&mut core, 0, vec![]);
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let mut initially_expired = attempt("expired", "https://expired.example/a", "g0");
    initially_expired["expires_at_ms"] = json!(1_793_836_800_002_u64);
    let mut expires_during_play = attempt("soon", "https://soon.example/a", "g2");
    expires_during_play["expires_at_ms"] = json!(1_793_836_800_003_u64);
    let answer = json!({
        "play_id": "p1",
        "attempts": [
            initially_expired, attempt("one", FIRST, "g1"), expires_during_play,
            attempt("two", SECOND, "g3")
        ],
        "start_at_ms": 0, "dropped": 0, "more": false,
    });
    let out = step(
        &mut core,
        2,
        http_done(&play, 200, Some(pb::<PlayAnswer>(answer))),
    );
    assert_eq!(player_ops(&out), [open(1, 0, FIRST)]);
    let out = step(
        &mut core,
        3,
        driver(1, &json!({"kind": "error", "class": "network"})),
    );
    assert!(player_ops(&out).contains(&open(2, 0, SECOND)));
}

#[test]
fn expired_initial_and_late_sources_wait_for_an_available_alternative() {
    let mut core = open_core();
    step(&mut core, 0, vec![]);
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let mut expired_initial = attempt("old", FIRST, "g1");
    expired_initial["expires_at_ms"] = json!(1_793_836_800_002_u64);
    let initial = json!({
        "play_id": "p1", "attempts": [expired_initial],
        "start_at_ms": 0, "dropped": 0, "more": true,
    });
    let out = step(
        &mut core,
        2,
        http_done(&play, 200, Some(pb::<PlayAnswer>(initial))),
    );
    assert!(player_ops(&out).is_empty());
    let more = effect_id(&out, "/v1/play/p1/more");
    let mut expired_late = attempt("old-late", "https://late.example/a", "g2");
    expired_late["expires_at_ms"] = json!(1_793_836_800_003_u64);
    let late = json!({"attempts":[expired_late, attempt("open", SECOND, "g3")], "more":false});
    let out = step(
        &mut core,
        3,
        http_done(&more, 200, Some(pb::<MoreAttempts>(late))),
    );
    assert_eq!(player_ops(&out), [open(1, 0, SECOND)]);
}

#[test]
fn parity_player_mints_watch_session_id_and_marks_restart_on_seek_zero() {
    let command_batch = |out: &CoreOut| -> CommandBatch {
        out.effects
            .iter()
            .find_map(|e| match &e.body {
                EffectBody::Http { path, body, .. } if path == "/v1/commands" => body
                    .as_ref()
                    .and_then(|b| CommandBatch::decode_proto(b.as_bytes()).ok()),
                _ => None,
            })
            .expect("command batch")
    };

    let mut core = watching();
    let out = step(
        &mut core,
        6,
        action(
            "a1",
            json!({"action": "play", "title": "tv:12", "episode": {"season": 1, "episode": 1}}),
        ),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = json!({
        "play_id": "p-parity-1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    });
    step(
        &mut core,
        7,
        http_done(&play, 200, Some(pb::<PlayAnswer>(answer))),
    );
    step(&mut core, 8, driver(1, &json!({"kind": "first_frame"})));
    step(&mut core, 9, driver(1, &position(31_000, 1_920)));
    let hb = step(&mut core, 30_009, vec![]);
    let hb_batch = command_batch(&hb);
    let (ws1, intent1) = match &hb_batch.ops[0].command {
        Command::Position {
            watch_session_id,
            intent,
            ..
        } => (watch_session_id.clone().unwrap(), *intent),
        other => panic!("expected position command, got {other:?}"),
    };
    assert!(!ws1.is_empty() && ws1.len() <= 64);
    assert_eq!(intent1, Some(PositionIntent::Progress));

    let seek_out = step(
        &mut core,
        31_000,
        action("a2", json!({"action": "seek", "to_ms": 120_000})),
    );
    let seek_batch = command_batch(&seek_out);
    match &seek_batch.ops[0].command {
        Command::Position {
            watch_session_id,
            intent,
            ..
        } => {
            assert_eq!(watch_session_id.as_deref(), Some(ws1.as_str()));
            assert_eq!(*intent, Some(PositionIntent::Seek));
        }
        other => panic!("expected position command, got {other:?}"),
    }

    let restart_out = step(
        &mut core,
        32_000,
        action("a3", json!({"action": "seek", "to_ms": 0})),
    );
    let restart_batch = command_batch(&restart_out);
    let (ws2, pos2, intent2) = match &restart_batch.ops[0].command {
        Command::Position {
            watch_session_id,
            position_s,
            intent,
            ..
        } => (watch_session_id.clone().unwrap(), *position_s, *intent),
        other => panic!("expected position command, got {other:?}"),
    };
    assert_ne!(ws2, ws1);
    assert!(!ws2.is_empty() && ws2.len() <= 64);
    assert_eq!(pos2, 0);
    assert_eq!(intent2, Some(PositionIntent::Restart));
}

#[test]
fn set_rate_clamps_emits_driver_rate_and_survives_source_failover() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action("a1", json!({"action": "play", "title": "movie:550"})),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = json!({
        "play_id": "p-rate-1",
        "attempts": [
            attempt("one", FIRST, "g1"),
            attempt("two", SECOND, "g2"),
        ],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    });
    step(
        &mut core,
        2,
        http_done(&play, 200, Some(pb::<PlayAnswer>(answer))),
    );
    step(&mut core, 3, driver(1, &json!({"kind": "first_frame"})));

    // SetRate 150 emits DriverCommand::Rate { percent: 150 } and updates PlayView.rate_percent.
    let out = step(
        &mut core,
        4,
        action("a2", json!({"action": "set_rate", "percent": 150})),
    );
    assert!(
        player_ops(&out)
            .iter()
            .any(|cmd| cmd == &json!({"op": "rate", "percent": 150})),
        "{:?}",
        player_ops(&out)
    );
    assert_eq!(play_view(&out).rate_percent, Some(150));

    // Extreme values clamp to 25..=400.
    let out = step(
        &mut core,
        5,
        action("a3", json!({"action": "set_rate", "percent": 999})),
    );
    assert_eq!(play_view(&out).rate_percent, Some(400));
    let out = step(
        &mut core,
        6,
        action("a4", json!({"action": "set_rate", "percent": 125})),
    );
    assert_eq!(play_view(&out).rate_percent, Some(125));

    // Source failover re-applies the active rate_percent on the replacement attempt.
    let out = step(
        &mut core,
        7,
        driver(1, &json!({"kind": "error", "class": "network"})),
    );
    let cmds = player_ops(&out);
    assert!(
        cmds.iter()
            .any(|cmd| cmd["op"] == "open" && cmd["generation"] == 2),
        "{cmds:?}"
    );
    assert!(
        cmds.iter()
            .any(|cmd| cmd == &json!({"op": "rate", "percent": 125})),
        "failover must re-apply active playback rate: {cmds:?}"
    );
}

#[test]
fn subtitles_loaded_wires_file_into_marks_request_and_cycles_with_next_subtitle_file() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1,
        action(
            "a1",
            json!({"action": "play", "title": "tv:42", "episode": {"season": 1, "episode": 1}}),
        ),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = json!({
        "play_id": "p-sub-1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "subtitle_default": "en",
        "dropped": 0,
        "more": false,
    });
    let out = step(
        &mut core,
        2,
        http_done(&play, 200, Some(pb::<PlayAnswer>(answer))),
    );
    let subs_id = effect_id(&out, "/v1/subtitles?title=tv:42&episode=1:1");
    let sub_list = json!({
        "languages": [
            {
                "lang": "en",
                "label": "English",
                "files": [
                    {"id": "sub-en-1", "hearing_impaired": false},
                    {"id": "sub-en-2", "hearing_impaired": true}
                ]
            },
            {
                "lang": "es",
                "label": "Español",
                "files": [
                    {"id": "sub-es-1", "hearing_impaired": false}
                ]
            }
        ]
    });
    let out = step(
        &mut core,
        3,
        http_done(
            &subs_id,
            200,
            Some(pb::<contract::play::SubtitleList>(sub_list)),
        ),
    );
    assert_eq!(
        play_view(&out).active_subtitle_file.as_deref(),
        Some("sub-en-1")
    );
    assert_eq!(
        play_view(&out)
            .subtitles
            .as_ref()
            .map(|list| list.languages.len()),
        Some(2)
    );

    // First frame + duration now sends MarksRequest WITH file: Some("sub-en-1")!
    step(&mut core, 4, driver(1, &json!({"kind": "first_frame"})));
    let out = step(&mut core, 5, driver(1, &position(5_000, 1_800)));
    let marks_body = out
        .effects
        .iter()
        .find_map(|effect| match &effect.body {
            EffectBody::Http { path, body, .. } if path == "/v1/play/p-sub-1/marks" => body.clone(),
            _ => None,
        })
        .expect("marks request emitted");
    let marks_req = contract::play::MarksRequest::decode_proto(marks_body.as_bytes())
        .expect("MarksRequest decodes");
    assert_eq!(marks_req.file.as_deref(), Some("sub-en-1"));

    // NextSubtitleFile cycles within the active language (sub-en-1 -> sub-en-2 -> sub-en-1).
    let out = step(
        &mut core,
        6,
        action("a2", json!({"action": "next_subtitle_file"})),
    );
    assert_eq!(
        play_view(&out).active_subtitle_file.as_deref(),
        Some("sub-en-2")
    );
    let out = step(
        &mut core,
        7,
        action("a3", json!({"action": "next_subtitle_file"})),
    );
    assert_eq!(
        play_view(&out).active_subtitle_file.as_deref(),
        Some("sub-en-1")
    );

    // Selecting a sidecar file in another language switches active_subtitle_file and turns off embedded text.
    let out = step(
        &mut core,
        8,
        action("a4", json!({"action": "select_text", "track": "sub-es-1"})),
    );
    assert_eq!(
        play_view(&out).active_subtitle_file.as_deref(),
        Some("sub-es-1")
    );
    assert!(
        player_ops(&out)
            .iter()
            .any(|cmd| cmd == &json!({"op": "select_text"})),
        "selecting sidecar must disable embedded text track to prevent double captions: {:?}",
        player_ops(&out)
    );
}

#[test]
fn pausing_while_starting_clears_the_deadline_and_unpausing_arms_it_again() {
    let mut core = open_core();
    step(&mut core, 0, Vec::new());
    let out = step(
        &mut core,
        1_000,
        action("a1", json!({"action": "play", "title": "movie:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1"), attempt("two", SECOND, "g2")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }));
    let out = step(&mut core, 2_000, http_done(&play, 200, Some(answer)));
    assert_eq!(player_ops(&out), [open(1, 0, FIRST)]);
    assert_eq!(play_view(&out).state, PlayState::Starting);

    // Pause before the first frame arrives: the driver is paused, so no start deadline may expire.
    let paused = step(&mut core, 3_000, action("a2", json!({"action": "pause"})));
    assert_eq!(player_ops(&paused), [json!({"op": "pause"})]);
    let waited = step(&mut core, 60_000, Vec::new());
    assert!(
        player_ops(&waited).is_empty(),
        "a paused starting player must not switch or fail on its start deadline: {:?}",
        player_ops(&waited)
    );
    assert!(
        waited.view.as_ref().and_then(|v| v.play.as_ref()).is_none(),
        "state must not have moved to switching or failed while paused: {:?}",
        waited.view
    );

    // Unpause while still starting: Play goes to the driver and a fresh deadline catches a dead host.
    let resumed = step(
        &mut core,
        61_000,
        action("a3", json!({"action": "unpause"})),
    );
    assert_eq!(player_ops(&resumed), [json!({"op": "play"})]);
    let still_waiting = step(&mut core, 75_000, Vec::new());
    assert!(player_ops(&still_waiting).is_empty());
    let switched = step(&mut core, 76_000, Vec::new());
    assert_eq!(
        player_ops(&switched),
        [json!({"op": "close"}), open(2, 0, SECOND)],
        "a dead source must still fail over once the viewer unpauses"
    );
}

#[test]
fn opening_a_source_while_already_paused_does_not_arm_the_start_deadline() {
    let mut core = playing();
    step(&mut core, 5_000, action("a2", json!({"action": "pause"})));
    let moved = step(
        &mut core,
        6_000,
        driver(1, &json!({"kind": "error", "class": "network"})),
    );
    assert_eq!(
        player_ops(&moved),
        [
            json!({"op": "close"}),
            open(2, 10_000, SECOND),
            json!({"op": "pause"}),
        ]
    );
    let waited = step(&mut core, 60_000, Vec::new());
    assert!(
        player_ops(&waited).is_empty(),
        "a failover opened while paused must not time out and give up while still paused: {:?}",
        player_ops(&waited)
    );
}

/// Play on a series from a page that names no episode: the server picks one and says which, and
/// from then on it is the episode of the play.
#[test]
fn the_episode_the_server_picked_is_the_episode_of_the_play() {
    let mut core = watching();
    let out = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/watch/tv/7"}))],
    );
    let asked: contract::play::PlayRequest = request_body(&out, "/v1/play");
    assert_eq!(asked.episode, None);
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 61_000,
        "episode": {"season": 2, "episode": 3},
        "next_episode": {"season": 2, "episode": 4},
        "dropped": 0,
        "more": false,
    }));
    let picked = Some(contract::EpisodeRef {
        season: 2,
        episode: 3,
    });
    let out = step(&mut core, 7, http_done(&play, 200, Some(answer)));
    assert_eq!(play_view(&out).episode, picked);
    assert_eq!(player_ops(&out), [open(1, 61_000, FIRST)]);
    assert!(
        http_paths(&out).contains(&"/v1/subtitles?title=tv:7&episode=2:3".to_owned()),
        "{out:?}"
    );

    step(&mut core, 8, driver(1, &json!({"kind": "first_frame"})));
    let out = step(&mut core, 9, driver(1, &position(70_000, 1_920)));
    assert!(
        http_paths(&out).contains(&"/v1/play/p1/marks".to_owned()),
        "a series has skip marks: {out:?}"
    );
    let out = step(&mut core, 10, action("a2", json!({"action": "stop"})));
    let saved: contract::command::CommandBatch = request_body(&out, "/v1/commands");
    let [op] = &saved.ops[..] else {
        panic!("one position: {saved:?}");
    };
    let Command::Position { title, episode, .. } = &op.command else {
        panic!("a position: {op:?}");
    };
    assert_eq!((title.to_string().as_str(), episode), ("tv:7", &picked));
}

/// When a source of the picked episode breaks, the next one goes on in that episode at the same
/// place, and at its end that episode is saved and the one the server named next is asked for.
#[test]
fn a_source_that_breaks_in_a_picked_episode_keeps_the_episode() {
    let mut core = watching();
    let out = step(
        &mut core,
        6,
        vec![ev(json!({"type": "address", "address": "/watch/tv/7"}))],
    );
    let play = effect_id(&out, "/v1/play");
    let answer = pb::<PlayAnswer>(json!({
        "play_id": "p1",
        "attempts": [attempt("one", FIRST, "g1"), attempt("two", SECOND, "g2")],
        "start_at_ms": 61_000,
        "episode": {"season": 2, "episode": 3},
        "next_episode": {"season": 4, "episode": 2},
        "autoplay_next": true,
        "dropped": 0,
        "more": false,
    }));
    let of = |season, episode| Some(contract::EpisodeRef { season, episode });
    step(&mut core, 7, http_done(&play, 200, Some(answer)));
    step(&mut core, 8, driver(1, &json!({"kind": "first_frame"})));
    step(&mut core, 9, driver(1, &position(70_000, 1_920)));
    let out = step(
        &mut core,
        10,
        driver(1, &json!({"kind": "error", "class": "network"})),
    );
    assert!(
        player_ops(&out).contains(&open(2, 70_000, SECOND)),
        "{out:?}"
    );
    assert_eq!(play_view(&out).episode, of(2, 3));
    assert_eq!(play_view(&out).next_episode, of(4, 2));

    step(&mut core, 11, driver(2, &json!({"kind": "first_frame"})));
    step(&mut core, 12, driver(2, &position(80_000, 1_920)));
    let out = step(&mut core, 13, driver(2, &json!({"kind": "ended"})));
    let saved: CommandBatch = request_body(&out, "/v1/commands");
    let [op] = &saved.ops[..] else {
        panic!("one position: {saved:?}");
    };
    let Command::Position { episode, .. } = &op.command else {
        panic!("a position: {op:?}");
    };
    assert_eq!(*episode, of(2, 3));
    let asked: contract::play::PlayRequest = request_body(&out, "/v1/play");
    assert_eq!(asked.episode, of(4, 2));
}

/// A server from before this knew the field answers 400, and one that names no episode leaves the
/// one that was asked for.
#[test]
fn a_server_that_does_not_name_the_episode_is_still_understood() {
    let mut core = watching();
    let out = step(
        &mut core,
        6,
        action("a1", json!({"action": "play", "title": "tv:7"})),
    );
    let play = effect_id(&out, "/v1/play");
    let out = step(&mut core, 7, http_done(&play, 400, None));
    assert_eq!(play_view(&out).state, PlayState::Failed);

    let out = step(
        &mut core,
        8,
        action(
            "a2",
            json!({"action": "play", "title": "tv:7", "episode": {"season": 1, "episode": 1}}),
        ),
    );
    let out = episode_plays(&mut core, 9, &out, 1, 2);
    let asked = contract::EpisodeRef {
        season: 1,
        episode: 1,
    };
    assert_eq!(play_view(&out).episode, Some(asked));
}

/// Each request to this path: the profile it says it is for and the scope it is kept under.
fn said(out: &CoreOut, wanted: &str) -> Vec<(Option<String>, Option<String>)> {
    let of = |effect: &contract::core_msg::Effect| match &effect.body {
        EffectBody::Http {
            path,
            headers,
            scope,
            ..
        } if path == wanted => Some((
            headers.get(contract::api::PROFILE_HEADER).cloned(),
            scope.clone(),
        )),
        _ => None,
    };
    out.effects.iter().filter_map(of).collect()
}

fn who(id: &str) -> Value {
    json!({"id": id, "name": "A", "kids": false, "main": id == "p1", "has_pin": false})
}

fn let_in(id: &str, name: &str) -> Vec<Event> {
    let body = pb::<ProfileEntered>(json!({"profile": who(name), "home": "home"}));
    http_done(id, 200, Some(body))
}

/// The session was switched to `p2` from outside, and a page of `p1` finds it out.
fn followed_to_p2(core: &mut Core, mono_ms: u64) -> CoreOut {
    let out = step(
        core,
        mono_ms,
        vec![ev(json!({"type": "address", "address": "/browse"}))],
    );
    let page = effect_id(&out, "/v1/screens/home");
    let error = pb::<contract::error::ErrorBody>(json!({
        "code": "conflict", "label": "error.try_again", "build": "b"
    }));
    let out = step(core, mono_ms + 1, http_done(&page, 409, Some(error)));
    let asked = effect_id(&out, "/v1/profiles");
    let list = json!({"profiles": [who("p1"), who("p2")], "active": "p2"});
    let list = pb::<contract::account::ProfileList>(list);
    step(core, mono_ms + 2, http_done(&asked, 200, Some(list)))
}

fn one_host() -> Body {
    pb::<PlayAnswer>(json!({
        "play_id": "x1",
        "attempts": [attempt("one", FIRST, "g1")],
        "start_at_ms": 0,
        "dropped": 0,
        "more": false,
    }))
}

/// A film asked for in `p1`, and the id of the request.
fn pressed_play(core: &mut Core, mono_ms: u64) -> String {
    let press = action("a1", json!({"action": "play", "title": "movie:7"}));
    let out = step(core, mono_ms, press);
    effect_id(&out, "/v1/play")
}

/// The film opens, shows a frame and reaches 10 s.
fn film_runs(core: &mut Core, mono_ms: u64, play: &str) {
    step(core, mono_ms, http_done(play, 200, Some(one_host())));
    step(core, mono_ms, driver(1, &json!({"kind": "first_frame"})));
    step(core, mono_ms, driver(1, &position(10_000, 1_920)));
}

const P1: (&str, &str) = ("p1", "u1/p1");

/// The film ends in this step, and its last place is saved in the profile it was started in.
fn ends_in_p1(out: &CoreOut) {
    assert_eq!(player_ops(out), [json!({"op": "close"})]);
    assert_eq!(play_view(out).state, PlayState::Ended);
    let p1 = (Some(P1.0.to_string()), Some(P1.1.to_string()));
    assert_eq!(said(out, "/v1/commands"), [p1]);
}

/// Nothing of the film is left to be sent, whatever the viewer or the clock does.
fn is_over(core: &mut Core, mono_ms: u64) {
    let stop = action("a9", json!({"action": "stop"}));
    for events in [stop, Vec::new(), driver(1, &position(20_000, 1_920))] {
        let out = step(core, mono_ms + 120_000, events);
        assert_eq!(said(&out, "/v1/commands"), [], "{out:?}");
        assert_eq!(player_ops(&out), [Value::Null; 0]);
    }
}

#[test]
fn a_film_ends_when_its_profile_is_left_from_outside() {
    let mut core = watching();
    let play = pressed_play(&mut core, 6);
    film_runs(&mut core, 7, &play);
    let out = followed_to_p2(&mut core, 8);
    ends_in_p1(&out);
    is_over(&mut core, 11);
}

#[test]
fn a_film_answered_after_its_profile_was_left_does_not_open() {
    let mut core = watching();
    let play = pressed_play(&mut core, 6);
    followed_to_p2(&mut core, 7);
    let out = step(&mut core, 10, http_done(&play, 200, Some(one_host())));
    assert_eq!(player_ops(&out), [Value::Null; 0], "opened for p2");
    is_over(&mut core, 11);

    // The same for the rest of its hosts.
    let mut core = watching();
    let play = pressed_play(&mut core, 6);
    let none_yet = json!({"play_id": "x1", "attempts": [], "start_at_ms": 0, "dropped": 0,
        "more": true});
    let none_yet = http_done(&play, 200, Some(pb::<PlayAnswer>(none_yet)));
    let out = step(&mut core, 7, none_yet);
    let more = effect_id(&out, "/v1/play/x1/more");
    followed_to_p2(&mut core, 8);
    let late = json!({"attempts": [attempt("one", FIRST, "g1")], "more": false});
    let late = http_done(&more, 200, Some(pb::<MoreAttempts>(late)));
    let out = step(&mut core, 11, late);
    assert_eq!(player_ops(&out), [Value::Null; 0], "opened for p2");
    is_over(&mut core, 12);
}

#[test]
fn a_film_started_while_a_switch_is_on_its_way_ends_with_it() {
    let begun = || {
        let mut core = watching();
        let enter = action("p2", json!({"action": "enter_profile", "profile": "p2"}));
        let out = step(&mut core, 6, enter);
        let enter = effect_id(&out, "/v1/profiles/p2/enter");
        let play = pressed_play(&mut core, 7);
        (core, enter, play)
    };
    let (mut core, enter, play) = begun();
    film_runs(&mut core, 8, &play);
    let out = step(&mut core, 9, let_in(&enter, "p2"));
    ends_in_p1(&out);
    is_over(&mut core, 10);

    let (mut core, enter, play) = begun();
    step(&mut core, 8, let_in(&enter, "p2"));
    let out = step(&mut core, 9, http_done(&play, 200, Some(one_host())));
    assert_eq!(player_ops(&out), [Value::Null; 0], "opened for p2");
    is_over(&mut core, 10);
}
