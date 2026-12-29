// The three small parts more than one screen draws: the facts line, the large button, the marks on
// a tile.
//
// Ports of `apps/android/surfaces/tv/src/main/java/streams/tv/parts/Facts.java:30-73`,
// `parts/Badges.java:34-70` and `tv/src/main/kotlin/streams/tv/parts/Pill.kt:30-53`. Every number
// they lay out with is in `src/parts.ts`, beside the line it came from; this file holds none.
//
// WHAT IS VERIFIED HERE. Only the elements and fields read on Roku's own pages on 2026-11-12, as
// `src/screens/Rows.tsx` says at its head: `<group translation>`, `<rectangle width height color>`,
// `<label text color translation>`, `<poster uri width height blendColor audioGuideText>`.
//
// WHAT IS MISSING AND WHY, both the same gap `Rows.tsx` already carries:
//   * The dot between two facts is round in the Kotlin (`Facts.java:63` draws it with
//     `Round.round`) and square here, and so is a badge's plate and a button's pill, because a
//     Rectangle has no corner radius and Poster's page says rounded corners come from an `effect`
//     node whose field list was not read.
//   * A word's width cannot be asked of a Roku before it is drawn, so where the next thing along a
//     line starts is an estimate from `src/type.ts`, in one place, named as one.

import { Tween } from "@roku-sdk/components";
import { For, Show, untrack, type JSX } from "@roku-sdk/solid";

import type { Badge, TitleDetail } from "../contract";
import { badgeWords } from "../badges";
import { facts as factsOf } from "../facts";
import { COLOUR, ROUND, across, alongLine } from "../numbers";
import { BADGE, FACTS, PILL, badgeHigh, black } from "../parts";
import { textWide, laidOut } from "../type";
import { KEY } from "../words";
import { scaledFont } from "./remote";

/**
 * Smoothly animates a group's `translation` on the Roku render thread via RSG 2.0 `<Tween>`.
 * Uses `outCubic`, the closest built-in Roku easing to the TV surface glide curve (`GLIDE`),
 * since RSG 2.0 has no arbitrary cubic-bezier curve.
 */
export function SlideGroup(props: {
  x: number;
  y: number;
  ms: number;
  children: JSX.Element;
}) {
  let node: unknown;
  const startX = untrack(() => props.x);
  const startY = untrack(() => props.y);
  return (
    <group>
      <group ref={(el: unknown) => { node = el; }} translation={[startX, startY]}>
        {props.children}
      </group>
      <Tween
        targetNode={() => node}
        field="translation"
        axis="all"
        targetVector={[props.x, props.y]}
        duration={props.ms / 1000}
        easeFunction="outCubic"
      />
    </group>
  );
}

/**
 * The line of facts about a title, in one order on every screen: genre, year, length, age.
 *
 * The order is `src/facts.ts`'s, which mirrors `parts/Facts.kt:37-48` and is held to the contract's
 * own fixtures. Nothing here re-derives it: a view that did would be a second place the order
 * lives (`Facts.java:19-25`).
 *
 * The dots carry no word, so they are drawn and never announced: a line that spoke them would read
 * "Drama dot 2024 dot one hour forty-one minutes".
 */
export function FactsLine(props: {
  detail: TitleDetail;
  words: Record<string, string>;
  language: string;
  x: number;
  y: number;
  /**
   * True on a right to left page. The line then starts `x` from the right of a frame `frame` wide
   * and runs leftwards, and each dot sits on the far side of the word it follows.
   */
  rtl?: boolean;
  frame?: number;
}) {
  const said = (): string[] => factsOf(props.detail, props.words, props.language);
  const scaleFactor = (): number => {
    const n = Number(props.words[KEY.textScale] ?? "1");
    return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  };
  const size = (): number => Math.round(30 * scaleFactor());
  const line = () => laidOut(said(), size(), FACTS.side * 2 + FACTS.dot);
  const rtl = (): boolean => props.rtl === true;
  const places = (): { word: string; x: number; w: number; dot: number }[] => {
    const words = said();
    const { at, wide } = line();
    const wides = words.map((word) => textWide(word, size()));
    const xs = alongLine(at, wides, wide, rtl());
    return words.map((word, index) => {
      const x = xs[index] ?? 0;
      const w = wides[index] ?? 0;
      const dot = rtl() ? x + w + FACTS.side : x - FACTS.side - FACTS.dot;
      return { word, x, w, dot };
    });
  };
  return (
    <group translation={[across(props.x, line().wide, rtl(), props.frame), props.y]}>
      <For each={places()}>
        {(place: { word: string; x: number; w: number; dot: number }, index: () => number) => (
          <group>
            <Show when={index() > 0}>
              <rectangle
                translation={[place.dot, Math.round((size() - FACTS.dot) / 2)]}
                width={FACTS.dot}
                height={FACTS.dot}
                color={COLOUR.muted}
                effect={<effect borderRadius={FACTS.dot} />}
              />
            </Show>
            <label
              text={place.word}
              translation={[place.x, 0]}
              width={rtl() ? place.w : undefined}
              horizAlign={rtl() ? "right" : "left"}
              color={COLOUR.text}
              font={scaledFont("small", false, props.words[KEY.textScale])}
            />
          </group>
        )}
      </For>
    </group>
  );
}

/** How wide the facts line comes to, for a caller that has to fit something beside it. */
export function factsWide(detail: TitleDetail, words: Record<string, string>, language: string): number {
  return laidOut(factsOf(detail, words, language), FACTS.size, FACTS.side * 2 + FACTS.dot).wide;
}

/**
 * A large button. In focus it turns white, as every other television surface draws it.
 *
 * A button with no word at all draws nothing rather than an empty white shape: `Pill.kt:40` returns
 * there, and note 206 measured what the other reading looks like on a real device - a `Pill("")` on
 * black with every word around it missing. The icon beside the word is decoration: it repeats the
 * word, so it carries no reading of its own.
 */
export function Pill(props: {
  word: string;
  on: boolean;
  icon?: string;
  x: number;
  y: number;
  fillOn?: string;
  inkOn?: string;
  scale?: string;
  /** True on a right to left page: the icon sits after the word, at the pill's right. */
  rtl?: boolean;
}) {
  const scaleFactor = (): number => {
    const n = Number(props.scale ?? "1");
    return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  };
  const wide = (): number =>
    Math.round(textWide(props.word, PILL.size) * scaleFactor()) +
    PILL.inset * 2 +
    (props.icon === undefined ? 0 : PILL.icon + PILL.gap);
  const wordWide = (): number => Math.max(40, wide() - PILL.inset * 2 - PILL.icon - PILL.gap);
  const ink = (): string => (props.on ? (props.inkOn ?? COLOUR.background) : COLOUR.text);
  return (
    <Show when={props.word !== "" || props.icon !== undefined}>
      <group translation={[props.x, props.y]}>
        <rectangle
          width={wide()}
          height={PILL.high}
          color={props.on ? (props.fillOn ?? COLOUR.focus) : COLOUR.tabHere}
          effect={<effect borderRadius={ROUND.button(PILL.high)} />}
        />
        <Show when={props.icon} keyed>
          {(name: string) => (
            <poster
              width={PILL.icon}
              height={PILL.icon}
              translation={[across(PILL.inset, PILL.icon, props.rtl === true, wide()), (PILL.high - PILL.icon) / 2]}
              blendColor={ink()}
              uri={name}
            />
          )}
        </Show>
        <label
          text={props.word}
          translation={[
            props.icon === undefined ? 0 : across(PILL.inset + PILL.icon + PILL.gap, wordWide(), props.rtl === true, wide()),
            0,
          ]}
          width={props.icon === undefined ? wide() : wordWide()}
          height={PILL.high}
          horizAlign={props.icon === undefined ? "center" : props.rtl === true ? "right" : "left"}
          vertAlign="center"
          font={scaledFont("medium", true, props.scale)}
          color={ink()}
        />
      </group>
    </Show>
  );
}

/** How wide a button comes to, so the one beside it knows where to start. */
export function pillWide(word: string, icon: string | null, scale = "1"): number {
  const n = Number(scale);
  const factor = Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  return Math.round(textWide(word, PILL.size) * factor) + PILL.inset * 2 + (icon === null ? 0 : PILL.icon + PILL.gap);
}

/**
 * The marks on a tile, as small plates at its bottom left.
 *
 * Handed words and never a `Badge`: turning one into the other is `src/badges.ts`, for the reason
 * `Badges.java:17-27` gives. A tile with no badge that carries a word draws nothing at all, so an
 * empty list leaves no plate on the artwork.
 */
export function TileBadges(props: {
  badges: Badge[] | undefined;
  words: Record<string, string>;
  x: number;
  y: number;
  /** True on a right to left page: the plates start `x` from the right of a frame `frame` wide. */
  rtl?: boolean;
  frame?: number;
  /**
   * True to anchor at the trailing edge of the frame (bottom-right in LTR, bottom-left in RTL),
   * matching Hero and OpenCard in the TV reference so badges stay clear of the title logo/name.
   */
  end?: boolean;
  /** True on Top 10 ranked rows where the outlined numeral already announces the rank. */
  stripRanked?: boolean;
}) {
  const scaleFactor = (): number => {
    const n = Number(props.words[KEY.textScale] ?? "1");
    return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  };
  const filtered = (): Badge[] | undefined =>
    props.stripRanked === true
      ? (props.badges ?? []).filter((badge) => badge.kind !== "ranked")
      : props.badges;
  const plateWide = (word: string): number =>
    Math.round(textWide(word, BADGE.size) * scaleFactor()) + BADGE.across * 2;
  const plateHigh = (): number => Math.round(badgeHigh() * scaleFactor());
  const lineWide = (): number => {
    const said = badgeWords(filtered(), props.words);
    if (said.length === 0) return 0;
    return said.reduce((sum, word) => sum + plateWide(word), 0) + BADGE.gap * (said.length - 1);
  };
  const places = (): { word: string; x: number }[] => {
    const said = badgeWords(filtered(), props.words);
    const wides = said.map(plateWide);
    const at: number[] = [];
    let cursor = 0;
    for (const w of wides) {
      at.push(cursor);
      cursor += w + BADGE.gap;
    }
    const xs = alongLine(at, wides, lineWide(), props.rtl === true);
    return said.map((word, index) => ({ word, x: xs[index] ?? 0 }));
  };
  const placeMirror = (): boolean => (props.end === true ? props.rtl !== true : props.rtl === true);
  return (
    <Show when={places().length > 0}>
      <group translation={[across(props.x, lineWide(), placeMirror(), props.frame), props.y]}>
        <For each={places()}>
          {(place: { word: string; x: number }) => (
            <group translation={[place.x, 0]}>
              <rectangle
                width={plateWide(place.word)}
                height={plateHigh()}
                color={black(BADGE.plate)}
                effect={<effect borderRadius={ROUND.chip} />}
              />
              <label
                text={place.word}
                translation={[BADGE.across, 0]}
                width={plateWide(place.word) - BADGE.across * 2}
                height={plateHigh()}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("small", true, props.words[KEY.textScale])}
                color={COLOUR.text}
              />
            </group>
          )}
        </For>
      </group>
    </Show>
  );
}
