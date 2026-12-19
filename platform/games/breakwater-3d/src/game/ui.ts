import { STAGE_H, STAGE_W } from './controls.js';
import {
  ANOMALIES,
  FIELD_LOGS,
  OBJECTIVES,
  PHOTOS,
  buildEpilogueCards,
  findNode,
} from './story.js';
import {
  FLAGS,
  SPEAKER_COLORS,
  type AnomalyEntry,
  type ControlUsageState,
  type DialogueChoice3D,
  type DioramaZoneId,
  type GameState3D,
  type Interactable3D,
  type ProjectedUiAnchors,
  type StoryNode3D,
  type UiHitRect,
  type ZoneId,
} from './types.js';

const LETTERBOX_H = 22;

export const DIORAMA_ZONE_ORDER: DioramaZoneId[] = [
  'ferry_cove',
  'pine_trail',
  'sea_caves',
  'relay_viaduct',
  'bunker_interior',
];

export function storyZoneMatches(entryZone: ZoneId, activeZone: DioramaZoneId): boolean {
  if (entryZone === activeZone) return true;
  if (entryZone === 'bonfire_beach' && activeZone === 'ferry_cove') return true;
  if (entryZone === 'viaduct_bunker' && (activeZone === 'relay_viaduct' || activeZone === 'bunker_interior')) {
    return true;
  }
  return false;
}

export interface UiAssetStore3D {
  mapImage: HTMLImageElement | null;
  photos: HTMLImageElement[];
}

export function createUiAssetStore3D(): UiAssetStore3D {
  const loadImg = (src: string): HTMLImageElement => {
    const img = new Image();
    img.src = src;
    return img;
  };
  return {
    mapImage: loadImg('assets/map_paper_breakwater.webp'),
    photos: PHOTOS.map((p) => loadImg(p.image)),
  };
}

export function findMatchingAnomaly3D(state: GameState3D): AnomalyEntry | undefined {
  return ANOMALIES.find(
    (a) =>
      storyZoneMatches(a.zone, state.zone) &&
      (!a.ngPlusOnly || state.loopCount >= 1) &&
      Math.abs(a.freqTenths - state.radioFreqTenths) <= 3,
  );
}

export interface HudCallbacks3D {
  onStartFromTitle: () => void;
  onMenuSelect: (idx: number) => void;
  onPickChoice: (idx: 0 | 1 | 2) => void;
  onSetRadioFreq: (freqTenths: number) => void;
  onToggleRadio: () => void;
  onInteractClick: (id: string) => void;
  onTogglePauseMap: () => void;
  onPauseMenuAction: (idx: number) => void;
  onToggleMapZoom: () => void;
  onSelectGalleryItem: (idx: number) => void;
  onBack: () => void;
  onSetTapePhase: (phase: number) => void;
  onToggleSubtitles: () => void;
  onSetVolume: (kind: 'music' | 'sfx' | 'vo', val: number) => void;
  onSelectEpilogueCard: (idx: number) => void;
  onFinishEpilogue: () => void;
  onBeginNewLoop: () => void;
}

/**
 * Vertical-streaked dry-brush white chalk/paint swath used across menus and pause rails.
 */
export function drawDryBrushSwath(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  w: number,
  h: number,
): void {
  ctx.save();
  const span = w + 38;
  const x0 = cx - span / 2;

  const coreSpan = w + 10;
  const coreH = h * 0.72;
  const horiz = ctx.createLinearGradient(cx - coreSpan / 2, cy, cx + coreSpan / 2, cy);
  horiz.addColorStop(0, 'rgba(236, 237, 232, 0)');
  horiz.addColorStop(0.14, 'rgba(236, 237, 232, 0.90)');
  horiz.addColorStop(0.5, 'rgba(240, 241, 236, 0.94)');
  horiz.addColorStop(0.86, 'rgba(236, 237, 232, 0.90)');
  horiz.addColorStop(1, 'rgba(236, 237, 232, 0)');
  ctx.shadowColor = 'rgba(238, 238, 234, 0.65)';
  ctx.shadowBlur = 10;
  ctx.fillStyle = horiz;
  ctx.fillRect(cx - coreSpan / 2, cy - coreH / 2, coreSpan, coreH);
  ctx.shadowBlur = 0;

  const count = 72;
  const step = span / count;
  for (let i = 0; i < count; i++) {
    const t = i / (count - 1);
    const endTaper = Math.pow(Math.sin(t * Math.PI), 0.5);
    const n1 = Math.sin(i * 2.37 + 0.5) * 0.5 + 0.5;
    const n2 = Math.cos(i * 4.91 + 1.4) * 0.5 + 0.5;
    const colH = h * (0.64 + 0.58 * n1) * (0.42 + 0.62 * endTaper);
    const colW = 3 + ((i * 5) % 4);
    const offsetY = (n2 - 0.5) * h * 0.16;
    const x = x0 + i * step - colW * 0.5;
    const topY = cy - colH * 0.5 + offsetY;
    const peakAlpha = (0.45 + 0.45 * endTaper) * (0.72 + 0.28 * n2);

    const grad = ctx.createLinearGradient(0, topY, 0, topY + colH);
    grad.addColorStop(0, 'rgba(236, 237, 232, 0)');
    grad.addColorStop(0.22, `rgba(238, 238, 234, ${(peakAlpha * 0.92).toFixed(3)})`);
    grad.addColorStop(0.5, `rgba(240, 241, 236, ${peakAlpha.toFixed(3)})`);
    grad.addColorStop(0.78, `rgba(238, 238, 234, ${(peakAlpha * 0.92).toFixed(3)})`);
    grad.addColorStop(1, 'rgba(236, 237, 232, 0)');
    ctx.fillStyle = grad;
    ctx.fillRect(x, topY, colW, colH);
  }
  ctx.restore();
}

export class HudRenderer3D {
  private readonly ctx: CanvasRenderingContext2D;
  private readonly assets: UiAssetStore3D;
  public hits: UiHitRect[] = [];
  private lastZoneSeen: GameState3D['zone'] | null = null;
  private lastZoneChangeSec = 0;

  constructor(canvas: HTMLCanvasElement, assets: UiAssetStore3D) {
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      throw new Error('Could not acquire 2D context on #hud-canvas');
    }
    this.ctx = ctx;
    this.assets = assets;
  }

  public render(
    state: GameState3D,
    anchors: ProjectedUiAnchors,
    usage: ControlUsageState,
    activeInteractable: Interactable3D | null,
    mouseX: number,
    mouseY: number,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    this.hits = [];

    ctx.clearRect(0, 0, STAGE_W, STAGE_H);

    // Subtle letterbox during live 3D gameplay / title
    if (
      state.mode === 'title' ||
      state.mode === 'main_menu' ||
      state.mode === 'playing'
    ) {
      ctx.fillStyle = '#050709';
      ctx.fillRect(0, 0, STAGE_W, LETTERBOX_H);
      ctx.fillRect(0, STAGE_H - LETTERBOX_H, STAGE_W, LETTERBOX_H);
    }

    switch (state.mode) {
      case 'title':
        this.drawTitleScreen(state, mouseX, mouseY, cb);
        break;
      case 'main_menu':
        this.drawMainMenu(state, mouseX, mouseY, cb);
        break;
      case 'playing':
        this.drawPlayingHud(state, anchors, usage, activeInteractable, mouseX, mouseY, cb);
        break;
      case 'pause_map':
        this.drawPauseMap(state, cb);
        break;
      case 'pause_photos':
        this.drawPausePhotos(state, cb);
        break;
      case 'pause_logs':
        this.drawPauseLogs(state, cb);
        break;
      case 'tape_reel':
        this.drawTapeReelPuzzle(state, cb);
        break;
      case 'options':
        this.drawOptions(state, cb);
        break;
      case 'epilogue':
        this.drawEpilogueDesk(state, mouseX, mouseY, cb);
        break;
      case 'loop_twist':
        this.drawLoopTwist(state, cb);
        break;
    }

    // Atmospheric dark-mist crossfade veil during zone transitions
    if (state.mode === 'playing' && state.transitionAlpha > 0.004) {
      ctx.save();
      ctx.fillStyle = `rgba(6, 12, 18, ${Math.min(1, state.transitionAlpha).toFixed(3)})`;
      ctx.fillRect(0, 0, STAGE_W, STAGE_H);
      ctx.restore();
    }
  }

  private drawTitleScreen(
    state: GameState3D,
    mouseX: number,
    mouseY: number,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    ctx.save();

    // Soft atmospheric vignette tint for headline legibility
    const grad = ctx.createRadialGradient(STAGE_W * 0.5, 290, 90, STAGE_W * 0.5, 320, 620);
    grad.addColorStop(0, 'rgba(6, 12, 16, 0.22)');
    grad.addColorStop(1, 'rgba(5, 8, 12, 0.58)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, LETTERBOX_H, STAGE_W, STAGE_H - LETTERBOX_H * 2);

    const titleY = 236;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = '200 92px "Montserrat", sans-serif';
    ctx.fillStyle = 'rgba(246, 248, 248, 0.96)';
    ctx.shadowColor = 'rgba(10, 22, 28, 0.72)';
    ctx.shadowBlur = 18;
    ctx.fillText('B R E A K W A T E R', STAGE_W / 2, titleY);

    // Signature 2px horizontal bisecting line through BREAKWATER
    ctx.shadowBlur = 0;
    const lineHalf = 360;
    ctx.strokeStyle = 'rgba(246, 248, 248, 0.88)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(STAGE_W / 2 - lineHalf, titleY + 1);
    ctx.lineTo(STAGE_W / 2 + lineHalf, titleY + 1);
    ctx.stroke();

    // Subtle Loop tag if NG+
    if (state.loopCount >= 1) {
      ctx.font = '600 13px "Inter", sans-serif';
      ctx.fillStyle = '#3EC6D8';
      ctx.fillText(`LOOP ${state.loopCount + 1} // SIGNAL ECHO DETECTED`, STAGE_W / 2, titleY + 62);
    }

    // Double-ring circular START button (positioned cleanly in misty water gap above pier rail)
    const bx = STAGE_W / 2;
    const by = 416;
    const rOuter = 54;
    const dist = Math.hypot(mouseX - bx, mouseY - by);
    const hovered = dist <= rOuter + 10;
    const pulse = 1 + Math.sin(state.timeSec * 2.6) * 0.03;

    ctx.strokeStyle = hovered ? '#3EC6D8' : 'rgba(242, 244, 242, 0.92)';
    ctx.lineWidth = hovered ? 2.8 : 2.1;
    ctx.shadowColor = hovered ? 'rgba(62, 198, 216, 0.6)' : 'rgba(255, 255, 255, 0.25)';
    ctx.shadowBlur = hovered ? 16 : 8;
    ctx.beginPath();
    ctx.arc(bx, by, rOuter * pulse, 0, Math.PI * 2);
    ctx.stroke();

    ctx.lineWidth = 1.25;
    ctx.beginPath();
    ctx.arc(bx, by, (rOuter - 8) * pulse, 0, Math.PI * 2);
    ctx.stroke();
    ctx.shadowBlur = 0;

    ctx.font = '700 32px "Amatic SC", sans-serif';
    ctx.fillStyle = hovered ? '#3EC6D8' : '#F4F6F6';
    ctx.fillText('START', bx, by + 2);

    ctx.font = '400 13px "Inter", sans-serif';
    ctx.fillStyle = 'rgba(220, 228, 226, 0.68)';
    ctx.fillText('CLICK START OR PRESS ENTER / SPACE', bx, by + 76);

    this.hits.push({
      id: 'title_start',
      x: bx - rOuter - 14,
      y: by - rOuter - 14,
      w: (rOuter + 14) * 2,
      h: (rOuter + 14) * 2,
      action: cb.onStartFromTitle,
    });

    ctx.restore();
  }

  private drawMainMenu(
    state: GameState3D,
    mouseX: number,
    mouseY: number,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    ctx.save();

    const grad = ctx.createLinearGradient(0, 0, 560, 0);
    grad.addColorStop(0, 'rgba(7, 12, 16, 0.84)');
    grad.addColorStop(1, 'rgba(7, 12, 16, 0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, LETTERBOX_H, 580, STAGE_H - LETTERBOX_H * 2);

    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = '200 48px "Montserrat", sans-serif';
    ctx.fillStyle = '#F2F4F2';
    ctx.fillText('BREAKWATER', 84, 118);

    ctx.strokeStyle = 'rgba(242, 244, 242, 0.72)';
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.moveTo(84, 118);
    ctx.lineTo(396, 118);
    ctx.stroke();

    if (state.loopCount >= 1) {
      ctx.font = '600 13px "Inter", sans-serif';
      ctx.fillStyle = '#3EC6D8';
      ctx.fillText(`NEW GAME+ // LOOP ${state.loopCount + 1}`, 86, 156);
    }

    const items = state.hasSaveProgress
      ? ['CONTINUE', 'NEW GAME', 'PHOTOS', 'LETTERS', 'OPTIONS']
      : ['NEW GAME', 'PHOTOS', 'LETTERS', 'OPTIONS'];

    const cx = 204;
    const startY = 236;
    const stepY = 74;

    items.forEach((label, idx) => {
      const cy = startY + idx * stepY;
      const bw = 248;
      const bh = 54;
      const pointerOver =
        mouseX >= cx - bw / 2 &&
        mouseX <= cx + bw / 2 &&
        mouseY >= cy - bh / 2 &&
        mouseY <= cy + bh / 2;
      const selected = state.menuIdx === idx || pointerOver;

      if (selected) {
        drawDryBrushSwath(ctx, cx, cy, bw - 26, 46);
        ctx.fillStyle = '#4E5E24';
      } else {
        ctx.fillStyle = '#ECECE7';
      }
      ctx.font = '700 42px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(label, cx, cy + 2);

      this.hits.push({
        id: `main_menu_${idx}`,
        x: cx - bw / 2,
        y: cy - bh / 2,
        w: bw,
        h: bh,
        action: () => cb.onMenuSelect(idx),
      });
    });

    ctx.textAlign = 'left';
    ctx.font = '400 13px "Inter", sans-serif';
    ctx.fillStyle = 'rgba(218, 226, 224, 0.72)';
    ctx.fillText('W / S OR MOUSE TO SELECT · ENTER OR CLICK TO CONFIRM', 84, STAGE_H - 54);
    ctx.restore();
  }

  private drawPlayingHud(
    state: GameState3D,
    anchors: ProjectedUiAnchors,
    usage: ControlUsageState,
    activeInteractable: Interactable3D | null,
    mouseX: number,
    mouseY: number,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    const node = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;

    // 1. Walkable click target indicator on 3D ground (crisp glowing diamond + ring, zero mystery orb)
    if (anchors.groundCursorScreen && anchors.groundCursorScreen.visible && state.walkTargetX !== null) {
      const gx = anchors.groundCursorScreen.x;
      const gy = anchors.groundCursorScreen.y;
      const pulse = 1 + Math.sin(state.timeSec * 6) * 0.14;
      ctx.save();
      ctx.strokeStyle = 'rgba(91, 227, 184, 0.88)';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.ellipse(gx, gy, 16 * pulse, 7 * pulse, 0, 0, Math.PI * 2);
      ctx.stroke();

      ctx.fillStyle = 'rgba(91, 227, 184, 0.92)';
      ctx.beginPath();
      ctx.moveTo(gx, gy - 12);
      ctx.lineTo(gx + 5, gy - 5);
      ctx.lineTo(gx, gy + 2);
      ctx.lineTo(gx - 5, gy - 5);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    }

    // 2. Projected 3D Interactable Action Badge (always crystal clear text!)
    if (activeInteractable && anchors.interactScreen && anchors.interactScreen.visible) {
      this.drawInteractableBadge(activeInteractable, anchors.interactScreen, state.radioOpen, cb);
    }

    // 3. Projected Over-Head Diegetic Pocket Radio Dial (when open)
    if (state.radioOpen) {
      this.drawPocketRadioOverlay(state, anchors.headScreen, cb);
    }

    // 4. Projected 3-Choice Curved-Tail Speech Bubbles above Maren's 3D head
    if (node?.choices && !state.radioOpen) {
      this.drawChoiceBubbles(
        node.choices,
        anchors.headScreen,
        state.choiceCursor,
        mouseX,
        mouseY,
        cb.onPickChoice,
      );
    }

    // 5. Top bar: Cinema corner icons + subtle top-center Whisper Objective
    this.drawCornerPills(state, cb);
    const matchedRadio = state.radioOpen ? findMatchingAnomaly3D(state) : undefined;
    const hideWhisperForRadio = state.radioOpen && (Boolean(matchedRadio) || state.radioProximity > 0.25);
    if (!node && !hideWhisperForRadio && !(state.toastTimer > 0 && state.toastText)) {
      this.drawWhisperObjective(state);
    }

    // 6. Mixed-case Inter subtitles (with choice countdown hairline)
    if (state.options.subtitles && node) {
      const progress = node.choices
        ? Math.max(0, Math.min(1, 1 - state.nodeElapsed / Math.max(0.5, state.nodeDuration)))
        : null;
      this.drawMixedCaseSubtitles(node, progress);
    }

    // 7. Supernatural / meridian whisper if active on node
    if (node?.supernaturalText) {
      ctx.save();
      ctx.font = '700 28px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillStyle = node.flashback ? '#FFD78E' : '#C59BFF';
      ctx.shadowColor = 'rgba(0,0,0,0.85)';
      ctx.shadowBlur = 10;
      ctx.fillText(node.supernaturalText, STAGE_W / 2, 92);
      ctx.restore();
    }

    // 8. Subtle dimmable key-guide bar at bottom edge (hidden whenever any dialogue subtitle or choice is active)
    if (!node) {
      this.drawKeyGuideBar(usage, false, state.radioOpen);
    }

    // 9. Toast notification
    if (state.toastTimer > 0 && state.toastText) {
      this.drawToast(state.toastText, Math.min(1, state.toastTimer * 2));
    }
  }

  private drawInteractableBadge(
    item: Interactable3D,
    screen: { x: number; y: number },
    radioOpen: boolean,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    const x = Math.max(150, Math.min(STAGE_W - 150, screen.x));
    const y = Math.max(76, Math.min(STAGE_H - 150, screen.y - 26));
    const keyTag = radioOpen ? 'CLICK' : 'E / CLICK';
    const text = `[${keyTag}] ${item.actionHint.toUpperCase()}`;

    ctx.save();
    ctx.font = '600 13px "Inter", sans-serif';
    const w = Math.max(146, ctx.measureText(text).width + 26);
    const h = 30;
    const rx = x - w / 2;
    const ry = y - h / 2;

    ctx.fillStyle = 'rgba(8, 12, 16, 0.84)';
    ctx.strokeStyle = item.kind === 'rift' ? '#FF5A36' : '#5BE3B8';
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.roundRect(rx, ry, w, h, 8);
    ctx.fill();
    ctx.stroke();

    // Small downward stem pointing to 3D prop
    ctx.beginPath();
    ctx.moveTo(x - 5, ry + h);
    ctx.lineTo(x, ry + h + 7);
    ctx.lineTo(x + 5, ry + h);
    ctx.closePath();
    ctx.fillStyle = item.kind === 'rift' ? '#FF5A36' : '#5BE3B8';
    ctx.fill();

    ctx.fillStyle = '#F2F5F4';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, x, y + 0.5);
    ctx.restore();

    this.hits.push({
      id: `interact_${item.id}`,
      x: rx,
      y: ry,
      w,
      h: h + 8,
      action: () => cb.onInteractClick(item.id),
    });
  }

  private drawCornerPills(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    if (this.lastZoneSeen !== state.zone) {
      this.lastZoneSeen = state.zone;
      this.lastZoneChangeSec = state.timeSec;
    }
    const zoneAge = Math.max(0, state.timeSec - this.lastZoneChangeSec);
    const fadeT = Math.max(0, Math.min(1, (zoneAge - 3.6) / 1.2));
    const leftAlpha = 0.95 - fadeT * 0.5; // 0.95 -> 0.45 after ~4s

    const zoneNames: Record<DioramaZoneId, string> = {
      ferry_cove: 'Ferry Cove Pier',
      pine_trail: 'Pine Ridge Trail',
      sea_caves: 'Basalt Sea Caves',
      relay_viaduct: 'Relay Viaduct',
      bunker_interior: 'Breakwater Bunker',
    };

    ctx.save();
    // Top-left cinema-clean hand-sketched `||` pause glyph + italic location label (no dark box)
    ctx.globalAlpha = leftAlpha;
    ctx.strokeStyle = '#ECEFE9';
    ctx.lineWidth = 2.2;
    ctx.lineCap = 'round';
    ctx.shadowColor = 'rgba(4, 8, 12, 0.72)';
    ctx.shadowBlur = 6;
    ctx.beginPath();
    ctx.moveTo(30, 38);
    ctx.lineTo(29.5, 55);
    ctx.moveTo(38, 38);
    ctx.lineTo(37.5, 55);
    ctx.stroke();

    ctx.font = 'italic 400 18px "Inter", sans-serif';
    ctx.fillStyle = '#E8EFEA';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    const zLabel = zoneNames[state.zone];
    ctx.fillText(zLabel, 50, 47);
    const zWidth = ctx.measureText(zLabel).width;

    this.hits.push({
      id: 'hud_map_toggle',
      x: 22,
      y: 30,
      w: Math.max(120, 46 + zWidth),
      h: 34,
      action: cb.onTogglePauseMap,
    });

    // Top-right hand-sketched pocket radio outline icon + tiny `R` glyph beneath + pulsing signal ring
    const rx = STAGE_W - 42;
    const ry = 48;
    const unsolvedAnomaly =
      (state.zone === 'sea_caves' && !state.flags[FLAGS.RIFT_OPENED]) ||
      (state.zone === 'relay_viaduct' && !state.flags[FLAGS.VIADUCT_LOOP_BROKEN]);
    const nearAnomaly = state.radioProximity > 0.25 || unsolvedAnomaly;
    const pulse = nearAnomaly ? 0.65 + 0.35 * Math.sin(state.timeSec * 4.2) : 0.85;
    const radioColor = state.radioOpen
      ? '#4DE0EE'
      : nearAnomaly
        ? `rgba(240, 212, 118, ${pulse.toFixed(3)})`
        : '#E6ECE8';

    if (nearAnomaly && !state.radioOpen) {
      const ringPhase = (state.timeSec * 1.1) % 1;
      const ringR = 17 + ringPhase * 11;
      const ringAlpha = (1 - ringPhase) * 0.65;
      ctx.globalAlpha = ringAlpha;
      ctx.strokeStyle = state.zone === 'sea_caves' ? '#4DE0EE' : '#F0D476';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.arc(rx, ry, ringR, 0, Math.PI * 2);
      ctx.stroke();
    }

    ctx.globalAlpha = state.radioOpen ? 0.98 : 0.84;
    ctx.strokeStyle = radioColor;
    ctx.fillStyle = radioColor;
    ctx.shadowColor = state.radioOpen ? 'rgba(62, 198, 216, 0.75)' : 'rgba(4, 8, 12, 0.72)';
    ctx.shadowBlur = state.radioOpen ? 10 : 6;
    ctx.lineWidth = 1.8;

    // Antenna
    ctx.beginPath();
    ctx.moveTo(rx + 5, ry - 11);
    ctx.lineTo(rx + 8, ry - 20);
    ctx.stroke();

    // Hand-sketched rounded radio body
    ctx.beginPath();
    ctx.roundRect(rx - 9, ry - 11, 18, 24, 3);
    ctx.stroke();

    // Tiny dial window + grille line
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.moveTo(rx - 5, ry - 5);
    ctx.lineTo(rx + 5, ry - 5);
    ctx.moveTo(rx - 5, ry + 3);
    ctx.lineTo(rx + 5, ry + 3);
    ctx.moveTo(rx - 5, ry + 7);
    ctx.lineTo(rx + 5, ry + 7);
    ctx.stroke();

    ctx.font = '600 11px "Inter", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    ctx.fillText('R', rx, ry + 16);

    this.hits.push({
      id: 'hud_radio_toggle',
      x: rx - 20,
      y: ry - 24,
      w: 40,
      h: 54,
      action: cb.onToggleRadio,
    });

    ctx.restore();
  }

  private drawWhisperObjective(state: GameState3D): void {
    let text = '';
    switch (state.zone) {
      case 'ferry_cove':
        text = 'Talk to Toby on the pier, light the shore bonfire, or head east to Pine Ridge';
        break;
      case 'pine_trail':
        text = 'Follow Pine Ridge east — press [E] or click at the cliff edge to leap the chasm';
        break;
      case 'sea_caves':
        text = state.flags[FLAGS.RIFT_OPENED]
          ? 'Emerald meridian open — climb east onto the Relay Viaduct'
          : 'Signal rift echoing in the cavern — press [R] and tune 94.2 → 96.4 MHz';
        break;
      case 'relay_viaduct':
        text = state.flags[FLAGS.VIADUCT_LOOP_BROKEN]
          ? 'The viaduct loop shattered — head east to enter Breakwater Bunker'
          : 'Chronal distortion on the viaduct — press [R] and tune to 98.9 MHz';
        break;
      case 'bunker_interior':
        text = state.flags[FLAGS.TAPE_SYNCED]
          ? '1947 carrier synced — inspect the bunker windows or finish the signal'
          : "Inspect Clara's glowing 1947 tape console on the right [E / CLICK]";
        break;
    }
    if (!text) return;

    const ctx = this.ctx;
    ctx.save();
    ctx.globalAlpha = 0.86;
    ctx.font = 'italic 400 14px "Inter", sans-serif';
    ctx.fillStyle = '#CFE6E2';
    ctx.shadowColor = 'rgba(4, 8, 12, 0.85)';
    ctx.shadowBlur = 8;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, STAGE_W / 2, 46);
    ctx.restore();
  }

  private drawChoiceBubbles(
    choices: [DialogueChoice3D, DialogueChoice3D, DialogueChoice3D],
    headScreen: { x: number; y: number; visible: boolean },
    choiceCursor: 0 | 1 | 2,
    mouseX: number,
    mouseY: number,
    onPick: (idx: 0 | 1 | 2) => void,
  ): void {
    const ctx = this.ctx;
    const headX = headScreen.visible ? Math.max(290, Math.min(STAGE_W - 290, headScreen.x)) : STAGE_W * 0.5;
    const headY = headScreen.visible ? Math.max(215, Math.min(STAGE_H - 180, headScreen.y)) : 360;

    const offsets = [
      { x: headX, y: Math.max(96, headY - 144) },
      { x: Math.max(165, headX - 220), y: Math.max(134, headY - 76) },
      { x: Math.min(STAGE_W - 165, headX + 220), y: Math.max(134, headY - 76) },
    ];

    const fillMap: Record<DialogueChoice3D['tone'], string> = {
      olive: '#516236',
      slate: '#3E4152',
      brown: '#5F4A37',
    };

    choices.forEach((choice, i) => {
      const idx = i as 0 | 1 | 2;
      const pos = offsets[idx];
      const lines = wrapBubbleLines(choice.label, 21);
      ctx.save();
      ctx.font = '700 28px "Amatic SC", sans-serif';
      const maxLineW = Math.max(...lines.map((l) => ctx.measureText(l).width), 108);
      const bw = Math.max(176, Math.min(284, maxLineW + 64));
      const bh = lines.length > 1 ? 82 : 60;
      const bx = pos.x - bw / 2;
      const by = pos.y - bh / 2;

      const pointerOver =
        mouseX >= bx && mouseX <= bx + bw && mouseY >= by && mouseY <= by + bh;
      const hovered = pointerOver || choiceCursor === idx;

      const tailBaseX = pos.x + (idx === 0 ? 0 : idx === 1 ? 44 : -44);
      const tailBaseY = by + bh - 4;
      const tipX = headX + (idx === 0 ? 2 : idx === 1 ? -16 : 16);
      const tipY = Math.max(tailBaseY + 10, headY - 8);

      ctx.fillStyle = fillMap[choice.tone];
      ctx.globalAlpha = hovered ? 0.97 : 0.91;

      ctx.beginPath();
      ctx.moveTo(bx + 26, by + 3);
      ctx.quadraticCurveTo(pos.x, by - 6, bx + bw - 26, by + 3);
      ctx.quadraticCurveTo(bx + bw + 8, pos.y, bx + bw - 22, by + bh - 5);
      ctx.lineTo(tailBaseX + 12, tailBaseY);
      ctx.quadraticCurveTo(tailBaseX + 4, (tailBaseY + tipY) * 0.55, tipX, tipY);
      ctx.quadraticCurveTo(tailBaseX - 8, (tailBaseY + tipY) * 0.55, tailBaseX - 8, tailBaseY);
      ctx.lineTo(bx + 22, by + bh - 5);
      ctx.quadraticCurveTo(bx - 8, pos.y, bx + 26, by + 3);
      ctx.closePath();
      ctx.fill();

      if (hovered) {
        ctx.strokeStyle = '#D4E059';
        ctx.lineWidth = 2;
        ctx.stroke();
      }

      // Crisp key number pill [1]/[2]/[3]
      ctx.globalAlpha = 1;
      ctx.fillStyle = hovered ? '#D4E059' : 'rgba(12, 16, 20, 0.72)';
      ctx.beginPath();
      ctx.arc(bx + 20, by + 20, 11, 0, Math.PI * 2);
      ctx.fill();
      ctx.font = '700 12px "Inter", sans-serif';
      ctx.fillStyle = hovered ? '#141A18' : '#ECECE7';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(`${idx + 1}`, bx + 20, by + 20.5);

      ctx.font = '700 28px "Amatic SC", sans-serif';
      ctx.fillStyle = hovered ? '#D4E059' : '#ECECE7';
      if (lines.length === 1) {
        ctx.fillText(lines[0], pos.x + 6, pos.y + 2);
      } else {
        ctx.fillText(lines[0], pos.x + 6, pos.y - 16);
        ctx.fillText(lines[1], pos.x + 6, pos.y + 16);
      }
      ctx.restore();

      this.hits.push({
        id: `choice_${idx}`,
        x: bx,
        y: by,
        w: bw,
        h: bh,
        action: () => onPick(idx),
      });
    });
  }

  private drawPocketRadioOverlay(
    state: GameState3D,
    headScreen: { x: number; y: number; visible: boolean },
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    const headX = headScreen.visible ? Math.max(220, Math.min(STAGE_W - 220, headScreen.x)) : STAGE_W * 0.5;
    const headY = headScreen.visible ? Math.max(195, Math.min(STAGE_H - 170, headScreen.y)) : 340;

    const matched = findMatchingAnomaly3D(state);
    const proximity = state.radioProximity;
    const locked = state.radioLocked || Boolean(matched) || proximity > 0.85;

    const apexY = Math.max(108, headY - 56);
    const arcR = 228;
    const arcCx = headX;
    const arcCy = apexY + arcR;
    const halfAngle = (32.5 * Math.PI) / 180;
    const aStart = -Math.PI / 2 - halfAngle;
    const aEnd = -Math.PI / 2 + halfAngle;
    const visibleHalfTenths = 15;

    const bracketCol = locked ? '#E2F05A' : '#E8D978';
    const tickBaseCol = '#F0EEE6';
    const activeCol = locked ? '#FF5A36' : '#F0EEE6';

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';

    ctx.strokeStyle = locked ? 'rgba(226, 240, 90, 0.45)' : 'rgba(240, 238, 230, 0.28)';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(arcCx, arcCy, arcR, aStart, aEnd);
    ctx.stroke();

    // Angled outer brackets
    ctx.strokeStyle = bracketCol;
    ctx.shadowColor = bracketCol;
    ctx.shadowBlur = locked ? 12 : 7;
    ctx.lineWidth = 2.3;
    for (const endA of [aStart, aEnd]) {
      ctx.beginPath();
      ctx.moveTo(arcCx + Math.cos(endA) * (arcR - 14), arcCy + Math.sin(endA) * (arcR - 14));
      ctx.lineTo(arcCx + Math.cos(endA) * (arcR + 22), arcCy + Math.sin(endA) * (arcR + 22));
      ctx.stroke();
    }

    // Concentric radial ripples near signal
    if (proximity > 0.22) {
      const rippleCount = proximity > 0.7 ? 3 : 2;
      for (let r = 0; r < rippleCount; r++) {
        const phase = (state.timeSec * 1.9 + r / rippleCount) % 1;
        const offsetA = 0.045 + phase * 0.14;
        const alpha = (1 - phase) * proximity * 0.74;
        ctx.strokeStyle = locked
          ? `rgba(226, 240, 90, ${alpha.toFixed(3)})`
          : `rgba(232, 217, 120, ${alpha.toFixed(3)})`;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(arcCx, arcCy, arcR + 4, aStart - offsetA - 0.06, aStart - offsetA + 0.02);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(arcCx, arcCy, arcR + 4, aEnd + offsetA - 0.02, aEnd + offsetA + 0.06);
        ctx.stroke();
      }
    }

    // Scrolling ticks & numerals
    const minTick = Math.max(880, Math.floor((state.radioFreqTenths - visibleHalfTenths) / 2) * 2);
    const maxTick = Math.min(1080, Math.ceil((state.radioFreqTenths + visibleHalfTenths) / 2) * 2);
    ctx.font = '600 14px "Inter", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';

    for (let f = minTick; f <= maxTick; f += 2) {
      const delta = f - state.radioFreqTenths;
      if (Math.abs(delta) > visibleHalfTenths) continue;
      const normPos = delta / visibleHalfTenths;
      const a = -Math.PI / 2 + normPos * halfAngle;
      const edgeFade = Math.max(0.18, 1 - Math.pow(Math.abs(normPos), 2.4) * 0.82);
      const isMajor = f % 10 === 0;
      const nearNeedle = Math.abs(delta) <= 4;
      const rInner = isMajor ? arcR - 2 : arcR + 1;
      const rOuter = isMajor ? arcR + 14 : arcR + 9;
      const col = locked && nearNeedle ? '#FF5A36' : tickBaseCol;

      ctx.save();
      ctx.globalAlpha = edgeFade;
      ctx.strokeStyle = col;
      ctx.shadowColor = col;
      ctx.shadowBlur = locked && nearNeedle ? 10 : 4;
      ctx.lineWidth = isMajor ? 2.0 : 1.25;
      ctx.beginPath();
      ctx.moveTo(arcCx + Math.cos(a) * rInner, arcCy + Math.sin(a) * rInner);
      ctx.lineTo(arcCx + Math.cos(a) * rOuter, arcCy + Math.sin(a) * rOuter);
      ctx.stroke();

      if (isMajor) {
        const numR = arcR + 25;
        ctx.fillStyle = col;
        ctx.fillText(`${Math.round(f / 10)}`, arcCx + Math.cos(a) * numR, arcCy + Math.sin(a) * numR);
      }
      ctx.restore();
    }

    // Center coral/white needle
    const needleA = -Math.PI / 2;
    ctx.strokeStyle = activeCol;
    ctx.shadowColor = activeCol;
    ctx.shadowBlur = locked ? 14 : 6;
    ctx.lineWidth = 2.8;
    ctx.beginPath();
    ctx.moveTo(arcCx + Math.cos(needleA) * (arcR - 10), arcCy + Math.sin(needleA) * (arcR - 10));
    ctx.lineTo(arcCx + Math.cos(needleA) * (arcR + 18), arcCy + Math.sin(needleA) * (arcR + 18));
    ctx.stroke();

    // Anomaly lock prompt above apex
    const inStage2Crack =
      state.zone === 'sea_caves' &&
      !state.flags[FLAGS.RIFT_OPENED] &&
      Math.abs(state.radioFreqTenths - 942) <= 3;

    if (matched) {
      ctx.font = '700 24px "Amatic SC", sans-serif';
      ctx.fillStyle = '#FF5A36';
      ctx.shadowColor = 'rgba(6, 10, 14, 0.9)';
      ctx.shadowBlur = 10;
      ctx.fillText(`${(state.radioFreqTenths / 10).toFixed(1)} MHz — ${matched.title.toUpperCase()}`, arcCx, apexY - 52);
    } else if (inStage2Crack) {
      ctx.font = '700 23px "Amatic SC", sans-serif';
      ctx.fillStyle = '#E02E24';
      ctx.shadowColor = 'rgba(6, 10, 14, 0.9)';
      ctx.shadowBlur = 10;
      ctx.fillText('94.2 MHz — CRIMSON FRACTURE (SWEEP TO 96.4)', arcCx, apexY - 52);
    } else {
      ctx.font = '600 13px "Inter", sans-serif';
      ctx.fillStyle = proximity > 0.25 ? '#E8D978' : 'rgba(228, 236, 234, 0.88)';
      ctx.shadowColor = 'rgba(6, 10, 14, 0.85)';
      ctx.shadowBlur = 6;
      ctx.fillText(`${(state.radioFreqTenths / 10).toFixed(1)} MHz`, arcCx, apexY - 50);
    }

    // Tiny close cross right of arc
    const cxBtn = Math.round(arcCx + Math.cos(aEnd) * (arcR + 14) + 22);
    const cyBtn = Math.round(arcCy + Math.sin(aEnd) * (arcR + 14) - 4);
    ctx.shadowBlur = 0;
    ctx.strokeStyle = 'rgba(232, 240, 238, 0.56)';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.arc(cxBtn, cyBtn, 10, 0, Math.PI * 2);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(cxBtn - 4, cyBtn - 4);
    ctx.lineTo(cxBtn + 4, cyBtn + 4);
    ctx.moveTo(cxBtn + 4, cyBtn - 4);
    ctx.lineTo(cxBtn - 4, cyBtn + 4);
    ctx.stroke();

    // Controls hint positioned cleanly below arc chord with extra breathing room
    ctx.font = '600 11px "Inter", sans-serif';
    ctx.fillStyle = 'rgba(218, 234, 232, 0.78)';
    ctx.shadowColor = 'rgba(4, 8, 12, 0.85)';
    ctx.shadowBlur = 6;
    ctx.fillText('Q / E · SCROLL · DRAG TO TUNE   ·   R CLOSE', arcCx, apexY + 56);
    ctx.restore();

    this.hits.push({
      id: 'radio_close',
      x: cxBtn - 12,
      y: cyBtn - 12,
      w: 24,
      h: 24,
      action: cb.onToggleRadio,
    });

    // Clickable tuning segments across the dial
    const railX = arcCx - 135;
    const railW = 270;
    for (let i = 0; i < 20; i++) {
      const segW = railW / 20;
      const f = 880 + i * 10 + 5;
      this.hits.push({
        id: `radio_rail_${i}`,
        x: railX + i * segW,
        y: apexY - 34,
        w: segW,
        h: 52,
        action: () => cb.onSetRadioFreq(f),
      });
    }
  }

  private drawMixedCaseSubtitles(node: StoryNode3D, choiceProgress: number | null): void {
    const ctx = this.ctx;
    const rows: Array<{ speaker: StoryNode3D['speaker']; text: string }> = [];
    if (node.secondarySpeaker && node.secondaryLine) {
      rows.push({ speaker: node.secondarySpeaker, text: node.secondaryLine });
    }
    rows.push({ speaker: node.speaker, text: node.line });

    ctx.save();
    const rowH = 38;
    const bottomReserve = 56;
    const baseY = STAGE_H - bottomReserve - (rows.length - 1) * (rowH + 6);

    rows.forEach((row, idx) => {
      const label = `${row.speaker.toUpperCase()}: `;
      ctx.font = '600 19px "Inter", sans-serif';
      const labelW = ctx.measureText(label).width;
      ctx.font = '400 19px "Inter", sans-serif';
      const textW = ctx.measureText(row.text).width;

      const totalW = Math.min(STAGE_W - 120, labelW + textW + 44);
      const pillX = (STAGE_W - totalW) / 2;
      const pillY = baseY + idx * (rowH + 6);

      ctx.fillStyle = 'rgba(8, 10, 14, 0.72)';
      ctx.beginPath();
      ctx.roundRect(pillX, pillY, totalW, rowH, 10);
      ctx.fill();

      if (idx === 0 && choiceProgress !== null) {
        ctx.fillStyle = 'rgba(62, 198, 216, 0.60)';
        ctx.fillRect(pillX + 6, pillY, (totalW - 12) * choiceProgress, 2);
      }

      const startX = pillX + Math.max(20, (totalW - (labelW + textW)) / 2);
      const textY = pillY + rowH / 2 + 1;

      ctx.textAlign = 'left';
      ctx.textBaseline = 'middle';
      ctx.font = '600 19px "Inter", sans-serif';
      ctx.fillStyle = SPEAKER_COLORS[row.speaker];
      ctx.fillText(label, startX, textY);

      ctx.font = '400 19px "Inter", sans-serif';
      ctx.fillStyle = '#ECECE7';
      ctx.fillText(row.text, startX + labelW, textY, totalW - labelW - 24);
    });
    ctx.restore();
  }

  private drawKeyGuideBar(usage: ControlUsageState, hasChoices: boolean, radioOpen: boolean): void {
    const ctx = this.ctx;
    const alpha = 0.88 - 0.56 * usage.fadeProgress;
    const text = radioOpen
      ? 'A/D or Click Ground: Walk  ·  Q/E or Wheel or Drag: Tune Radio  ·  R: Close Radio  ·  Esc: Map'
      : hasChoices
        ? '1-3 or Click Bubble: Reply  ·  A/D or Click Ground: Walk  ·  E: Skip/Interact  ·  R: Pocket Radio  ·  Esc: Map'
        : 'A/D or Click Ground: Walk  ·  Shift: Jog  ·  E or Click: Interact  ·  R: Pocket Radio  ·  1-3 or Click: Reply  ·  Esc: Map';

    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.font = '400 12px "Inter", sans-serif';
    const w = Math.min(STAGE_W - 40, ctx.measureText(text).width + 30);
    const x = (STAGE_W - w) / 2;
    const y = STAGE_H - LETTERBOX_H - 26;

    ctx.fillStyle = 'rgba(7, 10, 14, 0.72)';
    ctx.beginPath();
    ctx.roundRect(x, y, w, 22, 6);
    ctx.fill();

    ctx.fillStyle = '#D5DFDC';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, STAGE_W / 2, y + 11.5);
    ctx.restore();
  }

  private drawToast(text: string, alpha: number): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.font = '600 14px "Inter", sans-serif';
    const w = Math.min(540, ctx.measureText(text).width + 34);
    const x = (STAGE_W - w) / 2;
    const y = 34;

    ctx.fillStyle = 'rgba(10, 16, 20, 0.88)';
    ctx.strokeStyle = '#3EC6D8';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.roundRect(x, y, w, 30, 8);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#F2F6F5';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, STAGE_W / 2, y + 15.5);
    ctx.restore();
  }

  private drawPauseMap(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = 'rgba(6, 10, 14, 0.84)';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const zoomed = state.mapZoomed;
    const mx = zoomed ? 110 : 72;
    const my = zoomed ? 42 : 70;
    const mw = zoomed ? 1060 : 810;
    const mh = zoomed ? 632 : 578;

    ctx.shadowColor = 'rgba(0, 0, 0, 0.55)';
    ctx.shadowBlur = 24;
    if (this.assets.mapImage && this.assets.mapImage.complete && this.assets.mapImage.naturalWidth > 0) {
      ctx.drawImage(this.assets.mapImage, mx, my, mw, mh);
    } else {
      ctx.fillStyle = '#DCE0D6';
      ctx.fillRect(mx, my, mw, mh);
    }
    ctx.shadowBlur = 0;

    // Live player pin mapped smoothly across the 5 painted diorama zones
    const zIdx = Math.max(0, DIORAMA_ZONE_ORDER.indexOf(state.zone));
    const normX = Math.max(0, Math.min(1, (zIdx + state.playerU) / DIORAMA_ZONE_ORDER.length));
    const pinX = mx + mw * (0.14 + normX * 0.72);
    const pinY = my + mh * (0.64 - Math.sin(normX * Math.PI * 0.9) * 0.28);

    ctx.fillStyle = '#3EC6D8';
    ctx.strokeStyle = '#0B1316';
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.arc(pinX, pinY, 9, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Handwritten Caveat objectives on parchment
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = '700 22px "Caveat", cursive';
    OBJECTIVES.forEach((obj) => {
      const done = Boolean(state.objectivesDone[obj.id]);
      const active = Boolean(state.objectivesActive[obj.id]);
      if (!done && !active) return;
      const ox = mx + obj.mapX * mw;
      const oy = my + obj.mapY * mh;
      ctx.fillStyle = done ? 'rgba(42, 48, 44, 0.56)' : '#1D2528';
      ctx.fillText(obj.mapLabel, ox, oy);
      if (done) {
        const lw = ctx.measureText(obj.mapLabel).width;
        ctx.strokeStyle = 'rgba(42, 48, 44, 0.72)';
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(ox - 2, oy + 1);
        ctx.lineTo(ox + lw + 2, oy + 1);
        ctx.stroke();
      }
    });

    // Bottom counters on map
    ctx.fillStyle = '#1D2528';
    ctx.font = '700 22px "Amatic SC", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(
      `ANOMALIES ${state.anomaliesFound.length}/7   ·   PHOTOS ${state.photosFound.length}/7   ·   LETTERS ${state.logsFound.length}/13`,
      mx + mw * 0.5,
      my + mh - 28,
    );

    // Zoom button bottom-left
    const zx = 68;
    const zy = STAGE_H - 76;
    ctx.fillStyle = 'rgba(220, 224, 218, 0.9)';
    ctx.strokeStyle = '#2A2F2C';
    ctx.lineWidth = 2;
    ctx.fillRect(zx, zy, 46, 46);
    ctx.strokeRect(zx, zy, 46, 46);
    ctx.font = '700 22px "Inter", sans-serif';
    ctx.fillStyle = '#1D2220';
    ctx.fillText(zoomed ? '-' : '+', zx + 23, zy + 24);
    this.hits.push({
      id: 'map_zoom_btn',
      x: zx,
      y: zy,
      w: 46,
      h: 46,
      action: cb.onToggleMapZoom,
    });

    if (!zoomed) {
      const items = ['RESUME', 'PHOTOS', 'LETTERS', 'OPTIONS', 'MAIN MENU'];
      const rx = 1090;
      const startY = 178;
      const stepY = 82;
      items.forEach((label, idx) => {
        const cy = startY + idx * stepY;
        const selected = state.menuIdx === idx;
        const bw = 220;
        if (selected) {
          drawDryBrushSwath(ctx, rx, cy, bw - 16, 52);
          ctx.fillStyle = '#4E5E24';
        } else {
          ctx.fillStyle = '#ECECE7';
        }
        ctx.font = '700 42px "Amatic SC", sans-serif';
        ctx.fillText(label, rx, cy + 2);
        this.hits.push({
          id: `pause_menu_${idx}`,
          x: rx - bw / 2,
          y: cy - 28,
          w: bw,
          h: 56,
          action: () => cb.onPauseMenuAction(idx),
        });
      });
    }

    ctx.restore();
  }

  private drawPausePhotos(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = 'rgba(10, 16, 20, 0.88)';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const sel = Math.max(0, Math.min(PHOTOS.length - 1, state.galleryCursor));
    const gx0 = 132;
    const gy0 = 78;
    const colGap = 210;
    const rowGap = 194;
    const cardW = 166;
    const cardH = 178;

    for (let i = 0; i < PHOTOS.length; i++) {
      const col = i % 3;
      const row = Math.floor(i / 3);
      const cx = gx0 + col * colGap;
      const cy = gy0 + row * rowGap;
      const unlocked = state.photosFound.includes(i);
      const isSel = sel === i;

      ctx.save();
      ctx.translate(cx + cardW / 2, cy + cardH / 2);
      ctx.rotate((((i % 3) - 1) * 2.2 * Math.PI) / 180);
      ctx.fillStyle = '#ECECE7';
      ctx.strokeStyle = isSel ? '#3EC6D8' : 'rgba(20, 26, 28, 0.35)';
      ctx.lineWidth = isSel ? 3 : 1;
      ctx.fillRect(-cardW / 2, -cardH / 2, cardW, cardH);
      ctx.strokeRect(-cardW / 2, -cardH / 2, cardW, cardH);

      const img = this.assets.photos[i];
      if (unlocked && img && img.complete && img.naturalWidth > 0) {
        ctx.drawImage(img, -cardW / 2 + 12, -cardH / 2 + 12, cardW - 24, cardW - 28);
      } else {
        ctx.fillStyle = '#182226';
        ctx.fillRect(-cardW / 2 + 12, -cardH / 2 + 12, cardW - 24, cardW - 28);
        ctx.fillStyle = '#6A7B7E';
        ctx.font = '700 26px "Amatic SC", sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText(unlocked ? 'DEVELOPING' : 'UNDEVELOPED', 0, -14);
      }

      ctx.fillStyle = '#1E2528';
      ctx.font = '700 20px "Caveat", cursive';
      ctx.textAlign = 'center';
      ctx.fillText(unlocked ? PHOTOS[i].title : `Photo 0${i + 1}`, 0, cardH / 2 - 20);
      ctx.restore();

      this.hits.push({
        id: `photo_card_${i}`,
        x: cx,
        y: cy,
        w: cardW,
        h: cardH,
        action: () => cb.onSelectGalleryItem(i),
      });
    }

    // Selected Polaroid detail pane on right
    const photo = PHOTOS[sel];
    const unlocked = state.photosFound.includes(sel);
    ctx.fillStyle = '#ECECE7';
    ctx.fillRect(796, 86, 396, 466);
    const detailImg = this.assets.photos[sel];
    if (unlocked && detailImg && detailImg.complete && detailImg.naturalWidth > 0) {
      ctx.drawImage(detailImg, 820, 110, 348, 300);
    } else {
      ctx.fillStyle = '#182226';
      ctx.fillRect(820, 110, 348, 300);
    }
    ctx.fillStyle = '#1D2528';
    ctx.textAlign = 'left';
    ctx.font = '700 28px "Caveat", cursive';
    ctx.fillText(unlocked ? photo.title : 'Locked Polaroid', 822, 434);
    ctx.font = '400 16px "Inter", sans-serif';
    drawWrappedText(
      ctx,
      unlocked ? photo.caption : 'Explore Breakwater Island and converse to recover this memory.',
      822,
      472,
      344,
      22,
    );

    this.drawBackButton(STAGE_W / 2, STAGE_H - 54, cb.onBack);
    ctx.restore();
  }

  private drawPauseLogs(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = 'rgba(10, 14, 18, 0.90)';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const sel = Math.max(0, Math.min(FIELD_LOGS.length - 1, state.galleryCursor));
    const lx = 86;
    const ly = 70;

    ctx.fillStyle = '#3EC6D8';
    ctx.font = '700 38px "Amatic SC", sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText(`CLARA VANCE ARCHIVE (${state.logsFound.length}/${FIELD_LOGS.length})`, lx, ly);

    FIELD_LOGS.forEach((log, idx) => {
      const y = ly + 42 + idx * 41;
      const unlocked = state.logsFound.includes(log.id);
      const isSel = idx === sel;
      ctx.fillStyle = isSel ? 'rgba(62, 198, 216, 0.22)' : 'rgba(20, 28, 34, 0.72)';
      ctx.strokeStyle = isSel ? '#3EC6D8' : 'rgba(140, 165, 168, 0.22)';
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.roundRect(lx, y, 420, 35, 6);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = unlocked ? '#F0F4F2' : '#708286';
      ctx.font = '600 14px "Inter", sans-serif';
      ctx.textBaseline = 'middle';
      ctx.fillText(
        unlocked ? `0${log.id + 1}. ${log.title}` : `0${log.id + 1}. [ENCRYPTED SIGNAL LOG]`,
        lx + 14,
        y + 18,
      );

      this.hits.push({
        id: `log_row_${idx}`,
        x: lx,
        y,
        w: 420,
        h: 35,
        action: () => cb.onSelectGalleryItem(idx),
      });
    });

    // Right paper document sheet
    const entry = FIELD_LOGS[sel];
    const unlocked = state.logsFound.includes(entry.id);
    ctx.fillStyle = '#EAE6D8';
    ctx.beginPath();
    ctx.roundRect(548, 86, 646, 514, 10);
    ctx.fill();

    ctx.fillStyle = '#1E2528';
    ctx.textBaseline = 'top';
    ctx.font = '700 34px "Caveat", cursive';
    ctx.fillText(unlocked ? entry.title : 'Signal Fragment Unrecovered', 584, 118);

    ctx.fillStyle = '#536260';
    ctx.font = '600 14px "Inter", sans-serif';
    ctx.fillText(unlocked ? `DATE: ${entry.year}  //  ZONE: ${entry.zone.toUpperCase()}` : 'USE POCKET RADIO IN THE COASTAL ZONES TO DECODE', 584, 166);

    ctx.fillStyle = '#1E2528';
    ctx.font = '400 20px "Inter", sans-serif';
    drawWrappedText(
      ctx,
      unlocked
        ? entry.excerpt
        : 'Tune your shortwave dial across Breakwater Island or inspect Clara Vance field stations to recover this archived report.',
      584,
      214,
      574,
      30,
    );

    this.drawBackButton(STAGE_W / 2, STAGE_H - 54, cb.onBack);
    ctx.restore();
  }

  private drawTapeReelPuzzle(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = 'rgba(8, 12, 16, 0.90)';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const bx = 220;
    const by = 82;
    const bw = 840;
    const bh = 540;
    ctx.fillStyle = '#141B20';
    ctx.strokeStyle = '#3EC6D8';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.roundRect(bx, by, bw, bh, 14);
    ctx.fill();
    ctx.stroke();

    const target = 0.62;
    const aligned = Math.abs(state.tapePhase - target) <= 0.04;
    const waveColor = aligned ? '#5BE3B8' : '#3EC6D8';

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = '#F2F6F4';
    ctx.font = '700 38px "Amatic SC", sans-serif';
    ctx.fillText('CLARA VANCE 1947 // MAGNETIC TAPE HARMONIC SYNC', STAGE_W / 2, by + 38);

    // Dual counter-rotating aluminum reels
    const reelY = by + 186;
    const leftX = STAGE_W / 2 - 205;
    const rightX = STAGE_W / 2 + 205;
    const reelR = 86;
    const baseAngle = state.tapePhase * Math.PI * 10;

    ctx.strokeStyle = '#2A221E';
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(leftX - reelR + 12, reelY + 12);
    ctx.lineTo(leftX - 36, reelY + 102);
    ctx.lineTo(rightX + 36, reelY + 102);
    ctx.lineTo(rightX + reelR - 12, reelY + 12);
    ctx.stroke();

    [leftX, rightX].forEach((rx, idx) => {
      const rAngle = idx === 0 ? baseAngle : -baseAngle * 0.92;
      const spoolFill = idx === 0 ? 0.42 + (1 - state.tapePhase) * 0.36 : 0.42 + state.tapePhase * 0.36;
      ctx.save();
      ctx.translate(rx, reelY);
      ctx.fillStyle = '#0D1216';
      ctx.beginPath();
      ctx.arc(0, 0, reelR * spoolFill, 0, Math.PI * 2);
      ctx.fill();

      ctx.rotate(rAngle);
      ctx.strokeStyle = '#C8D2D4';
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      ctx.arc(0, 0, reelR, 0, Math.PI * 2);
      ctx.stroke();
      for (let s = 0; s < 3; s++) {
        const a = (s * Math.PI * 2) / 3;
        ctx.beginPath();
        ctx.moveTo(Math.cos(a) * 18, Math.sin(a) * 18);
        ctx.lineTo(Math.cos(a) * (reelR - 6), Math.sin(a) * (reelR - 6));
        ctx.strokeStyle = '#D8E0E0';
        ctx.lineWidth = 7;
        ctx.stroke();
      }
      ctx.fillStyle = '#263138';
      ctx.beginPath();
      ctx.arc(0, 0, 18, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = waveColor;
      ctx.lineWidth = 2;
      ctx.stroke();
      ctx.restore();
    });

    // Oscillograph window
    const crtX = STAGE_W / 2 - 150;
    const crtY = by + 300;
    const crtW = 300;
    const crtH = 88;
    ctx.fillStyle = '#061113';
    ctx.strokeStyle = waveColor;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.roundRect(crtX, crtY, crtW, crtH, 8);
    ctx.fill();
    ctx.stroke();

    ctx.save();
    ctx.beginPath();
    ctx.rect(crtX + 4, crtY + 4, crtW - 8, crtH - 8);
    ctx.clip();
    ctx.strokeStyle = 'rgba(245, 216, 123, 0.72)';
    ctx.setLineDash([5, 4]);
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    for (let i = 0; i <= 56; i++) {
      const px = crtX + 8 + (i / 56) * (crtW - 16);
      const py = crtY + crtH / 2 + Math.sin(i * 0.28 + target * Math.PI * 6 + state.timeSec * 3.2) * 24;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.strokeStyle = waveColor;
    ctx.lineWidth = 2.6;
    ctx.beginPath();
    for (let i = 0; i <= 56; i++) {
      const px = crtX + 8 + (i / 56) * (crtW - 16);
      const py =
        crtY + crtH / 2 + Math.sin(i * 0.28 + state.tapePhase * Math.PI * 6 + state.timeSec * 3.2) * 24;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
    ctx.restore();

    // Scrubber rail
    const railX = bx + 110;
    const railY = by + 432;
    const railW = bw - 220;
    ctx.fillStyle = '#233036';
    ctx.beginPath();
    ctx.roundRect(railX, railY - 6, railW, 12, 6);
    ctx.fill();

    // Target notch at 0.62
    const tx = railX + target * railW;
    ctx.fillStyle = '#F5D87B';
    ctx.fillRect(tx - 2, railY - 14, 4, 28);

    const knobX = railX + state.tapePhase * railW;
    ctx.fillStyle = waveColor;
    ctx.beginPath();
    ctx.arc(knobX, railY, 12, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = aligned ? '#5BE3B8' : '#C8D6D4';
    ctx.font = '600 15px "Inter", sans-serif';
    ctx.fillText(
      aligned
        ? `HARMONIC LOCKED (${Math.round(state.tapeSyncHold * 100)}%...)`
        : 'SCRUB A/D OR CLICK RAIL TO ALIGN CYAN WAVE WITH AMBER CARRIER (0.62)',
      STAGE_W / 2,
      by + 482,
    );

    const segs = 24;
    for (let i = 0; i < segs; i++) {
      const segW = railW / segs;
      const val = (i + 0.5) / segs;
      this.hits.push({
        id: `tape_rail_${i}`,
        x: railX + i * segW,
        y: railY - 22,
        w: segW,
        h: 44,
        action: () => cb.onSetTapePhase(val),
      });
    }

    this.drawBackButton(STAGE_W / 2, by + bh + 38, cb.onBack);
    ctx.restore();
  }

  private drawOptions(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = 'rgba(8, 12, 16, 0.90)';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const px = 310;
    const py = 110;
    const pw = 660;
    const ph = 460;
    ctx.fillStyle = '#131A1F';
    ctx.strokeStyle = 'rgba(62, 198, 216, 0.45)';
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.roundRect(px, py, pw, ph, 12);
    ctx.fill();
    ctx.stroke();

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = '#F2F6F4';
    ctx.font = '700 44px "Amatic SC", sans-serif';
    ctx.fillText('OPTIONS', STAGE_W / 2, py + 44);

    // Subtitles toggle
    const subY = py + 116;
    ctx.textAlign = 'left';
    ctx.font = '600 18px "Inter", sans-serif';
    ctx.fillStyle = '#DCE4E2';
    ctx.fillText('SUBTITLES', px + 56, subY);

    ctx.fillStyle = state.options.subtitles ? '#3EC6D8' : '#2C373C';
    ctx.beginPath();
    ctx.roundRect(px + 420, subY - 18, 148, 36, 8);
    ctx.fill();
    ctx.fillStyle = state.options.subtitles ? '#0B1316' : '#E2E8E6';
    ctx.textAlign = 'center';
    ctx.fillText(state.options.subtitles ? 'ON' : 'OFF', px + 494, subY + 1);
    this.hits.push({
      id: 'opt_subtitles',
      x: px + 420,
      y: subY - 18,
      w: 148,
      h: 36,
      action: cb.onToggleSubtitles,
    });

    const sliders: Array<{ kind: 'music' | 'sfx' | 'vo'; label: string; val: number; y: number }> = [
      { kind: 'music', label: 'MUSIC VOLUME', val: state.options.musicVol, y: py + 196 },
      { kind: 'sfx', label: 'SFX & RADIO VOLUME', val: state.options.sfxVol, y: py + 276 },
      { kind: 'vo', label: 'VOICE VOLUME', val: state.options.voVol, y: py + 356 },
    ];

    sliders.forEach((s) => {
      ctx.textAlign = 'left';
      ctx.font = '600 17px "Inter", sans-serif';
      ctx.fillStyle = '#DCE4E2';
      ctx.fillText(`${s.label} (${s.val}%)`, px + 56, s.y);

      const barX = px + 360;
      const barW = 240;
      ctx.fillStyle = '#263238';
      ctx.beginPath();
      ctx.roundRect(barX, s.y - 6, barW, 12, 6);
      ctx.fill();

      ctx.fillStyle = '#3EC6D8';
      ctx.beginPath();
      ctx.roundRect(barX, s.y - 6, (s.val / 100) * barW, 12, 6);
      ctx.fill();

      for (let step = 0; step <= 10; step++) {
        const segW = barW / 11;
        this.hits.push({
          id: `opt_${s.kind}_${step}`,
          x: barX + step * segW,
          y: s.y - 18,
          w: segW,
          h: 36,
          action: () => cb.onSetVolume(s.kind, step * 10),
        });
      }
    });

    this.drawBackButton(STAGE_W / 2, py + ph + 44, cb.onBack);
    ctx.restore();
  }

  private drawEpilogueDesk(
    state: GameState3D,
    mouseX: number,
    mouseY: number,
    cb: HudCallbacks3D,
  ): void {
    const ctx = this.ctx;
    ctx.save();

    // Sunlit warm oak desk wash
    const oak = ctx.createLinearGradient(0, 0, STAGE_W, STAGE_H);
    oak.addColorStop(0, '#5B3D24');
    oak.addColorStop(0.55, '#724E30');
    oak.addColorStop(1, '#412A18');
    ctx.fillStyle = oak;
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    // Morning window sunbeam shaft across desk
    const sun = ctx.createLinearGradient(120, 0, 920, STAGE_H);
    sun.addColorStop(0, 'rgba(255, 226, 168, 0.28)');
    sun.addColorStop(0.6, 'rgba(255, 226, 168, 0.08)');
    sun.addColorStop(1, 'rgba(255, 226, 168, 0)');
    ctx.fillStyle = sun;
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    const cards = buildEpilogueCards(state.flags, state.affinity, state.loopCount);
    const activeIdx = Math.max(0, Math.min(cards.length - 1, state.epilogueCardIdx));
    const activeCard = cards[activeIdx];

    const slots = [
      { cx: 162, cy: 174 },
      { cx: 368, cy: 168 },
      { cx: 544, cy: 192 },
      { cx: 196, cy: 404 },
      { cx: 416, cy: 422 },
      { cx: 562, cy: 528 },
    ];

    cards.forEach((card, idx) => {
      const slot = slots[idx] ?? { cx: 200, cy: 300 };
      const cw = 152;
      const ch = 172;
      const isSel = idx === activeIdx;

      ctx.save();
      ctx.translate(slot.cx, slot.cy);
      ctx.rotate((card.angleDeg * Math.PI) / 180);
      if (isSel) ctx.scale(1.08, 1.08);
      ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
      ctx.shadowBlur = 14;
      ctx.fillStyle = '#F2EFE6';
      ctx.fillRect(-cw / 2, -ch / 2, cw, ch);
      ctx.shadowBlur = 0;

      if (isSel) {
        ctx.strokeStyle = '#FFD78E';
        ctx.lineWidth = 3;
        ctx.strokeRect(-cw / 2, -ch / 2, cw, ch);
      }

      const photoIdx = Math.min(this.assets.photos.length - 1, idx);
      const img = this.assets.photos[photoIdx];
      if (img && img.complete && img.naturalWidth > 0) {
        ctx.drawImage(img, -cw / 2 + 10, -ch / 2 + 10, cw - 20, cw - 24);
      } else {
        ctx.fillStyle = '#243036';
        ctx.fillRect(-cw / 2 + 10, -ch / 2 + 10, cw - 20, cw - 24);
      }

      ctx.fillStyle = '#1D2528';
      ctx.font = '700 22px "Caveat", cursive';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(card.name, 0, ch / 2 - 20);
      ctx.restore();

      this.hits.push({
        id: `epilogue_card_${idx}`,
        x: slot.cx - cw / 2,
        y: slot.cy - ch / 2,
        w: cw,
        h: ch,
        action: () => cb.onSelectEpilogueCard(idx),
      });
    });

    // Right dossier summary card
    ctx.fillStyle = 'rgba(20, 14, 10, 0.72)';
    ctx.beginPath();
    ctx.roundRect(666, 62, 558, 250, 12);
    ctx.fill();

    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    ctx.fillStyle = '#FFD78E';
    ctx.font = '700 34px "Amatic SC", sans-serif';
    const endingTitle =
      state.endingId === 1
        ? 'BARGAIN // NADIA ERASED'
        : state.endingId === 2
          ? 'SACRIFICE // MAREN REMAINS'
          : 'RELEASE // ALL WALK ASHORE';
    ctx.fillText(`EPILOGUE // ${endingTitle}`, 690, 80);

    ctx.fillStyle = SPEAKER_COLORS[activeCard.speaker];
    ctx.font = '600 21px "Inter", sans-serif';
    ctx.fillText(`${activeCard.name} — ${activeCard.title}`, 690, 126);

    ctx.fillStyle = '#F6F2EA';
    ctx.font = '400 19px "Inter", sans-serif';
    drawWrappedText(ctx, activeCard.summary, 690, 162, 510, 26);

    // Interactive 3-choice Maren reflection or post-reflection continue
    const node = state.activeNode >= 239 ? findNode(state.activeNode) : undefined;
    if (node?.choices) {
      node.choices.forEach((ch, i) => {
        const idx = i as 0 | 1 | 2;
        const bx = 678;
        const by = 342 + idx * 62;
        const bw = 534;
        const bh = 52;
        const hovered =
          mouseX >= bx && mouseX <= bx + bw && mouseY >= by && mouseY <= by + bh;
        ctx.fillStyle =
          ch.tone === 'olive' ? '#4E6235' : ch.tone === 'slate' ? '#3D3E52' : '#5F4934';
        ctx.strokeStyle = hovered ? '#FFD78E' : 'rgba(246, 242, 234, 0.72)';
        ctx.lineWidth = hovered ? 2.5 : 1.6;
        ctx.beginPath();
        ctx.roundRect(bx, by, bw, bh, 22);
        ctx.fill();
        ctx.stroke();

        ctx.fillStyle = '#FFFFFF';
        ctx.font = '700 30px "Amatic SC", sans-serif';
        ctx.textBaseline = 'middle';
        ctx.fillText(`${idx + 1}. ${ch.label}`, bx + 24, by + bh / 2 + 1);

        this.hits.push({
          id: `epilogue_choice_${idx}`,
          x: bx,
          y: by,
          w: bw,
          h: bh,
          action: () => cb.onPickChoice(idx),
        });
      });
    } else {
      ctx.fillStyle = 'rgba(8, 10, 14, 0.78)';
      ctx.beginPath();
      ctx.roundRect(666, 342, 558, 164, 12);
      ctx.fill();
      ctx.fillStyle = '#3EC6D8';
      ctx.font = '600 18px "Inter", sans-serif';
      ctx.fillText('MAREN:', 690, 362);
      ctx.fillStyle = '#F4F1E8';
      ctx.font = '400 19px "Inter", sans-serif';
      drawWrappedText(
        ctx,
        node?.line ?? 'Dawn settles over the pier pilings. Another frequency still hums offshore.',
        690,
        396,
        510,
        26,
      );

      const cx = 945;
      const cy = 564;
      drawDryBrushSwath(ctx, cx, cy, 240, 50);
      ctx.fillStyle = '#4E5E24';
      ctx.font = '700 34px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText('CONTINUE', cx, cy + 2);
      this.hits.push({
        id: 'epilogue_continue',
        x: cx - 130,
        y: cy - 28,
        w: 260,
        h: 56,
        action: cb.onFinishEpilogue,
      });
    }

    ctx.restore();
  }

  private drawLoopTwist(state: GameState3D, cb: HudCallbacks3D): void {
    const ctx = this.ctx;
    ctx.save();
    ctx.fillStyle = '#070B0E';
    ctx.fillRect(0, 0, STAGE_W, STAGE_H);

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = '#FF5A36';
    ctx.font = '600 14px "Inter", sans-serif';
    ctx.fillText('CARRIER SIGNAL PERSISTENCE // 104.7 MHz', STAGE_W / 2, 184);

    ctx.fillStyle = '#F4F6F5';
    ctx.font = '200 54px "Montserrat", sans-serif';
    ctx.fillText(`LOOP ${state.loopCount + 1} READY`, STAGE_W / 2, 246);

    ctx.fillStyle = '#C9D6D4';
    ctx.font = '400 19px "Inter", sans-serif';
    ctx.fillText(
      'Tune 104.7 MHz at Ferry Cove Pier on your next playthrough to warn your past self.',
      STAGE_W / 2,
      320,
    );

    const bx = STAGE_W / 2;
    const by = 432;
    drawDryBrushSwath(ctx, bx, by, 280, 56);
    ctx.fillStyle = '#4E5E24';
    ctx.font = '700 38px "Amatic SC", sans-serif';
    ctx.fillText('BEGIN NEXT LOOP', bx, by + 2);
    this.hits.push({
      id: 'loop_twist_start',
      x: bx - 150,
      y: by - 30,
      w: 300,
      h: 60,
      action: cb.onBeginNewLoop,
    });

    this.drawBackButton(bx, 524, cb.onBack);
    ctx.restore();
  }

  private drawBackButton(cx: number, cy: number, onBack: () => void): void {
    const ctx = this.ctx;
    drawDryBrushSwath(ctx, cx, cy, 170, 46);
    ctx.fillStyle = '#4E5E24';
    ctx.font = '700 34px "Amatic SC", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('BACK', cx, cy + 2);
    this.hits.push({
      id: 'btn_back',
      x: cx - 95,
      y: cy - 25,
      w: 190,
      h: 50,
      action: onBack,
    });
  }
}

function wrapBubbleLines(text: string, maxCols: number): string[] {
  const words = text.split(/\s+/);
  const lines: string[] = [];
  let cur = '';
  for (const w of words) {
    if (!cur) {
      cur = w;
    } else if (cur.length + 1 + w.length <= maxCols) {
      cur = `${cur} ${w}`;
    } else {
      lines.push(cur);
      cur = w;
    }
  }
  if (cur) lines.push(cur);
  return lines.slice(0, 2);
}

function drawWrappedText(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  maxWidth: number,
  lineHeight: number,
): void {
  const words = text.split(/\s+/);
  let line = '';
  let cy = y;
  for (const word of words) {
    const test = line ? `${line} ${word}` : word;
    if (ctx.measureText(test).width > maxWidth && line) {
      ctx.fillText(line, x, cy);
      line = word;
      cy += lineHeight;
    } else {
      line = test;
    }
  }
  if (line) {
    ctx.fillText(line, x, cy);
  }
}
