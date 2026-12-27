// This app has a server and cannot reach it, said out loud, with a way to try again.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Lost.kt:78-143`. What it says
// and why it is in that order is `src/lost.ts`, which is checked without a Roku; this file draws
// it and knows nothing else.
//
// The hard part of this screen is that it may have no words at all, and `src/lost.ts` carries the
// whole of that. One thing follows from it here: the control stays on the screen even when its
// word has not arrived, because this screen exists for that case, so `Show` wraps the word and
// never the control.

import { Show } from "@roku-sdk/solid";

import { lostSays, lostTrouble, tryAgainWord } from "../lost";
import {
  COLOUR,
  ROUND,
  PAGE_EDGE,
  SCREEN_HIGH,
  SCREEN_WIDE,
  TITLE_NAME_LINE,
} from "../numbers";
import { PILL } from "../parts";
import type { Shell } from "../ports";
import { KEY } from "../words";
import { scaledFont, screenRemote } from "./remote";

/** The sentence, the address, and the control, stacked on the middle of the screen. */
const BODY_WIDE = 1100;
const BUTTON_WIDE = 420;

export function Lost(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  // The address, always: it is the one thing on this screen that did not have to be fetched to be
  // known. A run that was given an address this app refused has `refused` instead (`src/host.ts`).
  const address = () => (seen().server !== "" ? seen().server : seen().refused);

  const { ref } = screenRemote({
    read: (word) => {
      if (word !== "ok") return false;
      props.shell.retry();
      return true;
    },
    rtl: () => seen().rtl,
    says: () => lostSays(seen().words, address()),
  });

  const middle = Math.round((SCREEN_HIGH - TITLE_NAME_LINE * 2) / 2);
  const left = Math.round((SCREEN_WIDE - BODY_WIDE) / 2);
  const buttonLeft = Math.round((SCREEN_WIDE - BUTTON_WIDE) / 2);
  const scale = () => seen().words[KEY.textScale] ?? "1";

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <Show when={lostTrouble(seen().words) !== ""}>
        <label
          text={lostTrouble(seen().words)}
          translation={[left, middle]}
          width={BODY_WIDE}
          horizAlign="center"
          font={scaledFont("large", true, scale())}
          color={COLOUR.text}
        />
      </Show>
      <label
        text={address()}
        translation={[left, middle + TITLE_NAME_LINE]}
        width={BODY_WIDE}
        horizAlign="center"
        font={scaledFont("medium", false, scale())}
        color={COLOUR.muted}
      />
      <rectangle
        width={BUTTON_WIDE}
        height={PILL.high}
        translation={[buttonLeft, middle + TITLE_NAME_LINE * 2 + PAGE_EDGE]}
        color={COLOUR.text}
        effect={<effect borderRadius={ROUND.button(PILL.high)} />}
      />
      <Show when={tryAgainWord(seen().words) !== ""}>
        <label
          text={tryAgainWord(seen().words)}
          translation={[buttonLeft, middle + TITLE_NAME_LINE * 2 + PAGE_EDGE]}
          width={BUTTON_WIDE}
          height={PILL.high}
          horizAlign="center"
          vertAlign="center"
          font={scaledFont("medium", true, scale())}
          color={COLOUR.background}
        />
      </Show>
    </group>
  );
}

// `BODY_WIDE` is the Kotlin's 1100 (`Lost.kt:108`) and `ADDRESS_SIZE` its 32 (`Lost.kt:119`).
// Neither is a measurement and neither could be: the reference has no screen like this, because a
// browser at a server that has gone shows the browser's own error page.
//
// OPEN: of a Roku Label, only `text`, `color`, `translation`, `width` and `lineSpacing` were read
// on Roku's pages, and nothing that sets a font size or aligns a word inside its box. So these
// three lines are drawn at whatever size a Label is and start on the left of their box, where the
// television centres them. The README's "text that fits" item is the same gap, and it is why
// `ADDRESS_SIZE` is used to place a line and not to size one.
