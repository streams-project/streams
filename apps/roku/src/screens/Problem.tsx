// Problem screens for `target === "not_found"` and `target === "upgrade"` (`Problem.kt`).

import { Show } from "@roku-sdk/solid";

import { ADDRESS } from "../contract";
import { COLOUR, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import type { Shell } from "../ports";
import { KEY, say } from "../words";
import { Pill, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

export function Problem(props: { shell: Shell; kind: "not_found" | "upgrade" }) {
  const seen = () => props.shell.seen();
  const words = () => seen().words;
  const scale = () => words()[KEY.textScale] ?? "1";
  const rtl = () => seen().rtl;

  const title = () =>
    say(words(), props.kind === "not_found" ? KEY.problemNotFound : KEY.problemUpgrade);
  const help = () =>
    say(words(), props.kind === "not_found" ? KEY.problemNotFoundHelp : KEY.problemUpgradeHelp);
  const actionWord = () =>
    say(words(), props.kind === "not_found" ? KEY.navHome : KEY.problemRetry);

  const { ref } = screenRemote({
    read: (word) => {
      if (word === "ok") {
        if (props.kind === "not_found") props.shell.go(ADDRESS.HOME);
        else props.shell.retry();
        return true;
      }
      if (word === "back") {
        props.shell.back();
        return true;
      }
      return true;
    },
    rtl,
    says: () => `${title()}\n${actionWord()}`,
  });

  const btnW = () => pillWide(actionWord(), null, scale());

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <label
        text={title()}
        translation={[360, 360]}
        width={1200}
        horizAlign="center"
        wrap={true}
        maxLines={2}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />
      <Show when={help() !== ""}>
        <label
          text={help()}
          translation={[360, 444]}
          width={1200}
          horizAlign="center"
          wrap={true}
          maxLines={3}
          font={scaledFont("medium", false, scale())}
          color={COLOUR.muted}
        />
      </Show>
      <Pill
        word={actionWord()}
        on={true}
        x={Math.round((SCREEN_WIDE - btnW()) / 2)}
        y={576}
        scale={scale()}
        rtl={rtl()}
      />
    </group>
  );
}
