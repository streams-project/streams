//! Integration tests for `game-host` covering ABI version 1, fuel/memory limits, and deterministic replay.

use std::collections::HashSet;

use game_host::{
    BUTTON_DOWN, BUTTON_LEFT, BUTTON_OK, BUTTON_RIGHT, BUTTON_UP, FUEL_PER_FRAME, Game, GameError,
    ReplayTape, SCREEN_BYTES, daily_seed, replay, screen_digest,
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
