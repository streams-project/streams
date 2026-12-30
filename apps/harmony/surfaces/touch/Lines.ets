// The lines that open something, and the name over a group of them. A port of `parts/Lines.kt` of
// the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { Seen } from '../../ports/Ports';
import { Drawing, Drawn } from './Drawn';
import { SKIP_ALL } from './Heard';
import { ICON_ONWARD, ICON_QUESTION } from './Icons';
import { QUIET, Say } from './Page';
import { argb, CORNER_CARD, INK, PLATE } from './Theme';
import {
  GROUP_FOOT, GROUP_SIDE, GROUP_TOP, GROUP_TYPE, HAIRLINE, MARK_LINE, MARK_MAST_HIGH,
  MARK_MAST_WIDE, MARK_PAGE_HIGH, MARK_PAGE_WIDE, OPEN_AIR, OPEN_CARD_HIGH, OPEN_CARD_MARK_GAP,
  OPEN_CARD_SIDE, OPEN_GAP, OPEN_HELP_GAP, OPEN_HELP_TYPE, OPEN_HIGH, OPEN_MARK, OPEN_MARK_GAP,
  OPEN_ON_GAP, OPEN_SIDE, OPEN_TYPE,
} from './Sizes';

/** The name of a group of lines. */
@ComponentV2
export struct GroupName {
  @Require @Param seen: Seen;
  @Require @Param words: string;

  build() {
    Row() {
      Say({ seen: this.seen, words: this.words, type: GROUP_TYPE, weight: 700 })
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(GROUP_SIDE),
      end: LengthMetrics.vp(GROUP_SIDE),
      top: LengthMetrics.vp(GROUP_TOP),
      bottom: LengthMetrics.vp(GROUP_FOOT),
    })
  }
}

/** The picture at the start of a line. */
export enum LineMark {
  PAGE,
  MAST,
  QUESTION,
}

/**
 * A line that opens something: a picture, a name, a quieter line under it and an arrow on. Edge to
 * edge it stands [card] false; in a card it stands alone.
 */
@ComponentV2
export struct OpenLine {
  @Require @Param seen: Seen;
  @Require @Param mark: LineMark;
  @Require @Param name: string;
  @Param help: string = '';
  @Param card: boolean = false;
  @Event go: () => void = () => {};

  build() {
    Row() {
      Stack() {
        if (this.mark === LineMark.PAGE) {
          Drawn({ what: Drawing.PAGE, wide: MARK_PAGE_WIDE + MARK_LINE, high: MARK_PAGE_HIGH + MARK_LINE, line: MARK_LINE })
        } else if (this.mark === LineMark.MAST) {
          Drawn({ what: Drawing.MAST, wide: MARK_MAST_WIDE + MARK_LINE, high: MARK_MAST_HIGH + MARK_LINE, line: MARK_LINE })
        } else {
          Image(ICON_QUESTION).width(OPEN_MARK).height(OPEN_MARK).fillColor(INK).accessibilityLevel(SKIP_ALL)
        }
      }
      .width(OPEN_MARK)
      .height(OPEN_MARK)
      .margin({ end: LengthMetrics.vp(this.card ? OPEN_CARD_MARK_GAP : OPEN_MARK_GAP) })

      Column({ space: OPEN_GAP }) {
        Say({ seen: this.seen, words: this.name, type: OPEN_TYPE, weight: this.card ? 700 : 500 })
        if (this.help.length > 0) {
          Say({ seen: this.seen, words: this.help, type: OPEN_HELP_TYPE, ink: QUIET, gap: OPEN_HELP_GAP })
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)

      Image(ICON_ONWARD)
        .width(OPEN_MARK)
        .height(OPEN_MARK)
        .fillColor(INK)
        .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
        .margin({ start: LengthMetrics.vp(OPEN_ON_GAP) })
        .accessibilityLevel(SKIP_ALL)
    }
    .width('100%')
    .constraintSize({ minHeight: this.card ? OPEN_CARD_HIGH : OPEN_HIGH })
    .padding({
      start: LengthMetrics.vp(this.card ? OPEN_CARD_SIDE : OPEN_SIDE),
      end: LengthMetrics.vp(this.card ? OPEN_CARD_SIDE : OPEN_SIDE),
      top: LengthMetrics.vp(OPEN_AIR),
      bottom: LengthMetrics.vp(OPEN_AIR),
    })
    .alignItems(VerticalAlign.Center)
    .backgroundColor(PLATE)
    .border({ width: this.card ? HAIRLINE : 0, color: argb(INK, 0.08) })
    .borderRadius(this.card ? CORNER_CARD : 0)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.help.length > 0 ? this.name + ', ' + this.help : this.name)
  }
}
