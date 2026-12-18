import type { LocationId, WorldLocation } from '../types.js';

export const WORLD_LOCATIONS: Record<LocationId, WorldLocation> = {
  ferry_cove: {
    id: 'ferry_cove',
    name: 'Ferry Cove',
    shortName: 'FERRY COVE',
    sceneImage: 'assets/scenes/bg_ferry_cove.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 558 },
      { x: 260, y: 554 },
      { x: 780, y: 552 },
      { x: 1220, y: 554 },
      { x: 1560, y: 564 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 340, y: 520, radius: 240, color: '#F4A64A', intensity: 0.52, flicker: true },
      { x: 950, y: 180, radius: 260, color: '#F5DA82', intensity: 0.36 },
    ],
    ambientTint: '#0D1C22',
    fogAlpha: 0.22,
    waterRect: { x: 0, y: 310, w: 1560, h: 242 },
    fireflyZone: { x0: 60, x1: 1490, y0: 360, y1: 600, count: 22 },
    signposts: [
      {
        x: 1360,
        y: 448,
        plates: [{ label: 'SEA CAVES', dir: 'right', color: '#CBB928' }],
      },
    ],
    hotspots: [
      {
        id: 'fc_ng_warning',
        x: 180,
        yOffset: -58,
        radius: 56,
        kind: { type: 'inspect', label: '104.7', nodeId: 72, freqHintTenths: 1047 },
        requiresFlag: 'LOOP_WARNED_SELF',
      },
      {
        id: 'fc_campfire_talk',
        x: 380,
        yOffset: -58,
        radius: 68,
        kind: { type: 'talk', label: 'TALK', nodeId: 0 },
        hideIfFlag: 'PROLOGUE_DONE',
      },
      {
        id: 'fc_photo_01',
        x: 610,
        yOffset: -64,
        radius: 54,
        kind: { type: 'photo', label: 'PHOTO', photoId: 0 },
      },
      {
        id: 'fc_log_0',
        x: 840,
        yOffset: -52,
        radius: 52,
        kind: { type: 'log', label: 'LOG', logId: 0 },
      },
      {
        id: 'fc_log_1',
        x: 1120,
        yOffset: -52,
        radius: 52,
        kind: { type: 'log', label: 'LOG', logId: 1 },
      },
      {
        id: 'fc_to_caves',
        x: 1435,
        yOffset: -58,
        radius: 74,
        kind: { type: 'path', label: 'SEA CAVES', target: 'sea_caves', spawnX: 210 },
      },
    ],
    mapPin: { x: 0.21, y: 0.65, label: 'FERRY COVE' },
    npcSpawns: [
      { id: 'Theo', x: 450, facing: -1, hideIfFlag: 'RIFT_OPENED' },
      { id: 'Callum', x: 1040, facing: -1, hideIfFlag: 'PROLOGUE_DONE' },
    ],
  },

  sea_caves: {
    id: 'sea_caves',
    name: 'Sea Caves',
    shortName: 'SEA CAVES',
    sceneImage: 'assets/scenes/bg_sea_caves.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 562 },
      { x: 360, y: 554 },
      { x: 740, y: 526 },
      { x: 1100, y: 568 },
      { x: 1560, y: 576 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 430, y: 400, radius: 260, color: '#3EC6D8', intensity: 0.46, flicker: true },
      { x: 1120, y: 310, radius: 290, color: '#78E2EC', intensity: 0.36 },
    ],
    ambientTint: '#0A1C24',
    fogAlpha: 0.26,
    waterRect: { x: 540, y: 520, w: 740, h: 165 },
    fireflyZone: { x0: 110, x1: 1440, y0: 250, y1: 590, count: 28 },
    signposts: [
      {
        x: 1380,
        y: 458,
        plates: [{ label: 'FOGHORN PLAZA', dir: 'right', color: '#A5B44B' }],
      },
    ],
    hotspots: [
      {
        id: 'sc_to_ferry',
        x: 120,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'FERRY COVE', target: 'ferry_cove', spawnX: 1360 },
      },
      {
        id: 'sc_log_2',
        x: 395,
        yOffset: -54,
        radius: 52,
        kind: { type: 'log', label: 'LOG', logId: 2 },
      },
      {
        id: 'sc_rift_inspect',
        x: 760,
        yOffset: -66,
        radius: 76,
        kind: { type: 'inspect', label: '96.4 MHz', nodeId: 10, freqHintTenths: 964 },
        hideIfFlag: 'RIFT_OPENED',
      },
      {
        id: 'sc_photo_2',
        x: 1070,
        yOffset: -64,
        radius: 54,
        kind: { type: 'photo', label: 'PHOTO', photoId: 2 },
      },
      {
        id: 'sc_to_plaza',
        x: 1435,
        yOffset: -58,
        radius: 74,
        kind: { type: 'path', label: 'PLAZA', target: 'foghorn_plaza', spawnX: 210 },
      },
    ],
    mapPin: { x: 0.36, y: 0.77, label: 'SEA CAVES' },
    npcSpawns: [{ id: 'Theo', x: 640, facing: 1, hideIfFlag: 'RIFT_OPENED' }],
  },

  foghorn_plaza: {
    id: 'foghorn_plaza',
    name: 'Foghorn Plaza',
    shortName: 'FOGHORN PLAZA',
    sceneImage: 'assets/scenes/bg_foghorn_plaza.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 574 },
      { x: 420, y: 564 },
      { x: 920, y: 562 },
      { x: 1560, y: 574 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 508, y: 342, radius: 280, color: '#F6B84C', intensity: 0.65, flicker: true },
    ],
    ambientTint: '#142125',
    fogAlpha: 0.24,
    fireflyZone: { x0: 90, x1: 1470, y0: 290, y1: 600, count: 26 },
    signposts: [
      {
        x: 726,
        y: 300,
        plates: [
          { label: 'RELAY VIADUCT', dir: 'right', color: '#CBB928' },
          { label: 'SEA CAVES', dir: 'left', color: '#A5B44B' },
        ],
      },
    ],
    hotspots: [
      {
        id: 'fp_to_caves',
        x: 120,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'SEA CAVES', target: 'sea_caves', spawnX: 1360 },
      },
      {
        id: 'fp_log_3',
        x: 495,
        yOffset: -54,
        radius: 54,
        kind: { type: 'log', label: 'LOG', logId: 3 },
      },
      {
        id: 'fp_photo_1',
        x: 760,
        yOffset: -64,
        radius: 56,
        kind: { type: 'photo', label: 'PHOTO', photoId: 1 },
      },
      {
        id: 'fp_vault_door',
        x: 960,
        yOffset: -68,
        radius: 66,
        kind: { type: 'door', label: 'DOOR', target: 'keepers_vault', spawnX: 340 },
        requiresFlag: 'FLASHBACK_DONE',
      },
      {
        id: 'fp_log_4',
        x: 1185,
        yOffset: -54,
        radius: 54,
        kind: { type: 'log', label: 'LOG', logId: 4 },
      },
      {
        id: 'fp_to_viaduct',
        x: 1435,
        yOffset: -58,
        radius: 74,
        kind: { type: 'path', label: 'VIADUCT', target: 'relay_viaduct', spawnX: 190 },
      },
    ],
    mapPin: { x: 0.46, y: 0.56, label: 'FOGHORN PLAZA' },
  },

  relay_viaduct: {
    id: 'relay_viaduct',
    name: 'Relay Viaduct',
    shortName: 'RELAY VIADUCT',
    sceneImage: 'assets/scenes/bg_relay_viaduct.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 392 },
      { x: 460, y: 392 },
      { x: 940, y: 392 },
      { x: 1110, y: 420 },
      { x: 1560, y: 430 },
    ],
    walkBounds: { minX: 65, maxX: 1495 },
    lights: [
      { x: 130, y: 295, radius: 175, color: '#F6B048', intensity: 0.52, flicker: true },
      { x: 390, y: 295, radius: 175, color: '#F6B048', intensity: 0.52, flicker: true },
      { x: 690, y: 295, radius: 175, color: '#F6B048', intensity: 0.52, flicker: true },
      { x: 1264, y: 325, radius: 185, color: '#6CD4E8', intensity: 0.5 },
      { x: 1225, y: 46, radius: 140, color: '#E02E24', intensity: 0.45, flicker: true },
    ],
    ambientTint: '#111E26',
    fogAlpha: 0.28,
    fireflyZone: { x0: 60, x1: 1480, y0: 210, y1: 520, count: 24 },
    signposts: [
      {
        x: 1020,
        y: 268,
        plates: [
          { label: 'PINE RIDGE', dir: 'right', color: '#CBB928' },
          { label: 'FOGHORN PLAZA', dir: 'left', color: '#A5B44B' },
        ],
      },
    ],
    hotspots: [
      {
        id: 'rv_to_plaza',
        x: 115,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'PLAZA', target: 'foghorn_plaza', spawnX: 1360 },
      },
      {
        id: 'rv_log_5',
        x: 380,
        yOffset: -54,
        radius: 52,
        kind: { type: 'log', label: 'LOG', logId: 5 },
      },
      {
        id: 'rv_nadia_call',
        x: 700,
        yOffset: -64,
        radius: 76,
        kind: { type: 'talk', label: 'RADIO', nodeId: 22 },
        hideIfFlag: 'MET_NADIA_CALL',
      },
      {
        id: 'rv_photo_3',
        x: 980,
        yOffset: -62,
        radius: 54,
        kind: { type: 'photo', label: 'PHOTO', photoId: 3 },
      },
      {
        id: 'rv_bunker_door',
        x: 1264,
        yOffset: -66,
        radius: 68,
        kind: { type: 'door', label: 'DOOR', target: 'breakwater_bunker', spawnX: 220 },
      },
      {
        id: 'rv_to_pine',
        x: 1455,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'PINE RIDGE', target: 'pine_ridge', spawnX: 190 },
      },
    ],
    mapPin: { x: 0.36, y: 0.63, label: 'RELAY VIADUCT' },
  },

  pine_ridge: {
    id: 'pine_ridge',
    name: 'Pine Ridge',
    shortName: 'PINE RIDGE',
    sceneImage: 'assets/scenes/bg_pine_ridge.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 498 },
      { x: 420, y: 482 },
      { x: 640, y: 468 },
      { x: 905, y: 454 },
      { x: 1240, y: 486 },
      { x: 1560, y: 518 },
    ],
    walkBounds: { minX: 72, maxX: 1488, blockedRange: [650, 895] },
    lights: [
      { x: 780, y: 360, radius: 290, color: '#6E9CB0', intensity: 0.34 },
    ],
    ambientTint: '#11221E',
    fogAlpha: 0.3,
    fireflyZone: { x0: 80, x1: 1480, y0: 240, y1: 580, count: 24 },
    signposts: [
      {
        x: 1360,
        y: 410,
        plates: [{ label: 'SIGNAL TOWER', dir: 'right', color: '#CBB928' }],
      },
    ],
    hotspots: [
      {
        id: 'pr_to_viaduct',
        x: 115,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'VIADUCT', target: 'relay_viaduct', spawnX: 1360 },
      },
      {
        id: 'pr_log_6',
        x: 345,
        yOffset: -54,
        radius: 54,
        kind: { type: 'log', label: 'LOG', logId: 6 },
      },
      {
        id: 'pr_jump_east',
        x: 615,
        yOffset: -64,
        radius: 70,
        kind: { type: 'jump', label: 'JUMP', destX: 935 },
      },
      {
        id: 'pr_jump_west',
        x: 935,
        yOffset: -64,
        radius: 70,
        kind: { type: 'jump', label: 'JUMP', destX: 615 },
      },
      {
        id: 'pr_photo_4',
        x: 1190,
        yOffset: -64,
        radius: 56,
        kind: { type: 'photo', label: 'PHOTO', photoId: 4 },
      },
      {
        id: 'pr_to_tower',
        x: 1445,
        yOffset: -58,
        radius: 74,
        kind: { type: 'path', label: 'TOWER', target: 'signal_tower', spawnX: 190 },
      },
    ],
    mapPin: { x: 0.56, y: 0.45, label: 'PINE RIDGE' },
  },

  signal_tower: {
    id: 'signal_tower',
    name: 'Signal Tower',
    shortName: 'SIGNAL TOWER',
    sceneImage: 'assets/scenes/bg_signal_tower.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 576 },
      { x: 520, y: 536 },
      { x: 1000, y: 476 },
      { x: 1560, y: 514 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 905, y: 65, radius: 220, color: '#E02E24', intensity: 0.62, flicker: true },
      { x: 1120, y: 430, radius: 170, color: '#F2AE52', intensity: 0.46, flicker: true },
    ],
    ambientTint: '#101B23',
    fogAlpha: 0.28,
    fireflyZone: { x0: 90, x1: 1460, y0: 220, y1: 580, count: 20 },
    signposts: [
      {
        x: 195,
        y: 455,
        plates: [{ label: 'PINE RIDGE', dir: 'left', color: '#A5B44B' }],
      },
    ],
    hotspots: [
      {
        id: 'st_to_pine',
        x: 120,
        yOffset: -58,
        radius: 68,
        kind: { type: 'path', label: 'PINE RIDGE', target: 'pine_ridge', spawnX: 1360 },
      },
      {
        id: 'st_log_7',
        x: 420,
        yOffset: -54,
        radius: 54,
        kind: { type: 'log', label: 'LOG', logId: 7 },
      },
      {
        id: 'st_photo_4',
        x: 720,
        yOffset: -64,
        radius: 56,
        kind: { type: 'photo', label: 'PHOTO', photoId: 4 },
      },
      {
        id: 'st_talk_theo',
        x: 1015,
        yOffset: -68,
        radius: 76,
        kind: { type: 'inspect', label: '92.7 MHz', nodeId: 32, freqHintTenths: 927 },
        hideIfFlag: 'THEO_RESCUED',
      },
      {
        id: 'st_log_8',
        x: 1340,
        yOffset: -54,
        radius: 56,
        kind: { type: 'log', label: 'LOG', logId: 8 },
      },
    ],
    mapPin: { x: 0.62, y: 0.21, label: 'SIGNAL TOWER' },
    npcSpawns: [
      { id: 'Theo', x: 1030, facing: -1 },
      { id: 'Iris', x: 1200, facing: -1, hideIfFlag: 'THEO_RESCUED' },
    ],
  },

  breakwater_bunker: {
    id: 'breakwater_bunker',
    name: 'Breakwater Bunker',
    shortName: 'BUNKER HALL',
    sceneImage: 'assets/scenes/bg_breakwater_bunker.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 604 },
      { x: 780, y: 604 },
      { x: 1560, y: 604 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 1125, y: 505, radius: 260, color: '#F2B448', intensity: 0.6, flicker: true },
      { x: 480, y: 360, radius: 230, color: '#7CA0B8', intensity: 0.34 },
      { x: 760, y: 360, radius: 230, color: '#7CA0B8', intensity: 0.34 },
    ],
    ambientTint: '#11191E',
    fogAlpha: 0.16,
    fireflyZone: { x0: 140, x1: 1400, y0: 260, y1: 590, count: 16 },
    hotspots: [
      {
        id: 'bb_door_viaduct',
        x: 145,
        yOffset: -68,
        radius: 74,
        kind: { type: 'door', label: 'DOOR', target: 'relay_viaduct', spawnX: 1264 },
      },
      {
        id: 'bb_log_9',
        x: 470,
        yOffset: -54,
        radius: 56,
        kind: { type: 'log', label: 'LOG', logId: 9 },
      },
      {
        id: 'bb_nadia_confront',
        x: 1055,
        yOffset: -68,
        radius: 78,
        kind: { type: 'inspect', label: '98.9 MHz', nodeId: 40, freqHintTenths: 989 },
        hideIfFlag: 'NADIA_RESOLVED',
      },
      {
        id: 'bb_log_10',
        x: 1365,
        yOffset: -54,
        radius: 56,
        kind: { type: 'log', label: 'LOG', logId: 10 },
      },
    ],
    mapPin: { x: 0.73, y: 0.34, label: 'BREAKWATER BUNKER' },
    npcSpawns: [
      { id: 'Nadia', x: 1060, facing: -1 },
      { id: 'Iris', x: 1220, facing: -1 },
    ],
  },

  keepers_vault: {
    id: 'keepers_vault',
    name: 'Keepers Vault',
    shortName: 'KEEPERS VAULT',
    sceneImage: 'assets/scenes/bg_keepers_vault.webp',
    worldWidth: 1560,
    walkSpline: [
      { x: 0, y: 618 },
      { x: 780, y: 618 },
      { x: 1560, y: 618 },
    ],
    walkBounds: { minX: 72, maxX: 1488 },
    lights: [
      { x: 810, y: 330, radius: 340, color: '#78E0F0', intensity: 0.65, flicker: true },
      { x: 560, y: 420, radius: 180, color: '#F4A842', intensity: 0.48, flicker: true },
      { x: 1050, y: 420, radius: 180, color: '#F4A842', intensity: 0.48, flicker: true },
    ],
    ambientTint: '#141222',
    fogAlpha: 0.18,
    fireflyZone: { x0: 260, x1: 1300, y0: 200, y1: 600, count: 24 },
    hotspots: [
      {
        id: 'kv_door_plaza',
        x: 220,
        yOffset: -68,
        radius: 68,
        kind: { type: 'door', label: 'DOOR', target: 'foghorn_plaza', spawnX: 960 },
      },
      {
        id: 'kv_log_11',
        x: 475,
        yOffset: -54,
        radius: 56,
        kind: { type: 'log', label: 'LOG', logId: 11 },
      },
      {
        id: 'kv_climax_rig',
        x: 810,
        yOffset: -70,
        radius: 82,
        kind: { type: 'inspect', label: '102.3 MHz', nodeId: 60, freqHintTenths: 1023 },
      },
      {
        id: 'kv_log_12',
        x: 1260,
        yOffset: -54,
        radius: 56,
        kind: { type: 'log', label: 'LOG', logId: 12 },
      },
      {
        id: 'kv_photo_6',
        x: 1395,
        yOffset: -64,
        radius: 56,
        kind: { type: 'photo', label: 'PHOTO', photoId: 6 },
      },
    ],
    mapPin: { x: 0.68, y: 0.62, label: 'KEEPERS VAULT' },
    npcSpawns: [
      { id: 'Nadia', x: 640, facing: 1 },
      { id: 'Theo', x: 990, facing: -1 },
      { id: 'Iris', x: 1125, facing: -1 },
    ],
  },
};

export function sampleWalkY(loc: WorldLocation, x: number): number {
  const pts = loc.walkSpline;
  if (pts.length === 0) return 560;
  if (x <= pts[0].x) return pts[0].y;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1];
    const b = pts[i];
    if (x <= b.x) {
      const span = b.x - a.x;
      if (span <= 0) return b.y;
      const t = (x - a.x) / span;
      return a.y + (b.y - a.y) * t;
    }
  }
  return pts[pts.length - 1].y;
}
