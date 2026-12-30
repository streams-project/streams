// The contract's unions, narrowed to the members a host reads.
//
// A `.ts` FILE ON PURPOSE, and this is the answer to OPEN QUESTION Q2.
//
// ArkTS is a narrower language than TypeScript, and three of the four constructs the generated
// contract uses are hard compile errors in it: an intersection with an empty object type
// (`arkts-no-intersection-types`, 10605019), an anonymous object type inside a union
// (`arkts-no-obj-literals-as-types`, 10605040) and a utility type such as `Extract`
// (`arkts-no-utility-types`, 10605138). The generated file uses the first forty times, the second
// eighty times, and carries three template literal types and one `as const` besides -- counted in
// `platform/contract/generated/types/contract.ts` on 2026-11-12.
//
// None of that has to change, because the rules are scoped by FILE EXTENSION. The migration
// cookbook's `arkts-no-ts-deps` (10605147) states the direction in so many words:
//
//     "An .ets file can import source code of an .ets/.ts/.js file, but a .ts/.js file cannot
//      import source code of an .ets file."
//
// and the background page scopes the check itself: "the SDK adds the ArkTS syntax validation **for
// .ets files** to the compilation process". So a `.ts` file in a HarmonyOS module is compiled as
// TypeScript -- the SDK of API 11 used TypeScript 4.9.5 with `target: es2017` -- and `.ets` files
// may import from it.
//
// This file is therefore the seam. Everything the contract does that ArkTS refuses stays on this
// side of it, named, and the `.ets` side imports ordinary named types. Three prices, all official
// and all paid knowingly:
//
//   1. "when data and objects of TS/JS are used as those of ArkTS, the static type check of ArkTS
//      may be bypassed, causing unexpected behavior or extra overhead". So this file names the
//      shapes it exports rather than widening anything, and the host reads only tagged members.
//   2. A `.ts` file can never import an `.ets` file (10605147), so this is a leaf and must stay one.
//   3. The ArkCompiler runtime prohibits circular dependency outright -- "Application loading
//      fails" -- so nothing here may ever reach back up.
//
// What this replaces: three `Extract<...>` aliases that sat in `core/Host.ets`, where they were
// illegal, and three casts between unrelated nominal types, which ArkTS would have refused because
// it has no structural typing (`arkts-no-structural-typing`, 10605030). Narrowed here, in
// TypeScript, `Extract` is exactly the right tool and the members keep the generator's own field
// names.
import {
  Action, Command, CoreConfig, CoreIn, CoreOut, DeviceClass, DownloadCard, DownloadOp,
  DriverCommand, DriverEvent, Effect, EpisodeRef, ErrorClass, Event, Form, Rating, SettingKey,
  TitleKey, Track, TransferState, WIRE_VERSION,
} from './contract';
import { decode, encode } from './wire';

/** The `http` member of `Effect` with raw binary `body`. */
export type EffectHttp = Omit<Extract<Effect, { kind: 'http' }>, 'body'> & { body?: ArrayBuffer };

/** The `store` member of `Effect` with raw binary `value`. */
export type EffectStore = Omit<Extract<Effect, { kind: 'store' }>, 'value'> & { value?: ArrayBuffer };

/** The `secret` member of `Effect` with raw binary `value`. */
export type EffectSecret = Omit<Extract<Effect, { kind: 'secret' }>, 'value'> & { value?: ArrayBuffer };

/** The `player` member of `Effect`. */
export type EffectPlayer = Extract<Effect, { kind: 'player' }>;

/** The `view` member of `Effect`. */
export type EffectView = Extract<Effect, { kind: 'view' }>;

/** The `transfer` member of `Effect`. */
export type EffectTransfer = Extract<Effect, { kind: 'transfer' }>;

/**
 * Which member of `Effect` this is, as a plain string.
 *
 * A host switches on this and then asks for the member by name below. Written here because reading
 * a field off a union of anonymous shapes is a thing the `.ets` side should not have to do.
 */
export function effectKind(effect: Effect): string {
  return effect.kind;
}

export function asHttp(effect: Effect): EffectHttp {
  return effect as unknown as EffectHttp;
}

export function asStore(effect: Effect): EffectStore {
  return effect as unknown as EffectStore;
}

export function asSecret(effect: Effect): EffectSecret {
  return effect as unknown as EffectSecret;
}

export function asPlayer(effect: Effect): EffectPlayer {
  return effect as EffectPlayer;
}

export function asView(effect: Effect): EffectView {
  return effect as EffectView;
}

export function asTransfer(effect: Effect): EffectTransfer {
  return effect as EffectTransfer;
}

// --- the events a host sends back ---------------------------------------------------------------
//
// Each one is a member of the contract's `Event` union, which the generator writes as an anonymous
// shape. A function per member, so that no `.ets` file ever writes a contract literal: an object
// literal in ArkTS has to be typed by a named class or interface with no methods
// (`arkts-no-untyped-obj-literals`, 10605038), and an anonymous union member is neither.

export function networkEvent(online: boolean): Event {
  return { type: 'network', online };
}

export function driverEvent(generation: number, event: DriverEvent): Event {
  return { type: 'driver', event, generation };
}

export function addressEvent(address: string): Event {
  return { type: 'address', address };
}

export function actionEvent(action: Action, id?: string): Event {
  return id === undefined ? { type: 'action', action } : { type: 'action', id, action };
}

export function visibilityEvent(visible: boolean): Event {
  return { type: 'visibility', visible };
}

export function activityEvent(): Event {
  return { type: 'activity' };
}

export function unsupportedEvent(id: string): Event {
  return { type: 'unsupported', id };
}

export function storeDoneEvent(id: string, value?: ArrayBuffer, keys?: string[]): Event {
  return { type: 'store_done', id, value, keys } as unknown as Event;
}

export function secretDoneEvent(id: string, value?: ArrayBuffer): Event {
  return { type: 'secret_done', id, value } as unknown as Event;
}

export function httpDoneEvent(
  id: string,
  status: number,
  body?: ArrayBuffer,
  headers?: Record<string, string>,
): Event {
  return { type: 'http_done', id, status, body, headers } as unknown as Event;
}

export function httpFailedEvent(id: string, reason: string): Event {
  return { type: 'http_failed', id, reason };
}

export function transferEvent(key: string, state: TransferState, bytes?: number): Event {
  return bytes === undefined
    ? { type: 'transfer', key, state }
    : { type: 'transfer', key, state, bytes };
}

// --- the actions a screen raises -----------------------------------------------------------------

export function commandAction(command: Command): Action {
  return { action: 'command', command };
}

export function listCommand(title: TitleKey, inList: boolean): Command {
  return { command: 'list', in_list: inList, title };
}

export function rateCommand(title: TitleKey, rating?: Rating): Command {
  return { command: 'rate', rating, title };
}

export function hideCommand(title: TitleKey): Command {
  return { command: 'hide', title };
}

export function remindCommand(title: TitleKey, on: boolean): Command {
  return { command: 'remind', on, title };
}

export function settingCommand(key: SettingKey, value: string): Command {
  return { command: 'setting', key, value };
}

export function clearHistoryCommand(): Command {
  return { command: 'clear_history' };
}

export function enterProfileAction(profile: string, pin?: string): Action {
  return { action: 'enter_profile', profile, pin };
}

export function signInAction(email: string, password: string): Action {
  return { action: 'sign_in', email, password };
}

export function sendCodeAction(email: string): Action {
  return { action: 'send_code', email };
}

export function signInCodeAction(email: string, code: string): Action {
  return { action: 'sign_in_code', code, email };
}

export function deviceSignInAction(deviceName: string): Action {
  return { action: 'device_sign_in', device_name: deviceName };
}

export function deviceSignInStopAction(): Action {
  return { action: 'device_sign_in_stop' };
}

export function signOutAction(everywhere: boolean): Action {
  return { action: 'sign_out', everywhere };
}

export function playAction(title: TitleKey, episode?: EpisodeRef): Action {
  return episode === undefined ? { action: 'play', title } : { action: 'play', episode, title };
}

export function pauseAction(): Action {
  return { action: 'pause' };
}

export function unpauseAction(): Action {
  return { action: 'unpause' };
}

export function seekAction(toMs: number): Action {
  return { action: 'seek', to_ms: toMs };
}

export function selectAudioAction(track: string): Action {
  return { action: 'select_audio', track };
}

export function selectTextAction(track?: string): Action {
  return track === undefined ? { action: 'select_text' } : { action: 'select_text', track };
}

export function nextSubtitleFileAction(): Action {
  return { action: 'next_subtitle_file' };
}

export function setRateAction(percent: number): Action {
  return { action: 'set_rate', percent };
}

export function stopAction(): Action {
  return { action: 'stop' };
}

export function requestAction(method: string, path: string, body?: ArrayBuffer): Action {
  return { action: 'request', method, path, body } as unknown as Action;
}

export function downloadAction(
  op: DownloadOp,
  title: TitleKey,
  episode?: EpisodeRef,
  card?: DownloadCard,
): Action {
  const act: Extract<Action, { action: 'download' }> = { action: 'download', op, title };
  if (episode !== undefined) {
    act.episode = episode;
  }
  if (card !== undefined) {
    act.card = card;
  }
  return act;
}

export function downloadsWifiOnlyAction(on: boolean): Action {
  return { action: 'downloads_wifi_only', on };
}

// --- player commands and driver events -----------------------------------------------------------

export type DriverOpen = Extract<DriverCommand, { op: 'open' }>;
export type DriverSeek = Extract<DriverCommand, { op: 'seek' }>;
export type DriverRate = Extract<DriverCommand, { op: 'rate' }>;
export type DriverVolume = Extract<DriverCommand, { op: 'volume' }>;
export type DriverSelectAudio = Extract<DriverCommand, { op: 'select_audio' }>;
export type DriverSelectText = Extract<DriverCommand, { op: 'select_text' }>;

export function asDriverOpen(cmd: DriverCommand): DriverOpen {
  return cmd as DriverOpen;
}

export function asDriverSeek(cmd: DriverCommand): DriverSeek {
  return cmd as DriverSeek;
}

export function asDriverRate(cmd: DriverCommand): DriverRate {
  return cmd as DriverRate;
}

export function asDriverVolume(cmd: DriverCommand): DriverVolume {
  return cmd as DriverVolume;
}

export function asDriverSelectAudio(cmd: DriverCommand): DriverSelectAudio {
  return cmd as DriverSelectAudio;
}

export function asDriverSelectText(cmd: DriverCommand): DriverSelectText {
  return cmd as DriverSelectText;
}

export function firstFrameDriverEvent(): DriverEvent {
  return { kind: 'first_frame' };
}

export function positionDriverEvent(
  timeMs: number,
  durationMs?: number,
  hasPicture?: boolean,
  videoWidth?: number,
): DriverEvent {
  return {
    kind: 'position',
    time_ms: timeMs,
    duration_ms: durationMs,
    has_picture: hasPicture,
    video_width: videoWidth,
  };
}

export function stalledDriverEvent(): DriverEvent {
  return { kind: 'stalled' };
}

export function endedDriverEvent(): DriverEvent {
  return { kind: 'ended' };
}

export function tracksDriverEvent(audio: Track[], text: Track[]): DriverEvent {
  return { kind: 'tracks', audio, text };
}

export function errorDriverEvent(errorClass: ErrorClass): DriverEvent {
  return { kind: 'error', class: errorClass };
}

export function localOpenCommand(url: string): DriverCommand {
  return { op: 'open', generation: 1, url, headers: {}, start_at_ms: 0 };
}

export function localCloseCommand(): DriverCommand {
  return { op: 'close' };
}

// --- what crosses the ABI ------------------------------------------------------------------------
//
// Both of these are written and read here rather than in the host, for the same reason as
// everything else in this file: `CoreConfig.contract` is typed `WireDate`, a template literal type,
// and `CoreIn.events` is an array of anonymous union members. A host that built either literal in
// an `.ets` file would be writing a type ArkTS cannot name.

const DOWNLOAD_LIST_BYTES = 1_000_000;

/** The config the core is opened with, encoded as protobuf bytes. `WIRE_VERSION` fills contract. */
export function coreConfigBytes(
  app: string,
  deviceClass: DeviceClass,
  form: Form,
  os: string,
  seedHex: string,
  version: string,
  downloadsOnly: boolean = false,
): ArrayBuffer {
  const config: CoreConfig = {
    app,
    class: deviceClass,
    contract: WIRE_VERSION,
    form,
    mode: 'local',
    os,
    seed: seedHex,
    type: 'core_config',
    version,
  };
  if (downloadsOnly) {
    config.layer = {
      boot_id: seedHex,
      storage_bytes: DOWNLOAD_LIST_BYTES,
      downloads_only: true,
    };
  }
  return encode('contract.v1.CoreConfig', config);
}

/** One batch of events, encoded as protobuf bytes for `step`. */
export function coreInBytes(events: Event[], monoMs: number, nowMs: number): ArrayBuffer {
  const input: CoreIn = {
    contract: WIRE_VERSION,
    events,
    mono_ms: monoMs,
    now_ms: nowMs,
    type: 'core_in',
  };
  return encode('contract.v1.CoreIn', input);
}

/** What the core answered, decoded from protobuf bytes. Null when malformed. */
export function readCoreOut(bytes: ArrayBuffer): CoreOut | null {
  try {
    return decode<CoreOut>('contract.v1.CoreOut', bytes);
  } catch {
    return null;
  }
}
