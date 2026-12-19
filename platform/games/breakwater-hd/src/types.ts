export type LocationId =
  | 'ferry_cove'
  | 'sea_caves'
  | 'foghorn_plaza'
  | 'relay_viaduct'
  | 'pine_ridge'
  | 'signal_tower'
  | 'breakwater_bunker'
  | 'keepers_vault';

export type ActId =
  | 'prologue'
  | 'act1_caves'
  | 'act2_island'
  | 'flashback'
  | 'act3_vault'
  | 'epilogue';

export type ScreenMode =
  | 'title'
  | 'main_menu'
  | 'options'
  | 'support'
  | 'achievements'
  | 'playing'
  | 'pause_map'
  | 'pause_photos'
  | 'pause_logs'
  | 'tape_reel'
  | 'quit_confirm'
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

export type ChoiceTone = 'olive' | 'slate' | 'brown';

export const FLAGS = {
  RIFT_OPENED: 'RIFT_OPENED',
  THEO_RESCUED: 'THEO_RESCUED',
  NADIA_RESOLVED: 'NADIA_RESOLVED',
  CLARA_CLUE_FOUND: 'CLARA_CLUE_FOUND',
  CALLUM_SAVED: 'CALLUM_SAVED',
  VAULT_UNLOCKED: 'VAULT_UNLOCKED',
  CHASM_JUMPED: 'CHASM_JUMPED',
  CRANE_INTRO_SEEN: 'CRANE_INTRO_SEEN',
  MET_NADIA_CALL: 'MET_NADIA_CALL',
  LOOP_WARNED_SELF: 'LOOP_WARNED_SELF',
  SILENCE_STREAK_1: 'SILENCE_STREAK_1',
  SILENCE_STREAK_2: 'SILENCE_STREAK_2',
  SILENCE_STREAK_3: 'SILENCE_STREAK_3',
  ENDING_SACRIFICE_MAREN: 'ENDING_SACRIFICE_MAREN',
  ENDING_RELEASE_ALL_SAVED: 'ENDING_RELEASE_ALL_SAVED',
  ENDING_BARGAIN_NADIA_LOST: 'ENDING_BARGAIN_NADIA_LOST',
  VIADUCT_LOOP_BROKEN: 'VIADUCT_LOOP_BROKEN',
  BUNKER_POSSESSED: 'BUNKER_POSSESSED',
  BONFIRE_LIT: 'BONFIRE_LIT',
  ROCK_SKIPPED: 'ROCK_SKIPPED',
  TAPE_SYNCED: 'TAPE_SYNCED',
  EPILOGUE_REFLECTED: 'EPILOGUE_REFLECTED',
} as const;

export type FlagKey = (typeof FLAGS)[keyof typeof FLAGS] | string;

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

export interface DialogueChoice {
  label: string;
  tone: ChoiceTone;
  nextNode: number;
  relDelta: [number, number, number, number]; // [Toby, Theo, Nadia, Iris]
  setFlag?: FlagKey;
  doneObjective?: string;
  nextObjective?: string;
  achievement?: string;
}

export interface AudioLineCue {
  lineIdx: number;
  speaker: SpeakerId;
  radioFilter?: boolean;
}

export interface StoryNode {
  id: number;
  act: ActId;
  speaker: SpeakerId;
  line: string;
  secondarySpeaker?: SpeakerId;
  secondaryLine?: string;
  choices?: [DialogueChoice, DialogueChoice, DialogueChoice];
  nextOrSilence: number; // -1 = none
  silenceNode?: number; // explicit companion silence reaction branch
  conditionalNext?: Array<{ requiresFlag?: FlagKey; forbidFlag?: FlagKey; nextNode: number }>;
  durationSec: number;
  supernaturalText?: string;
  radioPipSpeaker?: SpeakerId;
  glitch?: boolean;
  finishFlag?: FlagKey;
  finishAct?: ActId;
  finishWarp?: { location: LocationId; spawnX: number };
  finishPhoto?: number; // 0..6
  finishAchievement?: string;
  doneObjective?: string;
  nextObjective?: string;
  triggersEpilogue?: boolean;
  audioLines?: AudioLineCue[];
}

export interface FieldLogEntry {
  id: number;
  title: string;
  year: string;
  location: LocationId;
  excerpt: string;
}

export interface PhotoEntry {
  id: number;
  title: string;
  location: LocationId;
  caption: string;
  image: string;
}

export interface AnomalyEntry {
  id: number;
  freqTenths: number; // e.g. 964 = 96.4 MHz
  location: LocationId;
  title: string;
  subtitle: string;
  speaker: SpeakerId;
  unlockNode: number; // -1 = ambient log/quote only
  ngPlusOnly?: boolean;
}

export interface AchievementEntry {
  id: string;
  title: string;
  description: string;
  photoIndex?: number;
}

export interface ObjectiveEntry {
  id: string;
  mapLabel: string; // e.g. "Save Theo!"
  location: LocationId;
  targetSpeaker?: SpeakerId;
}

export interface Vec2 {
  x: number;
  y: number;
}

export interface LightSource {
  x: number;
  y: number;
  radius: number;
  color: string;
  intensity: number;
  flicker?: boolean;
}

export type HotspotKind =
  | { type: 'door'; label: string; target: LocationId; spawnX: number }
  | { type: 'path'; label: string; target: LocationId; spawnX: number }
  | { type: 'jump'; label: string; destX: number }
  | { type: 'talk'; label: string; nodeId: number }
  | { type: 'log'; label: string; logId: number }
  | { type: 'photo'; label: string; photoId: number }
  | { type: 'inspect'; label: string; nodeId: number; freqHintTenths?: number }
  | { type: 'ambient'; nodeId: number; flagOnce: FlagKey }
  | { type: 'bonfire'; label: string }
  | { type: 'rock_skip'; label: string }
  | { type: 'tape_reel'; label: string; nodeId?: number }
  | { type: 'climb'; label: string; destX: number };

export interface EpiloguePolaroidCard {
  speaker: SpeakerId;
  name: string;
  title: string;
  summary: string;
  photo: string;
  angleDeg: number;
}

export interface WorldHotspot {
  id: string;
  x: number;
  yOffset?: number;
  radius: number;
  kind: HotspotKind;
  requiresFlag?: FlagKey;
  hideIfFlag?: FlagKey;
}

export interface SignpostPlate {
  label: string;
  dir: 'left' | 'right';
  color: string;
}

export interface WorldSignpost {
  x: number;
  y: number;
  plates: SignpostPlate[];
}

export interface SpatialLoopZone {
  id: string;
  triggerX: number;
  resetX: number;
  counterFreqTenths: number;
  clearedFlag: FlagKey;
  loopNodeId?: number;
}

export interface ClimbSegment {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  kind: 'ladder' | 'ledge';
}

export interface WorldLocation {
  id: LocationId;
  name: string;
  shortName: string;
  sceneImage: string;
  worldWidth: number;
  walkSpline: Vec2[];
  walkBounds: {
    minX: number;
    maxX: number;
    blockedRange?: [number, number];
  };
  lights: LightSource[];
  ambientTint: string;
  fogAlpha: number;
  waterRect?: { x: number; y: number; w: number; h: number };
  fireflyZone: { x0: number; x1: number; y0: number; y1: number; count: number };
  signposts?: WorldSignpost[];
  hotspots: WorldHotspot[];
  mapPin: { x: number; y: number; label: string };
  npcSpawns?: Array<{ id: SpeakerId; x: number; facing: -1 | 1; hideIfFlag?: FlagKey }>;
  timeLoopTrap?: SpatialLoopZone;
  climbSegments?: ClimbSegment[];
  doorLightSpill?: { x: number; y: number; color?: string };
  bonfire?: { x: number; y: number };
  rockSkip?: { x: number; waterX: number; waterY: number };
  tapeReel?: { x: number; targetPhase: number; tolerance: number };
}

export interface InputState {
  left: boolean;
  right: boolean;
  up: boolean;
  down: boolean;
  ok: boolean;
  back: boolean;
  radio: boolean;
  justLeft: boolean;
  justRight: boolean;
  justUp: boolean;
  justDown: boolean;
  justOk: boolean;
  justBack: boolean;
  justRadio: boolean;
  walkLeft?: boolean;
  walkRight?: boolean;
  tuneDelta?: number;
  choiceKey: -1 | 0 | 1 | 2;
  mouseX: number; // 0..1280 stage coords
  mouseY: number; // 0..720 stage coords
  mouseDown: boolean;
  mouseClicked: boolean;
}

export interface GameState {
  tick: number;
  timeSec: number;
  mode: ScreenMode;
  returnMode: ScreenMode;
  achievementsReturnMode: ScreenMode;
  supportOpen: boolean;
  act: ActId;
  location: LocationId;
  playerX: number;
  tobyX: number;
  camX: number;
  camZoom: number;
  camCraneY: number; // 0 = gameplay, 120 = menu low crane
  playerFacing: -1 | 1;
  walkTargetX: number | null;
  walkPhase: number;
  jumpTimer: number;
  jumpDir: -1 | 1;
  jumpDestX: number;
  fadeAlpha: number;
  menuIdx: number;
  activeNode: number;
  nodeElapsed: number;
  nodeDuration: number;
  choiceCursor: 0 | 1 | 2;
  radioOpen: boolean;
  radioFreqTenths: number; // 880..1080
  radioLockTicks: number;
  mapZoomed: boolean;
  galleryCursor: number;
  savingTimer: number;
  glitchTimer: number;
  toastText: string;
  toastTimer: number;
  hasSaveProgress: boolean;
  loopCount: number;
  endingId: 0 | 1 | 2 | 3;
  flags: Record<string, boolean>;
  objectivesDone: Record<string, boolean>;
  objectivesActive: Record<string, boolean>;
  logsFound: number[];
  photosFound: number[];
  anomaliesFound: number[];
  achievementsUnlocked: Record<string, string>; // id -> unlocked date
  affinity: [number, number, number, number]; // Toby, Theo, Nadia, Iris
  options: {
    subtitles: boolean;
    language: 'ENGLISH' | 'FRANCAIS' | 'ESPANOL';
    musicVol: number; // 0..100
    sfxVol: number;
    voVol: number;
  };
  speakingSpeaker: SpeakerId | null;
  riftStage: 0 | 1 | 2 | 3 | 4;
  riftHoldSec: number;
  flashbackActive: boolean;
  possessionActive: boolean;
  tapePhase: number;
  timeLoopCount: number;
  loopCooldownSec: number;
  flashbackMix: number;
  tapePhaseHoldSec: number;
  sittingAtBonfire: boolean;
  skipRockState: { active: boolean; t: number; startX: number; startY: number; bounces: number } | null;
  doorSwing: { target: LocationId; spawnX: number; x: number; t: number } | null;
  climbProgress: number;
  epilogueCardIdx: number;
  epilogueReflectionChoice: -1 | 0 | 1 | 2;
}

export interface UiHitRect {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  action: () => void;
}
