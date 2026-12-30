import { Seen, Shell } from '../../ports/Ports';
import {
  BAR_BOX, BAR_ICON, CARD_PAD, DOOR_BRAND_GAP, DOOR_BRAND_TYPE, ROW_NAME_TYPE, SIGNIN_TITLE_TYPE,
  WIDE_BUTTON_GAP,
} from './Sizes';
import { brandFont, ACCENT, BACK, CORNER_BUTTON, INK, MUTED, RAISED } from './Theme';
import { word } from './Words';

@ComponentV2
export struct ProblemScreen {
  @Require @Param seen: Seen;
  @Param title: string = '';
  @Param message: string = '';
  @Param action: string = '';
  @Event act: () => void = () => {};

  build() {
    Scroll() {
      Column({ space: WIDE_BUTTON_GAP }) {
        if (this.title.length > 0) {
          Text(this.title)
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(SIGNIN_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .textAlign(TextAlign.Center)
        }
        if (this.message.length > 0) {
          Text(this.message)
            .fontFamily(brandFont(this.seen))
            .fontSize(ROW_NAME_TYPE)
            .fontColor(MUTED)
            .textAlign(TextAlign.Center)
        }
        if (this.action.length > 0) {
          Button(this.action)
            .fontFamily(brandFont(this.seen))
            .constraintSize({ minHeight: BAR_BOX, minWidth: BAR_BOX })
            .borderRadius(CORNER_BUTTON)
            .backgroundColor(RAISED)
            .fontColor(INK)
            .onClick(this.act)
        }
      }
      .width('100%')
      .padding(CARD_PAD)
      .alignItems(HorizontalAlign.Center)
    }
    .width('100%')
    .height('100%')
    .align(Alignment.Center)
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
        Column({ space: DOOR_BRAND_GAP }) {
          if (this.seen.brand.length > 0) {
            Text(this.seen.brand)
              .fontFamily(brandFont(this.seen, 800))
              .fontSize(DOOR_BRAND_TYPE)
              .fontWeight(FontWeight.Bolder)
              .fontColor(INK)
              .textAlign(TextAlign.Center)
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
