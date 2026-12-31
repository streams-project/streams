// Languages in four columns, with a tick on the one in use and Cancel below. Settings and Edit
// Profile share it. (`EditSteps.kt`, `TickGrid.kt`)

import { For, Show } from "@roku-sdk/solid";

import type { Language } from "../contract";
import { ICON, icon } from "../icons";
import { COLOUR, ROUND, SUB_EDGE, across, lineStart } from "../numbers";
import { LANGUAGE_GRID } from "../parts";
import { KEY, say } from "../words";
import { Pill, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { GRID_LINES } from "./saved";

export function LanguageGrid(props: {
  list: Language[];
  at: number;
  ticked: number;
  words: Record<string, string>;
  rtl: boolean;
  scale: string;
}) {
  const cancel = () => say(props.words, KEY.cancel);
  return (
    <group>
      <For each={props.list}>
        {(one: Language, idx: () => number) => {
          const on = () => idx() === props.at;
          const ink = () => (on() ? COLOUR.background : COLOUR.text);
          const x = () => LANGUAGE_GRID.columns[Math.floor(idx() / GRID_LINES)] ?? LANGUAGE_GRID.columns[3];
          const y = () => LANGUAGE_GRID.top + (idx() % GRID_LINES) * LANGUAGE_GRID.step;
          return (
            <group translation={[across(x(), LANGUAGE_GRID.wide, props.rtl), y()]}>
              <Show when={on()}>
                <rectangle
                  width={LANGUAGE_GRID.wide}
                  height={LANGUAGE_GRID.high}
                  color={COLOUR.focus}
                  effect={<effect borderRadius={ROUND.button(LANGUAGE_GRID.high)} />}
                />
              </Show>
              <Show when={idx() === props.ticked}>
                <poster
                  width={LANGUAGE_GRID.tick}
                  height={LANGUAGE_GRID.tick}
                  translation={[
                    across(LANGUAGE_GRID.tickX, LANGUAGE_GRID.tick, props.rtl, LANGUAGE_GRID.wide),
                    (LANGUAGE_GRID.high - LANGUAGE_GRID.tick) / 2,
                  ]}
                  blendColor={ink()}
                  uri={icon(ICON.check)}
                />
              </Show>
              <label
                text={one.name}
                translation={[across(LANGUAGE_GRID.wordsX, LANGUAGE_GRID.wordsWide, props.rtl, LANGUAGE_GRID.wide), 0]}
                width={LANGUAGE_GRID.wordsWide}
                height={LANGUAGE_GRID.high}
                horizAlign={lineStart(props.rtl)}
                vertAlign="center"
                maxLines={1}
                font={scaledFont("medium", on(), props.scale)}
                color={ink()}
              />
            </group>
          );
        }}
      </For>
      <Pill
        word={cancel()}
        on={props.at >= props.list.length}
        x={across(SUB_EDGE, pillWide(cancel(), null, props.scale), props.rtl)}
        y={LANGUAGE_GRID.cancelY}
        scale={props.scale}
        rtl={props.rtl}
      />
    </group>
  );
}
