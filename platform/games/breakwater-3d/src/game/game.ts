import * as THREE from 'three';
import { AudioEngine3D, type ZoneId as AudioZoneId } from '../engine/audio.js';
import { CameraRig } from '../engine/camera.js';
import { PostFx3D } from '../engine/postfx.js';
import { CharacterRig } from '../engine/rig.js';
import { World3D, sampleWorldTerrain } from '../engine/world3d.js';
import { InputManager3D, STAGE_H, STAGE_W } from './controls.js';
import { ANOMALIES, FIELD_LOGS, PHOTOS, findNode } from './story.js';
import {
  FLAGS,
  type ControlUsageState,
  type GameState3D,
  type InputState3D,
  type Interactable3D,
  type ProjectedUiAnchors,
  type ScreenMode3D,
  type SpeakerId,
} from './types.js';
import {
  HudRenderer3D,
  createUiAssetStore3D,
  findMatchingAnomaly3D,
  type HudCallbacks3D,
} from './ui.js';

const STORAGE_KEY = 'breakwater3d.save.v1';

interface PersistedSave3D {
  playerX: number;
  loopCount: number;
  radioFreqTenths: number;
  riftStage: 0 | 1 | 2 | 3 | 4;
  bunkerDoorOpen: boolean;
  endingId: 0 | 1 | 2 | 3;
  flags: Record<string, boolean>;
  objectivesDone: Record<string, boolean>;
  objectivesActive: Record<string, boolean>;
  logsFound: number[];
  photosFound: number[];
  anomaliesFound: number[];
  affinity: [number, number, number, number];
  options: GameState3D['options'];
}

export interface Breakwater3DDebugApi {
  ready: boolean;
  readonly postFxBackend: 'webgl2' | 'canvas2d';
  stepFrame: (dtSec?: number) => void;
  getState: () => GameState3D;
  setCamera: (opts?: { x?: number; craneLift?: number; zoomBias?: number; snap?: boolean }) => void;
  walkTo: (x: number) => void;
  teleport: (x: number) => void;
  openRadio: (open?: boolean) => void;
  tuneFreq: (freqTenths: number) => void;
  pickChoice: (idx: 0 | 1 | 2) => void;
  triggerInteract: (id?: string) => boolean;
  triggerNode: (nodeId: number) => void;
  triggerFlashback: () => void;
  openTapePuzzle: () => void;
  openEpilogueDesk: (endingId?: 1 | 2 | 3) => void;
  getAudioEvents: () => ReturnType<AudioEngine3D['getAudioEvents']>;
  clearAudioEvents: () => void;
}

declare global {
  interface Window {
    __BREAKWATER3D__?: Breakwater3DDebugApi;
  }
}

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

export class Breakwater3DGame {
  private readonly world: World3D;
  private readonly cameraRig: CameraRig;
  private readonly postfx: PostFx3D;
  private readonly audio: AudioEngine3D;
  private readonly input: InputManager3D;
  private readonly hud: HudRenderer3D;

  private readonly marenRig: CharacterRig;
  private readonly tobyRig: CharacterRig;
  private readonly nadiaRig: CharacterRig;
  private readonly irisRig: CharacterRig;
  private readonly theoRig: CharacterRig;
  private readonly callumRig: CharacterRig;

  private readonly state: GameState3D;
  private readonly usage: ControlUsageState = {
    usedWalk: false,
    usedInteract: false,
    usedRadio: false,
    usedChoice: false,
    fadeProgress: 0,
  };

  private rafId = 0;
  private lastPerfMs = 0;
  private started = false;
  private disposed = false;

  private pendingInteractId: string | null = null;
  private hoveredInteractable: Interactable3D | null = null;
  private nearestInteractable: Interactable3D | null = null;
  private groundCursorWorld: THREE.Vector3 | null = null;
  private manualCameraOverride: { x?: number; zoomBias?: number } | null = null;
  private marenInteractPulse = 0;

  private readonly hudCallbacks: HudCallbacks3D;

  constructor(worldCanvas: HTMLCanvasElement, hudCanvas: HTMLCanvasElement) {
    this.world = new World3D();
    this.cameraRig = new CameraRig(STAGE_W / STAGE_H);
    this.postfx = new PostFx3D(worldCanvas, this.world.scene, this.cameraRig.camera);
    this.audio = new AudioEngine3D();
    this.input = new InputManager3D(hudCanvas);
    this.hud = new HudRenderer3D(hudCanvas, createUiAssetStore3D());

    this.marenRig = new CharacterRig('Maren');
    this.tobyRig = new CharacterRig('Toby');
    this.nadiaRig = new CharacterRig('Nadia');
    this.irisRig = new CharacterRig('Iris');
    this.theoRig = new CharacterRig('Theo');
    this.callumRig = new CharacterRig('Callum');

    this.world.scene.add(
      this.marenRig.root,
      this.tobyRig.root,
      this.nadiaRig.root,
      this.irisRig.root,
      this.theoRig.root,
      this.callumRig.root,
    );

    const saved = this.loadSave();
    this.state = this.createInitialState(saved);
    this.applySavedEnvironmentState();

    this.hudCallbacks = {
      onStartFromTitle: () => {
        this.audio.unlock();
        this.audio.playSfx('ui_select');
        this.state.mode = 'main_menu';
        this.state.menuIdx = 0;
      },
      onMenuSelect: (idx) => this.activateMainMenuItem(idx),
      onPickChoice: (idx) => this.pickChoice(idx),
      onSetRadioFreq: (freqTenths) => this.setRadioFrequency(freqTenths),
      onToggleRadio: () => this.toggleRadio(),
      onInteractClick: (id) => {
        const item = this.world.interactables.find((i) => i.id === id);
        if (!item) return;
        this.activateOrApproachInteractable(item);
      },
      onTogglePauseMap: () => this.togglePauseMap(),
      onPauseMenuAction: (idx) => this.activatePauseMenuItem(idx),
      onToggleMapZoom: () => {
        this.audio.playSfx('ui_move');
        this.state.mapZoomed = !this.state.mapZoomed;
      },
      onSelectGalleryItem: (idx) => {
        this.audio.playSfx('ui_move');
        this.state.galleryCursor = idx;
      },
      onBack: () => this.handleBackAction(),
      onSetTapePhase: (phase) => {
        this.state.tapePhase = clamp(phase, 0, 1);
      },
      onToggleSubtitles: () => {
        this.audio.playSfx('ui_select');
        this.state.options.subtitles = !this.state.options.subtitles;
        this.saveProgress();
      },
      onSetVolume: (kind, val) => {
        const clamped = clamp(Math.round(val), 0, 100);
        if (kind === 'music') this.state.options.musicVol = clamped;
        else if (kind === 'sfx') this.state.options.sfxVol = clamped;
        else this.state.options.voVol = clamped;
        this.audio.setVolumes(
          this.state.options.musicVol,
          this.state.options.sfxVol,
          this.state.options.voVol,
        );
        this.saveProgress();
      },
      onSelectEpilogueCard: (idx) => {
        this.audio.playSfx('ui_move');
        this.state.epilogueCardIdx = idx;
      },
      onFinishEpilogue: () => {
        this.audio.playSfx('ui_select');
        this.state.mode = 'loop_twist';
      },
      onBeginNewLoop: () => {
        this.audio.playSfx('ui_select');
        this.startNewPlaythrough(this.state.loopCount + 1);
      },
    };

    const startTerrain = sampleWorldTerrain(this.state.playerX);
    this.cameraRig.snapTo(
      startTerrain.x,
      startTerrain.y,
      startTerrain.z,
      this.state.craneLift,
    );

    this.installDebugApi();
  }

  private createInitialState(saved: PersistedSave3D | null): GameState3D {
    const startX = -19.5;
    const t = sampleWorldTerrain(startX);
    return {
      tick: 0,
      timeSec: 0,
      mode: 'title',
      returnMode: 'main_menu',
      playerX: startX,
      playerZ: t.z,
      playerY: t.y,
      playerFacing: 1,
      walkTargetX: null,
      tobyX: -14.5,
      tobyZ: sampleWorldTerrain(-14.5).z,
      surface: t.surface,
      zone: t.zone,
      craneLift: 1.0,
      zoomBias: 0,
      shake: 0,
      vhsIntensity: 0,
      caStrength: 0,
      flashbackMix: 0,
      possessionMix: 0,
      vignette: 0.25,
      menuIdx: 0,
      galleryCursor: 0,
      mapZoomed: false,
      activeNode: -1,
      nodeElapsed: 0,
      nodeDuration: 0,
      choiceCursor: 0,
      radioOpen: false,
      radioFreqTenths: saved?.radioFreqTenths ?? 893,
      radioProximity: 0,
      radioLocked: false,
      radioLockHoldSec: 0,
      riftStage: 0,
      bunkerDoorOpen: false,
      tapePhase: 0.22,
      tapeSyncHold: 0,
      timeLoopCount: 0,
      loopCooldownSec: 0,
      prologueDelaySec: 1.5,
      prologueTriggered: false,
      toastText: '',
      toastTimer: 0,
      hasSaveProgress: Boolean(saved),
      loopCount: saved?.loopCount ?? 0,
      endingId: 0,
      epilogueCardIdx: 0,
      flags: {},
      objectivesDone: {},
      objectivesActive: { MEET_TOBY: true },
      logsFound: [0],
      photosFound: [0],
      anomaliesFound: [],
      affinity: [0, 0, 0, 0],
      options: saved?.options ?? {
        subtitles: true,
        musicVol: 75,
        sfxVol: 80,
        voVol: 90,
      },
      hoveredInteractableId: null,
      nearestInteractableId: null,
      speakingSpeaker: null,
    };
  }

  private applySavedEnvironmentState(): void {
    this.world.setBonfireLit(Boolean(this.state.flags[FLAGS.BONFIRE_LIT]));
    this.world.setRiftStage(this.state.riftStage);
    this.world.setBunkerDoorOpen(this.state.bunkerDoorOpen);
    this.world.setLoopAnomalyActive(!this.state.flags[FLAGS.VIADUCT_LOOP_BROKEN]);
    this.audio.setVolumes(
      this.state.options.musicVol,
      this.state.options.sfxVol,
      this.state.options.voVol,
    );
  }

  public start(): void {
    if (this.started || this.disposed) return;
    this.started = true;
    this.input.attach();
    this.postfx.resize(STAGE_W, STAGE_H);
    this.lastPerfMs = performance.now();

    const tickLoop = (nowMs: number): void => {
      if (this.disposed) return;
      const dt = Math.min(0.05, Math.max(0.001, (nowMs - this.lastPerfMs) / 1000));
      this.lastPerfMs = nowMs;
      this.stepFrame(dt);
      this.rafId = requestAnimationFrame(tickLoop);
    };
    this.rafId = requestAnimationFrame(tickLoop);
  }

  public dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    cancelAnimationFrame(this.rafId);
    this.input.detach();
    this.marenRig.dispose();
    this.tobyRig.dispose();
    this.nadiaRig.dispose();
    this.irisRig.dispose();
    this.theoRig.dispose();
    this.callumRig.dispose();
    this.world.dispose();
    this.postfx.dispose();
    if (window.__BREAKWATER3D__) {
      window.__BREAKWATER3D__.ready = false;
    }
  }

  public stepFrame(dtSec = 1 / 60): void {
    if (this.disposed) return;
    const dt = clamp(dtSec, 0.001, 0.1);
    this.state.tick += 1;
    this.state.timeSec += dt;
    this.audio.setSimTime(this.state.timeSec);

    if (this.state.toastTimer > 0) {
      this.state.toastTimer = Math.max(0, this.state.toastTimer - dt);
    }
    if (this.state.loopCooldownSec > 0) {
      this.state.loopCooldownSec = Math.max(0, this.state.loopCooldownSec - dt);
    }
    this.marenInteractPulse = Math.max(0, this.marenInteractPulse - dt * 2.5);

    // 1. Raycast 3D world under pointer in playing mode
    if (this.state.mode === 'playing') {
      const pick = this.input.pickWorld(
        this.cameraRig.camera,
        this.world.interactables,
        this.world.walkableMeshes,
      );
      this.hoveredInteractable = pick.hoveredInteractable;
      if (pick.groundPoint && this.state.walkTargetX === null) {
        this.groundCursorWorld = new THREE.Vector3(
          pick.groundPoint.x,
          pick.groundPoint.y,
          pick.groundPoint.z,
        );
      }
      this.updateNearestInteractable();
      const highlight = this.hoveredInteractable ?? this.nearestInteractable;
      this.state.hoveredInteractableId = this.hoveredInteractable?.id ?? null;
      this.state.nearestInteractableId = this.nearestInteractable?.id ?? null;
      this.world.setHoverInteractable(highlight?.id ?? null);
    } else {
      this.hoveredInteractable = null;
      this.nearestInteractable = null;
      this.state.hoveredInteractableId = null;
      this.state.nearestInteractableId = null;
      this.world.setHoverInteractable(null);
    }

    // 2. Sample input & handle state transitions
    const inp = this.input.sampleFrame(this.state.radioOpen && this.state.mode === 'playing');
    this.handleModeInput(inp, dt);

    // 3. Update simulation, NPCs, dialogue, radio, and postfx
    let marenVx = 0;
    if (this.state.mode === 'playing') {
      marenVx = this.updatePlayingSimulation(inp, dt);
    } else if (this.state.mode === 'tape_reel') {
      this.updateTapeReelSimulation(inp, dt);
    } else if (this.state.mode === 'epilogue') {
      this.updateActiveNodeTimer(dt);
    }

    // Smooth camera crane lift when entering gameplay from title/menu
    const targetCrane = this.state.mode === 'title' || this.state.mode === 'main_menu' ? 1.0 : 0.0;
    this.state.craneLift += (targetCrane - this.state.craneLift) * Math.min(1, dt * 2.4);

    // Post-FX decay & blending
    this.state.vhsIntensity = Math.max(0, this.state.vhsIntensity - dt * 1.4);
    this.state.shake = Math.max(0, this.state.shake - dt * 1.8);
    const activeNode = this.state.activeNode >= 0 ? findNode(this.state.activeNode) : undefined;
    const targetFlash = activeNode?.flashback ? 1.0 : 0.0;
    const targetPoss =
      activeNode?.possession ||
      (this.state.flags[FLAGS.BUNKER_POSSESSED] && !this.state.flags[FLAGS.TAPE_SYNCED])
        ? 0.85
        : 0.0;
    this.state.flashbackMix += (targetFlash - this.state.flashbackMix) * Math.min(1, dt * 3.0);
    this.state.possessionMix += (targetPoss - this.state.possessionMix) * Math.min(1, dt * 3.2);

    const glitchTarget =
      activeNode?.glitch || (this.state.radioOpen && this.state.radioProximity > 0.4)
        ? 0.018 + this.state.radioProximity * 0.038
        : 0.004;
    this.state.caStrength += (glitchTarget - this.state.caStrength) * Math.min(1, dt * 4.5);

    // 4. Update all 3D character rigs along terrain
    const marenTerrain = sampleWorldTerrain(this.state.playerX);
    this.state.playerY = marenTerrain.y;
    this.state.playerZ = marenTerrain.z;
    this.state.surface = marenTerrain.surface;
    this.state.zone = marenTerrain.zone;

    const speakingSpeaker = activeNode?.speaker ?? null;
    this.state.speakingSpeaker = speakingSpeaker;

    this.marenRig.setWorldPos(this.state.playerX, marenTerrain.y, marenTerrain.z);
    const marenRes = this.marenRig.update({
      dt,
      vx: marenVx,
      facing: this.state.playerFacing,
      lookTarget: this.nearestInteractable?.worldPos ?? null,
      speaking: speakingSpeaker === 'Maren',
      holdingRadio: this.state.radioOpen,
      interacting: this.marenInteractPulse > 0,
      radioFreqNorm: (this.state.radioFreqTenths - 880) / 200,
      surface: marenTerrain.surface,
    });
    if (marenRes.footstepTriggered && this.state.mode === 'playing') {
      this.audio.playFootstep(marenRes.surface);
    }

    this.updateCompanionRigs(dt, speakingSpeaker);

    // 5. Update World3D, Audio zone, and CameraRig
    this.world.update(
      dt,
      this.state.timeSec,
      this.state.playerX,
      this.state.radioOpen,
      this.state.radioFreqTenths,
      this.state.possessionMix,
      this.state.flashbackMix,
    );

    const audioZone = this.resolveAudioZone();
    this.audio.updateZone(audioZone, this.state.timeSec);
    this.audio.updateRadio(
      this.state.radioOpen && this.state.mode === 'playing',
      this.state.radioFreqTenths,
      this.state.radioProximity,
      this.state.radioLocked,
    );

    const camX = this.manualCameraOverride?.x ?? marenTerrain.x;
    const camTerrain = sampleWorldTerrain(camX);
    this.cameraRig.update(dt, {
      x: camTerrain.x,
      y: camTerrain.y,
      z: camTerrain.z,
      facing: this.state.playerFacing,
      camTargetY: camTerrain.camTargetY,
      camDist: camTerrain.camDist,
      zoomBias: this.manualCameraOverride?.zoomBias ?? this.state.zoomBias,
      shake: this.state.shake,
      craneLift: this.state.craneLift,
    });

    // 6. Render WebGL2 World + PostFX onto #world-canvas
    this.postfx.render({
      timeSec: this.state.timeSec,
      caStrength: this.state.caStrength,
      vhsIntensity: this.state.vhsIntensity,
      flashbackMix: this.state.flashbackMix,
      possessionMix: this.state.possessionMix,
      vignette: this.state.vignette,
    });

    // 7. Project 3D head, interactable, and ground marker to 1280x720 HUD
    const activeInteractable = this.hoveredInteractable ?? this.nearestInteractable;
    const anchors: ProjectedUiAnchors = {
      headScreen: this.cameraRig.projectToScreen(marenRes.headWorldPos, STAGE_W, STAGE_H),
      interactScreen: activeInteractable
        ? this.cameraRig.projectToScreen(
            activeInteractable.worldPos.clone().add(new THREE.Vector3(0, 1.35, 0)),
            STAGE_W,
            STAGE_H,
          )
        : null,
      groundCursorScreen: this.groundCursorWorld
        ? this.cameraRig.projectToScreen(this.groundCursorWorld, STAGE_W, STAGE_H)
        : null,
    };

    const usedCount =
      (this.usage.usedWalk ? 1 : 0) +
      (this.usage.usedInteract ? 1 : 0) +
      (this.usage.usedRadio ? 1 : 0) +
      (this.usage.usedChoice ? 1 : 0);
    const targetFade = usedCount / 4;
    this.usage.fadeProgress += (targetFade - this.usage.fadeProgress) * Math.min(1, dt * 1.5);

    this.hud.render(
      this.state,
      anchors,
      this.usage,
      activeInteractable,
      inp.mouseX,
      inp.mouseY,
      this.hudCallbacks,
    );
  }

  private resolveAudioZone(): AudioZoneId {
    if (this.state.mode === 'epilogue' || this.state.mode === 'loop_twist') {
      return 'epilogue';
    }
    if (this.state.flashbackMix > 0.35) {
      return 'flashback';
    }
    if (this.state.zone === 'viaduct_bunker') {
      return 'relay_viaduct';
    }
    return this.state.zone;
  }

  private enforceMinSpacing(
    rawX: number,
    occupiedXs: number[],
    minGap = 1.9,
    minBound = -22.5,
    maxBound = 86.8,
  ): number {
    let x = clamp(rawX, minBound, maxBound);
    for (let pass = 0; pass < 3; pass++) {
      for (const ox of occupiedXs) {
        const diff = x - ox;
        if (Math.abs(diff) < minGap) {
          const dir = diff === 0 ? (x >= 40 ? -1 : 1) : Math.sign(diff);
          let candidate = ox + dir * minGap;
          if (candidate < minBound || candidate > maxBound) {
            candidate = ox - dir * minGap;
          }
          x = clamp(candidate, minBound, maxBound);
        }
      }
    }
    return x;
  }

  private updateCompanionRigs(dt: number, speakingSpeaker: SpeakerId | null): void {
    const occupied: number[] = [this.state.playerX];

    // Toby follows Maren across ferry_cove -> sea_caves / viaduct with >= 1.9m separation
    const rawTobyTarget = this.state.flags[FLAGS.PROLOGUE_DONE]
      ? this.state.playerX - this.state.playerFacing * 2.35
      : -14.5;
    const desiredTobyX = this.enforceMinSpacing(rawTobyTarget, occupied, 2.0, -22.5, 86.2);
    const tobyDx = desiredTobyX - this.state.tobyX;
    let tobyVx = 0;
    if (Math.abs(tobyDx) > 0.22) {
      const spd = Math.min(Math.abs(tobyDx) * 2.6, 4.4);
      tobyVx = Math.sign(tobyDx) * spd;
      this.state.tobyX += tobyVx * dt;
    }
    this.state.tobyX = this.enforceMinSpacing(this.state.tobyX, occupied, 1.85, -22.5, 86.2);
    occupied.push(this.state.tobyX);
    const tobyT = sampleWorldTerrain(this.state.tobyX);
    this.state.tobyZ = tobyT.z - 0.32;
    this.tobyRig.setWorldPos(this.state.tobyX, tobyT.y, this.state.tobyZ);
    this.tobyRig.update({
      dt,
      vx: tobyVx,
      facing: this.state.playerX >= this.state.tobyX ? 1 : -1,
      lookTarget: this.marenRig.root.position,
      speaking: speakingSpeaker === 'Toby',
      holdingRadio: false,
      surface: tobyT.surface,
    });

    // Nadia: bonfire beach -> viaduct/bunker once rift opened
    const rawNadiaX = this.state.flags[FLAGS.RIFT_OPENED] ? 75.5 : 12.2;
    const nadiaX = this.enforceMinSpacing(rawNadiaX, occupied, 1.9);
    occupied.push(nadiaX);
    const nadiaT = sampleWorldTerrain(nadiaX);
    this.nadiaRig.root.visible = !this.state.flags[FLAGS.ENDING_BARGAIN_NADIA_LOST];
    this.nadiaRig.setWorldPos(nadiaX, nadiaT.y, nadiaT.z + 0.28);
    this.nadiaRig.update({
      dt,
      vx: 0,
      facing: this.state.playerX >= nadiaX ? 1 : -1,
      speaking: speakingSpeaker === 'Nadia',
      holdingRadio: false,
      sitting: !this.state.flags[FLAGS.RIFT_OPENED],
      surface: nadiaT.surface,
    });

    // Iris at bonfire beach -> bunker interior (right of Clara's tape console so VU meters stay unobstructed)
    const rawIrisX = this.state.flags[FLAGS.DOOR_OPENED] ? 83.95 : 7.8;
    const irisX = this.enforceMinSpacing(rawIrisX, occupied, 1.9);
    occupied.push(irisX);
    const irisT = sampleWorldTerrain(irisX);
    this.irisRig.setWorldPos(irisX, irisT.y, irisT.z - 0.26);
    this.irisRig.update({
      dt,
      vx: 0,
      facing: this.state.playerX >= irisX ? 1 : -1,
      speaking: speakingSpeaker === 'Iris',
      holdingRadio: false,
      sitting: !this.state.flags[FLAGS.DOOR_OPENED],
      surface: irisT.surface,
    });

    // Theo by red signal tower (`x = 86.0`)
    const theoX = this.enforceMinSpacing(86.0, occupied, 1.9);
    occupied.push(theoX);
    const theoT = sampleWorldTerrain(theoX);
    this.theoRig.setWorldPos(theoX, theoT.y, theoT.z + 0.32);
    this.theoRig.update({
      dt,
      vx: 0,
      facing: -1,
      speaking: speakingSpeaker === 'Theo',
      holdingRadio: false,
      surface: theoT.surface,
    });

    // Callum only appears during golden harbor flashback
    const showCallum = this.state.flashbackMix > 0.06;
    this.callumRig.root.visible = showCallum;
    if (showCallum) {
      const calX = this.enforceMinSpacing(this.state.playerX + 2.5, occupied, 2.0);
      const calT = sampleWorldTerrain(calX);
      this.callumRig.setWorldPos(calX, calT.y, calT.z + 0.22);
      this.callumRig.update({
        dt,
        vx: 0,
        facing: -1,
        speaking: speakingSpeaker === 'Callum',
        holdingRadio: false,
        surface: calT.surface,
      });
    }
  }

  private handleModeInput(inp: InputState3D, _dt: number): void {
    // Check HUD hits on click first
    if (inp.mouseClicked) {
      this.audio.unlock();
      for (let i = this.hud.hits.length - 1; i >= 0; i--) {
        const h = this.hud.hits[i];
        if (
          inp.mouseX >= h.x &&
          inp.mouseX <= h.x + h.w &&
          inp.mouseY >= h.y &&
          inp.mouseY <= h.y + h.h
        ) {
          h.action();
          return;
        }
      }
    }

    if (this.state.mode === 'title') {
      if (inp.interactJust) {
        this.hudCallbacks.onStartFromTitle();
      }
      return;
    }

    if (this.state.mode === 'main_menu') {
      const count = this.state.hasSaveProgress ? 5 : 4;
      if (inp.upJust) {
        this.audio.playSfx('ui_move');
        this.state.menuIdx = (this.state.menuIdx - 1 + count) % count;
      }
      if (inp.downJust) {
        this.audio.playSfx('ui_move');
        this.state.menuIdx = (this.state.menuIdx + 1) % count;
      }
      if (inp.interactJust) {
        this.activateMainMenuItem(this.state.menuIdx);
      }
      if (inp.backJust) {
        this.audio.playSfx('ui_back');
        this.state.mode = 'title';
      }
      return;
    }

    if (this.state.mode === 'pause_map') {
      if (inp.backJust) {
        this.audio.playSfx('ui_back');
        this.state.mode = 'playing';
        return;
      }
      if (!this.state.mapZoomed) {
        if (inp.upJust) {
          this.audio.playSfx('ui_move');
          this.state.menuIdx = (this.state.menuIdx - 1 + 5) % 5;
        }
        if (inp.downJust) {
          this.audio.playSfx('ui_move');
          this.state.menuIdx = (this.state.menuIdx + 1) % 5;
        }
        if (inp.interactJust) {
          this.activatePauseMenuItem(this.state.menuIdx);
        }
      }
      return;
    }

    if (this.state.mode === 'pause_photos' || this.state.mode === 'pause_logs') {
      const maxLen = this.state.mode === 'pause_photos' ? PHOTOS.length : FIELD_LOGS.length;
      if (inp.upJust || inp.leftJust) {
        this.audio.playSfx('ui_move');
        this.state.galleryCursor = (this.state.galleryCursor - 1 + maxLen) % maxLen;
      }
      if (inp.downJust || inp.rightJust) {
        this.audio.playSfx('ui_move');
        this.state.galleryCursor = (this.state.galleryCursor + 1) % maxLen;
      }
      if (inp.backJust || inp.interactJust) {
        this.handleBackAction();
      }
      return;
    }

    if (this.state.mode === 'options' || this.state.mode === 'tape_reel') {
      if (inp.backJust) {
        this.handleBackAction();
      }
      return;
    }

    if (this.state.mode === 'epilogue') {
      const cards = 6;
      if (inp.leftJust) this.state.epilogueCardIdx = (this.state.epilogueCardIdx - 1 + cards) % cards;
      if (inp.rightJust) this.state.epilogueCardIdx = (this.state.epilogueCardIdx + 1) % cards;
      if (inp.choiceKey !== -1) this.pickChoice(inp.choiceKey);
      return;
    }

    if (this.state.mode === 'loop_twist') {
      if (inp.interactJust) this.hudCallbacks.onBeginNewLoop();
      if (inp.backJust) this.handleBackAction();
      return;
    }

    // Playing mode global actions (when HUD hit didn't intercept click)
    if (this.state.mode === 'playing') {
      if (inp.backJust) {
        this.togglePauseMap();
        return;
      }
      if (inp.radioJust) {
        this.toggleRadio();
        return;
      }
      const activeNode = this.state.activeNode >= 0 ? findNode(this.state.activeNode) : undefined;
      if (activeNode?.choices && !this.state.radioOpen) {
        if (inp.choiceKey !== -1) {
          this.pickChoice(inp.choiceKey);
          return;
        }
        if (inp.upJust) {
          this.audio.playSfx('ui_move');
          this.state.choiceCursor = ((this.state.choiceCursor + 2) % 3) as 0 | 1 | 2;
        }
        if (inp.downJust) {
          this.audio.playSfx('ui_move');
          this.state.choiceCursor = ((this.state.choiceCursor + 1) % 3) as 0 | 1 | 2;
        }
      }

      if (inp.interactJust) {
        if (activeNode?.choices && !this.state.radioOpen) {
          this.pickChoice(this.state.choiceCursor);
          return;
        }
        const target = this.hoveredInteractable ?? this.nearestInteractable;
        if (target) {
          this.activateOrApproachInteractable(target);
          return;
        }
        if (activeNode) {
          this.finishCurrentNode(activeNode.nextOrSilence);
          return;
        }
      }

      // Click on 3D world when not hitting a HUD element
      if (inp.mouseClicked) {
        if (this.hoveredInteractable) {
          this.activateOrApproachInteractable(this.hoveredInteractable);
          return;
        }
        const pick = this.input.pickWorld(
          this.cameraRig.camera,
          this.world.interactables,
          this.world.walkableMeshes,
        );
        if (pick.groundPoint) {
          const maxWalkX = this.state.bunkerDoorOpen ? 87.2 : 80.1;
          const tx = clamp(pick.groundPoint.x, -23.5, maxWalkX);
          this.state.walkTargetX = tx;
          this.pendingInteractId = null;
          this.groundCursorWorld = new THREE.Vector3(
            tx,
            sampleWorldTerrain(tx).y + 0.04,
            sampleWorldTerrain(tx).z,
          );
          this.usage.usedWalk = true;
        }
      }
    }
  }

  private updatePlayingSimulation(inp: InputState3D, dt: number): number {
    // 1. Prologue auto-trigger after initial 1.5s scenic Pier hold
    if (!this.state.prologueTriggered && !this.state.flags[FLAGS.PROLOGUE_DONE]) {
      this.state.prologueDelaySec = Math.max(0, this.state.prologueDelaySec - dt);
      if (this.state.prologueDelaySec <= 0) {
        this.state.prologueTriggered = true;
        this.startNode(0);
      }
    }

    // 2. Active dialogue node progression
    this.updateActiveNodeTimer(dt);

    // 3. Player walking (keyboard overrides click-to-walk target)
    const maxWalkX = this.state.bunkerDoorOpen ? 87.2 : 80.1;
    let vx = 0;
    if (inp.walkAxis !== 0) {
      this.state.walkTargetX = null;
      this.pendingInteractId = null;
      const speed = inp.sprint ? 6.4 : 3.9;
      vx = inp.walkAxis * speed;
      this.state.playerFacing = inp.walkAxis;
      this.state.playerX = clamp(this.state.playerX + vx * dt, -23.5, maxWalkX);
      this.usage.usedWalk = true;
    } else if (this.state.walkTargetX !== null) {
      const dx = this.state.walkTargetX - this.state.playerX;
      if (Math.abs(dx) <= 0.2) {
        this.state.walkTargetX = null;
        if (this.pendingInteractId) {
          const id = this.pendingInteractId;
          this.pendingInteractId = null;
          const item = this.world.interactables.find((i) => i.id === id);
          if (item) this.executeInteractable(item);
        }
      } else {
        const dir = dx > 0 ? 1 : -1;
        this.state.playerFacing = dir;
        vx = dir * 4.2;
        this.state.playerX = clamp(this.state.playerX + vx * dt, -23.5, maxWalkX);
      }
    }

    // 4. Sea Cave 0->1->2->3 progressive rift sync (`96.4 MHz` / RIFT_OPENED locks stage 3 emerald plasma)
    let desiredRiftStage: 0 | 1 | 2 | 3 = this.state.riftStage === 4 ? 3 : this.state.riftStage;
    if (
      this.state.flags[FLAGS.RIFT_OPENED] ||
      (this.state.zone === 'sea_caves' &&
        this.state.radioOpen &&
        Math.abs(this.state.radioFreqTenths - 964) <= 3)
    ) {
      desiredRiftStage = 3;
    } else if (this.state.flags[FLAGS.RIFT_STAGE_2] && desiredRiftStage < 2) {
      desiredRiftStage = 2;
    } else if (this.state.playerX >= 44 && desiredRiftStage === 0) {
      desiredRiftStage = 1;
    }
    if (desiredRiftStage !== this.state.riftStage) {
      this.state.riftStage = desiredRiftStage;
      this.world.setRiftStage(desiredRiftStage);
    }

    // 5. Spatial VHS time-loop trap across Viaduct (`x >= 72.5`)
    if (
      this.state.playerX >= 72.5 &&
      !this.state.flags[FLAGS.VIADUCT_LOOP_BROKEN] &&
      this.state.loopCooldownSec <= 0
    ) {
      if (this.state.radioOpen && Math.abs(this.state.radioFreqTenths - 989) <= 4) {
        this.breakViaductLoop();
      } else {
        this.triggerViaductRewind();
      }
    }

    // 6. Radio tuning via Q/E, wheel, or horizontal drag while walking
    if (this.state.radioOpen) {
      let stepFreq = 0;
      if (inp.tuneDelta !== 0) {
        stepFreq += inp.tuneDelta * dt * 28;
      }
      if (inp.wheelDelta !== 0) {
        stepFreq += Math.sign(inp.wheelDelta) * 2;
      }
      const dragX = this.input.consumeDragDeltaX();
      if (Math.abs(dragX) > 0.5 && inp.mouseY < STAGE_H * 0.55) {
        stepFreq -= dragX * 0.14;
      }
      if (stepFreq !== 0) {
        this.setRadioFrequency(this.state.radioFreqTenths + stepFreq);
      }
      this.updateRadioSignalLock(dt);
    } else {
      this.input.consumeDragDeltaX();
      this.state.radioProximity = 0;
      this.state.radioLocked = false;
      this.state.radioLockHoldSec = 0;
    }

    return vx;
  }

  private updateRadioSignalLock(dt: number): void {
    const zone = this.state.zone;
    let nearestDist = 999;
    for (const a of ANOMALIES) {
      if (a.zone === zone && (!a.ngPlusOnly || this.state.loopCount >= 1)) {
        nearestDist = Math.min(nearestDist, Math.abs(a.freqTenths - this.state.radioFreqTenths));
      }
    }
    const prox = nearestDist > 18 ? 0 : clamp(1 - nearestDist / 18, 0, 1);
    this.state.radioProximity = prox;

    const matched = findMatchingAnomaly3D(this.state);
    if (!matched) {
      this.state.radioLocked = false;
      this.state.radioLockHoldSec = 0;
      return;
    }

    this.state.radioLocked = true;
    this.state.radioLockHoldSec += dt;
    if (this.state.radioLockHoldSec < 0.45) return;

    // Unlock anomaly once
    if (!this.state.anomaliesFound.includes(matched.id)) {
      this.state.anomaliesFound.push(matched.id);
      this.audio.playSfx('radio_lock');
      this.unlockNextLogForZone(matched.zone);
      this.showToast(`${(matched.freqTenths / 10).toFixed(1)} MHz — ${matched.title.toUpperCase()}`);
      this.saveProgress();
    }

    // Specific story signal locks
    if (matched.freqTenths === 942 && !this.state.flags[FLAGS.RIFT_STAGE_2]) {
      this.state.flags[FLAGS.RIFT_STAGE_2] = true;
      this.state.riftStage = 2;
      this.world.setRiftStage(2);
      this.audio.playSfx('rift_tear');
      this.startNode(21);
    } else if (
      matched.freqTenths === 964 &&
      this.state.flags[FLAGS.RIFT_STAGE_2] &&
      !this.state.flags[FLAGS.RIFT_OPENED] &&
      (this.state.activeNode < 0 || this.state.activeNode === 20 || this.state.activeNode === 21)
    ) {
      this.state.riftStage = 3;
      this.world.setRiftStage(3);
      this.audio.playSfx('rift_tear');
      this.startNode(22);
    } else if (matched.freqTenths === 989 && !this.state.flags[FLAGS.VIADUCT_LOOP_BROKEN]) {
      this.breakViaductLoop();
    } else if (
      matched.freqTenths === 927 &&
      this.state.flags[FLAGS.TAPE_SYNCED] &&
      !this.state.flags[FLAGS.THEO_RESCUED] &&
      this.state.activeNode < 0
    ) {
      this.startNode(42);
    } else if (
      matched.freqTenths === 1023 &&
      this.state.flags[FLAGS.THEO_RESCUED] &&
      this.state.endingId === 0 &&
      this.state.activeNode < 0
    ) {
      this.startNode(60);
    } else if (
      matched.freqTenths === 1047 &&
      this.state.loopCount >= 1 &&
      !this.state.flags[FLAGS.LOOP_WARNED_SELF] &&
      this.state.activeNode < 0
    ) {
      this.startNode(72);
    }
  }

  private breakViaductLoop(): void {
    this.state.flags[FLAGS.VIADUCT_LOOP_BROKEN] = true;
    this.world.setLoopAnomalyActive(false);
    this.audio.playSfx('radio_lock');
    this.showToast('98.9 MHz — VIADUCT LOOP SHATTERED');
    this.startNode(31);
    this.saveProgress();
  }

  private triggerViaductRewind(): void {
    this.state.vhsIntensity = 1.0;
    this.state.shake = 0.65;
    this.state.playerX = 63.5;
    this.state.walkTargetX = null;
    this.state.timeLoopCount += 1;
    this.state.loopCooldownSec = 2.8;
    this.audio.playVhsRewind();
    this.showToast('SPATIAL LOOP — TUNE 98.9 MHz TO CROSS VIADUCT');
    this.startNode(30);
  }

  private updateTapeReelSimulation(inp: InputState3D, dt: number): void {
    if (inp.walkAxis !== 0) {
      this.state.tapePhase = clamp(this.state.tapePhase + inp.walkAxis * dt * 0.28, 0, 1);
    }
    const dragX = this.input.consumeDragDeltaX();
    if (Math.abs(dragX) > 0.5) {
      this.state.tapePhase = clamp(this.state.tapePhase + dragX * 0.0018, 0, 1);
    }
    if (Math.abs(this.state.tapePhase - 0.62) <= 0.04) {
      this.state.tapeSyncHold = Math.min(1, this.state.tapeSyncHold + dt * 0.9);
      if (this.state.tapeSyncHold >= 1) {
        this.state.flags[FLAGS.TAPE_SYNCED] = true;
        this.state.flags[FLAGS.BUNKER_POSSESSED] = false;
        this.state.possessionMix = 0;
        this.state.mode = 'playing';
        this.audio.playSfx('radio_lock');
        this.showToast('TAPE SYNCED AT 0.62 — SIGNAL TOWER RELAY OPEN');
        this.startNode(41);
        this.saveProgress();
      }
    } else {
      this.state.tapeSyncHold = Math.max(0, this.state.tapeSyncHold - dt * 0.5);
    }
  }

  private updateActiveNodeTimer(dt: number): void {
    const node = this.state.activeNode >= 0 ? findNode(this.state.activeNode) : undefined;
    if (!node) return;
    this.state.nodeElapsed += dt;
    if (this.state.nodeElapsed >= Math.max(0.5, this.state.nodeDuration)) {
      this.finishCurrentNode(node.silenceNode ?? node.nextOrSilence);
    }
  }

  private updateNearestInteractable(): void {
    let best: Interactable3D | null = null;
    let bestDist = Infinity;
    for (const item of this.world.interactables) {
      const dist = Math.abs(this.state.playerX - item.targetX);
      if (dist <= item.radius && dist < bestDist) {
        bestDist = dist;
        best = item;
      }
    }
    this.nearestInteractable = best;
  }

  private activateOrApproachInteractable(item: Interactable3D): void {
    this.usage.usedInteract = true;
    const dist = Math.abs(this.state.playerX - item.targetX);
    if (dist <= item.radius + 0.6) {
      this.executeInteractable(item);
      return;
    }
    this.pendingInteractId = item.id;
    const maxWalkX = this.state.bunkerDoorOpen ? 87.2 : 80.1;
    this.state.walkTargetX = clamp(item.targetX, -23.5, maxWalkX);
  }

  private executeInteractable(item: Interactable3D): void {
    this.marenInteractPulse = 0.6;
    this.usage.usedInteract = true;
    this.audio.playSfx('ui_select');

    switch (item.id) {
      case 'talk_toby':
        this.startNode(this.state.flags[FLAGS.PROLOGUE_DONE] ? 5 : 0);
        break;
      case 'bonfire':
        this.world.setBonfireLit(true);
        this.state.flags[FLAGS.BONFIRE_LIT] = true;
        this.startNode(10);
        break;
      case 'rock_skip':
        this.world.triggerRockSkip();
        this.audio.playSfx('rock_skip');
        this.state.flags[FLAGS.ROCK_SKIPPED] = true;
        this.startNode(11);
        break;
      case 'signpost':
        this.unlockLogId(1);
        this.startNode(12);
        break;
      case 'sea_cave_rift':
        this.state.radioOpen = true;
        this.usage.usedRadio = true;
        if (!this.state.flags[FLAGS.RIFT_STAGE_2]) {
          this.startNode(20);
        } else if (!this.state.flags[FLAGS.RIFT_OPENED]) {
          this.showToast('SWEEP DIAL TO 96.4 MHz');
        } else {
          this.showToast('HARMONIC SEAM STABILIZED — CROSS EAST TO VIADUCT');
        }
        break;
      case 'field_log_1': {
        const nextId = FIELD_LOGS.find((l) => !this.state.logsFound.includes(l.id))?.id ?? 2;
        this.unlockLogId(nextId);
        break;
      }
      case 'bunker_door':
        if (!this.state.flags[FLAGS.RIFT_OPENED]) {
          this.showToast('OPEN SEA CAVE RIFT FIRST (94.2 -> 96.4 MHz)');
          return;
        }
        this.state.bunkerDoorOpen = true;
        this.state.flags[FLAGS.DOOR_OPENED] = true;
        this.world.setBunkerDoorOpen(true);
        this.audio.playSfx('vault_clunk');
        this.startNode(40);
        this.saveProgress();
        break;
      case 'tape_deck':
        if (!this.state.flags[FLAGS.TAPE_SYNCED]) {
          this.state.mode = 'tape_reel';
          this.state.tapeSyncHold = 0;
        } else {
          this.startNode(41);
        }
        break;
      case 'signal_tower':
        if (!this.state.flags[FLAGS.TAPE_SYNCED]) {
          this.showToast('SYNC CLARA TAPE DECK AT 0.62 FIRST');
          return;
        }
        if (!this.state.flags[FLAGS.THEO_RESCUED]) {
          this.state.radioOpen = true;
          this.showToast('TUNE 92.7 MHz TO PULL THEO FREE');
        } else if (this.state.endingId === 0) {
          this.state.radioOpen = true;
          this.showToast('TUNE 102.3 MHz TO FACE SS MERIDIAN');
        }
        break;
      default:
        break;
    }
  }

  public startNode(nodeId: number): void {
    if (nodeId < 0) {
      this.state.activeNode = -1;
      this.audio.stopDialogue();
      return;
    }
    const node = findNode(nodeId);
    if (!node) {
      this.state.activeNode = -1;
      return;
    }
    this.state.activeNode = node.id;
    this.state.nodeElapsed = 0;
    this.state.nodeDuration = node.durationSec;
    this.state.choiceCursor = 0;

    if (node.clipIds && node.clipIds.length > 0) {
      this.audio.playVoiceCues(node.clipIds);
    }
  }

  private finishCurrentNode(nextId: number): void {
    const node = this.state.activeNode >= 0 ? findNode(this.state.activeNode) : undefined;
    if (!node) {
      this.state.activeNode = -1;
      return;
    }

    if (node.finishFlag) {
      this.state.flags[node.finishFlag] = true;
      if (node.finishFlag === FLAGS.ENDING_BARGAIN_NADIA_LOST) this.state.endingId = 1;
      if (node.finishFlag === FLAGS.ENDING_SACRIFICE_MAREN) this.state.endingId = 2;
      if (node.finishFlag === FLAGS.ENDING_RELEASE_ALL_SAVED) this.state.endingId = 3;
    }
    if (node.finishFlags) {
      for (const f of node.finishFlags) {
        this.state.flags[f] = true;
      }
    }
    if (node.doneObjective) {
      this.state.objectivesDone[node.doneObjective] = true;
      if (node.doneObjective === 'TUNE_CAVE_RIFT') {
        this.state.flags[FLAGS.RIFT_OPENED] = true;
        this.state.riftStage = 3;
        this.world.setRiftStage(3);
      }
    }
    if (node.nextObjective) {
      this.state.objectivesActive[node.nextObjective] = true;
    }
    if (node.finishPhoto !== undefined && !this.state.photosFound.includes(node.finishPhoto)) {
      this.state.photosFound.push(node.finishPhoto);
      this.showToast(`POLAROID RECOVERED: ${PHOTOS[node.finishPhoto]?.title ?? 'MEMORY'}`);
    }
    if (node.finishLog !== undefined) {
      this.unlockLogId(node.finishLog);
    }

    if (node.triggersEpilogue) {
      this.openEpilogueDesk((this.state.endingId || 3) as 1 | 2 | 3);
      return;
    }

    let resolvedNext = nextId;
    if (node.conditionalNext) {
      for (const rule of node.conditionalNext) {
        const reqOk = !rule.requiresFlag || Boolean(this.state.flags[rule.requiresFlag]);
        const forbOk = !rule.forbidFlag || !this.state.flags[rule.forbidFlag];
        if (reqOk && forbOk) {
          resolvedNext = rule.nextNode;
          break;
        }
      }
    }

    this.saveProgress();
    if (resolvedNext >= 0) {
      this.startNode(resolvedNext);
    } else {
      this.state.activeNode = -1;
      this.audio.stopDialogue();
    }
  }

  public pickChoice(idx: 0 | 1 | 2): void {
    const node = this.state.activeNode >= 0 ? findNode(this.state.activeNode) : undefined;
    if (!node?.choices) return;
    const ch = node.choices[idx];
    if (!ch) return;

    this.usage.usedChoice = true;
    this.audio.playSfx('ui_select');
    for (let i = 0; i < 4; i++) {
      this.state.affinity[i] += ch.relDelta[i];
    }
    if (ch.setFlag) {
      this.state.flags[ch.setFlag] = true;
    }
    if (ch.doneObjective) {
      this.state.objectivesDone[ch.doneObjective] = true;
    }
    if (ch.nextObjective) {
      this.state.objectivesActive[ch.nextObjective] = true;
    }

    if (node.finishFlag) {
      this.state.flags[node.finishFlag] = true;
    }
    if (node.doneObjective) {
      this.state.objectivesDone[node.doneObjective] = true;
    }
    if (node.nextObjective) {
      this.state.objectivesActive[node.nextObjective] = true;
    }

    this.saveProgress();
    this.startNode(ch.nextNode);
  }

  private setRadioFrequency(freqTenths: number): void {
    this.state.radioFreqTenths = clamp(Math.round(freqTenths), 880, 1080);
    this.state.radioLockHoldSec = 0;
  }

  private toggleRadio(): void {
    this.usage.usedRadio = true;
    this.state.radioOpen = !this.state.radioOpen;
    this.audio.playSfx(this.state.radioOpen ? 'ui_select' : 'ui_back');
  }

  private togglePauseMap(): void {
    if (this.state.mode === 'playing') {
      this.audio.playSfx('ui_select');
      this.state.returnMode = 'playing';
      this.state.mode = 'pause_map';
      this.state.menuIdx = 0;
      this.state.mapZoomed = false;
    } else if (this.state.mode === 'pause_map') {
      this.audio.playSfx('ui_back');
      this.state.mode = 'playing';
    }
  }

  private activateMainMenuItem(idx: number): void {
    this.audio.playSfx('ui_select');
    const items = this.state.hasSaveProgress
      ? ['continue', 'new_game', 'photos', 'logs', 'options']
      : ['new_game', 'photos', 'logs', 'options'];
    const choice = items[idx] ?? 'new_game';

    if (choice === 'continue') {
      const saved = this.loadSave();
      if (saved) this.applyPersistedSave(saved);
      this.state.mode = 'playing';
      this.state.prologueTriggered = true;
    } else if (choice === 'new_game') {
      this.startNewPlaythrough(this.state.loopCount);
    } else if (choice === 'photos') {
      this.state.returnMode = 'main_menu';
      this.state.galleryCursor = 0;
      this.state.mode = 'pause_photos';
    } else if (choice === 'logs') {
      this.state.returnMode = 'main_menu';
      this.state.galleryCursor = 0;
      this.state.mode = 'pause_logs';
    } else if (choice === 'options') {
      this.state.returnMode = 'main_menu';
      this.state.mode = 'options';
    }
  }

  private activatePauseMenuItem(idx: number): void {
    this.audio.playSfx('ui_select');
    if (idx === 0) {
      this.state.mode = 'playing';
    } else if (idx === 1) {
      this.state.returnMode = 'pause_map';
      this.state.galleryCursor = 0;
      this.state.mode = 'pause_photos';
    } else if (idx === 2) {
      this.state.returnMode = 'pause_map';
      this.state.galleryCursor = 0;
      this.state.mode = 'pause_logs';
    } else if (idx === 3) {
      this.state.returnMode = 'pause_map';
      this.state.mode = 'options';
    } else if (idx === 4) {
      this.state.mode = 'main_menu';
      this.state.menuIdx = 0;
    }
  }

  private handleBackAction(): void {
    this.audio.playSfx('ui_back');
    if (this.state.mode === 'tape_reel') {
      this.state.mode = 'playing';
      return;
    }
    if (this.state.mode === 'loop_twist') {
      this.state.mode = 'main_menu';
      return;
    }
    const target: ScreenMode3D =
      this.state.returnMode === 'pause_map' ? 'pause_map' : 'main_menu';
    this.state.mode = target;
  }

  private startNewPlaythrough(loopCount: number): void {
    const preservedOptions = { ...this.state.options };
    const fresh = this.createInitialState(null);
    Object.assign(this.state, fresh, {
      mode: 'playing' as ScreenMode3D,
      loopCount,
      hasSaveProgress: true,
      options: preservedOptions,
      craneLift: 1.0,
      prologueDelaySec: 1.5,
      prologueTriggered: false,
    });
    this.state.tobyX = -14.5;
    this.applySavedEnvironmentState();
    const t = sampleWorldTerrain(this.state.playerX);
    this.cameraRig.snapTo(t.x, t.y, t.z, 1.0);
    this.saveProgress();
  }

  public openEpilogueDesk(endingId: 1 | 2 | 3 = 3): void {
    this.state.endingId = endingId;
    if (endingId === 1) this.state.flags[FLAGS.ENDING_BARGAIN_NADIA_LOST] = true;
    if (endingId === 2) this.state.flags[FLAGS.ENDING_SACRIFICE_MAREN] = true;
    if (endingId === 3) this.state.flags[FLAGS.ENDING_RELEASE_ALL_SAVED] = true;
    this.state.mode = 'epilogue';
    this.state.radioOpen = false;
    this.state.epilogueCardIdx = 0;
    this.startNode(239);
    this.saveProgress();
  }

  private unlockNextLogForZone(zone: GameState3D['zone']): void {
    const found = FIELD_LOGS.find(
      (l) => l.zone === zone && !this.state.logsFound.includes(l.id),
    );
    if (found) {
      this.unlockLogId(found.id);
    }
  }

  private unlockLogId(id: number): void {
    if (!this.state.logsFound.includes(id)) {
      this.state.logsFound.push(id);
      const entry = FIELD_LOGS.find((l) => l.id === id);
      if (entry) {
        this.showToast(`FIELD LOG RECOVERED: ${entry.title.toUpperCase()}`);
      }
      this.saveProgress();
    }
  }

  private showToast(text: string): void {
    this.state.toastText = text;
    this.state.toastTimer = 3.2;
  }

  private saveProgress(): void {
    try {
      const payload: PersistedSave3D = {
        playerX: this.state.playerX,
        loopCount: this.state.loopCount,
        radioFreqTenths: this.state.radioFreqTenths,
        riftStage: this.state.riftStage,
        bunkerDoorOpen: this.state.bunkerDoorOpen,
        endingId: this.state.endingId,
        flags: { ...this.state.flags },
        objectivesDone: { ...this.state.objectivesDone },
        objectivesActive: { ...this.state.objectivesActive },
        logsFound: [...this.state.logsFound],
        photosFound: [...this.state.photosFound],
        anomaliesFound: [...this.state.anomaliesFound],
        affinity: [...this.state.affinity] as [number, number, number, number],
        options: { ...this.state.options },
      };
      localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
      this.state.hasSaveProgress = true;
    } catch {
      // Ignore storage failures in restricted contexts
    }
  }

  private loadSave(): PersistedSave3D | null {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return null;
      return JSON.parse(raw) as PersistedSave3D;
    } catch {
      return null;
    }
  }

  private applyPersistedSave(s: PersistedSave3D): void {
    this.state.playerX = clamp(s.playerX ?? -19.5, -23.5, 87.2);
    this.state.loopCount = s.loopCount ?? 0;
    this.state.radioFreqTenths = s.radioFreqTenths ?? 893;
    this.state.riftStage = s.riftStage ?? 0;
    this.state.bunkerDoorOpen = Boolean(s.bunkerDoorOpen);
    this.state.endingId = s.endingId ?? 0;
    this.state.flags = { ...(s.flags ?? {}) };
    this.state.objectivesDone = { ...(s.objectivesDone ?? {}) };
    this.state.objectivesActive = { ...(s.objectivesActive ?? { MEET_TOBY: true }) };
    this.state.logsFound = Array.isArray(s.logsFound) ? [...s.logsFound] : [0];
    this.state.photosFound = Array.isArray(s.photosFound) ? [...s.photosFound] : [0];
    this.state.anomaliesFound = Array.isArray(s.anomaliesFound) ? [...s.anomaliesFound] : [];
    this.state.affinity = Array.isArray(s.affinity) ? ([...s.affinity] as [number, number, number, number]) : [0, 0, 0, 0];
    if (s.options) this.state.options = { ...s.options };
    this.applySavedEnvironmentState();
    const t = sampleWorldTerrain(this.state.playerX);
    this.cameraRig.snapTo(t.x, t.y, t.z, 0);
  }

  private installDebugApi(): void {
    window.__BREAKWATER3D__ = {
      ready: true,
      postFxBackend: this.postfx.backend,
      stepFrame: (dtSec = 1 / 60) => this.stepFrame(dtSec),
      getState: () => structuredClone(this.state),
      setCamera: (opts) => {
        if (!opts) {
          this.manualCameraOverride = null;
          return;
        }
        this.manualCameraOverride = { x: opts.x, zoomBias: opts.zoomBias };
        if (opts.craneLift !== undefined) {
          this.state.craneLift = opts.craneLift;
        }
        if (opts.zoomBias !== undefined) {
          this.state.zoomBias = opts.zoomBias;
        }
        if (opts.snap) {
          const t = sampleWorldTerrain(opts.x ?? this.state.playerX);
          this.cameraRig.snapTo(t.x, t.y, t.z, this.state.craneLift);
        }
      },
      walkTo: (x) => {
        this.state.mode = 'playing';
        this.state.prologueTriggered = true;
        this.state.walkTargetX = clamp(x, -23.5, 87.2);
      },
      teleport: (x) => {
        this.state.mode = 'playing';
        this.state.prologueTriggered = true;
        this.state.walkTargetX = null;
        this.state.playerX = clamp(x, -23.5, 87.2);
        if (this.state.playerX >= 74) {
          this.state.flags[FLAGS.VIADUCT_LOOP_BROKEN] = true;
          this.world.setLoopAnomalyActive(false);
          this.state.loopCooldownSec = 2.5;
        }
        if (this.state.playerX >= 80.5) {
          this.state.bunkerDoorOpen = true;
          this.state.flags[FLAGS.DOOR_OPENED] = true;
          this.world.setBunkerDoorOpen(true);
        }
        const t = sampleWorldTerrain(this.state.playerX);
        this.state.playerY = t.y;
        this.state.playerZ = t.z;
        this.state.surface = t.surface;
        this.state.zone = t.zone;
        this.cameraRig.snapTo(t.x, t.y, t.z, 0);
      },
      openRadio: (open = true) => {
        this.state.mode = 'playing';
        this.state.radioOpen = open;
        this.usage.usedRadio = true;
      },
      tuneFreq: (freqOrTenths) => {
        const tenths = freqOrTenths < 200 ? Math.round(freqOrTenths * 10) : Math.round(freqOrTenths);
        this.state.mode = 'playing';
        this.state.radioOpen = true;
        this.setRadioFrequency(tenths);
        this.state.radioLockHoldSec = 0.5;
        this.updateRadioSignalLock(0.1);
      },
      pickChoice: (idx) => this.pickChoice(idx),
      triggerInteract: (id) => {
        const target = id
          ? this.world.interactables.find((i) => i.id === id)
          : (this.hoveredInteractable ?? this.nearestInteractable);
        if (!target) return false;
        this.executeInteractable(target);
        return true;
      },
      triggerNode: (nodeId) => {
        this.state.mode = 'playing';
        this.startNode(nodeId);
      },
      triggerFlashback: () => {
        this.state.mode = 'playing';
        this.state.flashbackMix = 1.0;
        this.startNode(50);
      },
      openTapePuzzle: () => {
        this.state.mode = 'tape_reel';
        this.state.tapeSyncHold = 0;
      },
      openEpilogueDesk: (endingId = 3) => this.openEpilogueDesk(endingId),
      getAudioEvents: () => this.audio.getAudioEvents(),
      clearAudioEvents: () => this.audio.clearAudioEvents(),
    };
  }
}
