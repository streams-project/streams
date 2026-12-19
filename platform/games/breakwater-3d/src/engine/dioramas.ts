export type DioramaZoneId =
  | 'ferry_cove'
  | 'pine_trail'
  | 'sea_caves'
  | 'relay_viaduct'
  | 'bunker_interior';

export type SurfaceKind = 'wood' | 'sand' | 'gravel' | 'cave_stone' | 'cobble';

export const DIORAMA_WIDTH = 24.0;
export const DIORAMA_HEIGHT = 13.5;
export const BASE_RIG_HEIGHT = 2.15;

export interface DioramaLightSpec {
  id: string;
  u: number;
  v: number;
  color: string;
  intensity: number;
  radius: number;
  flicker: boolean;
}

export interface DioramaInteractableSpec {
  id: string;
  label: string;
  actionHint: string;
  u: number;
  v: number;
  badgeVOffset?: number;
  radius: number;
  kind:
    | 'talk'
    | 'bonfire'
    | 'rock_skip'
    | 'signpost'
    | 'rift'
    | 'tape_reel'
    | 'door'
    | 'tower'
    | 'log';
}

export interface DioramaZoneSpec {
  id: DioramaZoneId;
  name: string;
  bgPath: string;
  depthPath: string;
  normalPath: string;
  fgPath: string | null;
  fgAnchor: 'left' | 'right' | 'bottom';
  walkSpan: [number, number];
  chasmGap: [number, number] | null;
  floorPoints: Array<[number, number]>;
  surface: SurfaceKind;
  charScaleHeightV: number;
  charWorldScale: number;
  ambientColor: string;
  ambientIntensity: number;
  waterRect: [number, number, number, number];
  possessionWaterRect?: [number, number, number, number];
  lights: DioramaLightSpec[];
  interactables: DioramaInteractableSpec[];
}

export function uvToWorld(u: number, v: number): { x: number; y: number } {
  return {
    x: (u - 0.5) * DIORAMA_WIDTH,
    y: (0.5 - v) * DIORAMA_HEIGHT,
  };
}

export function worldToUv(x: number, y: number): { u: number; v: number } {
  return {
    u: x / DIORAMA_WIDTH + 0.5,
    v: 0.5 - y / DIORAMA_HEIGHT,
  };
}

export function worldXToU(x: number): number {
  return x / DIORAMA_WIDTH + 0.5;
}

export function uToWorldX(u: number): number {
  return (u - 0.5) * DIORAMA_WIDTH;
}

export function sampleFloorPoint(
  spec: DioramaZoneSpec,
  u: number,
): { x: number; y: number; v: number; slope: number } {
  const pts = spec.floorPoints;
  const cu = Math.max(spec.walkSpan[0], Math.min(spec.walkSpan[1], u));
  if (cu <= pts[0][0]) {
    const pos = uvToWorld(cu, pts[0][1]);
    return { x: pos.x, y: pos.y, v: pts[0][1], slope: 0 };
  }
  for (let i = 0; i < pts.length - 1; i++) {
    const [u0, v0] = pts[i];
    const [u1, v1] = pts[i + 1];
    if (cu <= u1 || i === pts.length - 2) {
      const span = Math.max(0.0001, u1 - u0);
      const t = Math.max(0, Math.min(1, (cu - u0) / span));
      const v = v0 + (v1 - v0) * t;
      const pos = uvToWorld(cu, v);
      const slope = -((v1 - v0) * DIORAMA_HEIGHT) / (span * DIORAMA_WIDTH);
      return { x: pos.x, y: pos.y, v, slope };
    }
  }
  const last = pts[pts.length - 1];
  const pos = uvToWorld(cu, last[1]);
  return { x: pos.x, y: pos.y, v: last[1], slope: 0 };
}

function makeScale(charScaleHeightV: number): number {
  return (charScaleHeightV * DIORAMA_HEIGHT) / BASE_RIG_HEIGHT;
}

export const DIORAMA_ZONES: Record<DioramaZoneId, DioramaZoneSpec> = {
  ferry_cove: {
    id: 'ferry_cove',
    name: 'Ferry Cove Pier',
    bgPath: 'assets/scenes/bg_ferry_cove.webp',
    depthPath: 'assets/scenes/depth_ferry_cove.png',
    normalPath: 'assets/scenes/normal_ferry_cove.png',
    fgPath: null,
    fgAnchor: 'left',
    walkSpan: [0.05, 0.88],
    chasmGap: null,
    floorPoints: [
      [0.05, 0.695],
      [0.1, 0.69],
      [0.3, 0.69],
      [0.5, 0.69],
      [0.7, 0.69],
      [0.88, 0.69],
    ],
    surface: 'wood',
    charScaleHeightV: 0.18,
    charWorldScale: makeScale(0.18),
    ambientColor: '#6b94ad',
    ambientIntensity: 0.72,
    waterRect: [0.18, 0.44, 0.94, 0.6],
    lights: [
      { id: 'lighthouse_lantern', u: 0.618, v: 0.32, color: '#F5DA82', intensity: 0.95, radius: 7.5, flicker: false },
      { id: 'lighthouse_bay', u: 0.618, v: 0.52, color: '#C8B872', intensity: 0.45, radius: 5.5, flicker: true },
      { id: 'shore_bonfire', u: 0.065, v: 0.695, color: '#FF7A28', intensity: 1.4, radius: 5.2, flicker: true },
    ],
    interactables: [
      { id: 'bonfire', label: 'BONFIRE', actionHint: 'SIT BY BONFIRE', u: 0.065, v: 0.695, badgeVOffset: -0.18, radius: 1.8, kind: 'bonfire' },
      { id: 'talk_toby', label: 'TOBY', actionHint: 'TALK TO TOBY', u: 0.26, v: 0.69, badgeVOffset: -0.21, radius: 1.8, kind: 'talk' },
      { id: 'rock_skip', label: 'SKIPPING STONES', actionHint: 'SKIP A STONE', u: 0.505, v: 0.69, badgeVOffset: -0.15, radius: 1.8, kind: 'rock_skip' },
      { id: 'field_log_0', label: 'FIELD LOG', actionHint: 'READ CLARA LOG', u: 0.735, v: 0.69, badgeVOffset: -0.12, radius: 1.6, kind: 'log' },
      { id: 'exit_pine_trail', label: 'PINE TRAIL', actionHint: 'HEAD TO PINE RIDGE', u: 0.875, v: 0.69, badgeVOffset: -0.16, radius: 1.7, kind: 'door' },
    ],
  },

  pine_trail: {
    id: 'pine_trail',
    name: 'Pine Ridge Trail',
    bgPath: 'assets/scenes/bg_pine_ridge.webp',
    depthPath: 'assets/scenes/depth_pine_ridge.png',
    normalPath: 'assets/scenes/normal_pine_ridge.png',
    fgPath: 'assets/fg/fg_pine.webp',
    fgAnchor: 'left',
    walkSpan: [0.02, 0.98],
    chasmGap: [0.475, 0.535],
    floorPoints: [
      [0.02, 0.662],
      [0.15, 0.656],
      [0.28, 0.642],
      [0.4, 0.625],
      [0.475, 0.622],
      [0.535, 0.578],
      [0.62, 0.582],
      [0.73, 0.6],
      [0.85, 0.608],
      [0.98, 0.61],
    ],
    surface: 'gravel',
    charScaleHeightV: 0.175,
    charWorldScale: makeScale(0.175),
    ambientColor: '#6694a8',
    ambientIntensity: 0.68,
    waterRect: [0.43, 0.35, 0.56, 0.43],
    lights: [
      { id: 'valley_moon', u: 0.505, v: 0.375, color: '#7CB4C4', intensity: 0.72, radius: 7.0, flicker: false },
      { id: 'chasm_mist', u: 0.505, v: 0.72, color: '#588CA0', intensity: 0.55, radius: 5.2, flicker: true },
    ],
    interactables: [
      { id: 'signpost', label: 'TRAIL SIGN', actionHint: 'READ SIGNPOST', u: 0.072, v: 0.66, badgeVOffset: -0.17, radius: 1.7, kind: 'signpost' },
      { id: 'chasm_jump', label: 'CHASM LEDGE', actionHint: 'JUMP CHASM', u: 0.465, v: 0.622, badgeVOffset: -0.14, radius: 1.6, kind: 'door' },
      { id: 'overlook_fence', label: 'OVERLOOK', actionHint: 'INSPECT OVERLOOK', u: 0.65, v: 0.582, badgeVOffset: -0.15, radius: 1.7, kind: 'talk' },
      { id: 'anomaly_stump', label: 'STATIC NODE', actionHint: 'TUNE 90.5 MHZ', u: 0.805, v: 0.605, badgeVOffset: -0.14, radius: 1.7, kind: 'rift' },
      { id: 'exit_sea_caves', label: 'SEA CAVES', actionHint: 'ENTER SEA CAVES', u: 0.955, v: 0.61, badgeVOffset: -0.16, radius: 1.8, kind: 'door' },
    ],
  },

  sea_caves: {
    id: 'sea_caves',
    name: 'Basalt Sea Caves',
    bgPath: 'assets/scenes/bg_sea_caves.webp',
    depthPath: 'assets/scenes/depth_sea_caves.png',
    normalPath: 'assets/scenes/normal_sea_caves.png',
    fgPath: null,
    fgAnchor: 'left',
    walkSpan: [0.06, 0.88],
    chasmGap: null,
    floorPoints: [
      [0.06, 0.64],
      [0.22, 0.638],
      [0.34, 0.648],
      [0.43, 0.742],
      [0.6, 0.765],
      [0.74, 0.748],
      [0.88, 0.735],
    ],
    surface: 'cave_stone',
    charScaleHeightV: 0.185,
    charWorldScale: makeScale(0.185),
    ambientColor: '#4c798c',
    ambientIntensity: 0.62,
    waterRect: [0.3, 0.72, 0.86, 0.96],
    lights: [
      { id: 'spectral_fissure', u: 0.28, v: 0.465, color: '#3EC6D8', intensity: 1.05, radius: 6.2, flicker: true },
      { id: 'ocean_arch', u: 0.705, v: 0.305, color: '#A8DCE8', intensity: 0.95, radius: 8.5, flicker: false },
      { id: 'cavern_pool', u: 0.545, v: 0.545, color: '#4CC8D8', intensity: 0.62, radius: 5.2, flicker: true },
      { id: 'right_wall_glow', u: 0.865, v: 0.575, color: '#3EC6D8', intensity: 0.5, radius: 4.5, flicker: true },
    ],
    interactables: [
      { id: 'exit_pine_trail', label: 'PINE TRAIL', actionHint: 'BACK TO PINE RIDGE', u: 0.085, v: 0.64, badgeVOffset: -0.16, radius: 1.6, kind: 'door' },
      { id: 'sea_cave_rift', label: 'CAVERN RIFT', actionHint: 'TUNE CAVE RIFT', u: 0.54, v: 0.755, badgeVOffset: -0.28, radius: 2.2, kind: 'rift' },
      { id: 'field_log_1', label: 'FIELD LOG', actionHint: 'READ CLARA LOG', u: 0.405, v: 0.72, badgeVOffset: -0.14, radius: 1.6, kind: 'log' },
      { id: 'exit_viaduct', label: 'RELAY VIADUCT', actionHint: 'CLIMB TO VIADUCT', u: 0.855, v: 0.735, badgeVOffset: -0.16, radius: 1.7, kind: 'door' },
    ],
  },

  relay_viaduct: {
    id: 'relay_viaduct',
    name: 'Relay Viaduct & Bunker',
    bgPath: 'assets/scenes/bg_relay_viaduct.webp',
    depthPath: 'assets/scenes/depth_relay_viaduct.png',
    normalPath: 'assets/scenes/normal_relay_viaduct.png',
    fgPath: 'assets/fg/fg_bridge.webp',
    fgAnchor: 'bottom',
    walkSpan: [0.02, 0.95],
    chasmGap: null,
    floorPoints: [
      [0.02, 0.548],
      [0.2, 0.546],
      [0.42, 0.544],
      [0.65, 0.544],
      [0.7, 0.548],
      [0.78, 0.555],
      [0.895, 0.575],
      [0.95, 0.585],
    ],
    surface: 'cobble',
    charScaleHeightV: 0.125,
    charWorldScale: makeScale(0.125),
    ambientColor: '#56788e',
    ambientIntensity: 0.64,
    waterRect: [0.42, 0.62, 0.58, 0.85],
    lights: [
      { id: 'lamp_1', u: 0.086, v: 0.468, color: '#F4A64A', intensity: 0.92, radius: 3.0, flicker: true },
      { id: 'lamp_2', u: 0.298, v: 0.474, color: '#F4A64A', intensity: 0.92, radius: 3.0, flicker: true },
      { id: 'lamp_3', u: 0.433, v: 0.468, color: '#F4A64A', intensity: 0.92, radius: 3.0, flicker: true },
      { id: 'lamp_4', u: 0.558, v: 0.474, color: '#F4A64A', intensity: 0.92, radius: 3.0, flicker: true },
      { id: 'lamp_5', u: 0.629, v: 0.468, color: '#F4A64A', intensity: 0.92, radius: 3.0, flicker: true },
      { id: 'bunker_door_spill', u: 0.892, v: 0.518, color: '#7CE0F4', intensity: 1.25, radius: 4.5, flicker: false },
      { id: 'tower_beacon', u: 0.838, v: 0.055, color: '#E02E24', intensity: 0.9, radius: 3.8, flicker: true },
    ],
    interactables: [
      { id: 'exit_sea_caves', label: 'SEA CAVES', actionHint: 'RETURN TO CAVES', u: 0.04, v: 0.548, badgeVOffset: -0.14, radius: 1.5, kind: 'door' },
      { id: 'signal_tower', label: 'RADIO TOWER', actionHint: 'INSPECT TOWER', u: 0.765, v: 0.555, badgeVOffset: -0.16, radius: 1.6, kind: 'tower' },
      { id: 'bunker_door', label: 'SIGNAL BUNKER', actionHint: 'ENTER BUNKER', u: 0.892, v: 0.568, badgeVOffset: -0.14, radius: 1.7, kind: 'door' },
    ],
  },

  bunker_interior: {
    id: 'bunker_interior',
    name: 'Breakwater Bunker Interior',
    bgPath: 'assets/scenes/bg_breakwater_bunker.webp',
    depthPath: 'assets/scenes/depth_breakwater_bunker.png',
    normalPath: 'assets/scenes/normal_breakwater_bunker.png',
    fgPath: null,
    fgAnchor: 'bottom',
    walkSpan: [0.08, 0.92],
    chasmGap: null,
    floorPoints: [
      [0.08, 0.868],
      [0.138, 0.865],
      [0.35, 0.868],
      [0.58, 0.868],
      [0.79, 0.865],
      [0.92, 0.868],
    ],
    surface: 'cobble',
    charScaleHeightV: 0.215,
    charWorldScale: makeScale(0.215),
    ambientColor: '#587c8e',
    ambientIntensity: 0.62,
    waterRect: [0, 0, 0, 0],
    possessionWaterRect: [0.18, 0.83, 0.72, 0.94],
    lights: [
      { id: 'win_left', u: 0.242, v: 0.61, color: '#8AB4C8', intensity: 0.62, radius: 4.5, flicker: false },
      { id: 'win_mid', u: 0.454, v: 0.61, color: '#9CCAE0', intensity: 0.75, radius: 4.8, flicker: false },
      { id: 'win_right', u: 0.662, v: 0.61, color: '#8AB4C8', intensity: 0.62, radius: 4.5, flicker: false },
      { id: 'vacuum_tubes', u: 0.79, v: 0.705, color: '#F4A842', intensity: 1.45, radius: 5.5, flicker: true },
    ],
    interactables: [
      { id: 'bunker_exit_door', label: 'EXIT BUNKER', actionHint: 'EXIT TO VIADUCT', u: 0.138, v: 0.865, badgeVOffset: -0.22, radius: 1.8, kind: 'door' },
      { id: 'moonlit_windows', label: 'STEEL WINDOWS', actionHint: 'LOOK OUTSIDE', u: 0.5, v: 0.868, badgeVOffset: -0.2, radius: 1.8, kind: 'talk' },
      { id: 'tape_deck', label: '1947 TAPE CONSOLE', actionHint: 'SYNC TAPE REEL', u: 0.802, v: 0.865, badgeVOffset: -0.2, radius: 1.9, kind: 'tape_reel' },
    ],
  },
};
