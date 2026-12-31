// The reminder's page, over a title that has not arrived: its poster, the day it comes, and one
// question with two answers. (`reminder/ReminderPage.kt`, `ReminderView.java`)

import { Show, createEffect, createSignal } from "@roku-sdk/solid";

import { tall } from "../art";
import type { TitleDetail } from "../contract";
import type { Word } from "../keys";
import { COLOUR, ROUND, SCREEN_HIGH, SCREEN_WIDE, SUB_EDGE, across, lineStart } from "../numbers";
import type { Shell } from "../ports";
import { REMINDER, ReminderAsk, lineWord, type TitleFocus } from "../title";
import { KEY, comingOn, say, sayBoth } from "../words";
import { Menu, PageHead } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

export function ReminderPage(props: { shell: Shell; data: TitleDetail; focus: TitleFocus; leave: () => void }) {
  const seen = () => props.shell.seen();
  const words = (): Record<string, string> => seen().words;
  const rtl = (): boolean => seen().rtl;
  const scale = (): string => words()[KEY.textScale] ?? "1";
  const ask = new ReminderAsk();
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  // A refused reminder goes back to what it was, and the page says why until the next change.
  createEffect(() => {
    const lost = seen().unsaved;
    if (lost !== null && props.focus.putBack(lost, props.data.title)) bump();
  });
  const why = (): string => seen().unsaved?.why ?? "";

  const when = (): string => comingOn(words(), props.data.available_from, seen().language);
  const lines = () => (
    tick(),
    [{ word: lineWord("remind", props.data, false, words(), props.focus.reminded) }, { word: say(words(), KEY.cancel) }]
  );
  const linesX = SUB_EDGE + REMINDER.posterWide + REMINDER.gap;

  const { ref } = screenRemote({
    read: (word: Word) => {
      const did = ask.press(word);
      if (did === "turn") {
        props.focus.reminded = !props.focus.reminded;
        props.shell.act({
          action: "command",
          command: { command: "remind", on: props.focus.reminded, title: props.data.title },
        });
      }
      bump();
      if (did === "leave") props.leave();
      return true;
    },
    rtl,
    says: () => sayBoth(why(), sayBoth(sayBoth(props.data.name, when()), lines()[ask.at]?.word)),
  });

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <PageHead
        title={props.data.name}
        help={when()}
        rtl={rtl()}
        scale={scale()}
        wide={SCREEN_WIDE - SUB_EDGE * 2}
        quiet={true}
      />
      <group translation={[across(SUB_EDGE, REMINDER.posterWide, rtl()), REMINDER.top]}>
        <rectangle
          width={REMINDER.posterWide}
          height={REMINDER.posterHigh}
          color={COLOUR.raised}
          effect={<effect borderRadius={ROUND.card} />}
        />
        <Show when={tall(props.data.images, REMINDER.posterWide)} keyed>
          {(url: string) => (
            <poster
              width={REMINDER.posterWide}
              height={REMINDER.posterHigh}
              loadWidth={REMINDER.posterWide}
              loadHeight={REMINDER.posterHigh}
              loadDisplayMode="scaleToZoom"
              uri={url}
              effect={<effect borderRadius={ROUND.card} />}
            />
          )}
        </Show>
      </group>
      <Menu
        lines={lines()}
        at={(tick(), ask.at)}
        x={linesX}
        y={REMINDER.top}
        wide={REMINDER.lineWide}
        rtl={rtl()}
        scale={scale()}
      />
      <Show when={why() !== ""}>
        <label
          text={why()}
          translation={[across(linesX, SCREEN_WIDE - SUB_EDGE - linesX, rtl()), REMINDER.top + 150]}
          width={SCREEN_WIDE - SUB_EDGE - linesX}
          horizAlign={lineStart(rtl())}
          maxLines={1}
          font={scaledFont("small", false, scale())}
          color={COLOUR.muted}
        />
      </Show>
    </group>
  );
}
