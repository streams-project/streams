// The pages with nothing on them but a reason, and the wait while the app connects. A port of
// `help/Problem.kt` of the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { Seen, Shell } from '../../ports/Ports';
import { Reason, Say } from './Page';
import { BAR_ICON, FIRST_MARK_GAP, FIRST_NAME_TYPE, PROBLEM_AIR } from './Sizes';
import { ACCENT, BACK } from './Theme';
import { word } from './Words';

@ComponentV2
export struct ProblemScreen {
  @Require @Param seen: Seen;
  @Param title: string = '';
  @Param message: string = '';
  @Param action: string = '';
  @Event act: () => void = () => {};

  build() {
    Stack() {
      // Words twice as large can be taller than a phone on its side.
      Scroll() {
        Reason({ seen: this.seen, title: this.title, help: this.message, action: this.action, go: () => this.act() })
      }
      .constraintSize({ maxHeight: '100%' })
      .scrollBar(BarState.Off)
      .padding({ top: LengthMetrics.vp(PROBLEM_AIR), bottom: LengthMetrics.vp(PROBLEM_AIR) })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}

@ComponentV2
export struct WaitingScreen {
  @Require @Param seen: Seen;
  @Require @Param shell: Shell;

  build() {
    Stack() {
      if (this.seen.offline) {
        ProblemScreen({
          seen: this.seen,
          title: word(this.seen, 'problem.offline'),
          message: word(this.seen, 'problem.offline.help'),
          action: word(this.seen, 'problem.retry'),
          act: () => this.shell.retry(),
        })
      } else {
        Column({ space: FIRST_MARK_GAP }) {
          if (this.seen.brand.length > 0) {
            Say({ seen: this.seen, words: this.seen.brand, type: FIRST_NAME_TYPE, weight: 800, sits: TextAlign.Center })
          }
          LoadingProgress()
            .width(BAR_ICON)
            .height(BAR_ICON)
            .color(ACCENT)
            .accessibilityText(word(this.seen, 'say.loading'))
        }
        .alignItems(HorizontalAlign.Center)
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}
