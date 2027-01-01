// The parts the pages of the personal tab share: the bar over a page reached from another, the
// close cross, the marks the brand has no file for, the arrow at the end of a line and the switch.
// Ports of `parts/PageBar.kt`, `parts/Sheet.kt` and `parts/LineMarks.kt` of the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { Seen } from '../../ports/Ports';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { ICON_BACK, ICON_ONWARD } from './Icons';
import {
  BACK_NAME_GAP, BAR_BOX, BAR_BOX_EDGE, BAR_ICON, BAR_TYPE_GROWS, CLOSE_CROSS, CLOSE_DISC,
  CLOSE_LINE, LINE_ARROW, LINE_MARK, LINE_MARK_STROKE, PAGE_NAME_END, PAGE_NAME_TYPE, SWITCH_HIGH,
  SWITCH_KNOB, SWITCH_WIDE, TOP_BAR,
} from './Sizes';
import { ACCENT, argb, brandFont, CORNER_BUTTON, INK, RAISED, round } from './Theme';
import { lead, word } from './Words';

/** The second line of a card and the story of a title: words that are not the first to read. */
export const SECOND_INK: string = argb(INK, 0.75);

/**
 * The bar of every page reached from another: an arrow back and the page's name, 68 from the edge
 * whatever stands after it. `end` is for a page that has something to do in its bar.
 */
@ComponentV2
export struct PageBar {
  @Require @Param seen: Seen;
  @Require @Param name: string;
  @Event back: () => void = () => {};
  @BuilderParam end: () => void = this.nothing;

  @Builder
  nothing() {
  }

  build() {
    Row() {
      Stack() {
        Image(ICON_BACK)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .margin({ start: LengthMetrics.vp(BAR_BOX_EDGE) })
      .onClick(() => this.back())
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'common.back'))

      Text(this.name)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(PAGE_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        // The bar does not grow, so its words follow the viewer's text size only so far.
        .maxFontScale(BAR_TYPE_GROWS)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(lead(this.seen, this.name))
        .layoutWeight(1)
        .margin({ start: LengthMetrics.vp(BACK_NAME_GAP), end: LengthMetrics.vp(PAGE_NAME_END) })
      this.end()
    }
    .width('100%')
    .height(TOP_BAR)
    .alignItems(VerticalAlign.Center)
  }
}

/** The cross that shuts a sheet, thin in its disc. The control it stands in says what it does. */
@ComponentV2
export struct CloseCross {
  private pen: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  private paint(): void {
    const pen = this.pen;
    const near = (CLOSE_DISC - CLOSE_CROSS) / 2;
    const far = near + CLOSE_CROSS;
    pen.clearRect(0, 0, CLOSE_DISC, CLOSE_DISC);
    pen.strokeStyle = INK;
    pen.lineWidth = CLOSE_LINE;
    pen.lineCap = 'round';
    pen.beginPath();
    pen.moveTo(near, near);
    pen.lineTo(far, far);
    pen.moveTo(far, near);
    pen.lineTo(near, far);
    pen.stroke();
  }

  build() {
    Canvas(this.pen)
      .width(CLOSE_DISC)
      .height(CLOSE_DISC)
      .backgroundColor(argb(INK, 0.14))
      .borderRadius(round(CORNER_BUTTON, CLOSE_DISC))
      .onReady(() => this.paint())
      .accessibilityLevel(SKIP_ALL)
  }
}

/** The marks of the settings that the brand has no icon for. */
export enum Mark {
  /** This device and the others: a phone, 13 by 21 with its line at the foot. */
  PHONE,
  /** The network: a mast with waves on both sides. */
  AERIAL,
}

/** One of those marks, drawn in a box of 24 with a line of 1.7. `parts/LineMarks.kt:25-41`. */
@ComponentV2
export struct DrawnMark {
  @Require @Param mark: Mark;
  @Param colour: string = INK;
  @Param box: number = LINE_MARK;

  private pen: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  @Monitor('mark', 'colour', 'box')
  again(): void {
    this.paint();
  }

  private paint(): void {
    const pen = this.pen;
    pen.clearRect(0, 0, this.box, this.box);
    pen.save();
    pen.scale(this.box / LINE_MARK, this.box / LINE_MARK);
    pen.strokeStyle = this.colour;
    pen.lineWidth = LINE_MARK_STROKE;
    pen.lineCap = 'round';
    pen.lineJoin = 'round';
    if (this.mark === Mark.PHONE) {
      this.phone(pen);
    } else {
      this.aerial(pen);
    }
    pen.restore();
  }

  private phone(pen: CanvasRenderingContext2D): void {
    const quarter = Math.PI / 2;
    pen.beginPath();
    pen.arc(15.9, 4.1, 2.6, -quarter, 0);
    pen.arc(15.9, 19.9, 2.6, 0, quarter);
    pen.arc(8.1, 19.9, 2.6, quarter, quarter * 2);
    pen.arc(8.1, 4.1, 2.6, quarter * 2, quarter * 3);
    pen.closePath();
    pen.moveTo(10.5, 19);
    pen.lineTo(13.5, 19);
    pen.stroke();
  }

  private aerial(pen: CanvasRenderingContext2D): void {
    const reach = 42 * Math.PI / 180;
    pen.beginPath();
    pen.arc(12, 9.56, 2.02, 0, Math.PI * 2);
    pen.stroke();
    for (const far of [5.04, 8.4]) {
      pen.beginPath();
      pen.arc(12, 9.56, far, -reach, reach);
      pen.stroke();
      pen.beginPath();
      pen.arc(12, 9.56, far, Math.PI - reach, Math.PI + reach);
      pen.stroke();
    }
    pen.beginPath();
    pen.moveTo(12, 11.58);
    pen.lineTo(12, 22);
    pen.stroke();
  }

  build() {
    Canvas(this.pen)
      .width(this.box)
      .height(this.box)
      .onReady(() => this.paint())
      .accessibilityLevel(SKIP_ALL)
  }
}

/** The picture at the start of a line: one of the brand's icons, or one of the marks above. */
@ComponentV2
export struct LineIcon {
  @Require @Param icon: Resource | Mark;
  @Param colour: string = INK;

  build() {
    if (typeof this.icon === 'number') {
      DrawnMark({ mark: this.icon as Mark, colour: this.colour })
    } else {
      Image(this.icon as Resource)
        .width(LINE_MARK)
        .height(LINE_MARK)
        .fillColor(this.colour)
        .accessibilityLevel(SKIP_ALL)
    }
  }
}

/** The arrow at the end of a line that opens something. */
@ComponentV2
export struct LineArrow {
  @Require @Param seen: Seen;

  build() {
    Image(ICON_ONWARD)
      .width(LINE_ARROW)
      .height(LINE_ARROW)
      .fillColor(INK)
      .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
      .accessibilityLevel(SKIP_ALL)
  }
}

/** The switch of a settings line, as large as Android's: 52 by 32 with a knob of 24. */
@ComponentV2
export struct PageSwitch {
  @Require @Param on: boolean;
  @Require @Param says: string;
  @Event changed: (on: boolean) => void = (_on: boolean) => {};

  build() {
    Toggle({ type: ToggleType.Switch, isOn: this.on })
      .width(SWITCH_WIDE)
      .height(SWITCH_HIGH)
      .selectedColor(ACCENT)
      .switchPointColor(INK)
      .switchStyle({
        pointRadius: SWITCH_KNOB / 2,
        pointColor: INK,
        unselectedColor: RAISED,
        trackBorderRadius: SWITCH_HIGH / 2,
      })
      .onChange((on: boolean) => this.changed(on))
      .accessibilityText(this.says)
  }
}
