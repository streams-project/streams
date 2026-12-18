#![no_std]
#![deny(unsafe_code)]

//! Clean-room ABI v1 playable vertical/full build of *Signal at Breakwater Point*.

pub mod font;
pub mod render;
pub mod story;
pub mod textures;
pub mod types;
pub mod ui;
pub mod world;

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicU32, Ordering};

use story::{ANOMALIES, find_node};
use types::{
    Act, GameState, LocationId, NONE_FLAG, NONE_NODE, NUM_ACHIEVEMENTS, NUM_ANOMALIES, NUM_LOGS,
    NUM_PHOTOS, PIXELS, ScreenMode, WIDTH, achievements, flags, nodes, objectives,
};
use world::{HotspotKind, WORLD_W, hotspots_for, nearest_hotspot};

const BUTTON_UP: u32 = 1;
const BUTTON_DOWN: u32 = 2;
const BUTTON_LEFT: u32 = 4;
const BUTTON_RIGHT: u32 = 8;
const BUTTON_OK: u32 = 16;
const BUTTON_BACK: u32 = 32;

const STATE_WORDS: usize = 32;
static SCREEN: [AtomicU32; PIXELS] = [const { AtomicU32::new(0) }; PIXELS];
static STATE_MEM: [AtomicU32; STATE_WORDS] = [const { AtomicU32::new(0) }; STATE_WORDS];

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

impl GameState {
    const fn fresh(seed: u64) -> Self {
        let mixed = seed ^ 0xA5A5_5A5A_F0F0_0F0F;
        Self {
            seed,
            rng: if mixed == 0 { 1 } else { mixed },
            tick: 0,
            last_ms: 0,
            mode: ScreenMode::Title,
            act: Act::Prologue,
            location: LocationId::FoghornPlaza,
            player_x: 160,
            player_facing: 1,
            walk_frame: 0,
            toby_x: 136,
            cam_x: 0,
            cam_crane_y: 0,
            fade_alpha: 0,
            menu_idx: 0,
            return_mode: ScreenMode::MainMenu,
            active_node: NONE_NODE,
            node_timer: 0,
            choice_cursor: 0,
            radio_open: false,
            radio_freq: 900,
            radio_lock_ticks: 0,
            map_zoomed: false,
            gallery_cursor: 0,
            saving_ticks: 0,
            glitch_ticks: 0,
            loop_count: 0,
            flags: 0,
            objectives_done: 0,
            objectives_active: 1u16 << objectives::ARRIVE_COVE,
            logs_mask: 0,
            photos_mask: 0,
            anomalies_mask: 0,
            achievements_mask: 0,
            affinity: [0, 0, 0, 0],
            opt_subtitles: true,
            opt_music: 10,
            opt_sfx: 10,
            opt_vo: 10,
            prev_buttons: 0,
            jump_ticks: 0,
            has_save_progress: false,
            ending_id: 0,
            toast_kind: 0,
            toast_ticks: 0,
        }
    }

    fn save_words(&self) {
        let w: [u32; STATE_WORDS] = [
            self.seed as u32,
            (self.seed >> 32) as u32,
            self.rng as u32,
            (self.rng >> 32) as u32,
            self.tick,
            self.last_ms as u32,
            (self.last_ms >> 32) as u32,
            (self.mode as u32)
                | ((self.act as u32) << 8)
                | ((self.location as u32) << 16)
                | ((self.return_mode as u32) << 24),
            ((self.player_x as u16) as u32) | (((self.toby_x as u16) as u32) << 16),
            ((self.cam_x as u16) as u32) | (((self.cam_crane_y as u16) as u32) << 16),
            (self.player_facing as u8 as u32)
                | ((self.walk_frame as u32) << 8)
                | ((self.fade_alpha as u32) << 16)
                | ((self.menu_idx as u32) << 24),
            (self.active_node as u32) | ((self.node_timer as u32) << 16),
            (self.choice_cursor as u32)
                | ((self.radio_open as u32) << 8)
                | ((self.radio_freq as u32) << 16),
            (self.radio_lock_ticks as u32)
                | ((self.map_zoomed as u32) << 16)
                | ((self.gallery_cursor as u32) << 24),
            (self.saving_ticks as u32)
                | ((self.glitch_ticks as u32) << 16)
                | ((self.jump_ticks as u32) << 24),
            (self.loop_count as u32)
                | ((self.has_save_progress as u32) << 16)
                | ((self.ending_id as u32) << 24),
            self.flags as u32,
            (self.flags >> 32) as u32,
            (self.objectives_done as u32) | ((self.objectives_active as u32) << 16),
            (self.logs_mask as u32) | ((self.photos_mask as u32) << 16),
            (self.anomalies_mask as u32) | ((self.achievements_mask as u32) << 16),
            (self.affinity[0] as u8 as u32)
                | ((self.affinity[1] as u8 as u32) << 8)
                | ((self.affinity[2] as u8 as u32) << 16)
                | ((self.affinity[3] as u8 as u32) << 24),
            (self.opt_subtitles as u32)
                | ((self.opt_music as u32) << 8)
                | ((self.opt_sfx as u32) << 16)
                | ((self.opt_vo as u32) << 24),
            self.prev_buttons,
            (self.toast_kind as u32) | ((self.toast_ticks as u32) << 16),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        for (i, &val) in w.iter().enumerate() {
            STATE_MEM[i].store(val, Ordering::Relaxed);
        }
    }

    fn load_words() -> Self {
        let mut w = [0u32; STATE_WORDS];
        for (i, slot) in STATE_MEM.iter().enumerate() {
            w[i] = slot.load(Ordering::Relaxed);
        }
        Self {
            seed: (w[0] as u64) | ((w[1] as u64) << 32),
            rng: (w[2] as u64) | ((w[3] as u64) << 32),
            tick: w[4],
            last_ms: ((w[5] as u64) | ((w[6] as u64) << 32)) as i64,
            mode: ScreenMode::from_u8((w[7] & 0xFF) as u8),
            act: Act::from_u8(((w[7] >> 8) & 0xFF) as u8),
            location: LocationId::from_u8(((w[7] >> 16) & 0xFF) as u8),
            return_mode: ScreenMode::from_u8(((w[7] >> 24) & 0xFF) as u8),
            player_x: (w[8] & 0xFFFF) as u16 as i16,
            toby_x: ((w[8] >> 16) & 0xFFFF) as u16 as i16,
            cam_x: (w[9] & 0xFFFF) as u16 as i16,
            cam_crane_y: ((w[9] >> 16) & 0xFFFF) as u16 as i16,
            player_facing: (w[10] & 0xFF) as u8 as i8,
            walk_frame: ((w[10] >> 8) & 0xFF) as u8,
            fade_alpha: ((w[10] >> 16) & 0xFF) as u8,
            menu_idx: ((w[10] >> 24) & 0xFF) as u8,
            active_node: (w[11] & 0xFFFF) as u16,
            node_timer: ((w[11] >> 16) & 0xFFFF) as u16,
            choice_cursor: (w[12] & 0xFF) as u8,
            radio_open: ((w[12] >> 8) & 0xFF) != 0,
            radio_freq: ((w[12] >> 16) & 0xFFFF) as u16,
            radio_lock_ticks: (w[13] & 0xFFFF) as u16,
            map_zoomed: ((w[13] >> 16) & 0xFF) != 0,
            gallery_cursor: ((w[13] >> 24) & 0xFF) as u8,
            saving_ticks: (w[14] & 0xFFFF) as u16,
            glitch_ticks: ((w[14] >> 16) & 0xFF) as u8,
            jump_ticks: ((w[14] >> 24) & 0xFF) as u8,
            loop_count: (w[15] & 0xFFFF) as u16,
            has_save_progress: ((w[15] >> 16) & 0xFF) != 0,
            ending_id: ((w[15] >> 24) & 0xFF) as u8,
            flags: (w[16] as u64) | ((w[17] as u64) << 32),
            objectives_done: (w[18] & 0xFFFF) as u16,
            objectives_active: ((w[18] >> 16) & 0xFFFF) as u16,
            logs_mask: (w[19] & 0xFFFF) as u16,
            photos_mask: ((w[19] >> 16) & 0xFF) as u8,
            anomalies_mask: (w[20] & 0xFFFF) as u16,
            achievements_mask: ((w[20] >> 16) & 0xFFFF) as u16,
            affinity: [
                (w[21] & 0xFF) as u8 as i8,
                ((w[21] >> 8) & 0xFF) as u8 as i8,
                ((w[21] >> 16) & 0xFF) as u8 as i8,
                ((w[21] >> 24) & 0xFF) as u8 as i8,
            ],
            opt_subtitles: (w[22] & 0xFF) != 0,
            opt_music: ((w[22] >> 8) & 0xFF) as u8,
            opt_sfx: ((w[22] >> 16) & 0xFF) as u8,
            opt_vo: ((w[22] >> 24) & 0xFF) as u8,
            prev_buttons: w[23],
            toast_kind: (w[24] & 0xFF) as u8,
            toast_ticks: ((w[24] >> 16) & 0xFFFF) as u16,
        }
    }

    fn set_flag(&mut self, bit: u16) {
        if bit < 64 {
            self.flags |= 1u64 << bit;
        }
    }

    fn has_flag(&self, bit: u16) -> bool {
        bit < 64 && (self.flags & (1u64 << bit)) != 0
    }

    fn unlock_achievement(&mut self, id: u8) {
        if (id as usize) < NUM_ACHIEVEMENTS {
            let bit = 1u16 << id;
            if (self.achievements_mask & bit) == 0 {
                self.achievements_mask |= bit;
                self.toast_kind = 4;
                self.toast_ticks = 140;
            }
        }
    }

    fn start_node(&mut self, node_id: u16) {
        if let Some(n) = find_node(node_id) {
            self.active_node = n.id;
            self.node_timer = n.duration_ticks.max(30);
            self.choice_cursor = 0;
        } else {
            self.active_node = NONE_NODE;
            self.node_timer = 0;
        }
    }

    fn check_act2_vault_unlock(&mut self) {
        if self.has_flag(flags::THEO_RESCUED) && self.has_flag(flags::NADIA_RESOLVED) {
            self.set_flag(flags::VAULT_UNLOCKED);
            self.objectives_active |= 1u16 << objectives::DESCEND_VAULT;
        }
    }

    fn apply_node_finish(&mut self, n: &crate::types::StoryNode) {
        if n.finish_flag != NONE_FLAG {
            self.set_flag(n.finish_flag);
        }
        if let Some(a) = n.finish_act {
            self.act = a;
        }
        if let Some(p) = n.finish_photo
            && (p as usize) < NUM_PHOTOS
        {
            self.photos_mask |= 1u8 << p;
            if self.photos_mask.count_ones() >= NUM_PHOTOS as u32 {
                self.unlock_achievement(achievements::ALL_SNAPSHOTS);
            }
        }
        if let Some(ach) = n.finish_achievement {
            self.unlock_achievement(ach);
        }
        if let Some(obj) = n.finish_done_obj {
            self.objectives_done |= 1u16 << obj;
            self.objectives_active &= !(1u16 << obj);
        }
        if let Some(obj) = n.finish_next_obj {
            self.objectives_active |= 1u16 << obj;
        }
        self.check_act2_vault_unlock();
        if let Some((loc, sx)) = n.finish_warp {
            self.warp_to(loc, sx);
        }
        if n.triggers_epilogue {
            self.ending_id = if self.has_flag(flags::ENDING_RELEASE_ALL_SAVED) {
                3
            } else if self.has_flag(flags::ENDING_SACRIFICE_MAREN) {
                2
            } else {
                1
            };
            self.mode = ScreenMode::Epilogue;
            self.active_node = NONE_NODE;
        }
    }

    fn warp_to(&mut self, loc: LocationId, sx: i16) {
        self.location = loc;
        self.player_x = sx.clamp(24, WORLD_W as i16 - 24);
        self.toby_x = (self.player_x - 22).clamp(20, WORLD_W as i16 - 20);
        self.cam_x = (self.player_x - 160).clamp(0, (WORLD_W - WIDTH) as i16);
        self.radio_open = false;

        // First-arrival narrative triggers
        if loc == LocationId::SeaCaves
            && !self.has_flag(flags::RIFT_OPENED)
            && self.active_node == NONE_NODE
        {
            self.act = Act::Act1Caves;
            self.objectives_done |= 1u16 << objectives::ARRIVE_COVE;
            self.objectives_active &= !(1u16 << objectives::ARRIVE_COVE);
            self.objectives_active |= 1u16 << objectives::TUNE_SEA_CAVES;
            self.start_node(nodes::ACT1_CAVES_INTRO);
        } else if loc == LocationId::FoghornPlaza
            && self.has_flag(flags::RIFT_OPENED)
            && !self.has_flag(flags::CRANE_INTRO_SEEN)
        {
            self.set_flag(flags::CRANE_INTRO_SEEN);
            self.act = Act::Act2Island;
            self.objectives_done |= 1u16 << objectives::TUNE_SEA_CAVES;
            self.objectives_active &= !(1u16 << objectives::TUNE_SEA_CAVES);
            self.objectives_active |=
                (1u16 << objectives::FIND_THEO) | (1u16 << objectives::FIND_NADIA);
            self.start_node(nodes::ACT2_PLAZA_ARRIVAL);
        } else if loc == LocationId::RelayViaduct
            && !self.has_flag(flags::MET_NADIA_CALL)
            && self.active_node == NONE_NODE
        {
            self.objectives_done |= 1u16 << objectives::CROSS_VIADUCT;
            self.start_node(nodes::ACT2_VIADUCT_NADIA_CALL);
        } else if loc == LocationId::SignalTower
            && !self.has_flag(flags::THEO_RESCUED)
            && self.active_node == NONE_NODE
        {
            self.start_node(nodes::ACT2_TOWER_THEO_START);
        } else if loc == LocationId::BreakwaterBunker
            && !self.has_flag(flags::NADIA_RESOLVED)
            && self.active_node == NONE_NODE
        {
            self.start_node(nodes::ACT2_BUNKER_NADIA_START);
        } else if loc == LocationId::KeepersVault && self.active_node == NONE_NODE {
            self.act = Act::Act3Vault;
            self.objectives_done |= 1u16 << objectives::DESCEND_VAULT;
            self.objectives_active &= !(1u16 << objectives::DESCEND_VAULT);
            self.objectives_active |= 1u16 << objectives::RELEASE_MERIDIAN;
            self.start_node(nodes::ACT3_VAULT_CLIMAX);
        }
    }

    fn begin_new_campaign(&mut self, keep_meta: bool) {
        let saved_loop = if keep_meta { self.loop_count } else { 0 };
        let saved_ach = if keep_meta { self.achievements_mask } else { 0 };
        let subs = self.opt_subtitles;
        let m = self.opt_music;
        let s = self.opt_sfx;
        let v = self.opt_vo;
        *self = Self::fresh(self.seed);
        self.loop_count = saved_loop;
        self.achievements_mask = saved_ach;
        if saved_loop >= 1 {
            self.set_flag(flags::LOOP_WARNED_SELF);
        }
        self.opt_subtitles = subs;
        self.opt_music = m;
        self.opt_sfx = s;
        self.opt_vo = v;
        self.has_save_progress = true;
        self.mode = ScreenMode::Playing;
        self.act = Act::Prologue;
        self.location = LocationId::FerryCove;
        self.player_x = 86;
        self.toby_x = 62;
        self.cam_x = 0;
        self.cam_crane_y = 48;
        self.start_node(nodes::PROLOGUE_START);
    }

    fn step(&mut self, now_ms: i64, buttons: u32) {
        self.last_ms = now_ms;
        self.tick = self.tick.wrapping_add(1);
        let just = buttons & !self.prev_buttons;

        if self.saving_ticks > 0 {
            self.saving_ticks -= 1;
        }
        if self.glitch_ticks > 0 {
            self.glitch_ticks -= 1;
        }
        if self.toast_ticks > 0 {
            self.toast_ticks -= 1;
        }

        match self.mode {
            ScreenMode::Title => {
                if (just & BUTTON_OK) != 0 {
                    self.mode = ScreenMode::MainMenu;
                    self.menu_idx = 0;
                }
            }
            ScreenMode::MainMenu => {
                let count = if self.has_save_progress { 3 } else { 2 };
                if (just & BUTTON_UP) != 0 {
                    self.menu_idx = if self.menu_idx == 0 {
                        count - 1
                    } else {
                        self.menu_idx - 1
                    };
                } else if (just & BUTTON_DOWN) != 0 {
                    self.menu_idx = (self.menu_idx + 1) % count;
                } else if (just & BUTTON_OK) != 0 {
                    if self.menu_idx == 0 {
                        if self.has_save_progress {
                            self.mode = ScreenMode::Playing;
                            self.cam_crane_y = 28;
                        } else {
                            self.begin_new_campaign(true);
                        }
                    } else if self.has_save_progress && self.menu_idx == 1 {
                        self.begin_new_campaign(true);
                    } else {
                        self.return_mode = ScreenMode::MainMenu;
                        self.mode = ScreenMode::Options;
                        self.menu_idx = 0;
                    }
                }
            }
            ScreenMode::Options => {
                if (just & BUTTON_UP) != 0 {
                    self.menu_idx = if self.menu_idx == 0 {
                        4
                    } else {
                        self.menu_idx - 1
                    };
                } else if (just & BUTTON_DOWN) != 0 {
                    self.menu_idx = (self.menu_idx + 1) % 5;
                } else if (just & BUTTON_BACK) != 0
                    || ((just & BUTTON_OK) != 0 && self.menu_idx == 4)
                {
                    self.saving_ticks = 90;
                    self.mode = self.return_mode;
                    self.menu_idx = 0;
                } else if self.menu_idx == 0
                    && (just & (BUTTON_OK | BUTTON_LEFT | BUTTON_RIGHT)) != 0
                {
                    self.opt_subtitles = !self.opt_subtitles;
                } else if (1..=3).contains(&self.menu_idx) {
                    let delta: i8 = if (just & BUTTON_LEFT) != 0 {
                        -1
                    } else if (just & BUTTON_RIGHT) != 0 {
                        1
                    } else {
                        0
                    };
                    if delta != 0 {
                        let slot = match self.menu_idx {
                            1 => &mut self.opt_music,
                            2 => &mut self.opt_sfx,
                            _ => &mut self.opt_vo,
                        };
                        *slot = ((*slot as i8) + delta).clamp(0, 10) as u8;
                    }
                }
            }
            ScreenMode::Playing => {
                self.step_playing(buttons, just);
            }
            ScreenMode::PauseMap => {
                if (just & (BUTTON_LEFT | BUTTON_RIGHT)) != 0 {
                    self.map_zoomed = !self.map_zoomed;
                } else if (just & BUTTON_BACK) != 0 {
                    if self.map_zoomed {
                        self.map_zoomed = false;
                    } else {
                        self.mode = ScreenMode::Playing;
                    }
                } else if !self.map_zoomed {
                    if (just & BUTTON_UP) != 0 {
                        self.menu_idx = if self.menu_idx == 0 {
                            5
                        } else {
                            self.menu_idx - 1
                        };
                    } else if (just & BUTTON_DOWN) != 0 {
                        self.menu_idx = (self.menu_idx + 1) % 6;
                    } else if (just & BUTTON_OK) != 0 {
                        match self.menu_idx {
                            0 => self.mode = ScreenMode::Playing,
                            1 => {
                                self.gallery_cursor = 0;
                                self.mode = ScreenMode::PauseLogs;
                            }
                            2 => {
                                self.gallery_cursor = 0;
                                self.mode = ScreenMode::PausePhotos;
                            }
                            3 => {
                                self.gallery_cursor = 0;
                                self.mode = ScreenMode::PauseAchievements;
                            }
                            4 => {
                                self.return_mode = ScreenMode::PauseMap;
                                self.menu_idx = 0;
                                self.mode = ScreenMode::Options;
                            }
                            _ => {
                                self.menu_idx = 1; // Default CANCEL
                                self.mode = ScreenMode::QuitConfirm;
                            }
                        }
                    }
                }
            }
            ScreenMode::PauseLogs | ScreenMode::PausePhotos | ScreenMode::PauseAchievements => {
                let cap = match self.mode {
                    ScreenMode::PauseLogs => NUM_LOGS as u8,
                    ScreenMode::PausePhotos => NUM_PHOTOS as u8,
                    _ => NUM_ACHIEVEMENTS as u8,
                };
                let cols = if self.mode == ScreenMode::PauseAchievements {
                    5
                } else {
                    3
                };
                if (just & BUTTON_BACK) != 0 {
                    self.mode = ScreenMode::PauseMap;
                } else if (just & BUTTON_RIGHT) != 0 {
                    self.gallery_cursor = (self.gallery_cursor + 1) % cap;
                } else if (just & BUTTON_LEFT) != 0 {
                    self.gallery_cursor = if self.gallery_cursor == 0 {
                        cap - 1
                    } else {
                        self.gallery_cursor - 1
                    };
                } else if (just & BUTTON_DOWN) != 0 {
                    self.gallery_cursor = (self.gallery_cursor + cols).min(cap - 1);
                } else if (just & BUTTON_UP) != 0 {
                    self.gallery_cursor = self.gallery_cursor.saturating_sub(cols);
                }
            }
            ScreenMode::QuitConfirm => {
                if (just & (BUTTON_LEFT | BUTTON_RIGHT | BUTTON_UP | BUTTON_DOWN)) != 0 {
                    self.menu_idx ^= 1;
                } else if (just & BUTTON_BACK) != 0
                    || ((just & BUTTON_OK) != 0 && self.menu_idx == 1)
                {
                    self.mode = ScreenMode::PauseMap;
                    self.menu_idx = 5;
                } else if (just & BUTTON_OK) != 0 && self.menu_idx == 0 {
                    self.saving_ticks = 90;
                    self.mode = ScreenMode::Title;
                    self.location = LocationId::FoghornPlaza;
                    self.player_x = 240;
                    self.cam_x = 80;
                }
            }
            ScreenMode::Epilogue => {
                if (just & (BUTTON_OK | BUTTON_BACK)) != 0 {
                    self.mode = ScreenMode::LoopTwist;
                }
            }
            ScreenMode::LoopTwist => {
                if (just & BUTTON_OK) != 0 {
                    self.loop_count = self.loop_count.saturating_add(1);
                    self.unlock_achievement(achievements::BREAK_THE_LOOP);
                    self.begin_new_campaign(true);
                } else if (just & BUTTON_BACK) != 0 {
                    self.loop_count = self.loop_count.saturating_add(1);
                    self.mode = ScreenMode::Title;
                    self.location = LocationId::FoghornPlaza;
                }
            }
        }

        self.prev_buttons = buttons;
    }

    fn step_playing(&mut self, buttons: u32, just: u32) {
        if self.cam_crane_y > 0 {
            self.cam_crane_y -= 1;
        }

        // Chasm jump arc physics (direction latched in `player_facing` at launch; LEFT/RIGHT ignored)
        if self.jump_ticks > 0 {
            self.jump_ticks -= 1;
            let target = if self.player_facing >= 0 { 198 } else { 122 };
            let dir = if self.player_facing >= 0 { 4 } else { -4 };
            self.player_x = if self.jump_ticks == 0 {
                target
            } else if dir > 0 {
                (self.player_x + dir).min(target)
            } else {
                (self.player_x + dir).max(target)
            };
            self.toby_x = (self.player_x - dir.signum() * 18).clamp(20, WORLD_W as i16 - 20);
            self.cam_x = 0;
            if self.jump_ticks == 0 {
                let first = !self.has_flag(flags::CHASM_JUMPED);
                self.set_flag(flags::CHASM_JUMPED);
                self.unlock_achievement(achievements::LEAP_OF_FAITH);
                self.photos_mask |= 1u8 << 4;
                if first && self.active_node == NONE_NODE {
                    self.start_node(nodes::ACT2_PINE_CHASM_AFTER);
                }
            }
            return;
        }

        // Active story dialogue advancement
        let mut ok_consumed = false;
        if self.active_node != NONE_NODE {
            ok_consumed = (just & BUTTON_OK) != 0;
            if let Some(node) = find_node(self.active_node) {
                if let Some(choices) = node.choices {
                    if (just & BUTTON_UP) != 0 {
                        self.choice_cursor = if self.choice_cursor == 0 {
                            2
                        } else {
                            self.choice_cursor - 1
                        };
                    } else if (just & BUTTON_DOWN) != 0 {
                        self.choice_cursor = (self.choice_cursor + 1) % 3;
                    } else if (just & BUTTON_OK) != 0 {
                        let ch = choices[self.choice_cursor as usize];
                        for i in 0..4 {
                            self.affinity[i] = self.affinity[i].saturating_add(ch.rel_delta[i]);
                        }
                        if ch.set_flag != NONE_FLAG {
                            self.set_flag(ch.set_flag);
                        }
                        if let Some(obj) = ch.done_objective {
                            self.objectives_done |= 1u16 << obj;
                            self.objectives_active &= !(1u16 << obj);
                        }
                        if let Some(obj) = ch.next_objective {
                            self.objectives_active |= 1u16 << obj;
                        }
                        if let Some(ach) = ch.achievement {
                            self.unlock_achievement(ach);
                        }
                        self.active_node = NONE_NODE;
                        self.node_timer = 0;
                        self.apply_node_finish(node);
                        if self.mode == ScreenMode::Playing && ch.next_node != NONE_NODE {
                            self.start_node(ch.next_node);
                        }
                        return;
                    }
                } else if (just & BUTTON_OK) != 0 && self.node_timer > 12 {
                    self.node_timer = 1;
                }

                if self.node_timer > 1 {
                    self.node_timer -= 1;
                } else {
                    // Timeout (or natural silence choice!)
                    if node.choices.is_some() {
                        if !self.has_flag(flags::SILENCE_STREAK_1) {
                            self.set_flag(flags::SILENCE_STREAK_1);
                        } else if !self.has_flag(flags::SILENCE_STREAK_2) {
                            self.set_flag(flags::SILENCE_STREAK_2);
                        } else {
                            self.set_flag(flags::SILENCE_STREAK_3);
                            self.unlock_achievement(achievements::QUIET_LISTENER);
                        }
                    }
                    self.active_node = NONE_NODE;
                    self.node_timer = 0;
                    self.apply_node_finish(node);
                    if self.mode == ScreenMode::Playing && node.next_or_silence != NONE_NODE {
                        self.start_node(node.next_or_silence);
                    }
                }
            } else {
                self.active_node = NONE_NODE;
            }
        }

        // Radio open mode (frequency dial)
        if self.radio_open {
            if (just & BUTTON_BACK) != 0 {
                self.radio_open = false;
                return;
            }
            if (buttons & BUTTON_LEFT) != 0 && (self.tick & 1) == 0 {
                self.radio_freq = (self.radio_freq.saturating_sub(1)).max(880);
            }
            if (buttons & BUTTON_RIGHT) != 0 && (self.tick & 1) == 0 {
                self.radio_freq = (self.radio_freq + 1).min(1080);
            }
            if (just & BUTTON_UP) != 0 {
                self.radio_freq = (self.radio_freq + 5).min(1080);
            } else if (just & BUTTON_DOWN) != 0 {
                self.radio_freq = (self.radio_freq.saturating_sub(5)).max(880);
            }

            if (just & BUTTON_OK) != 0
                && let Some(anom) = ANOMALIES.iter().find(|a| {
                    a.location == self.location
                        && (!a.ng_plus_only || self.loop_count >= 1)
                        && (a.freq_tenths as i32 - self.radio_freq as i32).abs() <= 2
                })
            {
                self.anomalies_mask |= 1u16 << anom.id;
                self.glitch_ticks = 14;
                self.toast_kind = 3;
                self.toast_ticks = 130;
                if self.anomalies_mask.count_ones() >= NUM_ANOMALIES as u32 {
                    self.unlock_achievement(achievements::STATIC_HUNTER);
                }
                // Story resonance triggers!
                self.radio_open = false;
                match anom.freq_tenths {
                    964 if self.location == LocationId::SeaCaves
                        && !self.has_flag(flags::RIFT_OPENED) =>
                    {
                        self.set_flag(flags::RIFT_OPENED);
                        self.unlock_achievement(achievements::RIFT_OPENED);
                        self.start_node(nodes::ACT1_RIFT_OPENED);
                    }
                    927 if self.location == LocationId::SignalTower
                        && !self.has_flag(flags::THEO_RESCUED) =>
                    {
                        self.set_flag(flags::THEO_RESCUED);
                        self.unlock_achievement(achievements::THEO_RESCUED);
                        self.start_node(nodes::ACT2_TOWER_THEO_RESCUED);
                    }
                    989 if self.location == LocationId::BreakwaterBunker
                        && !self.has_flag(flags::NADIA_RESOLVED) =>
                    {
                        self.set_flag(flags::NADIA_RESOLVED);
                        self.unlock_achievement(achievements::NADIA_RESOLVED);
                        self.start_node(nodes::ACT2_BUNKER_MERIDIAN_CONFRONT);
                    }
                    1023 if self.location == LocationId::KeepersVault => {
                        self.set_flag(flags::ENDING_RELEASE_ALL_SAVED);
                        self.unlock_achievement(achievements::MERIDIAN_FREED);
                        self.start_node(nodes::ACT3_COUNTER_FREQ_RELEASE);
                    }
                    1047 if self.loop_count >= 1 => {
                        self.set_flag(flags::LOOP_WARNED_SELF);
                        self.start_node(nodes::NG_PLUS_EXTRA_WARNING);
                    }
                    _ => {}
                }
            }
            return;
        }

        // Open Pause Map or Radio when dialogue isn't blocking input
        if (just & BUTTON_BACK) != 0 {
            self.mode = ScreenMode::PauseMap;
            self.menu_idx = 0;
            self.map_zoomed = false;
            return;
        }
        if self.active_node == NONE_NODE && (just & BUTTON_UP) != 0 {
            self.radio_open = true;
            return;
        }

        // Free 2.5D walk left/right (also allowed during dialogue!)
        let mut moved = false;
        if (buttons & BUTTON_LEFT) != 0 {
            let nx = self.player_x - 2;
            let blocked = self.location == LocationId::PineRidge && (132..=188).contains(&nx);
            if !blocked {
                self.player_x = nx.max(20);
                self.player_facing = -1;
                moved = true;
            }
        }
        if (buttons & BUTTON_RIGHT) != 0 {
            let nx = self.player_x + 2;
            let blocked = self.location == LocationId::PineRidge && (132..=188).contains(&nx);
            if !blocked {
                self.player_x = nx.min((WORLD_W - 20) as i16);
                self.player_facing = 1;
                moved = true;
            }
        }
        if moved {
            self.walk_frame = self.walk_frame.wrapping_add(1);
        } else {
            self.walk_frame = 0;
        }

        // Smooth companion Toby follow
        let target_toby =
            (self.player_x - (self.player_facing as i16) * 24).clamp(20, (WORLD_W - 20) as i16);
        if self.toby_x < target_toby - 1 {
            self.toby_x += 2;
        } else if self.toby_x > target_toby + 1 {
            self.toby_x -= 2;
        }
        self.cam_x = (self.player_x - 160).clamp(0, (WORLD_W - WIDTH) as i16);

        // Interact with nearest hotspot (`OK`) when no choice dialogue is open
        if self.active_node == NONE_NODE && (just & BUTTON_OK) != 0 && !ok_consumed {
            if let Some(h) = nearest_hotspot(self.location, self.player_x, self.flags) {
                match h.kind {
                    HotspotKind::Path { target, spawn_x }
                    | HotspotKind::Door { target, spawn_x } => {
                        self.warp_to(target, spawn_x);
                    }
                    HotspotKind::Jump { .. } => {
                        self.player_facing = if self.player_x < 160 { 1 } else { -1 };
                        self.jump_ticks = 22;
                    }
                    HotspotKind::Talk { node_id } => {
                        self.start_node(node_id);
                    }
                    HotspotKind::Log { log_id } => {
                        if (log_id as usize) < NUM_LOGS {
                            self.logs_mask |= 1u16 << log_id;
                            self.toast_kind = 1;
                            self.toast_ticks = 120;
                            let count = self.logs_mask.count_ones();
                            if count >= 4 {
                                self.set_flag(flags::CLARA_CLUE_FOUND);
                                self.unlock_achievement(achievements::VANCE_ARCHIVE_1);
                            }
                            if count >= 8 {
                                self.unlock_achievement(achievements::VANCE_ARCHIVE_2);
                            }
                            if count >= NUM_LOGS as u32 {
                                self.unlock_achievement(achievements::VANCE_ARCHIVE_3);
                            }
                        }
                    }
                    HotspotKind::Photo { photo_id } => {
                        if (photo_id as usize) < NUM_PHOTOS {
                            self.photos_mask |= 1u8 << photo_id;
                            self.toast_kind = 2;
                            self.toast_ticks = 120;
                            if self.photos_mask.count_ones() >= NUM_PHOTOS as u32 {
                                self.unlock_achievement(achievements::ALL_SNAPSHOTS);
                            }
                        }
                    }
                }
            } else {
                // Check if standing near a locked Vault door for helpful feedback
                for h in hotspots_for(self.location) {
                    if h.requires_flag != NONE_FLAG
                        && !self.has_flag(h.requires_flag)
                        && (self.player_x - h.x).abs() <= h.radius
                    {
                        self.toast_kind = 5;
                        self.toast_ticks = 100;
                    }
                }
            }
        }
    }

    fn render(&self, buf: &font::FrameBuf) {
        match self.mode {
            ScreenMode::Title => {
                render::draw_world(buf, self);
                ui::draw_title(buf, self);
            }
            ScreenMode::MainMenu => {
                render::draw_world(buf, self);
                ui::draw_main_menu(buf, self);
            }
            ScreenMode::Options => {
                render::draw_world(buf, self);
                ui::draw_options(buf, self);
            }
            ScreenMode::Playing => {
                render::draw_world(buf, self);
                render::draw_gameplay_hud(buf, self);
            }
            ScreenMode::PauseMap => {
                ui::draw_pause_map(buf, self);
            }
            ScreenMode::PauseLogs => {
                ui::draw_pause_logs(buf, self);
            }
            ScreenMode::PausePhotos => {
                ui::draw_pause_photos(buf, self);
            }
            ScreenMode::PauseAchievements => {
                ui::draw_pause_achievements(buf, self);
            }
            ScreenMode::QuitConfirm => {
                render::draw_world(buf, self);
                ui::draw_quit_confirm(buf, self);
            }
            ScreenMode::Epilogue => {
                ui::draw_epilogue(buf, self);
            }
            ScreenMode::LoopTwist => {
                ui::draw_loop_twist(buf, self);
            }
        }
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_abi() -> i32 {
    1
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_init(seed: i64) {
    let state = GameState::fresh(seed as u64);
    state.save_words();
    state.render(&SCREEN);
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_frame(now_ms: i64, buttons: i32) {
    let mut state = GameState::load_words();
    state.step(now_ms, buttons as u32);
    state.save_words();
    state.render(&SCREEN);
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_screen() -> i32 {
    SCREEN.as_ptr() as i32
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_save_ptr() -> i32 {
    STATE_MEM.as_ptr() as i32
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn game_save_len() -> i32 {
    (STATE_WORDS * 4) as i32
}
