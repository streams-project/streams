// The three kinds of tile a row draws. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Rows.kt:249-489`.
//
// `Rows.kt:426-431` records what is NOT here and why: "There was a second shape here, a
// 184.6 x 369.2 dp panel for the first row carrying a TOP 10 corner badge and a caption chip
// reading New Episode or Watch Now. The 2026-11-11 reading of the reference has no tall first row
// and no text on a tile at all, so both are gone." A tile is a picture, sometimes a badge over it,
// and no words of its own.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { LengthMetrics } from '@kit.ArkUI';
import { Tile } from '../../contract/contract';
import { Pictures, Seen } from '../../ports/Ports';
import { Art } from './Pictures';
import { tall } from './Pick';
import { fill, number, word } from './Words';
import { SKIP_ALL } from './Heard';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, INK, PLATE, RAISED, round,
} from './Theme';
import { RANK_BESIDE, RANK_BOX_HIGH, RANK_BOX_WIDE, RANK_FIGURES, RANK_LINE } from './RankFigures';
import { ICON_INFO, ICON_MORE, ICON_PLAY, ICON_SHARE } from './Icons';
import {
  BADGE_EDGE, BADGE_NEW_CORNER, BADGE_NEW_HIGH, BADGE_NEW_PAD_SIDE, BADGE_NEW_TYPE, BADGE_PAD_SIDE, BADGE_PAD_TOP,
  BADGE_TYPE, CONTINUE_DIVIDER_HIGH, CONTINUE_DIVIDER_WIDE, CONTINUE_HIGH, CONTINUE_ICON_INFO,
  CONTINUE_ICON_MORE, CONTINUE_PLAY_DISC, CONTINUE_PLAY_ICON, CONTINUE_PROGRESS_PAD_TOP,
  CONTINUE_PROGRESS_PAD_X, CONTINUE_STRIP_HIGH, EPISODE_RING_EDGE, LIKED_SHARE_GAP,
  LIKED_SHARE_HIGH, LIKED_SHARE_ICON, LIKED_SHARE_TYPE, PROGRESS_HIGH, TILE_HIGH, TILE_WIDE,
} from './Sizes';

/** The rank a tile carries, or zero. `browse/Rows.kt:198,219`. */
export function rankOf(tile: Tile): number {
  if (tile.badges === undefined) {
    return 0;
  }
  for (const badge of tile.badges) {
    if (badge.rank !== undefined) {
      return badge.rank;
    }
  }
  return 0;
}

/** True when the server marked this title new. `browse/Rows.kt:464`. */
export function isNew(tile: Tile): boolean {
  if (tile.badges === undefined) {
    return false;
  }
  for (const badge of tile.badges) {
    if (badge.kind === 'new') {
      return true;
    }
  }
  return false;
}

/**
 * How far in the viewer is: a track at a tenth of white under a fill in the brand's accent.
 * `browse/Rows.kt:348-361`.
 *
 * Two plates and not a `Progress`: the Kotlin draws two boxes, and two boxes is a picture this
 * surface can be certain of. A `Progress` of the linear kind would want its track colour and its
 * fill colour set through attributes whose names were not read off the reference here, and getting
 * one wrong would show as a bar of the wrong colour on a device nobody has.
 */
@ComponentV2
struct Watched {
  @Require @Param percent: number;

  build() {
    Stack({ alignContent: Alignment.Start }) {
      Stack()
        .width(this.held() + '%')
        .height(PROGRESS_HIGH)
        .backgroundColor(ACCENT)
    }
    .width('100%')
    .height(PROGRESS_HIGH)
    .borderRadius(round(CORNER_BUTTON, PROGRESS_HIGH))
    .clip(true)
    // The alpha is baked into the colour and not applied with `.opacity()`: opacity would dim the
    // fill inside this node too, and the reference's fill is the accent at full strength.
    .backgroundColor(argb(INK, 0.35))
    .accessibilityLevel(SKIP_ALL)
  }

  private held(): number {
    return this.percent < 0 ? 0 : (this.percent > 100 ? 100 : this.percent);
  }
}

/**
 * One tile: the title's picture at 119 x 166.6, rounded by the brand.
 *
 * A tile draws a picture and sometimes a badge over it, and no words of its own. The title's name IS
 * the tile: it is the one thing a reader has to hear, and it comes from the answer, so it needs no
 * key (`browse/Rows.kt:443-445`).
 */
@ComponentV2
export struct TileCard {
  @Require @Param tile: Tile;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  /** A rank badge over the art, for a row that is not the ranked kind. Zero draws none. */
  @Param rank: number = 0;
  /** Whole percent watched, drawn as a bar. Below zero draws none. */
  @Param percent: number = -1;
  /** What a reader hears. The title's name unless the row has more to say about it. */
  @Param says: string = '';
  /** Leave corners square when a wrapper card (e.g. LikedTileCard) clips the outer corners. */
  @Param square: boolean = false;
  @Event open: () => void = () => {};

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Art({
        url: tall(this.tile.images, this.getUIContext().vp2px(TILE_WIDE)),
        wide: TILE_WIDE,
        high: TILE_HIGH,
        pictures: this.pictures,
      })

      if (this.rank > 0) {
        Text((this.seen.rtl ? '\u200f' : '') + fill(word(this.seen, 'badge.ranked'), 'rank', this.rank))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(BADGE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .backgroundColor(ACCENT)
          .borderRadius(BADGE_EDGE)
          .padding({ left: BADGE_PAD_SIDE, right: BADGE_PAD_SIDE, top: BADGE_PAD_TOP, bottom: BADGE_PAD_TOP })
          .margin(BADGE_EDGE);
      }

      if (isNew(this.tile) && word(this.seen, 'badge.new').length > 0) {
        Stack({ alignContent: Alignment.Bottom }) {
          Row() {
            Text(word(this.seen, 'badge.new'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(BADGE_NEW_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .maxLines(1)
          }
          .height(BADGE_NEW_HIGH)
          .alignItems(VerticalAlign.Center)
          .backgroundColor(ACCENT)
          .borderRadius({ topLeft: BADGE_NEW_CORNER, topRight: BADGE_NEW_CORNER, bottomLeft: 0, bottomRight: 0 })
          .padding({ left: BADGE_NEW_PAD_SIDE, right: BADGE_NEW_PAD_SIDE })
        }
        .width('100%')
        .height('100%')
        .hitTestBehavior(HitTestMode.None);
      }

      if (this.percent >= 0) {
        Watched({ percent: this.percent })
          .offset({ y: TILE_HIGH - PROGRESS_HIGH });
      }
    }
    .width(TILE_WIDE)
    .height(TILE_HIGH)
    .backgroundColor(RAISED)
    .borderRadius(this.square ? 0 : CORNER_CARD)
    .clip(true)
    .onClick(() => this.open())
    .accessibilityGroup(true)
    .accessibilityText(this.says.length === 0 ? this.tile.name : this.says)
  }
}

/**
 * Top 10 row item: a large outlined rank numeral beside the tile, with the poster over it.
 * `browse/Rows.kt:245-308`. The numeral is the same drawing in every language, 1 to 10; what the tile
 * says of its place is in the language's own digits.
 *
 * The numeral is one glyph drawn twice over itself, filled and then stroked. ArkUI's `Text` has no
 * stroke, so it is drawn on a `Canvas`. ASSUMED: `fillText`, `strokeText`, `font`, `lineWidth`,
 * `fillStyle` and `strokeStyle` are the ordinary members of a 2D canvas and ArkUI's
 * `CanvasRenderingContext2D` is documented as one, but these six were not read off the reference
 * one by one. If any is named differently the numeral is the only thing affected.
 *
 * It is decoration either way: "One numeral is drawn twice over itself, as a fill and as a stroke,
 * so read as it stands it is said twice. It is decoration: the place is part of what the tile itself
 * says" (`browse/Rows.kt:267-269`).
 */
@ComponentV2
export struct RankedTileCard {
  @Require @Param tile: Tile;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param rank: number;
  @Event open: () => void = () => {};

  private painter: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  build() {
    Stack({ alignContent: Alignment.BottomEnd }) {
      Stack({ alignContent: Alignment.BottomStart }) {
        Canvas(this.painter)
          .width(RANK_BOX_WIDE)
          .height(RANK_BOX_HIGH)
          .onReady(() => this.paint())
      }
      .width('100%')
      .height('100%')
      .accessibilityLevel(SKIP_ALL)

      // The poster at the end, over the numeral. It carries the place, since the numeral does not.
      TileCard({
        tile: this.tile,
        seen: this.seen,
        pictures: this.pictures,
        says: fill(fill(word(this.seen, 'say.ranked'), 'rank', number(this.rank)), 'title', this.tile.name),
        open: () => this.open(),
      })
    }
    .width(TILE_WIDE + RANK_BESIDE)
    .height(TILE_HIGH)
  }

  /** The place, dark inside, ending at the side its tile stands on. */
  private paint(): void {
    const figure = RANK_FIGURES[this.rank - 1];
    if (figure === undefined) {
      return;
    }
    const pen = this.painter;
    const edge = new Path2D(figure.edge);
    // ArkUI's `Path2D(svg)` parses coordinates in px while the canvas context works in vp.
    const density = this.getUIContext().vp2px(1);
    const scale = density > 0 ? density : 1;
    pen.clearRect(0, 0, RANK_BOX_WIDE, RANK_BOX_HIGH);
    pen.save();
    pen.translate(this.seen.rtl ? 0 : RANK_BOX_WIDE - figure.wide, 0);
    pen.scale(scale, scale);
    // The face builds a 4 out of parts that lie over one another. The dark inside is laid over the
    // line, so only the outer half of it is seen.
    pen.lineJoin = 'round';
    pen.lineWidth = (RANK_LINE * 2) / scale;
    pen.strokeStyle = argb(INK, 0.55);
    pen.stroke(edge);
    pen.fillStyle = BACK;
    pen.fill(edge);
    pen.restore();
  }
}

/**
 * Continue Watching tile: art with a progress bar, and info and menu buttons under the art.
 * `browse/Rows.kt:311-424`.
 *
 * The bar is drawn, so how far in the viewer is has to be said: "a reader otherwise hears the same
 * words for a title half watched and one not started" (`browse/Rows.kt:330-331`).
 */
@ComponentV2
export struct ContinueCard {
  @Require @Param tile: Tile;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Event open: () => void = () => {};
  @Event openInfo: () => void = () => {};
  @Event remove: () => void = () => {};

  build() {
    Column() {
      Stack({ alignContent: Alignment.Center }) {
        Art({
          url: tall(this.tile.images, this.getUIContext().vp2px(TILE_WIDE)),
          wide: TILE_WIDE,
          high: CONTINUE_HIGH,
          pictures: this.pictures,
        })
        Stack() {
          Image(ICON_PLAY)
            .width(CONTINUE_PLAY_ICON)
            .height(CONTINUE_PLAY_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(CONTINUE_PLAY_DISC)
        .height(CONTINUE_PLAY_DISC)
        .backgroundColor(argb(BLACK, 0.55))
        .border({ width: EPISODE_RING_EDGE, color: argb(INK, 0.9) })
        .borderRadius(round(CORNER_BUTTON, CONTINUE_PLAY_DISC))
        .accessibilityLevel(SKIP_ALL)
      }
      .width('100%')
      .height(CONTINUE_HIGH)
      .onClick(() => this.open())
      .accessibilityGroup(true)
      .accessibilityText(this.watched())

      Stack() {
        Watched({ percent: this.tile.percent ?? 0 })
      }
      .width('100%')
      .padding({
        top: LengthMetrics.vp(CONTINUE_PROGRESS_PAD_TOP),
        start: LengthMetrics.vp(CONTINUE_PROGRESS_PAD_X),
        end: LengthMetrics.vp(CONTINUE_PROGRESS_PAD_X),
      })

      Row() {
        Stack() {
          Image(ICON_INFO)
            .width(CONTINUE_ICON_INFO)
            .height(CONTINUE_ICON_INFO)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .layoutWeight(1)
        .height('100%')
        .onClick(() => this.openInfo())
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.more_info'))

        Stack()
          .width(CONTINUE_DIVIDER_WIDE)
          .height(CONTINUE_DIVIDER_HIGH)
          .backgroundColor(argb(INK, 0.2))
          .accessibilityLevel(SKIP_ALL)

        Stack() {
          Image(ICON_MORE)
            .width(CONTINUE_ICON_MORE)
            .height(CONTINUE_ICON_MORE)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .layoutWeight(1)
        .height('100%')
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'say.more_options'))
        // The one-argument form, which opens on a tap of the node it is bound to.
        .bindMenu(this.away())
      }
      .width('100%')
      .height(CONTINUE_STRIP_HIGH)
      .alignItems(VerticalAlign.Center)
      .backgroundColor(PLATE)
    }
    .width(TILE_WIDE)
    .backgroundColor(PLATE)
    .borderRadius(CORNER_CARD)
    .clip(true)
  }

  /** The one thing that menu offers: taking this title out of the row. `browse/Rows.kt:407-419`. */
  private away(): MenuElement[] {
    return [
      {
        value: word(this.seen, 'row.continue.remove'),
        action: () => this.remove(),
      },
    ];
  }

  private watched(): string {
    const percent = this.tile.percent;
    if (percent === undefined) {
      return this.tile.name;
    }
    const held = percent < 0 ? 0 : (percent > 100 ? 100 : percent);
    return fill(fill(word(this.seen, 'say.watched'), 'title', this.tile.name), 'percent', held);
  }
}

/**
 * Liked tile on the personal page (`nav.mine`): tall poster over a Share foot (`mine/Mine.kt`, capture 161208).
 */
@ComponentV2
export struct LikedTileCard {
  @Require @Param tile: Tile;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Event open: () => void = () => {};
  @Event share: () => void = () => {};

  build() {
    Column() {
      TileCard({
        tile: this.tile,
        seen: this.seen,
        pictures: this.pictures,
        square: true,
        open: () => this.open(),
      })

      Row({ space: LIKED_SHARE_GAP }) {
        Image(ICON_SHARE)
          .width(LIKED_SHARE_ICON)
          .height(LIKED_SHARE_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
        Text(word(this.seen, 'title.share'))
          .fontFamily(brandFont(this.seen, 500))
          .fontSize(LIKED_SHARE_TYPE)
          .fontWeight(FontWeight.Medium)
          .fontColor(INK)
          .maxLines(1)
      }
      .width('100%')
      .height(LIKED_SHARE_HIGH)
      .justifyContent(FlexAlign.Center)
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.share())
      .accessibilityGroup(true)
    }
    .width(TILE_WIDE)
    .backgroundColor(PLATE)
    .borderRadius(CORNER_CARD)
    .clip(true)
  }
}
