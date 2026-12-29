// Four-across portrait poster grid shared by Search and More Like This (`PosterGrid.kt`).

import { For, Show } from "@roku-sdk/solid";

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
import { scaledFont } from "./remote";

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
  const activeRow = (): number => Math.trunc(Math.max(props.focus, 0) / POSTERS_ACROSS);
  const visible = (): { index: number; tile: Tile; row: number; col: number }[] => {
    const line = activeRow();
    const out: { index: number; tile: Tile; row: number; col: number }[] = [];
    for (let index = 0; index < props.tiles.length; index++) {
      const row = Math.trunc(index / POSTERS_ACROSS);
      if (row >= line - 1 && row <= line + 2) {
        out.push({ index, tile: props.tiles[index]!, row, col: index % POSTERS_ACROSS });
      }
    }
    return out;
  };
  const cellX = (col: number): number =>
    across(props.left + col * stepX, POSTER_GRID_WIDE, props.rtl, SCREEN_WIDE);

  return (
    <group clippingRect={[0, props.top - 8, SCREEN_WIDE, SCREEN_HIGH - props.top + 8]}>
      <SlideGroup x={0} y={props.top - activeRow() * stepY} ms={SLIDE_MS}>
        <For each={visible()}>
          {(entry: { index: number; tile: Tile; row: number; col: number }) => {
            const focused = (): boolean => entry.index === props.focus;
            const art = (): string | null => tall(entry.tile.images);
            return (
              <group translation={[cellX(entry.col), entry.row * stepY]}>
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
                      text={entry.tile.name}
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
                      loadDisplayMode="scaleToZoom"
                      audioGuideText={entry.tile.name}
                      shaderCompatible={true}
                      effect={<effect borderRadius={ROUND.card} />}
                      uri={url}
                    />
                  )}
                </Show>
                <TileBadges
                  badges={entry.tile.badges}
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
