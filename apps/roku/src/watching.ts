// What the player screen decides, apart from the drawing, so it is checked without a Roku.

import type { EpisodeRef } from "./contract";
import type { Stop } from "./ports";
import { isYellow, type SubtitleStyle } from "./settings";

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

/** How many lines of a column the sound and subtitles panel has room for. */
export const PANEL_ROWS = 9;

/** How many lines are above the top of a column when the remote is on `row`. */
export function panelPushed(row: number): number {
  return Math.max(0, row - (PANEL_ROWS - 1));
}

/** How the subtitle over the film is drawn. (`SideWords.swift`, `Subtitles.swift`) */
export function cueLook(style: SubtitleStyle): {
  font: "medium" | "large" | "xlarge";
  /** The size against the middle one, for the room the words take. */
  grow: number;
  yellow: boolean;
  /** How dark the plate under the words is, in percent. */
  dark: number;
} {
  return {
    font: style.size === "0" ? "medium" : style.size === "2" ? "xlarge" : "large",
    grow: style.size === "0" ? 0.8 : style.size === "2" ? 1.3 : 1,
    yellow: isYellow(style),
    dark: style.background === "black" ? 92 : 60,
  };
}
