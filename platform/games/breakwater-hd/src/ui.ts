import { drawCharacterPin } from './characters.js';
import {
  ACHIEVEMENTS,
  ANOMALIES,
  FIELD_LOGS,
  OBJECTIVES,
  PHOTOS,
  buildEpilogueCards,
  endingSummary,
  findNode,
} from './data/story.js';
import { WORLD_LOCATIONS, sampleWalkY } from './data/world.js';
import { LETTERBOX_H, STAGE_H, STAGE_W } from './renderer.js';

export interface UiAssetStore {
  mapImage: HTMLImageElement | null;
  photos: HTMLImageElement[];
}
import {
  FLAGS,
  SPEAKER_COLORS,
  type AnomalyEntry,
  type DialogueChoice,
  type GameState,
  type LocationId,
  type StoryNode,
  type UiHitRect,
} from './types.js';

export function findMatchingAnomaly(
  location: LocationId,
  freqTenths: number,
  loopCount: number,
): AnomalyEntry | undefined {
  return ANOMALIES.find(
    (a) =>
      a.location === location &&
      (!a.ngPlusOnly || loopCount >= 1) &&
      Math.abs(a.freqTenths - freqTenths) <= 2,
  );
}

/**
 * Authentic vertical-streaked dry-brush white chalk/paint swipe (`u_0095`, `crop_08`, `crop_12`).
 * Dense soft chalk paint core behind glyphs with jagged organic brush bristles along outer fringe.
 */
export function drawDryBrushSwath(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  w: number,
  h: number,
  _timeSec: number,
): void {
  ctx.save();
  const span = w + 38;
  const x0 = cx - span / 2;

  // Dense soft horizontal chalk core so glyph strokes are 100% razor-sharp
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

  // Irregular vertical bristle fringe strokes top/bottom/ends (zero barcode gaps inside text!)
  const count = 74;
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

export function drawTitleScreen(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  hoverId: string | null,
  onStart: () => void,
): void {
  // Soft atmospheric dark scrim spanning full canvas so ZERO horizontal seam appears
  const scrim = ctx.createRadialGradient(STAGE_W / 2, 315, 60, STAGE_W / 2, 315, 620);
  scrim.addColorStop(0, 'rgba(6, 12, 16, 0.56)');
  scrim.addColorStop(1, 'rgba(6, 12, 16, 0)');
  ctx.fillStyle = scrim;
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Ultra-thin geometric BREAKWATER wordmark (92px Montserrat 200, 20px tracking)
  // cleanly bisected across its exact horizontal midline by a 2px white line (`u_0090`)
  ctx.save();
  ctx.font = '200 92px "Montserrat", "Helvetica Neue", sans-serif';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  const letters = 'BREAKWATER'.split('');
  const tracking = 20;
  const widths = letters.map((ch) => ctx.measureText(ch).width);
  const totalW = widths.reduce((a, b) => a + b, 0) + tracking * (letters.length - 1);
  const titleY = 294;
  const startX = STAGE_W / 2 - totalW / 2;

  ctx.fillStyle = 'rgba(255, 255, 255, 0.96)';
  let penX = startX;
  letters.forEach((ch, idx) => {
    ctx.fillText(ch, penX, titleY);
    penX += widths[idx] + tracking;
  });

  // Continuous bisecting white horizontal line extending 30px past both ends
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.96)';
  ctx.lineWidth = 2.0;
  ctx.beginPath();
  ctx.moveTo(startX - 30, titleY - 1);
  ctx.lineTo(startX + totalW + 30, titleY - 1);
  ctx.stroke();

  if (state.loopCount >= 1) {
    ctx.textAlign = 'center';
    ctx.fillStyle = '#E2B448';
    ctx.font = '700 28px "Amatic SC", sans-serif';
    ctx.fillText('TIMELINE LOOP ACTIVE', STAGE_W / 2, titleY + 86);
  }

  // Concentric hand-drawn double rings around START (`u_0092`, radii 36px & 40px)
  const sx = STAGE_W / 2;
  const sy = 515;
  const hovered = hoverId === 'title_start';
  const pulse = Math.sin(state.timeSec * 2.8) * 1.5;
  const rInner = hovered ? 38 : 36;
  const rOuter = rInner + 4;

  drawSketchCircle(ctx, sx, sy, rInner + pulse * 0.4, 'rgba(255,255,255,0.92)', 1.8, 0);
  drawSketchCircle(ctx, sx, sy, rOuter - pulse * 0.3, 'rgba(255,255,255,0.62)', 1.2, 1.7);

  ctx.textAlign = 'center';
  ctx.fillStyle = hovered ? '#D4E059' : '#FFFFFF';
  ctx.font = '700 38px "Amatic SC", sans-serif';
  ctx.fillText('START', sx, sy + 2);
  ctx.restore();

  hits.push({
    id: 'title_start',
    x: sx - 76,
    y: sy - 76,
    w: 152,
    h: 152,
    action: onStart,
  });
}

function drawSketchCircle(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  r: number,
  color: string,
  lineWidth: number,
  phase: number,
): void {
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = lineWidth;
  ctx.beginPath();
  const steps = 48;
  for (let i = 0; i <= steps; i++) {
    const a = (i / steps) * Math.PI * 2;
    const wobble = Math.sin(a * 5 + phase) * 1.1 + Math.cos(a * 3 - phase) * 0.8;
    const px = cx + Math.cos(a) * (r + wobble);
    const py = cy + Math.sin(a) * (r + wobble);
    if (i === 0) {
      ctx.moveTo(px, py);
    } else {
      ctx.lineTo(px, py);
    }
  }
  ctx.closePath();
  ctx.stroke();
  ctx.restore();
}

export function drawMainMenu(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onSelect: (idx: number) => void,
): void {
  const items = state.hasSaveProgress
    ? ['CONTINUE', 'NEW GAME', 'OPTIONS', 'ACHIEVEMENTS']
    : ['NEW GAME', 'OPTIONS', 'ACHIEVEMENTS'];

  const rx = 1045;
  const startY = state.hasSaveProgress ? 415 : 455;
  const stepY = 64;

  ctx.save();
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';

  items.forEach((label, idx) => {
    const cy = startY + idx * stepY;
    const selected = state.menuIdx === idx;
    const bw = Math.max(190, label.length * 22 + 54);
    if (selected) {
      drawDryBrushSwath(ctx, rx, cy, bw, 50, state.timeSec);
      ctx.fillStyle = '#1A1C18';
    } else {
      ctx.fillStyle = '#ECECE7';
      ctx.shadowColor = 'rgba(0,0,0,0.65)';
      ctx.shadowBlur = 8;
    }
    ctx.font = '700 44px "Amatic SC", sans-serif';
    ctx.fillText(label, rx, cy + 2);
    ctx.shadowBlur = 0;

    hits.push({
      id: `menu_${idx}`,
      x: rx - bw / 2,
      y: cy - 28,
      w: bw,
      h: 56,
      action: () => onSelect(idx),
    });
  });

  ctx.fillStyle = 'rgba(182, 188, 178, 0.72)';
  ctx.font = '400 22px "Amatic SC", sans-serif';
  ctx.textAlign = 'right';
  ctx.fillText('v. 1.0.0', STAGE_W - 44, STAGE_H - LETTERBOX_H - 18);
  ctx.restore();
}

export function drawGameplayHud(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  hoverId: string | null,
  callbacks: {
    onPause: () => void;
    onToggleRadio: () => void;
    onPickChoice: (idx: 0 | 1 | 2) => void;
    onSetFreq: (freqTenths: number) => void;
    onLockRadio: () => void;
  },
): void {
  const node = state.activeNode >= 0 ? findNode(state.activeNode) : undefined;

  // Top-left hand-sketched double-lined `||` pause icon (`crop_01_signposts_hud.png`)
  const pauseHovered = hoverId === 'hud_pause';
  ctx.save();
  ctx.strokeStyle = pauseHovered || state.radioOpen ? '#3EC6D8' : 'rgba(240, 242, 236, 0.88)';
  ctx.lineWidth = 2.2;
  // Twin slightly hand-drawn tall pause rectangles
  ctx.strokeRect(46, 52, 13, 38);
  ctx.strokeRect(47.5, 53.5, 11, 35);
  ctx.strokeRect(68, 52, 13, 38);
  ctx.strokeRect(69.5, 53.5, 11, 35);
  ctx.restore();

  hits.push({
    id: 'hud_pause',
    x: 38,
    y: 44,
    w: 54,
    h: 54,
    action: callbacks.onPause,
  });

  // Whisper-subtle top-right pocket radio toggle icon (alpha=0.45 matching top-left pause icon)
  const radioHovered = hoverId === 'hud_radio';
  if (!state.radioOpen) {
    ctx.save();
    const rx = STAGE_W - 74;
    const ry = 56;
    ctx.strokeStyle = radioHovered ? '#3EC6D8' : 'rgba(240, 242, 236, 0.45)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.roundRect(rx, ry, 28, 22, 4);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(rx + 6, ry);
    ctx.lineTo(rx + 18, ry - 11);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(rx + 19, ry + 11, 4.5, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
    hits.push({
      id: 'hud_radio',
      x: STAGE_W - 84,
      y: 42,
      w: 48,
      h: 46,
      action: callbacks.onToggleRadio,
    });
  }

  // 3-choice organic hand-drawn speech bubbles (`crop_04_dialogue_bubbles.png`)
  if (node?.choices) {
    drawDialogueChoiceBubbles(
      ctx,
      state,
      node.choices,
      hits,
      hoverId,
      callbacks.onPickChoice,
    );
  }

  // Mixed-case bottom subtitles (`crop_03_dual_subtitles.png`) + whisper-thin choice countdown on top edge
  if (node && state.options.subtitles) {
    const choiceProgress = node.choices
      ? Math.max(0, Math.min(1, 1 - state.nodeElapsed / Math.max(0.5, state.nodeDuration)))
      : null;
    drawMixedCaseSubtitles(ctx, node, choiceProgress);
  }

  // Diegetic Pocket Shortwave Radio (`radioOpen`)
  if (state.radioOpen) {
    drawPocketRadioOverlay(ctx, state, hits, callbacks.onSetFreq, callbacks.onLockRadio, callbacks.onToggleRadio);
  }

  // Subtle toast notification (log/photo/achievement/locked)
  if (state.toastTimer > 0 && state.toastText && !state.radioOpen) {
    ctx.save();
    const tw = Math.max(240, state.toastText.length * 14 + 48);
    const tx = STAGE_W - tw - 42;
    const ty = 52;
    ctx.fillStyle = 'rgba(13, 21, 26, 0.88)';
    ctx.strokeStyle = '#3EC6D8';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.roundRect(tx, ty, tw, 42, 8);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '700 28px "Amatic SC", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(state.toastText, tx + tw / 2, ty + 22);
    ctx.restore();
  }
}

/**
 * 3-choice organic hand-drawn matte speech bubbles (`crop_04_dialogue_bubbles.png`)
 * with long curved swooping tails toward Maren.
 */
function drawDialogueChoiceBubbles(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  choices: [DialogueChoice, DialogueChoice, DialogueChoice],
  hits: UiHitRect[],
  hoverId: string | null,
  onPickChoice: (idx: 0 | 1 | 2) => void,
): void {
  const marenScreenX = Math.max(270, Math.min(STAGE_W - 270, state.playerX - state.camX));
  const loc = WORLD_LOCATIONS[state.location];
  const marenGroundY = sampleWalkY(loc, state.playerX);
  const headY = Math.max(245, marenGroundY - 96);

  const topY = Math.max(88, headY - 152);
  const sideY = Math.max(176, headY - 72);

  const positions = [
    { x: Math.max(240, Math.min(STAGE_W - 240, marenScreenX)), y: topY },
    { x: Math.max(195, Math.min(marenScreenX - 185, STAGE_W / 2 - 140)), y: sideY },
    { x: Math.min(STAGE_W - 195, Math.max(marenScreenX + 185, STAGE_W / 2 + 140)), y: sideY },
  ];

  const palette: Record<DialogueChoice['tone'], string> = {
    olive: '#4E6235',
    slate: '#3D3E52',
    brown: '#5F4934',
  };

  choices.forEach((ch, i) => {
    const idx = i as 0 | 1 | 2;
    const pos = positions[idx];
    const lines = wrapBubbleLines(ch.label.toUpperCase(), 15);
    ctx.save();
    ctx.font = '700 38px "Amatic SC", sans-serif';
    const maxLineW = Math.max(...lines.map((l) => ctx.measureText(l).width), 130);
    const bw = Math.min(340, Math.max(210, maxLineW + 64));
    const bh = lines.length > 1 ? 110 : 86;
    const bx = pos.x - bw / 2;
    const by = pos.y - bh / 2;

    const hovered = hoverId === `choice_${idx}` || state.choiceCursor === idx;
    const fill = palette[ch.tone];

    // Long curved swooping tail pointing cleanly toward Maren's head (`headY - 6`, `crop_04`)
    const tailBaseX = idx === 0 ? pos.x + 8 : idx === 1 ? pos.x + 52 : pos.x - 52;
    const tailBaseY = by + bh - 6;
    const tipX = marenScreenX + (idx === 0 ? 4 : idx === 1 ? -18 : 18);
    const tipY = Math.max(tailBaseY + 12, headY - 6);

    ctx.fillStyle = fill;
    ctx.globalAlpha = hovered ? 0.96 : 0.91;

    // Soft organic pillow hull + curved tapered tail
    ctx.beginPath();
    ctx.moveTo(bx + 28, by + 3);
    ctx.quadraticCurveTo(pos.x, by - 6, bx + bw - 28, by + 3);
    ctx.quadraticCurveTo(bx + bw + 8, pos.y, bx + bw - 24, by + bh - 5);
    ctx.lineTo(tailBaseX + 13, tailBaseY);
    ctx.quadraticCurveTo(tailBaseX + 4, (tailBaseY + tipY) * 0.55, tipX, tipY);
    ctx.quadraticCurveTo(tailBaseX - 9, (tailBaseY + tipY) * 0.55, tailBaseX - 9, tailBaseY);
    ctx.lineTo(bx + 24, by + bh - 5);
    ctx.quadraticCurveTo(bx - 8, pos.y, bx + 28, by + 3);
    ctx.closePath();
    ctx.fill();

    ctx.globalAlpha = 1;
    ctx.fillStyle = hovered ? '#D4E059' : '#ECECE7';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    if (lines.length === 1) {
      ctx.fillText(lines[0], pos.x, pos.y + 2);
    } else {
      ctx.fillText(lines[0], pos.x, pos.y - 18);
      ctx.fillText(lines[1], pos.x, pos.y + 18);
    }
    ctx.restore();

    hits.push({
      id: `choice_${idx}`,
      x: bx,
      y: by,
      w: bw,
      h: bh,
      action: () => onPickChoice(idx),
    });
  });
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
  if (cur) {
    lines.push(cur);
  }
  return lines.slice(0, 2);
}

/** Mixed-case bottom subtitles (`crop_03_dual_subtitles.png`). */
function drawMixedCaseSubtitles(
  ctx: CanvasRenderingContext2D,
  node: StoryNode,
  choiceProgress: number | null,
): void {
  const rows: Array<{ speaker: StoryNode['speaker']; text: string }> = [];
  if (node.secondarySpeaker && node.secondaryLine) {
    rows.push({ speaker: node.secondarySpeaker, text: node.secondaryLine });
  }
  rows.push({ speaker: node.speaker, text: node.line });

  ctx.save();
  ctx.font = '400 22px "Inter", sans-serif';
  const rowH = 38;
  const baseY = STAGE_H - LETTERBOX_H - (rows.length - 1) * (rowH + 6) - 18;

  rows.forEach((row, idx) => {
    const label = `${row.speaker.toUpperCase()}: `;
    ctx.font = '600 21px "Inter", sans-serif';
    const labelW = ctx.measureText(label).width;
    ctx.font = '400 21px "Inter", sans-serif';
    const textW = ctx.measureText(row.text).width;

    const totalW = Math.min(STAGE_W - 120, labelW + textW + 44);
    const pillX = (STAGE_W - totalW) / 2;
    const pillY = baseY + idx * (rowH + 6);

    ctx.fillStyle = 'rgba(8, 10, 14, 0.72)';
    ctx.beginPath();
    ctx.roundRect(pillX, pillY, totalW, rowH, 10);
    ctx.fill();

    // Whisper-thin 2px countdown hairline along top edge of subtitle pill (zero tail collisions)
    if (idx === 0 && choiceProgress !== null) {
      ctx.fillStyle = 'rgba(62, 198, 216, 0.55)';
      ctx.fillRect(pillX, pillY, totalW * choiceProgress, 2);
    }

    const startX = pillX + (totalW - (labelW + textW)) / 2;
    const textY = pillY + rowH / 2 + 1;

    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = '600 21px "Inter", sans-serif';
    ctx.fillStyle = SPEAKER_COLORS[row.speaker];
    ctx.fillText(label, startX, textY);

    ctx.font = '400 21px "Inter", sans-serif';
    ctx.fillStyle = '#ECECE7';
    ctx.fillText(row.text, startX + labelW, textY, totalW - labelW - 24);
  });
  ctx.restore();
}

/**
 * Exact Diegetic Over-Head Pocket Shortwave Radio (`walk-and-tune`):
 * Zero dark box — pure additive glowing linework with scrolling 0.2/1.0 MHz ticks & integer numerals,
 * angled outer end-brackets, concentric proximity wave ripples, and coral-orange lock glow.
 */
function drawPocketRadioOverlay(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onSetFreq: (freqTenths: number) => void,
  onLockRadio: () => void,
  onCloseRadio: () => void,
): void {
  const loc = WORLD_LOCATIONS[state.location];
  const marenScreenX = Math.max(210, Math.min(STAGE_W - 210, state.playerX - state.camX));
  const marenGroundY = sampleWalkY(loc, state.playerX);
  const marenHeadY = Math.max(190, marenGroundY - 108);

  let nearestDist = 999;
  const matched = findMatchingAnomaly(state.location, state.radioFreqTenths, state.loopCount);
  for (const a of ANOMALIES) {
    if (a.location === state.location && (!a.ngPlusOnly || state.loopCount >= 1)) {
      nearestDist = Math.min(nearestDist, Math.abs(a.freqTenths - state.radioFreqTenths));
    }
  }
  const proximity = nearestDist > 18 ? 0 : Math.max(0, Math.min(1, 1 - nearestDist / 18));
  const locked = Boolean(matched) || proximity > 0.85;

  // Shallow ~65 deg circular arc directly above Maren's head (`headY - 26`)
  const apexY = Math.max(82, marenHeadY - 26);
  const arcR = 230;
  const arcCx = marenScreenX;
  const arcCy = apexY + arcR;
  const halfAngle = (32.5 * Math.PI) / 180;
  const aStart = -Math.PI / 2 - halfAngle;
  const aEnd = -Math.PI / 2 + halfAngle;
  const visibleHalfTenths = 15; // ±1.5 MHz window scrolling across the ~65 deg sector

  const bracketCol = locked ? '#E2F05A' : '#E8D978';
  const tickBaseCol = '#F0EEE6';
  const activeCol = locked ? '#FF5A36' : '#F0EEE6';

  ctx.save();
  ctx.globalCompositeOperation = 'lighter';

  // Main faint curved baseline along the 65 deg sector
  ctx.strokeStyle = locked ? 'rgba(226, 240, 90, 0.42)' : 'rgba(240, 238, 230, 0.28)';
  ctx.lineWidth = 1.4;
  ctx.beginPath();
  ctx.arc(arcCx, arcCy, arcR, aStart, aEnd);
  ctx.stroke();

  // Two angled elongated outer end-brackets (`\` left, `/` right)
  ctx.strokeStyle = bracketCol;
  ctx.shadowColor = bracketCol;
  ctx.shadowBlur = locked ? 12 : 7;
  ctx.lineWidth = 2.3;
  for (const endA of [aStart, aEnd]) {
    const rIn = arcR - 14;
    const rOut = arcR + 22;
    ctx.beginPath();
    ctx.moveTo(arcCx + Math.cos(endA) * rIn, arcCy + Math.sin(endA) * rIn);
    ctx.lineTo(arcCx + Math.cos(endA) * rOut, arcCy + Math.sin(endA) * rOut);
    ctx.stroke();
  }

  // 2-3 subtle concentric radial wave ripples outside outer brackets when near signal (`proximity > 0.25`)
  if (proximity > 0.25) {
    const rippleCount = proximity > 0.7 ? 3 : 2;
    for (let r = 0; r < rippleCount; r++) {
      const phase = ((state.timeSec * 1.9 + r / rippleCount) % 1);
      const offsetA = 0.045 + phase * 0.14;
      const alpha = (1 - phase) * proximity * 0.72;
      ctx.strokeStyle = locked
        ? `rgba(226, 240, 90, ${alpha.toFixed(3)})`
        : `rgba(232, 217, 120, ${alpha.toFixed(3)})`;
      ctx.lineWidth = 1.6;
      // Left wave arc
      ctx.beginPath();
      ctx.arc(arcCx, arcCy, arcR + 4, aStart - offsetA - 0.06, aStart - offsetA + 0.02);
      ctx.stroke();
      // Right wave arc
      ctx.beginPath();
      ctx.arc(arcCx, arcCy, arcR + 4, aEnd + offsetA - 0.02, aEnd + offsetA + 0.06);
      ctx.stroke();
    }
  }

  // Scrolling radial ticks (major every 1.0 MHz, 4 minor every 0.2 MHz) + crisp integer numerals
  const minTick = Math.max(880, Math.floor((state.radioFreqTenths - visibleHalfTenths) / 2) * 2);
  const maxTick = Math.min(1080, Math.ceil((state.radioFreqTenths + visibleHalfTenths) / 2) * 2);
  ctx.font = '600 14px "Inter", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';

  for (let f = minTick; f <= maxTick; f += 2) {
    const delta = f - state.radioFreqTenths;
    if (Math.abs(delta) > visibleHalfTenths) continue;
    const normPos = delta / visibleHalfTenths; // -1..+1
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

  // Tall fixed center needle at the arc's apex
  const needleA = -Math.PI / 2;
  ctx.strokeStyle = activeCol;
  ctx.shadowColor = activeCol;
  ctx.shadowBlur = locked ? 14 : 6;
  ctx.lineWidth = 2.8;
  ctx.beginPath();
  ctx.moveTo(arcCx + Math.cos(needleA) * (arcR - 10), arcCy + Math.sin(needleA) * (arcR - 10));
  ctx.lineTo(arcCx + Math.cos(needleA) * (arcR + 18), arcCy + Math.sin(needleA) * (arcR + 18));
  ctx.stroke();

  // Whisper-thin glowing anomaly lock prompt cleanly ABOVE the arc apex so inner halo stays clear
  const inStage2Crack =
    state.location === 'sea_caves' &&
    !state.flags[FLAGS.RIFT_OPENED] &&
    Math.abs(state.radioFreqTenths - 942) <= 2;
  if (matched) {
    ctx.font = '700 24px "Amatic SC", sans-serif';
    ctx.fillStyle = '#FF5A36';
    ctx.shadowColor = 'rgba(255, 90, 54, 0.75)';
    ctx.shadowBlur = 10;
    ctx.fillText(`${(state.radioFreqTenths / 10).toFixed(1)} MHZ — ${matched.title} (LOCK)`, arcCx, apexY - 44);
  } else if (inStage2Crack) {
    ctx.font = '700 23px "Amatic SC", sans-serif';
    ctx.fillStyle = '#E02E24';
    ctx.shadowColor = 'rgba(224, 46, 36, 0.85)';
    ctx.shadowBlur = 12;
    ctx.fillText('94.2 MHZ — CRIMSON FRACTURE (SWEEP TO 96.4)', arcCx, apexY - 44);
  } else if (proximity > 0.25) {
    ctx.font = '600 13px "Inter", sans-serif';
    ctx.fillStyle = 'rgba(232, 217, 120, 0.88)';
    ctx.shadowBlur = 6;
    ctx.fillText(`${(state.radioFreqTenths / 10).toFixed(1)} MHz`, arcCx, apexY - 42);
  }

  // Subtle ringed close cross tucked right outside the right outer bracket
  const cxBtn = Math.round(arcCx + Math.cos(aEnd) * (arcR + 14) + 22);
  const cyBtn = Math.round(arcCy + Math.sin(aEnd) * (arcR + 14) - 4);
  ctx.shadowBlur = 0;
  ctx.strokeStyle = 'rgba(232, 240, 238, 0.52)';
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
  ctx.restore();

  hits.push({
    id: 'radio_close',
    x: cxBtn - 12,
    y: cyBtn - 12,
    w: 24,
    h: 24,
    action: onCloseRadio,
  });

  // Clickable horizontal tuning zones spanning the arc so mouse drag/click works smoothly
  const railX = arcCx - 130;
  const railW = 260;
  for (let i = 0; i < 20; i++) {
    const segW = railW / 20;
    const f = 880 + i * 10 + 5;
    hits.push({
      id: `radio_rail_${i}`,
      x: railX + i * segW,
      y: apexY - 30,
      w: segW,
      h: 48,
      action: () => onSetFreq(f),
    });
  }

  if (matched) {
    hits.push({
      id: 'radio_lock_banner',
      x: arcCx - 150,
      y: apexY - 62,
      w: 300,
      h: 34,
      action: onLockRadio,
    });
  }
}

/**
 * Pause Map screen (`s_0053`, `crop_06`, `crop_07`, `crop_08`).
 */
export function drawPauseMap(
  ctx: CanvasRenderingContext2D,
  assets: UiAssetStore,
  state: GameState,
  hits: UiHitRect[],
  onMenuAction: (idx: number) => void,
  onToggleZoom: () => void,
): void {
  // Dimmed live world behind vintage paper map (`s_0053`)
  ctx.save();
  ctx.fillStyle = 'rgba(7, 13, 17, 0.54)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  const zoomed = state.mapZoomed;
  const mx = zoomed ? 42 : 66;
  const my = zoomed ? 44 : 114;
  const mw = zoomed ? 1196 : 856;
  const mh = zoomed ? 626 : 482;

  // Vintage paper island map
  ctx.save();
  ctx.globalAlpha = zoomed ? 0.98 : 0.92;
  if (assets.mapImage && assets.mapImage.complete && assets.mapImage.naturalWidth > 0) {
    ctx.drawImage(assets.mapImage, mx, my, mw, mh);
  } else {
    ctx.fillStyle = '#D6D2C4';
    ctx.fillRect(mx, my, mw, mh);
  }
  ctx.restore();

  // Thin crisp paper border
  ctx.strokeStyle = 'rgba(240, 238, 228, 0.78)';
  ctx.lineWidth = 2;
  ctx.strokeRect(mx, my, mw, mh);

  // Double-bordered BREAKWATER POINT cartouche (`crop_06`)
  const cx = mx + 22;
  const cy = my + 18;
  const cw = zoomed ? 238 : 194;
  const ch = zoomed ? 112 : 94;
  ctx.fillStyle = 'rgba(232, 231, 221, 0.86)';
  ctx.fillRect(cx, cy, cw, ch);
  ctx.strokeStyle = '#3B423D';
  ctx.lineWidth = 2;
  ctx.strokeRect(cx, cy, cw, ch);
  ctx.lineWidth = 1;
  ctx.strokeRect(cx + 4, cy + 4, cw - 8, ch - 8);

  ctx.fillStyle = '#1E2C2D';
  ctx.font = `700 ${zoomed ? 36 : 30}px "Amatic SC", sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('BREAKWATER', cx + cw / 2, cy + ch * 0.34);
  ctx.fillText('POINT', cx + cw / 2, cy + ch * 0.72);

  ctx.fillStyle = '#1F2625';
  ctx.font = `700 ${zoomed ? 22 : 18}px "Amatic SC", sans-serif`;
  ctx.textAlign = 'left';
  ctx.fillText('FOR GUIDED TOUR, TUNE', cx, cy + ch + 18);
  ctx.fillText('INTO STATION 102.3', cx, cy + ch + 38);

  // Map landmark pins, green highlight on current location, & character face pins
  const locList = Object.values(WORLD_LOCATIONS);
  for (const l of locList) {
    const px = mx + l.mapPin.x * mw;
    const py = my + l.mapPin.y * mh;
    const isCurrent = l.id === state.location;

    if (isCurrent) {
      ctx.save();
      ctx.fillStyle = 'rgba(139, 162, 54, 0.46)';
      ctx.beginPath();
      ctx.ellipse(px, py, zoomed ? 64 : 48, zoomed ? 34 : 26, -0.08, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }

    // Small vintage paper label tag matching `crop_06`
    ctx.save();
    ctx.font = `700 ${zoomed ? 26 : 21}px "Amatic SC", sans-serif`;
    const tw = ctx.measureText(l.mapPin.label).width + 14;
    ctx.fillStyle = 'rgba(232, 232, 224, 0.85)';
    ctx.fillRect(px - tw / 2, py + 12, tw, zoomed ? 26 : 22);
    ctx.fillStyle = '#252A28';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(l.mapPin.label, px, py + (zoomed ? 25 : 23));
    ctx.restore();

    if (isCurrent) {
      drawCharacterPin(ctx, 'Maren', px + 10, py - 8, zoomed ? 18 : 14);
      drawCharacterPin(ctx, 'Toby', px - 14, py - 10, zoomed ? 16 : 12);
    }
  }

  // Friend target pins (Theo at Signal Tower, Nadia at Breakwater Bunker)
  if (!state.flags[FLAGS.THEO_RESCUED]) {
    const st = WORLD_LOCATIONS.signal_tower;
    drawCharacterPin(ctx, 'Theo', mx + st.mapPin.x * mw - 22, my + st.mapPin.y * mh - 6, zoomed ? 15 : 12);
  }
  if (!state.flags[FLAGS.NADIA_RESOLVED]) {
    const bb = WORLD_LOCATIONS.breakwater_bunker;
    drawCharacterPin(ctx, 'Nadia', mx + bb.mapPin.x * mw - 22, my + bb.mapPin.y * mh - 6, zoomed ? 15 : 12);
  }

  // Handwritten black-marker Caveat objective annotations (`Save Theo!` / `Help Nadia!`)
  for (const obj of OBJECTIVES) {
    const lo = obj.id.toLowerCase();
    const done = Boolean(state.objectivesDone[obj.id] || state.objectivesDone[lo]);
    const active = Boolean(state.objectivesActive[obj.id] || state.objectivesActive[lo]);
    if (!done && !active) {
      continue;
    }
    if (obj.id !== 'FIND_THEO' && obj.id !== 'FIND_NADIA' && obj.id !== 'DESCEND_VAULT') {
      continue;
    }
    const targetLoc = WORLD_LOCATIONS[obj.location];
    const ox = mx + targetLoc.mapPin.x * mw - (obj.id === 'FIND_THEO' ? 112 : 8);
    const oy = my + targetLoc.mapPin.y * mh - (obj.id === 'FIND_THEO' ? 16 : 68);

    ctx.save();
    ctx.translate(ox, oy);
    ctx.rotate(obj.id === 'FIND_THEO' ? -0.22 : 0.14);
    ctx.fillStyle = '#151817';
    ctx.font = `700 ${zoomed ? 34 : 27}px "Caveat", cursive`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(obj.mapLabel, 0, 0);

    if (done) {
      const lw = ctx.measureText(obj.mapLabel).width + 10;
      ctx.strokeStyle = '#151817';
      ctx.lineWidth = 3.2;
      ctx.beginPath();
      ctx.moveTo(-lw / 2, 2);
      ctx.lineTo(lw / 2, -2);
      ctx.stroke();
    } else if (active) {
      // Curved hand-drawn ink arrow pointing cleanly toward target character pin
      ctx.strokeStyle = '#151817';
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      if (obj.id === 'FIND_THEO') {
        ctx.moveTo(26, 8);
        ctx.quadraticCurveTo(54, 14, 72, 12);
        ctx.lineTo(63, 4);
        ctx.moveTo(72, 12);
        ctx.lineTo(64, 20);
      } else {
        ctx.moveTo(4, 16);
        ctx.quadraticCurveTo(-8, 34, -2, 46);
        ctx.lineTo(-9, 38);
        ctx.moveTo(-2, 46);
        ctx.lineTo(7, 40);
      }
      ctx.stroke();
    }
    ctx.restore();
  }

  // Anomalies counter bottom-right of map (`crop_06`)
  ctx.fillStyle = '#1E2322';
  ctx.font = `700 ${zoomed ? 30 : 25}px "Amatic SC", sans-serif`;
  ctx.textAlign = 'center';
  ctx.fillText('ANOMALIES', mx + mw * 0.85, my + mh - (zoomed ? 64 : 50));
  ctx.fillText(`${state.anomaliesFound.length}/12`, mx + mw * 0.85, my + mh - (zoomed ? 34 : 26));

  // Square zoom magnifier icon bottom-left (`s_0053`)
  const zx = 68;
  const zy = STAGE_H - LETTERBOX_H - 68;
  ctx.fillStyle = 'rgba(205, 206, 200, 0.85)';
  ctx.fillRect(zx, zy, 52, 52);
  ctx.strokeStyle = '#2A2F2C';
  ctx.lineWidth = 2;
  ctx.strokeRect(zx + 2, zy + 2, 48, 48);
  ctx.beginPath();
  ctx.arc(zx + 28, zy + 23, 10, 0, Math.PI * 2);
  ctx.moveTo(zx + 21, zy + 30);
  ctx.lineTo(zx + 13, zy + 39);
  ctx.stroke();
  ctx.font = '700 18px "Inter", sans-serif';
  ctx.fillStyle = '#1D2220';
  ctx.fillText(zoomed ? '-' : '+', zx + 28, zy + 24);

  hits.push({
    id: 'map_zoom_btn',
    x: zx,
    y: zy,
    w: 52,
    h: 52,
    action: onToggleZoom,
  });

  // Right-side vertical pause menu (`crop_08_pause_menu_items.png`)
  if (!zoomed) {
    const items = ['RESUME', 'PHOTOS', 'LETTERS', 'OPTIONS', 'MAIN MENU'];
    const rx = 1090;
    const startY = 172;
    const stepY = 82;
    items.forEach((label, idx) => {
      const cy = startY + idx * stepY;
      const selected = state.menuIdx === idx;
      const bw = Math.max(185, label.length * 22 + 54);
      if (selected) {
        drawDryBrushSwath(ctx, rx, cy, bw, 56, state.timeSec);
        ctx.fillStyle = '#4E5E24';
      } else {
        ctx.fillStyle = '#ECECE7';
      }
      ctx.font = '700 44px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(label, rx, cy + 2);

      hits.push({
        id: `pause_menu_${idx}`,
        x: rx - bw / 2,
        y: cy - 30,
        w: bw,
        h: 60,
        action: () => onMenuAction(idx),
      });
    });

    // Version tag subtle top-left above map (`s_0053`)
    ctx.fillStyle = 'rgba(200, 206, 200, 0.45)';
    ctx.font = '400 18px "Amatic SC", sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText('v. 1.0.0', 74, 52);
  }
  ctx.restore();
}

/** `PHOTOS` 3+3+1 Polaroid wall (`crop_11_photos_polaroids.png`). */
export function drawPausePhotos(
  ctx: CanvasRenderingContext2D,
  assets: UiAssetStore,
  state: GameState,
  hits: UiHitRect[],
  onSelectPhoto: (idx: number) => void,
  onBack: () => void,
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(10, 18, 22, 0.80)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  const sel = Math.max(0, Math.min(PHOTOS.length - 1, state.galleryCursor));
  const gx0 = 200;
  const gy0 = 76;
  const colGap = 232;
  const rowGap = 198;
  const cardW = 166;
  const cardH = 182;

  for (let i = 0; i < PHOTOS.length; i++) {
    const col = i % 3;
    const row = Math.floor(i / 3);
    const cx = gx0 + col * colGap;
    const cy = gy0 + row * rowGap;
    const unlocked = state.photosFound.includes(i);
    const isSel = sel === i;

    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
    ctx.shadowBlur = 14;
    ctx.shadowOffsetY = 6;
    ctx.fillStyle = unlocked ? '#ECECE7' : '#C9C9C2';
    ctx.fillRect(cx, cy, cardW, cardH);
    ctx.restore();

    if (unlocked) {
      const img = assets.photos[i];
      if (img && img.complete && img.naturalWidth > 0) {
        ctx.drawImage(img, cx + 10, cy + 10, cardW - 20, cardH - 46);
      }
      ctx.fillStyle = '#1E2526';
      ctx.font = '700 21px "Caveat", cursive';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(PHOTOS[i].title, cx + cardW / 2, cy + cardH - 18, cardW - 14);
    } else {
      ctx.fillStyle = '#0D1012';
      ctx.fillRect(cx + 10, cy + 10, cardW - 20, cardH - 46);
      ctx.fillStyle = '#A8AAA4';
      ctx.font = '700 66px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText('?', cx + cardW / 2, cy + (cardH - 36) / 2 + 8);
    }

    if (isSel) {
      ctx.strokeStyle = '#3EC6D8';
      ctx.lineWidth = 3;
      ctx.strokeRect(cx - 4, cy - 4, cardW + 8, cardH + 8);
    }

    hits.push({
      id: `photo_${i}`,
      x: cx,
      y: cy,
      w: cardW,
      h: cardH,
      action: () => onSelectPhoto(i),
    });
  }

  // Right caption preview card for selected unlocked photo
  const chosen = PHOTOS[sel];
  const chosenUnlocked = state.photosFound.includes(sel);
  if (chosenUnlocked) {
    const px = 900;
    const py = 140;
    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
    ctx.shadowBlur = 14;
    ctx.shadowOffsetY = 6;
    ctx.fillStyle = '#ECECE7';
    ctx.fillRect(px, py, 300, 340);
    ctx.restore();
    const img = assets.photos[sel];
    if (img && img.complete && img.naturalWidth > 0) {
      ctx.drawImage(img, px + 18, py + 18, 264, 240);
    }
    ctx.fillStyle = '#1E2526';
    ctx.font = '700 26px "Caveat", cursive';
    ctx.textAlign = 'center';
    ctx.fillText(chosen.title, px + 150, py + 286);
    ctx.font = '400 18px "Caveat", cursive';
    ctx.fillText(chosen.caption, px + 150, py + 314, 264);
  }

  drawBackDryBrush(ctx, hits, 1085, STAGE_H - LETTERBOX_H - 54, onBack, state.timeSec);
  ctx.restore();
}

/** `LOGS` (Clara Vance Letters) cream paper sheet + 4x3+1 grid (`crop_10_letters_grid.png`). */
export function drawPauseLogs(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onSelectLog: (idx: number) => void,
  onBack: () => void,
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(10, 18, 22, 0.80)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  const sel = Math.max(0, Math.min(FIELD_LOGS.length - 1, state.galleryCursor));
  const selUnlocked = state.logsFound.includes(sel);
  const log = FIELD_LOGS[sel];

  // Left cream paper sheet (`crop_10`)
  const px = 64;
  const py = 86;
  const pw = 500;
  const ph = 532;
  ctx.save();
  ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
  ctx.shadowBlur = 14;
  ctx.shadowOffsetY = 6;
  ctx.fillStyle = '#EDEBE0';
  ctx.fillRect(px, py, pw, ph);
  ctx.restore();
  ctx.strokeStyle = '#9E9B90';
  ctx.lineWidth = 2;
  ctx.strokeRect(px + 18, py + 18, pw - 36, ph - 36);

  if (selUnlocked) {
    ctx.fillStyle = '#172326';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    ctx.font = '700 38px "Amatic SC", sans-serif';
    ctx.fillText(log.title, px + 40, py + 42);
    ctx.fillStyle = '#4E6A73';
    ctx.font = '700 28px "Caveat", cursive';
    ctx.fillText(`${log.year}  —  ${WORLD_LOCATIONS[log.location].name}`, px + 40, py + 92);

    ctx.fillStyle = '#1E2526';
    ctx.font = '400 24px "Caveat", cursive';
    drawWrappedCanvasText(ctx, log.excerpt, px + 40, py + 150, pw - 80, 32);
  } else {
    // Hand-sketched graphite `?` matching `crop_10`
    ctx.fillStyle = '#6A6558';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = '700 290px "Amatic SC", sans-serif';
    ctx.fillText('?', px + pw / 2, py + ph / 2 + 12);
    ctx.font = '700 30px "Amatic SC", sans-serif';
    ctx.fillText(WORLD_LOCATIONS[log.location].shortName, px + pw / 2, py + ph - 58);
  }

  // Right 4x3+1 grid (`13` Clara Vance Field Logs)
  const gx0 = 678;
  const gy0 = 78;
  const cellW = 128;
  const cellH = 104;
  const colGap = 166;
  const rowGap = 128;

  for (let i = 0; i < FIELD_LOGS.length; i++) {
    const col = i % 3;
    const row = Math.floor(i / 3);
    const cx = gx0 + col * colGap;
    const cy = gy0 + row * rowGap;
    const unlocked = state.logsFound.includes(i);
    const isSel = sel === i;

    ctx.fillStyle = unlocked ? '#ECEAE0' : '#96938B';
    ctx.fillRect(cx, cy, cellW, cellH);
    ctx.strokeStyle = isSel ? '#3EC6D8' : '#64625B';
    ctx.lineWidth = isSel ? 3 : 1.5;
    ctx.strokeRect(cx + 4, cy + 4, cellW - 8, cellH - 8);

    ctx.fillStyle = unlocked ? '#1E2A2D' : '#4E4B44';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = unlocked ? '700 24px "Amatic SC", sans-serif' : '700 66px "Amatic SC", sans-serif';
    ctx.fillText(unlocked ? FIELD_LOGS[i].year : '?', cx + cellW / 2, cy + cellH / 2 + 2);

    hits.push({
      id: `log_${i}`,
      x: cx,
      y: cy,
      w: cellW,
      h: cellH,
      action: () => onSelectLog(i),
    });
  }

  drawBackDryBrush(ctx, hits, 1130, STAGE_H - LETTERBOX_H - 54, onBack, state.timeSec);
  ctx.restore();
}

/** Right-column OPTIONS panel over dimmed live world (`crop_12_options_panel.png`). */
export function drawOptionsPanel(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  callbacks: {
    onAchievements: () => void;
    onToggleSubtitles: () => void;
    onCycleLang: () => void;
    onSetVol: (which: 'musicVol' | 'sfxVol' | 'voVol', pct: number) => void;
    onSupport: () => void;
    onBack: () => void;
  },
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(7, 13, 17, 0.62)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Subtle right column translucent backing
  const panelX = 690;
  const labelX = 875;
  const ctrlX = 945;
  const ctrlW = 240;

  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 52px "Amatic SC", sans-serif';
  ctx.fillText('OPTIONS', 795, 86);

  const rows = [
    { key: 'ach', label: 'ACHIEVEMENTS', y: 158 },
    { key: 'sub', label: 'SUBTITLES', y: 222 },
    { key: 'lang', label: 'LANGUAGE', y: 286 },
    { key: 'music', label: 'MUSIC VOLUME', y: 356 },
    { key: 'sfx', label: 'SFX VOLUME', y: 422 },
    { key: 'vo', label: 'VO VOLUME', y: 488 },
    { key: 'sup', label: 'SUPPORT', y: 552 },
  ];

  rows.forEach((r, idx) => {
    const selected = state.menuIdx === idx;
    if (selected && (idx === 0 || idx === 6)) {
      drawDryBrushSwath(ctx, labelX - 55, r.y, 175, 42, state.timeSec);
      ctx.fillStyle = '#4E5E24';
    } else {
      ctx.fillStyle = selected ? '#D4E059' : '#E8E8E2';
    }
    ctx.font = '700 34px "Amatic SC", sans-serif';
    ctx.textAlign = 'right';
    ctx.fillText(r.label, labelX, r.y);
  });

  // ACHIEVEMENTS click box
  hits.push({
    id: 'opt_ach',
    x: panelX,
    y: 136,
    w: 220,
    h: 44,
    action: callbacks.onAchievements,
  });

  // SUBTITLES checkbox (`crop_12`)
  const chkX = ctrlX + ctrlW - 36;
  const chkY = 204;
  ctx.strokeStyle = '#E8E8E2';
  ctx.lineWidth = 2;
  ctx.strokeRect(chkX, chkY, 32, 32);
  if (state.options.subtitles) {
    ctx.strokeStyle = '#FFFFFF';
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(chkX + 6, chkY + 16);
    ctx.lineTo(chkX + 14, chkY + 25);
    ctx.lineTo(chkX + 27, chkY + 7);
    ctx.stroke();
  }
  hits.push({
    id: 'opt_sub',
    x: panelX,
    y: 198,
    w: 520,
    h: 46,
    action: callbacks.onToggleSubtitles,
  });

  // LANGUAGE dropdown (`crop_12`)
  ctx.fillStyle = '#06090B';
  ctx.fillRect(ctrlX, 266, ctrlW, 38);
  ctx.strokeStyle = '#8C928E';
  ctx.lineWidth = 1.8;
  ctx.strokeRect(ctrlX, 266, ctrlW, 38);
  ctx.strokeRect(ctrlX + ctrlW - 38, 266, 38, 38);
  ctx.fillStyle = '#ECECE7';
  ctx.font = '700 28px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.fillText(state.options.language, ctrlX + (ctrlW - 38) / 2, 286);
  ctx.beginPath();
  ctx.moveTo(ctrlX + ctrlW - 26, 280);
  ctx.lineTo(ctrlX + ctrlW - 19, 291);
  ctx.lineTo(ctrlX + ctrlW - 12, 280);
  ctx.stroke();
  hits.push({
    id: 'opt_lang',
    x: ctrlX,
    y: 264,
    w: ctrlW,
    h: 42,
    action: callbacks.onCycleLang,
  });

  // Volume sliders (`MUSIC`, `SFX`, `VO` matching `crop_12`)
  const sliders: Array<{ key: 'musicVol' | 'sfxVol' | 'voVol'; y: number; val: number }> = [
    { key: 'musicVol', y: 356, val: state.options.musicVol },
    { key: 'sfxVol', y: 422, val: state.options.sfxVol },
    { key: 'voVol', y: 488, val: state.options.voVol },
  ];
  for (const s of sliders) {
    ctx.fillStyle = '#8C928E';
    ctx.font = '700 24px "Amatic SC", sans-serif';
    ctx.textAlign = 'right';
    ctx.fillText('0%', ctrlX - 10, s.y);
    ctx.textAlign = 'left';
    ctx.fillText('100%', ctrlX + ctrlW + 10, s.y);

    ctx.fillStyle = 'rgba(255,255,255,0.20)';
    ctx.fillRect(ctrlX, s.y - 10, ctrlW, 20);
    ctx.fillStyle = '#F2F3EE';
    const fillW = (s.val / 100) * ctrlW;
    ctx.fillRect(ctrlX, s.y - 10, fillW, 20);
    ctx.fillRect(ctrlX + fillW - 3, s.y - 15, 6, 30);

    // 11 clickable segments across 0..100%
    for (let step = 0; step <= 10; step++) {
      const segW = ctrlW / 11;
      hits.push({
        id: `slider_${s.key}_${step}`,
        x: ctrlX + step * segW,
        y: s.y - 18,
        w: segW,
        h: 36,
        action: () => callbacks.onSetVol(s.key, step * 10),
      });
    }
  }

  // SUPPORT click box (`idx === 6`, y=552)
  hits.push({
    id: 'opt_support',
    x: panelX,
    y: 528,
    w: 220,
    h: 46,
    action: callbacks.onSupport,
  });

  // BACK button with dry-brush hover swath
  drawBackDryBrush(ctx, hits, 800, 622, callbacks.onBack, state.timeSec, state.menuIdx === 7);

  ctx.fillStyle = 'rgba(170, 178, 170, 0.72)';
  ctx.font = '400 22px "Amatic SC", sans-serif';
  ctx.textAlign = 'right';
  ctx.fillText('v. 1.0.0', STAGE_W - 44, STAGE_H - LETTERBOX_H - 18);
  ctx.restore();
}

/** Support QR & Controls modal opened from `OPTIONS -> SUPPORT` (`slice_04/crop_05`). */
export function drawSupportModal(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onBack: () => void,
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(7, 13, 17, 0.84)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  const mw = 640;
  const mh = 430;
  const mx = (STAGE_W - mw) / 2;
  const my = (STAGE_H - mh) / 2 - 12;

  ctx.fillStyle = '#0F171C';
  ctx.strokeStyle = 'rgba(236, 236, 231, 0.72)';
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.roundRect(mx, my, mw, mh, 12);
  ctx.fill();
  ctx.stroke();

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 46px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('SUPPORT & CONTROLS', STAGE_W / 2, my + 44);

  // Deterministic crisp QR code card on left
  const qx = mx + 52;
  const qy = my + 92;
  const qs = 196;
  ctx.fillStyle = '#FFFFFF';
  ctx.fillRect(qx, qy, qs, qs);
  const cells = 21;
  const pad = 16;
  const cellPx = (qs - pad * 2) / cells;
  ctx.fillStyle = '#111619';
  const drawFinder = (r0: number, c0: number) => {
    ctx.fillRect(qx + pad + c0 * cellPx, qy + pad + r0 * cellPx, 7 * cellPx, 7 * cellPx);
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(qx + pad + (c0 + 1) * cellPx, qy + pad + (r0 + 1) * cellPx, 5 * cellPx, 5 * cellPx);
    ctx.fillStyle = '#111619';
    ctx.fillRect(qx + pad + (c0 + 2) * cellPx, qy + pad + (r0 + 2) * cellPx, 3 * cellPx, 3 * cellPx);
  };
  drawFinder(0, 0);
  drawFinder(0, cells - 7);
  drawFinder(cells - 7, 0);
  for (let r = 0; r < cells; r++) {
    for (let c = 0; c < cells; c++) {
      const inFinder =
        (r < 8 && c < 8) || (r < 8 && c >= cells - 8) || (r >= cells - 8 && c < 8);
      if (!inFinder && ((r * 13 + c * 7 + (r ^ c)) % 3 === 0 || (r + c * 5) % 7 === 0)) {
        ctx.fillRect(qx + pad + c * cellPx, qy + pad + r * cellPx, Math.ceil(cellPx), Math.ceil(cellPx));
      }
    }
  }

  // Right-side controls cheat sheet
  const tx = mx + 292;
  ctx.textAlign = 'left';
  ctx.fillStyle = '#3EC6D8';
  ctx.font = '600 17px "Inter", sans-serif';
  ctx.fillText('SCAN QR CODE FOR FIELD GUIDE', tx, qy + 16);

  const lines = [
    'MOVE: A / D, ARROWS, OR CLICK GROUND',
    'INTERACT / ADVANCE: E, ENTER, OR CLICK',
    'DIALOGUE CHOICES: 1 / 2 / 3 OR CLICK',
    'POCKET RADIO: R / TAB (A/D OR DRAG DIAL)',
    'PAUSE & ISLAND MAP: ESCAPE OR M',
    'BUILD: v. 1.0.0  //  STREAMS GAMES',
  ];
  ctx.fillStyle = '#DCE2E0';
  ctx.font = '400 15px "Inter", sans-serif';
  lines.forEach((ln, idx) => {
    ctx.fillText(ln, tx, qy + 56 + idx * 27);
  });

  drawBackDryBrush(ctx, hits, STAGE_W / 2, my + mh - 46, onBack, state.timeSec, true);
  ctx.restore();
}

export function drawAchievementsScreen(
  ctx: CanvasRenderingContext2D,
  assets: UiAssetStore,
  state: GameState,
  hits: UiHitRect[],
  onBack: () => void,
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(10, 12, 16, 0.90)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  const unlockedCount = Object.keys(state.achievementsUnlocked).length;
  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 48px "Amatic SC", sans-serif';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText(`ACHIEVEMENTS  (${unlockedCount}/${ACHIEVEMENTS.length})`, 66, 76);

  // Progress bar matching `slice_04/crop_06`
  ctx.fillStyle = '#242228';
  ctx.beginPath();
  ctx.roundRect(66, 108, 420, 12, 6);
  ctx.fill();
  ctx.fillStyle = '#E02E24';
  ctx.beginPath();
  ctx.roundRect(66, 108, Math.max(12, (unlockedCount / ACHIEVEMENTS.length) * 420), 12, 6);
  ctx.fill();

  const cols = 5;
  const cw = 216;
  const ch = 152;
  const gx = 66;
  const gy = 142;

  ACHIEVEMENTS.forEach((ach, i) => {
    const col = i % cols;
    const row = Math.floor(i / cols);
    const x = gx + col * (cw + 16);
    const y = gy + row * (ch + 16);
    const date = state.achievementsUnlocked[ach.id];
    const unlocked = Boolean(date);

    ctx.fillStyle = unlocked ? '#1A2024' : '#101216';
    ctx.strokeStyle = unlocked ? '#3EC6D8' : '#2C3036';
    ctx.lineWidth = unlocked ? 2 : 1;
    ctx.beginPath();
    ctx.roundRect(x, y, cw, ch, 10);
    ctx.fill();
    ctx.stroke();

    // Small Polaroid thumbnail top of card (`slice_04/crop_07`)
    const thumbIdx = ach.photoIndex ?? i % PHOTOS.length;
    const img = assets.photos[thumbIdx];
    ctx.save();
    if (!unlocked) {
      ctx.globalAlpha = 0.25;
    }
    ctx.fillStyle = '#ECECE7';
    ctx.fillRect(x + 12, y + 10, cw - 24, 68);
    if (img && img.complete && img.naturalWidth > 0) {
      ctx.drawImage(img, x + 16, y + 14, cw - 32, 54);
    }
    ctx.restore();

    ctx.fillStyle = unlocked ? '#FFFFFF' : '#6A7078';
    ctx.font = '600 13px "Inter", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(ach.title, x + cw / 2, y + 96, cw - 16);

    ctx.fillStyle = unlocked ? '#B6C2C4' : '#535860';
    ctx.font = '400 11px "Inter", sans-serif';
    ctx.fillText(ach.description, x + cw / 2, y + 116, cw - 16);

    ctx.fillStyle = unlocked ? '#60B05B' : '#4A4E54';
    ctx.fillText(unlocked ? date : 'Locked', x + cw / 2, y + 136);
  });

  drawBackDryBrush(ctx, hits, 1130, STAGE_H - LETTERBOX_H - 50, onBack, state.timeSec);
  ctx.restore();
}

export function drawQuitConfirmModal(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onConfirm: () => void,
  onCancel: () => void,
): void {
  ctx.save();
  ctx.fillStyle = 'rgba(7, 13, 17, 0.72)';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 46px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('ARE YOU SURE YOU WANT TO QUIT TO THE MAIN MENU?', STAGE_W / 2, 260);

  const confirmSel = state.menuIdx === 0;
  const cxLeft = 420;
  const cxRight = 860;
  const cy = 415;

  if (confirmSel) {
    drawDryBrushSwath(ctx, cxLeft, cy, 195, 62, state.timeSec);
    ctx.fillStyle = '#4E5E24';
  } else {
    ctx.fillStyle = '#ECECE7';
  }
  ctx.font = '700 48px "Amatic SC", sans-serif';
  ctx.fillText('CONFIRM', cxLeft, cy + 2);

  if (!confirmSel) {
    drawDryBrushSwath(ctx, cxRight, cy, 195, 62, state.timeSec);
    ctx.fillStyle = '#4E5E24';
  } else {
    ctx.fillStyle = '#ECECE7';
  }
  ctx.fillText('CANCEL', cxRight, cy + 2);

  hits.push({
    id: 'quit_confirm',
    x: cxLeft - 100,
    y: cy - 34,
    w: 200,
    h: 68,
    action: onConfirm,
  });
  hits.push({
    id: 'quit_cancel',
    x: cxRight - 100,
    y: cy - 34,
    w: 200,
    h: 68,
    action: onCancel,
  });
  ctx.restore();
}

/**
 * Interactive Dual-Reel Analog Magnetic Tape Scrubber (`mode: 'tape_reel'`).
 * Scrubs 1947 Clara Vance carrier tape toward target phase `0.62 ± 0.035` while matching two CRT waves.
 */
export function drawTapeSyncPuzzle(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onScrub: (phase: number) => void,
  onSolve: () => void,
  onClose: () => void,
): void {
  const target = 0.62;
  const dist = Math.abs(state.tapePhase - target);
  const aligned = dist <= 0.035;
  const waveColor = aligned ? '#38F2C8' : dist < 0.09 ? '#F5D87B' : '#FF5A36';

  ctx.save();
  ctx.fillStyle = 'rgba(6, 10, 14, 0.76)';
  ctx.fillRect(0, LETTERBOX_H, STAGE_W, STAGE_H - LETTERBOX_H * 2);

  // Brushed gunmetal steel tape deck bezel
  const bx = 220;
  const by = 92;
  const bw = STAGE_W - 440;
  const bh = 532;
  const grad = ctx.createLinearGradient(bx, by, bx, by + bh);
  grad.addColorStop(0, 'rgba(24, 34, 42, 0.96)');
  grad.addColorStop(1, 'rgba(12, 18, 24, 0.98)');
  ctx.fillStyle = grad;
  ctx.strokeStyle = aligned ? '#38F2C8' : '#3EC6D8';
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.roundRect(bx, by, bw, bh, 14);
  ctx.fill();
  ctx.stroke();

  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = '#3EC6D8';
  ctx.font = '700 36px "Amatic SC", sans-serif';
  ctx.fillText('CLARA VANCE 1947 // MAGNETIC TAPE HARMONIC SYNC', STAGE_W / 2, by + 34);

  // Dual counter-rotating 10" aluminum tape reels
  const reelY = by + 178;
  const leftX = STAGE_W / 2 - 210;
  const rightX = STAGE_W / 2 + 210;
  const reelR = 88;
  const baseAngle = state.tapePhase * Math.PI * 10;

  // Threaded magnetic ribbon path across guides
  ctx.strokeStyle = 'rgba(38, 28, 24, 0.95)';
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(leftX - reelR + 12, reelY + 12);
  ctx.lineTo(leftX - 36, reelY + 104);
  ctx.lineTo(rightX + 36, reelY + 104);
  ctx.lineTo(rightX + reelR - 12, reelY + 12);
  ctx.stroke();

  [leftX, rightX].forEach((rx, idx) => {
    const rAngle = idx === 0 ? baseAngle : -baseAngle * 0.92;
    const spoolFill = idx === 0 ? 0.42 + (1 - state.tapePhase) * 0.36 : 0.42 + state.tapePhase * 0.36;
    ctx.save();
    ctx.translate(rx, reelY);
    ctx.fillStyle = '#181E24';
    ctx.beginPath();
    ctx.arc(0, 0, reelR * spoolFill, 0, Math.PI * 2);
    ctx.fill();

    ctx.rotate(rAngle);
    ctx.strokeStyle = '#C8D2D4';
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    ctx.arc(0, 0, reelR, 0, Math.PI * 2);
    ctx.stroke();
    ctx.fillStyle = 'rgba(180, 194, 198, 0.16)';
    ctx.fill();

    for (let s = 0; s < 3; s++) {
      const a = (s * Math.PI * 2) / 3;
      ctx.beginPath();
      ctx.moveTo(Math.cos(a) * 18, Math.sin(a) * 18);
      ctx.lineTo(Math.cos(a) * (reelR - 6), Math.sin(a) * (reelR - 6));
      ctx.strokeStyle = '#D8E0E0';
      ctx.lineWidth = 7;
      ctx.stroke();
    }
    ctx.fillStyle = '#2A333A';
    ctx.beginPath();
    ctx.arc(0, 0, 18, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#3EC6D8';
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.restore();
  });

  // Central CRT oscillograph window (`target 0.62` vs player scrubbed phase)
  const crtX = STAGE_W / 2 - 140;
  const crtY = by + 296;
  const crtW = 280;
  const crtH = 88;
  ctx.fillStyle = '#061113';
  ctx.strokeStyle = waveColor;
  ctx.lineWidth = 1.8;
  ctx.beginPath();
  ctx.roundRect(crtX, crtY, crtW, crtH, 8);
  ctx.fill();
  ctx.stroke();

  // Reference carrier wave (amber dashed)
  ctx.save();
  ctx.beginPath();
  ctx.rect(crtX + 4, crtY + 4, crtW - 8, crtH - 8);
  ctx.clip();
  ctx.strokeStyle = 'rgba(245, 216, 123, 0.62)';
  ctx.setLineDash([5, 4]);
  ctx.lineWidth = 1.8;
  ctx.beginPath();
  for (let i = 0; i <= 56; i++) {
    const px = crtX + 8 + (i / 56) * (crtW - 16);
    const py = crtY + crtH / 2 + Math.sin(i * 0.28 + target * Math.PI * 6 + state.timeSec * 3.5) * 24;
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  // Player phase wave
  ctx.strokeStyle = waveColor;
  ctx.shadowColor = waveColor;
  ctx.shadowBlur = aligned ? 12 : 5;
  ctx.lineWidth = 2.6;
  ctx.beginPath();
  for (let i = 0; i <= 56; i++) {
    const px = crtX + 8 + (i / 56) * (crtW - 16);
    const py =
      crtY + crtH / 2 + Math.sin(i * 0.28 + state.tapePhase * Math.PI * 6 + state.timeSec * 3.5) * 24;
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.stroke();
  ctx.restore();

  // Horizontal phase scrubber rail (0.00 -> 1.00)
  const railX = STAGE_W / 2 - 240;
  const railY = by + 422;
  const railW = 480;
  ctx.fillStyle = '#0D171C';
  ctx.beginPath();
  ctx.roundRect(railX, railY - 6, railW, 12, 6);
  ctx.fill();

  // Target alignment sweet-spot tick (`0.62`)
  const sweetX = railX + target * railW;
  ctx.fillStyle = 'rgba(56, 242, 200, 0.36)';
  ctx.fillRect(sweetX - 16, railY - 10, 32, 20);

  // Scrubber knob
  const knobX = railX + Math.max(0, Math.min(1, state.tapePhase)) * railW;
  ctx.fillStyle = waveColor;
  ctx.beginPath();
  ctx.arc(knobX, railY, 12, 0, Math.PI * 2);
  ctx.fill();

  const segs = 24;
  for (let i = 0; i < segs; i++) {
    const sw = railW / segs;
    const p = (i + 0.5) / segs;
    hits.push({
      id: `tape_rail_${i}`,
      x: railX + i * sw,
      y: railY - 22,
      w: sw,
      h: 44,
      action: () => onScrub(p),
    });
  }

  ctx.fillStyle = '#DCE2E0';
  ctx.font = '600 18px "Inter", sans-serif';
  ctx.fillText(
    aligned
      ? `HARMONIC LOCKED (${state.tapePhase.toFixed(2)}) — HOLD OR PRESS ENTER`
      : `SCRUB [A / D] OR DRAG RAIL — PHASE ${state.tapePhase.toFixed(2)} (TARGET 0.62)`,
    STAGE_W / 2,
    by + 458,
  );

  // Bottom buttons: LOCK (when aligned) and BACK
  if (aligned) {
    drawDryBrushSwath(ctx, STAGE_W / 2, by + 498, 220, 44, state.timeSec);
    ctx.fillStyle = '#1E2A1A';
    ctx.font = '700 32px "Amatic SC", sans-serif';
    ctx.fillText('SYNC HARMONIC', STAGE_W / 2, by + 500);
    hits.push({
      id: 'tape_solve',
      x: STAGE_W / 2 - 110,
      y: by + 474,
      w: 220,
      h: 48,
      action: onSolve,
    });
  }

  drawBackDryBrush(ctx, hits, bx + bw - 92, by + 498, onClose, state.timeSec, false);

  ctx.fillStyle = '#000';
  ctx.fillRect(0, 0, STAGE_W, LETTERBOX_H);
  ctx.fillRect(0, STAGE_H - LETTERBOX_H, STAGE_W, LETTERBOX_H);
  ctx.restore();
}

export function drawEpilogueScreen(
  ctx: CanvasRenderingContext2D,
  assets: UiAssetStore,
  state: GameState,
  hits: UiHitRect[],
  callbacks: {
    onSelectCard: (idx: number) => void;
    onPickReflection: (idx: 0 | 1 | 2) => void;
    onContinue: () => void;
  },
): void {
  const sum = endingSummary(state.flags, state.affinity, state.loopCount);
  const cards = buildEpilogueCards(state.flags, state.affinity, state.loopCount);
  const selectedIdx = Math.max(0, Math.min(cards.length - 1, state.epilogueCardIdx));
  const activeCard = cards[selectedIdx];

  ctx.save();
  // Warm sunlit morning wooden oak desk surface
  const deskGrad = ctx.createLinearGradient(0, LETTERBOX_H, STAGE_W, STAGE_H - LETTERBOX_H);
  deskGrad.addColorStop(0, '#8A5D36');
  deskGrad.addColorStop(0.5, '#684124');
  deskGrad.addColorStop(1, '#3D2413');
  ctx.fillStyle = deskGrad;
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Subtle horizontal oak planks & wood grain lines
  ctx.strokeStyle = 'rgba(28, 14, 6, 0.28)';
  ctx.lineWidth = 2;
  for (let py = LETTERBOX_H + 84; py < STAGE_H - LETTERBOX_H; py += 116) {
    ctx.beginPath();
    ctx.moveTo(0, py);
    ctx.lineTo(STAGE_W, py);
    ctx.stroke();
  }

  // Morning sunlight trapezoid casting warm gold beam across the Polaroid spread
  const sunBeam = ctx.createRadialGradient(280, 140, 40, 480, 320, 760);
  sunBeam.addColorStop(0, 'rgba(255, 224, 152, 0.36)');
  sunBeam.addColorStop(0.55, 'rgba(248, 184, 96, 0.16)');
  sunBeam.addColorStop(1, 'rgba(20, 12, 6, 0.42)');
  ctx.fillStyle = sunBeam;
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Spread 6 painted Polaroids organically across the left wooden desk (2 rows x 3 cols)
  const slots = [
    { cx: 170, cy: 205 },
    { cx: 356, cy: 198 },
    { cx: 542, cy: 212 },
    { cx: 184, cy: 468 },
    { cx: 372, cy: 478 },
    { cx: 556, cy: 462 },
  ];
  const cw = 166;
  const ch = 202;

  // Draw non-selected Polaroids first, selected Polaroid on top so it pops cleanly
  const order = cards.map((_, i) => i).sort((a, b) => (a === selectedIdx ? 1 : b === selectedIdx ? -1 : a - b));
  for (const idx of order) {
    const card = cards[idx];
    const slot = slots[idx];
    const isSel = idx === selectedIdx;
    const matchPhoto = card.photo.match(/photo_0?(\d+)/);
    const photoIdx = matchPhoto ? Number(matchPhoto[1]) - 1 : 6;
    const img = assets.photos[photoIdx];

    ctx.save();
    ctx.translate(slot.cx, slot.cy);
    ctx.rotate((card.angleDeg * Math.PI) / 180);
    if (isSel) ctx.scale(1.09, 1.09);

    ctx.shadowColor = isSel ? 'rgba(255, 220, 130, 0.42)' : 'rgba(18, 8, 2, 0.56)';
    ctx.shadowBlur = isSel ? 22 : 12;
    ctx.shadowOffsetY = 7;
    ctx.fillStyle = '#F2EFE6';
    ctx.fillRect(-cw / 2, -ch / 2, cw, ch);
    ctx.restore();

    ctx.save();
    ctx.translate(slot.cx, slot.cy);
    ctx.rotate((card.angleDeg * Math.PI) / 180);
    if (isSel) ctx.scale(1.09, 1.09);
    if (isSel) {
      ctx.strokeStyle = '#FFD78E';
      ctx.lineWidth = 3;
      ctx.strokeRect(-cw / 2, -ch / 2, cw, ch);
    }
    if (img && img.complete && img.naturalWidth > 0) {
      ctx.drawImage(img, -cw / 2 + 12, -ch / 2 + 12, cw - 24, cw - 24);
    }
    ctx.fillStyle = '#1D2528';
    ctx.font = '700 22px "Caveat", cursive';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(card.name, 0, ch / 2 - 22);
    ctx.restore();

    hits.push({
      id: `epilogue_card_${idx}`,
      x: slot.cx - cw / 2,
      y: slot.cy - ch / 2,
      w: cw,
      h: ch,
      action: () => callbacks.onSelectCard(idx),
    });
  }

  // Right morning desk dossier & selected Polaroid fate card
  ctx.fillStyle = 'rgba(20, 14, 10, 0.62)';
  ctx.beginPath();
  ctx.roundRect(666, 62, 566, 260, 12);
  ctx.fill();

  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.fillStyle = '#FFD78E';
  ctx.font = '700 34px "Amatic SC", sans-serif';
  ctx.fillText(`EPILOGUE // ${sum.title.toUpperCase()}`, 690, 78);

  ctx.fillStyle = SPEAKER_COLORS[activeCard.speaker] || '#FFFFFF';
  ctx.font = '600 22px "Inter", sans-serif';
  ctx.fillText(`${activeCard.name} — ${activeCard.title}`, 690, 126);

  ctx.fillStyle = '#F6F2EA';
  ctx.font = '400 20px "Inter", sans-serif';
  drawWrappedCanvasText(ctx, activeCard.summary, 690, 162, 518, 28);

  ctx.fillStyle = '#C9D8B6';
  ctx.font = '400 16px "Inter", sans-serif';
  drawWrappedCanvasText(ctx, sum.bonds, 690, 246, 518, 22);

  // Interactive 3-choice Maren final reflection over the right Polaroid spread (well above 840, 588)
  const reflections: Array<{ label: string; line: string; col: string }> = [
    {
      label: 'IT TOOK TOO MUCH.',
      line: 'Salt never really washes out of old wool coats. Some doors on that rock should stay bolted.',
      col: '#4E6235',
    },
    {
      label: 'WE STILL HAVE QUESTIONS.',
      line: 'Forty-one sailors, three carrier bands, and a brother either home or missed. Keep watching.',
      col: '#3D3E52',
    },
    {
      label: 'WE SURVIVED TOGETHER.',
      line: 'Whatever waited under the ferry beacon, none of us walked back onto shore alone.',
      col: '#5F4934',
    },
  ];
  const refChoice = state.epilogueReflectionChoice;
  if (refChoice >= 0 && reflections[refChoice]) {
    ctx.fillStyle = 'rgba(8, 10, 14, 0.72)';
    ctx.beginPath();
    ctx.roundRect(666, 344, 566, 174, 12);
    ctx.fill();
    ctx.fillStyle = '#3EC6D8';
    ctx.font = '600 19px "Inter", sans-serif';
    ctx.fillText('MAREN REFLECTION:', 690, 362);
    ctx.fillStyle = '#F4F1E8';
    ctx.font = '400 20px "Inter", sans-serif';
    drawWrappedCanvasText(ctx, reflections[refChoice].line, 690, 398, 518, 28);
  } else {
    reflections.forEach((opt, i) => {
      const idx = i as 0 | 1 | 2;
      const bx = 678;
      const by = 344 + idx * 62;
      const bw = 542;
      const bh = 52;
      ctx.fillStyle = opt.col;
      ctx.strokeStyle = 'rgba(246, 242, 234, 0.78)';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, bh, 22);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = '#FFFFFF';
      ctx.font = '700 32px "Amatic SC", sans-serif';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(opt.label, bx + bw / 2, by + bh / 2 + 1);

      hits.push({
        id: `epilogue_reflect_${idx}`,
        x: bx,
        y: by,
        w: bw,
        h: bh,
        action: () => callbacks.onPickReflection(idx),
      });
    });
  }

  // Exact CONTINUE button at (840, 588) preserved for campaign continuation & QA
  drawDryBrushSwath(ctx, 840, 588, 280, 56, state.timeSec);
  ctx.fillStyle = '#242E1C';
  ctx.font = '700 40px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('CONTINUE', 840, 590);

  hits.push({
    id: 'epilogue_continue',
    x: 700,
    y: 556,
    w: 280,
    h: 64,
    action: callbacks.onContinue,
  });

  ctx.fillStyle = '#000';
  ctx.fillRect(0, 0, STAGE_W, LETTERBOX_H);
  ctx.fillRect(0, STAGE_H - LETTERBOX_H, STAGE_W, LETTERBOX_H);
  ctx.restore();
}

export function drawLoopTwistScreen(
  ctx: CanvasRenderingContext2D,
  state: GameState,
  hits: UiHitRect[],
  onNextLoop: () => void,
): void {
  ctx.save();
  ctx.fillStyle = '#040608';
  ctx.fillRect(0, 0, STAGE_W, STAGE_H);

  // Subtle crimson carrier wave across center
  ctx.strokeStyle = '#E02E24';
  ctx.lineWidth = 2.4;
  ctx.beginPath();
  for (let x = 180; x <= STAGE_W - 180; x += 6) {
    const y = 265 + Math.sin(x * 0.04 + state.timeSec * 9) * 18 * Math.cos(x * 0.013);
    if (x === 180) {
      ctx.moveTo(x, y);
    } else {
      ctx.lineTo(x, y);
    }
  }
  ctx.stroke();

  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = '#9BA6A4';
  ctx.font = '700 32px "Amatic SC", sans-serif';
  ctx.fillText('FERRY DECK // 05:12 AM', STAGE_W / 2, 168);

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '600 30px "Inter", sans-serif';
  ctx.fillText('THE RADIO CRACKLES BACK ON...', STAGE_W / 2, 344);

  ctx.fillStyle = '#3EC6D8';
  ctx.font = '400 22px "Inter", sans-serif';
  ctx.fillText('TUNE 104.7 MHZ ON YOUR NEXT PASS TO BREAK THE LOOP (NG+)', STAGE_W / 2, 398);

  drawDryBrushSwath(ctx, STAGE_W / 2, 520, 310, 58, state.timeSec);
  ctx.fillStyle = '#1F241C';
  ctx.font = '700 42px "Amatic SC", sans-serif';
  ctx.fillText('BEGIN NEXT LOOP', STAGE_W / 2, 522);

  hits.push({
    id: 'loop_next',
    x: STAGE_W / 2 - 155,
    y: 490,
    w: 310,
    h: 64,
    action: onNextLoop,
  });
  ctx.restore();
}

/** Bottom-left `SAVING...` rotating crescent arc (`crop_13_saving_badge.png`). */
export function drawSavingBadge(ctx: CanvasRenderingContext2D, timeSec: number): void {
  ctx.save();
  ctx.fillStyle = 'rgba(4, 5, 6, 0.80)';
  ctx.fillRect(0, STAGE_H - LETTERBOX_H - 52, 168, 52);

  const cx = 32;
  const cy = STAGE_H - LETTERBOX_H - 26;
  const r = 14;
  const headAngle = timeSec * 4.8;

  for (let i = 0; i < 16; i++) {
    const a0 = headAngle - i * 0.25;
    const a1 = a0 - 0.26;
    const alpha = Math.max(0.05, 1 - i / 16);
    ctx.strokeStyle = `rgba(232, 232, 228, ${alpha.toFixed(3)})`;
    ctx.lineWidth = Math.max(1.5, 4.0 * (1 - i / 18));
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.arc(cx, cy, r, a1, a0);
    ctx.stroke();
  }

  ctx.fillStyle = '#E8E8E4';
  ctx.font = '700 28px "Amatic SC", sans-serif';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText('SAVING...', 58, cy + 2);
  ctx.restore();
}

function drawBackDryBrush(
  ctx: CanvasRenderingContext2D,
  hits: UiHitRect[],
  cx: number,
  cy: number,
  onBack: () => void,
  timeSec: number,
  highlighted = true,
): void {
  if (highlighted) {
    drawDryBrushSwath(ctx, cx, cy, 170, 52, timeSec);
    ctx.fillStyle = '#4E5E24';
  } else {
    ctx.fillStyle = '#ECECE7';
  }
  ctx.font = '700 44px "Amatic SC", sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('BACK', cx, cy + 2);

  hits.push({
    id: 'ui_back',
    x: cx - 90,
    y: cy - 30,
    w: 180,
    h: 60,
    action: onBack,
  });
}

function drawWrappedCanvasText(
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
  for (const w of words) {
    const test = line ? `${line} ${w}` : w;
    if (ctx.measureText(test).width > maxWidth && line) {
      ctx.fillText(line, x, cy);
      line = w;
      cy += lineHeight;
    } else {
      line = test;
    }
  }
  if (line) {
    ctx.fillText(line, x, cy);
  }
}
