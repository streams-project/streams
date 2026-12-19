import { FLAGS, SPEAKER_COLORS, type GameState, type SpeakerId, type WorldLocation } from './types.js';
import { sampleWalkY } from './data/world.js';

interface CharacterAppearance {
  coatMain: string;
  coatShade: string;
  collar: string;
  pants: string;
  boots: string;
  hairMain: string;
  hairHighlight: string;
  skin: string;
  ponytail?: boolean;
  beanieColor?: string;
  backpack?: boolean;
  heightScale: number;
}

const APPEARANCES: Record<SpeakerId, CharacterAppearance> = {
  Maren: {
    coatMain: '#B83931',
    coatShade: '#7F231E',
    collar: '#DF7460',
    pants: '#2E4648',
    boots: '#C99B3B',
    hairMain: '#38B8C9',
    hairHighlight: '#74E9F5',
    skin: '#DBC0AC',
    ponytail: true,
    backpack: true,
    heightScale: 0.96,
  },
  Toby: {
    coatMain: '#4F7750',
    coatShade: '#355236',
    collar: '#79A576',
    pants: '#232934',
    boots: '#C4C8C4',
    hairMain: '#3C291E',
    hairHighlight: '#5A3F2E',
    skin: '#D5B8A2',
    heightScale: 1.0,
  },
  Theo: {
    coatMain: '#B87B36',
    coatShade: '#825421',
    collar: '#DFAC54',
    pants: '#2C2725',
    boots: '#4C3626',
    hairMain: '#3B281B',
    hairHighlight: '#5A3E2A',
    skin: '#D5B49C',
    beanieColor: '#E2B448',
    heightScale: 0.98,
  },
  Nadia: {
    coatMain: '#8A2B36',
    coatShade: '#5A1922',
    collar: '#D84E58',
    pants: '#1E232D',
    boots: '#1B1C22',
    hairMain: '#24171A',
    hairHighlight: '#472E33',
    skin: '#DFC5B2',
    heightScale: 0.99,
  },
  Iris: {
    coatMain: '#6E3A64',
    coatShade: '#4B2444',
    collar: '#B784E8',
    pants: '#232630',
    boots: '#241E22',
    hairMain: '#271F24',
    hairHighlight: '#4C3B47',
    skin: '#D2B29C',
    heightScale: 0.97,
  },
  Callum: {
    coatMain: '#A6957E',
    coatShade: '#766855',
    collar: '#D5C7B2',
    pants: '#2A333D',
    boots: '#3B2F27',
    hairMain: '#3A2E25',
    hairHighlight: '#5E4B3C',
    skin: '#D8BEA8',
    heightScale: 1.02,
  },
  Clara: {
    coatMain: '#8F8A68',
    coatShade: '#5F5C44',
    collar: '#D4D258',
    pants: '#2D2E28',
    boots: '#3A322A',
    hairMain: '#8B897F',
    hairHighlight: '#B9B7AC',
    skin: '#D3BBA7',
    heightScale: 0.97,
  },
  Meridian: {
    coatMain: '#6B6380',
    coatShade: '#433D54',
    collar: '#C59BFF',
    pants: '#2A2838',
    boots: '#1F1E2A',
    hairMain: '#2C283B',
    hairHighlight: '#9A88CC',
    skin: '#C4C2D2',
    heightScale: 1.0,
  },
  Radio: {
    coatMain: '#5C646B',
    coatShade: '#3A4046',
    collar: '#C5C6C4',
    pants: '#22262B',
    boots: '#181B1E',
    hairMain: '#2A2E33',
    hairHighlight: '#555C63',
    skin: '#C9B5A3',
    heightScale: 1.0,
  },
};

function drawMiniSpeechBubble(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  color: string,
  timeSec: number,
): void {
  const bob = Math.sin(timeSec * 5.2) * 2.2;
  ctx.save();
  ctx.translate(x, y + bob);
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(-11, -9);
  ctx.quadraticCurveTo(0, -11, 11, -9);
  ctx.quadraticCurveTo(13, 0, 10, 6);
  ctx.lineTo(3, 6);
  ctx.lineTo(-1, 12);
  ctx.lineTo(-3, 6);
  ctx.quadraticCurveTo(-12, 6, -12, -2);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

export function drawPainterlyCharacter(
  ctx: CanvasRenderingContext2D,
  speaker: SpeakerId,
  worldX: number,
  worldY: number,
  facing: -1 | 1,
  walkPhase: number,
  timeSec: number,
  isSpeaking: boolean,
  rimColor: string | null,
  jumpArcY = 0,
  poseMode: 'normal' | 'sit' | 'climb' = 'normal',
): void {
  const app = APPEARANCES[speaker];
  const isWalking = walkPhase > 0;
  const hScale = app.heightScale;

  const sitOffsetY = poseMode === 'sit' ? 20 : 0;
  // Ground contact elliptical shadow (even when jumping, stays grounded on spline!)
  ctx.save();
  const shadowAlpha = Math.max(0.18, 0.56 - jumpArcY * 0.004);
  const shadowRadius = Math.max(10, 18 - jumpArcY * 0.08);
  ctx.fillStyle = `rgba(5, 9, 13, ${shadowAlpha.toFixed(3)})`;
  ctx.beginPath();
  ctx.ellipse(worldX, worldY + 2, shadowRadius, 5, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();

  const stride = poseMode === 'climb' ? Math.sin(timeSec * 11) * 0.8 : isWalking ? Math.sin(walkPhase * 0.28) : 0;
  const strideOpp = poseMode === 'climb' ? -stride : isWalking ? Math.sin(walkPhase * 0.28 + Math.PI) : 0;
  const kneeLiftF = poseMode === 'climb' ? Math.max(0, Math.cos(timeSec * 11)) * 12 : isWalking ? Math.max(0, Math.cos(walkPhase * 0.28)) * 5 : 0;
  const kneeLiftB = poseMode === 'climb' ? Math.max(0, -Math.cos(timeSec * 11)) * 12 : isWalking ? Math.max(0, Math.cos(walkPhase * 0.28 + Math.PI)) * 5 : 0;
  const idleBob = isWalking ? Math.abs(Math.sin(walkPhase * 0.28)) * 2.5 : Math.sin(timeSec * 2.1 + worldX * 0.05) * 1.1;

  const footY = worldY - jumpArcY;
  const hipY = footY - 40 * hScale - idleBob + sitOffsetY;
  const shoulderY = hipY - 31 * hScale;
  const headY = shoulderY - 12 * hScale;

  ctx.save();
  ctx.translate(worldX, 0);
  ctx.scale(facing, 1);

  // 1. Back leg (slightly darker trousers)
  if (poseMode === 'sit') {
    drawLeg(ctx, 10, hipY, footY - 6, 15, app.pants, app.boots, true);
  } else {
    drawLeg(ctx, -2 + strideOpp * 9, hipY, footY - kneeLiftB * 0.8, strideOpp * 13, app.pants, app.boots, true);
  }

  // 2. Optional backpack (worn behind back shoulder)
  if (app.backpack) {
    ctx.fillStyle = '#38464F';
    ctx.beginPath();
    ctx.roundRect(-14, shoulderY + 3, 9, 25, 4);
    ctx.fill();
    ctx.fillStyle = '#566974';
    ctx.beginPath();
    ctx.roundRect(-14, shoulderY + 3, 9, 7, 3);
    ctx.fill();
  }

  // 3. Front leg
  if (poseMode === 'sit') {
    drawLeg(ctx, 12, hipY, footY - 4, 17, app.pants, app.boots, false);
  } else {
    drawLeg(ctx, 2 + stride * 9, hipY, footY - kneeLiftF * 0.8, stride * 13, app.pants, app.boots, false);
  }

  // 4. Coat / hoodie torso (organic painterly silhouette with collar & shaded back)
  ctx.fillStyle = app.coatShade;
  ctx.beginPath();
  ctx.moveTo(-9, shoulderY);
  ctx.quadraticCurveTo(0, shoulderY - 2, 8, shoulderY + 1);
  ctx.quadraticCurveTo(11, shoulderY + 16, 10, hipY + 4);
  ctx.quadraticCurveTo(0, hipY + 7, -10, hipY + 4);
  ctx.quadraticCurveTo(-11, shoulderY + 16, -9, shoulderY);
  ctx.closePath();
  ctx.fill();

  // Lit front side of coat
  ctx.fillStyle = app.coatMain;
  ctx.beginPath();
  ctx.moveTo(-2, shoulderY);
  ctx.quadraticCurveTo(5, shoulderY, 8, shoulderY + 2);
  ctx.quadraticCurveTo(10, shoulderY + 16, 9, hipY + 3);
  ctx.lineTo(-3, hipY + 4);
  ctx.closePath();
  ctx.fill();

  // Subtle jacket rim highlight toward scene lamp/rift
  if (rimColor) {
    ctx.strokeStyle = rimColor;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(7, shoulderY + 2);
    ctx.quadraticCurveTo(10, shoulderY + 16, 9, hipY + 2);
    ctx.stroke();
  }

  // Collar / scarf fold
  ctx.fillStyle = app.collar;
  ctx.beginPath();
  ctx.ellipse(1, shoulderY + 2, 7.5, 3.2, 0, 0, Math.PI * 2);
  ctx.fill();

  // 5. Head & neck
  ctx.fillStyle = '#B89B87';
  ctx.fillRect(-2.5, shoulderY - 6, 5, 8);

  // Head oval
  ctx.fillStyle = app.skin;
  ctx.beginPath();
  ctx.ellipse(1, headY, 7.5, 8.8, 0, 0, Math.PI * 2);
  ctx.fill();

  // Jaw/cheek shadow + eye + brow
  ctx.fillStyle = 'rgba(22, 34, 42, 0.22)';
  ctx.beginPath();
  ctx.ellipse(-2.5, headY + 1.5, 4.5, 7, 0, Math.PI * 0.4, Math.PI * 1.6);
  ctx.fill();

  ctx.fillStyle = '#181E24';
  ctx.beginPath();
  ctx.arc(5.4, headY - 0.6, 1.25, 0, Math.PI * 2);
  ctx.fill();

  // 6. Hair / ponytail / knit beanie silhouette
  ctx.fillStyle = app.hairMain;
  ctx.beginPath();
  ctx.arc(0, headY - 2, 8.5, Math.PI * 0.85, Math.PI * 2.08);
  ctx.quadraticCurveTo(6, headY - 7, 2, headY - 3);
  ctx.quadraticCurveTo(-5, headY + 1, -7.5, headY + 4);
  ctx.closePath();
  ctx.fill();

  ctx.fillStyle = app.hairHighlight;
  ctx.beginPath();
  ctx.ellipse(1, headY - 7.5, 5.5, 2.2, -0.15, 0, Math.PI * 2);
  ctx.fill();

  if (app.ponytail) {
    const sway = Math.sin(timeSec * 3.1 + walkPhase * 0.2) * 1.6;
    ctx.fillStyle = app.hairMain;
    ctx.beginPath();
    ctx.moveTo(-6, headY - 4);
    ctx.quadraticCurveTo(-13, headY - 1 + sway, -12, headY + 7 + sway);
    ctx.quadraticCurveTo(-7, headY + 5, -5, headY + 1);
    ctx.closePath();
    ctx.fill();
  }

  if (app.beanieColor) {
    ctx.fillStyle = app.beanieColor;
    ctx.beginPath();
    ctx.arc(0, headY - 3.5, 8.4, Math.PI, Math.PI * 2);
    ctx.closePath();
    ctx.fill();
    ctx.fillStyle = app.collar;
    ctx.fillRect(-8.2, headY - 5, 16.4, 3);
  }

  // 7. Foreground articulated arm & hand (gestures gently when speaking!)
  const armSwing = isWalking
    ? -stride * 11
    : isSpeaking
      ? Math.sin(timeSec * 4.4) * 5 + 8
      : Math.sin(timeSec * 1.8) * 1.5;
  const elbowX = -1 + armSwing * 0.45;
  const elbowY = shoulderY + 14;
  const handX = isSpeaking ? 11 + Math.sin(timeSec * 5.1) * 2.5 : armSwing;
  const handY = isSpeaking ? shoulderY + 12 + Math.cos(timeSec * 4.6) * 2 : shoulderY + 27;

  ctx.strokeStyle = app.coatMain;
  ctx.lineWidth = 4.6;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.beginPath();
  ctx.moveTo(-1, shoulderY + 4);
  ctx.lineTo(elbowX, elbowY);
  ctx.lineTo(handX, handY);
  ctx.stroke();

  // Hand
  ctx.fillStyle = app.skin;
  ctx.beginPath();
  ctx.arc(handX, handY, 2.3, 0, Math.PI * 2);
  ctx.fill();

  ctx.restore();

  // Active speaker floating matte speech icon (`crop_02` / `crop_04`)
  if (isSpeaking) {
    drawMiniSpeechBubble(ctx, worldX + facing * 4, headY - 26, SPEAKER_COLORS[speaker], timeSec);
  }
}

function drawLeg(
  ctx: CanvasRenderingContext2D,
  hipX: number,
  hipY: number,
  footY: number,
  strideX: number,
  pantsColor: string,
  bootColor: string,
  isBack: boolean,
): void {
  const kneeX = hipX * 0.5 + strideX * 0.55;
  const kneeY = (hipY + footY) * 0.5 - 1;
  const ankleX = strideX;

  ctx.save();
  if (isBack) {
    ctx.globalAlpha = 0.85;
  }
  ctx.strokeStyle = pantsColor;
  ctx.lineWidth = 5.4;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.beginPath();
  ctx.moveTo(0, hipY);
  ctx.lineTo(kneeX, kneeY);
  ctx.lineTo(ankleX, footY - 3);
  ctx.stroke();

  // Boot / sneaker silhouette
  ctx.fillStyle = bootColor;
  ctx.beginPath();
  ctx.roundRect(ankleX - 3, footY - 4.5, 9.5, 5, 2);
  ctx.fill();
  ctx.restore();
}

export function drawAllCharacters(
  ctx: CanvasRenderingContext2D,
  loc: WorldLocation,
  state: GameState,
): void {
  const primaryLight = loc.lights[0];
  const rim = primaryLight ? `${primaryLight.color}44` : null;

  // NPCs present in the current scene (Theo on Signal Tower, Nadia in Bunker, Callum in Flashback)
  if (loc.npcSpawns) {
    for (const npc of loc.npcSpawns) {
      if (npc.hideIfFlag && state.flags[npc.hideIfFlag]) {
        continue;
      }
      if (npc.id === 'Callum' && state.act !== 'flashback') {
        continue;
      }
      const ny = sampleWalkY(loc, npc.x);
      drawPainterlyCharacter(
        ctx,
        npc.id,
        npc.x,
        ny,
        npc.facing,
        0,
        state.timeSec + 1.3,
        state.speakingSpeaker === npc.id,
        rim,
      );
    }
  }

  // Companion Toby follows behind Maren
  const tobyY = sampleWalkY(loc, state.tobyX);
  const tobyFacing: -1 | 1 = state.playerX >= state.tobyX ? 1 : -1;
  const tobyWalking = Math.abs(state.playerX - state.tobyX) > 76 ? state.walkPhase + 5 : 0;
  drawPainterlyCharacter(
    ctx,
    'Toby',
    state.tobyX,
    tobyY,
    tobyFacing,
    tobyWalking,
    state.timeSec + 0.7,
    state.speakingSpeaker === 'Toby',
    rim,
  );

  // Player Maren
  const jumpArc =
    state.jumpTimer > 0 ? Math.sin((1 - state.jumpTimer / 0.55) * Math.PI) * 58 : 0;
  const marenY = sampleWalkY(loc, state.playerX);
  drawPainterlyCharacter(
    ctx,
    'Maren',
    state.playerX,
    marenY,
    state.playerFacing,
    state.walkPhase,
    state.timeSec,
    state.speakingSpeaker === 'Maren',
    rim,
    jumpArc,
  );
}

/** Illustrated circular face pin for Pause Map (`crop_06` / `crop_07`). */
export function drawCharacterPin(
  ctx: CanvasRenderingContext2D,
  speaker: SpeakerId,
  cx: number,
  cy: number,
  radius: number,
): void {
  const app = APPEARANCES[speaker];
  ctx.save();
  ctx.translate(cx, cy);

  // Pin backing ring
  ctx.fillStyle = '#EAE6DC';
  ctx.beginPath();
  ctx.arc(0, 0, radius + 2, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = '#1E2422';
  ctx.lineWidth = 1.6;
  ctx.stroke();

  // Clip circle portrait
  ctx.beginPath();
  ctx.arc(0, 0, radius, 0, Math.PI * 2);
  ctx.clip();

  ctx.fillStyle = SPEAKER_COLORS[speaker];
  ctx.globalAlpha = 0.25;
  ctx.fillRect(-radius, -radius, radius * 2, radius * 2);
  ctx.globalAlpha = 1;

  // Shoulders
  ctx.fillStyle = app.coatMain;
  ctx.beginPath();
  ctx.arc(0, radius * 0.95, radius * 0.75, Math.PI, Math.PI * 2);
  ctx.fill();

  // Face
  ctx.fillStyle = app.skin;
  ctx.beginPath();
  ctx.arc(0, 0.5, radius * 0.55, 0, Math.PI * 2);
  ctx.fill();

  // Hair / beanie
  ctx.fillStyle = app.beanieColor ?? app.hairMain;
  ctx.beginPath();
  ctx.arc(0, -radius * 0.14, radius * 0.6, Math.PI * 0.9, Math.PI * 2.1);
  ctx.fill();

  // Eyes
  ctx.fillStyle = '#1A1F24';
  ctx.beginPath();
  ctx.arc(-radius * 0.2, 0.5, 1.4, 0, Math.PI * 2);
  ctx.arc(radius * 0.2, 0.5, 1.4, 0, Math.PI * 2);
  ctx.fill();

  ctx.restore();
}

export function isCallumSaved(state: GameState): boolean {
  return Boolean(state.flags[FLAGS.CALLUM_SAVED]);
}
