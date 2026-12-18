//! Independent QA Playtester Pass 1 for *Signal at Breakwater Point* (`breakwater.wasm`).
//!
//! Verifies ABI v1 + compact save-state round-trips, deterministic replay, full multi-act
//! campaign traversal across all 8 locations, all 3 endings + NG+ loop (`104.7 MHz`),
//! pause/gallery screens, fuel ceiling headroom, zero soft-locks, and clean-room story integrity.

use game_host::{
    BUTTON_BACK, BUTTON_DOWN, BUTTON_LEFT, BUTTON_OK, BUTTON_RIGHT, BUTTON_UP, FUEL_PER_FRAME,
    Game, GameError, SCREEN_BYTES, SaveStateSnapshot, screen_digest,
};

const BREAKWATER_WASM: &[u8] = include_bytes!("../../breakwater/breakwater.wasm");
const STORY_RS: &str = include_str!("../../breakwater/src/story.rs");

const MODE_TITLE: u8 = 0;
const MODE_MAIN_MENU: u8 = 1;
const MODE_OPTIONS: u8 = 2;
const MODE_PLAYING: u8 = 3;
const MODE_PAUSE_MAP: u8 = 4;
const MODE_PAUSE_LOGS: u8 = 5;
const MODE_PAUSE_PHOTOS: u8 = 6;
const MODE_PAUSE_ACHIEVEMENTS: u8 = 7;
const MODE_QUIT_CONFIRM: u8 = 8;
const MODE_EPILOGUE: u8 = 9;
const MODE_LOOP_TWIST: u8 = 10;

const LOC_FERRY_COVE: u8 = 0;
const LOC_SEA_CAVES: u8 = 1;
const LOC_FOGHORN_PLAZA: u8 = 2;
const LOC_RELAY_VIADUCT: u8 = 3;
const LOC_PINE_RIDGE: u8 = 4;
const LOC_SIGNAL_TOWER: u8 = 5;
const LOC_BREAKWATER_BUNKER: u8 = 6;
const LOC_KEEPERS_VAULT: u8 = 7;

const NONE_NODE: u16 = u16::MAX;

#[derive(Debug, Clone, Copy)]
struct DecodedState {
    tick: u32,
    mode: u8,
    act: u8,
    location: u8,
    player_x: i16,
    active_node: u16,
    radio_open: bool,
    radio_freq: u16,
    map_zoomed: bool,
    gallery_cursor: u8,
    saving_ticks: u16,
    loop_count: u16,
    has_save_progress: bool,
    ending_id: u8,
    flags: u64,
    achievements_mask: u16,
    anomalies_mask: u16,
    logs_mask: u16,
    photos_mask: u8,
    menu_idx: u8,
    opt_subtitles: bool,
}

fn word(bytes: &[u8], idx: usize) -> u32 {
    let off = idx * 4;
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn decode_state(game: &Game) -> DecodedState {
    let snap = game
        .export_save_state("qa-probe", "breakwater")
        .expect("compact 128-byte save export");
    assert_eq!(snap.bytes.len(), 128);
    let b = &snap.bytes;
    let w7 = word(b, 7);
    let w8 = word(b, 8);
    let w10 = word(b, 10);
    let w11 = word(b, 11);
    let w12 = word(b, 12);
    let w13 = word(b, 13);
    let w14 = word(b, 14);
    let w15 = word(b, 15);
    let w16 = word(b, 16);
    let w17 = word(b, 17);
    let w19 = word(b, 19);
    let w20 = word(b, 20);
    let w22 = word(b, 22);

    DecodedState {
        tick: word(b, 4),
        mode: (w7 & 0xFF) as u8,
        act: ((w7 >> 8) & 0xFF) as u8,
        location: ((w7 >> 16) & 0xFF) as u8,
        player_x: (w8 & 0xFFFF) as u16 as i16,
        active_node: (w11 & 0xFFFF) as u16,
        radio_open: ((w12 >> 8) & 0xFF) != 0,
        radio_freq: ((w12 >> 16) & 0xFFFF) as u16,
        map_zoomed: ((w13 >> 16) & 0xFF) != 0,
        gallery_cursor: ((w13 >> 24) & 0xFF) as u8,
        saving_ticks: (w14 & 0xFFFF) as u16,
        loop_count: (w15 & 0xFFFF) as u16,
        has_save_progress: ((w15 >> 16) & 0xFF) != 0,
        ending_id: ((w15 >> 24) & 0xFF) as u8,
        flags: (w16 as u64) | ((w17 as u64) << 32),
        logs_mask: (w19 & 0xFFFF) as u16,
        photos_mask: ((w19 >> 16) & 0xFF) as u8,
        anomalies_mask: (w20 & 0xFFFF) as u16,
        achievements_mask: ((w20 >> 16) & 0xFFFF) as u16,
        menu_idx: ((w10 >> 24) & 0xFF) as u8,
        opt_subtitles: (w22 & 0xFF) != 0,
    }
}

struct Driver {
    game: Game,
    frame_idx: u64,
    max_fuel: u64,
    max_fuel_context: String,
    last_digest: [u8; 32],
}

impl Driver {
    fn new(seed: u64) -> Self {
        let mut game = Game::load(BREAKWATER_WASM, seed).expect("load breakwater.wasm");
        let init_screen = game.current_screen().expect("initial screen");
        assert_eq!(init_screen.len(), SCREEN_BYTES);
        let last_digest = screen_digest(init_screen);
        Self {
            game,
            frame_idx: 0,
            max_fuel: 0,
            max_fuel_context: String::new(),
            last_digest,
        }
    }

    fn state(&self) -> DecodedState {
        decode_state(&self.game)
    }

    fn step(&mut self, buttons: u32, label: &str) {
        self.frame_idx += 1;
        let now_ms = self.frame_idx * 16;
        let screen = self
            .game
            .frame(now_ms, buttons)
            .unwrap_or_else(|e| panic!("frame {} ({label}) failed: {e}", self.frame_idx));
        assert_eq!(screen.len(), SCREEN_BYTES);
        self.last_digest = screen_digest(screen);
        let fuel = self.game.last_frame_fuel();
        assert!(
            fuel <= FUEL_PER_FRAME,
            "frame {} ({label}) exceeded FUEL_PER_FRAME: {fuel} > {FUEL_PER_FRAME}",
            self.frame_idx
        );
        if fuel > self.max_fuel {
            self.max_fuel = fuel;
            let st = self.state();
            self.max_fuel_context = format!(
                "{label} (tick={}, mode={}, loc={}, radio={}, node={})",
                st.tick, st.mode, st.location, st.radio_open, st.active_node
            );
        }
    }

    fn press(&mut self, buttons: u32, label: &str) {
        self.step(buttons, label);
        self.step(0, label);
    }

    fn idle(&mut self, frames: usize, label: &str) {
        for _ in 0..frames {
            self.step(0, label);
        }
    }

    fn walk_to(&mut self, target_x: i16, label: &str) {
        for _ in 0..220 {
            let st = self.state();
            assert_eq!(
                st.mode, MODE_PLAYING,
                "expected Playing while walking ({label})"
            );
            if (st.player_x - target_x).abs() <= 4 {
                self.step(0, label);
                return;
            }
            let btn = if st.player_x < target_x {
                BUTTON_RIGHT
            } else {
                BUTTON_LEFT
            };
            self.step(btn, label);
        }
        panic!(
            "failed to reach x={target_x} at loc={} (stuck at x={}) during {label}",
            self.state().location,
            self.state().player_x
        );
    }

    fn advance_dialogue_with_choices(&mut self, preferred_choice: u8, label: &str) {
        let start_loc = self.state().location;
        for _ in 0..40 {
            let st = self.state();
            if st.mode != MODE_PLAYING || st.active_node == NONE_NODE || st.location != start_loc {
                return;
            }
            // Cycle down `preferred_choice` times if on a choice node, or press OK to fast-advance.
            for _ in 0..preferred_choice {
                self.press(BUTTON_DOWN, label);
            }
            self.press(BUTTON_OK, label);
            self.idle(15, label);
        }
        panic!(
            "dialogue stalled on node {} during {label}",
            self.state().active_node
        );
    }

    fn tune_radio_and_lock(&mut self, target_freq: u16, label: &str) {
        let mut st = self.state();
        assert_eq!(
            st.active_node, NONE_NODE,
            "cannot open radio mid-dialogue ({label})"
        );
        if !st.radio_open {
            self.press(BUTTON_UP, label);
            st = self.state();
            assert!(st.radio_open, "UP should open Pocket Radio ({label})");
        }
        for _ in 0..600 {
            st = self.state();
            if (st.radio_freq as i32 - target_freq as i32).abs() <= 1 {
                self.press(BUTTON_OK, label);
                return;
            }
            let diff = target_freq as i32 - st.radio_freq as i32;
            if diff >= 5 {
                self.press(BUTTON_UP, label);
            } else if diff <= -5 {
                self.press(BUTTON_DOWN, label);
            } else if diff > 0 {
                self.step(BUTTON_RIGHT, label);
            } else {
                self.step(BUTTON_LEFT, label);
            }
        }
        panic!(
            "failed to tune radio to {target_freq} (at {}) during {label}",
            self.state().radio_freq
        );
    }
}

#[test]
fn abi_v1_and_compact_save_state_roundtrip() {
    let mut continuous = Driver::new(0x51A7_E001);
    continuous.press(BUTTON_OK, "title->menu");
    continuous.press(BUTTON_OK, "menu->new_game");
    continuous.idle(12, "crane");
    continuous.advance_dialogue_with_choices(1, "prologue");
    continuous.walk_to(210, "walk_cove");

    let snap = continuous
        .game
        .export_save_state("profile-a", "breakwater")
        .expect("compact save export succeeds");
    assert_eq!(snap.bytes.len(), 128, "STATE_MEM must export as 128 bytes");

    // Cross-profile isolation check
    let mut other_profile = Game::load(BREAKWATER_WASM, 0).expect("load fresh");
    assert!(matches!(
        other_profile.import_save_state(&snap, "profile-b", "breakwater"),
        Err(GameError::SaveStateIsolationMismatch)
    ));

    // Cross-game isolation check
    assert!(matches!(
        other_profile.import_save_state(&snap, "profile-a", "paddle"),
        Err(GameError::SaveStateIsolationMismatch)
    ));

    // Tampered SHA-256 rejection
    let mut tampered = snap.clone();
    tampered.bytes[0] ^= 0xFF;
    assert!(matches!(
        other_profile.import_save_state(&tampered, "profile-a", "breakwater"),
        Err(GameError::CorruptedSaveState)
    ));

    // Truncated length rejection
    let short = SaveStateSnapshot::new("profile-a", "breakwater", vec![0u8; 64]).unwrap();
    assert!(matches!(
        other_profile.import_save_state(&short, "profile-a", "breakwater"),
        Err(GameError::CorruptedSaveState)
    ));

    // Restore into fresh instance with a completely different init seed -> must match bit-identically.
    let mut restored = Game::load(BREAKWATER_WASM, 0xDEAD_BEEF).expect("load fresh");
    restored
        .import_save_state(&snap, "profile-a", "breakwater")
        .expect("compact restore");

    let base_now = continuous.frame_idx * 16;
    for i in 1..=30u64 {
        let btns = match i % 4 {
            0 => BUTTON_LEFT,
            1 => BUTTON_UP,
            2 => BUTTON_DOWN,
            _ => BUTTON_RIGHT,
        };
        let now = base_now + i * 16;
        let d_cont = screen_digest(continuous.game.frame(now, btns).expect("continuous frame"));
        let d_rest = screen_digest(restored.frame(now, btns).expect("restored frame"));
        assert_eq!(d_cont, d_rest, "restored frame +{i} diverged");
    }
}

#[test]
fn deterministic_600_frame_replay() {
    fn run_script(seed: u64) -> Vec<[u8; 32]> {
        let mut drv = Driver::new(seed);
        let mut digests = Vec::new();
        for i in 0..600usize {
            let btns = match i {
                10 => BUTTON_OK,
                25 => BUTTON_OK,
                60..=119 => BUTTON_RIGHT,
                140 => BUTTON_UP,
                150..=189 => BUTTON_RIGHT,
                200 => BUTTON_BACK,
                215 => BUTTON_DOWN,
                225 => BUTTON_OK,
                245 => BUTTON_BACK,
                260 => BUTTON_LEFT,
                280 => BUTTON_OK,
                310..=380 => BUTTON_RIGHT,
                400 => BUTTON_BACK,
                420 => BUTTON_BACK,
                _ => 0,
            };
            drv.step(btns, "det_600");
            if matches!(i, 0 | 1 | 15 | 60 | 150 | 300 | 450 | 599) {
                digests.push(drv.last_digest);
            }
        }
        digests
    }

    let run_a = run_script(0xBEEF_2026);
    let run_b = run_script(0xBEEF_2026);
    assert_eq!(run_a, run_b, "deterministic replay diverged");
    // Ensure screen actually changes across scripted inputs (not frozen)
    assert_ne!(
        run_a[0], run_a[3],
        "screen did not change from title to gameplay"
    );
    assert_ne!(
        run_a[3], run_a[6],
        "screen did not change after radio/pause inputs"
    );
}

#[test]
fn full_campaign_multi_branch_walkthrough_and_fuel_budget() {
    let mut drv = Driver::new(42);
    let mut unique_digests = std::collections::HashSet::new();
    unique_digests.insert(drv.last_digest);

    // 1. Title -> MainMenu -> Options -> back to MainMenu -> New Game
    assert_eq!(drv.state().mode, MODE_TITLE);
    drv.press(BUTTON_OK, "title->main_menu");
    assert_eq!(drv.state().mode, MODE_MAIN_MENU);
    drv.press(BUTTON_DOWN, "menu_options");
    drv.press(BUTTON_OK, "open_options");
    assert_eq!(drv.state().mode, MODE_OPTIONS);
    unique_digests.insert(drv.last_digest);
    let subs_before = drv.state().opt_subtitles;
    drv.press(BUTTON_OK, "toggle_subtitles");
    assert_ne!(drv.state().opt_subtitles, subs_before);
    drv.press(BUTTON_OK, "restore_subtitles");
    drv.press(BUTTON_DOWN, "slider_music");
    drv.press(BUTTON_LEFT, "vol_down");
    drv.press(BUTTON_BACK, "options_back");
    assert_eq!(drv.state().mode, MODE_MAIN_MENU);
    assert_eq!(drv.state().menu_idx, 0);
    assert!(
        drv.state().saving_ticks > 0,
        "saving spinner should trigger on options exit"
    );

    // Start new game -> FerryCove Prologue (menu_idx=0 is NEW GAME)
    drv.press(BUTTON_OK, "start_campaign");
    assert_eq!(drv.state().mode, MODE_PLAYING);
    assert_eq!(drv.state().location, LOC_FERRY_COVE);
    unique_digests.insert(drv.last_digest);

    // Advance Prologue via choice 2 (Brown) -> node 9 warps to SeaCaves and auto-starts node 10
    drv.advance_dialogue_with_choices(2, "prologue_brown");
    assert_eq!(drv.state().location, LOC_SEA_CAVES);
    assert_eq!(drv.state().active_node, 10, "ACT1_CAVES_INTRO auto-started");
    drv.advance_dialogue_with_choices(1, "act1_caves_intro");
    assert_eq!(drv.state().active_node, NONE_NODE);

    // Visit FerryCove via west cave path (x=28) to collect Photo 0 and Log 0, then return
    drv.walk_to(28, "west_to_ferry_cove");
    drv.press(BUTTON_OK, "reenter_ferry_cove");
    assert_eq!(drv.state().location, LOC_FERRY_COVE);
    drv.walk_to(134, "ferry_photo");
    drv.press(BUTTON_OK, "collect_photo_0");
    assert_ne!(drv.state().photos_mask & 1, 0);
    drv.walk_to(182, "ferry_log");
    drv.press(BUTTON_OK, "collect_log_0");
    assert_ne!(drv.state().logs_mask & 1, 0);
    drv.walk_to(290, "back_to_sea_caves");
    drv.press(BUTTON_OK, "enter_sea_caves");
    assert_eq!(drv.state().location, LOC_SEA_CAVES);
    drv.advance_dialogue_with_choices(1, "act1_caves_reenter");

    // Tune radio to 96.4 MHz (964) -> opens Rift and node 18 warps to FoghornPlaza (node 20)
    drv.tune_radio_and_lock(964, "sea_caves_964");
    assert_ne!(
        drv.state().flags & (1u64 << 0),
        0,
        "RIFT_OPENED should be set"
    );
    assert_ne!(
        drv.state().anomalies_mask & (1u16 << 1),
        0,
        "anomaly 96.4 logged"
    );
    assert_ne!(
        drv.state().achievements_mask & (1u16 << 1),
        0,
        "FIRST TEAR unlocked"
    );
    assert_eq!(drv.state().act, 1, "expected Act1Caves");
    drv.advance_dialogue_with_choices(1, "act1_rift_opened");
    assert_eq!(drv.state().location, LOC_FOGHORN_PLAZA);
    assert_eq!(drv.state().active_node, 20, "ACT2_PLAZA_ARRIVAL preserved");
    drv.advance_dialogue_with_choices(0, "plaza_arrival");

    // Test Pause Map, Zoom, Logs, Photos, Achievements, Options, QuitConfirm(Cancel)
    drv.press(BUTTON_BACK, "open_pause_map");
    assert_eq!(drv.state().mode, MODE_PAUSE_MAP);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_RIGHT, "zoom_map");
    assert!(drv.state().map_zoomed);
    drv.press(BUTTON_BACK, "unzoom_map");
    assert!(!drv.state().map_zoomed);

    drv.press(BUTTON_DOWN, "select_logs");
    drv.press(BUTTON_OK, "open_logs");
    assert_eq!(drv.state().mode, MODE_PAUSE_LOGS);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_RIGHT, "log_next");
    assert_eq!(drv.state().gallery_cursor, 1);
    drv.press(BUTTON_BACK, "logs_back");

    drv.press(BUTTON_DOWN, "select_photos");
    drv.press(BUTTON_OK, "open_photos");
    assert_eq!(drv.state().mode, MODE_PAUSE_PHOTOS);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_RIGHT, "photo_next");
    drv.press(BUTTON_BACK, "photos_back");

    drv.press(BUTTON_DOWN, "select_achievements");
    drv.press(BUTTON_OK, "open_achievements");
    assert_eq!(drv.state().mode, MODE_PAUSE_ACHIEVEMENTS);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_RIGHT, "ach_next");
    drv.press(BUTTON_BACK, "ach_back");

    drv.press(BUTTON_DOWN, "select_pause_options");
    drv.press(BUTTON_DOWN, "select_quit");
    assert_eq!(drv.state().menu_idx, 5);
    drv.press(BUTTON_OK, "open_quit_confirm");
    assert_eq!(drv.state().mode, MODE_QUIT_CONFIRM);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_OK, "cancel_quit"); // default menu_idx=1 is CANCEL
    assert_eq!(drv.state().mode, MODE_PAUSE_MAP);
    drv.press(BUTTON_BACK, "resume_from_map");
    assert_eq!(drv.state().mode, MODE_PLAYING);

    // Continue FoghornPlaza -> RelayViaduct
    drv.walk_to(294, "to_viaduct");
    drv.press(BUTTON_OK, "enter_viaduct");
    assert_eq!(drv.state().location, LOC_RELAY_VIADUCT);
    // Let viaduct dialogue (22 -> 23 -> 27 -> 28 -> 29) expire naturally to verify silence path!
    assert_ne!(drv.state().active_node, NONE_NODE);
    for _ in 0..1100 {
        drv.step(0, "viaduct_silence_wait");
        if drv.state().active_node == NONE_NODE {
            break;
        }
    }
    assert_eq!(drv.state().active_node, NONE_NODE, "viaduct chain finished");
    assert_ne!(
        drv.state().flags & (1u64 << 12),
        0,
        "SILENCE_STREAK_1 should record timer expiration"
    );
    assert_ne!(
        drv.state().flags & (1u64 << 13),
        0,
        "SILENCE_STREAK_2 should record on node 27"
    );
    assert_ne!(drv.state().flags & (1u64 << 1), 0, "MET_NADIA_CALL set");

    // Walk right to PineRidge -> leap chasm -> SignalTower -> rescue Theo at 92.7 MHz
    drv.walk_to(298, "to_pine_ridge");
    drv.press(BUTTON_OK, "enter_pine_ridge");
    assert_eq!(drv.state().location, LOC_PINE_RIDGE);
    drv.walk_to(128, "approach_chasm");
    drv.press(BUTTON_OK, "jump_chasm");
    drv.idle(28, "chasm_arc");
    assert_ne!(drv.state().flags & (1u64 << 2), 0, "CHASM_JUMPED set");
    assert_ne!(
        drv.state().achievements_mask & 1,
        0,
        "LEAP_OF_FAITH unlocked"
    );
    assert!(drv.state().player_x > 188, "Maren landed past chasm");
    drv.advance_dialogue_with_choices(2, "pine_chasm_after");

    drv.walk_to(294, "to_signal_tower");
    drv.press(BUTTON_OK, "enter_signal_tower");
    assert_eq!(drv.state().location, LOC_SIGNAL_TOWER);
    drv.advance_dialogue_with_choices(1, "tower_theo_start");
    drv.tune_radio_and_lock(927, "tower_927");
    assert_ne!(drv.state().flags & (1u64 << 3), 0, "THEO_RESCUED set");
    drv.advance_dialogue_with_choices(2, "tower_theo_rescued");

    // Backtrack SignalTower -> PineRidge -> jump back -> RelayViaduct -> BreakwaterBunker
    drv.walk_to(28, "back_to_pine");
    drv.press(BUTTON_OK, "exit_tower");
    assert_eq!(drv.state().location, LOC_PINE_RIDGE);
    drv.walk_to(192, "approach_chasm_west");
    drv.press(BUTTON_OK, "jump_chasm_west");
    drv.idle(28, "chasm_arc_west");
    assert!(
        drv.state().player_x < 132,
        "Maren jumped back west across chasm"
    );
    drv.walk_to(28, "back_to_viaduct");
    drv.press(BUTTON_OK, "exit_pine_ridge");
    assert_eq!(drv.state().location, LOC_RELAY_VIADUCT);

    drv.walk_to(264, "to_bunker_door");
    drv.press(BUTTON_OK, "enter_bunker");
    assert_eq!(drv.state().location, LOC_BREAKWATER_BUNKER);
    drv.advance_dialogue_with_choices(2, "bunker_nadia_start");
    drv.tune_radio_and_lock(989, "bunker_989");
    assert_ne!(drv.state().flags & (1u64 << 4), 0, "NADIA_RESOLVED set");
    drv.advance_dialogue_with_choices(2, "bunker_meridian_confront");
    assert_eq!(drv.state().location, LOC_FERRY_COVE);
    assert_eq!(
        drv.state().active_node,
        50,
        "FLASHBACK_CALLUM_START started"
    );
    // Flashback with Callum -> node 49 warps to FerryCove, node 56 warps to KeepersVault (node 60)
    drv.advance_dialogue_with_choices(2, "callum_flashback_save");
    assert_ne!(drv.state().flags & (1u64 << 5), 0, "FLASHBACK_DONE set");
    assert_ne!(drv.state().flags & (1u64 << 16), 0, "VAULT_UNLOCKED set");
    assert_eq!(drv.state().location, LOC_KEEPERS_VAULT);
    assert_eq!(drv.state().active_node, 60, "ACT3_VAULT_CLIMAX preserved");

    // Advance nodes 60 and 61 until node 62 (3-ending climax choice)
    for _ in 0..10 {
        if drv.state().active_node == 62 {
            break;
        }
        drv.press(BUTTON_OK, "advance_to_climax_62");
        drv.idle(10, "advance_to_climax_62");
    }
    assert_eq!(drv.state().active_node, 62, "must reach climax node 62");
    let pre_climax_snap = drv
        .game
        .export_save_state("qa-climax", "breakwater")
        .expect("pre-climax snapshot");

    // Branch B: Ending 1 (Bargain — choice 0)
    {
        let mut b = Driver::new(0);
        b.game
            .import_save_state(&pre_climax_snap, "qa-climax", "breakwater")
            .unwrap();
        b.advance_dialogue_with_choices(0, "ending_bargain");
        assert_eq!(b.state().mode, MODE_EPILOGUE);
        assert_eq!(b.state().ending_id, 1);
        assert_ne!(b.state().flags & (1u64 << 8), 0);
        drv.max_fuel = drv.max_fuel.max(b.max_fuel);
    }

    // Branch C: Ending 2 (Sacrifice — choice 2)
    {
        let mut c = Driver::new(0);
        c.game
            .import_save_state(&pre_climax_snap, "qa-climax", "breakwater")
            .unwrap();
        c.advance_dialogue_with_choices(2, "ending_sacrifice");
        assert_eq!(c.state().mode, MODE_EPILOGUE);
        assert_eq!(c.state().ending_id, 2);
        assert_ne!(c.state().flags & (1u64 << 9), 0);
        drv.max_fuel = drv.max_fuel.max(c.max_fuel);
    }

    // Branch A: Ending 3 (Counter-Freq 102.3 MHz Release All — choice 1)
    drv.advance_dialogue_with_choices(1, "ending_counter_prompt");
    assert_eq!(drv.state().active_node, NONE_NODE);
    drv.tune_radio_and_lock(1023, "vault_1023");
    drv.advance_dialogue_with_choices(1, "ending_release_cutscene");
    assert_eq!(drv.state().mode, MODE_EPILOGUE);
    assert_eq!(drv.state().ending_id, 3);
    assert_ne!(
        drv.state().flags & (1u64 << 10),
        0,
        "ENDING_RELEASE_ALL_SAVED"
    );
    unique_digests.insert(drv.last_digest);

    // Epilogue -> LoopTwist -> NG+ Loop 2 (104.7 MHz)
    drv.press(BUTTON_OK, "epilogue->looptwist");
    assert_eq!(drv.state().mode, MODE_LOOP_TWIST);
    unique_digests.insert(drv.last_digest);
    drv.press(BUTTON_OK, "looptwist->ng_plus");
    assert_eq!(drv.state().mode, MODE_PLAYING);
    assert_eq!(drv.state().loop_count, 1);
    assert_eq!(drv.state().location, LOC_FERRY_COVE);
    drv.advance_dialogue_with_choices(1, "ng_plus_prologue");
    assert_eq!(drv.state().location, LOC_SEA_CAVES);
    drv.advance_dialogue_with_choices(0, "ng_plus_caves");
    drv.walk_to(28, "ng_plus_west_to_cove");
    drv.press(BUTTON_OK, "ng_plus_reenter_cove");
    assert_eq!(drv.state().location, LOC_FERRY_COVE);
    drv.tune_radio_and_lock(1047, "ng_plus_1047");
    drv.advance_dialogue_with_choices(2, "ng_plus_warning");
    assert_ne!(
        drv.state().achievements_mask & (1u16 << 12),
        0,
        "BREAK_THE_LOOP"
    );

    // Verify QuitConfirm -> Confirm returns cleanly to Title with save flag
    drv.press(BUTTON_BACK, "open_pause_for_quit");
    for _ in 0..5 {
        drv.press(BUTTON_DOWN, "menu_to_quit");
    }
    drv.press(BUTTON_OK, "open_quit");
    assert_eq!(drv.state().mode, MODE_QUIT_CONFIRM);
    drv.press(BUTTON_LEFT, "select_confirm_quit");
    drv.press(BUTTON_OK, "confirm_quit_to_title");
    assert_eq!(drv.state().mode, MODE_TITLE);
    assert!(drv.state().has_save_progress);

    assert!(
        unique_digests.len() >= 10,
        "expected >= 10 diverse rendered states, got {}",
        unique_digests.len()
    );
    println!(
        "BREAKWATER_QA PASS: total_frames={}, unique_states={}, max_fuel={}/{} ({:.1}%), hottest={}",
        drv.frame_idx,
        unique_digests.len(),
        drv.max_fuel,
        FUEL_PER_FRAME,
        (drv.max_fuel as f64 / FUEL_PER_FRAME as f64) * 100.0,
        drv.max_fuel_context
    );
}

#[test]
fn story_graph_integrity_and_clean_room_ip() {
    let story_node_count = STORY_RS.matches("StoryNode {").count();
    let field_log_count = STORY_RS.matches("FieldLog {").count();
    let photo_count = STORY_RS.matches("PhotoEntry {").count();
    let anomaly_count = STORY_RS.matches("AnomalyEntry {").count();
    let achievement_count = STORY_RS.matches("AchievementEntry {").count();

    assert_eq!(story_node_count, 67, "expected 67 story nodes");
    assert_eq!(field_log_count, 13, "expected 13 field logs");
    assert_eq!(photo_count, 7, "expected 7 photos");
    assert_eq!(anomaly_count, 12, "expected 12 anomalies");
    assert_eq!(achievement_count, 13, "expected 13 achievements");

    // Verify all 3 endings + NG+ node present
    for marker in [
        "flags::ENDING_BARGAIN_NADIA_LOST",
        "flags::ENDING_SACRIFICE_MAREN",
        "flags::ENDING_RELEASE_ALL_SAVED",
        "nodes::NG_PLUS_EXTRA_WARNING",
        "freq_tenths: 964",
        "freq_tenths: 927",
        "freq_tenths: 989",
        "freq_tenths: 1023",
        "freq_tenths: 1047",
    ] {
        assert!(
            STORY_RS.contains(marker),
            "missing expected story marker {marker}"
        );
    }

    // Strict clean-room IP check (lowercase substring scan against whole-word boundaries)
    let lower = STORY_RS.to_ascii_lowercase();
    for forbidden in [
        "oxenfree",
        "netflix",
        "night school",
        "edwards island",
        "clarissa",
        "jonas",
        "maggie adler",
        "kanaloa",
        "beacon beach",
    ] {
        assert!(
            !lower.contains(forbidden),
            "clean-room IP violation: found '{forbidden}' in story.rs"
        );
    }
}
