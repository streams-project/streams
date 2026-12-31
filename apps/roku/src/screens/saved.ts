// What the Settings page decides, apart from the drawing, so it is checked without a Roku.
//
// The values are the ones every app saves (`apps/android/surfaces/tv/.../settings/Settings.kt`,
// `SettingsRows.swift`, `settings.cpp`). A profile is used on more than one device, so a word of
// this app's own here would read as nothing on all the others.

import type { Word } from "../keys";

/** The sections of Settings, the same seven for every profile and in the order of `SettingsRows.kt`. */
export const SETTINGS_SECTIONS = ["playback", "languages", "subtitles", "history", "devices", "account", "about"] as const;

/** Subtitles off, as a language: the empty one. */
export const OFF = "";

export interface SubtitleStyle {
  /** `0` small, `1` medium, `2` large. */
  size: string;
  color: string;
  background: string;
}

const WHITE = "#ffffff";
const YELLOW = "#ffff00";
/** Every way an app has written yellow. The phones write the second. */
const YELLOWS: readonly string[] = [YELLOW, "#ffd54f", "yellow"];

/** The yellow of the subtitles themselves, as a Roku writes it. It is no colour of the page. */
export const SUBTITLE_YELLOW = "0xffff00ff";

/** The saved look, or the look a profile starts with. */
export function styleOf(saved: Record<string, string> | undefined): SubtitleStyle {
  const size = saved?.["size"] ?? "";
  return {
    size: size === "0" || size === "2" ? size : "1",
    color: YELLOWS.includes((saved?.["color"] ?? "").toLowerCase()) ? YELLOW : WHITE,
    background: saved?.["background"] === "black" ? "black" : "none",
  };
}

export function isYellow(style: SubtitleStyle): boolean {
  return style.color === YELLOW;
}

/** The look after OK on one of its three lines. */
export function nextStyle(style: SubtitleStyle, line: keyof SubtitleStyle): SubtitleStyle {
  switch (line) {
    case "size":
      return { ...style, size: style.size === "0" ? "1" : style.size === "1" ? "2" : "0" };
    case "color":
      return { ...style, color: isYellow(style) ? WHITE : YELLOW };
    case "background":
      return { ...style, background: style.background === "black" ? "none" : "black" };
  }
}

/** The look as the text the `setting` command carries. */
export function styleText(style: SubtitleStyle): string {
  return JSON.stringify({ size: style.size, color: style.color, background: style.background });
}

/** How many lines a column of the language grid holds. (`TickGrid.kt:23`) */
export const GRID_LINES = 8;

/**
 * One press on the language grid of `count` languages. Cancel sits below them, at `count`.
 * (`EditSteps.kt:231-249`)
 */
export function gridStep(at: number, count: number, word: Word): { at: number } | "choose" | "leave" {
  const onCancel = at >= count;
  switch (word) {
    case "up":
      if (onCancel) return { at: Math.max(0, Math.min(GRID_LINES, count) - 1) };
      return { at: at % GRID_LINES > 0 ? at - 1 : at };
    case "down":
      if (onCancel) return { at };
      return { at: at % GRID_LINES === GRID_LINES - 1 || at === count - 1 ? count : at + 1 };
    case "left":
      return !onCancel && at >= GRID_LINES ? { at: at - GRID_LINES } : "leave";
    case "right":
      return { at: !onCancel && at + GRID_LINES < count ? at + GRID_LINES : at };
    case "ok":
      return onCancel ? "leave" : "choose";
    case "back":
      return "leave";
  }
}

/** How many lines are above the top of the list when the remote is on `line`. (`Settings.kt`) */
export function pushedUp(line: number): number {
  return Math.max(0, line - 7);
}
