import { drawPainterlyCharacter } from '../characters.js';
import { ANOMALIES, findNode } from '../data/story.js';
import { WORLD_LOCATIONS, sampleWalkY } from '../data/world.js';
import { LETTERBOX_H, STAGE_H, STAGE_W, isHotspotVisible, nearestVisibleHotspot } from '../renderer.js';
import {
  FLAGS,
  SPEAKER_COLORS,
  type GameState,
  type LocationId,
  type SpeakerId,
  type WorldHotspot,
  type WorldLocation,
} from '../types.js';
import {
  AVAILABLE_FG_LAYERS,
  AVAILABLE_SPRITES,
  LOCATION_FG_LAYER,
  type FgLayerId,
  type SpritePose,
} from './assets_manifest.js';
import type { PostFxParams } from './postfx.js';

const GRADE_TINTS: Record<LocationId, [number, number, number]> = {
  ferry_cove: [0.88, 0.98, 1.06],
  sea_caves: [0.80, 0.98, 1.12],
  foghorn_plaza: [0.94, 1.00, 0.96],
  relay_viaduct: [0.88, 0.96, 1.08],
  pine_ridge: [0.90, 1.02, 0.94],
  signal_tower: [0.94, 0.94, 1.06],
  breakwater_bunker: [0.86, 0.92, 1.04],
  keepers_vault: [0.92, 0.88, 1.16],
};

export class ParallaxAssetStore {
  public scenes = new Map<LocationId, HTMLImageElement>();
  public photos: HTMLImageElement[] = [];
  public mapImage: HTMLImageElement | null = null;
  public sprites = new Map<string, HTMLImageElement>();
  public fgLayers = new Map<FgLayerId, HTMLImageElement>();
  private totalCount = 0;
  private loadedCount = 0;

  public preloadAll(photoPaths: string[]): void {
    const locIds = Object.keys(WORLD_LOCATIONS) as LocationId[];
    const spriteEntries: Array<[string, string]> = [];
    for (const spk of Object.keys(AVAILABLE_SPRITES) as SpeakerId[]) {
      const poses = AVAILABLE_SPRITES[spk];
      if (!poses) continue;
      for (const pose of Object.keys(poses) as SpritePose[]) {
        const rel = poses[pose];
        if (rel) spriteEntries.push([`${spk}:${pose}`, rel]);
      }
    }
    const fgEntries: Array<[FgLayerId, string]> = [];
    for (const fg of Object.keys(AVAILABLE_FG_LAYERS) as FgLayerId[]) {
      const rel = AVAILABLE_FG_LAYERS[fg];
      if (rel) fgEntries.push([fg, rel]);
    }

    this.totalCount = locIds.length + photoPaths.length + 1 + spriteEntries.length + fgEntries.length;

    const track = (img: HTMLImageElement, relPath: string) => {
      img.onload = () => {
        this.loadedCount++;
      };
      img.onerror = () => {
        this.loadedCount++;
      };
      img.src = `./${relPath}`;
    };

    for (const id of locIds) {
      const img = new Image();
      track(img, WORLD_LOCATIONS[id].sceneImage);
      this.scenes.set(id, img);
    }

    const mapImg = new Image();
    track(mapImg, 'assets/map_paper_breakwater.webp');
    this.mapImage = mapImg;

    this.photos = photoPaths.map((rel) => {
      const img = new Image();
      track(img, rel);
      return img;
    });

    for (const [key, rel] of spriteEntries) {
      const img = new Image();
      track(img, rel);
      this.sprites.set(key, img);
    }

    for (const [id, rel] of fgEntries) {
      const img = new Image();
      track(img, rel);
      this.fgLayers.set(id, img);
    }
  }

  public isReady(): boolean {
    return this.totalCount > 0 && this.loadedCount >= this.totalCount;
  }

  public getSprite(speaker: SpeakerId, pose: SpritePose): HTMLImageElement | null {
    const direct = this.sprites.get(`${speaker}:${pose}`);
    if (direct && direct.complete && direct.naturalWidth > 0) return direct;
    const idle = this.sprites.get(`${speaker}:idle`);
    if (idle && idle.complete && idle.naturalWidth > 0) return idle;
    return null;
  }
}

export function computeRadioProximity(
  location: LocationId,
  freqTenths: number,
  loopCount: number,
): number {
  let minDist = 999;
  for (const a of ANOMALIES) {
    if (a.location === location && (!a.ngPlusOnly || loopCount >= 1)) {
      minDist = Math.min(minDist, Math.abs(a.freqTenths - freqTenths));
    }
  }
  if (minDist > 18) return 0;
  return Math.max(0, Math.min(1, 1 - minDist / 18));
}

export function computePostFxParams(state: GameState): PostFxParams {
  const loc = WORLD_LOCATIONS[state.location];
  const radioProx =
    state.mode === 'playing' && state.radioOpen
      ? 0.28 + 0.72 * computeRadioProximity(state.location, state.radioFreqTenths, state.loopCount)
      : 0;
  const isPossessed =
    state.possessionActive ||
    (state.location === 'breakwater_bunker' &&
      Boolean(state.flags[FLAGS.BUNKER_POSSESSED]) &&
      !Boolean(state.flags[FLAGS.NADIA_RESOLVED]));
  const flashback = Math.max(0, Math.min(1, state.flashbackMix));
  const glitch = Math.min(1, Math.max(state.glitchTimer, isPossessed ? 0.22 : 0));

  let waterRect: [number, number, number, number] = [0, 0, 0, 0];
  if (loc.waterRect) {
    const u0 = Math.max(0, Math.min(1, (loc.waterRect.x - state.camX) / STAGE_W));
    const u1 = Math.max(0, Math.min(1, (loc.waterRect.x + loc.waterRect.w - state.camX) / STAGE_W));
    const v0 = Math.max(0, Math.min(1, loc.waterRect.y / STAGE_H));
    const v1 = Math.max(0, Math.min(1, (loc.waterRect.y + loc.waterRect.h) / STAGE_H));
    if (u1 > u0 && v1 > v0) {
      waterRect = [u0, v0, u1, v1];
    }
  } else if (isPossessed) {
    // Spectral mirror reflection puddle across lower Breakwater Bunker floor
    waterRect = [0.05, 0.72, 0.95, 0.94];
  }

  const baseTint = GRADE_TINTS[state.location];
  const gradeTint: [number, number, number] = isPossessed
    ? [1.55, 0.28, 0.25]
    : flashback > 0.05
      ? [
          baseTint[0] + (1.38 - baseTint[0]) * flashback,
          baseTint[1] + (1.12 - baseTint[1]) * flashback,
          baseTint[2] + (0.78 - baseTint[2]) * flashback,
        ]
      : baseTint;

  const bloomStrength =
    flashback > 0.05
      ? 0.92 * flashback + 0.36 * (1 - flashback)
      : state.location === 'sea_caves' || state.location === 'keepers_vault'
        ? 0.58 + (state.riftStage >= 3 ? 0.22 : 0)
        : 0.36;

  return {
    timeSec: state.timeSec,
    radioIntensity: radioProx,
    glitch,
    bloomStrength,
    gradeTint,
    waterRect,
    vignette: isPossessed ? 0.58 : flashback > 0.05 ? 0.16 : 0.36,
    grain: flashback > 0.05 ? 0.015 : 0.032,
    flashback,
  };
}

/**
 * True 4-Plane 2.5D Multi-Plane World Compositor:
 * - Plane 0 (0.35x): Twilight starfield & high drifting coastal cloud wisps
 * - Plane 1 (1.0x): Full-res 1376x768 Nano Banana gouache plate, radial light blooms, rift, signposts
 * - Plane 2 (1.0x): Spline-grounded painted character sprites (or painterly vector fallback) with perspective scale
 * - Plane 3 (1.28x): Foreground occluding silhouettes passing in front of characters
 */
export function drawMultiPlaneWorld(
  ctx: CanvasRenderingContext2D,
  assets: ParallaxAssetStore,
  state: GameState,
  hoveredHotspotId: string | null,
): void {
  const loc = WORLD_LOCATIONS[state.location];
  const node = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;
  const craneOffset = state.camCraneY;
  const zoom = state.camZoom;

  ctx.save();
  ctx.fillStyle = '#05090C';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Plane 0: Parallax 0.35x high sky stars & soft moonlit cloud drift
  ctx.save();
  ctx.translate(-state.camX * 0.35, craneOffset * 0.14);
  for (let i = 0; i < 38; i++) {
    const sx = (i * 193 + 47) % (STAGE_W + 300);
    const sy = 38 + ((i * 89) % 210);
    const tw = 0.25 + 0.55 * (0.5 + 0.5 * Math.sin(state.timeSec * 1.4 + i * 2.3));
    ctx.fillStyle = `rgba(220, 236, 240, ${tw.toFixed(3)})`;
    ctx.fillRect(sx, sy, 2, 2);
  }
  ctx.restore();

  // Camera transform for Planes 1 & 2
  ctx.save();
  ctx.translate(STAGE_W / 2, STAGE_H / 2);
  ctx.scale(zoom, zoom);
  ctx.translate(-STAGE_W / 2 - state.camX, -STAGE_H / 2 + craneOffset * 0.35);

  // Plane 1: Painted 1376x768 Gouache Plate
  const bg = assets.scenes.get(state.location);
  if (bg && bg.complete && bg.naturalWidth > 0) {
    ctx.drawImage(bg, 0, -60, loc.worldWidth, STAGE_H + 120);
  } else {
    const grad = ctx.createLinearGradient(0, 0, 0, STAGE_H);
    grad.addColorStop(0, '#0D1820');
    grad.addColorStop(1, '#1A2D30');
    ctx.fillStyle = grad;
    ctx.fillRect(0, -60, loc.worldWidth, STAGE_H + 120);
  }

  ctx.fillStyle = hexWithAlpha(loc.ambientTint, 0.13);
  ctx.fillRect(0, -60, loc.worldWidth, STAGE_H + 120);

  // Sweeping Ferry Cove lighthouse beam
  if (loc.id === 'ferry_cove') {
    const sweep = Math.sin(state.timeSec * 0.65) * 0.42;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    ctx.translate(290, 145);
    ctx.rotate(sweep);
    const beam = ctx.createLinearGradient(0, 0, 740, 0);
    beam.addColorStop(0, 'rgba(246, 224, 152, 0.24)');
    beam.addColorStop(1, 'rgba(246, 224, 152, 0)');
    ctx.fillStyle = beam;
    ctx.beginPath();
    ctx.moveTo(0, -8);
    ctx.lineTo(740, -110);
    ctx.lineTo(740, 110);
    ctx.lineTo(0, 8);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }

  drawEllipticalMist(ctx, loc, state.timeSec);

  // Additive radial lamp / lantern / rift blooms
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  for (let i = 0; i < loc.lights.length; i++) {
    const l = loc.lights[i];
    const flicker = l.flicker
      ? 0.88 + 0.12 * Math.sin(state.timeSec * 7.3 + i * 2.1) * Math.cos(state.timeSec * 3.1)
      : 1.0;
    const rad = l.radius * (0.97 + 0.03 * Math.sin(state.timeSec * 2.2 + i));
    const g = ctx.createRadialGradient(l.x, l.y, 4, l.x, l.y, rad);
    g.addColorStop(0, hexWithAlpha(l.color, l.intensity * flicker));
    g.addColorStop(0.45, hexWithAlpha(l.color, l.intensity * 0.42 * flicker));
    g.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(l.x, l.y, rad, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();

  drawLocationAccents(ctx, loc, state);
  drawClimbSegments(ctx, loc);
  drawDoorLightSpill(ctx, loc, state);
  drawBonfireAndSkipRock(ctx, loc, state);

  if (state.mode === 'playing' && !state.radioOpen && loc.signposts && (!node || !node.choices)) {
    drawSignposts(ctx, loc, state.timeSec);
  }

  // Plane 2: Interactive hotspots, click-to-walk cyan waymarker & depth-scaled Characters
  if (state.mode !== 'title' && state.mode !== 'main_menu') {
    drawWorldHotspots(ctx, loc, state, hoveredHotspotId);
    if (state.mode === 'playing' && state.walkTargetX !== null) {
      drawClickWalkMarker(ctx, loc, state.walkTargetX, state.playerX, state.timeSec);
    }
    drawPlane2Characters(ctx, assets, loc, state);
  }

  drawFireflies(ctx, loc, state.timeSec);

  if (node?.radioPipSpeaker && Math.floor(state.timeSec * 3.2) % 2 === 0) {
    const pipX = state.location === 'relay_viaduct' ? 1295 : Math.min(loc.worldWidth - 180, state.playerX + 190);
    const pipY = state.location === 'relay_viaduct' ? 195 : 175;
    drawCrimsonRadioPip(ctx, pipX, pipY);
  }

  ctx.restore();

  // Plane 3 (Z=+1, parallax 1.28x): Foreground occluding silhouettes passing IN FRONT OF characters!
  drawPlane3Foreground(ctx, assets, loc, state);

  // Supernatural world text (`I AM`, `IS. EXIT. POSSIBLE?`)
  if (state.mode === 'playing' && node?.supernaturalText) {
    drawSupernaturalWorldText(ctx, node.supernaturalText, state.timeSec, Boolean(node.choices));
  }

  // Soft transition crossfade curtain when warping between locations
  if (state.fadeAlpha > 0.01) {
    ctx.fillStyle = `rgba(4, 7, 10, ${Math.min(1, state.fadeAlpha).toFixed(3)})`;
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);
  }

  // Cinema 16:9 letterbox bars (32px top/bottom)
  ctx.fillStyle = '#000000';
  ctx.fillRect(0, 0, STAGE_W, LETTERBOX_H);
  ctx.fillRect(0, STAGE_H - LETTERBOX_H, STAGE_W, LETTERBOX_H);
  ctx.restore();
}

function drawPlane2Characters(
  ctx: CanvasRenderingContext2D,
  assets: ParallaxAssetStore,
  loc: WorldLocation,
  state: GameState,
): void {
  const primaryLight = loc.lights[0];
  const rim = primaryLight ? `${primaryLight.color}44` : null;

  const drawOne = (
    speaker: SpeakerId,
    x: number,
    facing: -1 | 1,
    walkPhase: number,
    jumpArc = 0,
  ) => {
    const footY = sampleWalkY(loc, x);
    const depthScale = Math.max(0.90, Math.min(1.06, 0.96 + (footY - 430) * 0.00035));
    const isSpeaking = state.speakingSpeaker === speaker;
    const isSitting = speaker === 'Maren' && state.sittingAtBonfire;
    const isClimbing = speaker === 'Maren' && state.climbProgress > 0;
    const pose: SpritePose =
      speaker === 'Maren' && state.radioOpen
        ? 'radio'
        : walkPhase > 0
          ? Math.floor(walkPhase / 8) % 2 === 0
            ? 'walk1'
            : 'walk2'
          : isSpeaking
            ? 'talk'
            : 'idle';

    const sprite = assets.getSprite(speaker, pose);
    if (sprite && !isSitting && !isClimbing) {
      drawPaintedSpriteCharacter(
        ctx,
        sprite,
        speaker,
        x,
        footY,
        facing,
        walkPhase,
        state.timeSec,
        depthScale,
        isSpeaking,
        jumpArc,
      );
      return;
    }

    ctx.save();
    ctx.translate(x, footY);
    ctx.scale(depthScale, depthScale);
    ctx.translate(-x, -footY);
    drawPainterlyCharacter(
      ctx,
      speaker,
      x,
      footY,
      facing,
      walkPhase,
      state.timeSec,
      isSpeaking,
      rim,
      jumpArc,
      isSitting ? 'sit' : isClimbing ? 'climb' : 'normal',
    );
    ctx.restore();
  };

  if (loc.npcSpawns) {
    for (const npc of loc.npcSpawns) {
      if (npc.hideIfFlag && state.flags[npc.hideIfFlag]) continue;
      if (npc.id === 'Callum' && state.act !== 'flashback') continue;
      drawOne(npc.id, npc.x, npc.facing, 0);
    }
  }

  const tobyFacing: -1 | 1 = state.playerX >= state.tobyX ? 1 : -1;
  const tobyWalking = Math.abs(state.playerX - state.tobyX) > 76 ? state.walkPhase + 5 : 0;
  drawOne('Toby', state.tobyX, tobyFacing, tobyWalking);

  const jumpArc = state.jumpTimer > 0 ? Math.sin((1 - state.jumpTimer / 0.55) * Math.PI) * 58 : 0;
  drawOne('Maren', state.playerX, state.playerFacing, state.walkPhase, jumpArc);
}

function drawPaintedSpriteCharacter(
  ctx: CanvasRenderingContext2D,
  sprite: HTMLImageElement,
  speaker: SpeakerId,
  worldX: number,
  footY: number,
  facing: -1 | 1,
  walkPhase: number,
  timeSec: number,
  scale: number,
  isSpeaking: boolean,
  jumpArc: number,
): void {
  const spriteW = 78 * scale;
  const spriteH = 114 * scale;
  const bob =
    walkPhase > 0
      ? Math.abs(Math.sin(walkPhase * 0.28)) * 3.5
      : Math.sin(timeSec * 2.1 + worldX * 0.05) * 1.1;

  ctx.save();
  // Grounded elliptical shadow
  const shadowAlpha = Math.max(0.20, 0.54 - jumpArc * 0.004);
  ctx.fillStyle = `rgba(4, 8, 12, ${shadowAlpha.toFixed(3)})`;
  ctx.beginPath();
  ctx.ellipse(worldX, footY + 2, 18 * scale, 5 * scale, 0, 0, Math.PI * 2);
  ctx.fill();

  ctx.translate(worldX, footY - jumpArc - bob + 4);
  ctx.scale(facing, 1);
  ctx.drawImage(sprite, -spriteW / 2, -spriteH, spriteW, spriteH);
  ctx.restore();

  if (isSpeaking) {
    ctx.save();
    const by = footY - jumpArc - spriteH - 18 + Math.sin(timeSec * 5.2) * 2.2;
    ctx.fillStyle = SPEAKER_COLORS[speaker];
    ctx.beginPath();
    ctx.roundRect(worldX - 11, by - 9, 22, 16, 5);
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(worldX - 4, by + 7);
    ctx.lineTo(worldX, by + 13);
    ctx.lineTo(worldX + 4, by + 7);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }
}

function drawPlane3Foreground(
  ctx: CanvasRenderingContext2D,
  assets: ParallaxAssetStore,
  loc: WorldLocation,
  state: GameState,
): void {
  if (state.mode === 'title' || state.mode === 'main_menu') {
    return;
  }
  const cfg = LOCATION_FG_LAYER[loc.id];
  const img = cfg ? assets.fgLayers.get(cfg.id) : undefined;
  const fgShift = -state.camX * 1.26;

  ctx.save();
  ctx.translate(fgShift, state.camCraneY * 0.48);
  ctx.filter = 'blur(2px)';

  if (cfg && img && img.complete && img.naturalWidth > 0) {
    if (cfg.id === 'fg_cave') {
      // Full-frame overhanging stalactite & cavern rock arch framing the foreground
      ctx.globalAlpha = 0.86;
      ctx.drawImage(img, -40, 0, loc.worldWidth + 160, STAGE_H);
    } else if (cfg.id === 'fg_bridge') {
      // Low stone foreground parapet framing only the bottom 135px edge
      ctx.globalAlpha = 0.82;
      const drawW = 540 * cfg.scale;
      const drawH = 220 * cfg.scale;
      ctx.drawImage(img, 140, STAGE_H - 135, drawW, drawH);
      ctx.save();
      ctx.translate(loc.worldWidth - 180, STAGE_H - 135);
      ctx.scale(-1, 1);
      ctx.drawImage(img, -drawW / 2, 0, drawW, drawH);
      ctx.restore();
    } else if (cfg.id === 'fg_pier') {
      // Timber pier pilings, rope & marsh reeds along lower dock edge
      ctx.globalAlpha = 0.86;
      const drawW = 520 * cfg.scale;
      const drawH = 210 * cfg.scale;
      ctx.drawImage(img, 20, STAGE_H - drawH + 12, drawW, drawH);
      ctx.drawImage(img, loc.worldWidth - drawW + 40, STAGE_H - drawH + 12, drawW, drawH);
    } else {
      // Flanking twisted coastal pine silhouettes framing left and right edges behind top letterbox
      ctx.globalAlpha = 0.88;
      const drawW = 540 * cfg.scale;
      const drawH = STAGE_H - 10;
      ctx.drawImage(img, -48, 0, drawW, drawH);
      ctx.save();
      ctx.translate(loc.worldWidth + 48, 0);
      ctx.scale(-1, 1);
      ctx.drawImage(img, 0, 0, drawW, drawH);
      ctx.restore();
    }
  }
  ctx.filter = 'none';
  ctx.restore();
}

function drawEllipticalMist(ctx: CanvasRenderingContext2D, loc: WorldLocation, timeSec: number): void {
  ctx.save();
  for (let i = 0; i < 4; i++) {
    const bandY = 430 + i * 58 + Math.sin(timeSec * 0.35 + i) * 10;
    const shiftX = ((timeSec * (14 + i * 5)) % (loc.worldWidth + 500)) - 150;
    const rx = 340;
    const ry = 46;
    ctx.save();
    ctx.translate(shiftX, bandY);
    ctx.scale(1, ry / rx);
    const grad = ctx.createRadialGradient(0, 0, 10, 0, 0, rx);
    grad.addColorStop(0, `rgba(148, 184, 188, ${(loc.fogAlpha * 0.45).toFixed(3)})`);
    grad.addColorStop(0.6, `rgba(136, 172, 178, ${(loc.fogAlpha * 0.18).toFixed(3)})`);
    grad.addColorStop(1, 'rgba(130, 168, 174, 0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(0, 0, rx, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }
  ctx.restore();
}

function drawFireflies(ctx: CanvasRenderingContext2D, loc: WorldLocation, timeSec: number): void {
  const z = loc.fireflyZone;
  const spanX = Math.max(100, z.x1 - z.x0);
  const spanY = Math.max(60, z.y1 - z.y0);
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  for (let i = 0; i < z.count; i++) {
    const seed = i * 73.13;
    const fx =
      z.x0 +
      ((seed * 19 + timeSec * (8 + (i % 4) * 3) * (i % 2 === 0 ? 1 : -1)) % spanX + spanX) % spanX;
    const fy = z.y0 + ((seed * 11 + Math.sin(timeSec * 1.1 + i) * 28) % spanY + spanY) % spanY;
    const pulse = 0.25 + 0.75 * Math.pow(0.5 + 0.5 * Math.sin(timeSec * 2.4 + i * 1.7), 2);
    const r = i % 3 === 0 ? 2.6 : 1.8;
    ctx.fillStyle = `rgba(236, 230, 152, ${(pulse * 0.78).toFixed(3)})`;
    ctx.beginPath();
    ctx.arc(fx, fy, r, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

function drawLocationAccents(ctx: CanvasRenderingContext2D, loc: WorldLocation, state: GameState): void {
  const radioHarmonic =
    state.radioOpen ? computeRadioProximity(state.location, state.radioFreqTenths, state.loopCount) : 0;

  if (loc.id === 'sea_caves') {
    const rx = 860;
    const ry = 355;
    const opened = Boolean(state.flags[FLAGS.RIFT_OPENED]);
    const stage: 0 | 1 | 2 | 3 | 4 = opened ? 3 : state.riftStage === 0 ? 1 : state.riftStage;
    const pulse = Math.sin(state.timeSec * (4.2 + radioHarmonic * 2.6)) * (5 + radioHarmonic * 4);

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';

    if (stage <= 1) {
      // Stage 1: Dormant pale-yellow micro-triangle casting a thin leftward golden ray
      const ray = ctx.createLinearGradient(rx, ry, rx - 340, ry);
      ray.addColorStop(0, 'rgba(226, 180, 72, 0.34)');
      ray.addColorStop(1, 'rgba(226, 180, 72, 0)');
      ctx.fillStyle = ray;
      ctx.beginPath();
      ctx.moveTo(rx - 14, ry - 6);
      ctx.lineTo(rx - 340, ry - 28);
      ctx.lineTo(rx - 340, ry + 28);
      ctx.lineTo(rx - 14, ry + 6);
      ctx.closePath();
      ctx.fill();

      ctx.strokeStyle = '#E2B448';
      ctx.shadowColor = '#E2B448';
      ctx.shadowBlur = 10;
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      ctx.moveTo(rx, ry - 28 - pulse * 0.4);
      ctx.lineTo(rx - 22, ry + 16);
      ctx.lineTo(rx + 22, ry + 16);
      ctx.closePath();
      ctx.stroke();
    } else if (stage === 2) {
      // Stage 2 (94.2 MHz locked): Expanding emerald cone + crimson oscillating vertical crack
      const cone = ctx.createRadialGradient(rx, ry, 10, rx, ry, 195);
      cone.addColorStop(0, 'rgba(25, 216, 122, 0.34)');
      cone.addColorStop(0.6, 'rgba(224, 46, 36, 0.16)');
      cone.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = cone;
      ctx.beginPath();
      ctx.arc(rx, ry, 195, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = '#E02E24';
      ctx.shadowColor = '#E02E24';
      ctx.shadowBlur = 14;
      ctx.lineWidth = 3.0;
      ctx.beginPath();
      for (let step = 0; step <= 16; step++) {
        const f = step / 16;
        const wy = ry - 72 + f * 124;
        const wx = rx + Math.sin(f * 16 + state.timeSec * 24) * 14 * Math.sin(f * Math.PI);
        if (step === 0) ctx.moveTo(wx, wy);
        else ctx.lineTo(wx, wy);
      }
      ctx.stroke();

      ctx.strokeStyle = 'rgba(72, 245, 178, 0.68)';
      ctx.lineWidth = 2.0;
      ctx.beginPath();
      ctx.moveTo(rx, ry - 64 - pulse * 0.5);
      ctx.lineTo(rx - 44, ry + 36);
      ctx.lineTo(rx + 44, ry + 36);
      ctx.closePath();
      ctx.stroke();
    } else {
      // Stage 3 & 4 (96.4 MHz / Open): Blazing neon-emerald plane + 3 amber corner micro-triangles + crimson cracks
      const topPt = { x: rx, y: ry - 94 - pulse };
      const leftPt = { x: rx - 68, y: ry + 54 };
      const rightPt = { x: rx + 68, y: ry + 54 };

      const spill = ctx.createRadialGradient(rx, ry + 75, 16, rx, ry + 75, 290);
      spill.addColorStop(0, 'rgba(25, 216, 122, 0.36)');
      spill.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = spill;
      ctx.beginPath();
      ctx.arc(rx, ry + 75, 290, 0, Math.PI * 2);
      ctx.fill();

      ctx.beginPath();
      ctx.moveTo(topPt.x, topPt.y);
      ctx.lineTo(leftPt.x, leftPt.y);
      ctx.lineTo(rightPt.x, rightPt.y);
      ctx.closePath();
      ctx.fillStyle = 'rgba(25, 216, 122, 0.36)';
      ctx.fill();

      const core = ctx.createRadialGradient(rx, ry - 4, 4, rx, ry - 4, 46);
      core.addColorStop(0, 'rgba(255, 184, 128, 0.42)');
      core.addColorStop(1, 'rgba(25, 216, 122, 0)');
      ctx.fillStyle = core;
      ctx.fill();

      ctx.shadowColor = '#19D87A';
      ctx.shadowBlur = 22;
      ctx.strokeStyle = '#B8FFE2';
      ctx.lineWidth = 3.2;
      ctx.stroke();

      ctx.shadowColor = '#FF4E2E';
      ctx.shadowBlur = 8;
      ctx.strokeStyle = '#FF4E2E';
      ctx.lineWidth = 2.0;
      for (let thread = -1; thread <= 1; thread += 2) {
        ctx.beginPath();
        for (let step = 0; step <= 14; step++) {
          const frac = step / 14;
          const wy = topPt.y + 18 + frac * (leftPt.y - topPt.y - 24);
          const amp = (1 - Math.abs(frac - 0.5) * 1.4) * 12;
          const wx = rx + Math.sin(frac * 18 + state.timeSec * 22 + thread * 1.7) * amp + thread * 3;
          if (step === 0) ctx.moveTo(wx, wy);
          else ctx.lineTo(wx, wy);
        }
        ctx.stroke();
      }

      ctx.shadowColor = '#F0A830';
      ctx.shadowBlur = 10;
      ctx.strokeStyle = '#F0A830';
      ctx.lineWidth = 1.8;
      for (const v of [topPt, leftPt, rightPt]) {
        const s = 10;
        ctx.beginPath();
        ctx.moveTo(v.x, v.y - s);
        ctx.lineTo(v.x - s * 0.85, v.y + s * 0.65);
        ctx.lineTo(v.x + s * 0.85, v.y + s * 0.65);
        ctx.closePath();
        ctx.stroke();
      }
    }
    ctx.restore();
  } else if (loc.id === 'signal_tower') {
    const blink = Math.floor(state.timeSec * 2) % 2 === 0;
    ctx.save();
    ctx.fillStyle = blink ? '#E02E24' : '#E2B448';
    ctx.beginPath();
    ctx.arc(820, 88, 6.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  } else if (loc.id === 'keepers_vault') {
    // Inverted neon-emerald floating void-triangle (`▽`) + volumetric rays + flickering crimson spirit pillars
    const rx = 790;
    const ry = 250 + Math.sin(state.timeSec * 2.2) * 8;
    const halfW = 148;
    const h = 112;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';

    // Volumetric downward emerald light cone
    const beam = ctx.createLinearGradient(rx, ry, rx, ry + 340);
    beam.addColorStop(0, 'rgba(25, 216, 122, 0.34)');
    beam.addColorStop(1, 'rgba(25, 216, 122, 0)');
    ctx.fillStyle = beam;
    ctx.beginPath();
    ctx.moveTo(rx - halfW * 0.7, ry);
    ctx.lineTo(rx + halfW * 0.7, ry);
    ctx.lineTo(rx + halfW * 1.45, ry + 340);
    ctx.lineTo(rx - halfW * 1.45, ry + 340);
    ctx.closePath();
    ctx.fill();

    // Inverted void-triangle (`▽`)
    ctx.fillStyle = 'rgba(25, 216, 122, 0.36)';
    ctx.strokeStyle = '#B8FFE2';
    ctx.shadowColor = '#19D87A';
    ctx.shadowBlur = 24;
    ctx.lineWidth = 3.4;
    ctx.beginPath();
    ctx.moveTo(rx - halfW, ry - h * 0.35);
    ctx.lineTo(rx + halfW, ry - h * 0.35);
    ctx.lineTo(rx, ry + h * 0.72);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    // Flickering crimson-red spirit pillars flanking floor beneath vault triangle
    for (const px of [rx - 220, rx + 210]) {
      const py = 595;
      const flick = 0.8 + 0.25 * Math.sin(state.timeSec * 9.5 + px);
      const pillar = ctx.createRadialGradient(px, py - 42, 6, px, py - 42, 85 * flick);
      pillar.addColorStop(0, 'rgba(255, 75, 58, 0.82)');
      pillar.addColorStop(0.5, 'rgba(224, 46, 36, 0.36)');
      pillar.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = pillar;
      ctx.beginPath();
      ctx.arc(px, py - 42, 85 * flick, 0, Math.PI * 2);
      ctx.fill();

      ctx.fillStyle = 'rgba(255, 110, 88, 0.78)';
      ctx.beginPath();
      ctx.moveTo(px - 10, py);
      ctx.quadraticCurveTo(px - 6, py - 68 * flick, px, py - 96 * flick);
      ctx.quadraticCurveTo(px + 6, py - 68 * flick, px + 10, py);
      ctx.closePath();
      ctx.fill();
    }
    ctx.restore();
  }
}

function drawClimbSegments(ctx: CanvasRenderingContext2D, loc: WorldLocation): void {
  if (!loc.climbSegments) return;
  ctx.save();
  ctx.strokeStyle = 'rgba(210, 218, 212, 0.55)';
  ctx.lineWidth = 2.2;
  for (const seg of loc.climbSegments) {
    if (seg.kind === 'ladder') {
      ctx.beginPath();
      ctx.moveTo(seg.x0 - 10, seg.y0);
      ctx.lineTo(seg.x1 - 10, seg.y1);
      ctx.moveTo(seg.x0 + 10, seg.y0);
      ctx.lineTo(seg.x1 + 10, seg.y1);
      for (let i = 1; i <= 7; i++) {
        const t = i / 8;
        const rx = seg.x0 + (seg.x1 - seg.x0) * t;
        const ry = seg.y0 + (seg.y1 - seg.y0) * t;
        ctx.moveTo(rx - 10, ry);
        ctx.lineTo(rx + 10, ry);
      }
      ctx.stroke();
    }
  }
  ctx.restore();
}

function drawDoorLightSpill(ctx: CanvasRenderingContext2D, loc: WorldLocation, state: GameState): void {
  if (!state.doorSwing) return;
  const ds = state.doorSwing;
  const p = Math.max(0, Math.min(1, ds.t / 0.4));
  const dy = sampleWalkY(loc, ds.x);
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  const spillCol = loc.doorLightSpill?.color ?? '#FFD78E';
  ctx.fillStyle = hexWithAlpha(spillCol, 0.42 * p);
  ctx.beginPath();
  ctx.moveTo(ds.x - 16, dy - 105);
  ctx.lineTo(ds.x + 18, dy - 105);
  ctx.lineTo(ds.x + 64 * p, dy + 8);
  ctx.lineTo(ds.x - 52 * p, dy + 8);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

function drawBonfireAndSkipRock(ctx: CanvasRenderingContext2D, loc: WorldLocation, state: GameState): void {
  const bf = loc.bonfire ?? (loc.id === 'ferry_cove' ? { x: 680, y: 554 } : undefined);
  if (bf) {
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    const flick = 0.85 + 0.2 * Math.sin(state.timeSec * 11.3);
    const glow = ctx.createRadialGradient(bf.x, bf.y - 12, 4, bf.x, bf.y - 12, 115 * flick);
    glow.addColorStop(0, 'rgba(255, 122, 40, 0.65)');
    glow.addColorStop(0.5, 'rgba(255, 122, 40, 0.22)');
    glow.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = glow;
    ctx.beginPath();
    ctx.arc(bf.x, bf.y - 12, 115 * flick, 0, Math.PI * 2);
    ctx.fill();

    // Flame tongues + rising sparks
    ctx.fillStyle = 'rgba(255, 152, 64, 0.86)';
    for (let f = -1; f <= 1; f++) {
      const h = (20 + (f === 0 ? 10 : 0)) * flick;
      ctx.beginPath();
      ctx.moveTo(bf.x + f * 7 - 5, bf.y);
      ctx.quadraticCurveTo(bf.x + f * 9, bf.y - h, bf.x + f * 4, bf.y - h - 4);
      ctx.quadraticCurveTo(bf.x + f * 7 + 5, bf.y - h * 0.4, bf.x + f * 7 + 5, bf.y);
      ctx.fill();
    }
    for (let s = 0; s < 5; s++) {
      const phase = (state.timeSec * 1.4 + s * 0.23) % 1;
      const sx = bf.x + Math.sin(phase * 8 + s) * 14;
      const sy = bf.y - 12 - phase * 65;
      ctx.fillStyle = `rgba(255, 200, 110, ${(1 - phase).toFixed(3)})`;
      ctx.fillRect(sx, sy, 2.5, 2.5);
    }
    ctx.restore();
  }

  if (state.skipRockState?.active) {
    const sr = state.skipRockState;
    const prog = sr.t / 1.35;
    const rx = sr.startX + prog * 260;
    const bounceWave = Math.abs(Math.sin(prog * Math.PI * 4));
    const ry = sr.startY - bounceWave * 36 * (1 - prog * 0.6);
    ctx.save();
    ctx.fillStyle = '#D8E2E0';
    ctx.beginPath();
    ctx.arc(rx, ry, 3.2, 0, Math.PI * 2);
    ctx.fill();

    // Expanding water ripple rings at bounce spots
    for (let b = 0; b < sr.bounces; b++) {
      const bx = sr.startX + ((b + 1) / 4) * 260;
      const age = Math.max(0, prog - (b + 1) / 4);
      if (age > 0 && age < 0.55) {
        const rad = 6 + age * 80;
        ctx.strokeStyle = `rgba(56, 242, 200, ${(1 - age / 0.55).toFixed(3)})`;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.ellipse(bx, sr.startY + 2, rad, rad * 0.35, 0, 0, Math.PI * 2);
        ctx.stroke();
      }
    }
    ctx.restore();
  }
}

function drawSignposts(ctx: CanvasRenderingContext2D, loc: WorldLocation, timeSec: number): void {
  if (!loc.signposts) return;
  for (const post of loc.signposts) {
    const baseY = Math.max(96, Math.min(205, post.y - 84));
    post.plates.forEach((plate, idx) => {
      const py = baseY + idx * 58 + Math.sin(timeSec * 1.4 + idx) * 1.2;
      const w = Math.max(210, plate.label.length * 14 + 62);
      const h = 44;
      const tip = 26;
      const px = post.x - w / 2;

      ctx.save();
      ctx.fillStyle = plate.color;
      ctx.shadowColor = 'rgba(0,0,0,0.45)';
      ctx.shadowBlur = 8;
      ctx.beginPath();
      if (plate.dir === 'right') {
        ctx.moveTo(px, py);
        ctx.lineTo(px + w - tip, py);
        ctx.lineTo(px + w, py + h / 2);
        ctx.lineTo(px + w - tip, py + h);
        ctx.lineTo(px, py + h);
      } else {
        ctx.moveTo(px + tip, py);
        ctx.lineTo(px + w, py);
        ctx.lineTo(px + w, py + h);
        ctx.lineTo(px + tip, py + h);
        ctx.lineTo(px, py + h / 2);
      }
      ctx.closePath();
      ctx.fill();
      ctx.shadowBlur = 0;

      ctx.fillStyle = '#F6F7EE';
      ctx.font = '700 31px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      const textX = plate.dir === 'right' ? px + (w - tip) * 0.52 : px + tip + (w - tip) * 0.48;
      ctx.fillText(plate.label, textX, py + h / 2 + 2);
      ctx.restore();
    });
  }
}

/** Click-to-walk glowing cyan inverted triangle waymarker (`▽`). */
function drawClickWalkMarker(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  targetX: number,
  playerX: number,
  timeSec: number,
): void {
  const dist = Math.abs(targetX - playerX);
  const fade = Math.max(0, Math.min(1, (dist - 8) / 36));
  if (fade <= 0.02) return;
  const wy = sampleWalkY(loc, targetX) - 12 + Math.sin(timeSec * 6.0) * 3.5;
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  ctx.globalAlpha = fade * 0.92;
  ctx.strokeStyle = '#4BE3F0';
  ctx.fillStyle = 'rgba(75, 227, 240, 0.28)';
  ctx.shadowColor = '#4BE3F0';
  ctx.shadowBlur = 10;
  ctx.lineWidth = 2.0;
  ctx.beginPath();
  ctx.moveTo(targetX - 9, wy - 10);
  ctx.lineTo(targetX + 9, wy - 10);
  ctx.lineTo(targetX, wy + 4);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.restore();
}

function drawWorldHotspots(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  state: GameState,
  hoveredHotspotId: string | null,
): void {
  const nearest = nearestVisibleHotspot(loc, state.playerX, state);
  const activeNode = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;
  const suppressLabels = Boolean(state.radioOpen || activeNode?.choices);

  const focusedId = suppressLabels ? null : (hoveredHotspotId ?? nearest?.id ?? null);
  for (const h of loc.hotspots) {
    if (h.kind.type === 'ambient') continue;
    if (!isHotspotVisible(h, state)) continue;
    const floorY = sampleWalkY(loc, h.x);
    const hy = floorY + (h.yOffset ?? -52);
    const isFocused = focusedId === h.id;

    if (isFocused) {
      drawFocusedHotspotBox(ctx, h.x, floorY - 146, hotspotLabel(h), state.timeSec);
    } else if (
      h.kind.type === 'path' ||
      h.kind.type === 'climb' ||
      h.kind.type === 'bonfire' ||
      h.kind.type === 'rock_skip' ||
      h.kind.type === 'tape_reel'
    ) {
      // Glowing cyan/mint inverted triangle interactive waymarker (`▽`, `#38F2C8`)
      const wy = hy - 8 + Math.sin(state.timeSec * 2.8 + h.x) * 4;
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      ctx.strokeStyle = '#38F2C8';
      ctx.fillStyle = 'rgba(56, 242, 200, 0.25)';
      ctx.shadowColor = '#38F2C8';
      ctx.shadowBlur = 8;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(h.x - 8, wy - 7);
      ctx.lineTo(h.x + 8, wy - 7);
      ctx.lineTo(h.x, wy + 5);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    } else {
      const col =
        h.kind.type === 'log'
          ? 'rgba(226, 180, 72, 0.58)'
          : h.kind.type === 'photo'
            ? 'rgba(62, 198, 216, 0.58)'
            : h.kind.type === 'talk'
              ? 'rgba(224, 46, 36, 0.58)'
              : 'rgba(255, 255, 255, 0.52)';
      ctx.save();
      ctx.strokeStyle = col;
      ctx.lineWidth = 1.9;
      ctx.beginPath();
      ctx.arc(h.x, hy, 9 + Math.sin(state.timeSec * 3.1 + h.x) * 1.1, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }
  }
}

function hotspotLabel(h: WorldHotspot): string {
  switch (h.kind.type) {
    case 'door':
      return h.kind.label || 'DOOR';
    case 'path':
      return h.kind.label || 'PATH';
    case 'jump':
      return h.kind.label || 'JUMP';
    case 'talk':
      return h.kind.label || 'TALK';
    case 'log':
      return h.kind.label || 'LETTER';
    case 'photo':
      return h.kind.label || 'PHOTO';
    case 'inspect':
      return h.kind.label || 'INSPECT';
    case 'ambient':
      return '';
    case 'bonfire':
      return h.kind.label || 'BONFIRE';
    case 'rock_skip':
      return h.kind.label || 'SKIP ROCK';
    case 'tape_reel':
      return h.kind.label || 'TAPE DECK';
    case 'climb':
      return h.kind.label || 'CLIMB';
  }
}

function drawFocusedHotspotBox(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  label: string,
  timeSec: number,
): void {
  const bw = Math.max(106, label.length * 16 + 44);
  const bh = 66;
  const x = cx - bw / 2;
  const y = cy - bh / 2;
  const pulse = Math.sin(timeSec * 4) * 1.2;

  ctx.save();
  ctx.fillStyle = 'rgba(10, 18, 24, 0.44)';
  ctx.beginPath();
  ctx.roundRect(x, y, bw, bh, 12);
  ctx.fill();

  ctx.strokeStyle = 'rgba(242, 244, 240, 0.94)';
  ctx.lineWidth = 2.6;
  ctx.beginPath();
  ctx.roundRect(x, y, bw, bh, 12);
  ctx.stroke();

  const bx = x + bw - 48;
  const by = y - 16 + pulse * 0.4;
  ctx.fillStyle = '#3EC6D8';
  ctx.beginPath();
  ctx.moveTo(bx + 6, by);
  ctx.lineTo(bx + 42, by);
  ctx.quadraticCurveTo(bx + 48, by, bx + 48, by + 6);
  ctx.lineTo(bx + 48, by + 23);
  ctx.quadraticCurveTo(bx + 48, by + 29, bx + 42, by + 29);
  ctx.lineTo(bx + 26, by + 29);
  ctx.lineTo(bx + 19, by + 37);
  ctx.lineTo(bx + 17, by + 29);
  ctx.lineTo(bx + 6, by + 29);
  ctx.quadraticCurveTo(bx, by + 29, bx, by + 23);
  ctx.lineTo(bx, by + 6);
  ctx.quadraticCurveTo(bx, by, bx + 6, by);
  ctx.closePath();
  ctx.fill();

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 40px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, cx, cy + 4);
  ctx.restore();
}

function drawCrimsonRadioPip(ctx: CanvasRenderingContext2D, x: number, y: number): void {
  ctx.save();
  ctx.fillStyle = '#E02E24';
  ctx.shadowColor = '#E02E24';
  ctx.shadowBlur = 12;
  ctx.beginPath();
  ctx.roundRect(x - 16, y - 12, 32, 22, 6);
  ctx.fill();
  ctx.beginPath();
  ctx.moveTo(x - 6, y + 10);
  ctx.lineTo(x, y + 18);
  ctx.lineTo(x + 4, y + 10);
  ctx.closePath();
  ctx.fill();
  ctx.shadowBlur = 0;
  ctx.fillStyle = '#FFFFFF';
  ctx.fillRect(x - 7, y - 3, 14, 4);
  ctx.restore();
}

function drawSupernaturalWorldText(
  ctx: CanvasRenderingContext2D,
  text: string,
  timeSec: number,
  hasChoices: boolean,
): void {
  ctx.save();
  const jitterX = Math.sin(timeSec * 29) * 1.2;
  const jitterY = Math.cos(timeSec * 23) * 1.0;
  const len = text.length;
  const fontSize = hasChoices ? Math.min(110, len <= 12 ? 110 : 88) : len <= 5 ? 430 : len <= 12 ? 235 : 145;
  const cy = hasChoices ? STAGE_H * 0.76 : STAGE_H / 2 + 10;
  ctx.font = `400 ${fontSize}px "Amatic SC", sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = hasChoices ? 'rgba(255, 255, 255, 0.86)' : 'rgba(255, 255, 255, 0.94)';
  ctx.shadowColor = 'rgba(62, 198, 216, 0.48)';
  ctx.shadowBlur = 16;
  ctx.fillText(text, STAGE_W / 2 + jitterX, cy + jitterY, STAGE_W - 120);
  ctx.restore();
}

function hexWithAlpha(hex: string, alpha: number): string {
  const clean = hex.replace('#', '');
  const r = parseInt(clean.slice(0, 2), 16) || 255;
  const g = parseInt(clean.slice(2, 4), 16) || 255;
  const b = parseInt(clean.slice(4, 6), 16) || 255;
  return `rgba(${r},${g},${b},${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
}
