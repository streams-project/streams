// The parts the pages before and beside the films are made of: their bar, their words on lines as
// high as the reference's, and their buttons. A port of `parts/Page.kt` and `parts/PageBar.kt` of
// the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { readErrorBody } from '../../contract/read';
import { Seen } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_BACK } from './Icons';
import { Drawing, Drawn } from './Drawn';
import { sized, word, wordFor } from './Words';
import {
  argb, BACK, brandFont, CORNER_BUTTON, CORNER_CARD, INK, JOIN, MUTED, round,
} from './Theme';
import {
  BAR_BOX, BAR_BOX_EDGE, BAR_ICON, BELL_ART, CROSS_BOX, CROSS_LINE, HAIRLINE, LIGHT_HIGH,
  LIGHT_SIDE, PAGE_NAME_TYPE, PRESS_AIR, PRESS_HIGH, PRESS_SIDE, PRESS_TYPE, PRESS_WAIT,
  REASON_ACTION_TOP, REASON_ART_GAP, REASON_GAP, REASON_HELP_TYPE, REASON_SIDE, REASON_TYPE,
  REASON_WIDE, STEP_FOOT, STEP_NAME_END, STEP_NAME_START, STEP_WIDE, TOP_BAR, WORD_HIGH, WORD_TYPE,
  WRONG_TYPE,
} from './Sizes';

/** Words that are not the first thing to read, on a dark ground. */
export const QUIET: string = argb(INK, 0.75);

/** A control that cannot be used yet is drawn at this much of its strength. */
export const OFF: number = 0.4;

/** Words whose last two stay on one line, so that no line of a sentence is a single word. */
export function together(words: string): string {
  const at = words.lastIndexOf(' ');
  return words.split(' ').length < 4 ? words : words.substring(0, at) + '\u00a0' + words.substring(at + 1);
}

/** Why a change was refused, in the viewer's words. */
export function refusal(seen: Seen, reply: ArrayBuffer): string {
  const label = readErrorBody(reply)?.label ?? '';
  if (label.length > 0) {
    const said = wordFor(seen, label);
    const named = said.length > 0 ? said : wordFor(seen, 'error.' + label);
    if (named.length > 0) {
      return named;
    }
  }
  return word(seen, 'error.try_again');
}

/**
 * How high a line of the brand's letters stands: their rise (0.969 of the size) and their fall
 * (0.241), each to the nearest whole. `parts/Page.kt:116`.
 */
export function lineOf(type: number): number {
  return Math.round(type * 0.969) + Math.round(type * 0.241);
}

/** Words of ours. [gap] stands between one line and the next, and nothing above the first or below the last. */
@ComponentV2
export struct Say {
  @Require @Param seen: Seen;
  @Require @Param words: string;
  @Require @Param type: number;
  @Param ink: string = INK;
  @Param weight: number = 400;
  @Param gap: number = 0;
  @Param sits: TextAlign = TextAlign.Start;
  @Param most: number = Number.MAX_SAFE_INTEGER;

  build() {
    Text(this.words)
      .fontFamily(brandFont(this.seen, this.weight))
      .fontSize(sized(this.seen, this.type))
      .fontWeight(this.weight)
      .fontColor(this.ink)
      .lineHeight(lineOf(sized(this.seen, this.type)) + this.gap)
      .margin({ top: -this.gap / 2, bottom: -this.gap / 2 })
      .textAlign(this.sits)
      .maxLines(this.most)
      .textOverflow({ overflow: TextOverflow.Ellipsis })
  }
}

/** The arrow back, 24 in a box of 48, turned round for a right to left language. */
@ComponentV2
export struct BackBox {
  @Require @Param seen: Seen;
  @Event back: () => void = () => {};

  build() {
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
    .onClick(() => this.back())
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, 'common.back'))
  }
}

/** The bar of every page reached from another: an arrow back, and the page's name from 68 in. */
@ComponentV2
export struct PageBar {
  @Require @Param seen: Seen;
  @Require @Param name: string;
  @Event back: () => void = () => {};

  build() {
    Row() {
      BackBox({ seen: this.seen, back: () => this.back() })
        .margin({ start: LengthMetrics.vp(BAR_BOX_EDGE) })
      Text(this.name)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sized(this.seen, PAGE_NAME_TYPE))
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Start)
        .layoutWeight(1)
        .margin({ start: LengthMetrics.vp(STEP_NAME_START), end: LengthMetrics.vp(STEP_NAME_END) })
    }
    .width('100%')
    .height(TOP_BAR)
    .alignItems(VerticalAlign.Center)
  }
}

/** A page of lines or of typing: its bar, and what it holds, in a column no wider than reads well. */
@ComponentV2
export struct StepPage {
  @Require @Param seen: Seen;
  @Require @Param name: string;
  @Event back: () => void = () => {};
  @BuilderParam content: () => void;

  build() {
    Column() {
      PageBar({ seen: this.seen, name: this.name, back: () => this.back() })
      Scroll() {
        Column() {
          Column() {
            this.content()
          }
          .width('100%')
          .constraintSize({ maxWidth: STEP_WIDE })
          .alignItems(HorizontalAlign.Start)
          .padding({ bottom: STEP_FOOT })
        }
        .width('100%')
        .alignItems(HorizontalAlign.Center)
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .align(Alignment.Top)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}

/** A white button with dark words, as wide as they are. */
@ComponentV2
export struct LightButton {
  @Require @Param seen: Seen;
  @Require @Param label: string;
  @Param on: boolean = true;
  @Event go: () => void = () => {};

  build() {
    Row() {
      Text(this.label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sized(this.seen, PRESS_TYPE))
        .fontWeight(FontWeight.Bold)
        .fontColor(argb(BACK, this.on ? 1 : OFF))
        .maxLines(1)
    }
    .constraintSize({ minHeight: LIGHT_HIGH })
    .padding({ start: LengthMetrics.vp(LIGHT_SIDE), end: LengthMetrics.vp(LIGHT_SIDE) })
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .backgroundColor(argb(INK, this.on ? 1 : OFF))
    .borderRadius(round(CORNER_BUTTON, LIGHT_HIGH))
    .enabled(this.on)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.label)
  }
}

/** The one button that finishes a page of typing, as wide as the page, with its work shown in it. */
@ComponentV2
export struct FinishButton {
  @Require @Param seen: Seen;
  @Require @Param label: string;
  @Param on: boolean = true;
  @Param working: boolean = false;
  @Event go: () => void = () => {};

  build() {
    Stack() {
      Text(this.label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sized(this.seen, PRESS_TYPE))
        .fontWeight(FontWeight.Bold)
        .fontColor(argb(BACK, this.on ? 1 : OFF))
        .textAlign(TextAlign.Center)
        .opacity(this.working ? 0 : 1)
      if (this.working) {
        LoadingProgress()
          .width(PRESS_WAIT)
          .height(PRESS_WAIT)
          .color(BACK)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: PRESS_HIGH })
    .padding({ start: LengthMetrics.vp(PRESS_SIDE), end: LengthMetrics.vp(PRESS_SIDE) })
    .backgroundColor(argb(INK, this.on ? 1 : OFF))
    .borderRadius(round(CORNER_BUTTON, PRESS_HIGH))
    .enabled(this.on && !this.working)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.label)
  }
}

/** A button as wide as the page: on a plate of its own, or [edged] for the way out of a page. */
@ComponentV2
export struct WideButton {
  @Require @Param seen: Seen;
  @Require @Param label: string;
  @Param on: boolean = true;
  @Param high: number = PRESS_HIGH;
  @Param type: number = PRESS_TYPE;
  @Param fill: string = argb(INK, 0.14);
  @Param edged: boolean = false;
  @Event go: () => void = () => {};

  build() {
    Row() {
      Text(this.label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sized(this.seen, this.type))
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .textAlign(TextAlign.Center)
    }
    .width('100%')
    .constraintSize({ minHeight: this.high })
    .padding({
      start: LengthMetrics.vp(PRESS_SIDE),
      end: LengthMetrics.vp(PRESS_SIDE),
      top: LengthMetrics.vp(this.edged ? PRESS_AIR : 0),
      bottom: LengthMetrics.vp(this.edged ? PRESS_AIR : 0),
    })
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .backgroundColor(this.edged ? argb(INK, 0) : this.fill)
    .border({ width: this.edged ? HAIRLINE : 0, color: argb(INK, 0.4) })
    .borderRadius(round(CORNER_BUTTON, this.high))
    .opacity(this.on ? 1 : OFF)
    .enabled(this.on)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.label)
  }
}

/** Words that are pressed, with nothing round them, 44 high. */
@ComponentV2
export struct WordButton {
  @Require @Param seen: Seen;
  @Require @Param label: string;
  @Param on: boolean = true;
  @Param side: number = 0;
  @Event go: () => void = () => {};

  build() {
    Row() {
      Text(this.label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sized(this.seen, WORD_TYPE))
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .textAlign(TextAlign.Center)
    }
    .constraintSize({ minHeight: WORD_HIGH })
    .padding({ start: LengthMetrics.vp(this.side), end: LengthMetrics.vp(this.side) })
    .alignItems(VerticalAlign.Center)
    .borderRadius(CORNER_CARD)
    .opacity(this.on ? 1 : OFF)
    .enabled(this.on)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.label)
  }
}

/** A cross in a grey disc of [disc], reached in a box of 44. */
@ComponentV2
export struct RoundClose {
  @Require @Param says: string;
  @Require @Param disc: number;
  @Event go: () => void = () => {};

  build() {
    Stack() {
      Stack() {
        Drawn({ what: Drawing.CROSS, wide: this.disc, high: this.disc, line: CROSS_LINE })
      }
      .width(this.disc)
      .height(this.disc)
      .backgroundColor(argb(INK, 0.14))
      .borderRadius(this.disc / 2)
    }
    .width(CROSS_BOX)
    .height(CROSS_BOX)
    .onClick(() => this.go())
    .accessibilityGroup(true)
    .accessibilityText(this.says)
  }
}

/** A page with nothing on it but why, and a way on: refused, no connection, nothing here yet. */
@ComponentV2
export struct Reason {
  @Require @Param seen: Seen;
  @Require @Param title: string;
  @Param help: string = '';
  @Param action: string = '';
  @Param bell: boolean = false;
  @Event go: () => void = () => {};

  build() {
    Column({ space: REASON_GAP }) {
      if (this.bell) {
        Drawn({ what: Drawing.BELL, wide: BELL_ART, high: BELL_ART }).margin({ bottom: REASON_ART_GAP })
      }
      Say({ seen: this.seen, words: together(this.title), type: REASON_TYPE, weight: 700, sits: TextAlign.Center })
      if (this.help.length > 0) {
        Say({ seen: this.seen, words: together(this.help), type: REASON_HELP_TYPE, ink: MUTED, sits: TextAlign.Center })
      }
      if (this.action.length > 0) {
        LightButton({ seen: this.seen, label: this.action, go: () => this.go() }).margin({ top: REASON_ACTION_TOP })
      }
    }
    .constraintSize({ maxWidth: REASON_WIDE })
    .padding({ start: LengthMetrics.vp(REASON_SIDE), end: LengthMetrics.vp(REASON_SIDE) })
    .alignItems(HorizontalAlign.Center)
  }
}

/** Why something typed was not taken. */
@ComponentV2
export struct Wrong {
  @Require @Param seen: Seen;
  @Param words: string = '';

  build() {
    if (this.words.length > 0) {
      Say({ seen: this.seen, words: this.words, type: WRONG_TYPE, ink: JOIN, weight: 500 }).width('100%')
    }
  }
}
