// The letters of a page that asks for a name or a password. (`parts/Keyboard.kt`)

import { For, Show, createMemo, untrack } from "@roku-sdk/solid";

import type { Cap, CapPress, KeyboardFocus } from "../focus";
import { ICON, icon } from "../icons";
import { COLOUR, ROUND, SUB_EDGE, across } from "../numbers";
import { LETTERS, white } from "../parts";
import { KEY, say, sayBoth } from "../words";
import { scaledFont } from "./TypeFace";

const KEY_ICONS: Partial<Record<CapPress["kind"], string>> = {
  shift: ICON.shift,
  space: ICON.space,
  erase: ICON.erase,
};

/** What the key under the remote is called. */
export function capSays(cap: Cap, words: Record<string, string>, done: string): string {
  switch (cap.press.kind) {
    case "shift":
      return say(words, KEY.sayShift);
    case "space":
      return say(words, KEY.saySpace);
    case "erase":
      return say(words, KEY.sayDelete);
    case "cancel":
      return say(words, KEY.cancel);
    case "done":
      return done;
    default:
      return cap.mark ?? "";
  }
}

/** What a screen reader hears on a page of letters: the refusal or the heading, then the key. */
export function lettersSay(before: string, keys: KeyboardFocus, words: Record<string, string>, done: string): string {
  return sayBoth(before, capSays(keys.here, words, done));
}

export function Keyboard(props: {
  /** Read again at every press: the letters are a plain object. */
  keys: () => KeyboardFocus;
  words: Record<string, string>;
  done: string;
  rtl: boolean;
  scale: string;
}) {
  // The keys are built again only when the page of letters or Shift changes, not at every press.
  const which = createMemo(() => `${props.keys().page} ${props.keys().upper}`);
  const rows = createMemo(() => {
    which();
    return untrack(() => props.keys().rows());
  });
  return (
    <group translation={[across(SUB_EDGE, LETTERS.wide, props.rtl), LETTERS.top]}>
      <rectangle
        width={LETTERS.wide}
        height={LETTERS.high}
        color={white(8)}
        effect={<effect borderRadius={ROUND.panel} borderWidth={1} borderColor={white(25)} />}
      />
      <For each={rows()}>
        {(caps: Cap[], row: () => number) => (
          <For each={caps}>
            {(cap: Cap) => {
              const pill = cap.press.kind === "cancel" || cap.press.kind === "done";
              const on = () => props.keys().row === row() && props.keys().here.column === cap.column;
              const wide = pill ? LETTERS.pillWide : cap.span * LETTERS.step - (LETTERS.step - LETTERS.key);
              const high = pill ? LETTERS.pillHigh : LETTERS.key;
              const x = pill ? (cap.press.kind === "cancel" ? 0 : LETTERS.doneX) : cap.column * LETTERS.step;
              const ink = () => (on() ? COLOUR.background : COLOUR.text);
              const drawn = KEY_ICONS[cap.press.kind];
              const word = () =>
                cap.press.kind === "cancel" ? say(props.words, KEY.cancel) : cap.press.kind === "done" ? props.done : cap.mark;
              return (
                <group
                  translation={[
                    across(LETTERS.insetX + x, wide, props.rtl, LETTERS.wide),
                    LETTERS.insetY + (pill ? LETTERS.pillY : row() * LETTERS.step),
                  ]}
                >
                  <rectangle
                    width={wide}
                    height={high}
                    color={on() ? COLOUR.focus : white(16)}
                    effect={<effect borderRadius={pill ? ROUND.button(high) : ROUND.key} />}
                  />
                  <Show
                    when={drawn}
                    keyed
                    fallback={
                      <label
                        text={word() ?? ""}
                        width={wide}
                        height={high}
                        horizAlign="center"
                        vertAlign="center"
                        maxLines={1}
                        font={scaledFont("small", pill, pill ? props.scale : "1")}
                        color={ink()}
                      />
                    }
                  >
                    {(name: string) => (
                      <poster
                        width={LETTERS.icon}
                        height={LETTERS.icon}
                        translation={[Math.round((wide - LETTERS.icon) / 2), Math.round((high - LETTERS.icon) / 2)]}
                        blendColor={ink()}
                        uri={icon(name)}
                      />
                    )}
                  </Show>
                </group>
              );
            }}
          </For>
        )}
      </For>
    </group>
  );
}
