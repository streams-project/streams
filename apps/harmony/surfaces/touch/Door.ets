// The door (`start`) and sign-in (`sign_in`) screens. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/door/Doors.kt`.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
// `LengthMetrics` is how a layout mirrors: `LocalizedPadding` and `LocalizedMargin` take
// `start`/`end` rather than left and right, and their fields are typed `LengthMetrics` with no
// plain-number branch.
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS } from '../../contract/contract';
import { sendCodeAction, signInAction, signInCodeAction } from '../../contract/effects';
import { Seen, Shell } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_BACK } from './Icons';
import { word } from './Words';
import {
  ACCENT, argb, BACK, CORNER_BUTTON, CORNER_FIELD, INK, JOIN, MUTED, RAISED, round,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CATEGORY_PAD_SIDE, CHIP_PAD, DOOR_BRAND_GAP, DOOR_BRAND_TYPE,
  DOOR_BUTTON_GAP, DOOR_BUTTON_HIGH, DOOR_PAD, HAIRLINE, NOTICE_BAR, NOTICE_BAR_EDGE,
  SIGNIN_FIELD_GAP, SIGNIN_GAP, SIGNIN_NOTICE_GAP, SIGNIN_PAD_HIGH, SIGNIN_PAD_SIDE,
  SIGNIN_TITLE_TYPE, TITLE_SYNOPSIS_TYPE, WIDE_BUTTON_TYPE,
} from './Sizes';

@ComponentV2
struct DoorButton {
  @Require @Param label: string;
  @Param primary: boolean = true;
  @Event tap: () => void = () => {};

  build() {
    Row() {
      Text(this.label)
        .fontSize(WIDE_BUTTON_TYPE)
        .fontWeight(this.primary ? FontWeight.Bold : FontWeight.Medium)
        .fontColor(INK)
        .textAlign(TextAlign.Center)
    }
    .width('100%')
    .constraintSize({ minWidth: DOOR_BUTTON_HIGH, minHeight: DOOR_BUTTON_HIGH })
    .padding({
      start: LengthMetrics.vp(CATEGORY_PAD_SIDE),
      end: LengthMetrics.vp(CATEGORY_PAD_SIDE),
      top: LengthMetrics.vp(DOOR_BUTTON_GAP),
      bottom: LengthMetrics.vp(DOOR_BUTTON_GAP),
    })
    .backgroundColor(this.primary ? ACCENT : RAISED)
    .borderRadius(round(CORNER_BUTTON, DOOR_BUTTON_HIGH))
    .border({ width: HAIRLINE, color: this.primary ? argb(INK, 0) : argb(INK, 0.16) })
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .onClick(() => this.tap())
    .accessibilityGroup(true)
    .accessibilityText(this.label)
  }
}

/**
 * The landing screen (`target === 'start'`). `door/Doors.kt:50-78`.
 *
 * Accounts-off servers never reach this screen (`platform/core/src/routes.rs` holds `wait` until
 * `/v1/hello` resolves, then routes `/` straight to `home`). The landing opens only when accounts
 * are required and offers Sign In and Get Help.
 */
@ComponentV2
export struct DoorScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  build() {
    Column() {
      Text(this.seen.brand)
        .fontSize(DOOR_BRAND_TYPE)
        .fontWeight(FontWeight.Bolder)
        .fontColor(INK)
        .textAlign(TextAlign.Center)

      Stack().height(DOOR_BRAND_GAP)

      DoorButton({
        label: word(this.seen, 'door.sign_in'),
        primary: true,
        tap: () => this.shell.go(ADDRESS.SIGN_IN),
      })

      Stack().height(DOOR_BUTTON_GAP)

      DoorButton({
        label: word(this.seen, 'door.help'),
        primary: false,
        tap: () => this.shell.go(ADDRESS.HELP),
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
    .padding({
      start: LengthMetrics.vp(DOOR_PAD),
      end: LengthMetrics.vp(DOOR_PAD),
      top: LengthMetrics.vp(DOOR_PAD),
      bottom: LengthMetrics.vp(DOOR_PAD),
    })
    .justifyContent(FlexAlign.Center)
    .alignItems(HorizontalAlign.Center)
  }
}

/** Email + password or email verification-code sign-in (`target === 'sign_in'`). `door/Doors.kt:80-136`. */
@ComponentV2
export struct SignInScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local email: string = '';
  @Local password: string = '';
  @Local code: string = '';
  @Local codeMode: boolean = false;

  private submit(): void {
    if (this.codeMode) {
      this.shell.act(signInCodeAction(this.email.trim(), this.code.trim()));
      return;
    }
    this.shell.act(signInAction(this.email, this.password));
  }

  private requestCode(): void {
    this.codeMode = true;
    const trimmed = this.email.trim();
    if (trimmed.length > 0) {
      this.shell.act(sendCodeAction(trimmed));
    }
  }

  build() {
    Column() {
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
        .onClick(() => this.shell.back())
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.back'))
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      Scroll() {
        Column() {
          Text(word(this.seen, 'door.sign_in'))
            .fontSize(SIGNIN_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)

        Stack().height(SIGNIN_GAP)

        TextInput({
          text: this.email,
          placeholder: word(this.seen, 'signin.email'),
        })
          .type(InputType.Email)
          .enterKeyType(EnterKeyType.Next)
          .width('100%')
          .constraintSize({ minHeight: DOOR_BUTTON_HIGH })
          .padding({
            start: LengthMetrics.vp(CHIP_PAD),
            end: LengthMetrics.vp(CHIP_PAD),
            top: LengthMetrics.vp(SIGNIN_FIELD_GAP),
            bottom: LengthMetrics.vp(SIGNIN_FIELD_GAP),
          })
          .backgroundColor(RAISED)
          .borderRadius(CORNER_FIELD)
          .border({ width: HAIRLINE, color: argb(INK, 0.28) })
          .fontSize(TITLE_SYNOPSIS_TYPE)
          .placeholderColor(MUTED)
          .fontColor(INK)
          .caretColor(INK)
          .onChange((value: string) => {
            this.email = value;
          })
          .accessibilityText(word(this.seen, 'signin.email'))

        Stack().height(SIGNIN_FIELD_GAP)

        if (this.codeMode) {
          TextInput({
            text: this.code,
            placeholder: word(this.seen, 'signin.code'),
          })
            .type(InputType.Normal)
            .enterKeyType(EnterKeyType.Done)
            .width('100%')
            .constraintSize({ minHeight: DOOR_BUTTON_HIGH })
            .padding({
              start: LengthMetrics.vp(CHIP_PAD),
              end: LengthMetrics.vp(CHIP_PAD),
              top: LengthMetrics.vp(SIGNIN_FIELD_GAP),
              bottom: LengthMetrics.vp(SIGNIN_FIELD_GAP),
            })
            .backgroundColor(RAISED)
            .borderRadius(CORNER_FIELD)
            .border({ width: HAIRLINE, color: argb(INK, 0.28) })
            .fontSize(TITLE_SYNOPSIS_TYPE)
            .placeholderColor(MUTED)
            .fontColor(INK)
            .caretColor(INK)
            .onChange((value: string) => {
              this.code = value;
            })
            .onSubmit(() => this.submit())
            .accessibilityText(word(this.seen, 'signin.code'))
        } else {
          TextInput({
            text: this.password,
            placeholder: word(this.seen, 'signin.password'),
          })
            .type(InputType.Password)
            .enterKeyType(EnterKeyType.Done)
            .width('100%')
            .constraintSize({ minHeight: DOOR_BUTTON_HIGH })
            .padding({
              start: LengthMetrics.vp(CHIP_PAD),
              end: LengthMetrics.vp(CHIP_PAD),
              top: LengthMetrics.vp(SIGNIN_FIELD_GAP),
              bottom: LengthMetrics.vp(SIGNIN_FIELD_GAP),
            })
            .backgroundColor(RAISED)
            .borderRadius(CORNER_FIELD)
            .border({ width: HAIRLINE, color: argb(INK, 0.28) })
            .fontSize(TITLE_SYNOPSIS_TYPE)
            .placeholderColor(MUTED)
            .fontColor(INK)
            .caretColor(INK)
            .onChange((value: string) => {
              this.password = value;
            })
            .onSubmit(() => this.submit())
            .accessibilityText(word(this.seen, 'signin.password'))
        }

        Stack().height(SIGNIN_GAP)

        DoorButton({
          label: word(this.seen, 'door.sign_in'),
          primary: true,
          tap: () => this.submit(),
        })

        Stack().height(DOOR_BUTTON_GAP)

        DoorButton({
          label: word(this.seen, 'signin.code.send'),
          primary: false,
          tap: () => this.requestCode(),
        })

        if (this.codeMode) {
          Stack().height(DOOR_BUTTON_GAP)

          DoorButton({
            label: word(this.seen, 'signin.password'),
            primary: false,
            tap: () => {
              this.codeMode = false;
            },
          })
        }

        Stack().height(DOOR_BUTTON_GAP)

        DoorButton({
          label: word(this.seen, 'door.help'),
          primary: false,
          tap: () => this.shell.go(ADDRESS.HELP),
        })

        if (this.seen.notice !== null && this.seen.notice.length > 0) {
          Stack().height(SIGNIN_NOTICE_GAP)

          Text(this.seen.notice)
            .fontSize(TITLE_SYNOPSIS_TYPE)
            .fontColor(JOIN)
        }
      }
      .width('100%')
      .padding({
        start: LengthMetrics.vp(SIGNIN_PAD_SIDE),
        end: LengthMetrics.vp(SIGNIN_PAD_SIDE),
        top: LengthMetrics.vp(SIGNIN_PAD_HIGH),
        bottom: LengthMetrics.vp(SIGNIN_PAD_HIGH),
      })
      .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}
