// The one seam between a Roku's keys and this surface's six words (plus dedicated media buttons).
//
// Every screen in this folder owns one focusable and paints its own focus from plain state,
// matching `apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Remote.kt:57-69`.
//
// Verified against `@roku-sdk/navigation` v2.20.0 (`focus-boundary.tsx:207-232, 1775-1829`):
//   1. `KeyPressHandler` treats ANY return value other than `bubble` (`Symbol.for("@roku-sdk/navigation/bubble")`)
//      — including `false`! — as "consumed". Unhandled keys and key-release edges must return `bubble`.
//   2. Calling `focusable.focus()` inside `onMount` ensures that when `<Switch><Match>` swaps one
//      screen out and mounts the next, virtual focus immediately transfers to the newly mounted screen.

import { bubble, useFocusable, type FocusId, type KeyPressHandler, type KeyResult } from "@roku-sdk/navigation";
import { onMount } from "@roku-sdk/solid";

import { ROKU_KEYS, mediaWordOf, pressWord, type MediaWord, type Word } from "../keys";

/** Shared initial focus identity passed to `<RootFocusBoundary initialFocus={SCREEN_FOCUS_ID}>`. */
export const SCREEN_FOCUS_ID: FocusId = { id: "active-screen" };

export function screenRemote(options: {
  read: (word: Word) => boolean;
  rtl: () => boolean;
  says?: () => string;
  media?: (word: MediaWord) => boolean;
  focusId?: FocusId;
}) {
  const onKey: Record<string, KeyPressHandler> = {};
  for (const key of ROKU_KEYS) {
    onKey[key] = (press: boolean): KeyResult => {
      if (!press) return bubble;
      if (options.media !== undefined) {
        const mediaWord = mediaWordOf(key);
        if (mediaWord !== null) {
          return options.media(mediaWord) ? undefined : bubble;
        }
      }
      const word = pressWord(key, options.rtl());
      if (word === null) return bubble;
      return options.read(word) ? undefined : bubble;
    };
  }
  const focusable = useFocusable({
    focusId: options.focusId ?? SCREEN_FOCUS_ID,
    onKey,
  });
  onMount(() => {
    focusable.focus();
  });
  return { ...focusable, says: options.says ?? ((): string => "") };
}

/** Picks a Roku system font URI scaled by `language.text_scale` (`1` vs `1.25`). */
export function scaledFont(
  tier: "small" | "medium" | "large" | "xlarge",
  bold = false,
  scaleWord = "1",
): string {
  const parsed = Number(scaleWord);
  const largeScale = Number.isFinite(parsed) && parsed >= 1.15;
  const effective =
    !largeScale
      ? tier
      : tier === "small"
        ? "medium"
        : tier === "medium"
          ? "large"
          : "xlarge";
  switch (effective) {
    case "small":
      return bold ? "font:SmallBoldSystemFont" : "font:SmallSystemFont";
    case "medium":
      return bold ? "font:MediumBoldSystemFont" : "font:MediumSystemFont";
    case "large":
      return bold ? "font:LargeBoldSystemFont" : "font:LargeSystemFont";
    case "xlarge":
      return bold ? "font:ExtraLargeBoldSystemFont" : "font:ExtraLargeSystemFont";
  }
}
