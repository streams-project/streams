// The sheet over the player that says something is wrong with what is playing: `POST /v1/reports`.
// Choose a kind, then send; the thanks or the failure is said in the same place.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.

import { bundleManager } from '@kit.AbilityKit';
import { LengthMetrics } from '@kit.ArkUI';
import { encodeReport, good } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { ICON_CHECK } from './Icons';
import { reportDetail, TROUBLE_KINDS, TroubleKind } from './ReportRules';
import { lead, word, wordFor } from './Words';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_FIELD, CORNER_PANEL, INK, JOIN, PLATE, round } from './Theme';
import {
  SEASON_CHIP_HIGH, WATCH_ACTION_ICON_GAP, WATCH_ACTION_PAD_HIGH, WATCH_ACTION_PAD_SIDE, WATCH_OPTION_PAD_HIGH,
  WATCH_OPTION_PAD_SIDE, WATCH_OPTION_TYPE, WATCH_PAD, WATCH_SHEET_HIGH, WATCH_SHEET_PAD_HIGH, WATCH_SHEET_WIDE,
  WATCH_SMALL_ICON, WATCH_TITLE_TYPE,
} from './Sizes';

enum Stands {
  Asking,
  Sending,
  Failed,
  Sent,
}

/** This build, as the report names it. */
function build(): string {
  try {
    const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
    return 'harmony ' + info.versionName;
  } catch {
    return 'harmony 0';
  }
}

@ComponentV2
export struct ReportSheet {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Event done: () => void = () => {};

  @Local chosen: string = TROUBLE_KINDS[0].code;
  @Local stands: Stands = Stands.Asking;

  private send(): void {
    const play = this.seen.play;
    if (this.stands === Stands.Sending || play === null) {
      return;
    }
    this.stands = Stands.Sending;
    const detail = reportDetail(play.title, play.episode, this.seen.positionMs, play.state);
    this.shell.send('POST', '/v1/reports', encodeReport(this.chosen, build(), detail), (status: number) => {
      this.stands = good(status) ? Stands.Sent : Stands.Failed;
    });
  }

  build() {
    Stack({ alignContent: Alignment.Bottom }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.72))
        .onClick(() => this.done())

      Scroll() {
        Column({ space: WATCH_ACTION_ICON_GAP }) {
          Text(word(this.seen, 'report.problem'))
            .textAlign(lead(this.seen, word(this.seen, 'report.problem')))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WATCH_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .width('100%')

          if (this.stands === Stands.Sent) {
            Text(word(this.seen, 'report.sent'))
              .textAlign(lead(this.seen, word(this.seen, 'report.sent')))
              .fontFamily(brandFont(this.seen))
              .fontSize(WATCH_OPTION_TYPE)
              .fontColor(INK)
              .width('100%')
            this.button(word(this.seen, 'common.done'), true, () => this.done())
          } else {
            ForEach(TROUBLE_KINDS, (kind: TroubleKind) => {
              this.kindRow(kind)
            }, (kind: TroubleKind) => kind.code)

            if (this.stands === Stands.Failed) {
              Text(wordFor(this.seen, 'problem-failed'))
                .textAlign(lead(this.seen, wordFor(this.seen, 'problem-failed')))
                .fontFamily(brandFont(this.seen, 500))
                .fontSize(WATCH_OPTION_TYPE)
                .fontColor(JOIN)
                .width('100%')
            }

            Row({ space: WATCH_ACTION_ICON_GAP }) {
              this.button(word(this.seen, 'common.done'), true, () => this.send())
              this.button(word(this.seen, 'common.cancel'), false, () => this.done())
            }
          }
        }
        .width('100%')
        .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      .constraintSize({ maxWidth: WATCH_SHEET_WIDE, maxHeight: WATCH_SHEET_HIGH })
      .backgroundColor(PLATE)
      .borderRadius({ topLeft: CORNER_PANEL, topRight: CORNER_PANEL })
      .padding({
        start: LengthMetrics.vp(WATCH_PAD),
        end: LengthMetrics.vp(WATCH_PAD),
        top: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
      })
    }
    .width('100%')
    .height('100%')
    // The player is left to right; what is read over it follows the language.
    .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
  }

  @Builder
  kindRow(kind: TroubleKind) {
    Row() {
      Text(wordFor(this.seen, kind.label))
        .textAlign(lead(this.seen, wordFor(this.seen, kind.label)))
        .fontFamily(brandFont(this.seen, this.chosen === kind.code ? 700 : 400))
        .fontSize(WATCH_OPTION_TYPE)
        .fontColor(INK)
        .layoutWeight(1)
      if (this.chosen === kind.code) {
        Image(ICON_CHECK)
          .width(WATCH_SMALL_ICON)
          .height(WATCH_SMALL_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_OPTION_PAD_SIDE),
      end: LengthMetrics.vp(WATCH_OPTION_PAD_SIDE),
      top: LengthMetrics.vp(WATCH_OPTION_PAD_HIGH),
      bottom: LengthMetrics.vp(WATCH_OPTION_PAD_HIGH),
    })
    .borderRadius(CORNER_FIELD)
    .alignItems(VerticalAlign.Center)
    .onClick(() => {
      this.chosen = kind.code;
    })
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
    .accessibilitySelected(this.chosen === kind.code)
  }

  @Builder
  button(label: string, solid: boolean, act: () => void) {
    Row() {
      Text(label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(WATCH_OPTION_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(solid ? BACK : INK)
    }
    .padding({
      start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
      end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
      top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
      bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
    })
    .backgroundColor(solid ? INK : argb(INK, 0.16))
    .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
    .onClick(act)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
  }
}
