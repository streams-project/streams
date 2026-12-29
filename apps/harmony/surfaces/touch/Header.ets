// The top of a main page, pinned, and the chip row under it. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Header.kt`.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
// `LengthMetrics` is how a layout mirrors: `LocalizedPadding`, `LocalizedMargin` and
// `LocalizedBorderRadiuses` take `start`/`end` (and `topStart`/`topEnd`) rather than left and right,
// and their fields are typed `LengthMetrics` with no plain-number branch, so a bare number in one of
// them is refused. The reference's RTL guide is explicit: "use the generalized direction terms start
// and end as parameter types instead of absolute terms".
import { LengthMetrics } from '@kit.ArkUI';
import { Profile } from '../../contract/contract';
import { Face } from './Face';
import { Pictures, Seen } from '../../ports/Ports';
import { Art } from './Pictures';
import { fill, number, word } from './Words';
import { SKIP_ALL } from './Heard';
import {
  ACCENT, argb, BLACK, CHIP_INK, CORNER_BUTTON, CORNER_CHIP, CORNER_CHIP_END, INK, JOIN, round,
} from './Theme';
import { ICON_BACK, ICON_BELL, ICON_CARET_DOWN, ICON_MORE } from './Icons';
import {
  BAR_BOX, BAR_BOX_EDGE, BAR_BOX_GAP, BAR_FACE, BAR_ICON, BELL_COUNT_END, BELL_COUNT_PAD_SIDE,
  BELL_COUNT_PAD_TOP, BELL_COUNT_TOP, BELL_COUNT_TYPE, CHIP_CARET, CHIP_CARET_GAP, CHIP_EDGE,
  CHIP_GAP, CHIP_HIGH, CHIP_PAD, CHIP_ROW, CHIP_TYPE, HAIRLINE, KIDS_BADGE_CORNER,
  KIDS_BADGE_PAD_SIDE, KIDS_BADGE_PAD_TOP, KIDS_BADGE_TYPE, MARK, OUTLINE_HIGH, PAGE_NAME_TYPE,
  TITLE_FACTS_TYPE, TOP_BAR,
} from './Sizes';

/**
 * The top bar: the brand's mark and the page's name at the start, the bell at the end.
 *
 * Reference: mark box 48 x 44 at 3.9, name from 51.9, 44 buttons, drawn at 48 because that is the
 * smallest a finger should be asked for (`browse/Header.kt:52-54`). On a page reached from a chip
 * the mark gives way to a back arrow, as the reference's does.
 */
@ComponentV2
export struct TopBar {
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  /** The page's own name, already translated by the server. */
  @Require @Param name: string;
  /** True on a page that was reached from a chip, where the mark becomes a back arrow. */
  @Param back: boolean = false;
  @Param unread: number = 0;
  @Param hasBell: boolean = true;
  @Param hasMore: boolean = false;
  @Param person: Profile | null = null;
  @Event goPerson: () => void = () => {};
  @Event goBack: () => void = () => {};
  @Event goBell: () => void = () => {};
  @Event goMore: () => void = () => {};

  build() {
    Row() {
      // Either a back arrow, which is a control and needs words, or the brand's mark, which is
      // decoration: "the page's own name is drawn next to it and says the same thing"
      // (`browse/Header.kt:70-72`).
      Stack() {
        if (this.person !== null) {
          Face({ person: this.person, server: this.seen.server, pictures: this.pictures, box: BAR_FACE,
            letterType: TITLE_FACTS_TYPE })
        } else if (this.back) {
          Image(ICON_BACK)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        } else {
          // The mark comes from the server, not from resources (`browse/Header.kt:87`), so it is a
          // picture like any other and goes through the port.
          Art({
            url: this.seen.server.length === 0 ? null : this.seen.server + '/mark.svg',
            wide: MARK,
            high: MARK,
            pictures: this.pictures,
          })
            .width(MARK)
            .height(MARK)
        }
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .margin({ start: LengthMetrics.vp(BAR_BOX_EDGE) })
      .onClick(() => {
        if (this.back) {
          this.goBack();
        } else if (this.person !== null) {
          this.goPerson();
        }
      })
      .focusable(this.back)
      .accessibilityGroup(this.back)
      .accessibilityText(this.back ? word(this.seen, 'common.back') : '')
      .accessibilityLevel(this.back ? 'auto' : SKIP_ALL)

      Row({ space: CHIP_CARET_GAP }) {
        Text(this.name)
          .fontSize(PAGE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .flexShrink(1)
        if (this.person !== null && this.person.kids) {
          Text(word(this.seen, 'profile.badge.kids'))
            .fontSize(KIDS_BADGE_TYPE)
            .fontWeight(FontWeight.Bolder)
            .fontColor(INK)
            .backgroundColor(JOIN)
            .borderRadius(KIDS_BADGE_CORNER)
            .padding({
              start: LengthMetrics.vp(KIDS_BADGE_PAD_SIDE),
              end: LengthMetrics.vp(KIDS_BADGE_PAD_SIDE),
              top: LengthMetrics.vp(KIDS_BADGE_PAD_TOP),
              bottom: LengthMetrics.vp(KIDS_BADGE_PAD_TOP),
            })
            .accessibilityLevel(SKIP_ALL)
        }
        if (this.person !== null) {
          Image(ICON_CARET_DOWN)
            .width(CHIP_CARET)
            .height(CHIP_CARET)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
      }
      .layoutWeight(1)
      .alignItems(VerticalAlign.Center)
      .onClick(() => {
        if (this.person !== null) {
          this.goPerson();
        }
      })
      .focusable(this.person !== null)
      .accessibilityGroup(this.person !== null)
      .accessibilityText(this.person === null ? '' : this.name + ', ' + word(this.seen, 'menu.switch'))

      if (this.hasBell) {
        Stack() {
          Image(ICON_BELL)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)

          if (this.unread > 0) {
            Stack({ alignContent: Alignment.TopEnd }) {
              // The count is drawn on the bell, so the bell says it (`browse/Header.kt:100-105`).
              Text(this.unread > 9 ? number(9) + '+' : number(this.unread))
                .fontSize(BELL_COUNT_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .backgroundColor(ACCENT)
                .borderRadius(round(CORNER_BUTTON, TITLE_FACTS_TYPE))
                .padding({
                  start: LengthMetrics.vp(BELL_COUNT_PAD_SIDE),
                  end: LengthMetrics.vp(BELL_COUNT_PAD_SIDE),
                  top: LengthMetrics.vp(BELL_COUNT_PAD_TOP),
                  bottom: LengthMetrics.vp(BELL_COUNT_PAD_TOP),
                })
                .maxLines(1)
                .margin({ top: LengthMetrics.vp(BELL_COUNT_TOP), end: LengthMetrics.vp(BELL_COUNT_END) })
                .accessibilityLevel(SKIP_ALL)
            }
            .width('100%')
            .height('100%')
            .accessibilityLevel(SKIP_ALL)
          }
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => this.goBell())
        .accessibilityGroup(true)
        .accessibilityText(this.bellSays())
      }

      if (this.hasMore) {
        Stack() {
          Image(ICON_MORE)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => this.goMore())
        .focusable(true)
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'say.more_options'))
      }

      if (this.hasBell || this.hasMore) {
        Stack().width(BAR_BOX_GAP)
      }
    }
    .width('100%')
    .height(TOP_BAR)
    .alignItems(VerticalAlign.Center)
  }

  private bellSays(): string {
    if (this.unread > 0) {
      return fill(word(this.seen, 'say.notifications_unread'), 'n', this.unread);
    }
    return word(this.seen, 'notifications.title');
  }
}

/** One chip of the row: what it says, whether it is chosen, and whether it drops a menu. */
export class Chip {
  readonly word: string;
  readonly chosen: boolean;
  readonly drops: boolean;
  readonly go: () => void;

  constructor(word: string, chosen: boolean, drops: boolean, go: () => void) {
    this.word = word;
    this.chosen = chosen;
    this.drops = drops;
    this.go = go;
  }
}

/**
 * The chip row under the top bar, as the reference's: 49 chips from 16 in, 6 apart, 16 padding, a
 * tenth of white under a 1 edge of a tenth of white, words 15 medium (`browse/Header.kt:142-148`).
 *
 * "The row reads as one group: the first chip's outer side and the last chip's are round
 * (`brand.json` `chip_end_radius`), every other corner takes `chip_radius`. Start and end follow the
 * reading direction, so the group mirrors in Arabic and Hebrew."
 *
 * That mirroring is the whole reason the corners are set with `LocalizedBorderRadiuses` and not with
 * `topLeft`/`topRight`: the reference's RTL guide says to "use the generalized direction terms start
 * and end as parameter types instead of absolute terms", and `borderRadius` is on its list of
 * universal attributes that mirror.
 */
@ComponentV2
export struct ChipRow {
  @Require @Param seen: Seen;
  @Require @Param chips: Chip[];
  /** 1 while the row is shown, 0 once the page has scrolled it away. */
  @Param shown: number = 1;
  /** True on feeds like New & Popular where each chip is an individual pill rather than a joined bar. */
  @Param separate: boolean = false;

  build() {
    List({ space: CHIP_GAP }) {
      Repeat<Chip>(this.chips)
        .each((held: RepeatItem<Chip>) => {
          ListItem() {
            this.one(held.item, held.index);
          }
        })
        // By place, not by word: "the row always opens at its first chip, however the menu
        // arrives. The word is the key -- two chips of one row never carry the same one"
        // (`browse/Header.kt:161-164`).
        .key((chip: Chip, index: number) => chip.word)
        .virtualScroll()
    }
    .listDirection(Axis.Horizontal)
    .scrollBar(BarState.Off)
    .width('100%')
    .height(CHIP_ROW)
    .contentStartOffset(CHIP_EDGE)
    .opacity(this.shown)
  }

  @Builder
  one(chip: Chip, index: number) {
    Row() {
      Text(chip.word)
        .fontSize(CHIP_TYPE)
        .fontWeight(FontWeight.Medium)
        .fontColor(this.ink(chip))
        .maxLines(1)

      if (chip.drops) {
        Stack().width(CHIP_CARET_GAP)
        Image(ICON_CARET_DOWN)
          .width(CHIP_CARET)
          .height(CHIP_CARET)
          .fillColor(this.ink(chip))
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .height(this.high())
    .padding({ start: LengthMetrics.vp(CHIP_PAD), end: LengthMetrics.vp(CHIP_PAD) })
    .backgroundColor(this.fillOf(chip))
    .borderRadius(this.corners(index))
    .border({ width: HAIRLINE, color: this.edgeOf(chip) })
    .onClick(chip.go)
    // A chip draws its own word, and the caret beside it is inside this node, so the word is
    // gathered rather than given again (`browse/Header.kt:199-200`).
    .accessibilityGroup(true)
  }

  /** A single chip that drops a menu is drawn as an outline, and shorter. `browse/Header.kt:151-152`. */
  private isOutline(): boolean {
    return this.chips.length === 1 && this.chips[0].drops;
  }

  private high(): number {
    return this.isOutline() || this.separate ? OUTLINE_HIGH : CHIP_HIGH;
  }

  /**
   * The group's corners. `browse/Header.kt:169-180`: an outline chip is cornered all round; in a
   * group the first chip's outer side and the last chip's are round and every other corner takes
   * the chip radius. Separate feed pills round every corner to a pill.
   */
  private corners(index: number): LocalizedBorderRadiuses {
    const inner = LengthMetrics.vp(CORNER_CHIP);
    const outer = LengthMetrics.vp(round(CORNER_CHIP_END, this.high()));
    if (this.separate) {
      return { topStart: outer, topEnd: outer, bottomStart: outer, bottomEnd: outer };
    }
    if (this.isOutline()) {
      return { topStart: inner, topEnd: inner, bottomStart: inner, bottomEnd: inner };
    }
    const first = index === 0;
    const last = index === this.chips.length - 1;
    return {
      topStart: first ? outer : inner,
      bottomStart: first ? outer : inner,
      topEnd: last ? outer : inner,
      bottomEnd: last ? outer : inner,
    };
  }

  private fillOf(chip: Chip): string {
    if (chip.chosen) {
      return INK;
    }
    return this.isOutline() || this.separate ? argb(INK, 0) : argb(INK, 0.1);
  }

  private edgeOf(chip: Chip): string {
    if (chip.chosen) {
      return argb(INK, 0);
    }
    return this.isOutline() || this.separate ? argb(INK, 0.4) : argb(INK, 0.1);
  }

  private ink(chip: Chip): string {
    return chip.chosen ? BLACK : CHIP_INK;
  }
}
