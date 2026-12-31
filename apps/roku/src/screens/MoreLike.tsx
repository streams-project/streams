// More Like This sub-page of a title (`MoreLike.kt`): show title + facts on the left,
// 4-across portrait PosterGrid on the right.

import { createSignal } from "@roku-sdk/solid";

import { titleAddress } from "../api";
import type { TitleDetail } from "../contract";
import { SEARCH_HEADING_Y, SEARCH_RESULTS_Y, SEARCH_RIGHT_WIDE, SEARCH_RIGHT_X } from "../focus";
import type { Word } from "../keys";
import { COLOUR, PAGE_EDGE, SCREEN_HIGH, SCREEN_WIDE, SUB_NAME, across, lineStart } from "../numbers";
import { SUB_HEAD, factsUnder, lineGap } from "../type";
import type { Shell } from "../ports";
import { MoreLikeFocus } from "../title";
import { KEY, say } from "../words";
import { FactsLine } from "./Parts";
import { PosterGrid } from "./PosterGrid";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

const LEFT_WIDE = 440;

export function MoreLike(props: {
  shell: Shell;
  data: TitleDetail;
  leave: () => void;
}) {
  const seen = () => props.shell.seen();
  const tiles = props.data.more_like_this ?? [];
  const focus = new MoreLikeFocus(tiles);
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  function read(word: Word): boolean {
    const did = focus.press(word);
    bump();
    if (did.kind === "open") {
      props.shell.go(titleAddress(did.title));
      return true;
    }
    if (did.kind === "leave") {
      props.leave();
      return true;
    }
    return true;
  }

  const { ref } = screenRemote({
    read,
    rtl: () => seen().rtl,
    says: () => {
      void tick();
      return tiles[focus.at]?.name ?? say(seen().words, KEY.titleMoreLike);
    },
  });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <label
        text={props.data.name}
        translation={[across(PAGE_EDGE, LEFT_WIDE, rtl(), SCREEN_WIDE), SUB_HEAD.y]}
        width={LEFT_WIDE}
        horizAlign={lineStart(rtl())}
        maxLines={3}
        wrap={true}
        font={scaledFont(SUB_NAME.size, true, scale())}
        color={COLOUR.text}
        lineSpacing={lineGap(SUB_NAME.size, SUB_NAME.line, scale())}
      />
      <FactsLine
        detail={props.data}
        words={seen().words}
        language={seen().language}
        x={PAGE_EDGE}
        y={factsUnder(props.data.name, LEFT_WIDE, 3, scale())}
        rtl={rtl()}
        frame={SCREEN_WIDE}
      />
      <label
        text={say(seen().words, KEY.titleMoreLike)}
        translation={[across(SEARCH_RIGHT_X, SEARCH_RIGHT_WIDE, rtl(), SCREEN_WIDE), SEARCH_HEADING_Y]}
        width={SEARCH_RIGHT_WIDE}
        horizAlign={lineStart(rtl())}
        maxLines={1}
        font={scaledFont(SUB_HEAD.heading, false, scale())}
        color={COLOUR.text}
      />
      <PosterGrid
        tiles={tiles}
        focus={(tick(), focus.at)}
        left={SEARCH_RIGHT_X}
        top={SEARCH_RESULTS_Y}
        words={seen().words}
        rtl={rtl()}
      />
    </group>
  );
}
