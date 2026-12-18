//! Integration tests for `game-host` covering ABI version 1, fuel/memory limits, and deterministic replay.

use std::collections::HashSet;

use game_host::{
    AUDIO_SAMPLE_RATE_HZ, AUDIO_SAMPLES_PER_CHANNEL_TICK, AudioChannels, AudioFrameSpec,
    AudioRingBuffer, BUTTON_A, BUTTON_B, BUTTON_DOWN, BUTTON_L1, BUTTON_LEFT, BUTTON_OK, BUTTON_R1,
    BUTTON_RIGHT, BUTTON_START, BUTTON_UP, CONTROLLER_FRAME_BYTES, ControllerFrame,
    ControllerInput, ControllerRoom, ControllerTimeline, FUEL_PER_FRAME, Game, GameError,
    MAX_SAVE_BYTES, ReplayTape, RoomCode, SCREEN_BYTES, SaveStateSnapshot, daily_seed, replay,
    screen_digest,
};

const PADDLE_WASM: &[u8] = include_bytes!("paddle.wasm");
const PLASMA_WASM: &[u8] = include_bytes!("plasma.wasm");
const FLOCK_WASM: &[u8] = include_bytes!("flock.wasm");
const LOOP_WAT: &[u8] = include_bytes!("loop.wat");

fn run_600_frames(seed: u64) -> [u8; 32] {
    let mut game = Game::load(PADDLE_WASM, seed).expect("load paddle.wasm");
    for i in 0..600u64 {
        let buttons = if (i / 30) % 2 == 0 {
            BUTTON_UP
        } else {
            BUTTON_DOWN
        };
        let screen = game.frame((i + 1) * 16, buttons).expect("frame");
        assert_eq!(screen.len(), SCREEN_BYTES);
    }
    let final_screen = game.frame(601 * 16, 0).expect("final frame");
    screen_digest(final_screen)
}

#[test]
fn loads_and_runs_600_frames() {
    let mut game = Game::load(PADDLE_WASM, 42).expect("load paddle.wasm");
    for i in 0..600u64 {
        let screen = game.frame((i + 1) * 16, BUTTON_UP).expect("frame");
        assert_eq!(screen.len(), SCREEN_BYTES);
    }
}

#[test]
fn same_seed_and_buttons_give_identical_screens_at_frame_600() {
    let first = run_600_frames(0xCAFE_BABE);
    let second = run_600_frames(0xCAFE_BABE);
    assert_eq!(first, second);
}

#[test]
fn file_with_import_is_refused() {
    let wat = br#"
(module
  (import "env" "clock" (func $clock (result i64)))
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32)
    i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32)
    i32.const 0)
)
"#;
    let err = Game::load(wat, 1).err().expect("must refuse import");
    assert!(matches!(err, GameError::ImportsForbidden));
}

#[test]
fn file_with_wrong_game_abi_is_refused() {
    let wat = br#"
(module
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32)
    i32.const 2)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32)
    i32.const 0)
)
"#;
    let err = Game::load(wat, 1).err().expect("must refuse wrong ABI");
    assert!(matches!(err, GameError::UnsupportedAbi(2)));
}

#[test]
fn game_that_loops_forever_returns_error_rather_than_hanging() {
    let mut game = Game::load(LOOP_WAT, 1).expect("load loop.wat");
    let err = game
        .frame(16, 0)
        .expect_err("infinite loop must run out of fuel");
    assert!(matches!(err, GameError::ExecutionFailed));
}

#[test]
fn memory_over_the_limit_is_refused() {
    let wat = br#"
(module
  (memory (export "memory") 257)
  (func (export "game_abi") (result i32)
    i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32)
    i32.const 0)
)
"#;
    let err = Game::load(wat, 1)
        .err()
        .expect("must refuse oversized memory");
    assert!(matches!(err, GameError::MemoryLimitExceeded));
}

#[test]
fn plasma_computes_full_screen_within_fuel_budget() {
    let mut game = Game::load(PLASMA_WASM, 7).expect("load plasma.wasm");
    let screen = game.frame(16, BUTTON_UP).expect("plasma frame");
    assert_eq!(screen.len(), SCREEN_BYTES);
    assert!(game.last_frame_fuel() > 4_000_000);
}

#[test]
fn flock_loads_runs_600_plus_frames_within_fuel_budget_and_draws_rich_scene() {
    let mut game = Game::load(FLOCK_WASM, daily_seed(20_261_116)).expect("load flock.wasm");
    let mut max_fuel = 0u64;
    let mut first_digest = [0u8; 32];
    let mut final_colors = HashSet::new();

    for i in 0..650u64 {
        let buttons = match (i / 25) % 5 {
            0 => BUTTON_RIGHT,
            1 => BUTTON_DOWN | BUTTON_OK,
            2 => BUTTON_UP,
            3 => BUTTON_LEFT,
            _ => BUTTON_OK,
        };
        let screen = game.frame((i + 1) * 16, buttons).expect("flock frame");
        assert_eq!(screen.len(), SCREEN_BYTES);
        if i == 0 {
            first_digest = screen_digest(screen);
        }
        if i == 649 {
            for px in screen.as_chunks::<4>().0 {
                assert_eq!(px[3], 0xFF, "alpha channel must be opaque");
                final_colors.insert(*px);
            }
            assert_ne!(screen_digest(screen), first_digest);
        }

        let fuel = game.last_frame_fuel();
        assert!(fuel > 0 && fuel <= FUEL_PER_FRAME);
        max_fuel = max_fuel.max(fuel);
    }

    assert!(max_fuel <= FUEL_PER_FRAME);
    assert!(
        final_colors.len() >= 8,
        "expected distinct HUD, pen, sheep, dog, and field colors, got {}",
        final_colors.len()
    );
}

#[test]
fn flock_reacts_to_movement_and_bark_inputs() {
    let seed = daily_seed(7);

    let idle_30 = vec![0u32; 30];
    let mut move_right_30 = vec![0u32; 30];
    for b in &mut move_right_30[..20] {
        *b = BUTTON_RIGHT | BUTTON_DOWN;
    }

    let idle_digest = replay(FLOCK_WASM, seed, &idle_30).expect("idle replay");
    let move_digest = replay(FLOCK_WASM, seed, &move_right_30).expect("move replay");
    assert_ne!(idle_digest, move_digest);

    let bark_only = [BUTTON_OK, 0, 0, 0, 0];
    let no_bark = [0, 0, 0, 0, 0];
    let bark_digest = replay(FLOCK_WASM, seed, &bark_only).expect("bark replay");
    let calm_digest = replay(FLOCK_WASM, seed, &no_bark).expect("calm replay");
    assert_ne!(bark_digest, calm_digest);
}

#[test]
fn flock_replay_is_bit_identical_and_sensitive_to_input_and_daily_seed() {
    let mut inputs = Vec::with_capacity(610);
    for i in 0..610usize {
        let dir = match (i / 40) % 4 {
            0 => BUTTON_RIGHT,
            1 => BUTTON_DOWN,
            2 => BUTTON_LEFT,
            _ => BUTTON_UP,
        };
        let bark = if i % 35 == 5 { BUTTON_OK } else { 0 };
        inputs.push(dir | bark);
    }

    let day_a = daily_seed(100);
    let day_b = daily_seed(101);

    let tape_a = ReplayTape::from_inputs(day_a, &inputs);
    let first = tape_a.run(FLOCK_WASM).expect("first replay");
    let second = tape_a.run(FLOCK_WASM).expect("second replay");

    assert_eq!(first.framebuffer.len(), SCREEN_BYTES);
    assert_eq!(first.digest, second.digest);
    assert_eq!(first.framebuffer, second.framebuffer);
    assert!(first.max_frame_fuel <= FUEL_PER_FRAME);

    let short_inputs = &inputs[..180];
    let baseline = ReplayTape::from_inputs(day_a, short_inputs)
        .run(FLOCK_WASM)
        .expect("baseline replay");
    assert_eq!(
        replay(FLOCK_WASM, day_a, short_inputs).expect("replay helper"),
        baseline.digest
    );

    let mut mutated_inputs = short_inputs.to_vec();
    mutated_inputs[120] ^= BUTTON_RIGHT;
    let mutated = ReplayTape::from_inputs(day_a, &mutated_inputs)
        .run(FLOCK_WASM)
        .expect("mutated replay");
    assert_ne!(mutated.digest, baseline.digest);
    assert_ne!(mutated.framebuffer, baseline.framebuffer);

    let next_day = ReplayTape::from_inputs(day_b, short_inputs)
        .run(FLOCK_WASM)
        .expect("next day replay");
    assert_ne!(next_day.digest, baseline.digest);
    assert_ne!(next_day.framebuffer, baseline.framebuffer);
}

#[test]
fn daily_seed_diverges_and_replay_enforces_zero_imports() {
    let seeds: HashSet<u64> = (0..1_000u32).map(daily_seed).collect();
    assert_eq!(seeds.len(), 1_000);

    let wat_with_import = br#"
(module
  (import "env" "clock" (func $clock (result i64)))
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32)
    i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32)
    i32.const 0)
)
"#;
    let err = replay(wat_with_import, daily_seed(1), &[0])
        .expect_err("replay must refuse module with imports");
    assert!(matches!(err, GameError::ImportsForbidden));
}

fn stateful_wasm_module() -> Vec<u8> {
    fn sec(id: u8, payload: &[u8], out: &mut Vec<u8>) {
        out.push(id);
        out.push(u8::try_from(payload.len()).unwrap());
        out.extend_from_slice(payload);
    }

    let mut wasm = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
    // Type section: 0=() -> i32, 1=(i64) -> (), 2=(i64, i32) -> ()
    sec(
        1,
        &[
            3, 0x60, 0, 1, 0x7F, 0x60, 1, 0x7E, 0, 0x60, 2, 0x7E, 0x7F, 0,
        ],
        &mut wasm,
    );
    // Function section: 4 funcs [0, 1, 2, 0]
    sec(3, &[4, 0, 1, 2, 0], &mut wasm);
    // Memory section: 1 memory, min=4 pages (256 KiB)
    sec(5, &[1, 0x00, 4], &mut wasm);
    // Export section
    let mut exports = vec![5];
    for (name, kind, idx) in [
        ("memory", 0x02u8, 0u8),
        ("game_abi", 0x00, 0),
        ("game_init", 0x00, 1),
        ("game_frame", 0x00, 2),
        ("game_screen", 0x00, 3),
    ] {
        exports.push(u8::try_from(name.len()).unwrap());
        exports.extend_from_slice(name.as_bytes());
        exports.push(kind);
        exports.push(idx);
    }
    sec(7, &exports, &mut wasm);

    // Code section:
    let f0: &[u8] = &[0, 0x41, 1, 0x0B];
    let f1: &[u8] = &[0, 0x41, 0x80, 0x88, 0x0E, 0x20, 0, 0xA7, 0x36, 2, 0, 0x0B];
    let f2: &[u8] = &[
        0, 0x41, 0x80, 0x88, 0x0E, 0x41, 0x80, 0x88, 0x0E, 0x28, 2, 0, 0x20, 1, 0x6A, 0x41, 1,
        0x6A, 0x36, 2, 0, 0x41, 0, 0x41, 0x80, 0x88, 0x0E, 0x28, 2, 0, 0x36, 2, 0, 0x0B,
    ];
    let f3: &[u8] = &[0, 0x41, 0, 0x0B];
    let mut code = vec![4];
    for f in [f0, f1, f2, f3] {
        code.push(u8::try_from(f.len()).unwrap());
        code.extend_from_slice(f);
    }
    sec(10, &code, &mut wasm);
    wasm
}

#[test]
fn save_state_round_trip_restores_exact_wasm_game_continuation() {
    let wasm = stateful_wasm_module();
    let seed = daily_seed(20_261_214);
    let mut continuous = Game::load(&wasm, seed).expect("load stateful wasm");
    let mut split = Game::load(&wasm, seed).expect("load stateful wasm");

    for i in 0..120u64 {
        let buttons = if i % 15 < 7 { BUTTON_RIGHT } else { BUTTON_OK };
        continuous.frame((i + 1) * 16, buttons).expect("cont");
        split.frame((i + 1) * 16, buttons).expect("split");
    }

    let snapshot = split
        .export_save_state("profile-alpha", "stateful-wasm")
        .expect("export save state");
    assert!(snapshot.bytes.len() <= MAX_SAVE_BYTES);
    assert_eq!(snapshot.profile_id, "profile-alpha");
    assert_eq!(snapshot.game_id, "stateful-wasm");

    let mut restored = Game::load(&wasm, 0).expect("fresh instance");
    restored
        .import_save_state(&snapshot, "profile-alpha", "stateful-wasm")
        .expect("import save state");

    for i in 120..180u64 {
        let buttons = if i % 20 < 10 {
            BUTTON_DOWN | BUTTON_LEFT
        } else {
            BUTTON_UP
        };
        let d_cont = screen_digest(continuous.frame((i + 1) * 16, buttons).expect("cont"));
        let d_rest = screen_digest(restored.frame((i + 1) * 16, buttons).expect("restored"));
        assert_eq!(
            d_cont, d_rest,
            "frame {i} diverged after save-state restore"
        );
    }

    // Large-memory Rust Wasm sample (`flock.wasm` > 256 KiB active memory) fails closed.
    let mut flock = Game::load(FLOCK_WASM, seed).expect("load flock");
    flock.frame(16, BUTTON_RIGHT).expect("flock frame");
    assert!(matches!(
        flock.export_save_state("profile-alpha", "flock"),
        Err(GameError::SaveStateTooLarge { .. })
    ));
}

#[test]
fn save_state_enforces_256kib_cap_sha256_integrity_and_isolation() {
    // Reject > 256 KiB payload.
    let oversized = vec![0xAAu8; MAX_SAVE_BYTES + 1];
    let err = SaveStateSnapshot::new("p1", "paddle", oversized)
        .expect_err("must reject > 256 KiB snapshot");
    assert!(matches!(err, GameError::SaveStateTooLarge { .. }));

    // Valid snapshot checks SHA-256, schema version, and profile/game isolation.
    let mut snap = SaveStateSnapshot::new("p1", "paddle", vec![1, 2, 3, 4]).expect("valid save");
    snap.verify("p1", "paddle").expect("verify passes");

    assert!(matches!(
        snap.verify("p2", "paddle"),
        Err(GameError::SaveStateIsolationMismatch)
    ));
    assert!(matches!(
        snap.verify("p1", "plasma"),
        Err(GameError::SaveStateIsolationMismatch)
    ));

    snap.bytes[0] ^= 0xFF;
    assert!(matches!(
        snap.verify("p1", "paddle"),
        Err(GameError::CorruptedSaveState)
    ));
    snap.bytes[0] ^= 0xFF;

    snap.schema_version = 99;
    assert!(matches!(
        snap.verify("p1", "paddle"),
        Err(GameError::UnsupportedSaveSchema(99))
    ));
}

#[test]
fn audio_ring_buffer_enforces_48khz_per_tick_cap_and_bounded_overrun() {
    let stereo_spec = AudioFrameSpec::new(AudioChannels::Stereo);
    assert_eq!(stereo_spec.sample_rate_hz, AUDIO_SAMPLE_RATE_HZ);
    assert_eq!(
        stereo_spec.max_samples_per_tick(),
        AUDIO_SAMPLES_PER_CHANNEL_TICK * 2
    );

    let mut ring = AudioRingBuffer::new(stereo_spec, 2).expect("2-frame stereo ring");
    assert_eq!(ring.capacity_samples(), AUDIO_SAMPLES_PER_CHANNEL_TICK * 4);

    // Rejects > 1 frame/tick.
    let too_many = vec![0i16; stereo_spec.max_samples_per_tick() + 2];
    assert!(matches!(
        ring.push_tick_frame(&too_many),
        Err(GameError::AudioFrameTooLarge { .. })
    ));

    // Rejects misaligned odd stereo sample count.
    assert!(matches!(
        ring.push_tick_frame(&[1, 2, 3]),
        Err(GameError::InvalidAudioFrame)
    ));

    // Push 3 full tick frames into a 2-frame capacity ring: oldest frame drops cleanly.
    let f1 = vec![10i16; stereo_spec.max_samples_per_tick()];
    let f2 = vec![20i16; stereo_spec.max_samples_per_tick()];
    let f3 = vec![30i16; stereo_spec.max_samples_per_tick()];
    ring.push_tick_frame(&f1).unwrap();
    ring.push_tick_frame(&f2).unwrap();
    ring.push_tick_frame(&f3).unwrap();

    assert_eq!(ring.len_samples(), ring.capacity_samples());
    assert_eq!(
        ring.overrun_samples(),
        stereo_spec.max_samples_per_tick() as u64
    );

    let mut out = vec![0i16; stereo_spec.max_samples_per_tick()];
    assert_eq!(ring.pop_samples(&mut out), out.len());
    assert!(out.iter().all(|&s| s == 20));
    assert_eq!(ring.pop_samples(&mut out), out.len());
    assert!(out.iter().all(|&s| s == 30));
    assert!(ring.is_empty());
}

#[test]
fn controller_frame_wire_round_trip_and_sequence_monotonicity() {
    let input = ControllerInput {
        buttons: BUTTON_UP | BUTTON_A | BUTTON_L1 | BUTTON_R1 | BUTTON_START,
        left_x: -16_384,
        left_y: 32_767,
        right_x: 1_024,
        right_y: -512,
        left_trigger: 128,
        right_trigger: 255,
    };
    assert_eq!(input.to_abi_v1_buttons(), BUTTON_UP | BUTTON_OK);

    let input_b = ControllerInput {
        buttons: BUTTON_B,
        ..Default::default()
    };
    assert_eq!(input_b.to_abi_v1_buttons(), game_host::BUTTON_BACK);

    let frame = ControllerFrame::new(2, 42, input).expect("valid player 2 frame");
    let wire = frame.to_bytes();
    assert_eq!(wire.len(), CONTROLLER_FRAME_BYTES);
    let decoded = ControllerFrame::from_bytes(&wire).expect("decode wire frame");
    assert_eq!(decoded, frame);

    assert!(matches!(
        ControllerFrame::new(4, 1, input),
        Err(GameError::InvalidControllerSlot(4))
    ));
    assert!(matches!(
        ControllerFrame::from_bytes(&wire[..10]),
        Err(GameError::InvalidControllerFrame)
    ));

    let mut timeline = ControllerTimeline::new();
    timeline
        .accept(ControllerFrame::new(0, 1, input).unwrap())
        .unwrap();
    timeline
        .accept(ControllerFrame::new(1, 1, input_b).unwrap())
        .unwrap();
    assert_eq!(timeline.last_seq_for(0), Some(1));
    assert_eq!(timeline.last_seq_for(1), Some(1));

    // Duplicate or out-of-order sequence numbers for the same player are rejected.
    assert!(matches!(
        timeline.accept(ControllerFrame::new(0, 1, input).unwrap()),
        Err(GameError::StaleControllerSequence {
            player: 0,
            seq: 1,
            last_seq: 1
        })
    ));
    assert!(matches!(
        timeline.accept(ControllerFrame::new(0, 0, input).unwrap()),
        Err(GameError::StaleControllerSequence {
            player: 0,
            seq: 0,
            last_seq: 1
        })
    ));

    // Strictly advancing sequence succeeds.
    timeline
        .accept(ControllerFrame::new(0, 2, input_b).unwrap())
        .unwrap();
    assert_eq!(timeline.input_for(0), Some(input_b));
}

#[test]
fn controller_room_pairing_lifecycle_auth_and_expiry_cleanup() {
    let input = ControllerInput {
        buttons: BUTTON_A,
        ..Default::default()
    };
    let input_b = ControllerInput {
        buttons: BUTTON_B,
        ..Default::default()
    };
    let code = RoomCode::parse(" ab7x ").expect("valid room code");
    assert_eq!(code.as_str(), "AB7X");
    assert!(matches!(
        RoomCode::parse("ab!"),
        Err(GameError::InvalidRoomCode)
    ));

    let mut room = ControllerRoom::new(code, "host-secret-session", 1_000, 60_000).unwrap();
    assert!(matches!(
        room.join("early-phone", "tok-early", None, None, 999),
        Err(GameError::InvalidControllerTime)
    ));
    assert!(room.prune_idle(999, 0).is_empty());
    let p0 = room
        .join("phone-ios-1", "tok-p0", None, None, 1_100)
        .expect("join p0");
    let p2 = room
        .join("phone-android-2", "tok-p2", None, Some(2), 1_200)
        .expect("join preferred p2");
    assert_eq!(p0, 0);
    assert_eq!(p2, 2);

    // A device cannot replace its own credential without proving its old token or host authority.
    assert!(matches!(
        room.join("phone-ios-1", "tok-p0-v2", None, None, 1_250),
        Err(GameError::UnauthorizedController)
    ));
    // An authenticated rejoin rotates the token and refreshes the heartbeat.
    let p0_rejoin = room
        .join("phone-ios-1", "tok-p0-v2", Some("tok-p0"), None, 1_250)
        .expect("rejoin p0");
    assert_eq!(p0_rejoin, 0);

    let p1 = room
        .join("phone-harmony-3", "tok-p1", None, None, 1_300)
        .expect("join p1");
    let p3 = room
        .join("xbox-pad-4", "tok-p3", None, None, 1_400)
        .expect("join p3");
    assert_eq!((p1, p3), (1, 3));
    assert_eq!(room.active_players(), vec![0, 1, 2, 3]);

    // Host authority can rotate a device token without possessing its current token.
    room.join(
        "phone-android-2",
        "tok-p2-v2",
        Some("host-secret-session"),
        Some(2),
        1_310,
    )
    .expect("host-authorized token rotation");

    // 5th player fails closed with RoomFull.
    assert!(matches!(
        room.join("extra-phone", "tok-p4", None, None, 1_500),
        Err(GameError::RoomFull)
    ));

    // Old token & wrong player token are rejected; valid rotated token + monotonic seq succeeds.
    let f1 = ControllerFrame::new(
        0,
        1,
        ControllerInput {
            buttons: BUTTON_A,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(matches!(
        room.submit_frame("tok-p0", f1, 1_600),
        Err(GameError::UnauthorizedController)
    ));
    room.submit_frame("tok-p0-v2", f1, 1_600)
        .expect("valid rotated token");
    assert_eq!(room.slot(0).unwrap().last_seen_ms, 1_600);

    // A token cannot be reused for another device or for the host session.
    assert!(matches!(
        room.join("duplicate-token", "tok-p1", None, None, 1_610),
        Err(GameError::UnauthorizedController)
    ));
    assert!(matches!(
        room.join(
            "host-token-device",
            "host-secret-session",
            None,
            None,
            1_610
        ),
        Err(GameError::UnauthorizedController)
    ));

    // Stale sequence rejected through room too.
    assert!(matches!(
        room.submit_frame("tok-p0-v2", f1, 1_650),
        Err(GameError::StaleControllerSequence { .. })
    ));

    // Host can kick a slot; unauthorized leave is rejected.
    assert!(matches!(
        room.leave(2, "wrong-token"),
        Err(GameError::UnauthorizedController)
    ));
    let p2_frame = ControllerFrame::new(2, 7, input).unwrap();
    assert!(matches!(
        room.submit_frame("tok-p2", p2_frame, 1_620),
        Err(GameError::UnauthorizedController)
    ));
    room.submit_frame("tok-p2-v2", p2_frame, 1_620).unwrap();
    room.leave(2, "host-secret-session").expect("host kick p2");
    assert_eq!(room.active_players(), vec![0, 1, 3]);
    assert_eq!(room.timeline().last_seq_for(2), None);
    assert_eq!(
        room.timeline().input_for(2),
        Some(ControllerInput::default())
    );
    let reused_slot = room
        .join("replacement-phone", "tok-replacement", None, Some(2), 1_630)
        .unwrap();
    assert_eq!(reused_slot, 2);
    room.submit_frame(
        "tok-replacement",
        ControllerFrame::new(2, 1, input).unwrap(),
        1_640,
    )
    .expect("new slot occupant starts a fresh sequence");

    // Idle pruning evicts stale players (`p1` at 1300, `p3` at 1400) while keeping active `p0` (1600).
    let evicted = room.prune_idle(1_850, 400);
    assert_eq!(evicted, vec![1, 3]);
    assert_eq!(room.active_players(), vec![0, 2]);
    assert_eq!(room.timeline().last_seq_for(1), None);
    assert_eq!(
        room.timeline().input_for(1),
        Some(ControllerInput::default())
    );
    let reused_pruned_slot = room
        .join(
            "replacement-phone-2",
            "tok-replacement-2",
            None,
            Some(1),
            1_860,
        )
        .unwrap();
    assert_eq!(reused_pruned_slot, 1);
    room.submit_frame(
        "tok-replacement-2",
        ControllerFrame::new(1, 1, input_b).unwrap(),
        1_870,
    )
    .expect("pruned slot starts a fresh sequence");

    // Room expiration blocks new joins and frame submissions.
    assert!(room.is_expired(61_000));
    assert!(matches!(
        room.join("late-phone", "tok-late", None, None, 61_000),
        Err(GameError::RoomExpired)
    ));
    let f2 = ControllerFrame::new(0, 2, ControllerInput::default()).unwrap();
    assert!(matches!(
        room.submit_frame("tok-p0-v2", f2, 61_000),
        Err(GameError::RoomExpired)
    ));
}

#[test]
fn compact_save_region_enforces_paired_exports_and_preserves_high_memory() {
    // 1. Only game_save_ptr exported -> InvalidExports.
    let only_ptr = br#"
(module
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32) i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32) i32.const 0)
  (func (export "game_save_ptr") (result i32) i32.const 230400)
)
"#;
    assert!(matches!(
        Game::load(only_ptr, 1),
        Err(GameError::InvalidExports)
    ));

    // 2. Only game_save_len exported -> InvalidExports.
    let only_len = br#"
(module
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32) i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32) i32.const 0)
  (func (export "game_save_len") (result i32) i32.const 16)
)
"#;
    assert!(matches!(
        Game::load(only_len, 1),
        Err(GameError::InvalidExports)
    ));

    // 3. Unknown extra export alongside paired save exports -> InvalidExports.
    let extra_unknown = br#"
(module
  (memory (export "memory") 4)
  (func (export "game_abi") (result i32) i32.const 1)
  (func (export "game_init") (param i64))
  (func (export "game_frame") (param i64 i32))
  (func (export "game_screen") (result i32) i32.const 0)
  (func (export "game_save_ptr") (result i32) i32.const 230400)
  (func (export "game_save_len") (result i32) i32.const 16)
  (func (export "rogue_export") (result i32) i32.const 0)
)
"#;
    assert!(matches!(
        Game::load(extra_unknown, 1),
        Err(GameError::InvalidExports)
    ));

    // 4. >256 KiB module (6 pages = 384 KiB) with immutable .rodata at 327680 (> 256 KiB)
    //    and 16-byte compact mutable state at 245760.
    //    `game_frame` folds state[245760] and .rodata[327680] into pixel[0..4].
    fn compact_big_mem_wasm() -> Vec<u8> {
        fn sec(id: u8, payload: &[u8], out: &mut Vec<u8>) {
            out.push(id);
            out.push(u8::try_from(payload.len()).unwrap());
            out.extend_from_slice(payload);
        }

        let mut wasm = vec![0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];
        // Type section: 0=() -> i32, 1=(i64) -> (), 2=(i64, i32) -> ()
        sec(
            1,
            &[
                3, 0x60, 0, 1, 0x7F, 0x60, 1, 0x7E, 0, 0x60, 2, 0x7E, 0x7F, 0,
            ],
            &mut wasm,
        );
        // Function section: 6 funcs [0, 1, 2, 0, 0, 0]
        sec(3, &[6, 0, 1, 2, 0, 0, 0], &mut wasm);
        // Memory section: 1 memory, min=6 pages (384 KiB > MAX_SAVE_BYTES)
        sec(5, &[1, 0x00, 6], &mut wasm);
        // Export section
        let mut exports = vec![7];
        for (name, kind, idx) in [
            ("memory", 0x02u8, 0u8),
            ("game_abi", 0x00, 0),
            ("game_init", 0x00, 1),
            ("game_frame", 0x00, 2),
            ("game_screen", 0x00, 3),
            ("game_save_ptr", 0x00, 4),
            ("game_save_len", 0x00, 5),
        ] {
            exports.push(u8::try_from(name.len()).unwrap());
            exports.extend_from_slice(name.as_bytes());
            exports.push(kind);
            exports.push(idx);
        }
        sec(7, &exports, &mut wasm);

        // Code section:
        // f0: game_abi() -> 1
        let f0: &[u8] = &[0, 0x41, 1, 0x0B];
        // f1: game_init(seed) -> store low 32 bits at 245760 (0x80, 0x80, 0x0F)
        let f1: &[u8] = &[0, 0x41, 0x80, 0x80, 0x0F, 0x20, 0, 0xA7, 0x36, 2, 0, 0x0B];
        // f2: game_frame(now, btns) -> state = mem[245760] + btns + 1;
        //     mem[245760] = state; mem[0] = state ^ mem[327680]
        let f2: &[u8] = &[
            0, 0x41, 0x80, 0x80, 0x0F, 0x41, 0x80, 0x80, 0x0F, 0x28, 2, 0, 0x20, 1, 0x6A, 0x41, 1,
            0x6A, 0x36, 2, 0, 0x41, 0, 0x41, 0x80, 0x80, 0x0F, 0x28, 2, 0, 0x41, 0x80, 0x80, 0x14,
            0x28, 2, 0, 0x73, 0x36, 2, 0, 0x0B,
        ];
        // f3: game_screen() -> 0
        let f3: &[u8] = &[0, 0x41, 0, 0x0B];
        // f4: game_save_ptr() -> 245760
        let f4: &[u8] = &[0, 0x41, 0x80, 0x80, 0x0F, 0x0B];
        // f5: game_save_len() -> 16
        let f5: &[u8] = &[0, 0x41, 0x10, 0x0B];

        let mut code = vec![6];
        for f in [f0, f1, f2, f3, f4, f5] {
            code.push(u8::try_from(f.len()).unwrap());
            code.extend_from_slice(f);
        }
        sec(10, &code, &mut wasm);

        // Data section: active segment at 327680 (0x80, 0x80, 0x14) = 0xDEADBEEF
        sec(
            11,
            &[
                1, 0x00, 0x41, 0x80, 0x80, 0x14, 0x0B, 4, 0xDE, 0xAD, 0xBE, 0xEF,
            ],
            &mut wasm,
        );
        wasm
    }

    let compact_big_mem = compact_big_mem_wasm();
    let seed = daily_seed(77);
    let mut continuous = Game::load(&compact_big_mem, seed).expect("load big mem continuous");
    let mut split = Game::load(&compact_big_mem, seed).expect("load big mem split");

    for i in 0..40u64 {
        let btns = if i % 3 == 0 { BUTTON_RIGHT } else { BUTTON_OK };
        continuous.frame((i + 1) * 16, btns).expect("cont");
        split.frame((i + 1) * 16, btns).expect("split");
    }

    let snapshot = split
        .export_save_state("profile-compact", "breakwater")
        .expect("compact export succeeds despite >256 KiB memory");
    assert_eq!(snapshot.bytes.len(), 16);

    // Mismatched byte length must be refused with CorruptedSaveState.
    let wrong_len = SaveStateSnapshot::new("profile-compact", "breakwater", vec![1u8; 8])
        .expect("snapshot constructs");
    let mut bad_restore = Game::load(&compact_big_mem, 0).expect("load fresh");
    assert!(matches!(
        bad_restore.import_save_state(&wrong_len, "profile-compact", "breakwater"),
        Err(GameError::CorruptedSaveState)
    ));

    // Restoring into a fresh instance preserves .rodata[327680] and yields bit-identical frames.
    let mut restored = Game::load(&compact_big_mem, 0).expect("load restored");
    restored
        .import_save_state(&snapshot, "profile-compact", "breakwater")
        .expect("compact restore succeeds");

    for i in 40..80u64 {
        let btns = if i % 2 == 0 { BUTTON_LEFT } else { BUTTON_UP };
        let d_cont = screen_digest(continuous.frame((i + 1) * 16, btns).expect("cont"));
        let d_rest = screen_digest(restored.frame((i + 1) * 16, btns).expect("restored"));
        assert_eq!(
            d_cont, d_rest,
            "compact restore frame {i} diverged (high memory clobbered?)"
        );
    }
}
