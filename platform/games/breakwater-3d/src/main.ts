import { Breakwater3DGame } from './game/game.js';

const worldCanvas = document.getElementById('world-canvas') as HTMLCanvasElement | null;
const hudCanvas = document.getElementById('hud-canvas') as HTMLCanvasElement | null;

if (!worldCanvas || !hudCanvas) {
  throw new Error('Missing #world-canvas or #hud-canvas');
}

const game = new Breakwater3DGame(worldCanvas, hudCanvas);

if (typeof document !== 'undefined' && document.fonts) {
  void Promise.all([
    document.fonts.load('400 24px "Amatic SC"'),
    document.fonts.load('700 44px "Amatic SC"'),
    document.fonts.load('200 88px "Montserrat"'),
    document.fonts.load('400 24px "Caveat"'),
    document.fonts.load('700 32px "Caveat"'),
    document.fonts.load('400 21px "Inter"'),
    document.fonts.load('600 21px "Inter"'),
  ])
    .then(() => document.fonts.ready)
    .catch(() => undefined);
}

game.start();
game.stepFrame(1 / 60);

window.addEventListener('beforeunload', () => {
  game.dispose();
});
