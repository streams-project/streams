import type { LocationId, SpeakerId } from '../types.js';

export type SpritePose = 'idle' | 'walk1' | 'walk2' | 'talk' | 'radio';

export type SurfaceKind = 'wood' | 'wet_stone' | 'cobble' | 'gravel' | 'metal';

export type FgLayerId = 'fg_pine' | 'fg_bridge' | 'fg_cave' | 'fg_pier';

export const LOCATION_SURFACE: Record<LocationId, SurfaceKind> = {
  ferry_cove: 'wood',
  sea_caves: 'wet_stone',
  foghorn_plaza: 'cobble',
  relay_viaduct: 'cobble',
  pine_ridge: 'gravel',
  signal_tower: 'metal',
  breakwater_bunker: 'metal',
  keepers_vault: 'wet_stone',
};

export const LOCATION_FG_LAYER: Partial<Record<LocationId, { id: FgLayerId; positions: number[]; yOffset: number; scale: number }>> = {
  ferry_cove: { id: 'fg_pier', positions: [180, 1440], yOffset: 36, scale: 1.0 },
  sea_caves: { id: 'fg_cave', positions: [140, 1420], yOffset: 0, scale: 1.05 },
  foghorn_plaza: { id: 'fg_pine', positions: [120, 1460], yOffset: 10, scale: 1.0 },
  relay_viaduct: { id: 'fg_pine', positions: [120, 1460], yOffset: 16, scale: 0.94 },
  pine_ridge: { id: 'fg_pine', positions: [160, 1380], yOffset: 12, scale: 1.04 },
  signal_tower: { id: 'fg_pine', positions: [130, 1450], yOffset: 18, scale: 1.0 },
  breakwater_bunker: { id: 'fg_bridge', positions: [150, 1440], yOffset: 22, scale: 0.92 },
  keepers_vault: { id: 'fg_cave', positions: [150, 1410], yOffset: 0, scale: 1.05 },
};

/**
 * Populated with verified existing sprite paths under `assets/sprites/` so zero 404s occur.
 */
export const AVAILABLE_SPRITES: Partial<Record<SpeakerId, Partial<Record<SpritePose, string>>>> = {
  Maren: {
    idle: 'assets/sprites/maren_idle.webp',
    walk1: 'assets/sprites/maren_walk1.webp',
    walk2: 'assets/sprites/maren_walk2.webp',
    radio: 'assets/sprites/maren_radio.webp',
  },
  Toby: {
    idle: 'assets/sprites/toby_idle.webp',
    walk1: 'assets/sprites/toby_walk1.webp',
    walk2: 'assets/sprites/toby_walk2.webp',
    talk: 'assets/sprites/toby_talk.webp',
  },
  Theo: {
    idle: 'assets/sprites/theo_idle.webp',
  },
  Nadia: {
    idle: 'assets/sprites/nadia_idle.webp',
  },
  Iris: {
    idle: 'assets/sprites/iris_idle.webp',
  },
  Callum: {
    idle: 'assets/sprites/callum_idle.webp',
  },
};

/**
 * Populated with verified existing foreground silhouette paths under `assets/fg/`.
 */
export const AVAILABLE_FG_LAYERS: Partial<Record<FgLayerId, string>> = {
  fg_pine: 'assets/fg/fg_pine.webp',
  fg_bridge: 'assets/fg/fg_bridge.webp',
  fg_cave: 'assets/fg/fg_cave.webp',
  fg_pier: 'assets/fg/fg_pier.webp',
};
