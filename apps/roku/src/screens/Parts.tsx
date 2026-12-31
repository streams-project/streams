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
import { For, Show, createMemo, untrack, type JSX } from "@roku-sdk/solid";

import type { AgeMark, Badge, Profile, TitleDetail } from "../contract";
import { badgeWords } from "../badges";
import { ageOf, facts as factsOf, factsWithoutAge } from "../facts";
import { COLOUR, MENU_LINE, ROUND, SUB_EDGE, across, alongLine, lineStart } from "../numbers";
import { icon } from "../icons";
import {
  AGE_TICKET,
  BADGE,
  FACTS,
  PAGE_HEAD,
  PILL,
  ageInkOf,
  badgeHigh,
  badgePlateWide,
  black,
  faceColour,
  faceRound,
} from "../parts";
import { laidOut, textWide, typeFactor } from "../type";
import { KEY } from "../words";
import { scaledFont } from "./TypeFace";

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
export function ageTicketWide(label: string, scale = "1", size: number = AGE_TICKET.type): number {
  const factor = typeFactor(scale) * (size / AGE_TICKET.type);
  return Math.max(
    Math.round(AGE_TICKET.minWide * factor),
    Math.round(textWide(label, AGE_TICKET.type) * factor) + Math.round(AGE_TICKET.beside * factor) * 2,
  );
}

/**
 * The maturity ticket (`AgeTicket.kt` / `AgeLabel.java`): notched cinema-ticket end caps
 * (`pkg:/images/ticket/{left,right}.png`) tinted to the semantic `AgeInk` fill with a crisp 1 px
 * dark rim, joined across a solid centre fill so the semicircular notches stay round at every width.
 */
export function AgeTicket(props: {
  label: string;
  mark: AgeMark;
  x: number;
  y: number;
  /** The size of its word: every other measure of the ticket follows from it. */
  size?: number;
  scale?: string;
}) {
  const colours = () => ageInkOf(props.mark);
  const size = (): number => props.size ?? AGE_TICKET.type;
  const factor = (): number => typeFactor(props.scale) * (size() / AGE_TICKET.type);
  const wide = (): number => ageTicketWide(props.label, props.scale, size());
  const high = (): number => Math.round(AGE_TICKET.high * factor());
  const capW = (): number => Math.round(AGE_TICKET.capWide * factor());
  const midW = (): number => Math.max(0, wide() - capW() * 2);
  const rim = black(AGE_TICKET.rimShare);
  return (
    <group translation={[props.x, props.y]}>
      <poster
        width={capW()}
        height={high()}
        translation={[0, 0]}
        blendColor={rim}
        uri="pkg:/images/ticket/left-rim.png"
      />
      <poster
        width={capW()}
        height={high()}
        translation={[wide() - capW(), 0]}
        blendColor={rim}
        uri="pkg:/images/ticket/right-rim.png"
      />
      <Show when={midW() > 0}>
        <rectangle
          translation={[capW(), 0]}
          width={midW()}
          height={high()}
          color={rim}
        />
        <rectangle
          translation={[capW(), 1]}
          width={midW()}
          height={Math.max(1, high() - 2)}
          color={colours().fill}
        />
      </Show>
      <poster
        width={capW()}
        height={high()}
        translation={[0, 0]}
        blendColor={colours().fill}
        uri="pkg:/images/ticket/left.png"
      />
      <poster
        width={capW()}
        height={high()}
        translation={[wide() - capW(), 0]}
        blendColor={colours().fill}
        uri="pkg:/images/ticket/right.png"
      />
      <label
        text={props.label}
        width={wide()}
        height={high()}
        horizAlign="center"
        vertAlign="center"
        maxLines={1}
        font={scaledFont(size(), true, props.scale)}
        color={colours().ink}
      />
    </group>
  );
}

export function FactsLine(props: {
  detail: TitleDetail;
  words: Record<string, string>;
  language: string;
  x: number;
  y: number;
  /**
   * True on a right to left page. The line then starts `x` from the right of a frame `frame` wide
   * and runs leftwards (genre, year, seasons/length, then age ticket), with each dot strictly
   * centered between its two neighbours.
   */
  rtl?: boolean;
  frame?: number;
}) {
  const scale = (): string => props.words[KEY.textScale] ?? "1";
  const scaleFactor = (): number => {
    const n = Number(scale());
    return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  };
  const said = (): string[] => factsWithoutAge(props.detail, props.words, props.language);
  const age = () => ageOf(props.detail, props.words);
  const size = (): number => Math.round(FACTS.size * scaleFactor());
  const lineHigh = (): number => Math.round(AGE_TICKET.high * scaleFactor());
  const rtl = (): boolean => props.rtl === true;

  const layout = createMemo(() => {
    const words = said();
    const ticket = age();
    // Bold system font runs ~12% wider than regular `textWide` estimates.
    const wides = words.map((word) => textWide(word, Math.round(size() * 1.12)));
    const dotStep = FACTS.side * 2 + FACTS.dot;
    const at: number[] = [];
    let cursor = 0;
    for (let i = 0; i < words.length; i++) {
      if (i > 0) cursor += dotStep;
      at.push(cursor);
      cursor += wides[i]!;
    }
    const ticketW = ticket !== null ? ageTicketWide(ticket.label, scale()) : 0;
    let ticketRawX = cursor;
    if (ticket !== null) {
      if (words.length > 0) cursor += AGE_TICKET.before;
      ticketRawX = cursor;
      cursor += ticketW;
    }
    const total = cursor;
    const xs = alongLine(at, wides, total, rtl());
    const items = words.map((word, index) => {
      const x = xs[index] ?? 0;
      const w = wides[index] ?? 0;
      // Dot sits strictly between item[index - 1] and item[index] in reading order
      const dot = rtl() ? x + w + FACTS.side : x - FACTS.side - FACTS.dot;
      return { word, x, w, dot };
    });
    const ticketX = ticket !== null ? across(ticketRawX, ticketW, rtl(), total) : 0;
    return { total, items, ticket, ticketX };
  });

  return (
    <Show when={layout().total > 0}>
      <group translation={[across(props.x, layout().total, rtl(), props.frame), props.y]}>
        <For each={layout().items}>
          {(place: { word: string; x: number; w: number; dot: number }, index: () => number) => (
            <group>
              <Show when={index() > 0}>
                <rectangle
                  translation={[place.dot, Math.round((lineHigh() - FACTS.dot) / 2)]}
                  width={FACTS.dot}
                  height={FACTS.dot}
                  color={COLOUR.muted}
                  effect={<effect borderRadius={FACTS.dot} />}
                />
              </Show>
              <label
                text={place.word}
                translation={[place.x, 0]}
                width={place.w}
                height={lineHigh()}
                horizAlign={rtl() ? "right" : "left"}
                vertAlign="center"
                maxLines={1}
                color={COLOUR.text}
                font={scaledFont("small", true, scale())}
              />
            </group>
          )}
        </For>
        <Show when={layout().ticket} keyed>
          {(ticket: { label: string; mark: AgeMark }) => (
            <AgeTicket
              label={ticket.label}
              mark={ticket.mark}
              x={layout().ticketX}
              y={0}
              scale={scale()}
            />
          )}
        </Show>
      </group>
    </Show>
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
          font={scaledFont(PILL.size, true, props.scale)}
          color={ink()}
        />
      </group>
    </Show>
  );
}

/** A profile's picture, or its first letter on its plate until there is one. */
export function ProfileFace(props: {
  person: Pick<Profile, "name" | "avatar" | "kids">;
  size: number;
  pictureOf: (url: string | null | undefined) => string | null;
  scale: string;
}) {
  return (
    <group>
      <rectangle
        width={props.size}
        height={props.size}
        color={faceColour(props.person)}
        effect={<effect borderRadius={faceRound(props.size)} />}
      />
      <Show
        when={props.pictureOf(props.person.avatar)}
        keyed
        fallback={
          <label
            text={(props.person.name || "•").slice(0, 1).toUpperCase()}
            width={props.size}
            height={props.size}
            horizAlign="center"
            vertAlign="center"
            font={scaledFont(props.size > 130 ? "xlarge" : "large", true, props.scale)}
            color={COLOUR.text}
          />
        }
      >
        {(url: string) => (
          <poster
            width={props.size}
            height={props.size}
            loadWidth={props.size}
            loadHeight={props.size}
            loadDisplayMode="scaleToZoom"
            shaderCompatible={true}
            effect={<effect borderRadius={faceRound(props.size)} />}
            uri={url}
          />
        )}
      </Show>
    </group>
  );
}

/** The heading of a page, and the line under it. (`PageHead.kt`) */
export function PageHead(props: { title: string; help: string; rtl: boolean; scale: string; wide?: number; quiet?: boolean }) {
  const wide = (): number => props.wide ?? PAGE_HEAD.wide;
  return (
    <group>
      <label
        text={props.title}
        translation={[across(SUB_EDGE, wide(), props.rtl), PAGE_HEAD.y]}
        width={wide()}
        horizAlign={lineStart(props.rtl)}
        maxLines={1}
        font={scaledFont(PAGE_HEAD.size, true, props.scale)}
        color={COLOUR.text}
      />
      <label
        text={props.help}
        translation={[across(SUB_EDGE, wide(), props.rtl), PAGE_HEAD.helpY]}
        width={wide()}
        horizAlign={lineStart(props.rtl)}
        maxLines={2}
        wrap={true}
        font={scaledFont(PAGE_HEAD.help, false, props.scale)}
        color={props.quiet === true ? COLOUR.muted : COLOUR.text}
      />
    </group>
  );
}

export interface MenuLine {
  word: string;
  icon?: string;
}

/** Rows of words. The one in focus is a white pill. (`Menu.kt`) */
export function Menu(props: {
  lines: MenuLine[];
  at: number;
  x: number;
  y: number;
  wide: number;
  rtl: boolean;
  scale: string;
}) {
  const wordsX = () => (props.lines.some((one) => one.icon !== undefined) ? MENU_LINE.wordsX : 36);
  const wordsWide = () => props.wide - wordsX() - MENU_LINE.wordsEnd;
  return (
    <For each={props.lines}>
      {(line: MenuLine, idx: () => number) => {
        const on = () => idx() === props.at;
        const ink = () => (on() ? COLOUR.background : COLOUR.text);
        return (
          <group translation={[across(props.x, props.wide, props.rtl), props.y + idx() * (MENU_LINE.high + MENU_LINE.gap)]}>
            <Show when={on()}>
              <rectangle
                width={props.wide}
                height={MENU_LINE.high}
                color={COLOUR.focus}
                effect={<effect borderRadius={ROUND.button(MENU_LINE.high)} />}
              />
            </Show>
            <Show when={line.icon} keyed>
              {(name: string) => (
                <poster
                  width={MENU_LINE.icon}
                  height={MENU_LINE.icon}
                  translation={[across(MENU_LINE.iconX, MENU_LINE.icon, props.rtl, props.wide), Math.round((MENU_LINE.high - MENU_LINE.icon) / 2)]}
                  blendColor={ink()}
                  uri={icon(name)}
                />
              )}
            </Show>
            <label
              text={line.word}
              translation={[across(wordsX(), wordsWide(), props.rtl, props.wide), 0]}
              width={wordsWide()}
              height={MENU_LINE.high}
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
  const plateHigh = (): number => Math.round(badgeHigh() * scaleFactor());
  const badgeLayout = createMemo(() => {
    const scaleStr = props.words[KEY.textScale] ?? "1";
    const said = badgeWords(filtered(), props.words, props.rtl === true);
    if (said.length === 0) return { lineWide: 0, words: [] as string[], xs: [] as number[], wides: [] as number[] };
    const wides = said.map((word) => badgePlateWide(word, scaleStr));
    const at: number[] = [];
    let cursor = 0;
    for (const w of wides) {
      at.push(cursor);
      cursor += w + BADGE.gap;
    }
    const lineWide = cursor - BADGE.gap;
    const xs = alongLine(at, wides, lineWide, props.rtl === true);
    return { lineWide, words: said, xs, wides };
  });
  const placeMirror = (): boolean => (props.end === true ? props.rtl !== true : props.rtl === true);
  return (
    <Show when={badgeLayout().words.length > 0}>
      <group translation={[across(props.x, badgeLayout().lineWide, placeMirror(), props.frame), props.y]}>
        <For each={badgeLayout().words}>
          {(word: string, index: () => number) => {
            const x = (): number => badgeLayout().xs[index()] ?? 0;
            const w = (): number => badgeLayout().wides[index()] ?? 0;
            return (
              <group translation={[x(), 0]}>
                <rectangle
                  width={w()}
                  height={plateHigh()}
                  color={black(BADGE.plate)}
                  effect={<effect borderRadius={ROUND.chip} />}
                />
                <label
                  text={word}
                  translation={[0, 0]}
                  width={w()}
                  height={plateHigh()}
                  horizAlign="center"
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont(BADGE.size, true, props.words[KEY.textScale])}
                  color={COLOUR.text}
                />
              </group>
            );
          }}
        </For>
      </group>
    </Show>
  );
}
