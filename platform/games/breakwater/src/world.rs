#![forbid(unsafe_code)]

//! Handcrafted 2.5D locations, walk splines, and hotspots aligned 1:1 to painted gouache plates.

use crate::font::rgb;
use crate::types::{LocationId, NONE_FLAG, NUM_LOCATIONS, flags, nodes};

pub const WORLD_W: i32 = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotspotKind {
    Path { target: LocationId, spawn_x: i16 },
    Door { target: LocationId, spawn_x: i16 },
    Jump { dest_x: i16 },
    Talk { node_id: u16 },
    Log { log_id: u8 },
    Photo { photo_id: u8 },
}

impl HotspotKind {
    #[must_use]
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::Path { .. } => "PATH",
            Self::Door { .. } => "DOOR",
            Self::Jump { .. } => "JUMP",
            Self::Talk { .. } => "TALK",
            Self::Log { .. } => "LOG",
            Self::Photo { .. } => "PHOTO",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hotspot {
    pub x: i16,
    pub y_offset: i16,
    pub radius: i16,
    pub kind: HotspotKind,
    pub requires_flag: u16,
    pub hide_if_flag: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct LocationTheme {
    pub id: LocationId,
    pub lantern_xy: (i32, i32),
    pub lantern_r: u32,
    pub lantern_g: u32,
    pub lantern_b: u32,
    pub mist_color: u32,
    /// Coordinates in `[0..240, 0..140]` matching `tex_island_map.png`.
    pub map_xy: (i32, i32),
}

pub const LOCATION_THEMES: [LocationTheme; NUM_LOCATIONS] = [
    LocationTheme {
        id: LocationId::FerryCove,
        lantern_xy: (72, 130),
        lantern_r: 235,
        lantern_g: 158,
        lantern_b: 66,
        mist_color: rgb(0x4E, 0x6A, 0x73),
        map_xy: (48, 114),
    },
    LocationTheme {
        id: LocationId::SeaCaves,
        lantern_xy: (176, 98),
        lantern_r: 72,
        lantern_g: 214,
        lantern_b: 222,
        mist_color: rgb(0x3E, 0xC6, 0xD8),
        map_xy: (78, 94),
    },
    LocationTheme {
        id: LocationId::FoghornPlaza,
        lantern_xy: (128, 86),
        lantern_r: 232,
        lantern_g: 204,
        lantern_b: 120,
        mist_color: rgb(0x6B, 0x74, 0x48),
        map_xy: (116, 78),
    },
    LocationTheme {
        id: LocationId::RelayViaduct,
        lantern_xy: (262, 86),
        lantern_r: 120,
        lantern_g: 208,
        lantern_b: 226,
        mist_color: rgb(0x4E, 0x6A, 0x73),
        map_xy: (150, 62),
    },
    LocationTheme {
        id: LocationId::PineRidge,
        lantern_xy: (160, 108),
        lantern_r: 130,
        lantern_g: 196,
        lantern_b: 145,
        mist_color: rgb(0x6B, 0x74, 0x48),
        map_xy: (184, 48),
    },
    LocationTheme {
        id: LocationId::SignalTower,
        lantern_xy: (242, 118),
        lantern_r: 226,
        lantern_g: 168,
        lantern_b: 72,
        mist_color: rgb(0x4E, 0x6A, 0x73),
        map_xy: (206, 30),
    },
    LocationTheme {
        id: LocationId::BreakwaterBunker,
        lantern_xy: (224, 116),
        lantern_r: 78,
        lantern_g: 198,
        lantern_b: 214,
        mist_color: rgb(0x4E, 0x6A, 0x73),
        map_xy: (174, 96),
    },
    LocationTheme {
        id: LocationId::KeepersVault,
        lantern_xy: (168, 88),
        lantern_r: 183,
        lantern_g: 132,
        lantern_b: 232,
        mist_color: rgb(0x90, 0x70, 0xB8),
        map_xy: (128, 108),
    },
];

/// Terrain walk floor Y (in 320x180 pixels) aligned to the painted gouache plates.
#[must_use]
pub fn floor_y(loc: LocationId, wx: i32) -> i32 {
    let x = wx.clamp(0, WORLD_W);
    match loc {
        LocationId::FerryCove => 138,
        LocationId::SeaCaves => {
            if x < 160 {
                148 - (x / 18)
            } else {
                140 + ((x - 160) / 20)
            }
        }
        LocationId::FoghornPlaza => 148,
        LocationId::RelayViaduct => {
            if x < 210 {
                116
            } else {
                118 + ((x - 210) / 14)
            }
        }
        LocationId::PineRidge => 132,
        LocationId::SignalTower => {
            if x < 150 {
                146 - (x / 16)
            } else {
                137
            }
        }
        LocationId::BreakwaterBunker => 152,
        LocationId::KeepersVault => 152,
    }
}

static FERRY_HOTSPOTS: [Hotspot; 6] = [
    Hotspot {
        x: 86,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Talk {
            node_id: nodes::PROLOGUE_START,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: flags::PROLOGUE_DONE,
    },
    Hotspot {
        x: 134,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 0 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 182,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 0 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 236,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 1 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 290,
        y_offset: -20,
        radius: 24,
        kind: HotspotKind::Path {
            target: LocationId::SeaCaves,
            spawn_x: 54,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 34,
        y_offset: -20,
        radius: 18,
        kind: HotspotKind::Talk {
            node_id: nodes::NG_PLUS_EXTRA_WARNING,
        },
        requires_flag: flags::LOOP_WARNED_SELF,
        hide_if_flag: NONE_FLAG,
    },
];

static CAVES_HOTSPOTS: [Hotspot; 5] = [
    Hotspot {
        x: 28,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::FerryCove,
            spawn_x: 266,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 96,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 2 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 170,
        y_offset: -24,
        radius: 24,
        kind: HotspotKind::Talk {
            node_id: nodes::ACT1_CAVES_INTRO,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: flags::RIFT_OPENED,
    },
    Hotspot {
        x: 224,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 1 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 292,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::FoghornPlaza,
            spawn_x: 54,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static PLAZA_HOTSPOTS: [Hotspot; 6] = [
    Hotspot {
        x: 28,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::SeaCaves,
            spawn_x: 266,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 82,
        y_offset: -20,
        radius: 18,
        kind: HotspotKind::Log { log_id: 3 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 136,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 2 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 196,
        y_offset: -24,
        radius: 22,
        kind: HotspotKind::Door {
            target: LocationId::KeepersVault,
            spawn_x: 84,
        },
        requires_flag: flags::VAULT_UNLOCKED,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 246,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 4 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 294,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::RelayViaduct,
            spawn_x: 54,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static VIADUCT_HOTSPOTS: [Hotspot; 6] = [
    Hotspot {
        x: 26,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::FoghornPlaza,
            spawn_x: 266,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 84,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 5 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 146,
        y_offset: -24,
        radius: 24,
        kind: HotspotKind::Talk {
            node_id: nodes::ACT2_VIADUCT_NADIA_CALL,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: flags::MET_NADIA_CALL,
    },
    Hotspot {
        x: 204,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 3 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 264,
        y_offset: -26,
        radius: 22,
        kind: HotspotKind::Door {
            target: LocationId::BreakwaterBunker,
            spawn_x: 62,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 298,
        y_offset: -20,
        radius: 20,
        kind: HotspotKind::Path {
            target: LocationId::PineRidge,
            spawn_x: 54,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static PINE_HOTSPOTS: [Hotspot; 6] = [
    Hotspot {
        x: 28,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::RelayViaduct,
            spawn_x: 268,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 76,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 6 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 122,
        y_offset: -22,
        radius: 22,
        kind: HotspotKind::Jump { dest_x: 198 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 198,
        y_offset: -22,
        radius: 20,
        kind: HotspotKind::Jump { dest_x: 122 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 244,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 4 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 294,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::SignalTower,
            spawn_x: 54,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static TOWER_HOTSPOTS: [Hotspot; 5] = [
    Hotspot {
        x: 28,
        y_offset: -20,
        radius: 22,
        kind: HotspotKind::Path {
            target: LocationId::PineRidge,
            spawn_x: 268,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 94,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 7 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 205,
        y_offset: -26,
        radius: 24,
        kind: HotspotKind::Talk {
            node_id: nodes::ACT2_TOWER_THEO_START,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: flags::THEO_RESCUED,
    },
    Hotspot {
        x: 152,
        y_offset: -22,
        radius: 18,
        kind: HotspotKind::Photo { photo_id: 5 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 272,
        y_offset: -18,
        radius: 20,
        kind: HotspotKind::Log { log_id: 8 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static BUNKER_HOTSPOTS: [Hotspot; 4] = [
    Hotspot {
        x: 34,
        y_offset: -24,
        radius: 24,
        kind: HotspotKind::Door {
            target: LocationId::RelayViaduct,
            spawn_x: 256,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 112,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 9 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 214,
        y_offset: -26,
        radius: 26,
        kind: HotspotKind::Talk {
            node_id: nodes::ACT2_BUNKER_NADIA_START,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: flags::NADIA_RESOLVED,
    },
    Hotspot {
        x: 276,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 10 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

static VAULT_HOTSPOTS: [Hotspot; 5] = [
    Hotspot {
        x: 64,
        y_offset: -24,
        radius: 24,
        kind: HotspotKind::Door {
            target: LocationId::FoghornPlaza,
            spawn_x: 196,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 116,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 11 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 232,
        y_offset: -18,
        radius: 18,
        kind: HotspotKind::Log { log_id: 12 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 172,
        y_offset: -28,
        radius: 26,
        kind: HotspotKind::Talk {
            node_id: nodes::ACT3_VAULT_CLIMAX,
        },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
    Hotspot {
        x: 278,
        y_offset: -22,
        radius: 20,
        kind: HotspotKind::Photo { photo_id: 6 },
        requires_flag: NONE_FLAG,
        hide_if_flag: NONE_FLAG,
    },
];

#[must_use]
pub fn hotspots_for(loc: LocationId) -> &'static [Hotspot] {
    match loc {
        LocationId::FerryCove => &FERRY_HOTSPOTS,
        LocationId::SeaCaves => &CAVES_HOTSPOTS,
        LocationId::FoghornPlaza => &PLAZA_HOTSPOTS,
        LocationId::RelayViaduct => &VIADUCT_HOTSPOTS,
        LocationId::PineRidge => &PINE_HOTSPOTS,
        LocationId::SignalTower => &TOWER_HOTSPOTS,
        LocationId::BreakwaterBunker => &BUNKER_HOTSPOTS,
        LocationId::KeepersVault => &VAULT_HOTSPOTS,
    }
}

#[must_use]
pub fn nearest_hotspot(loc: LocationId, px: i16, state_flags: u64) -> Option<Hotspot> {
    let mut best: Option<(i16, Hotspot)> = None;
    for &h in hotspots_for(loc) {
        if h.requires_flag != NONE_FLAG && (state_flags & (1u64 << h.requires_flag)) == 0 {
            continue;
        }
        if h.hide_if_flag != NONE_FLAG && (state_flags & (1u64 << h.hide_if_flag)) != 0 {
            continue;
        }
        let dist = (px - h.x).abs();
        if dist <= h.radius {
            if let Some((bdist, _)) = best {
                if dist < bdist {
                    best = Some((dist, h));
                }
            } else {
                best = Some((dist, h));
            }
        }
    }
    best.map(|(_, h)| h)
}
