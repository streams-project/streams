import type { AudioEvent3D, SurfaceType } from '../engine/audio.js';
import type { CharacterId } from '../engine/rig.js';
import type { DioramaZoneId, Interactable3D, SurfaceKind } from '../engine/world3d.js';

export type ZoneId = DioramaZoneId | 'bonfire_beach' | 'viaduct_bunker';

export type { AudioEvent3D, CharacterId, DioramaZoneId, Interactable3D, SurfaceKind, SurfaceType };

export type ScreenMode3D =
  | 'title'
  | 'main_menu'
  | 'playing'
  | 'pause_map'
  | 'pause_photos'
  | 'pause_logs'
  | 'options'
  | 'tape_reel'
  | 'epilogue'
  | 'loop_twist';

export type SpeakerId =
  | 'Maren'
  | 'Toby'
  | 'Theo'
  | 'Nadia'
  | 'Iris'
  | 'Callum'
  | 'Clara'
  | 'Meridian'
  | 'Radio';

export const SPEAKER_COLORS: Record<SpeakerId, string> = {
  Maren: '#3EC6D8',
  Toby: '#60B05B',
  Theo: '#E5B85B',
  Nadia: '#E02E24',
  Iris: '#B784E8',
  Callum: '#E8E8E6',
  Clara: '#D4D258',
  Meridian: '#C59BFF',
  Radio: '#C5C6C4',
};

export type ChoiceTone = 'olive' | 'slate' | 'brown';

export const FLAGS = {
  PROLOGUE_DONE: 'PROLOGUE_DONE',
  TOBY_TRUSTED: 'TOBY_TRUSTED',
  TOBY_FRICTION: 'TOBY_FRICTION',
  BONFIRE_LIT: 'BONFIRE_LIT',
  ROCK_SKIPPED: 'ROCK_SKIPPED',
  RIFT_STAGE_2: 'RIFT_STAGE_2',
  RIFT_OPENED: 'RIFT_OPENED',
  VIADUCT_LOOP_BROKEN: 'VIADUCT_LOOP_BROKEN',
  DOOR_OPENED: 'DOOR_OPENED',
  TAPE_SYNCED: 'TAPE_SYNCED',
  BUNKER_POSSESSED: 'BUNKER_POSSESSED',
  THEO_RESCUED: 'THEO_RESCUED',
  NADIA_RESOLVED: 'NADIA_RESOLVED',
  CALLUM_SAVED: 'CALLUM_SAVED',
  CLARA_CLUE_FOUND: 'CLARA_CLUE_FOUND',
  LOOP_WARNED_SELF: 'LOOP_WARNED_SELF',
  SILENCE_STREAK_1: 'SILENCE_STREAK_1',
  SILENCE_STREAK_2: 'SILENCE_STREAK_2',
  SILENCE_STREAK_3: 'SILENCE_STREAK_3',
  ENDING_BARGAIN_NADIA_LOST: 'ENDING_BARGAIN_NADIA_LOST',
  ENDING_SACRIFICE_MAREN: 'ENDING_SACRIFICE_MAREN',
  ENDING_RELEASE_ALL_SAVED: 'ENDING_RELEASE_ALL_SAVED',
  EPILOGUE_REFLECTED: 'EPILOGUE_REFLECTED',
} as const;

export type FlagKey = (typeof FLAGS)[keyof typeof FLAGS] | string;

export interface DialogueChoice3D {
  label: string;
  tone: ChoiceTone;
  nextNode: number;
  relDelta: [number, number, number, number]; // [Toby, Theo, Nadia, Iris]
  setFlag?: FlagKey;
  nextObjective?: string;
  doneObjective?: string;
}

export interface StoryNode3D {
  id: number;
  speaker: SpeakerId;
  line: string;
  secondarySpeaker?: SpeakerId;
  secondaryLine?: string;
  choices?: [DialogueChoice3D, DialogueChoice3D, DialogueChoice3D];
  nextOrSilence: number; // -1 ends
  silenceNode?: number;
  conditionalNext?: Array<{ requiresFlag?: FlagKey; forbidFlag?: FlagKey; nextNode: number }>;
  durationSec: number;
  supernaturalText?: string;
  glitch?: boolean;
  flashback?: boolean;
  possession?: boolean;
  finishFlag?: FlagKey;
  finishFlags?: FlagKey[];
  finishPhoto?: number;
  finishLog?: number;
  doneObjective?: string;
  nextObjective?: string;
  triggersEpilogue?: boolean;
  clipIds?: string[];
}

export interface FieldLogEntry {
  id: number;
  title: string;
  year: string;
  zone: ZoneId;
  excerpt: string;
}

export interface PhotoEntry {
  id: number;
  title: string;
  caption: string;
  image: string;
}

export interface AnomalyEntry {
  id: number;
  freqTenths: number; // 880..1080
  zone: ZoneId;
  minX: number;
  maxX: number;
  title: string;
  subtitle: string;
  speaker: SpeakerId;
  unlockNode: number;
  ngPlusOnly?: boolean;
}

export interface ObjectiveEntry {
  id: string;
  mapLabel: string;
  mapX: number;
  mapY: number;
}

export interface EpilogueCard3D {
  speaker: SpeakerId;
  name: string;
  title: string;
  summary: string;
  photo: string;
  angleDeg: number;
}

export interface UiHitRect {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  action: () => void;
}

export interface InputState3D {
  walkAxis: -1 | 0 | 1;
  sprint: boolean;
  tuneDelta: number;
  upJust: boolean;
  downJust: boolean;
  leftJust: boolean;
  rightJust: boolean;
  interactJust: boolean;
  radioJust: boolean;
  backJust: boolean;
  choiceKey: -1 | 0 | 1 | 2;
  mouseX: number;
  mouseY: number;
  mouseDown: boolean;
  mouseClicked: boolean;
  wheelDelta: number;
}

export interface ProjectedUiAnchors {
  headScreen: { x: number; y: number; visible: boolean };
  interactScreen: { x: number; y: number; visible: boolean } | null;
  groundCursorScreen: { x: number; y: number; visible: boolean } | null;
}

export interface ControlUsageState {
  usedWalk: boolean;
  usedInteract: boolean;
  usedRadio: boolean;
  usedChoice: boolean;
  fadeProgress: number; // 0 = full bar, 1 = subtle dim
}

export interface GameState3D {
  tick: number;
  timeSec: number;
  mode: ScreenMode3D;
  returnMode: ScreenMode3D;
  playerX: number;
  playerU: number;
  playerZ: number;
  playerY: number;
  playerFacing: -1 | 1;
  walkTargetX: number | null;
  tobyX: number;
  tobyZ: number;
  surface: SurfaceKind;
  zone: DioramaZoneId;
  transitionAlpha: number;
  craneLift: number;
  zoomBias: number;
  shake: number;
  vhsIntensity: number;
  caStrength: number;
  flashbackMix: number;
  possessionMix: number;
  vignette: number;
  menuIdx: number;
  galleryCursor: number;
  mapZoomed: boolean;
  activeNode: number;
  nodeElapsed: number;
  nodeDuration: number;
  choiceCursor: 0 | 1 | 2;
  radioOpen: boolean;
  radioFreqTenths: number;
  radioProximity: number;
  radioLocked: boolean;
  radioLockHoldSec: number;
  riftStage: 0 | 1 | 2 | 3 | 4;
  bunkerDoorOpen: boolean;
  tapePhase: number;
  tapeSyncHold: number;
  timeLoopCount: number;
  loopCooldownSec: number;
  prologueDelaySec: number;
  prologueTriggered: boolean;
  toastText: string;
  toastTimer: number;
  hasSaveProgress: boolean;
  loopCount: number;
  endingId: 0 | 1 | 2 | 3;
  epilogueCardIdx: number;
  flags: Record<string, boolean>;
  objectivesDone: Record<string, boolean>;
  objectivesActive: Record<string, boolean>;
  logsFound: number[];
  photosFound: number[];
  anomaliesFound: number[];
  affinity: [number, number, number, number];
  options: {
    subtitles: boolean;
    musicVol: number;
    sfxVol: number;
    voVol: number;
  };
  hoveredInteractableId: string | null;
  nearestInteractableId: string | null;
  speakingSpeaker: SpeakerId | null;
}
