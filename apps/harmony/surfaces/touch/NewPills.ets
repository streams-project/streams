// The pills of New & Popular, one for each section with a small picture of what it is. A port of
// `SectionPills` in `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/NewPopular.kt`.
import { LengthMetrics } from '@kit.ArkUI';
import { Section } from '../../contract/contract';
import { Seen } from '../../ports/Ports';
import { pillArt } from './NewLines';
import { PillPicture } from './PillArt';
import {
  HAIRLINE, PILL_ART_GAP, PILL_GAP, PILL_HIGH, PILL_PAD, PILL_ROW, PILL_TYPE, ROW_START,
} from './Sizes';
import { argb, BACK, brandFont, CORNER_BUTTON, INK, round } from './Theme';

/** The lit one is brought to the middle of its line. */
@ComponentV2
export struct NewPills {
  @Require @Param seen: Seen;
  @Require @Param sections: Section[];
  /** The id of the section whose pill is lit. */
  @Require @Param lit: string;
  @Event open: (section: Section) => void = (_section: Section) => {};

  private scroller: Scroller = new Scroller();

  @Monitor('lit')
  moved(): void {
    const at = this.sections.findIndex((section: Section) => section.id === this.lit);
    if (at >= 0) {
      this.scroller.scrollToIndex(at, true, ScrollAlign.CENTER);
    }
  }

  build() {
    List({ space: PILL_GAP, scroller: this.scroller }) {
      Repeat<Section>(this.sections)
        .each((held: RepeatItem<Section>) => {
          ListItem() {
            this.pill(held.item, held.item.id === this.lit);
          }
        })
        .key((section: Section) => section.id)
        .virtualScroll()
    }
    .listDirection(Axis.Horizontal)
    .alignListItem(ListItemAlign.Center)
    .scrollBar(BarState.Off)
    .contentStartOffset(ROW_START)
    .contentEndOffset(ROW_START)
    .width('100%')
    .height(PILL_ROW)
  }

  @Builder
  pill(section: Section, on: boolean) {
    Row({ space: PILL_ART_GAP }) {
      PillPicture({ art: pillArt(section.kind, section.id) })
      Text(section.title ?? '')
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(PILL_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(on ? BACK : INK)
        .maxLines(1)
    }
    .height(PILL_HIGH)
    .padding({ start: LengthMetrics.vp(PILL_PAD), end: LengthMetrics.vp(PILL_PAD) })
    .alignItems(VerticalAlign.Center)
    .backgroundColor(on ? INK : argb(INK, 0))
    .border({ width: HAIRLINE, color: argb(INK, on ? 0 : 0.4) })
    .borderRadius(round(CORNER_BUTTON, PILL_HIGH))
    .onClick(() => this.open(section))
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilitySelected(on)
  }
}
