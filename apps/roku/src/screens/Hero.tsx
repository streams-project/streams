// The card at the top of a page: the title the page opens with, and the two things to do with it.
//
// A port of `apps/android/surfaces/tv/src/main/java/streams/tv/browse/HeroView.java:36-168` and the
// behaviour spec it cites, `tv/src/main/kotlin/streams/tv/browse/HeroCard.kt:46-99`. Where every
// part sits is `src/hero.ts`, apart from the drawing and checked without a Roku; this file holds no
// number and no English.
//
// `button` is 0 for Play, 1 for More info, and -1 when the remote is elsewhere on the page, which
// is `HeroView.java:140-141`'s own three answers: the card is still drawn then, with neither
// button lit.
//
// WHAT IS MISSING AND WHY. Two shades. `HeroCard.kt:43-44` draws a gradient dark on the side the
// words start from and a second up the card from 0.55 of its height; a Roku Rectangle takes one
// flat colour and no gradient node was read on Roku's pages. So the card draws the foot shade flat,
// over the part the words sit on, exactly as `src/screens/Rows.tsx` does for the open card's foot,
// and draws no side shade at all rather than a flat band that would darken the artwork evenly.

import { For, Show, createMemo } from "@roku-sdk/solid";

import { wide } from "../art";
import type { Tile, TitleDetail } from "../contract";
import { facts as factsOf } from "../facts";
import {
  BUTTON_GAP,
  HERO,
  HERO_ART,
  HERO_NAME,
  SHADE,
  cornerRows,
  headHigh,
  heroLogo,
  heroStack,
  shadeTop,
} from "../hero";
import { ICON, icon } from "../icons";
import { COLOUR, ROUND, STORY_LINE, STORY_LINES, STORY_SIZE, TITLE_LOGO, across, lineStart } from "../numbers";
import { badgeHigh, black, white } from "../parts";
import { lineGap } from "../type";
import { KEY, say } from "../words";
import { FactsLine, Pill, TileBadges, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";

export function Hero(props: {
  lead: Tile;
  detail: TitleDetail | null;
  words: Record<string, string>;
  language: string;
  /** 0 Play, 1 More info, -1 the remote is somewhere else on the page. */
  button: number;
  eligible?: boolean;
  /** True on a right to left page: the words and buttons keep to the card's right. */
  rtl?: boolean;
}) {
  const rtl = (): boolean => props.rtl === true;
  /** Where a thing `wide` across sits inside the card, `x` from the start of its line. */
  const inCard = (x: number, wide: number): number => across(x, wide, rtl(), HERO.wide);
  const mark = (): string | null => heroLogo(props.lead, props.detail);
  const story = (): string => props.detail?.overview ?? "";
  /**
   * Whether there is a facts line at all, which is not the same as whether the details arrived: a
   * title with no genre, no year, no length and no age gives an empty line, and the stack closes
   * the gap rather than leaving a hole. (`HeroView.java:159-164`)
   */
  const hasFacts = createMemo((): boolean => {
    const held = props.detail;
    return held !== null && factsOf(held, props.words, props.language).length > 0;
  });
  const stack = createMemo((): { head: number; facts: number; story: number; buttons: number } =>
    heroStack(mark() !== null, hasFacts()),
  );
  const playWord = (): string => say(props.words, KEY.play);
  const moreWord = (): string => say(props.words, KEY.moreInfo);
  const scale = (): string => props.words[KEY.textScale] ?? "1";
  const playWidth = createMemo(() => pillWide(playWord(), icon(ICON.play), scale()));
  const moreWidth = createMemo(() => pillWide(moreWord(), null, scale()));
  const sideWide = Math.round(HERO.wide * 0.58);
  return (
    <group translation={[HERO.x, HERO.y]}>
      <rectangle
        width={HERO.wide}
        height={HERO.high}
        color={COLOUR.surface}
        effect={<effect borderRadius={ROUND.panel} />}
      />
      <Show when={wide(props.lead.images, HERO.wide)} keyed>
        {(url: string) => (
          <group clippingRect={[0, 0, HERO.wide, HERO.high]}>
            <poster
              width={HERO_ART.wide}
              height={HERO_ART.high}
              loadWidth={HERO_ART.wide}
              loadHeight={HERO_ART.high}
              loadDisplayMode="scaleToZoom"
              shaderCompatible={true}
              effect={<effect borderRadius={[ROUND.panel, ROUND.panel, 0, 0]} />}
              uri={url}
            />
          </group>
        )}
      </Show>
      {/* Side gradient scrim on the reading-start side (`HeroCard.kt:43`, `02-home-first-screen-hero-1920x1080.jpg`). */}
      <rectangle
        translation={[inCard(0, sideWide), 0]}
        width={sideWide}
        height={HERO.high}
        color={COLOUR.none}
        effect={
          <effect
            borderRadius={rtl() ? [0, ROUND.panel, ROUND.panel, 0] : [ROUND.panel, 0, 0, ROUND.panel]}
            gradientStyle="linear"
            gradientAngle={rtl() ? 180 : 0}
            gradientColors={[black(82), black(42), "0x00000000"]}
            gradientStops={[0, 0.55, 1]}
          />
        }
      />
      {/* Foot gradient scrim up the bottom of the hero card (`HeroCard.kt:44`). */}
      <rectangle
        translation={[0, shadeTop()]}
        width={HERO.wide}
        height={HERO.high - shadeTop()}
        color={COLOUR.none}
        effect={
          <effect
            borderRadius={[0, 0, ROUND.panel, ROUND.panel]}
            gradientStyle="linear"
            gradientAngle={90}
            gradientColors={["0x00000000", black(SHADE.strength)]}
          />
        }
      />
      {/* The two feet of the card, rounded again over the cut still. */}
      <For each={cornerRows(ROUND.panel)}>
        {(row) => (
          <rectangle translation={[0, HERO.high - row.up - 1]} width={row.wide} height={1} color={COLOUR.background} />
        )}
      </For>
      <For each={cornerRows(ROUND.panel)}>
        {(row) => (
          <rectangle
            translation={[HERO.wide - row.wide, HERO.high - row.up - 1]}
            width={row.wide}
            height={1}
            color={COLOUR.background}
          />
        )}
      </For>
      {/* Crisp thin light border drawn OVER the artwork and scrims (`HeroView.java:70`, `02-home-first-screen-hero-1920x1080.jpg`). */}
      <rectangle
        width={HERO.wide}
        height={HERO.high}
        color={COLOUR.none}
        effect={<effect borderRadius={ROUND.panel} borderWidth={HERO.edge} borderColor={white(HERO.edgeShare)} />}
      />
      <TileBadges
        badges={props.lead.badges}
        words={props.words}
        x={HERO.inset}
        y={HERO.high - HERO.foot - badgeHigh()}
        rtl={rtl()}
        frame={HERO.wide}
        end={true}
      />
      <Show
        when={mark()}
        keyed
        fallback={
          <label
            text={props.lead.name}
            translation={[inCard(HERO.inset, HERO.column), stack().head]}
            width={HERO.column}
            height={headHigh(false)}
            horizAlign={lineStart(rtl())}
            vertAlign="bottom"
            maxLines={2}
            wrap={true}
            font={scaledFont(HERO_NAME.size, true, scale())}
            color={COLOUR.text}
            lineSpacing={lineGap(HERO_NAME.size, HERO_NAME.line, scale())}
          />
        }
      >
        {(url: string) => (
          <poster
            width={TITLE_LOGO.maxWide}
            height={TITLE_LOGO.maxHigh}
            loadWidth={TITLE_LOGO.maxWide}
            loadHeight={TITLE_LOGO.maxHigh}
            translation={[inCard(HERO.inset, TITLE_LOGO.maxWide), stack().head]}
            loadDisplayMode="scaleToFit"
            audioGuideText={props.lead.name}
            uri={url}
          />
        )}
      </Show>
      <Show when={props.detail} keyed>
        {(detail: TitleDetail) => (
          <FactsLine
            detail={detail}
            words={props.words}
            language={props.language}
            x={HERO.inset}
            y={stack().facts}
            rtl={rtl()}
            frame={HERO.wide}
          />
        )}
      </Show>
      <label
        text={story()}
        translation={[inCard(HERO.inset, HERO.column), stack().story]}
        width={HERO.column}
        horizAlign={lineStart(rtl())}
        maxLines={STORY_LINES}
        wrap={true}
        font={scaledFont(STORY_SIZE, false, scale())}
        color={COLOUR.text}
        lineSpacing={lineGap(STORY_SIZE, STORY_LINE, scale())}
      />
      <Show
        when={props.eligible !== false}
        fallback={
          <label
            text={say(props.words, KEY.titleRefused)}
            translation={[inCard(HERO.inset, HERO.column), stack().buttons]}
            width={HERO.column}
            horizAlign={lineStart(rtl())}
            font={scaledFont("medium", false, scale())}
            color={COLOUR.muted}
          />
        }
      >
        <group>
          <Pill
            word={playWord()}
            on={props.button === 0}
            icon={icon(ICON.play)}
            x={inCard(HERO.inset, playWidth())}
            y={stack().buttons}
            scale={scale()}
            rtl={rtl()}
          />
          <Pill
            word={moreWord()}
            on={props.button === 1}
            x={inCard(
              HERO.inset + playWidth() + BUTTON_GAP,
              moreWidth(),
            )}
            y={stack().buttons}
            scale={scale()}
            rtl={rtl()}
          />
        </group>
      </Show>
    </group>
  );
}
