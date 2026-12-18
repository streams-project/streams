#![forbid(unsafe_code)]

//! Clean-room data types and shared contract for *Signal at Breakwater Point*.

pub const WIDTH: i32 = 320;
pub const HEIGHT: i32 = 180;
pub const PIXELS: usize = (WIDTH as usize) * (HEIGHT as usize);

pub const NUM_LOCATIONS: usize = 8;
pub const NUM_LOGS: usize = 13;
pub const NUM_PHOTOS: usize = 7;
pub const NUM_ANOMALIES: usize = 12;
pub const NUM_ACHIEVEMENTS: usize = 13;
pub const NUM_OBJECTIVES: usize = 7;

pub const NONE_NODE: u16 = u16::MAX;
pub const NONE_FLAG: u16 = u16::MAX;

/// Story act progression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Act {
    Prologue = 0,
    Act1Caves = 1,
    Act2Island = 2,
    Flashback = 3,
    Act3Vault = 4,
    Epilogue = 5,
}

impl Act {
    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Prologue,
            1 => Self::Act1Caves,
            2 => Self::Act2Island,
            3 => Self::Flashback,
            4 => Self::Act3Vault,
            _ => Self::Epilogue,
        }
    }
}

/// Top-level game UI/simulation state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ScreenMode {
    Title = 0,
    MainMenu = 1,
    Options = 2,
    Playing = 3,
    PauseMap = 4,
    PauseLogs = 5,
    PausePhotos = 6,
    PauseAchievements = 7,
    QuitConfirm = 8,
    Epilogue = 9,
    LoopTwist = 10,
}

impl ScreenMode {
    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Title,
            1 => Self::MainMenu,
            2 => Self::Options,
            3 => Self::Playing,
            4 => Self::PauseMap,
            5 => Self::PauseLogs,
            6 => Self::PausePhotos,
            7 => Self::PauseAchievements,
            8 => Self::QuitConfirm,
            9 => Self::Epilogue,
            _ => Self::LoopTwist,
        }
    }
}

/// Eight handcrafted 2.5D locations around Breakwater Point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LocationId {
    FerryCove = 0,
    SeaCaves = 1,
    FoghornPlaza = 2,
    RelayViaduct = 3,
    PineRidge = 4,
    SignalTower = 5,
    BreakwaterBunker = 6,
    KeepersVault = 7,
}

impl LocationId {
    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::FerryCove,
            1 => Self::SeaCaves,
            2 => Self::FoghornPlaza,
            3 => Self::RelayViaduct,
            4 => Self::PineRidge,
            5 => Self::SignalTower,
            6 => Self::BreakwaterBunker,
            _ => Self::KeepersVault,
        }
    }

    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::FerryCove => "FERRY COVE",
            Self::SeaCaves => "SEA CAVES",
            Self::FoghornPlaza => "FOGHORN PLAZA",
            Self::RelayViaduct => "RELAY VIADUCT",
            Self::PineRidge => "PINE RIDGE",
            Self::SignalTower => "SIGNAL TOWER",
            Self::BreakwaterBunker => "BUNKER HALL",
            Self::KeepersVault => "KEEPERS VAULT",
        }
    }
}

/// Dialogue speakers with distinct signature palette colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Speaker {
    Maren = 0,
    Toby = 1,
    Theo = 2,
    Nadia = 3,
    Iris = 4,
    Callum = 5,
    Clara = 6,
    Meridian = 7,
    Narrator = 8,
}

impl Speaker {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Maren => "MAREN",
            Self::Toby => "TOBY",
            Self::Theo => "THEO",
            Self::Nadia => "NADIA",
            Self::Iris => "IRIS",
            Self::Callum => "CALLUM",
            Self::Clara => "VANCE",
            Self::Meridian => "MERIDIAN",
            Self::Narrator => "RADIO",
        }
    }

    /// Signature RGBA8888 (little-endian `u32`) color per character.
    #[must_use]
    pub const fn color(self) -> u32 {
        match self {
            Self::Maren => u32::from_le_bytes([0x3E, 0xC6, 0xD8, 0xFF]),
            Self::Toby => u32::from_le_bytes([0x60, 0xB0, 0x5B, 0xFF]),
            Self::Theo => u32::from_le_bytes([0xE2, 0xB4, 0x48, 0xFF]),
            Self::Nadia => u32::from_le_bytes([0xE0, 0x2E, 0x24, 0xFF]),
            Self::Iris => u32::from_le_bytes([0xB7, 0x84, 0xE8, 0xFF]),
            Self::Callum => u32::from_le_bytes([0xE8, 0xE8, 0xE6, 0xFF]),
            Self::Clara => u32::from_le_bytes([0xD4, 0xD2, 0x58, 0xFF]),
            Self::Meridian => u32::from_le_bytes([0xFF, 0xFF, 0xFF, 0xFF]),
            Self::Narrator => u32::from_le_bytes([0xC5, 0xC6, 0xC4, 0xFF]),
        }
    }
}

/// Emotional tint for non-pausing 3-choice dialogue bubbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ChoiceTone {
    /// Olive fill `#4A5E35`, chartreuse text `#D4E059` (blunt / guarded / defiant)
    Olive = 0,
    /// Slate-blue fill `#3B3C4E`, crisp white text (curious / analytical / questioning)
    Slate = 1,
    /// Warm brown fill `#5C4734`, warm cream text (empathetic / reassuring / earnest)
    Brown = 2,
}

/// Bitflag indices tracked across a loop (`flags: u64`, indices `0..64`).
pub mod flags {
    pub const RIFT_OPENED: u16 = 0;
    pub const MET_NADIA_CALL: u16 = 1;
    pub const CHASM_JUMPED: u16 = 2;
    pub const THEO_RESCUED: u16 = 3;
    pub const NADIA_RESOLVED: u16 = 4;
    pub const FLASHBACK_DONE: u16 = 5;
    pub const CALLUM_SAVED: u16 = 6;
    pub const CLARA_CLUE_FOUND: u16 = 7;
    pub const ENDING_BARGAIN_NADIA_LOST: u16 = 8;
    pub const ENDING_SACRIFICE_MAREN: u16 = 9;
    pub const ENDING_RELEASE_ALL_SAVED: u16 = 10;
    pub const LOOP_WARNED_SELF: u16 = 11;
    pub const SILENCE_STREAK_1: u16 = 12;
    pub const SILENCE_STREAK_2: u16 = 13;
    pub const SILENCE_STREAK_3: u16 = 14;
    pub const MAREN_CALM_TONE: u16 = 15;
    pub const VAULT_UNLOCKED: u16 = 16;
    pub const PROLOGUE_DONE: u16 = 17;
    pub const CRANE_INTRO_SEEN: u16 = 18;
}

/// Canonical `StoryNode.id` entry points invoked by `world.rs` and `lib.rs`.
pub mod nodes {
    pub const PROLOGUE_START: u16 = 0;
    pub const ACT1_CAVES_INTRO: u16 = 10;
    pub const ACT1_RIFT_OPENED: u16 = 14;
    pub const ACT2_PLAZA_ARRIVAL: u16 = 20;
    pub const ACT2_VIADUCT_NADIA_CALL: u16 = 22;
    pub const ACT2_PINE_CHASM_AFTER: u16 = 30;
    pub const ACT2_TOWER_THEO_START: u16 = 32;
    pub const ACT2_TOWER_THEO_RESCUED: u16 = 36;
    pub const ACT2_BUNKER_NADIA_START: u16 = 40;
    pub const ACT2_BUNKER_MERIDIAN_CONFRONT: u16 = 44;
    pub const FLASHBACK_CALLUM_START: u16 = 50;
    pub const ACT3_VAULT_CLIMAX: u16 = 60;
    pub const ACT3_COUNTER_FREQ_RELEASE: u16 = 68;
    pub const NG_PLUS_EXTRA_WARNING: u16 = 72;
}

/// Bitindices for the Breakwater Map objective checklist (`0..7`).
pub mod objectives {
    pub const ARRIVE_COVE: u8 = 0;
    pub const TUNE_SEA_CAVES: u8 = 1;
    pub const CROSS_VIADUCT: u8 = 2;
    pub const FIND_THEO: u8 = 3;
    pub const FIND_NADIA: u8 = 4;
    pub const DESCEND_VAULT: u8 = 5;
    pub const RELEASE_MERIDIAN: u8 = 6;
}

/// One selectable bubble option during non-pausing 3-choice dialogue.
#[derive(Clone, Copy, Debug)]
pub struct DialogueChoice {
    pub label: &'static str,
    pub tone: ChoiceTone,
    pub next_node: u16,
    /// Delta applied to `[toby, theo, nadia, iris]` affinities.
    pub rel_delta: [i8; 4],
    /// Flag bit `0..64` to set, or `NONE_FLAG`.
    pub set_flag: u16,
    /// Optional objective completed (`Some(idx)`).
    pub done_objective: Option<u8>,
    /// Optional objective activated (`Some(idx)`).
    pub next_objective: Option<u8>,
    /// Optional achievement unlocked (`Some(0..13)`).
    pub achievement: Option<u8>,
}

/// One story/dialogue step in the campaign graph.
#[derive(Clone, Copy, Debug)]
pub struct StoryNode {
    pub id: u16,
    pub speaker: Speaker,
    pub line: &'static str,
    pub secondary_speaker: Option<Speaker>,
    pub secondary_line: &'static str,
    /// Optional giant translucent screen-space ghost text (`"I AM"`, `"SIGNAL"`, etc.).
    pub ghost_text: Option<&'static str>,
    /// Optional blinking radio/speaker indicator above tower/speaker.
    pub radio_pip: Option<Speaker>,
    /// Duration at 60 Hz (`~120..260` ticks).
    pub duration_ticks: u16,
    /// Optional 3-branch player choices shown concurrently while this line plays.
    pub choices: Option<[DialogueChoice; 3]>,
    /// Next node if player stays silent (or when non-choice line finishes); `NONE_NODE` ends conversation.
    pub next_or_silence: u16,
    /// Flag bit `0..64` set when node finishes, or `NONE_FLAG`.
    pub finish_flag: u16,
    /// Optional act transition when node finishes.
    pub finish_act: Option<Act>,
    /// Optional photo index `0..7` unlocked when node finishes.
    pub finish_photo: Option<u8>,
    /// Optional achievement index `0..13` unlocked when node finishes.
    pub finish_achievement: Option<u8>,
    /// Optional objective completed (`0..7`).
    pub finish_done_obj: Option<u8>,
    /// Optional objective activated (`0..7`).
    pub finish_next_obj: Option<u8>,
    /// Optional location transition after node completes (`Some(LocationId)` + `spawn_x`).
    pub finish_warp: Option<(LocationId, i16)>,
    /// Optional switch into Epilogue screen at node end.
    pub triggers_epilogue: bool,
}

/// One of Clara Vance's 13 collectible field logs (1947-1978).
#[derive(Clone, Copy, Debug)]
pub struct FieldLog {
    pub id: u8,
    pub title: &'static str,
    pub year: &'static str,
    pub location: LocationId,
    pub excerpt: &'static str,
}

/// Procedural Polaroid illustration art preset for the 7 Instant Snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PhotoArt {
    FerryCampfire = 0,
    SeaCaveRift = 1,
    PlazaLantern = 2,
    ViaductArch = 3,
    ChasmLeap = 4,
    SignalTower = 5,
    MeridianDawn = 6,
}

/// One of 7 collectible Instant Snapshots (`PHOTOS`).
#[derive(Clone, Copy, Debug)]
pub struct PhotoEntry {
    pub id: u8,
    pub caption: &'static str,
    pub location: LocationId,
    pub art: PhotoArt,
}

/// One of 12 tunable shortwave radio anomalies across `88.0..108.0 MHz`.
#[derive(Clone, Copy, Debug)]
pub struct AnomalyEntry {
    pub id: u8,
    /// Frequency in tenths of MHz (`880..=1080`, e.g. `964` = `96.4 MHz`).
    pub freq_tenths: u16,
    pub location: LocationId,
    pub title: &'static str,
    pub ghost_text: &'static str,
    pub transmission: &'static str,
    pub ng_plus_only: bool,
}

/// One of 13 platform achievements.
#[derive(Clone, Copy, Debug)]
pub struct AchievementEntry {
    pub id: u8,
    pub title: &'static str,
    pub desc: &'static str,
    pub date_tag: &'static str,
}

/// Achievement index constants for deterministic unlocks.
pub mod achievements {
    pub const LEAP_OF_FAITH: u8 = 0;
    pub const RIFT_OPENED: u8 = 1;
    pub const THEO_RESCUED: u8 = 2;
    pub const NADIA_RESOLVED: u8 = 3;
    pub const CALLUM_REMEMBERED: u8 = 4;
    pub const MERIDIAN_FREED: u8 = 5;
    pub const VANCE_ARCHIVE_1: u8 = 6;
    pub const VANCE_ARCHIVE_2: u8 = 7;
    pub const VANCE_ARCHIVE_3: u8 = 8;
    pub const ALL_SNAPSHOTS: u8 = 9;
    pub const STATIC_HUNTER: u8 = 10;
    pub const QUIET_LISTENER: u8 = 11;
    pub const BREAK_THE_LOOP: u8 = 12;
}

/// Deterministic fixed-size serialized game state (`96` x `u32` words = `384` bytes).
#[derive(Clone, Copy, Debug)]
pub struct GameState {
    pub seed: u64,
    pub rng: u64,
    pub tick: u32,
    pub last_ms: i64,
    pub mode: ScreenMode,
    pub act: Act,
    pub location: LocationId,
    /// Player world X position in pixels (`0..=640`, world width 640px for smooth 2x parallax).
    pub player_x: i16,
    pub player_facing: i8,
    pub walk_frame: u8,
    /// Companion Toby world X position.
    pub toby_x: i16,
    /// Camera X in pixels (`0..=320`).
    pub cam_x: i16,
    /// Camera crane offset Y for seamless title -> plaza -> gameplay pan (`0..=110`).
    pub cam_crane_y: i16,
    /// Transition fade alpha (`0..=255`, 0 = fully visible, 255 = black).
    pub fade_alpha: u8,
    /// Selected index in menus (`MainMenu`, `Options`, `PauseMap`, `PauseLogs`, etc.).
    pub menu_idx: u8,
    /// Previous screen before opening Options/QuitConfirm (`MainMenu` or `PauseMap`).
    pub return_mode: ScreenMode,
    /// Active story node (`NONE_NODE` when walking freely).
    pub active_node: u16,
    pub node_timer: u16,
    /// Highlighted bubble `0..=2` during 3-choice dialogue.
    pub choice_cursor: u8,
    /// Active Pocket Radio overlay open flag.
    pub radio_open: bool,
    /// Radio dial in tenths of MHz (`880..=1080`).
    pub radio_freq: u16,
    /// Lock pulse ticks when tuned onto an anomaly/story frequency.
    pub radio_lock_ticks: u16,
    /// Pause map zoomed state.
    pub map_zoomed: bool,
    /// Sub-screen cursor for Logs (`0..13`), Photos (`0..7`), Achievements (`0..13`).
    pub gallery_cursor: u8,
    /// Transient bottom-left `SAVING...` banner timer (`> 0` displays spinner).
    pub saving_ticks: u16,
    /// `1`-frame glitch flash intensity (`0..=30`).
    pub glitch_ticks: u8,
    /// Persistent campaign state bitmasks & counters.
    pub loop_count: u16,
    pub flags: u64,
    pub objectives_done: u16,
    pub objectives_active: u16,
    pub logs_mask: u16,
    pub photos_mask: u8,
    pub anomalies_mask: u16,
    pub achievements_mask: u16,
    /// Affinity scores `[toby, theo, nadia, iris]`.
    pub affinity: [i8; 4],
    /// Options (`subtitles`, `music`, `sfx`, `vo` in 0..=10).
    pub opt_subtitles: bool,
    pub opt_music: u8,
    pub opt_sfx: u8,
    pub opt_vo: u8,
    /// Previous frame button bitmask for edge-triggered actions (`just_pressed`).
    pub prev_buttons: u32,
    /// Chasm jump visual timer (`> 0` arcs Maren across PineRidge chasm).
    pub jump_ticks: u8,
    /// True once player has passed title/continue into active story.
    pub has_save_progress: bool,
    /// Index of ending reached (`0` = none, `1` = Bargain, `2` = Sacrifice, `3` = ReleasedAll).
    pub ending_id: u8,
    /// Toast message index (`0` = none, `1` = Log, `2` = Photo, `3` = Anomaly, `4` = Achievement).
    pub toast_kind: u8,
    pub toast_ticks: u16,
}
