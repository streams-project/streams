// Four-across portrait poster grid shared by Search and More Like This (`PosterGrid.kt`).

import { For, Show, createMemo } from "@roku-sdk/solid";

import { tall } from "../art";
import type { Tile } from "../contract";
import { COLOUR, ROUND, SCREEN_HIGH, SCREEN_WIDE, SLIDE_MS, TILE_BADGE_INSET, across, lineStart } from "../numbers";
import { badgeHigh } from "../parts";
import {
  POSTERS_ACROSS,
  POSTER_GRID_GAP,
  POSTER_GRID_HIGH,
  POSTER_GRID_WIDE,
} from "../focus";
import { KEY } from "../words";
import { SlideGroup, TileBadges } from "./Parts";
import { scaledFont } from "./TypeFace";

export function PosterGrid(props: {
  tiles: Tile[];
  /** Focused tile index, or -1 when another zone holds focus. */
  focus: number;
  /** Leading x offset of the grid in LTR coordinates (mirrored automatically when `rtl` is true). */
  left: number;
  /** Top y offset of the grid viewport. */
  top: number;
  words: Record<string, string>;
  rtl: boolean;
}) {
  const stepX = POSTER_GRID_WIDE + POSTER_GRID_GAP;
  const stepY = POSTER_GRID_HIGH + POSTER_GRID_GAP;
  const activeRow = createMemo(() => Math.trunc(Math.max(props.focus, 0) / POSTERS_ACROSS));
  const windowStart = createMemo(() => Math.max(0, (activeRow() - 1) * POSTERS_ACROSS));
  const windowEnd = createMemo(() => Math.min(props.tiles.length, (activeRow() + 3) * POSTERS_ACROSS));
  const visibleTiles = createMemo(() => props.tiles.slice(windowStart(), windowEnd()));
  const cellX = (col: number): number =>
    across(props.left + col * stepX, POSTER_GRID_WIDE, props.rtl, SCREEN_WIDE);

  return (
    <group clippingRect={[0, props.top - 8, SCREEN_WIDE, SCREEN_HIGH - props.top + 8]}>
      <SlideGroup x={0} y={props.top - activeRow() * stepY} ms={SLIDE_MS}>
        <For each={visibleTiles()}>
          {(tile: Tile, localIndex: () => number) => {
            const index = (): number => windowStart() + localIndex();
            const row = (): number => Math.trunc(index() / POSTERS_ACROSS);
            const col = (): number => index() % POSTERS_ACROSS;
            const focused = (): boolean => index() === props.focus;
            const art = (): string | null => tall(tile.images, POSTER_GRID_WIDE);
            return (
              <group translation={[cellX(col()), row() * stepY]}>
                <rectangle
                  width={POSTER_GRID_WIDE}
                  height={POSTER_GRID_HIGH}
                  color={COLOUR.raised}
                  effect={<effect borderRadius={ROUND.card} />}
                />
                <Show
                  when={art()}
                  keyed
                  fallback={
                    <label
                      text={tile.name}
                      translation={[TILE_BADGE_INSET, POSTER_GRID_HIGH - 96]}
                      width={POSTER_GRID_WIDE - TILE_BADGE_INSET * 2}
                      horizAlign={lineStart(props.rtl)}
                      maxLines={2}
                      wrap={true}
                      font={scaledFont("small", true, props.words[KEY.textScale])}
                      color={COLOUR.text}
                    />
                  }
                >
                  {(url: string) => (
                    <poster
                      width={POSTER_GRID_WIDE}
                      height={POSTER_GRID_HIGH}
                      loadWidth={POSTER_GRID_WIDE}
                      loadHeight={POSTER_GRID_HIGH}
                      loadDisplayMode="scaleToZoom"
                      audioGuideText={tile.name}
                      shaderCompatible={true}
                      effect={<effect borderRadius={ROUND.card} />}
                      uri={url}
                    />
                  )}
                </Show>
                <TileBadges
                  badges={tile.badges}
                  words={props.words}
                  x={TILE_BADGE_INSET}
                  y={POSTER_GRID_HIGH - TILE_BADGE_INSET - badgeHigh()}
                  rtl={props.rtl}
                  frame={POSTER_GRID_WIDE}
                />
                <Show when={focused()}>
                  <rectangle
                    width={POSTER_GRID_WIDE}
                    height={POSTER_GRID_HIGH}
                    color={COLOUR.none}
                    effect={<effect borderRadius={ROUND.card} borderWidth={4} borderColor={COLOUR.focus} />}
                  />
                </Show>
              </group>
            );
          }}
        </For>
      </SlideGroup>
    </group>
  );
}
