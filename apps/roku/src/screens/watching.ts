// What the player screen decides, apart from the drawing, so it is checked without a Roku.

import type { EpisodeRef } from "../contract";
import type { Stop } from "../ports";
import { isYellow, type SubtitleStyle } from "./saved";

/** How long the controls stay after the last press. (`Watch.kt:83`) */
export const SHOWN_MS = 3_000;

/** How long an ended film waits before the page before it comes back. (`Watch.kt:91`) */
export const ENDED_WAIT_MS = 800;

/**
 * Whether this player can play at another speed than the film's own.
 *
 * It cannot: the video node of the SDK has no field for it (`video.props.ts`), so the choice drew a
 * tick beside 1.5x and the film went on at 1.0x. Until a real Roku shows one that works, the choice
 * is not offered.
 */
export const SPEED_WORKS = false as boolean;

/** One wait at a time. A new one, or [stop], takes the last one back, even on a clock that cannot. */
export class Waiting {
  private turn = 0;
  private held: Stop | null = null;

  constructor(private readonly after: (ms: number, run: () => void) => Stop | undefined) {}

  start(ms: number, run: () => void): void {
    this.stop();
    const mine = this.turn;
    this.held =
      this.after(ms, () => {
        if (mine === this.turn) run();
      }) ?? null;
  }

  stop(): void {
    this.turn += 1;
    this.held?.stop();
    this.held = null;
  }
}

/**
 * What a viewer says went wrong: the website's four kinds, its words for them, the codes the server
 * keeps and its line of detail. (`apps/web/src/surfaces/report.rs`)
 */
export const REPORT_KINDS = [
  { code: "viewer_playback", key: "settings.playback" },
  { code: "viewer_audio", key: "player.audio" },
  { code: "viewer_subtitles", key: "player.subtitles" },
  { code: "viewer_other", key: "player.other" },
] as const;

/** What the player knows at that moment. It names no profile and no account. */
export function reportDetail(title: string, episode: EpisodeRef | undefined, atMs: number, state: string): string {
  const of = episode === undefined ? "" : ` episode=${episode.season}x${episode.episode}`;
  return `title=${title}${of} at_ms=${Math.max(0, Math.round(atMs))} state=${state}`;
}

/** The server keeps reports from members only, and the flag waits for its own words. */
export function reportOffered(profiles: number, words: Readonly<Record<string, string>>): boolean {
  return profiles > 0 && !!words["report.problem"] && !!words["report.sent"];
}

/** This build as a report names it: the channel's version in `roku-config.ts`. */
export const BUILD = "roku 1.0.1";

export interface ReportPanel {
  /** The kind the remote is on. */
  at: number;
  stands: "choosing" | "sending" | "sent" | "failed";
}

export function reportOpened(): ReportPanel {
  return { at: 0, stands: "choosing" };
}

/** One press with the report open: what stands after it, and the code to send, if any. */
export function reportPress(panel: ReportPanel, word: string): { panel: ReportPanel | null; send?: string } {
  if (word === "back") return { panel: null };
  if (panel.stands === "sent") return { panel: word === "ok" ? null : panel };
  if (panel.stands === "sending") return { panel };
  if (word === "up") return { panel: { ...panel, at: Math.max(0, panel.at - 1) } };
  if (word === "down") return { panel: { ...panel, at: Math.min(REPORT_KINDS.length - 1, panel.at + 1) } };
  if (word === "ok") return { panel: { ...panel, stands: "sending" }, send: REPORT_KINDS[panel.at]!.code };
  return { panel };
}

/** What Yes does when the app asks if anybody is still watching: the question comes between two episodes. */
export function stillYes(play: { next_episode?: EpisodeRef } | null | undefined): "next" | "unpause" {
  return play?.next_episode !== undefined ? "next" : "unpause";
}

/**
 * The seek field's next value, in seconds. A field given the value it already has says nothing to
 * the node, so a second seek to the same second is a thousandth of a second further on.
 */
export function seekSeconds(last: number | undefined, toMs: number): number {
  const seconds = Math.max(0, Math.floor(toMs / 1000));
  return seconds === last ? seconds + 0.001 : seconds;
}

/** Where everything over the film stands, on a page of 1920 by 1080. (`Watch.kt`, `Moments.kt`, `TrackStrip.kt`) */
export const PLAYER = {
  spinner: 96,
  top: { x: 120, step: 124, y: 112, size: 72, glyph: 46, wordY: 202, word: 28 },
  name: { y: 96, right: 124, wide: 740, line: 48, size: 34 },
  logo: { y: 446, wide: 440, high: 120 },
  rate: { x: 122, y: 596, high: 62, inset: 22, glyph: 34, gap: 12, beside: 22, size: 28, hintY: 694 },
  play: { x: 262, y: 874, size: 78, glyph: 48 },
  clock: { x: 304, y: 889, wide: 160, high: 48, endX: 1548 },
  bar: { x: 476, y: 910, wide: 1052, high: 6, knob: 20 },
  live: { x: 356, y: 888, high: 48, barX: 492, barWide: 1036 },
  strip: { x: 476, y: 958, high: 54, inset: 24, tick: 26, tickGap: 10, beside: 14, size: 24 },
  report: { wide: 760, pad: 44, head: 72, step: 72, high: 64, size: 30 },
  moment: { right: 124, raised: 230, resting: 96, high: 72, inset: 40 },
  age: { x: 96, y: 260, line: 6, gap: 22, high: 84, size: 38 },
  cue: { wide: 1500, line: 50, across: 20, down: 8, raised: 220, resting: 70 },
} as const;

/** The panel of sounds and subtitles, 72 from each side of the page. (`TrackPanel.kt`) */
export const PANEL = {
  y: 96,
  across: 44,
  down: 36,
  beside: 36,
  inset: 24,
  head: 56,
  gap: 14,
  rows: 93,
  high: 64,
  step: 72,
  tickBox: 28,
  tick: 24,
} as const;

/** The columns of that panel share its width as 0.9, 1.25 and 0.85. */
export function panelColumns(speed: boolean): { col: 0 | 1 | 2; x: number; wide: number }[] {
  const shares = speed ? [0.9, 1.25, 0.85] : [0.9, 1.25];
  const whole = shares.reduce((sum, one) => sum + one, 0);
  const room = 1920 - (72 + PANEL.across) * 2 - PANEL.beside * (shares.length - 1);
  const wides = shares.map((one) => Math.floor((room * one) / whole));
  const at = placesOf(wides, PANEL.beside);
  return wides.map((wide, col) => ({ col: col as 0 | 1 | 2, x: 72 + PANEL.across + at[col]!, wide }));
}

/** Where each of these starts when they stand in a line, `gap` apart. */
export function placesOf(wides: readonly number[], gap: number): number[] {
  let x = 0;
  return wides.map((wide) => {
    const at = x;
    x += wide + gap;
    return at;
  });
}

/** Where the answers of a question over the film start: 24 apart, together in the middle of the page. */
export function pairPlaces(wides: readonly number[]): number[] {
  const line = wides.reduce((sum, wide) => sum + wide, 0) + 24 * (wides.length - 1);
  return placesOf(wides, 24).map((x) => Math.round((1920 - line) / 2) + x);
}

/** Where the knob stands on the line, which it never leaves. */
export function knobAt(share: number): number {
  const { wide, knob } = PLAYER.bar;
  return Math.round(Math.min(wide - knob, Math.max(0, wide * share - knob / 2)));
}

/** How many lines of a column the sound and subtitles panel has room for. */
export const PANEL_ROWS = 10;

/** How many lines are above the top of a column when the remote is on `row`. */
export function panelPushed(row: number): number {
  return Math.max(0, row - (PANEL_ROWS - 1));
}

/** How the subtitle over the film is drawn. (`SideWords.swift`, `Subtitles.swift`) */
export function cueLook(style: SubtitleStyle): {
  size: number;
  /** The size against the middle one, for the room the words take. */
  grow: number;
  yellow: boolean;
  /** How dark the plate under the words is, in percent. */
  dark: number;
} {
  const grow = style.size === "0" ? 0.8 : style.size === "2" ? 1.3 : 1;
  return {
    size: Math.round(40 * grow),
    grow,
    yellow: isYellow(style),
    dark: style.background === "black" ? 92 : 60,
  };
}

export type TopControl = "back" | "restart" | "next" | "episodes" | "report";

/** The controls at the top of the film, in the order of the other televisions. A live one cannot be moved about in. */
export function topControlsOf(of: { seekable: boolean; next: boolean; episodes: boolean; report: boolean }): TopControl[] {
  const out: TopControl[] = ["back"];
  if (of.seekable) {
    out.push("restart");
    if (of.next) out.push("next");
    if (of.episodes) out.push("episodes");
  }
  if (of.report) out.push("report");
  return out;
}

/** Whether there is another episode to choose: an episode is playing and its own series' seasons are in hand. */
export function episodesOffered(
  play: { title: string; episode?: EpisodeRef } | null | undefined,
  detail: { title: string; seasons?: readonly unknown[] } | null | undefined,
): boolean {
  return play?.episode !== undefined && detail?.title === play.title && (detail?.seasons?.length ?? 0) > 0;
}

/** Choosing the episode that is playing goes back to it rather than starting it again. */
export function isPlaying(on: EpisodeRef | undefined, season: number, episode: number): boolean {
  return on?.season === season && on.episode === episode;
}
