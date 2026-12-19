import { AudioEngine } from './audio.js';
import {
  ACHIEVEMENTS,
  FIELD_LOGS,
  PHOTOS,
  findNode,
} from './data/story.js';
import { WORLD_LOCATIONS, sampleWalkY } from './data/world.js';
import {
  ParallaxAssetStore,
  computePostFxParams,
  drawMultiPlaneWorld,
} from './engine/parallax.js';
import { PostFxPipeline } from './engine/postfx.js';
import {
  STAGE_H,
  STAGE_W,
  isHotspotVisible,
  nearestVisibleHotspot,
} from './renderer.js';
import {
  FLAGS,
  type GameState,
  type InputState,
  type LocationId,
  type StoryNode,
  type UiHitRect,
  type WorldHotspot,
} from './types.js';
import {
  drawAchievementsScreen,
  drawEpilogueScreen,
  drawGameplayHud,
  drawLoopTwistScreen,
  drawMainMenu,
  drawOptionsPanel,
  drawPauseLogs,
  drawPauseMap,
  drawPausePhotos,
  drawQuitConfirmModal,
  drawSavingBadge,
  drawSupportModal,
  drawTapeSyncPuzzle,
  drawTitleScreen,
  findMatchingAnomaly,
} from './ui.js';

const SAVE_STORAGE_KEY = 'streams.breakwater_hd.save.v1';

interface SavedCampaignSnapshot {
  hasSaveProgress: boolean;
  loopCount: number;
  location: LocationId;
  playerX: number;
  tobyX: number;
  camX: number;
  act: GameState['act'];
  flags: Record<string, boolean>;
  objectivesDone: Record<string, boolean>;
  objectivesActive: Record<string, boolean>;
  logsFound: number[];
  photosFound: number[];
  anomaliesFound: number[];
  achievementsUnlocked: Record<string, string>;
  affinity: [number, number, number, number];
  options: GameState['options'];
}

export class BreakwaterGame {
  public state: GameState;
  public audio: AudioEngine;
  public assets: ParallaxAssetStore;
  public readonly postFxBackend: 'webgl2' | 'canvas2d';
  private ctx: CanvasRenderingContext2D;
  private worldCanvas: HTMLCanvasElement;
  private worldCtx: CanvasRenderingContext2D;
  private postFx: PostFxPipeline;
  private hits: UiHitRect[] = [];
  private hoverUiId: string | null = null;
  private hoverHotspotId: string | null = null;
  private prevWalkStep = 0;
  private tapeWarbleCooldown = 0;
  private savedCampaign: SavedCampaignSnapshot | null = null;

  constructor(ctx: CanvasRenderingContext2D) {
    this.ctx = ctx;
    this.worldCanvas = document.createElement('canvas');
    this.worldCanvas.width = STAGE_W;
    this.worldCanvas.height = STAGE_H;
    const wc = this.worldCanvas.getContext('2d');
    if (!wc) {
      throw new Error('Failed to initialize offscreen world 2D context');
    }
    this.worldCtx = wc;
    this.postFx = new PostFxPipeline(STAGE_W, STAGE_H);
    this.postFxBackend = this.postFx.backend;
    this.audio = new AudioEngine();
    this.assets = new ParallaxAssetStore();
    this.assets.preloadAll(PHOTOS.map((p) => p.image));
    this.state = this.createInitialState();
    this.loadSavedMeta();
  }

  private createInitialState(): GameState {
    return {
      tick: 0,
      timeSec: 0,
      mode: 'title',
      returnMode: 'main_menu',
      achievementsReturnMode: 'main_menu',
      supportOpen: false,
      act: 'prologue',
      location: 'foghorn_plaza',
      playerX: 520,
      tobyX: 430,
      camX: 0,
      camZoom: 1,
      camCraneY: 120,
      playerFacing: 1,
      walkTargetX: null,
      walkPhase: 0,
      jumpTimer: 0,
      jumpDir: 1,
      jumpDestX: 950,
      fadeAlpha: 0,
      menuIdx: 0,
      activeNode: -1,
      nodeElapsed: 0,
      nodeDuration: 0,
      choiceCursor: 0,
      radioOpen: false,
      radioFreqTenths: 900,
      radioLockTicks: 0,
      mapZoomed: false,
      galleryCursor: 0,
      savingTimer: 0,
      glitchTimer: 0,
      toastText: '',
      toastTimer: 0,
      hasSaveProgress: false,
      loopCount: 0,
      endingId: 0,
      flags: {},
      objectivesDone: {},
      objectivesActive: {},
      logsFound: [],
      photosFound: [],
      anomaliesFound: [],
      achievementsUnlocked: {},
      affinity: [0, 0, 0, 0],
      options: {
        subtitles: true,
        language: 'ENGLISH',
        musicVol: 80,
        sfxVol: 90,
        voVol: 100,
      },
      speakingSpeaker: null,
      riftStage: 0,
      riftHoldSec: 0,
      flashbackActive: false,
      possessionActive: false,
      tapePhase: 0.18,
      timeLoopCount: 0,
      loopCooldownSec: 0,
      flashbackMix: 0,
      tapePhaseHoldSec: 0,
      sittingAtBonfire: false,
      skipRockState: null,
      doorSwing: null,
      climbProgress: 0,
      epilogueCardIdx: 5,
      epilogueReflectionChoice: -1,
    };
  }

  public isReady(): boolean {
    return this.assets.isReady();
  }

  public getNearestDoorX(): number | null {
    const loc = WORLD_LOCATIONS[this.state.location];
    for (const h of loc.hotspots) {
      if (h.kind.type === 'door' && isHotspotVisible(h, this.state)) {
        return h.x;
      }
    }
    return null;
  }

  public setStatePatch(patch: Partial<GameState>): void {
    const prevRadio = this.state.radioOpen;
    if (patch.options) {
      this.state.options = { ...this.state.options, ...patch.options };
      delete patch.options;
    }
    if (patch.flags) {
      this.state.flags = { ...this.state.flags, ...patch.flags };
      delete patch.flags;
    }
    Object.assign(this.state, patch);
    if (prevRadio !== this.state.radioOpen) {
      this.audio.recordRadioToggle(this.state.radioOpen, this.state.radioFreqTenths);
    }
    this.audio.setVolumes(
      this.state.options.musicVol,
      this.state.options.sfxVol,
      this.state.options.voVol,
    );
    this.render();
  }

  public teleport(location: LocationId, playerX?: number): void {
    const loc = WORLD_LOCATIONS[location];
    this.warpTo(location, playerX ?? Math.round(loc.worldWidth * 0.25));
    this.render();
  }

  public startNode(nodeId: number): void {
    if (nodeId < 0) {
      this.state.activeNode = -1;
      this.state.nodeElapsed = 0;
      this.state.nodeDuration = 0;
      this.state.speakingSpeaker = null;
      this.audio.stopDialogue();
      return;
    }
    const n = findNode(nodeId);
    if (!n) {
      this.state.activeNode = -1;
      this.state.speakingSpeaker = null;
      return;
    }
    if (n.act === 'flashback' && !this.state.flashbackActive) {
      this.audio.playVhsRewind();
    }
    this.state.flashbackActive = n.act === 'flashback';
    if (n.id === 40 || n.id === 41 || n.id === 237) {
      this.state.possessionActive = true;
    }
    if (n.id === 14 || n.id === 15) {
      this.state.riftStage = 3;
    }
    this.state.activeNode = n.id;
    this.state.nodeElapsed = 0;
    this.state.nodeDuration = Math.max(1.2, n.durationSec);
    this.state.choiceCursor = 0;
    this.state.speakingSpeaker = n.speaker;
    if (n.glitch) {
      this.state.glitchTimer = 0.85;
    }
    const cues = n.audioLines ?? [{ lineIdx: 0, speaker: n.speaker }];
    this.audio.playNodeDialogue(n.id, cues);
  }

  public stepFrame(dtSec: number, input?: InputState): GameState {
    const dt = Math.max(1 / 240, Math.min(0.1, dtSec));
    this.state.tick++;
    this.state.timeSec += dt;
    this.audio.setSimTime(this.state.timeSec);

    if (this.state.savingTimer > 0) {
      this.state.savingTimer = Math.max(0, this.state.savingTimer - dt);
    }
    if (this.state.glitchTimer > 0) {
      this.state.glitchTimer = Math.max(0, this.state.glitchTimer - dt);
    }
    if (this.state.toastTimer > 0) {
      this.state.toastTimer = Math.max(0, this.state.toastTimer - dt);
    }
    if (this.state.fadeAlpha > 0) {
      this.state.fadeAlpha = Math.max(0, this.state.fadeAlpha - dt * 2.4);
    }
    if (this.state.loopCooldownSec > 0) {
      this.state.loopCooldownSec = Math.max(0, this.state.loopCooldownSec - dt);
    }
    if (this.tapeWarbleCooldown > 0) {
      this.tapeWarbleCooldown = Math.max(0, this.tapeWarbleCooldown - dt);
    }
    if (this.state.climbProgress > 0) {
      this.state.climbProgress = Math.max(0, this.state.climbProgress - dt * 2.2);
    }

    const wantFlashback =
      this.state.flashbackActive || this.state.act === 'flashback' ? 1 : 0;
    this.state.flashbackMix += (wantFlashback - this.state.flashbackMix) * Math.min(1, dt * 2.4);

    if (this.state.skipRockState?.active) {
      const sr = this.state.skipRockState;
      sr.t += dt * 1.45;
      const b = Math.min(4, Math.floor(sr.t * 4));
      if (b > sr.bounces) {
        sr.bounces = b;
        this.audio.playRockPlink(b - 1);
      }
      if (sr.t >= 1) {
        this.state.skipRockState = null;
      }
    }

    if (this.state.doorSwing) {
      this.state.doorSwing.t += dt / 0.4;
      if (this.state.doorSwing.t >= 1) {
        const { target, spawnX } = this.state.doorSwing;
        this.state.doorSwing = null;
        this.warpTo(target, spawnX);
        this.saveState();
      }
    }

    if (
      this.state.mode === 'playing' &&
      this.state.location === 'sea_caves' &&
      !this.state.flags[FLAGS.RIFT_OPENED]
    ) {
      if (this.state.riftStage === 0) {
        this.state.riftStage = 1;
      }
      if (
        this.state.radioOpen &&
        Math.abs(this.state.radioFreqTenths - 942) <= 3 &&
        this.state.riftStage < 2
      ) {
        this.state.riftStage = 2;
        this.state.glitchTimer = 0.55;
        this.audio.playSfx('rift_tear');
        if (this.state.activeNode < 0) {
          this.startNode(220);
        }
      }
    }

    if (input) {
      this.updateHover(input);
      if (input.mouseClicked && this.handleUiClick(input)) {
        // UI hit consumed click cleanly
      } else {
        this.stepModeInput(dt, input);
      }
    } else {
      this.stepAmbientSimulation(dt);
    }

    // Smooth camera crane, pan, and cinematic emotional/rift telephoto zoom (1.00..1.16)
    const targetCrane = this.state.mode === 'title' || this.state.mode === 'main_menu' ? 120 : 0;
    this.state.camCraneY += (targetCrane - this.state.camCraneY) * Math.min(1, dt * 4.5);

    const isClimaxBeat =
      (this.state.location === 'sea_caves' &&
        (this.state.riftStage === 2 || this.state.riftStage === 3)) ||
      this.state.flashbackActive ||
      this.state.act === 'flashback' ||
      this.state.possessionActive ||
      (this.state.location === 'keepers_vault' && this.state.activeNode >= 0);
    const targetZoom =
      this.state.mode === 'playing' ? (isClimaxBeat ? 1.15 : this.state.activeNode >= 0 ? 1.06 : 1) : 1;
    this.state.camZoom += (targetZoom - this.state.camZoom) * Math.min(1, dt * 2.8);

    const loc = WORLD_LOCATIONS[this.state.location];
    const desiredCamX = Math.max(0, Math.min(loc.worldWidth - STAGE_W, this.state.playerX - STAGE_W * 0.5));
    this.state.camX += (desiredCamX - this.state.camX) * Math.min(1, dt * 7.5);

    this.audio.updateRadioSynth(
      this.state.mode === 'playing' && this.state.radioOpen,
      this.state.location,
      this.state.radioFreqTenths,
      this.state.loopCount,
      this.state.act,
      this.state.mode,
    );

    this.render();
    return this.state;
  }

  private stepAmbientSimulation(dt: number): void {
    if (this.state.mode === 'playing' && this.state.activeNode >= 0) {
      const node = findNode(this.state.activeNode);
      if (node) {
        this.state.nodeElapsed += dt;
        if (this.state.nodeElapsed >= this.state.nodeDuration) {
          this.finishNodeAndAdvance(node, node.nextOrSilence);
        }
      }
    }
  }

  private updateHover(input: InputState): void {
    this.hoverUiId = null;
    for (let i = this.hits.length - 1; i >= 0; i--) {
      const h = this.hits[i];
      if (
        input.mouseX >= h.x &&
        input.mouseX <= h.x + h.w &&
        input.mouseY >= h.y &&
        input.mouseY <= h.y + h.h
      ) {
        this.hoverUiId = h.id;
        break;
      }
    }

    // Hover highlights menu/choice items seamlessly with mouse
    if (this.hoverUiId?.startsWith('menu_')) {
      const idx = Number(this.hoverUiId.slice(5));
      if (!Number.isNaN(idx)) {
        this.state.menuIdx = idx;
      }
    } else if (this.hoverUiId?.startsWith('pause_menu_')) {
      const idx = Number(this.hoverUiId.slice(11));
      if (!Number.isNaN(idx)) {
        this.state.menuIdx = idx;
      }
    } else if (this.hoverUiId?.startsWith('choice_')) {
      const idx = Number(this.hoverUiId.slice(7));
      if (idx === 0 || idx === 1 || idx === 2) {
        this.state.choiceCursor = idx;
      }
    } else if (this.hoverUiId === 'quit_confirm') {
      this.state.menuIdx = 0;
    } else if (this.hoverUiId === 'quit_cancel') {
      this.state.menuIdx = 1;
    }

    this.hoverHotspotId = null;
    if (this.state.mode === 'playing' && !this.state.radioOpen) {
      const worldX = input.mouseX + this.state.camX;
      const loc = WORLD_LOCATIONS[this.state.location];
      for (const h of loc.hotspots) {
        if (!isHotspotVisible(h, this.state)) {
          continue;
        }
        const hy = sampleWalkY(loc, h.x) + (h.yOffset ?? -52);
        if (Math.hypot(worldX - h.x, input.mouseY - hy) <= 68) {
          this.hoverHotspotId = h.id;
          break;
        }
      }
    }
  }

  private handleUiClick(input: InputState): boolean {
    this.audio.unlock();
    for (let i = this.hits.length - 1; i >= 0; i--) {
      const h = this.hits[i];
      if (
        input.mouseX >= h.x &&
        input.mouseX <= h.x + h.w &&
        input.mouseY >= h.y &&
        input.mouseY <= h.y + h.h
      ) {
        h.action();
        return true;
      }
    }
    return false;
  }

  private stepModeInput(dt: number, input: InputState): void {
    const s = this.state;
    switch (s.mode) {
      case 'title':
        if (input.justOk) {
          this.audio.playSfx('ui_select');
          s.mode = 'main_menu';
          s.menuIdx = 0;
        }
        break;
      case 'main_menu': {
        const count = s.hasSaveProgress ? 4 : 3;
        if (input.justUp) {
          s.menuIdx = (s.menuIdx + count - 1) % count;
          this.audio.playSfx('ui_move');
        } else if (input.justDown) {
          s.menuIdx = (s.menuIdx + 1) % count;
          this.audio.playSfx('ui_move');
        } else if (input.justOk) {
          this.activateMainMenu(s.menuIdx);
        }
        break;
      }
      case 'options': {
        const count = 8;
        if (input.justUp) {
          s.menuIdx = (s.menuIdx + count - 1) % count;
          this.audio.playSfx('ui_move');
        } else if (input.justDown) {
          s.menuIdx = (s.menuIdx + 1) % count;
          this.audio.playSfx('ui_move');
        } else if (input.justBack || (input.justOk && s.menuIdx === 7)) {
          this.audio.playSfx('ui_back');
          this.saveState();
          s.mode = s.returnMode;
          s.menuIdx = 0;
        } else if (s.menuIdx === 0 && input.justOk) {
          this.audio.playSfx('ui_select');
          s.achievementsReturnMode = 'options';
          s.mode = 'achievements';
        } else if (s.menuIdx === 6 && input.justOk) {
          this.audio.playSfx('ui_select');
          s.supportOpen = true;
          s.mode = 'support';
        } else if (s.menuIdx === 1 && (input.justOk || input.justLeft || input.justRight)) {
          this.audio.playSfx('ui_select');
          s.options.subtitles = !s.options.subtitles;
        } else if (s.menuIdx === 2 && (input.justOk || input.justLeft || input.justRight)) {
          this.audio.playSfx('ui_select');
          this.cycleLanguage();
        } else if (s.menuIdx >= 3 && s.menuIdx <= 5) {
          const delta = input.justLeft ? -10 : input.justRight ? 10 : 0;
          if (delta !== 0) {
            const key =
              s.menuIdx === 3 ? 'musicVol' : s.menuIdx === 4 ? 'sfxVol' : 'voVol';
            s.options[key] = Math.max(0, Math.min(100, s.options[key] + delta));
            this.audio.setVolumes(s.options.musicVol, s.options.sfxVol, s.options.voVol);
            this.audio.playSfx('ui_move');
          }
        }
        break;
      }
      case 'support':
        if (input.justBack || input.justOk) {
          this.audio.playSfx('ui_back');
          s.supportOpen = false;
          s.mode = 'options';
        }
        break;
      case 'achievements':
        if (input.justBack || input.justOk) {
          this.audio.playSfx('ui_back');
          s.mode = s.achievementsReturnMode === 'options' ? 'options' : 'main_menu';
        }
        break;
      case 'playing':
        this.stepPlaying(dt, input);
        break;
      case 'tape_reel':
        if (input.justBack) {
          this.audio.playSfx('ui_back');
          s.mode = 'playing';
        } else {
          if (input.left || input.walkLeft) {
            this.scrubTapePhase(s.tapePhase - dt * 0.3);
          } else if (input.right || input.walkRight) {
            this.scrubTapePhase(s.tapePhase + dt * 0.3);
          } else if (
            input.mouseDown &&
            input.mouseX >= 400 &&
            input.mouseX <= 880 &&
            input.mouseY >= 490 &&
            input.mouseY <= 540
          ) {
            this.scrubTapePhase((input.mouseX - 400) / 480);
          }
          const aligned = Math.abs(s.tapePhase - 0.62) <= 0.035;
          if (aligned) {
            s.tapePhaseHoldSec += dt;
            if (s.tapePhaseHoldSec >= 0.55 || input.justOk) {
              this.completeTapeSync();
            }
          } else {
            s.tapePhaseHoldSec = 0;
          }
        }
        break;
      case 'pause_map':
        if (input.justBack) {
          if (s.mapZoomed) {
            s.mapZoomed = false;
          } else {
            s.mode = 'playing';
          }
          this.audio.playSfx('ui_back');
        } else if (input.justLeft || input.justRight) {
          s.mapZoomed = !s.mapZoomed;
          this.audio.playSfx('ui_move');
        } else if (!s.mapZoomed) {
          if (input.justUp) {
            s.menuIdx = (s.menuIdx + 4) % 5;
            this.audio.playSfx('ui_move');
          } else if (input.justDown) {
            s.menuIdx = (s.menuIdx + 1) % 5;
            this.audio.playSfx('ui_move');
          } else if (input.justOk) {
            this.activatePauseMenu(s.menuIdx);
          }
        }
        break;
      case 'pause_photos':
        this.stepGalleryInput(input, PHOTOS.length, 'pause_map');
        break;
      case 'pause_logs':
        this.stepGalleryInput(input, FIELD_LOGS.length, 'pause_map');
        break;
      case 'quit_confirm':
        if (input.justLeft || input.justRight || input.justUp || input.justDown) {
          s.menuIdx = s.menuIdx === 0 ? 1 : 0;
          this.audio.playSfx('ui_move');
        } else if (input.justBack || (input.justOk && s.menuIdx === 1)) {
          this.audio.playSfx('ui_back');
          s.mode = 'pause_map';
          s.menuIdx = 4;
        } else if (input.justOk && s.menuIdx === 0) {
          this.audio.playSfx('ui_select');
          this.saveState();
          this.audio.stopDialogue();
          s.mode = 'main_menu';
          s.location = 'foghorn_plaza';
          s.camCraneY = 120;
          s.menuIdx = 0;
        }
        break;
      case 'epilogue':
        if (input.justLeft) {
          s.epilogueCardIdx = (s.epilogueCardIdx + 5) % 6;
          this.audio.playSfx('ui_move');
        } else if (input.justRight) {
          s.epilogueCardIdx = (s.epilogueCardIdx + 1) % 6;
          this.audio.playSfx('ui_move');
        } else if (input.choiceKey >= 0) {
          this.pickEpilogueReflection(input.choiceKey as 0 | 1 | 2);
        } else if (input.justOk || input.justBack) {
          this.audio.playSfx('ui_select');
          s.mode = 'loop_twist';
        }
        break;
      case 'loop_twist':
        if (input.justOk) {
          this.audio.playSfx('ui_select');
          s.loopCount++;
          this.unlockAchievement('BREAK_THE_LOOP');
          this.beginNewCampaign(true);
        } else if (input.justBack) {
          this.audio.playSfx('ui_back');
          s.loopCount++;
          s.mode = 'title';
          s.location = 'foghorn_plaza';
        }
        break;
    }
  }

  private stepGalleryInput(input: InputState, count: number, backMode: GameState['mode']): void {
    const s = this.state;
    if (input.justBack) {
      this.audio.playSfx('ui_back');
      s.mode = backMode;
    } else if (input.justRight) {
      s.galleryCursor = (s.galleryCursor + 1) % count;
      this.audio.playSfx('ui_move');
    } else if (input.justLeft) {
      s.galleryCursor = (s.galleryCursor + count - 1) % count;
      this.audio.playSfx('ui_move');
    } else if (input.justDown) {
      s.galleryCursor = (s.galleryCursor + 3) % count;
      this.audio.playSfx('ui_move');
    } else if (input.justUp) {
      s.galleryCursor = (s.galleryCursor + count - (3 % count)) % count;
      this.audio.playSfx('ui_move');
    }
  }

  private stepPlaying(dt: number, input: InputState): void {
    const s = this.state;
    const loc = WORLD_LOCATIONS[s.location];

    if (input.justBack) {
      if (s.radioOpen) {
        s.radioOpen = false;
        this.audio.recordRadioToggle(false, s.radioFreqTenths);
        this.audio.playSfx('ui_back');
      } else {
        s.mode = 'pause_map';
        s.mapZoomed = false;
        s.menuIdx = 0;
        this.audio.playSfx('ui_select');
      }
      return;
    }

    if (input.justRadio) {
      s.radioOpen = !s.radioOpen;
      this.audio.recordRadioToggle(s.radioOpen, s.radioFreqTenths);
      this.audio.playSfx(s.radioOpen ? 'ui_select' : 'ui_back');
      return;
    }

    // Pause movement while 0.40s illuminated doorway swings open
    if (s.doorSwing) {
      return;
    }

    // Chasm jump arc animation
    if (s.jumpTimer > 0) {
      s.jumpTimer = Math.max(0, s.jumpTimer - dt);
      const speed = 460;
      const nextX = s.playerX + s.jumpDir * speed * dt;
      s.playerX =
        s.jumpTimer <= 0
          ? s.jumpDestX
          : s.jumpDir > 0
            ? Math.min(s.jumpDestX, nextX)
            : Math.max(s.jumpDestX, nextX);
      s.tobyX = Math.max(loc.walkBounds.minX, Math.min(loc.walkBounds.maxX, s.playerX - s.jumpDir * 85));
      if (s.jumpTimer <= 0) {
        const first = !s.flags[FLAGS.CHASM_JUMPED];
        s.flags[FLAGS.CHASM_JUMPED] = true;
        this.unlockAchievement('LEAP_OF_FAITH');
        this.collectPhoto(4);
        if (first && s.activeNode < 0) {
          this.startNode(35); // ACT2_PINE_CHASM_AFTER
        }
      }
      return;
    }

    // Active story dialogue handling
    let okConsumed = false;
    if (s.activeNode >= 0) {
      const node = findNode(s.activeNode);
      if (node) {
        if (node.choices) {
          if (input.choiceKey >= 0) {
            this.pickDialogueChoice(node, input.choiceKey as 0 | 1 | 2);
            return;
          }
          if (input.justUp) {
            s.choiceCursor = ((s.choiceCursor + 2) % 3) as 0 | 1 | 2;
            this.audio.playSfx('ui_move');
          } else if (input.justDown) {
            s.choiceCursor = ((s.choiceCursor + 1) % 3) as 0 | 1 | 2;
            this.audio.playSfx('ui_move');
          } else if (input.justOk) {
            this.pickDialogueChoice(node, s.choiceCursor);
            return;
          }
        } else if (input.justOk && s.nodeElapsed > 0.35) {
          okConsumed = true;
          this.finishNodeAndAdvance(node, node.nextOrSilence);
        }

        if (s.activeNode === node.id) {
          s.nodeElapsed += dt;
          if (s.nodeElapsed >= s.nodeDuration) {
            const targetNext =
              node.choices && typeof node.silenceNode === 'number'
                ? node.silenceNode
                : node.nextOrSilence;
            this.finishNodeAndAdvance(node, targetNext);
          }
        }
      } else {
        s.activeNode = -1;
      }
    }

    // Radio tuning controls (`walk-and-tune`: A/D or ground clicks STILL walk Maren while Arrow keys / wheel / drag tune!)
    let tuningWithHorizontalArrows = false;
    if (s.radioOpen) {
      const wheelSteps = input.tuneDelta ?? 0;
      if (wheelSteps !== 0) {
        s.radioFreqTenths = Math.max(880, Math.min(1080, s.radioFreqTenths + wheelSteps * 2));
      }
      if (input.left && !input.walkLeft) {
        s.radioFreqTenths = Math.max(880, s.radioFreqTenths - (Math.round(dt * 45) || 1));
        tuningWithHorizontalArrows = true;
      }
      if (input.right && !input.walkRight) {
        s.radioFreqTenths = Math.min(1080, s.radioFreqTenths + (Math.round(dt * 45) || 1));
        tuningWithHorizontalArrows = true;
      }
      if (input.justUp) {
        s.radioFreqTenths = Math.min(1080, s.radioFreqTenths + 5);
      }
      if (input.justDown) {
        s.radioFreqTenths = Math.max(880, s.radioFreqTenths - 5);
      }
      if (input.justOk) {
        this.lockCurrentRadioFrequency();
        return;
      }
    }

    // Click-to-walk on scene ground (also works during walk-and-tune!)
    if (input.mouseClicked && this.hoverUiId === null) {
      if (this.hoverHotspotId && !s.radioOpen) {
        const clickedHotspot = loc.hotspots.find((h) => h.id === this.hoverHotspotId);
        if (clickedHotspot) {
          if (Math.abs(s.playerX - clickedHotspot.x) <= clickedHotspot.radius + 20) {
            this.interactHotspot(clickedHotspot);
            return;
          }
          s.walkTargetX = clickedHotspot.x;
        }
      } else {
        s.walkTargetX = Math.max(
          loc.walkBounds.minX,
          Math.min(loc.walkBounds.maxX, input.mouseX + s.camX),
        );
      }
    }

    // Keyboard walk overrides click-to-walk (A/D always walk; ArrowLeft/ArrowRight walk when radio closed)
    let moveDir = 0;
    const canWalkLeft = s.radioOpen ? Boolean(input.walkLeft) : input.left;
    const canWalkRight = s.radioOpen ? Boolean(input.walkRight) : input.right;
    if (canWalkLeft) {
      moveDir = -1;
      s.walkTargetX = null;
    } else if (canWalkRight) {
      moveDir = 1;
      s.walkTargetX = null;
    } else if (!tuningWithHorizontalArrows && s.walkTargetX !== null) {
      const diff = s.walkTargetX - s.playerX;
      if (Math.abs(diff) <= 8) {
        s.walkTargetX = null;
        const near = nearestVisibleHotspot(loc, s.playerX, s);
        if (near && !s.radioOpen && near.id === this.hoverHotspotId) {
          this.interactHotspot(near);
        }
      } else {
        moveDir = diff > 0 ? 1 : -1;
      }
    }

    if (moveDir !== 0) {
      s.sittingAtBonfire = false;
      const speed = 235;
      const nx = Math.max(
        loc.walkBounds.minX,
        Math.min(loc.walkBounds.maxX, s.playerX + moveDir * speed * dt),
      );
      const blocked =
        loc.walkBounds.blockedRange &&
        nx >= loc.walkBounds.blockedRange[0] &&
        nx <= loc.walkBounds.blockedRange[1];
      if (!blocked) {
        s.playerX = nx;
        s.playerFacing = moveDir > 0 ? 1 : -1;
        s.walkPhase += dt * 28;
        const stepIdx = Math.floor(s.walkPhase / 8.8);
        if (stepIdx !== this.prevWalkStep) {
          this.prevWalkStep = stepIdx;
          this.audio.playFootstep(s.location);
        }
      } else {
        s.walkTargetX = null;
        s.walkPhase = 0;
      }
    } else {
      s.walkPhase = 0;
    }

    // Ambient walk-and-talk landmarks auto-trigger once when walking past with no active dialogue
    if (s.activeNode < 0 && !s.radioOpen) {
      for (const h of loc.hotspots) {
        if (h.kind.type === 'ambient' && !s.flags[h.kind.flagOnce] && Math.abs(s.playerX - h.x) <= h.radius) {
          if (h.requiresFlag && !s.flags[h.requiresFlag]) continue;
          if (h.hideIfFlag && s.flags[h.hideIfFlag]) continue;
          s.flags[h.kind.flagOnce] = true;
          this.startNode(h.kind.nodeId);
          break;
        }
      }
    }

    // Playable Spatial VHS Time-Loop Trap (`relay_viaduct` etc.): whip-rewinds until counter-frequency held live
    if (loc.timeLoopTrap && !s.flags[loc.timeLoopTrap.clearedFlag] && s.loopCooldownSec <= 0) {
      const trap = loc.timeLoopTrap;
      if (s.playerX >= trap.triggerX) {
        if (s.radioOpen && Math.abs(s.radioFreqTenths - trap.counterFreqTenths) <= 3) {
          s.flags[trap.clearedFlag] = true;
          s.glitchTimer = 0.6;
          s.radioOpen = false;
          this.audio.recordRadioToggle(false, s.radioFreqTenths);
          this.audio.playSfx('radio_lock');
          this.startNode(226);
          this.saveState();
        } else {
          this.triggerTimeLoop();
          return;
        }
      }
    }

    // Smooth companion Toby follow
    const targetToby = Math.max(
      loc.walkBounds.minX,
      Math.min(loc.walkBounds.maxX, s.playerX - s.playerFacing * 86),
    );
    const tDiff = targetToby - s.tobyX;
    if (Math.abs(tDiff) > 4) {
      s.tobyX += Math.sign(tDiff) * Math.min(Math.abs(tDiff), 205 * dt);
    }

    // Interact with nearest hotspot (`OK`)
    if (s.activeNode < 0 && input.justOk && !okConsumed) {
      const nearest = nearestVisibleHotspot(loc, s.playerX, s);
      if (nearest) {
        this.interactHotspot(nearest);
      } else {
        // Check locked Vault door feedback
        for (const h of loc.hotspots) {
          if (h.requiresFlag && !s.flags[h.requiresFlag] && Math.abs(s.playerX - h.x) <= h.radius) {
            this.showToast('LOCKED — EXPLORE SIGNAL TOWER & BUNKER FIRST');
          }
        }
      }
    }
  }

  public pickDialogueChoice(node: StoryNode, choiceIdx: 0 | 1 | 2): void {
    const choices = node.choices;
    if (!choices) {
      return;
    }
    const ch = choices[choiceIdx];
    this.audio.playSfx('ui_select');
    for (let i = 0; i < 4; i++) {
      this.state.affinity[i] += ch.relDelta[i];
    }
    if (ch.setFlag) {
      this.state.flags[ch.setFlag] = true;
    }
    if (ch.doneObjective) {
      this.state.objectivesDone[ch.doneObjective] = true;
      delete this.state.objectivesActive[ch.doneObjective];
    }
    if (ch.nextObjective) {
      this.state.objectivesActive[ch.nextObjective] = true;
    }
    if (ch.achievement) {
      this.unlockAchievement(ch.achievement);
    }
    this.finishNodeAndAdvance(node, ch.nextNode);
  }

  private finishNodeAndAdvance(node: StoryNode, nextNodeId: number): void {
    const s = this.state;
    const isSilence = Boolean(
      node.choices &&
        (nextNodeId === node.nextOrSilence ||
          (typeof node.silenceNode === 'number' && nextNodeId === node.silenceNode)),
    );
    if (isSilence) {
      if (!s.flags[FLAGS.SILENCE_STREAK_1]) {
        s.flags[FLAGS.SILENCE_STREAK_1] = true;
      } else if (!s.flags[FLAGS.SILENCE_STREAK_2]) {
        s.flags[FLAGS.SILENCE_STREAK_2] = true;
      } else {
        s.flags[FLAGS.SILENCE_STREAK_3] = true;
        this.unlockAchievement('QUIET_LISTENER');
      }
    }

    s.activeNode = -1;
    s.nodeElapsed = 0;
    s.nodeDuration = 0;
    s.speakingSpeaker = null;
    this.applyNodeFinish(node);

    let resolvedNext = nextNodeId;
    if (resolvedNext < 0 && node.conditionalNext) {
      for (const branch of node.conditionalNext) {
        const reqOk = !branch.requiresFlag || Boolean(s.flags[branch.requiresFlag]);
        const forbOk = !branch.forbidFlag || !s.flags[branch.forbidFlag];
        if (reqOk && forbOk) {
          resolvedNext = branch.nextNode;
          break;
        }
      }
    }

    if (s.mode === 'playing' && resolvedNext >= 0) {
      this.startNode(resolvedNext);
    }
  }

  private applyNodeFinish(n: StoryNode): void {
    const s = this.state;
    if (n.finishFlag) {
      s.flags[n.finishFlag] = true;
    }
    if (n.finishAct) {
      s.act = n.finishAct;
    }
    if (typeof n.finishPhoto === 'number') {
      this.collectPhoto(n.finishPhoto);
    }
    if (n.finishAchievement) {
      this.unlockAchievement(n.finishAchievement);
    }
    if (n.doneObjective) {
      s.objectivesDone[n.doneObjective] = true;
      delete s.objectivesActive[n.doneObjective];
    }
    if (n.nextObjective) {
      s.objectivesActive[n.nextObjective] = true;
    }
    if (s.flags[FLAGS.THEO_RESCUED] && s.flags[FLAGS.NADIA_RESOLVED]) {
      s.flags[FLAGS.VAULT_UNLOCKED] = true;
      if (!s.objectivesDone.DESCEND_VAULT) {
        s.objectivesActive.DESCEND_VAULT = true;
      }
    }
    if (s.flags[FLAGS.RIFT_OPENED] && s.riftStage === 3) {
      s.riftStage = 4;
    }
    if (s.flags[FLAGS.NADIA_RESOLVED]) {
      s.possessionActive = false;
    }
    if (s.flags.FLASHBACK_DONE) {
      s.flashbackActive = false;
    }
    if (n.finishWarp) {
      this.warpTo(n.finishWarp.location, n.finishWarp.spawnX);
    }
    if (n.triggersEpilogue) {
      s.endingId = s.flags[FLAGS.ENDING_RELEASE_ALL_SAVED]
        ? 3
        : s.flags[FLAGS.ENDING_SACRIFICE_MAREN]
          ? 2
          : 1;
      s.mode = 'epilogue';
      s.epilogueCardIdx = 5;
      s.epilogueReflectionChoice = -1;
      s.activeNode = -1;
      s.speakingSpeaker = null;
      this.audio.stopDialogue();
      this.saveState();
    }
  }

  private warpTo(locId: LocationId, spawnX: number): void {
    const s = this.state;
    const loc = WORLD_LOCATIONS[locId];
    if (s.location !== locId) {
      s.fadeAlpha = 0.72;
      s.possessionActive = false;
      s.sittingAtBonfire = false;
    }
    s.location = locId;
    s.playerX = Math.max(loc.walkBounds.minX, Math.min(loc.walkBounds.maxX, spawnX));
    s.tobyX = Math.max(loc.walkBounds.minX, s.playerX - 85);
    s.camX = Math.max(0, Math.min(loc.worldWidth - STAGE_W, s.playerX - STAGE_W * 0.5));
    s.walkTargetX = null;
    if (s.radioOpen) {
      s.radioOpen = false;
      this.audio.recordRadioToggle(false, s.radioFreqTenths);
    }

    if (locId === 'sea_caves' && !s.flags[FLAGS.RIFT_OPENED] && s.activeNode < 0) {
      s.act = 'act1_caves';
      s.objectivesDone.ARRIVE_COVE = true;
      delete s.objectivesActive.ARRIVE_COVE;
      s.objectivesActive.TUNE_SEA_CAVES = true;
      this.startNode(10); // ACT1_CAVES_INTRO
    } else if (
      locId === 'foghorn_plaza' &&
      s.flags[FLAGS.RIFT_OPENED] &&
      !s.flags[FLAGS.CRANE_INTRO_SEEN]
    ) {
      s.flags[FLAGS.CRANE_INTRO_SEEN] = true;
      s.act = 'act2_island';
      s.objectivesDone.TUNE_SEA_CAVES = true;
      delete s.objectivesActive.TUNE_SEA_CAVES;
      s.objectivesActive.FIND_THEO = true;
      s.objectivesActive.FIND_NADIA = true;
      this.startNode(20); // ACT2_PLAZA_ARRIVAL
    } else if (locId === 'relay_viaduct' && !s.flags[FLAGS.MET_NADIA_CALL] && s.activeNode < 0) {
      s.objectivesDone.CROSS_VIADUCT = true;
      this.startNode(22); // ACT2_VIADUCT_NADIA_CALL
    } else if (locId === 'signal_tower' && !s.flags[FLAGS.THEO_RESCUED] && s.activeNode < 0) {
      this.startNode(32); // ACT2_TOWER_THEO_START
    } else if (locId === 'breakwater_bunker' && !s.flags[FLAGS.NADIA_RESOLVED] && s.activeNode < 0) {
      this.startNode(40); // ACT2_BUNKER_NADIA_START
    } else if (locId === 'keepers_vault' && s.activeNode < 0) {
      s.act = 'act3_vault';
      s.objectivesDone.DESCEND_VAULT = true;
      delete s.objectivesActive.DESCEND_VAULT;
      s.objectivesActive.RELEASE_MERIDIAN = true;
      this.startNode(60); // ACT3_VAULT_CLIMAX
    }
  }

  private interactHotspot(h: WorldHotspot): void {
    const s = this.state;
    const loc = WORLD_LOCATIONS[s.location];
    switch (h.kind.type) {
      case 'door':
        this.audio.playSfx('ui_select');
        s.doorSwing = { target: h.kind.target, spawnX: h.kind.spawnX, x: h.x, t: 0 };
        s.walkTargetX = null;
        break;
      case 'path':
        this.audio.playSfx('ui_select');
        this.warpTo(h.kind.target, h.kind.spawnX);
        this.saveState();
        break;
      case 'bonfire':
        this.audio.playSfx('ui_select');
        s.sittingAtBonfire = !s.sittingAtBonfire;
        s.walkTargetX = null;
        if (!s.flags[FLAGS.BONFIRE_LIT]) {
          s.flags[FLAGS.BONFIRE_LIT] = true;
          this.startNode(232);
        } else if (s.sittingAtBonfire) {
          this.startNode(233);
        }
        this.saveState();
        break;
      case 'rock_skip': {
        const first = !s.flags[FLAGS.ROCK_SKIPPED];
        s.flags[FLAGS.ROCK_SKIPPED] = true;
        s.sittingAtBonfire = false;
        s.skipRockState = {
          active: true,
          t: 0,
          startX: h.x + 12,
          startY: sampleWalkY(loc, h.x) - 18,
          bounces: 0,
        };
        this.audio.playRockPlink(0);
        this.startNode(first ? 234 : 235);
        this.saveState();
        break;
      }
      case 'tape_reel':
        this.audio.playSfx('ui_select');
        s.mode = 'tape_reel';
        s.tapePhase = s.flags[FLAGS.TAPE_SYNCED] ? 0.62 : 0.18;
        s.tapePhaseHoldSec = 0;
        if (s.activeNode < 0 && typeof h.kind.nodeId === 'number') {
          this.startNode(h.kind.nodeId);
        }
        break;
      case 'climb':
        this.audio.playSfx('ui_select');
        s.sittingAtBonfire = false;
        s.playerFacing = h.kind.destX >= s.playerX ? 1 : -1;
        s.playerX = Math.max(loc.walkBounds.minX, Math.min(loc.walkBounds.maxX, h.kind.destX));
        s.climbProgress = 1;
        this.audio.playFootstep(s.location);
        if (!s.flags.CLIMB_TRAVERSAL_SEEN) {
          s.flags.CLIMB_TRAVERSAL_SEEN = true;
          this.startNode(236);
        }
        break;
      case 'jump':
        this.audio.playSfx('ui_select');
        s.jumpDir = s.playerX < 780 ? 1 : -1;
        s.jumpDestX = h.kind.destX;
        s.playerFacing = s.jumpDir;
        s.jumpTimer = 0.55;
        break;
      case 'talk':
        this.audio.playSfx('ui_select');
        this.startNode(h.kind.nodeId);
        break;
      case 'inspect':
        this.audio.playSfx('ui_select');
        if (h.kind.freqHintTenths && !s.flags[FLAGS.RIFT_OPENED]) {
          s.radioOpen = true;
          this.audio.recordRadioToggle(true, s.radioFreqTenths);
        } else {
          this.startNode(h.kind.nodeId);
        }
        break;
      case 'log':
        if (!s.logsFound.includes(h.kind.logId)) {
          s.logsFound.push(h.kind.logId);
          this.audio.playSfx('radio_lock');
          this.showToast(`FIELD LOG COLLECTED (${s.logsFound.length}/13)`);
          if (s.logsFound.length >= 4) {
            s.flags[FLAGS.CLARA_CLUE_FOUND] = true;
            this.unlockAchievement('VANCE_ARCHIVE_1');
          }
          if (s.logsFound.length >= 9) {
            this.unlockAchievement('VANCE_ARCHIVE_2');
          }
          if (s.logsFound.length >= FIELD_LOGS.length) {
            this.unlockAchievement('VANCE_ARCHIVE_3');
          }
          this.saveState();
        }
        break;
      case 'photo':
        this.audio.playSfx('radio_lock');
        this.collectPhoto(h.kind.photoId);
        this.showToast('POLAROID SNAPSHOT CAPTURED');
        this.saveState();
        break;
      case 'ambient':
        if (!s.flags[h.kind.flagOnce]) {
          s.flags[h.kind.flagOnce] = true;
          this.startNode(h.kind.nodeId);
        }
        break;
    }
  }

  public lockCurrentRadioFrequency(): void {
    const s = this.state;
    const match = findMatchingAnomaly(s.location, s.radioFreqTenths, s.loopCount);
    if (!match) {
      this.audio.playSfx('ui_back');
      return;
    }
    this.audio.playSfx('radio_lock');
    if (!s.anomaliesFound.includes(match.id)) {
      s.anomaliesFound.push(match.id);
    }
    if (s.anomaliesFound.length >= 10) {
      this.unlockAchievement('STATIC_HUNTER');
    }
    if (match.freqTenths === 1047 && s.loopCount >= 1) {
      s.flags[FLAGS.LOOP_WARNED_SELF] = true;
    }
    s.glitchTimer = 0.9;
    s.radioOpen = false;
    this.audio.recordRadioToggle(false, s.radioFreqTenths);

    if (match.unlockNode >= 0) {
      if (match.id === 1) {
        s.riftStage = 3;
        this.audio.playSfx('rift_tear');
      }
      if (s.location === 'breakwater_bunker' && match.freqTenths === 989) {
        s.possessionActive = false;
      }
      this.startNode(match.unlockNode);
    } else {
      this.showToast(`ANOMALY TUNED: ${match.title}`);
    }
    this.saveState();
  }

  private scrubTapePhase(nextPhase: number): void {
    const s = this.state;
    const prev = s.tapePhase;
    s.tapePhase = Math.max(0, Math.min(1, nextPhase));
    const speed = Math.max(0.4, Math.abs(s.tapePhase - prev) * 40);
    const match = Math.max(0, 1 - Math.abs(s.tapePhase - 0.62) / 0.14);
    if (this.tapeWarbleCooldown <= 0) {
      this.tapeWarbleCooldown = 0.09;
      this.audio.playTapeWarble(speed, match);
    }
  }

  private completeTapeSync(): void {
    const s = this.state;
    s.tapePhase = 0.62;
    s.tapePhaseHoldSec = 0;
    s.flags[FLAGS.TAPE_SYNCED] = true;
    s.flags[FLAGS.CLARA_CLUE_FOUND] = true;
    s.flags[FLAGS.VAULT_UNLOCKED] = true;
    s.objectivesActive.DESCEND_VAULT = true;
    s.mode = 'playing';
    this.audio.playVaultClunk();
    this.showToast('1947 TAPE ALIGNED — KEEPERS VAULT UNLATCHED');
    this.startNode(230);
    this.saveState();
  }

  private pickEpilogueReflection(choice: 0 | 1 | 2): void {
    const s = this.state;
    if (s.epilogueReflectionChoice >= 0) {
      return;
    }
    s.epilogueReflectionChoice = choice;
    s.flags[FLAGS.EPILOGUE_REFLECTED] = true;
    if (choice === 0) {
      s.affinity[0] -= 1;
      s.affinity[2] -= 1;
    } else if (choice === 1) {
      s.affinity[1] += 1;
      s.affinity[3] += 1;
    } else {
      for (let i = 0; i < 4; i++) s.affinity[i] += 2;
    }
    this.audio.playSfx('ui_select');
    this.saveState();
  }

  // Deterministic Wave 27 test & audit helpers (`window.__BREAKWATER__`)
  public setRiftStage(stage: 0 | 1 | 2 | 3 | 4): void {
    this.warpTo('sea_caves', 760);
    this.state.mode = 'playing';
    this.state.riftStage = stage;
    this.state.glitchTimer = stage >= 2 ? 0.45 : 0;
    this.render();
  }

  public openTapePuzzle(): void {
    this.warpTo('breakwater_bunker', 1140);
    this.state.mode = 'tape_reel';
    this.state.tapePhase = 0.24;
    this.state.tapePhaseHoldSec = 0;
    this.startNode(228);
    this.render();
  }

  public triggerFlashback(active = true): void {
    this.state.mode = 'playing';
    this.state.toastTimer = 0;
    this.state.flashbackActive = active;
    this.state.flashbackMix = active ? 1 : 0;
    if (active) {
      if (this.state.location !== 'ferry_cove') {
        this.warpTo('ferry_cove', 480);
      }
      this.state.act = 'flashback';
      this.audio.playVhsRewind();
      this.startNode(50);
    } else {
      this.state.act = 'act3_vault';
    }
    this.render();
  }

  public triggerTimeLoop(): void {
    const s = this.state;
    const loc = WORLD_LOCATIONS[s.location];
    const trap = loc.timeLoopTrap;
    s.timeLoopCount++;
    s.loopCooldownSec = 1.8;
    s.glitchTimer = 0.72;
    s.walkTargetX = null;
    if (trap) {
      s.playerX = trap.resetX;
      s.tobyX = Math.max(loc.walkBounds.minX, trap.resetX - 85);
    }
    this.audio.playVhsRewind();
    this.startNode(s.timeLoopCount >= 2 ? 225 : (trap?.loopNodeId ?? 223));
    this.render();
  }

  public triggerPossession(active = true): void {
    this.warpTo('breakwater_bunker', 700);
    this.state.mode = 'playing';
    this.state.possessionActive = active;
    if (active) {
      this.startNode(237);
    }
    this.render();
  }

  public skipRock(): void {
    this.warpTo('ferry_cove', 980);
    this.state.mode = 'playing';
    const loc = WORLD_LOCATIONS.ferry_cove;
    this.state.flags[FLAGS.ROCK_SKIPPED] = true;
    this.state.skipRockState = {
      active: true,
      t: 0.2,
      startX: 1020,
      startY: sampleWalkY(loc, 1020) - 18,
      bounces: 0,
    };
    this.audio.playRockPlink(0);
    this.render();
  }

  public openEpilogueDesk(endingId: 1 | 2 | 3 = 3): void {
    const s = this.state;
    s.endingId = endingId;
    s.flags[FLAGS.THEO_RESCUED] = true;
    s.flags[FLAGS.NADIA_RESOLVED] = true;
    s.flags[FLAGS.TAPE_SYNCED] = true;
    s.flags[FLAGS.CALLUM_SAVED] = endingId === 3;
    s.flags[FLAGS.ENDING_RELEASE_ALL_SAVED] = endingId === 3;
    s.flags[FLAGS.ENDING_SACRIFICE_MAREN] = endingId === 2;
    s.flags[FLAGS.ENDING_BARGAIN_NADIA_LOST] = endingId === 1;
    s.mode = 'epilogue';
    s.epilogueCardIdx = 5;
    s.epilogueReflectionChoice = -1;
    s.activeNode = -1;
    s.speakingSpeaker = null;
    this.audio.stopDialogue();
    this.render();
  }

  private collectPhoto(photoId: number): void {
    if (!this.state.photosFound.includes(photoId)) {
      this.state.photosFound.push(photoId);
      if (this.state.photosFound.length >= PHOTOS.length) {
        this.unlockAchievement('ALL_SNAPSHOTS');
      }
    }
  }

  private unlockAchievement(id: string): void {
    if (!this.state.achievementsUnlocked[id]) {
      const entry = ACHIEVEMENTS.find((a) => a.id === id);
      this.state.achievementsUnlocked[id] = new Date().toLocaleDateString('en-US', {
        month: 'short',
        day: 'numeric',
        year: 'numeric',
      });
      if (entry) {
        this.showToast(`ACHIEVEMENT: ${entry.title}`);
      }
    }
  }

  private showToast(msg: string): void {
    this.state.toastText = msg;
    this.state.toastTimer = 2.6;
  }

  private activateMainMenu(idx: number): void {
    this.audio.playSfx('ui_select');
    const s = this.state;
    if (s.hasSaveProgress) {
      if (idx === 0) {
        this.restoreSavedCampaign();
        s.mode = 'playing';
      } else if (idx === 1) {
        this.beginNewCampaign(true);
      } else if (idx === 2) {
        s.returnMode = 'main_menu';
        s.mode = 'options';
        s.menuIdx = 0;
      } else {
        s.achievementsReturnMode = 'main_menu';
        s.mode = 'achievements';
      }
    } else {
      if (idx === 0) {
        this.beginNewCampaign(true);
      } else if (idx === 1) {
        s.returnMode = 'main_menu';
        s.mode = 'options';
        s.menuIdx = 0;
      } else {
        s.achievementsReturnMode = 'main_menu';
        s.mode = 'achievements';
      }
    }
  }

  private activatePauseMenu(idx: number): void {
    this.audio.playSfx('ui_select');
    const s = this.state;
    if (idx === 0) {
      s.mode = 'playing';
    } else if (idx === 1) {
      s.galleryCursor = 0;
      s.mode = 'pause_photos';
    } else if (idx === 2) {
      s.galleryCursor = 0;
      s.mode = 'pause_logs';
    } else if (idx === 3) {
      s.returnMode = 'pause_map';
      s.mode = 'options';
      s.menuIdx = 0;
    } else {
      s.mode = 'quit_confirm';
      s.menuIdx = 1;
    }
  }

  private beginNewCampaign(keepMeta: boolean): void {
    const savedLoop = keepMeta ? this.state.loopCount : 0;
    const savedAch = keepMeta ? { ...this.state.achievementsUnlocked } : {};
    const savedOpts = { ...this.state.options };
    this.state = this.createInitialState();
    this.state.loopCount = savedLoop;
    this.state.achievementsUnlocked = savedAch;
    this.state.options = savedOpts;
    this.state.hasSaveProgress = true;
    this.state.mode = 'playing';
    this.state.act = 'prologue';
    this.state.location = 'ferry_cove';
    this.state.playerX = 430;
    this.state.tobyX = 330;
    this.state.camCraneY = 90;
    this.state.objectivesActive.ARRIVE_COVE = true;
    this.startNode(0); // PROLOGUE_START
    this.saveState();
  }

  private cycleLanguage(): void {
    const order: GameState['options']['language'][] = ['ENGLISH', 'FRANCAIS', 'ESPANOL'];
    const i = order.indexOf(this.state.options.language);
    this.state.options.language = order[(i + 1) % order.length];
  }

  private saveState(): void {
    this.state.savingTimer = 1.6;
    const snap: SavedCampaignSnapshot = {
      hasSaveProgress: this.state.hasSaveProgress,
      loopCount: this.state.loopCount,
      location: this.state.location,
      playerX: this.state.playerX,
      tobyX: this.state.tobyX,
      camX: this.state.camX,
      act: this.state.act,
      flags: { ...this.state.flags },
      objectivesDone: { ...this.state.objectivesDone },
      objectivesActive: { ...this.state.objectivesActive },
      logsFound: [...this.state.logsFound],
      photosFound: [...this.state.photosFound],
      anomaliesFound: [...this.state.anomaliesFound],
      achievementsUnlocked: { ...this.state.achievementsUnlocked },
      affinity: [...this.state.affinity],
      options: { ...this.state.options },
    };
    this.savedCampaign = snap;
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(SAVE_STORAGE_KEY, JSON.stringify(snap));
      } catch {
        // ignore storage quota errors
      }
    }
  }

  private restoreSavedCampaign(): void {
    const snap = this.savedCampaign;
    if (!snap) {
      return;
    }
    const loc = WORLD_LOCATIONS[snap.location] ? snap.location : 'foghorn_plaza';
    this.state.location = loc;
    this.state.playerX = snap.playerX;
    this.state.tobyX = snap.tobyX ?? Math.max(WORLD_LOCATIONS[loc].walkBounds.minX, snap.playerX - 85);
    this.state.camX = snap.camX ?? Math.max(0, Math.min(WORLD_LOCATIONS[loc].worldWidth - STAGE_W, snap.playerX - STAGE_W * 0.5));
    this.state.act = snap.act ?? 'prologue';
    this.state.flags = { ...snap.flags };
    this.state.objectivesDone = { ...snap.objectivesDone };
    this.state.objectivesActive = { ...snap.objectivesActive };
    this.state.logsFound = [...snap.logsFound];
    this.state.photosFound = [...snap.photosFound];
    this.state.anomaliesFound = [...snap.anomaliesFound];
    this.state.affinity = [...snap.affinity];
    this.state.loopCount = snap.loopCount;
    this.state.camCraneY = 90;
    this.state.walkTargetX = null;
  }

  private loadSavedMeta(): void {
    if (typeof localStorage === 'undefined') {
      return;
    }
    try {
      const raw = localStorage.getItem(SAVE_STORAGE_KEY);
      if (!raw) {
        return;
      }
      const data = JSON.parse(raw) as Partial<SavedCampaignSnapshot>;
      if (data.options) {
        this.state.options = { ...this.state.options, ...data.options };
      }
      if (data.achievementsUnlocked) {
        this.state.achievementsUnlocked = { ...data.achievementsUnlocked };
      }
      if (typeof data.loopCount === 'number') {
        this.state.loopCount = data.loopCount;
      }
      if (data.hasSaveProgress) {
        this.state.hasSaveProgress = true;
        this.savedCampaign = {
          hasSaveProgress: true,
          loopCount: data.loopCount ?? 0,
          location: data.location ?? 'ferry_cove',
          playerX: data.playerX ?? 430,
          tobyX: data.tobyX ?? 345,
          camX: data.camX ?? 0,
          act: data.act ?? 'prologue',
          flags: data.flags ?? {},
          objectivesDone: data.objectivesDone ?? {},
          objectivesActive: data.objectivesActive ?? {},
          logsFound: data.logsFound ?? [],
          photosFound: data.photosFound ?? [],
          anomaliesFound: data.anomaliesFound ?? [],
          achievementsUnlocked: data.achievementsUnlocked ?? {},
          affinity: data.affinity ?? [0, 0, 0, 0],
          options: this.state.options,
        };
      }
    } catch {
      // ignore invalid saved json
    }
  }

  public render(): void {
    this.hits = [];
    const s = this.state;

    if (s.mode === 'epilogue') {
      drawEpilogueScreen(this.ctx, this.assets, s, this.hits, {
        onSelectCard: (idx) => {
          s.epilogueCardIdx = idx;
          this.audio.playSfx('ui_move');
        },
        onPickReflection: (idx) => this.pickEpilogueReflection(idx),
        onContinue: () => {
          this.audio.playSfx('ui_select');
          s.mode = 'loop_twist';
        },
      });
    } else if (s.mode === 'loop_twist') {
      drawLoopTwistScreen(this.ctx, s, this.hits, () => {
        this.audio.playSfx('ui_select');
        s.loopCount++;
        this.unlockAchievement('BREAK_THE_LOOP');
        this.beginNewCampaign(true);
      });
    } else {
      drawMultiPlaneWorld(this.worldCtx, this.assets, s, this.hoverHotspotId);
      this.postFx.renderTo(this.worldCanvas, this.ctx, computePostFxParams(s));

      switch (s.mode) {
        case 'title':
          drawTitleScreen(this.ctx, s, this.hits, this.hoverUiId, () => {
            this.audio.playSfx('ui_select');
            s.mode = 'main_menu';
            s.menuIdx = 0;
          });
          break;
        case 'main_menu':
          drawMainMenu(this.ctx, s, this.hits, (idx) => this.activateMainMenu(idx));
          break;
        case 'options':
          drawOptionsPanel(this.ctx, s, this.hits, {
            onAchievements: () => {
              this.audio.playSfx('ui_select');
              s.achievementsReturnMode = 'options';
              s.mode = 'achievements';
            },
            onToggleSubtitles: () => {
              this.audio.playSfx('ui_select');
              s.options.subtitles = !s.options.subtitles;
            },
            onCycleLang: () => {
              this.audio.playSfx('ui_select');
              this.cycleLanguage();
            },
            onSetVol: (which, pct) => {
              s.options[which] = pct;
              this.audio.setVolumes(s.options.musicVol, s.options.sfxVol, s.options.voVol);
              this.audio.playSfx('ui_move');
            },
            onSupport: () => {
              this.audio.playSfx('ui_select');
              s.supportOpen = true;
              s.mode = 'support';
            },
            onBack: () => {
              this.audio.playSfx('ui_back');
              this.saveState();
              s.mode = s.returnMode;
              s.menuIdx = 0;
            },
          });
          break;
        case 'support':
          drawSupportModal(this.ctx, s, this.hits, () => {
            this.audio.playSfx('ui_back');
            s.supportOpen = false;
            s.mode = 'options';
          });
          break;
        case 'achievements':
          drawAchievementsScreen(this.ctx, this.assets, s, this.hits, () => {
            this.audio.playSfx('ui_back');
            s.mode = s.achievementsReturnMode === 'options' ? 'options' : 'main_menu';
          });
          break;
        case 'playing':
          drawGameplayHud(this.ctx, s, this.hits, this.hoverUiId, {
            onPause: () => {
              this.audio.playSfx('ui_select');
              s.mode = 'pause_map';
              s.mapZoomed = false;
              s.menuIdx = 0;
            },
            onToggleRadio: () => {
              s.radioOpen = !s.radioOpen;
              this.audio.recordRadioToggle(s.radioOpen, s.radioFreqTenths);
              this.audio.playSfx(s.radioOpen ? 'ui_select' : 'ui_back');
            },
            onPickChoice: (idx) => {
              const n = findNode(s.activeNode);
              if (n) {
                this.pickDialogueChoice(n, idx);
              }
            },
            onSetFreq: (f) => {
              s.radioFreqTenths = f;
              this.audio.playSfx('ui_move');
            },
            onLockRadio: () => this.lockCurrentRadioFrequency(),
          });
          break;
        case 'tape_reel':
          drawTapeSyncPuzzle(
            this.ctx,
            s,
            this.hits,
            (phase) => this.scrubTapePhase(phase),
            () => this.completeTapeSync(),
            () => {
              this.audio.playSfx('ui_back');
              s.mode = 'playing';
            },
          );
          break;
        case 'pause_map':
          drawPauseMap(
            this.ctx,
            this.assets,
            s,
            this.hits,
            (idx) => this.activatePauseMenu(idx),
            () => {
              s.mapZoomed = !s.mapZoomed;
              this.audio.playSfx('ui_move');
            },
          );
          break;
        case 'pause_photos':
          drawPausePhotos(
            this.ctx,
            this.assets,
            s,
            this.hits,
            (idx) => {
              s.galleryCursor = idx;
              this.audio.playSfx('ui_move');
            },
            () => {
              this.audio.playSfx('ui_back');
              s.mode = 'pause_map';
            },
          );
          break;
        case 'pause_logs':
          drawPauseLogs(
            this.ctx,
            s,
            this.hits,
            (idx) => {
              s.galleryCursor = idx;
              this.audio.playSfx('ui_move');
            },
            () => {
              this.audio.playSfx('ui_back');
              s.mode = 'pause_map';
            },
          );
          break;
        case 'quit_confirm':
          drawPauseMap(this.ctx, this.assets, s, [], () => {}, () => {});
          drawQuitConfirmModal(
            this.ctx,
            s,
            this.hits,
            () => {
              this.audio.playSfx('ui_select');
              this.saveState();
              this.audio.stopDialogue();
              s.mode = 'main_menu';
              s.location = 'foghorn_plaza';
              s.camCraneY = 120;
              s.menuIdx = 0;
            },
            () => {
              this.audio.playSfx('ui_back');
              s.mode = 'pause_map';
              s.menuIdx = 4;
            },
          );
          break;
      }
    }

    if (s.savingTimer > 0) {
      drawSavingBadge(this.ctx, s.timeSec);
    }
  }
}
