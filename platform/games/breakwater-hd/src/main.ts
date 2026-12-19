import { BreakwaterGame } from './game.js';
import { STAGE_H, STAGE_W } from './renderer.js';
import type { GameState, InputState, LocationId } from './types.js';

const canvas = document.getElementById('game-canvas') as HTMLCanvasElement | null;
if (!canvas) {
  throw new Error('Missing #game-canvas');
}

const rawCtx = canvas.getContext('2d');
if (!rawCtx) {
  throw new Error('Failed to initialize 2D canvas context');
}
const ctx: CanvasRenderingContext2D = rawCtx;

// Crisp HiDPI backing while preserving exact 1280x720 logical coordinates
function syncCanvasResolution(): void {
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = Math.round(STAGE_W * dpr);
  const h = Math.round(STAGE_H * dpr);
  if (canvas && (canvas.width !== w || canvas.height !== h)) {
    canvas.width = w;
    canvas.height = h;
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}
syncCanvasResolution();
window.addEventListener('resize', syncCanvasResolution);

const game = new BreakwaterGame(ctx);

// Keyboard, mouse & gamepad state tracking
const downKeys = new Set<string>();
const prevKeys = new Set<string>();
let mouseX = STAGE_W / 2;
let mouseY = STAGE_H / 2;
let mouseDown = false;
let mouseClicked = false;
let wheelTuneDelta = 0;
let prevPadButtons = 0;

function toStageCoords(clientX: number, clientY: number): { x: number; y: number } {
  if (!canvas) {
    return { x: 0, y: 0 };
  }
  const rect = canvas.getBoundingClientRect();
  return {
    x: ((clientX - rect.left) / Math.max(1, rect.width)) * STAGE_W,
    y: ((clientY - rect.top) / Math.max(1, rect.height)) * STAGE_H,
  };
}

window.addEventListener('keydown', (e) => {
  if (
    ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Space', 'Tab'].includes(e.code)
  ) {
    e.preventDefault();
  }
  downKeys.add(e.code);
  game.audio.unlock();
});

window.addEventListener('keyup', (e) => {
  downKeys.delete(e.code);
});

canvas.addEventListener('mousemove', (e) => {
  const pt = toStageCoords(e.clientX, e.clientY);
  mouseX = pt.x;
  mouseY = pt.y;
});

canvas.addEventListener('mousedown', (e) => {
  if (e.button === 0) {
    const pt = toStageCoords(e.clientX, e.clientY);
    mouseX = pt.x;
    mouseY = pt.y;
    mouseDown = true;
    mouseClicked = true;
    game.audio.unlock();
  }
});

window.addEventListener('mouseup', () => {
  mouseDown = false;
});

canvas.addEventListener(
  'wheel',
  (e) => {
    if (game.state.mode === 'playing' && game.state.radioOpen) {
      e.preventDefault();
      wheelTuneDelta += e.deltaY > 0 ? -1 : 1;
    }
  },
  { passive: false },
);

function hasAny(set: Set<string>, codes: string[]): boolean {
  return codes.some((c) => set.has(c));
}

function pollInput(): InputState {
  let padMask = 0;
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  for (const pad of pads) {
    if (!pad) {
      continue;
    }
    if (pad.axes[0] < -0.4 || pad.buttons[14]?.pressed) padMask |= 1;
    if (pad.axes[0] > 0.4 || pad.buttons[15]?.pressed) padMask |= 2;
    if (pad.axes[1] < -0.4 || pad.buttons[12]?.pressed) padMask |= 4;
    if (pad.axes[1] > 0.4 || pad.buttons[13]?.pressed) padMask |= 8;
    if (pad.buttons[0]?.pressed) padMask |= 16; // A / Cross
    if (pad.buttons[1]?.pressed || pad.buttons[9]?.pressed) padMask |= 32; // B / Start
    if (pad.buttons[2]?.pressed || pad.buttons[3]?.pressed) padMask |= 64; // X / Y -> Radio
  }
  const justPad = padMask & ~prevPadButtons;
  prevPadButtons = padMask;

  const leftCodes = ['ArrowLeft', 'KeyA'];
  const rightCodes = ['ArrowRight', 'KeyD'];
  const upCodes = ['ArrowUp', 'KeyW'];
  const downCodes = ['ArrowDown', 'KeyS'];
  const okCodes = ['Enter', 'Space', 'KeyE'];
  const backCodes = ['Escape', 'Backspace', 'KeyM'];
  const radioCodes = ['KeyR', 'Tab'];

  const left = hasAny(downKeys, leftCodes) || (padMask & 1) !== 0;
  const right = hasAny(downKeys, rightCodes) || (padMask & 2) !== 0;
  const up = hasAny(downKeys, upCodes) || (padMask & 4) !== 0;
  const down = hasAny(downKeys, downCodes) || (padMask & 8) !== 0;
  const ok = hasAny(downKeys, okCodes) || (padMask & 16) !== 0;
  const back = hasAny(downKeys, backCodes) || (padMask & 32) !== 0;
  const radio = hasAny(downKeys, radioCodes) || (padMask & 64) !== 0;

  const justLeft =
    (hasAny(downKeys, leftCodes) && !hasAny(prevKeys, leftCodes)) || (justPad & 1) !== 0;
  const justRight =
    (hasAny(downKeys, rightCodes) && !hasAny(prevKeys, rightCodes)) || (justPad & 2) !== 0;
  const justUp =
    (hasAny(downKeys, upCodes) && !hasAny(prevKeys, upCodes)) || (justPad & 4) !== 0;
  const justDown =
    (hasAny(downKeys, downCodes) && !hasAny(prevKeys, downCodes)) || (justPad & 8) !== 0;
  const justOk =
    (hasAny(downKeys, okCodes) && !hasAny(prevKeys, okCodes)) || (justPad & 16) !== 0;
  const justBack =
    (hasAny(downKeys, backCodes) && !hasAny(prevKeys, backCodes)) || (justPad & 32) !== 0;
  const justRadio =
    (hasAny(downKeys, radioCodes) && !hasAny(prevKeys, radioCodes)) || (justPad & 64) !== 0;

  let choiceKey: -1 | 0 | 1 | 2 = -1;
  if (downKeys.has('Digit1') && !prevKeys.has('Digit1')) choiceKey = 0;
  else if (downKeys.has('Digit2') && !prevKeys.has('Digit2')) choiceKey = 1;
  else if (downKeys.has('Digit3') && !prevKeys.has('Digit3')) choiceKey = 2;

  const clicked = mouseClicked;
  mouseClicked = false;

  const walkLeft = downKeys.has('KeyA') || (padMask & 1) !== 0;
  const walkRight = downKeys.has('KeyD') || (padMask & 2) !== 0;
  let tuneDelta = wheelTuneDelta;
  wheelTuneDelta = 0;
  if (downKeys.has('BracketRight')) tuneDelta += 1;
  if (downKeys.has('BracketLeft')) tuneDelta -= 1;

  prevKeys.clear();
  for (const k of downKeys) {
    prevKeys.add(k);
  }

  return {
    left,
    right,
    up,
    down,
    ok,
    back,
    radio,
    justLeft,
    justRight,
    justUp,
    justDown,
    justOk,
    justBack,
    justRadio,
    walkLeft,
    walkRight,
    tuneDelta,
    choiceKey,
    mouseX,
    mouseY,
    mouseDown,
    mouseClicked: clicked,
  };
}

let autoStepping = false;
let fontsReady = false;

if (typeof document !== 'undefined' && document.fonts) {
  void Promise.all(
    [
      '400 24px "Amatic SC"',
      '700 44px "Amatic SC"',
      '200 88px "Montserrat"',
      '400 24px "Caveat"',
      '700 32px "Caveat"',
      '400 21px "Inter"',
      '600 21px "Inter"',
    ].map((spec) => document.fonts.load(spec)),
  )
    .then(() => document.fonts.ready)
    .then(() => {
      fontsReady = true;
      game.render();
    })
    .catch(() => {
      fontsReady = true;
    });
} else {
  fontsReady = true;
}

// Deterministic browser automation & QA hook
interface BreakwaterDebugApi {
  readonly ready: boolean;
  readonly postFxBackend: 'webgl2' | 'canvas2d';
  stepFrame: (dtSec?: number) => GameState;
  getState: () => GameState;
  setState: (patch: Partial<GameState>) => void;
  teleport: (loc: LocationId, playerX?: number) => void;
  triggerNode: (nodeId: number) => void;
  getNearestDoorX: () => number | null;
  getAudioEvents: () => typeof game.audio.events;
  clearAudioEvents: () => void;
  setRiftStage: (stage: 0 | 1 | 2 | 3 | 4) => void;
  openTapePuzzle: () => void;
  triggerFlashback: (active?: boolean) => void;
  triggerTimeLoop: () => void;
  triggerPossession: (active?: boolean) => void;
  skipRock: () => void;
  openEpilogueDesk: (endingId?: 1 | 2 | 3) => void;
}

declare global {
  interface Window {
    __BREAKWATER__?: BreakwaterDebugApi;
  }
}

window.__BREAKWATER__ = {
  get ready() {
    return game.isReady() && fontsReady;
  },
  get postFxBackend() {
    return game.postFxBackend;
  },
  stepFrame: (dtSec = 1 / 60) => {
    autoStepping = true;
    const input = pollInput();
    return game.stepFrame(dtSec, input);
  },
  getState: () => game.state,
  setState: (patch: Partial<GameState>) => {
    autoStepping = true;
    game.setStatePatch(patch);
  },
  teleport: (loc: LocationId, playerX?: number) => {
    game.teleport(loc, playerX);
  },
  triggerNode: (nodeId: number) => {
    game.startNode(nodeId);
    game.render();
  },
  getNearestDoorX: () => game.getNearestDoorX(),
  getAudioEvents: () => [...game.audio.events],
  clearAudioEvents: () => game.audio.clearEvents(),
  setRiftStage: (stage: 0 | 1 | 2 | 3 | 4) => {
    autoStepping = true;
    game.setRiftStage(stage);
  },
  openTapePuzzle: () => {
    autoStepping = true;
    game.openTapePuzzle();
  },
  triggerFlashback: (active = true) => {
    autoStepping = true;
    game.triggerFlashback(active);
  },
  triggerTimeLoop: () => {
    autoStepping = true;
    game.triggerTimeLoop();
  },
  triggerPossession: (active = true) => {
    autoStepping = true;
    game.triggerPossession(active);
  },
  skipRock: () => {
    autoStepping = true;
    game.skipRock();
  },
  openEpilogueDesk: (endingId: 1 | 2 | 3 = 3) => {
    autoStepping = true;
    game.openEpilogueDesk(endingId);
  },
};

let lastTs = performance.now();
function loop(now: number): void {
  if (!autoStepping) {
    const dt = (now - lastTs) / 1000;
    lastTs = now;
    const input = pollInput();
    game.stepFrame(dt, input);
  }
  requestAnimationFrame(loop);
}

game.render();
requestAnimationFrame(loop);
