// The row that owns the screen, and the dim row below it.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/browse/Rows.kt`. Every number it
// lays out with comes from `src/numbers.ts`, where each one carries the Kotlin line it was read
// from. Nothing here handles a key: the screen does that, once, in `Browse.tsx`.
//
// WHAT IS VERIFIED HERE. This file uses only the elements and fields read on Roku's own pages on
// 2026-11-12, and no others, because a drawing layer written from memory is worse than one with
// gaps:
//   * `<group ref translation>`, `<rectangle width height color>`, `<label text color translation>`
//     - from Roku's own example (https://developer.roku.com/dev/docs/rsg-sdk-usefocusable); JSX
//     element names are the SceneGraph node names in lower case.
//   * `<label lineSpacing>` - the Label node's own field list
//     (https://developer.roku.com/dev/docs/label, page updated 2026-11-10).
//   * `<poster uri width height loadDisplayMode blendColor>` - the Poster node's field list
//     (https://developer.roku.com/dev/docs/poster, page updated 2026-11-04).
//
// WHAT IS MISSING AND WHY. Two things the Kotlin does are left undone rather than guessed:
//   * The brand's 21 px card corner. Poster has no corner radius: its page says rounded corners
//     come from an `effect` node, with `shaderCompatible` set before `uri`. That needs the Effect
//     node's own field list, which was not read.
//   * A line limit on the story and the card's name. Neither `maxLines` nor `wrap` appears in the
//     Label page's field list, and the inherited LabelBase fields were not read.
// Dimming is done with `blendColor` rather than an opacity, because `opacity` is an inherited Group
// field that was not read either. A grey blend multiplies the artwork down, which is what the
// Kotlin's alpha does to it: 0.55 becomes 0x8c8c8cff and 0.5 becomes 0x808080ff.

import { For, Show } from "@roku-sdk/solid";

import { tall, wide } from "../art";
import type { Section, Tile, TitleDetail } from "../contract";
import { lineStart, nextRowPlaces, openRowPlaces } from "../numbers";
import type { Placed } from "../numbers";
import { badgeHigh, black } from "../parts";
import { KEY } from "../words";
import { FactsLine, TileBadges } from "./Parts";
import { scaledFont } from "./remote";
import {
  CARD_BADGE_BOTTOM,
  CARD_FOOT_HIGH,
  CARD_HIGH,
  CARD_INSET,
  CARD_NAME_BOTTOM,
  CARD_NAME_SIZE,
  CARD_NAME_WIDE,
  CARD_WIDE,
  CARD_Y,
  COLOUR,
  FACTS_Y,
  FOCUS_RING,
  NEXT_POSTERS,
  NEXT_ROW_NAME_Y,
  NEXT_ROW_TOP,
  PAGE_EDGE,
  POSTER_Y,
  ROUND,
  ROW_NAME_Y,
  SCREEN_WIDE,
  STORY_LINE,
  STORY_LINES,
  STORY_SIZE,
  STORY_WIDE,
  STORY_Y,
  TILE_BADGE_INSET,
  TILE_HIGH,
  TILE_WIDE,
} from "../numbers";

/** A grey that multiplies artwork down to the share of itself the Kotlin draws with an alpha. */
const PASSED = "0x8c8c8cff";
const BELOW = "0x808080ff";

/**
 * A tile in a row. The artwork is the title, so the title's name is what a person hears in place of
 * seeing it; `audioGuideText` is the Poster field that carries it, and the marks drawn on top say
 * the rest themselves. (`Rows.kt:55-66`, and `Rows.kt:64` for where the marks sit)
 */
function Poster(props: {
  tile: Tile;
  x: number;
  y: number;
  words: Record<string, string>;
  blend?: string;
  /** True on a right to left page: the name and the marks keep to the tile's right. */
  rtl: boolean;
}) {
  return (
    <group translation={[props.x, props.y]}>
      <rectangle
        width={TILE_WIDE}
        height={TILE_HIGH}
        color={COLOUR.raised}
        effect={<effect borderRadius={ROUND.compact} />}
      />
      <Show when={tall(props.tile.images)} keyed>
        {(url: string) => (
          <poster
            width={TILE_WIDE}
            height={TILE_HIGH}
            loadDisplayMode="scaleToZoom"
            blendColor={props.blend ?? COLOUR.text}
            audioGuideText={props.tile.name}
            shaderCompatible={true}
            effect={<effect borderRadius={ROUND.compact} />}
            uri={url}
          />
        )}
      </Show>
      <label
        text={props.tile.name}
        translation={[TILE_BADGE_INSET, TILE_HIGH - 84]}
        width={TILE_WIDE - TILE_BADGE_INSET * 2}
        horizAlign={lineStart(props.rtl)}
        maxLines={1}
        font={scaledFont("small", true, props.words[KEY.textScale])}
        color={COLOUR.text}
      />
      <TileBadges
        badges={props.tile.badges}
        words={props.words}
        x={TILE_BADGE_INSET}
        y={TILE_HIGH - TILE_BADGE_INSET - badgeHigh()}
        rtl={props.rtl}
        frame={TILE_WIDE}
      />
    </group>
  );
}

function OpenCard(props: { tile: Tile; words: Record<string, string>; x: number; rtl: boolean }) {
  return (
    <group translation={[props.x, CARD_Y]}>
      <rectangle
        width={CARD_WIDE}
        height={CARD_HIGH}
        color={COLOUR.raised}
        effect={<effect borderRadius={ROUND.card} borderWidth={FOCUS_RING} borderColor={COLOUR.focus} />}
      />
      <Show when={wide(props.tile.images)} keyed>
        {(url: string) => (
          <poster
            width={CARD_WIDE}
            height={CARD_HIGH}
            loadDisplayMode="scaleToZoom"
            audioGuideText={props.tile.name}
            shaderCompatible={true}
            effect={<effect borderRadius={ROUND.card} borderWidth={FOCUS_RING} borderColor={COLOUR.focus} />}
            uri={url}
          />
        )}
      </Show>
      <rectangle
        translation={[0, CARD_HIGH - CARD_FOOT_HIGH]}
        width={CARD_WIDE}
        height={CARD_FOOT_HIGH}
        color={black(70)}
        effect={
          <effect
            borderRadius={[0, 0, ROUND.card, ROUND.card]}
            gradientStyle="linear"
            gradientAngle={90}
            gradientColors={["0x00000000", black(80)]}
          />
        }
      />
      <TileBadges
        badges={props.tile.badges}
        words={props.words}
        x={CARD_INSET}
        y={CARD_HIGH - CARD_BADGE_BOTTOM - badgeHigh()}
        rtl={props.rtl}
        frame={CARD_WIDE}
      />
      <label
        text={props.tile.name}
        translation={[CARD_INSET, CARD_HIGH - CARD_NAME_BOTTOM - CARD_NAME_SIZE]}
        width={CARD_NAME_WIDE}
        horizAlign={lineStart(props.rtl)}
        maxLines={1}
        font={scaledFont("large", true, props.words[KEY.textScale])}
        color={COLOUR.text}
      />
    </group>
  );
}

/**
 * The row that owns the screen: its focused title opens wide with the next ones beside it.
 * (`Rows.kt:114-156`)
 *
 * Every place comes from `openRowPlaces` in `src/mirror.ts`. On a right to left page the open card
 * keeps to the right page edge, the titles still to come run leftwards from it and the one just
 * passed hangs off the right edge, so the turned Left arrow (`src/keys.ts`) moves the focus onto the
 * tile drawn on the left. Words keep to the start of their line on either page.
 */
export function OpenRow(props: {
  section: Section;
  at: number;
  detail: TitleDetail | null;
  words: Record<string, string>;
  language: string;
  /** True when lines run right to left. (`Round.kt:57-59`) */
  rtl: boolean;
}) {
  const tiles = (): Tile[] => props.section.tiles ?? [];
  const tile = (): Tile => tiles()[Math.min(props.at, tiles().length - 1)]!;
  const places = () => openRowPlaces(tiles().length, props.at, props.rtl);
  return (
    <group>
      <label
        text={props.section.title ?? ""}
        translation={[places().words.x, ROW_NAME_Y]}
        width={places().words.wide}
        horizAlign={places().words.side}
        font={scaledFont("medium", true, props.words[KEY.textScale])}
        color={COLOUR.text}
      />
      <Show when={places().behind} keyed>
        {(behind: Placed) => (
          <Poster
            tile={tiles()[behind.index]!}
            x={behind.x}
            y={POSTER_Y}
            words={props.words}
            blend={PASSED}
            rtl={props.rtl}
          />
        )}
      </Show>
      {/* The posters after the open card, a step apart along the line. (`Rows.kt:120-121,137`) */}
      <For each={places().ahead}>
        {(one: Placed) => (
          <Poster tile={tiles()[one.index]!} x={one.x} y={POSTER_Y} words={props.words} rtl={props.rtl} />
        )}
      </For>
      <OpenCard tile={tile()} words={props.words} x={places().card} rtl={props.rtl} />
      {/*
        The title's own facts and its story, under the card. Both arrive with the detail, after the
        row has moved, and both are left undrawn until it does rather than drawn empty.
        (`Rows.kt:103-114`)
      */}
      <Show when={props.detail} keyed>
        {(detail: TitleDetail) => (
          <group>
            <FactsLine
              detail={detail}
              words={props.words}
              language={props.language}
              x={PAGE_EDGE}
              y={FACTS_Y}
              rtl={props.rtl}
              frame={SCREEN_WIDE}
            />
            <label
              text={detail.overview ?? ""}
              translation={[places().story, STORY_Y]}
              width={STORY_WIDE}
              horizAlign={lineStart(props.rtl)}
              maxLines={STORY_LINES}
              wrap={true}
              font={scaledFont("medium", false, props.words[KEY.textScale])}
              color={COLOUR.muted}
              lineSpacing={STORY_LINE - STORY_SIZE}
            />
          </group>
        )}
      </Show>
    </group>
  );
}

/**
 * The next row, dim, cut by the screen's edge. It shows where the viewer left it: the kept tile
 * first, the one before it at the edge, as the open row does. (`Rows.kt:158-178`)
 */
export function NextRow(props: {
  section: Section;
  high: boolean;
  at: number;
  words: Record<string, string>;
  rtl: boolean;
}) {
  const tiles = (): Tile[] => props.section.tiles ?? [];
  const top = (): number => (props.high ? NEXT_ROW_TOP.underHero : NEXT_ROW_TOP.underCard);
  const name = (): number => (props.high ? NEXT_ROW_NAME_Y.underHero : NEXT_ROW_NAME_Y.underCard);
  const places = () => nextRowPlaces(tiles().length, props.at, NEXT_POSTERS, props.rtl);
  return (
    <group>
      <label
        text={props.section.title ?? ""}
        translation={[PAGE_EDGE, name()]}
        width={SCREEN_WIDE - PAGE_EDGE * 2}
        horizAlign={lineStart(props.rtl)}
        font={scaledFont("medium", true, props.words[KEY.textScale])}
        color={COLOUR.muted}
      />
      <Show when={places().behind} keyed>
        {(behind: Placed) => (
          <Poster
            tile={tiles()[behind.index]!}
            x={behind.x}
            y={top()}
            words={props.words}
            blend={BELOW}
            rtl={props.rtl}
          />
        )}
      </Show>
      <For each={places().tiles}>
        {(one: Placed) => (
          <Poster tile={tiles()[one.index]!} x={one.x} y={top()} words={props.words} blend={BELOW} rtl={props.rtl} />
        )}
      </For>
    </group>
  );
}
