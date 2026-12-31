// The row that owns the screen, and the dim row below it.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/browse/Rows.kt` and Top 10
// ranked layout from `apps/apple/Sources/SurfacesTV/browse/Rows.swift` + `04-top10-row-1920x1080.jpg`.
// Every number comes from `src/numbers.ts`. Nothing here handles a key: `Browse.tsx` owns input.

import { For, Show, createMemo } from "@roku-sdk/solid";

import { logo, tall, wide } from "../art";
import type { Section, Tile, TitleDetail } from "../contract";
import { rankMark } from "../icons";
import {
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
  OPEN_MARK_HIGH,
  OPEN_MARK_WIDE,
  PAGE_EDGE,
  POSTER_Y,
  PROGRESS_HIGH,
  PROGRESS_INSET,
  RANK_HIGH,
  RANK_ROOM,
  RANK_TOP,
  ROUND,
  ROW_NAME_SIZE,
  ROW_NAME_Y,
  SCREEN_WIDE,
  SLIDE_MS,
  STORY_LINE,
  STORY_LINES,
  STORY_SIZE,
  STORY_WIDE,
  STORY_Y,
  TILE_BADGE_INSET,
  TILE_HIGH,
  TILE_WIDE,
  across,
  lineStart,
  nextRowPlaces,
  openRowPlaces,
  type Placed,
} from "../numbers";
import { badgeHigh, black, white } from "../parts";
import { lineGap } from "../type";
import { KEY } from "../words";
import { FactsLine, SlideGroup, TileBadges } from "./Parts";
import { scaledFont } from "./TypeFace";

/** A grey that multiplies artwork down to the share of itself the Kotlin draws with an alpha. */
const PASSED = "0x8c8c8cff";
const BELOW = "0x808080ff";

function rankOf(tile: Tile, index: number): number {
  const fromBadge = tile.badges?.find((badge) => badge.kind === "ranked")?.rank;
  return fromBadge !== undefined && fromBadge >= 1 ? fromBadge : index + 1;
}

/** Continue Watching progress bar along the foot of a tile (`tile.percent > 0`). */
function ProgressBar(props: { percent: number; wide: number; y: number; rtl: boolean }) {
  const trackWide = (): number => Math.max(0, props.wide - PROGRESS_INSET * 2);
  const clamped = (): number => Math.max(0, Math.min(100, props.percent));
  const fillWide = (): number => Math.round((trackWide() * clamped()) / 100);
  return (
    <Show when={clamped() > 0 && trackWide() > 0}>
      <group translation={[PROGRESS_INSET, props.y]}>
        <rectangle
          width={trackWide()}
          height={PROGRESS_HIGH}
          color={white(28)}
          effect={<effect borderRadius={Math.trunc(PROGRESS_HIGH / 2)} />}
        />
        <rectangle
          translation={[across(0, fillWide(), props.rtl, trackWide()), 0]}
          width={fillWide()}
          height={PROGRESS_HIGH}
          color={COLOUR.accent}
          effect={<effect borderRadius={Math.trunc(PROGRESS_HIGH / 2)} />}
        />
      </group>
    </Show>
  );
}

/** Outlined Top 10 rank numeral rendered from pre-rasterized package bitmaps (`pkg:/images/ranks/`). */
function RankNumeral(props: {
  rank: number;
  x: number;
  y: number;
  digits: string;
  blend?: string;
}) {
  const uri = (): string | null => rankMark(props.rank, props.digits);
  return (
    <Show when={uri()} keyed>
      {(src: string) => (
        <poster
          width={RANK_ROOM}
          height={RANK_HIGH}
          translation={[props.x, props.y]}
          loadDisplayMode="scaleToFit"
          blendColor={props.blend ?? COLOUR.text}
          uri={src}
        />
      )}
    </Show>
  );
}

/**
 * A tile in a row. Artwork carries the title when present; fallback text appears only when no
 * poster artwork is available (`03-row-grid-focused-tile-1920x1080.jpg`, `Rows.kt:55-66`).
 */
function Poster(props: {
  tile: Tile;
  x: number;
  y: number;
  words: Record<string, string>;
  blend?: string;
  rtl: boolean;
  stripRanked?: boolean;
}) {
  const art = (): string | null => tall(props.tile.images, TILE_WIDE);
  const progress = (): number => props.tile.percent ?? 0;
  const badgeBottom = (): number =>
    TILE_HIGH - TILE_BADGE_INSET - badgeHigh() - (progress() > 0 ? PROGRESS_HIGH + 12 : 0);
  return (
    <SlideGroup x={props.x} y={props.y} ms={SLIDE_MS}>
      <rectangle
        width={TILE_WIDE}
        height={TILE_HIGH}
        color={COLOUR.raised}
        effect={<effect borderRadius={ROUND.compact} />}
      />
      <Show when={art() !== null}
        fallback={
          <label
            text={props.tile.name}
            translation={[TILE_BADGE_INSET, TILE_HIGH - 84]}
            width={TILE_WIDE - TILE_BADGE_INSET * 2}
            horizAlign={lineStart(props.rtl)}
            maxLines={2}
            wrap={true}
            font={scaledFont("small", true, props.words[KEY.textScale])}
            color={COLOUR.text}
          />
        }
      >
        <poster
          width={TILE_WIDE}
          height={TILE_HIGH}
          loadWidth={TILE_WIDE}
          loadHeight={TILE_HIGH}
          loadDisplayMode="scaleToZoom"
          blendColor={props.blend ?? COLOUR.text}
          audioGuideText={props.tile.name}
          shaderCompatible={true}
          effect={<effect borderRadius={ROUND.compact} />}
          uri={art() ?? ""}
        />
      </Show>
      <TileBadges
        badges={props.tile.badges}
        words={props.words}
        x={TILE_BADGE_INSET}
        y={badgeBottom()}
        rtl={props.rtl}
        frame={TILE_WIDE}
        stripRanked={props.stripRanked === true}
      />
      <ProgressBar
        percent={progress()}
        wide={TILE_WIDE}
        y={TILE_HIGH - PROGRESS_HIGH - 12}
        rtl={props.rtl}
      />
    </SlideGroup>
  );
}

function OpenCard(props: {
  tile: Tile;
  detail: TitleDetail | null;
  words: Record<string, string>;
  x: number;
  rtl: boolean;
  stripRanked?: boolean;
}) {
  const mark = (): string | null =>
    logo(props.tile.images) ??
    (props.detail?.title === props.tile.title ? logo(props.detail.images) : null);
  const progress = (): number => props.tile.percent ?? 0;
  const footLift = (): number => (progress() > 0 ? PROGRESS_HIGH + 14 : 0);
  return (
    <SlideGroup x={props.x} y={CARD_Y} ms={SLIDE_MS}>
      <rectangle
        width={CARD_WIDE}
        height={CARD_HIGH}
        color={COLOUR.raised}
        effect={<effect borderRadius={ROUND.card} />}
      />
      <Show when={wide(props.tile.images, CARD_WIDE) !== null}>
        <poster
          width={CARD_WIDE}
          height={CARD_HIGH}
          loadWidth={CARD_WIDE}
          loadHeight={CARD_HIGH}
          loadDisplayMode="scaleToZoom"
          audioGuideText={props.tile.name}
          shaderCompatible={true}
          effect={<effect borderRadius={ROUND.card} />}
          uri={wide(props.tile.images, CARD_WIDE) ?? ""}
        />
      </Show>
      <rectangle
        translation={[0, CARD_HIGH - CARD_FOOT_HIGH]}
        width={CARD_WIDE}
        height={CARD_FOOT_HIGH}
        color={COLOUR.none}
        effect={
          <effect
            borderRadius={[0, 0, ROUND.card, ROUND.card]}
            gradientStyle="linear"
            gradientAngle={90}
            gradientColors={["0x00000000", black(82)]}
          />
        }
      />
      {/* Title logo at leading foot corner (`03-row-grid-focused-tile-1920x1080.jpg`), text fallback when absent. */}
      <Show
        when={mark() !== null}
        fallback={
          <label
            text={props.tile.name}
            translation={[
              across(CARD_INSET, CARD_NAME_WIDE, props.rtl, CARD_WIDE),
              CARD_HIGH - CARD_NAME_BOTTOM - CARD_NAME_SIZE - footLift(),
            ]}
            width={CARD_NAME_WIDE}
            horizAlign={lineStart(props.rtl)}
            maxLines={1}
            font={scaledFont(CARD_NAME_SIZE, true, props.words[KEY.textScale])}
            color={COLOUR.text}
          />
        }
      >
        <poster
          width={OPEN_MARK_WIDE}
          height={OPEN_MARK_HIGH}
          loadWidth={OPEN_MARK_WIDE}
          loadHeight={OPEN_MARK_HIGH}
          translation={[
            across(CARD_INSET, OPEN_MARK_WIDE, props.rtl, CARD_WIDE),
            CARD_HIGH - CARD_NAME_BOTTOM - OPEN_MARK_HIGH - footLift(),
          ]}
          loadDisplayMode="scaleToFit"
          audioGuideText={props.tile.name}
          uri={mark() ?? ""}
        />
      </Show>
      {/* Badges at trailing foot corner so they never overlap the logo/title (`03-row-grid-focused-tile-1920x1080.jpg`). */}
      <TileBadges
        badges={props.tile.badges}
        words={props.words}
        x={CARD_INSET}
        y={CARD_HIGH - CARD_NAME_BOTTOM - badgeHigh() - footLift()}
        rtl={props.rtl}
        frame={CARD_WIDE}
        end={true}
        stripRanked={props.stripRanked === true}
      />
      <ProgressBar
        percent={progress()}
        wide={CARD_WIDE}
        y={CARD_HIGH - PROGRESS_HIGH - 12}
        rtl={props.rtl}
      />
      {/* Crisp white focus ring drawn over artwork and scrim (`03-row-grid-focused-tile-1920x1080.jpg`). */}
      <rectangle
        width={CARD_WIDE}
        height={CARD_HIGH}
        color={COLOUR.none}
        effect={<effect borderRadius={ROUND.card} borderWidth={FOCUS_RING} borderColor={COLOUR.focus} />}
      />
    </SlideGroup>
  );
}

/**
 * The row that owns the screen: its focused title opens wide with the next ones beside it.
 * Supports standard rows, Continue Watching (progress bar), and Top 10 ranked rows (outlined numerals).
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
  const openIndex = (): number => Math.max(0, Math.min(props.at, tiles().length - 1));
  const tile = (): Tile => tiles()[openIndex()]!;
  const ranked = (): boolean => props.section.kind === "ranked";
  const digits = (): string => props.words[KEY.digits] ?? "latn";
  const places = createMemo(() => openRowPlaces(tiles().length, props.at, props.rtl, ranked()));
  const aheadTiles = createMemo(() => {
    const list = tiles();
    return places().ahead.map((one) => list[one.index]!);
  });
  const aheadByTile = createMemo(() => {
    const list = tiles();
    const map = new Map<Tile, Placed>();
    for (const one of places().ahead) {
      map.set(list[one.index]!, one);
    }
    return map;
  });
  const behind = (): Placed | null => places().behind;
  return (
    <group>
      <label
        text={props.section.title ?? ""}
        translation={[places().words.x, ROW_NAME_Y]}
        width={places().words.wide}
        horizAlign={places().words.side}
        font={scaledFont(ROW_NAME_SIZE, true, props.words[KEY.textScale])}
        color={COLOUR.text}
      />
      <Show when={behind()}>
        {(placed: () => Placed) => (
          <group>
            <Show when={placed().rankX !== undefined}>
              <RankNumeral
                rank={rankOf(tiles()[placed().index]!, placed().index)}
                x={placed().rankX!}
                y={RANK_TOP}
                digits={digits()}
                blend={PASSED}
              />
            </Show>
            <Poster
              tile={tiles()[placed().index]!}
              x={placed().x}
              y={POSTER_Y}
              words={props.words}
              blend={PASSED}
              rtl={props.rtl}
              stripRanked={ranked()}
            />
          </group>
        )}
      </Show>
      {/* The posters after the open card, keyed on the stable Tile reference so gliding reuses mounted SceneGraph nodes. (`Rows.kt:120-121,137`) */}
      <For each={aheadTiles()}>
        {(aheadTile: Tile) => {
          const one = (): Placed => aheadByTile().get(aheadTile)!;
          return (
            <group>
              <Show when={one().rankX !== undefined}>
                <RankNumeral
                  rank={rankOf(aheadTile, one().index)}
                  x={one().rankX!}
                  y={RANK_TOP}
                  digits={digits()}
                />
              </Show>
              <Poster
                tile={aheadTile}
                x={one().x}
                y={POSTER_Y}
                words={props.words}
                rtl={props.rtl}
                stripRanked={ranked()}
              />
            </group>
          );
        }}
      </For>
      <Show when={places().cardRankX !== null}>
        <RankNumeral
          rank={rankOf(tile(), openIndex())}
          x={places().cardRankX!}
          y={RANK_TOP}
          digits={digits()}
        />
      </Show>
      <OpenCard
        tile={tile()}
        detail={props.detail}
        words={props.words}
        x={places().card}
        rtl={props.rtl}
        stripRanked={ranked()}
      />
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
              x={places().factsX}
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
              font={scaledFont(STORY_SIZE, false, props.words[KEY.textScale])}
              color={COLOUR.text}
              lineSpacing={lineGap(STORY_SIZE, STORY_LINE, props.words[KEY.textScale])}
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
  const ranked = (): boolean => props.section.kind === "ranked";
  const digits = (): string => props.words[KEY.digits] ?? "latn";
  const top = (): number => (props.high ? NEXT_ROW_TOP.underHero : NEXT_ROW_TOP.underCard);
  const name = (): number => (props.high ? NEXT_ROW_NAME_Y.underHero : NEXT_ROW_NAME_Y.underCard);
  const places = createMemo(() => nextRowPlaces(tiles().length, props.at, NEXT_POSTERS, props.rtl, ranked()));
  const visibleTiles = createMemo(() => {
    const list = tiles();
    return places().tiles.map((one) => list[one.index]!);
  });
  const placeByTile = createMemo(() => {
    const list = tiles();
    const map = new Map<Tile, Placed>();
    for (const one of places().tiles) {
      map.set(list[one.index]!, one);
    }
    return map;
  });
  const behind = (): Placed | null => places().behind;
  return (
    <group>
      <label
        text={props.section.title ?? ""}
        translation={[PAGE_EDGE, name()]}
        width={SCREEN_WIDE - PAGE_EDGE * 2}
        horizAlign={lineStart(props.rtl)}
        font={scaledFont(ROW_NAME_SIZE, true, props.words[KEY.textScale])}
        color={COLOUR.muted}
      />
      <Show when={behind()}>
        {(placed: () => Placed) => (
          <group>
            <Show when={placed().rankX !== undefined}>
              <RankNumeral
                rank={rankOf(tiles()[placed().index]!, placed().index)}
                x={placed().rankX!}
                y={top() + (RANK_TOP - POSTER_Y)}
                digits={digits()}
                blend={BELOW}
              />
            </Show>
            <Poster
              tile={tiles()[placed().index]!}
              x={placed().x}
              y={top()}
              words={props.words}
              blend={BELOW}
              rtl={props.rtl}
              stripRanked={ranked()}
            />
          </group>
        )}
      </Show>
      <For each={visibleTiles()}>
        {(rowTile: Tile) => {
          const one = (): Placed => placeByTile().get(rowTile)!;
          return (
            <group>
              <Show when={one().rankX !== undefined}>
                <RankNumeral
                  rank={rankOf(rowTile, one().index)}
                  x={one().rankX!}
                  y={top() + (RANK_TOP - POSTER_Y)}
                  digits={digits()}
                  blend={BELOW}
                />
              </Show>
              <Poster
                tile={rowTile}
                x={one().x}
                y={top()}
                words={props.words}
                blend={BELOW}
                rtl={props.rtl}
                stripRanked={ranked()}
              />
            </group>
          );
        }}
      </For>
    </group>
  );
}
