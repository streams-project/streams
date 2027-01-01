//! Objective round-trip, refusal, forward-compatibility, and fuzz/stress tests for the
//! `contract-proto/convert` layer.

#![cfg(feature = "convert")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use contract::account::{
    Account, AccountExport, AccountUpdate, AvatarSets, CodeSend, CodeSent, CodeSignIn, Confirm,
    Confirmed, Consent, DeviceCardAnswer, DeviceCardRequest, DeviceCode, DeviceCodeRequest,
    DeviceDecision, DeviceList, DeviceTokenAnswer, DeviceTokenRequest, Done, EmailChange,
    PasswordChange, PasswordSignIn, PhoneChange, PinSet, Profile, ProfileCreate, ProfileEnter,
    ProfileEntered, ProfileLimits, ProfileList, ProfileSettings, ProfileTransfer, ProfileUpdate,
    RecoveryFinish, RecoveryStart, RefreshRequest, SignOut, SignUp, SignedIn,
};
use contract::client::{CapabilityCard, DeviceClass};
use contract::command::{Change, Changes, Command, CommandAnswer, CommandBatch, CommandOp};
use contract::core_msg::{
    Action, CoreConfig, CoreIn, CoreOut, Effect, EffectBody, Event, EventBody, HostedStep,
    LayerConfig, View,
};
use contract::driver::{DriverCommand, DriverEvent};
use contract::error::{ErrorBody, ErrorCode, Notice};
use contract::finder::{
    CacheScope, FindAnswer, FindOutcome, FindRequest, FinderHealth, FoundSource,
};
use contract::hello::{Features, Hello, Language, LanguageList, Ready, Strings, TextDirection};
use contract::help::{HelpArticle, HelpHome, HelpPolicy, HelpResults};
use contract::notification::{NoticeItem, NotificationCount, NotificationRead, Notifications};
use contract::play::{
    Attempt, AttemptKind, DownloadAsk, DownloadGrant, DownloadGrantRequest, DownloadOffer, Marks,
    MarksRequest, MoreAttempts, PlayAnswer, PlayEvents, PlayRequest, Report, SubtitleBody,
    SubtitleList,
};
use contract::screen::{
    Badge, BadgeKind, CalendarDay, Cursor, GateLine, GateLineKind, GateTitle, Image, ImageRole,
    More, Nav, ProfileGate, PublicTitles, RefreshTrigger, Resume, Screen, ScreenName, Season,
    Section, SectionKind, Suggestions, Tile, TitleDetail,
};
use contract::version::{VersionRange, WIRE_VERSION};
use contract::{EpisodeRef, TitleKey, TitleKind};
use contract_proto::contract as p;
use contract_proto::convert::{ConvertError, ProtoWire};
use contract_proto::prost::Message as _;
use contract_proto::rules::Rule;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn fixtures_dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../contract/fixtures")
        .join(WIRE_VERSION)
        .join(kind)
}

fn fixture_files(kind: &str) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = fs::read_dir(fixtures_dir(kind))
        .expect("fixtures dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    list.sort();
    list
}

fn type_of(path: &Path) -> String {
    path.file_name()
        .expect("file name")
        .to_string_lossy()
        .split('.')
        .next()
        .expect("type name")
        .to_owned()
}

fn roundtrip_type<T>(value: &Value) -> Result<(Vec<u8>, Value), String>
where
    T: DeserializeOwned + Serialize + ProtoWire + PartialEq + std::fmt::Debug,
{
    let domain: T = serde_json::from_value(value.clone()).map_err(|e| format!("json in: {e}"))?;
    let bytes = domain
        .encode_proto()
        .map_err(|e| format!("proto encode: {e}"))?;
    let decoded = T::decode_proto(&bytes).map_err(|e| format!("proto decode: {e}"))?;
    assert_eq!(decoded, domain, "domain mismatch after protobuf round-trip");
    let json = serde_json::to_value(&decoded).map_err(|e| format!("json out: {e}"))?;
    Ok((bytes, json))
}

fn roundtrip_by_name(type_name: &str, value: &Value) -> Option<Result<Value, String>> {
    encode_by_name(type_name, value).map(|done| done.map(|(_, json)| json))
}

/// The protobuf bytes of a fixture and the JSON they decode back to, by the fixture's type name.
fn encode_by_name(type_name: &str, value: &Value) -> Option<Result<(Vec<u8>, Value), String>> {
    macro_rules! dispatch {
        ($($name:ident),+ $(,)?) => {
            match type_name {
                $(stringify!($name) => Some(roundtrip_type::<$name>(value)),)+
                // Standalone enum-only fixtures have no standalone protobuf message wrapper.
                "ErrorCode" | "KeySystem" | "NoticeKind" | "Rating" | "TitleKind" => None,
                other => panic!("unmapped fixture type `{other}`"),
            }
        };
    }
    dispatch!(
        Account,
        AccountExport,
        AccountUpdate,
        Action,
        Attempt,
        AvatarSets,
        CalendarDay,
        CapabilityCard,
        Change,
        Changes,
        CodeSend,
        CodeSent,
        CodeSignIn,
        Command,
        CommandAnswer,
        CommandBatch,
        Confirm,
        Confirmed,
        Consent,
        CoreConfig,
        CoreIn,
        CoreOut,
        DeviceCardAnswer,
        DeviceCardRequest,
        DeviceCode,
        DeviceCodeRequest,
        DeviceDecision,
        DownloadAsk,
        DownloadGrant,
        DownloadGrantRequest,
        DownloadOffer,
        DeviceList,
        DeviceTokenAnswer,
        DeviceTokenRequest,
        Done,
        DriverCommand,
        DriverEvent,
        Effect,
        EmailChange,
        EpisodeRef,
        ErrorBody,
        Event,
        FindAnswer,
        FindRequest,
        FinderHealth,
        GateLine,
        GateTitle,
        Hello,
        HelpArticle,
        HelpHome,
        HelpPolicy,
        HelpResults,
        HostedStep,
        LanguageList,
        LayerConfig,
        Marks,
        MarksRequest,
        More,
        MoreAttempts,
        Nav,
        Notice,
        NoticeItem,
        NotificationCount,
        NotificationRead,
        Notifications,
        PasswordChange,
        PasswordSignIn,
        PhoneChange,
        PinSet,
        PlayAnswer,
        PlayEvents,
        PlayRequest,
        Profile,
        ProfileCreate,
        ProfileEnter,
        ProfileEntered,
        ProfileGate,
        ProfileLimits,
        ProfileList,
        ProfileSettings,
        ProfileTransfer,
        ProfileUpdate,
        PublicTitles,
        Ready,
        RecoveryFinish,
        RecoveryStart,
        RefreshRequest,
        Report,
        Resume,
        Screen,
        Season,
        Section,
        SignOut,
        SignUp,
        SignedIn,
        Strings,
        SubtitleBody,
        SubtitleList,
        Suggestions,
        Tile,
        TitleDetail,
        TitleKey,
        VersionRange,
        View,
    )
}

#[test]
fn every_valid_fixture_round_trips_through_protobuf_identically() {
    let files = fixture_files("valid");
    assert!(
        files.len() >= 220,
        "expected full valid corpus, got {}",
        files.len()
    );
    let mut tested = 0usize;
    for path in files {
        let raw = fs::read_to_string(&path).expect("read fixture");
        let json: Value = serde_json::from_str(&raw).expect("valid json");
        let tname = type_of(&path);
        if let Some(res) = roundtrip_by_name(&tname, &json) {
            let back = res.unwrap_or_else(|err| panic!("{path:?}: {err}"));
            assert_eq!(
                back, json,
                "{path:?}: json drifted after protobuf round-trip"
            );
            tested += 1;
        }
    }
    assert!(
        tested >= 210,
        "expected >= 210 message fixtures round-tripped, got {tested}"
    );
}

#[test]
fn extra_field_tolerated_fixtures_round_trip_cleanly() {
    for path in fixture_files("tolerated") {
        let name = path.file_name().unwrap().to_string_lossy();
        if !name.contains(".extra_fields.") {
            continue;
        }
        let raw = fs::read_to_string(&path).expect("read fixture");
        let json: Value = serde_json::from_str(&raw).expect("valid json");
        let tname = type_of(&path);
        if let Some(res) = roundtrip_by_name(&tname, &json) {
            res.unwrap_or_else(|err| panic!("{path:?}: {err}"));
        }
    }
}

#[test]
fn adversarial_wire_constraints_and_bounds_are_refused() {
    // 1. Closed TitleKind and TitleKey.id bounds (including 10-digit uint64 varint).
    for (kind, id, expected_rule) in [
        (0, 550_u64, Rule::Closed),
        (99, 550_u64, Rule::Closed),
        (1, 0_u64, Rule::Min),
        (1, 2_147_483_648_u64, Rule::Max),
        (2, 9_999_999_999_u64, Rule::Max),
    ] {
        let bytes = p::TitleKey { kind, id }.encode_to_vec();
        match TitleKey::decode_proto(&bytes) {
            Err(ConvertError::Refused(r)) => assert_eq!(r.rule(), expected_rule),
            other => {
                panic!("expected Refused({expected_rule:?}) for ({kind}, {id}), got {other:?}")
            }
        }
    }

    // 2. CalendarDay invalid packed dates (including u32-wraparound values).
    for bad in [
        20_261_132_u64,
        20_261_301,
        20_260_001,
        20_260_100,
        100_001_231,
        4_294_967_296 + 20_261_105,
    ] {
        let bytes = p::CalendarDay { ymd: Some(bad) }.encode_to_vec();
        assert!(
            matches!(CalendarDay::decode_proto(&bytes), Err(ConvertError::Refused(r)) if r.rule() == Rule::CalendarDay),
            "expected CalendarDay refusal for {bad}"
        );
    }

    // 3. Required wrapper messages (Attempt.headers, FoundSource.headers, Strings.texts).
    let attempt_no_headers = p::Attempt {
        id: Some("a1".into()),
        url: Some("https://cdn.example/a.m3u8".into()),
        kind: Some(p::AttemptKind::Hls as i32),
        group: Some("g1".into()),
        headers: None,
        verified: Some(true),
        ..Default::default()
    };
    assert!(matches!(
        Attempt::decode_proto(&attempt_no_headers.encode_to_vec()),
        Err(ConvertError::Refused(r)) if r.rule() == Rule::Required
    ));

    let strings_no_texts = p::Strings {
        lang: Some("en".into()),
        dir: None,
        texts: None,
    };
    assert!(matches!(
        Strings::decode_proto(&strings_no_texts.encode_to_vec()),
        Err(ConvertError::Refused(r)) if r.rule() == Rule::Required
    ));

    // 4. Truncated / garbage bytes never panic and return ConvertError::Decode.
    assert_eq!(
        PlayRequest::decode_proto(&[0xff, 0xff, 0xff]),
        Err(ConvertError::Decode)
    );
    assert_eq!(
        CommandBatch::decode_proto(&[0x0a, 0x7f, 0x01]),
        Err(ConvertError::Decode)
    );
}

#[test]
fn non_zero_reader_defaults_are_applied_when_wire_fields_are_absent() {
    let features =
        Features::decode_proto(&p::Features::default().encode_to_vec()).expect("features");
    assert!(
        features.accounts_required,
        "absent accounts_required MUST default to true"
    );
    assert!(!features.games);

    let strings = Strings::decode_proto(
        &p::Strings {
            lang: Some("en".into()),
            dir: None,
            texts: Some(p::TextMap::default()),
        }
        .encode_to_vec(),
    )
    .expect("strings");
    assert_eq!(strings.dir, TextDirection::Ltr);

    let lang = Language::decode_proto(
        &p::Language {
            code: Some("en".into()),
            name: Some("English".into()),
            dir: None,
        }
        .encode_to_vec(),
    )
    .expect("language");
    assert_eq!(lang.dir, TextDirection::Ltr);
}

#[test]
fn open_enums_and_oneofs_preserve_forward_compatibility_and_refuse_unspecified_zero() {
    // Unknown open enum number -> Unknown variant (not refused).
    let err_wire = p::ErrorBody {
        code: Some(999),
        label: Some("error.future".into()),
        build: Some("b1".into()),
        retry_after_s: None,
        notice: None,
    };
    let err = ErrorBody::decode_proto(&err_wire.encode_to_vec()).expect("open enum");
    assert_eq!(err.code, ErrorCode::Unknown);
    // Re-encoding Unknown refuses rather than silently writing 0.
    assert!(matches!(
        err.encode_proto(),
        Err(ConvertError::UnknownEnum(_))
    ));

    // Zero (UNSPECIFIED) in required open enum -> refused.
    let zero_wire = p::ErrorBody {
        code: Some(0),
        label: Some("error.bad".into()),
        build: Some("b1".into()),
        retry_after_s: None,
        notice: None,
    };
    assert!(ErrorBody::decode_proto(&zero_wire.encode_to_vec()).is_err());

    // Unknown oneof arm (None) -> Domain::Unknown.
    let cmd = Command::decode_proto(&p::Command { command: None }.encode_to_vec()).expect("cmd");
    assert_eq!(cmd, Command::Unknown);
    let ev = Event::decode_proto(
        &p::Event {
            id: Some("e1".into()),
            body: None,
        }
        .encode_to_vec(),
    )
    .expect("ev");
    assert_eq!(ev.body, EventBody::Unknown);
    let eff = Effect::decode_proto(
        &p::Effect {
            id: Some("x1".into()),
            body: None,
        }
        .encode_to_vec(),
    )
    .expect("eff");
    assert_eq!(eff.body, EffectBody::Unknown);
    let gate = GateLine::decode_proto(
        &p::GateLine {
            kind: Some(999),
            ..Default::default()
        }
        .encode_to_vec(),
    )
    .expect("gate");
    assert_eq!(gate.kind, GateLineKind::Unknown);
}

#[test]
fn found_source_cache_metadata_round_trips_all_scopes() {
    for (ttl_s, cache_scope) in [
        (None, None),
        (Some(86_400), Some(CacheScope::Shared)),
        (Some(3_600), Some(CacheScope::Private)),
    ] {
        let answer = FindAnswer {
            outcome: FindOutcome::Found,
            sources: vec![FoundSource {
                url: String::from("https://cdn.example/stream.m3u8"),
                kind: AttemptKind::Hls,
                group: String::from("cdn-a"),
                headers: BTreeMap::from([(
                    String::from("Referer"),
                    String::from("https://cdn.example"),
                )]),
                verified: true,
                container: Some(String::from("ts")),
                height: Some(1080),
                audio: vec![String::from("en")],
                key_system: None,
                ttl_s,
                cache_scope,
            }],
            job: None,
        };
        let bytes = answer.encode_proto().expect("encode");
        let decoded = FindAnswer::decode_proto(&bytes).expect("decode");
        assert_eq!(decoded, answer);
    }
}

#[test]
fn stress_2000_adversarial_buffers_never_panic() {
    let mut state: u64 = 0x517c_c1b7_2722_0a95;
    let mut next_u64 = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for i in 0..2_000_usize {
        let len = (next_u64() as usize) % 96;
        let mut buf = Vec::with_capacity(len);
        for _ in 0..len {
            buf.push((next_u64() & 0xff) as u8);
        }
        match i % 8 {
            0 => {
                let _ = PlayRequest::decode_proto(&buf);
            }
            1 => {
                let _ = CommandBatch::decode_proto(&buf);
            }
            2 => {
                let _ = Screen::decode_proto(&buf);
            }
            3 => {
                let _ = Hello::decode_proto(&buf);
            }
            4 => {
                let _ = CoreIn::decode_proto(&buf);
            }
            5 => {
                let _ = CoreOut::decode_proto(&buf);
            }
            6 => {
                let _ = FindAnswer::decode_proto(&buf);
            }
            _ => {
                let _ = ErrorBody::decode_proto(&buf);
            }
        }
    }
}

#[test]
fn stress_large_screen_and_command_batch_round_trip_smaller_than_json() {
    let tiles: Vec<Tile> = (1..=500_u32)
        .map(|id| Tile {
            title: TitleKey::new(
                if id % 2 == 0 {
                    TitleKind::Tv
                } else {
                    TitleKind::Movie
                },
                id,
            )
            .unwrap(),
            name: format!("Title Number {id}"),
            images: vec![Image {
                role: ImageRole::Poster,
                url: format!("https://images.example/w342/{id}.jpg"),
                width: Some(342),
            }],
            badges: vec![Badge {
                kind: BadgeKind::Ranked,
                rank: Some(id),
            }],
            tags: vec![String::from("Drama"), String::from("Thriller")],
            episode: (id % 2 == 0).then_some(EpisodeRef {
                season: 1,
                episode: id,
            }),
            percent: Some(id % 100),
            card: None,
        })
        .collect();
    let screen = Screen {
        name: ScreenName::Home,
        sections: vec![Section {
            id: String::from("popular"),
            kind: SectionKind::Row,
            title: Some(String::from("Popular")),
            tiles,
            cursor: Some(Cursor(String::from("cur-500"))),
            notice: None,
        }],
        ttl_s: 300,
        refresh_on: vec![RefreshTrigger::Focus, RefreshTrigger::ListChange],
        cursor: None,
    };
    let json_bytes = serde_json::to_vec(&screen).expect("json");
    let proto_bytes = screen.encode_proto().expect("proto");
    let back = Screen::decode_proto(&proto_bytes).expect("decode");
    assert_eq!(back, screen);
    assert!(
        proto_bytes.len() < json_bytes.len(),
        "expected protobuf ({}) < json ({}) for 500-tile screen",
        proto_bytes.len(),
        json_bytes.len()
    );

    let ops: Vec<CommandOp> = (1..=200_u32)
        .map(|id| CommandOp {
            op_id: format!("op-{id}"),
            age_ms: Some(u64::from(id) * 100),
            command: Command::Position {
                title: TitleKey::new(TitleKind::Movie, id).unwrap(),
                episode: None,
                position_s: id * 10,
                duration_s: 7200,
                watch_session_id: None,
                intent: None,
                base_version: None,
            },
        })
        .collect();
    let batch = CommandBatch { ops };
    let json_batch = serde_json::to_vec(&batch).expect("json");
    let proto_batch = batch.encode_proto().expect("proto");
    let back_batch = CommandBatch::decode_proto(&proto_batch).expect("decode");
    assert_eq!(back_batch, batch);
    assert!(
        proto_batch.len() < json_batch.len(),
        "expected protobuf ({}) < json ({}) for 200-op batch",
        proto_batch.len(),
        json_batch.len()
    );

    // Silence unused imports that exist for fixture dispatch.
    let _ = (
        DeviceClass::Web,
        Notice {
            label: String::new(),
            text: String::new(),
            action_label: None,
            action_address: None,
        },
        Action::Stop,
        DriverCommand::Play,
        DriverEvent::Ended,
        PlayAnswer::decode_proto(&[]),
        CapabilityCard::decode_proto(&[]),
    );
}

/// What a core keeps reads back as it was written, and the JSON form is the one JSON handles
/// always wrote (decision 82, D1b).
#[test]
fn kept_values_round_trip_and_keep_their_json() {
    use contract::kept::{KeptCommand, KeptDownloads, KeptIndex, KeptSession};
    let session: KeptSession = serde_json::from_str(
        r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example","profile":"p1","kids":true,"seen_ms":5}"#,
    )
    .unwrap();
    assert_eq!(
        KeptSession::decode_proto(&session.encode_proto().unwrap()).unwrap(),
        session
    );
    let bare: KeptSession =
        serde_json::from_str(r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example"}"#)
            .unwrap();
    assert_eq!(
        serde_json::to_string(&bare).unwrap(),
        r#"{"refresh_token":"rt","user_id":"u1","email":"a@b.example"}"#
    );
    assert_eq!(
        KeptSession::decode_proto(&bare.encode_proto().unwrap()).unwrap(),
        bare
    );

    let index: KeptIndex = serde_json::from_str(
        r#"{"entries":{"|/v1/nav":{"store_key":"c/1","ttl_ms":60000,"stored_mono":9,"boot":"b","etag":"\"e\"","bytes":12,"seq":1}},"cursors":{"u1/p1":"c9"},"next":2}"#,
    )
    .unwrap();
    assert_eq!(
        KeptIndex::decode_proto(&index.encode_proto().unwrap()).unwrap(),
        index
    );

    let command: KeptCommand = serde_json::from_str(
        r#"{"seq":3,"scope":"u1/p1","op":{"op_id":"run-1","command":"list","title":"movie:550","in_list":true},"mono_ms":7,"boot":"b"}"#,
    )
    .unwrap();
    assert_eq!(
        KeptCommand::decode_proto(&command.encode_proto().unwrap()).unwrap(),
        command
    );

    let downloads: KeptDownloads = serde_json::from_str(
        r#"{"items":[{"scope":"u1/p1","item":{"key":"k","title":"movie:550","card":{"name":"A film"},"state":"paused","bytes":4,"total_bytes":9,"expires_at_ms":7},"sha256":"ab"}],"any_network":true}"#,
    )
    .unwrap();
    assert_eq!(
        KeptDownloads::decode_proto(&downloads.encode_proto().unwrap()).unwrap(),
        downloads
    );
    // A kept value missing what it must hold is refused, not read as empty.
    assert!(KeptSession::decode_proto(&[]).is_err());
}

/// Where the protobuf form of every valid fixture is kept, for the clients that must decode it
/// without Rust (the Roku client's `decode.ts` is held to these bytes). A dated folder of its own:
/// the JSON fixtures stay where they are and are never deleted. Not under `contract/fixtures`,
/// whose folders `contract-gen` reads by name.
fn proto_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/2026-12-05")
}

/// `WRITE_WIRE_FIXTURES=1 cargo test -p contract-proto --features convert --test convert_roundtrip`
/// rewrites the folder; without it the test fails when a file differs, is missing or is extra.
#[test]
fn the_protobuf_fixtures_are_what_the_encoder_writes() {
    let write = std::env::var_os("WRITE_WIRE_FIXTURES").is_some();
    let dir = proto_dir();
    let mut expected: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for path in fixture_files("valid") {
        let json: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
        if let Some(done) = encode_by_name(&type_of(&path), &json) {
            let (bytes, _) = done.unwrap_or_else(|err| panic!("{path:?}: {err}"));
            let name = path
                .file_stem()
                .expect("stem")
                .to_string_lossy()
                .into_owned();
            expected.insert(format!("{name}.pb"), bytes);
        }
    }
    if write {
        fs::create_dir_all(&dir).expect("create folder");
        for (name, bytes) in &expected {
            fs::write(dir.join(name), bytes).expect("write");
        }
        return;
    }
    let mut found: Vec<String> = fs::read_dir(&dir)
        .unwrap_or_else(|_| panic!("{dir:?} is missing; run with WRITE_WIRE_FIXTURES=1"))
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    found.sort();
    let wanted: Vec<String> = expected.keys().cloned().collect();
    assert_eq!(
        found, wanted,
        "the set of protobuf fixtures drifted; rerun with WRITE_WIRE_FIXTURES=1"
    );
    for (name, bytes) in &expected {
        assert_eq!(
            &fs::read(dir.join(name)).expect("read"),
            bytes,
            "{name} drifted; rerun with WRITE_WIRE_FIXTURES=1"
        );
    }
}
