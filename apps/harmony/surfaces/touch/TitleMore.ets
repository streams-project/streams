// The rest of what is known about a title: its cast, who made it, its age mark and its kinds, in
// centred lists under bold headings, with a round cross at the top's end. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/More.kt`.
import { LengthMetrics } from '@kit.ArkUI';
import { TitleDetail } from '../../contract/contract';
import { Seen } from '../../ports/Ports';
import { AgeTicket } from './AgeTicket';
import { SKIP_ALL, SKIP_ONE } from './Heard';
import { isSeriesKey } from './Pick';
import { argb, brandFont, CORNER_BUTTON, INK, MUTED, round, SHEET_FILL } from './Theme';
import {
  MORE_CLOSE, MORE_CLOSE_EDGE, MORE_CLOSE_GLYPH, MORE_HEAD_GAP, MORE_HEAD_TOP, MORE_HEAD_TYPE, MORE_NAME_TYPE,
  MORE_ROW, MORE_SHEET_BAR, MORE_SHEET_EDGE, MORE_TICKET_TYPE, BAR_BOX,
} from './Sizes';
import { word } from './Words';

@ComponentV2
export struct TitleMore {
  @Require @Param data: TitleDetail;
  @Require @Param seen: Seen;
  @Event close: () => void = (): void => {};

  build() {
    Column() {
      Stack() {
        Text(this.data.name)
          .fontFamily(brandFont(this.seen))
          .fontSize(MORE_HEAD_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .padding({ left: BAR_BOX, right: BAR_BOX })
        Row() {
          Stack() {
            Stack() {
              Text('×').fontSize(MORE_CLOSE_GLYPH).fontColor(INK).accessibilityLevel(SKIP_ALL)
                .fontFamily(brandFont(this.seen))
            }
            .width(MORE_CLOSE)
            .height(MORE_CLOSE)
            .backgroundColor(argb(INK, 0.2))
            .borderRadius(round(CORNER_BUTTON, MORE_CLOSE))
          }
          .width(BAR_BOX)
          .height(BAR_BOX)
          .onClick(() => this.close())
          .accessibilityGroup(true)
          .accessibilityText(word(this.seen, 'say.close'))
        }
        .width('100%')
        .justifyContent(FlexAlign.End)
        .padding({ end: LengthMetrics.vp(MORE_CLOSE_EDGE) })
      }
      .width('100%')
      .height(MORE_SHEET_BAR)

      Scroll() {
        Column() {
          this.names('title.cast', this.data.cast ?? [])
          this.names(isSeriesKey(this.data.title) ? 'title.creator' : 'title.director', this.data.made_by ?? [])
          if (this.data.age !== undefined) {
            this.heading('title.age_rating')
            Stack() {
              AgeTicket({ mark: this.data.age, em: MORE_TICKET_TYPE })
            }
            .height(MORE_ROW)
          }
          this.names('title.genres', this.data.genres ?? [])
        }
        .width('100%')
        .alignItems(HorizontalAlign.Center)
        .padding({ left: MORE_SHEET_EDGE, right: MORE_SHEET_EDGE, bottom: MORE_SHEET_BAR })
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.Top)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(SHEET_FILL)
    .onClick(() => {})
    .accessibilityLevel(SKIP_ONE)
  }

  @Builder
  heading(key: string) {
    Text(word(this.seen, key))
      .fontFamily(brandFont(this.seen))
      .fontSize(MORE_HEAD_TYPE)
      .fontWeight(FontWeight.Bold)
      .fontColor(INK)
      .constraintSize({ minHeight: MORE_ROW })
      .margin({ top: MORE_HEAD_TOP, bottom: MORE_HEAD_GAP })
  }

  @Builder
  names(key: string, all: string[]) {
    if (all.length > 0) {
      this.heading(key)
      ForEach(all, (name: string) => {
        Text(name)
          .fontFamily(brandFont(this.seen))
          .fontSize(MORE_NAME_TYPE)
          .fontColor(MUTED)
          .textAlign(TextAlign.Center)
          .constraintSize({ minHeight: MORE_ROW })
      }, (name: string) => name)
    }
  }
}
