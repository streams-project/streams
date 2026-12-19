import { drawAllCharacters } from './characters.js';
import { findNode } from './data/story.js';
import { WORLD_LOCATIONS, sampleWalkY } from './data/world.js';
import {
  FLAGS,
  type GameState,
  type LocationId,
  type WorldHotspot,
  type WorldLocation,
} from './types.js';

export const STAGE_W = 1280;
export const STAGE_H = 720;
export const LETTERBOX_H = 32;

export class AssetStore {
  public scenes = new Map<LocationId, HTMLImageElement>();
  public photos: HTMLImageElement[] = [];
  public mapImage: HTMLImageElement | null = null;
  private totalCount = 0;
  private loadedCount = 0;

  public preloadAll(photosPaths: string[]): void {
    const locIds = Object.keys(WORLD_LOCATIONS) as LocationId[];
    this.totalCount = locIds.length + photosPaths.length + 1;

    for (const id of locIds) {
      const img = new Image();
      img.onload = () => {
        this.loadedCount++;
      };
      img.onerror = () => {
        this.loadedCount++;
      };
      img.src = `./${WORLD_LOCATIONS[id].sceneImage}`;
      this.scenes.set(id, img);
    }

    const mapImg = new Image();
    mapImg.onload = () => {
      this.loadedCount++;
    };
    mapImg.onerror = () => {
      this.loadedCount++;
    };
    mapImg.src = './assets/map_paper_breakwater.webp';
    this.mapImage = mapImg;

    this.photos = photosPaths.map((rel) => {
      const img = new Image();
      img.onload = () => {
        this.loadedCount++;
      };
      img.onerror = () => {
        this.loadedCount++;
      };
      img.src = `./${rel}`;
      return img;
    });
  }

  public isReady(): boolean {
    return this.totalCount > 0 && this.loadedCount >= this.totalCount;
  }
}

export function isHotspotVisible(h: WorldHotspot, state: GameState): boolean {
  if (h.requiresFlag && !state.flags[h.requiresFlag]) {
    return false;
  }
  if (h.hideIfFlag && state.flags[h.hideIfFlag]) {
    return false;
  }
  if (h.kind.type === 'ambient') {
    return false;
  }
  if (h.kind.type === 'log' && state.logsFound.includes(h.kind.logId)) {
    return false;
  }
  if (h.kind.type === 'photo' && state.photosFound.includes(h.kind.photoId)) {
    return false;
  }
  return true;
}

export function nearestVisibleHotspot(
  loc: WorldLocation,
  playerX: number,
  state: GameState,
): WorldHotspot | null {
  let best: WorldHotspot | null = null;
  let bestDist = Infinity;
  for (const h of loc.hotspots) {
    if (!isHotspotVisible(h, state)) {
      continue;
    }
    const d = Math.abs(playerX - h.x);
    if (d <= h.radius && d < bestDist) {
      bestDist = d;
      best = h;
    }
  }
  return best;
}

export function drawWorld(
  ctx: CanvasRenderingContext2D,
  assets: AssetStore,
  state: GameState,
  hoveredHotspotId: string | null,
): void {
  const loc = WORLD_LOCATIONS[state.location];
  const node = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;

  ctx.save();
  ctx.fillStyle = '#060A0D';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Camera transform: smooth zoom + pan + title/menu crane-up offset
  const zoom = state.camZoom;
  const craneOffset = state.camCraneY;
  ctx.translate(STAGE_W / 2, STAGE_H / 2);
  ctx.scale(zoom, zoom);
  ctx.translate(-STAGE_W / 2 - state.camX, -STAGE_H / 2 + craneOffset * 0.35);

  // 1. Full-res Nano Banana 1376x768 gouache backdrop stretched crisply across worldWidth
  // (y=-60..STAGE_H+60 covers full canvas even during title/menu camera crane)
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

  // Subtle ambient color wash (low alpha so full-res Nano Banana gouache plate shines clearly)
  ctx.fillStyle = hexWithAlpha(loc.ambientTint, 0.14);
  ctx.fillRect(0, -60, loc.worldWidth, STAGE_H + 120);

  // 2. Animated water shimmer (Ferry Cove / Sea Caves / Foghorn Plaza ocean)
  if (loc.waterRect) {
    const wr = loc.waterRect;
    ctx.save();
    for (let i = 0; i < 14; i++) {
      const sy = wr.y + ((i * 19 + Math.sin(state.timeSec * 0.9 + i) * 4) % wr.h);
      const sx = wr.x + ((i * 97 + Math.sin(state.timeSec * 0.6 + i * 2.1) * 28) % wr.w);
      const sw = 36 + (i % 3) * 26;
      ctx.fillStyle = `rgba(182, 224, 232, ${(0.05 + (i % 3) * 0.025).toFixed(3)})`;
      ctx.fillRect(sx, sy, sw, 2);
    }
    ctx.restore();
  }

  // 3. Drifting nocturnal coastal fog washes
  drawCoastalMist(ctx, loc, state.timeSec);

  // 4. Warm / cyan radial lamp & beacon blooms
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

  // 5. Scene-specific diegetic world accents (Rift triangle, Beacon pulses, Vault rings)
  drawLocationAccents(ctx, loc, state);

  // 6. Floating organic directional signpost arrows (`crop_01` / `s_0052`)
  if (
    state.mode === 'playing' &&
    loc.signposts &&
    (!node || !node.choices)
  ) {
    drawSignposts(ctx, loc, state.timeSec);
  }

  // 7. Interactive floor hotspot hints & characters
  if (state.mode !== 'title' && state.mode !== 'main_menu') {
    drawWorldHotspots(ctx, loc, state, hoveredHotspotId);
    drawAllCharacters(ctx, loc, state);
  }

  // 8. Drifting organic fireflies / glowing dust motes
  drawFireflies(ctx, loc, state.timeSec);

  // 9. Crimson blinking radio pip above relay/antennas during distress calls (`u_0156` / story cue)
  if (node?.radioPipSpeaker && Math.floor(state.timeSec * 3.2) % 2 === 0) {
    const pipX = state.location === 'relay_viaduct' ? 1295 : Math.min(loc.worldWidth - 180, state.playerX + 190);
    const pipY = state.location === 'relay_viaduct' ? 195 : 175;
    drawCrimsonRadioPip(ctx, pipX, pipY);
  }

  ctx.restore();

  // 10. Screen-space dimensional glitch / chromatic tear shimmer
  if (state.glitchTimer > 0) {
    drawGlitchTear(ctx, state.timeSec, state.glitchTimer);
  }

  // 11. Supernatural full-height thin white chalk world text (`I AM`, `IS. EXIT. POSSIBLE?`, `crop_02`)
  if (state.mode === 'playing' && node?.supernaturalText) {
    drawSupernaturalWorldText(
      ctx,
      node.supernaturalText,
      state.timeSec,
      Boolean(node.choices),
    );
  }

  // 12. Soft nocturnal edge vignette
  const vig = ctx.createRadialGradient(
    STAGE_W / 2,
    STAGE_H / 2,
    STAGE_W * 0.28,
    STAGE_W / 2,
    STAGE_H / 2,
    STAGE_W * 0.66,
  );
  vig.addColorStop(0, 'rgba(0,0,0,0)');
  vig.addColorStop(1, 'rgba(3, 7, 10, 0.56)');
  ctx.fillStyle = vig;
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // 13. Cinema 16:9 letterbox bars (4.4% top/bottom matching `s_0046`, `s_0052`, `crop_03`)
  ctx.fillStyle = '#000000';
  ctx.fillRect(0, 0, STAGE_W, LETTERBOX_H);
  ctx.fillRect(0, STAGE_H - LETTERBOX_H, STAGE_W, LETTERBOX_H);
}

function drawCoastalMist(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  timeSec: number,
): void {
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

function drawFireflies(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  timeSec: number,
): void {
  const z = loc.fireflyZone;
  const spanX = Math.max(100, z.x1 - z.x0);
  const spanY = Math.max(60, z.y1 - z.y0);
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  for (let i = 0; i < z.count; i++) {
    const seed = i * 73.13;
    const fx =
      z.x0 +
      ((seed * 19 + timeSec * (8 + (i % 4) * 3) * (i % 2 === 0 ? 1 : -1)) % spanX + spanX) %
        spanX;
    const fy = z.y0 + ((seed * 11 + Math.sin(timeSec * 1.1 + i) * 28) % spanY + spanY) % spanY;
    const pulse = 0.25 + 0.75 * Math.pow(0.5 + 0.5 * Math.sin(timeSec * 2.4 + i * 1.7), 2);
    const r = i % 3 === 0 ? 2.5 : 1.7;
    ctx.fillStyle = `rgba(236, 230, 152, ${(pulse * 0.75).toFixed(3)})`;
    ctx.beginPath();
    ctx.arc(fx, fy, r, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

function drawLocationAccents(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  state: GameState,
): void {
  if (loc.id === 'sea_caves') {
    const rx = 860;
    const ry = 355;
    const opened = Boolean(state.flags[FLAGS.RIFT_OPENED]);
    const pulse = Math.sin(state.timeSec * 3.8) * 6;

    ctx.save();
    // Glowing volumetric rift halo
    ctx.globalCompositeOperation = 'lighter';
    const g = ctx.createRadialGradient(rx, ry, 8, rx, ry, opened ? 175 : 95);
    g.addColorStop(0, opened ? 'rgba(197, 155, 255, 0.58)' : 'rgba(62, 198, 216, 0.42)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(rx, ry, opened ? 175 : 95, 0, Math.PI * 2);
    ctx.fill();

    // Crisp shimmering dimensional triangle
    ctx.strokeStyle = opened ? '#D2BEFF' : '#3EC6D8';
    ctx.lineWidth = opened ? 3.2 : 2.2;
    ctx.beginPath();
    ctx.moveTo(rx, ry - 92 - pulse);
    ctx.lineTo(rx - 66, ry + 54);
    ctx.lineTo(rx + 66, ry + 54);
    ctx.closePath();
    ctx.stroke();

    if (opened || state.glitchTimer > 0) {
      ctx.fillStyle = 'rgba(220, 245, 255, 0.14)';
      ctx.fill();
      ctx.strokeStyle = 'rgba(62, 198, 216, 0.48)';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.arc(rx, ry + 2, 86 + pulse * 0.7, 0, Math.PI * 2);
      ctx.stroke();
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
    const rx = 805;
    const ry = 355;
    const r = 82 + Math.sin(state.timeSec * 2.8) * 7;
    ctx.save();
    ctx.strokeStyle = 'rgba(62, 198, 216, 0.55)';
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    ctx.arc(rx, ry, r, 0, Math.PI * 2);
    ctx.stroke();
    ctx.strokeStyle = 'rgba(197, 155, 255, 0.35)';
    ctx.beginPath();
    ctx.arc(rx, ry, r * 0.65, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
  }
}

/** Tapered warm-yellow & olive-lime directional signposts (`crop_01_signposts_hud.png`). */
function drawSignposts(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  timeSec: number,
): void {
  if (!loc.signposts) {
    return;
  }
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

function drawWorldHotspots(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  state: GameState,
  hoveredHotspotId: string | null,
): void {
  const nearest = nearestVisibleHotspot(loc, state.playerX, state);
  const activeNode = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;
  const suppressLabels = Boolean(state.radioOpen || activeNode?.choices);

  for (const h of loc.hotspots) {
    if (!isHotspotVisible(h, state)) {
      continue;
    }
    const floorY = sampleWalkY(loc, h.x);
    const hy = floorY + (h.yOffset ?? -52);
    const isFocused = !suppressLabels && (nearest?.id === h.id || hoveredHotspotId === h.id);

    if (isFocused) {
      drawFocusedHotspotBox(ctx, h.x, hy - 34, hotspotLabel(h), state.timeSec);
    } else {
      // Crisp thin circular ring reticle (`crop_04` door ring & world pins)
      const col =
        h.kind.type === 'log'
          ? 'rgba(226, 180, 72, 0.82)'
          : h.kind.type === 'photo'
            ? 'rgba(62, 198, 216, 0.85)'
            : h.kind.type === 'talk'
              ? 'rgba(224, 46, 36, 0.85)'
              : 'rgba(255, 255, 255, 0.78)';
      ctx.save();
      ctx.strokeStyle = col;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.arc(h.x, hy, 10 + Math.sin(state.timeSec * 3.1 + h.x) * 1.4, 0, Math.PI * 2);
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
    case 'bonfire':
      return h.kind.label || 'BONFIRE';
    case 'rock_skip':
      return h.kind.label || 'SKIP ROCK';
    case 'tape_reel':
      return h.kind.label || 'TAPE DECK';
    case 'climb':
      return h.kind.label || 'CLIMB';
    case 'ambient':
      return '';
  }
}

/**
 * Hand-drawn rounded white-outlined interact box (`DOOR` / `INSPECT` / `JUMP`)
 * topped by the solid `#3EC6D8` cyan speech-bubble badge (`crop_05_door_reticle.png`).
 */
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
  // Soft dark backing behind wireframe so text pops cleanly over bright doors/rifts
  ctx.fillStyle = 'rgba(10, 18, 24, 0.44)';
  ctx.beginPath();
  ctx.roundRect(x, y, bw, bh, 12);
  ctx.fill();

  // Hand-sketched slightly organic white border
  ctx.strokeStyle = 'rgba(242, 244, 240, 0.94)';
  ctx.lineWidth = 2.6;
  ctx.beginPath();
  ctx.roundRect(x, y, bw, bh, 12);
  ctx.stroke();

  // Solid cyan speech-bubble badge sitting on upper-right border (`crop_05`)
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

/** Full-height tall hand-scratched white supernatural text (`crop_02_supernatural_i_am.png`). */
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
  const fontSize = hasChoices
    ? Math.min(110, len <= 12 ? 110 : 88)
    : len <= 5
      ? 430
      : len <= 12
        ? 235
        : 145;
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

function drawGlitchTear(ctx: CanvasRenderingContext2D, timeSec: number, timer: number): void {
  ctx.save();
  const alpha = Math.min(0.45, timer * 0.45);
  for (let i = 0; i < 6; i++) {
    const y = ((Math.sin(timeSec * 41 + i * 17) * 0.5 + 0.5) * (STAGE_H - 90)) + 40;
    const h = 4 + ((i * 7) % 18);
    ctx.fillStyle =
      i % 2 === 0
        ? `rgba(62, 198, 216, ${(alpha * 0.65).toFixed(3)})`
        : `rgba(197, 155, 255, ${(alpha * 0.65).toFixed(3)})`;
    ctx.fillRect(0, y, STAGE_W, h);
  }
  ctx.restore();
}

function hexWithAlpha(hex: string, alpha: number): string {
  const clean = hex.replace('#', '');
  const r = parseInt(clean.slice(0, 2), 16) || 255;
  const g = parseInt(clean.slice(2, 4), 16) || 255;
  const b = parseInt(clean.slice(4, 6), 16) || 255;
  const a = Math.max(0, Math.min(1, alpha));
  return `rgba(${r},${g},${b},${a.toFixed(3)})`;
}
