// Profile-owned playback, resume, language, expiry-skipping, and session-coalescing rules.
//
// Mirrors `platform/core/src/player.rs` and `platform/offline/src/queue.rs` so Roku's TypeScript
// core produces the same answers on shared contract parity fixtures without duplicating device-owned
// offline media storage (`platform/offline/src/downloads.rs`).

import type {
  Attempt,
  Command,
  CommandOp,
  DriverCommand,
  EpisodeRef,
  OpAnswer,
  PositionIntent,
  TitleKey,
  Track,
} from "./contract";

/** While playing, position is saved at this interval. (`platform/core/src/player.rs:21`) */
export const HEARTBEAT_MS = 30_000;

/** Positions at or below this threshold are not sent unless restarting. (`player.rs:24,850`) */
export const WORTH_SAVING_MS = 5_000;

/** Auto-started episodes allowed before asking "Still watching?". (`player.rs:34`) */
export const STILL_AFTER = 3;

/** Tail window within which a >60s video is treated as finished on resume. (`server-library/apply.rs:213`) */
export const NEAR_END_TAIL_S = 30;
export const NEAR_END_MIN_DURATION_S = 60;

/** Minimum seconds before a title appears in Continue Watching. (`server-library/apply.rs:144`) */
export const CONTINUE_MIN_S = 15;

/** Completion threshold in percent. (`platform/contract/src/title.rs:30`) */
export const COMPLETED_PERCENT = 95;

/**
 * Ownership boundary between cross-device profile state and device-local media files.
 * Roku participates in all profile-owned watch rules and does not materialize phone/tablet
 * offline download files locally.
 */
export const PLAYBACK_STATE_OWNERSHIP = {
  profileOwned: [
    "watch_position",
    "watch_session_id",
    "continue_watching",
    "audio_language",
    "subtitle_language",
  ] as const,
  deviceOwned: ["local_downloads"] as const,
  rokuLocalDownloadsSupported: false as const,
};

export type PositionCommand = Extract<Command, { command: "position" }>;

/** Completed means 95% or more of a positive known duration. (`contract/src/title.rs:289`) */
export function isCompleted(positionS: number, durationS: number): boolean {
  return durationS > 0 && positionS * 100 >= durationS * COMPLETED_PERCENT;
}

/** True for a video longer than 60s within its final 30s. (`server-library/src/apply.rs:213`) */
export function nearEnd(positionS: number, durationS: number): boolean {
  return durationS > NEAR_END_MIN_DURATION_S && positionS + NEAR_END_TAIL_S >= durationS;
}

/**
 * Resume offset in milliseconds: 0 when unstarted, near the end, or >=95% completed;
 * otherwise `min(positionS, durationS) * 1000`.
 */
export function startAtMs(positionS: number, durationS: number): number {
  if (positionS <= 0 || durationS <= 0) return 0;
  if (nearEnd(positionS, durationS) || isCompleted(positionS, durationS)) return 0;
  return Math.min(positionS, durationS) * 1000;
}

/** True when a position heartbeat/save is worth transmitting. (`player.rs:848-851`) */
export function shouldSavePosition(positionMs: number, intent?: PositionIntent): boolean {
  return positionMs > WORTH_SAVING_MS || intent === "restart";
}

/** True when the player should ask "Still watching?" instead of auto-advancing. (`player.rs:619`) */
export function shouldPromptStillWatching(autoStartedRun: number): boolean {
  return autoStartedRun + 1 >= STILL_AFTER;
}

/** Lowercased host portion of a URL (`https://cdn.example/path` -> `cdn.example`). (`player.rs:40`) */
export function hostOf(url: string): string {
  const idx = url.indexOf("://");
  if (idx < 0) return "";
  const rest = url.slice(idx + 3);
  const slash = rest.indexOf("/");
  return (slash < 0 ? rest : rest.slice(0, slash)).toLowerCase();
}

/** True when an attempt has not passed its `expires_at_ms` wall deadline. (`player.rs:105`) */
export function isAttemptUsable(attempt: Attempt, wallMs: number): boolean {
  return attempt.expires_at_ms === undefined || wallMs < attempt.expires_at_ms;
}

/** First non-expired attempt index, or `null` when every attempt is expired/empty. */
export function firstUsableAttemptIndex(attempts: readonly Attempt[], wallMs: number): number | null {
  for (let i = 0; i < attempts.length; i += 1) {
    const attempt = attempts[i];
    if (attempt !== undefined && isAttemptUsable(attempt, wallMs)) return i;
  }
  return null;
}

/**
 * Next attempt after `failedIndex`, skipping expired attempts, same host, and other non-embed
 * attempts in the same opaque `group`. (`player.rs:109-121`)
 */
export function nextAttemptIndex(
  attempts: readonly Attempt[],
  failedIndex: number,
  wallMs?: number,
): number | null {
  const bad = attempts[failedIndex];
  if (bad === undefined) return null;
  const badHost = hostOf(bad.url);
  const badStream = bad.kind !== "embed";
  for (let i = failedIndex + 1; i < attempts.length; i += 1) {
    const next = attempts[i];
    if (next === undefined) continue;
    const sameGroupStream = badStream && next.kind !== "embed" && next.group === bad.group;
    const usable = wallMs === undefined || isAttemptUsable(next, wallMs);
    if (usable && hostOf(next.url) !== badHost && !sameGroupStream) {
      return i;
    }
  }
  return null;
}

/** Primary language subtag (`pt-BR` / `pt_BR` -> `pt`). (`player.rs:52`) */
export function mainLanguage(tag: string): string {
  const dash = tag.indexOf("-");
  const under = tag.indexOf("_");
  let cut = -1;
  if (dash >= 0 && under >= 0) cut = Math.min(dash, under);
  else if (dash >= 0) cut = dash;
  else if (under >= 0) cut = under;
  return cut < 0 ? tag : tag.slice(0, cut);
}

/** Exact case-insensitive `lang` match first, then primary-subtag match. (`player.rs:57-66`) */
export function trackFor(tracks: readonly Track[], wanted: string): Track | null {
  const wantLower = wanted.toLowerCase();
  for (const track of tracks) {
    if (track.lang !== undefined && track.lang.toLowerCase() === wantLower) {
      return track;
    }
  }
  const wantMain = mainLanguage(wantLower);
  for (const track of tracks) {
    if (track.lang !== undefined && mainLanguage(track.lang.toLowerCase()) === wantMain) {
      return track;
    }
  }
  return null;
}

/**
 * Sets initial audio and subtitle tracks to the profile's saved language defaults.
 * With no subtitle default (or no match), subtitles are turned off if any track is selected.
 * (`player.rs:76-96`)
 */
export function firstTracks(
  audioDefault: string | null | undefined,
  subtitleDefault: string | null | undefined,
  audio: readonly Track[],
  text: readonly Track[],
): DriverCommand[] {
  const commands: DriverCommand[] = [];
  if (audioDefault !== null && audioDefault !== undefined && audioDefault !== "") {
    const sound = trackFor(audio, audioDefault);
    if (sound !== null && sound.selected !== true) {
      commands.push({ op: "select_audio", track: sound.id });
    }
  }
  const words =
    subtitleDefault !== null && subtitleDefault !== undefined && subtitleDefault !== ""
      ? trackFor(text, subtitleDefault)
      : null;
  const showing = text.find((track) => track.selected === true) ?? null;
  const wantedId = words?.id ?? null;
  const showingId = showing?.id ?? null;
  if (wantedId !== showingId) {
    if (wantedId !== null) {
      commands.push({ op: "select_text", track: wantedId });
    } else {
      commands.push({ op: "select_text" });
    }
  }
  return commands;
}

/** Formats a bounded watch session id (`<playId[..48]>-<seq>` or `ws-<seq>`). (`player.rs:883`) */
export function mintWatchSessionId(prefix: string | null | undefined, seq: number): string {
  const base =
    prefix !== null && prefix !== undefined && prefix.length > 0 ? prefix.slice(0, 48) : "ws";
  return `${base}-${seq}`;
}

/** Tracks one active watch session's `watch_session_id` and `PositionIntent` transitions. */
export class WatchSession {
  private seq = 0;
  private title: TitleKey | null = null;
  private episode: EpisodeRef | undefined = undefined;
  private playId: string | null = null;
  private watchSessionId = "";
  private intent: PositionIntent = "progress";
  private started = false;
  private positionMs = 0;
  private durationMs = 0;

  currentId(): string | null {
    return this.title === null ? null : this.watchSessionId;
  }

  currentIntent(): PositionIntent {
    return this.intent;
  }

  isActive(): boolean {
    return this.title !== null;
  }

  start(title: TitleKey, episode?: EpisodeRef, playId?: string): string {
    this.seq += 1;
    this.title = title;
    this.episode = episode;
    this.playId = playId ?? null;
    this.watchSessionId = mintWatchSessionId(this.playId, this.seq);
    this.intent = "progress";
    this.started = false;
    this.positionMs = 0;
    this.durationMs = 0;
    return this.watchSessionId;
  }

  bindPlayId(playId: string): string {
    this.playId = playId;
    if (!this.started && playId !== "") {
      this.watchSessionId = mintWatchSessionId(playId, this.seq);
    }
    return this.watchSessionId;
  }

  markStarted(): void {
    this.started = true;
  }

  setDurationMs(durationMs: number): void {
    if (durationMs > 0) this.durationMs = durationMs;
  }

  restart(baseVersion?: number): PositionCommand | null {
    if (this.title === null) return null;
    this.seq += 1;
    this.watchSessionId = mintWatchSessionId(this.playId, this.seq);
    this.intent = "restart";
    this.positionMs = 0;
    if (!this.started) return null;
    return this.buildCommand(0, this.durationMs, "restart", baseVersion);
  }

  seek(toMs: number, baseVersion?: number): PositionCommand | null {
    if (this.title === null) return null;
    if (toMs === 0 && this.started) {
      return this.restart(baseVersion);
    }
    const clamped = this.durationMs > 0 ? Math.min(toMs, this.durationMs) : Math.max(0, toMs);
    this.positionMs = clamped;
    if (!this.started) return null;
    const oneShotIntent: PositionIntent = this.intent === "restart" ? "restart" : "seek";
    if (!shouldSavePosition(clamped, oneShotIntent)) return null;
    return this.buildCommand(clamped, this.durationMs, oneShotIntent, baseVersion);
  }

  progress(positionMs: number, durationMs: number, baseVersion?: number): PositionCommand | null {
    if (this.title === null) return null;
    this.positionMs = Math.max(0, positionMs);
    if (durationMs > 0) this.durationMs = durationMs;
    if (!this.started || !shouldSavePosition(this.positionMs, this.intent)) return null;
    return this.buildCommand(this.positionMs, this.durationMs, this.intent, baseVersion);
  }

  stop(): void {
    this.title = null;
    this.episode = undefined;
    this.playId = null;
    this.watchSessionId = "";
    this.intent = "progress";
    this.started = false;
    this.positionMs = 0;
    this.durationMs = 0;
  }

  private buildCommand(
    positionMs: number,
    durationMs: number,
    intent: PositionIntent,
    baseVersion?: number,
  ): PositionCommand {
    const out: PositionCommand = {
      command: "position",
      title: this.title as TitleKey,
      position_s: Math.floor(positionMs / 1000),
      duration_s: Math.floor(durationMs / 1000),
      watch_session_id: this.watchSessionId,
      intent,
    };
    if (this.episode !== undefined) out.episode = this.episode;
    if (baseVersion !== undefined) out.base_version = baseVersion;
    return out;
  }
}

/** Wraps a `Command` into a `CommandOp` envelope (`op_id`, `age_ms`). */
export function toCommandOp(opId: string, command: Command, ageMs?: number): CommandOp {
  const base: CommandOp = { ...command, op_id: opId };
  if (ageMs !== undefined) base.age_ms = ageMs;
  return base;
}

interface KeptOp {
  seq: number;
  scope: string;
  op: CommandOp;
  monoMs: number;
  boot: string;
}

function sameEpisode(a: EpisodeRef | undefined, b: EpisodeRef | undefined): boolean {
  if (a === undefined && b === undefined) return true;
  if (a === undefined || b === undefined) return false;
  return a.season === b.season && a.episode === b.episode;
}

/**
 * In-memory session-keyed coalescing queue matching `platform/offline/src/queue.rs`.
 * Coalesces queued `position` ops per `(scope, title, episode, watch_session_id)`, preserving
 * `intent: "restart"` and `base_version` when a restarted session advances, while keeping distinct
 * sessions separate.
 */
export class PositionQueue {
  private ops: KeptOp[] = [];
  private nextSeq = 0;
  private readonly inFlight = new Set<string>();

  enqueue(op: CommandOp, scope: string, boot: string, monoMs: number): void {
    let nextOp = op;
    if (op.command === "position") {
      const posOp = op;
      const replaceIndex = this.ops.findIndex(
        (kept) =>
          kept.scope === scope &&
          !this.inFlight.has(kept.op.op_id) &&
          kept.op.command === "position" &&
          kept.op.title === posOp.title &&
          sameEpisode(kept.op.episode, posOp.episode) &&
          kept.op.watch_session_id === posOp.watch_session_id,
      );
      if (replaceIndex >= 0) {
        const prev = this.ops[replaceIndex]?.op;
        if (prev !== undefined && prev.command === "position") {
          const merged: Extract<CommandOp, { command: "position" }> = { ...posOp };
          if (prev.intent === "restart") merged.intent = "restart";
          if (merged.base_version === undefined && prev.base_version !== undefined) {
            merged.base_version = prev.base_version;
          }
          nextOp = merged;
        }
        this.ops.splice(replaceIndex, 1);
      }
    }
    this.ops.push({
      seq: this.nextSeq,
      scope,
      op: nextOp,
      monoMs,
      boot,
    });
    this.nextSeq += 1;
  }

  batch(scope: string, boot: string, monoMs: number): CommandOp[] {
    if (this.inFlight.size > 0) return [];
    const out: CommandOp[] = [];
    for (const kept of this.ops) {
      if (kept.scope !== scope) continue;
      const ageMs =
        kept.boot === boot && monoMs >= kept.monoMs ? monoMs - kept.monoMs : undefined;
      const emitted: CommandOp = { ...kept.op };
      if (ageMs !== undefined) emitted.age_ms = ageMs;
      else delete emitted.age_ms;
      this.inFlight.add(emitted.op_id);
      out.push(emitted);
    }
    return out;
  }

  acknowledge(answers: readonly OpAnswer[]): void {
    const settled = new Set<string>();
    for (const answer of answers) {
      if (
        answer.outcome === "applied" ||
        answer.outcome === "superseded" ||
        answer.outcome === "rejected"
      ) {
        settled.add(answer.op_id);
      }
    }
    this.ops = this.ops.filter((kept) => !settled.has(kept.op.op_id));
    this.inFlight.clear();
  }

  failed(): void {
    this.inFlight.clear();
  }

  clearScope(scope: string): void {
    this.ops = this.ops.filter((kept) => kept.scope !== scope);
    this.inFlight.clear();
  }

  length(): number {
    return this.ops.length;
  }
}
