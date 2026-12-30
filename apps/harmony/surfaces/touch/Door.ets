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
import {
  encodeDeviceDecision, encodeRecoveryFinish, encodeRecoveryStart, encodeSignUp, good,
  readErrorBody,
} from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_BACK } from './Icons';
import { word } from './Words';
import {
  brandFont, ACCENT, argb, BACK, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, INK, JOIN, MUTED, PLATE, RAISED,
  round,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CARD_PAD, CATEGORY_PAD_SIDE, CHIP_PAD, DOOR_BRAND_GAP, DOOR_BRAND_TYPE,
  DOOR_BUTTON_GAP, DOOR_BUTTON_HIGH, DOOR_PAD, HAIRLINE, NOTICE_BAR, NOTICE_BAR_EDGE,
  SIGNIN_FIELD_GAP, SIGNIN_GAP, SIGNIN_NOTICE_GAP, SIGNIN_PAD_HIGH, SIGNIN_PAD_SIDE,
  SIGNIN_TITLE_TYPE, TITLE_SYNOPSIS_TYPE, WIDE_BUTTON_TYPE,
} from './Sizes';

@ComponentV2
struct DoorButton {
  @Require @Param seen: Seen;
  @Require @Param label: string;
  @Param primary: boolean = true;
  @Event tap: () => void = () => {};

  build() {
    Row() {
      Text(this.label)
        .fontFamily(brandFont(this.seen, this.primary ? 700 : 500))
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
        .fontFamily(brandFont(this.seen, 800))
        .fontSize(DOOR_BRAND_TYPE)
        .fontWeight(FontWeight.Bolder)
        .fontColor(INK)
        .textAlign(TextAlign.Center)

      Stack().height(DOOR_BRAND_GAP)

      DoorButton({
        seen: this.seen,
        label: word(this.seen, 'door.sign_in'),
        primary: true,
        tap: () => this.shell.go(ADDRESS.SIGN_IN),
      })

      Stack().height(DOOR_BUTTON_GAP)

      DoorButton({
        seen: this.seen,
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

const MODE_PASSWORD: number = 0;
const MODE_CODE: number = 1;
const MODE_SIGN_UP: number = 2;
const MODE_RECOVER: number = 3;

/** Email + password, verification-code, sign-up, and password-recovery screen (`target === 'sign_in'`). `door/Doors.kt:162-490`. */
@ComponentV2
export struct SignInScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local mode: number = MODE_PASSWORD;
  @Local email: string = '';
  @Local password: string = '';
  @Local firstName: string = '';
  @Local code: string = '';
  @Local newPassword: string = '';
  @Local recoverySent: boolean = false;
  @Local busy: boolean = false;
  @Local statusMessage: string = '';
  @Local errorMessage: string = '';

  private switchMode(next: number): void {
    this.mode = next;
    this.code = '';
    this.newPassword = '';
    this.recoverySent = false;
    this.busy = false;
    this.statusMessage = '';
    this.errorMessage = '';
  }

  private errorFromReply(reply: ArrayBuffer, fallbackKey: string): string {
    const parsed = readErrorBody(reply);
    if (parsed !== null && parsed.label.length > 0) {
      const translated = this.seen.words[parsed.label];
      if (translated !== undefined && translated.length > 0) {
        return translated;
      }
      return parsed.label;
    }
    return this.seen.words[fallbackKey] ?? '';
  }

  private submit(): void {
    if (this.mode === MODE_CODE) {
      this.shell.act(signInCodeAction(this.email.trim(), this.code.trim()));
      return;
    }
    if (this.mode === MODE_SIGN_UP) {
      this.submitSignUp();
      return;
    }
    if (this.mode === MODE_RECOVER) {
      if (this.recoverySent) {
        this.submitRecoveryFinish();
      } else {
        this.submitRecoveryStart();
      }
      return;
    }
    this.shell.act(signInAction(this.email, this.password));
  }

  private requestCode(): void {
    this.switchMode(MODE_CODE);
    const trimmed = this.email.trim();
    if (trimmed.length > 0) {
      this.shell.act(sendCodeAction(trimmed));
    }
  }

  private submitSignUp(): void {
    const trimmedEmail = this.email.trim();
    const trimmedName = this.firstName.trim();
    if (this.busy || trimmedEmail.length === 0 || trimmedName.length === 0 || this.password.length === 0) {
      return;
    }
    this.busy = true;
    this.errorMessage = '';
    this.statusMessage = '';
    const body = encodeSignUp(trimmedEmail, this.password, trimmedName, '');
    this.shell.send('POST', '/v1/auth/signup', body, (status: number, reply: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.mode = MODE_PASSWORD;
        this.statusMessage = word(this.seen, 'signin.join_done');
      } else {
        this.errorMessage = this.errorFromReply(reply, 'error.sign_up');
      }
    });
  }

  private submitRecoveryStart(): void {
    const trimmedEmail = this.email.trim();
    if (this.busy || trimmedEmail.length === 0) {
      return;
    }
    this.busy = true;
    this.errorMessage = '';
    this.statusMessage = '';
    this.shell.send('POST', '/v1/auth/recovery/start', encodeRecoveryStart(trimmedEmail), (status: number, reply: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.recoverySent = true;
      } else {
        this.errorMessage = this.errorFromReply(reply, 'error.email');
      }
    });
  }

  private submitRecoveryFinish(): void {
    const trimmedEmail = this.email.trim();
    const trimmedCode = this.code.trim();
    if (this.busy || trimmedEmail.length === 0 || trimmedCode.length === 0 || this.newPassword.length === 0) {
      return;
    }
    this.busy = true;
    this.errorMessage = '';
    this.statusMessage = '';
    const body = encodeRecoveryFinish(trimmedEmail, trimmedCode, this.newPassword);
    this.shell.send('POST', '/v1/auth/recovery/finish', body, (status: number, reply: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.password = this.newPassword;
        this.newPassword = '';
        this.code = '';
        this.recoverySent = false;
        this.mode = MODE_PASSWORD;
        this.statusMessage = word(this.seen, 'common.done');
      } else {
        this.errorMessage = this.errorFromReply(reply, 'error.code');
      }
    });
  }

  private heading(): string {
    if (this.mode === MODE_SIGN_UP) {
      return word(this.seen, 'door.join');
    }
    if (this.mode === MODE_RECOVER) {
      return word(this.seen, 'signin.reset_password');
    }
    return word(this.seen, 'door.sign_in');
  }

  private primaryLabel(): string {
    if (this.mode === MODE_SIGN_UP) {
      return word(this.seen, 'door.join');
    }
    if (this.mode === MODE_RECOVER) {
      return this.recoverySent ? word(this.seen, 'signin.reset_password') : word(this.seen, 'common.next');
    }
    return word(this.seen, 'door.sign_in');
  }

  private handleBack(): void {
    if (this.mode === MODE_PASSWORD) {
      this.shell.back();
    } else {
      this.switchMode(MODE_PASSWORD);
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
        .onClick(() => this.handleBack())
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.back'))
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      Scroll() {
        Column() {
          Text(this.heading())
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(SIGNIN_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)

          Stack().height(SIGNIN_GAP)

          TextInput({
            text: this.email,
            placeholder: word(this.seen, 'signin.email'),
          })
            .fontFamily(brandFont(this.seen))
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
            .enabled(!this.busy)
            .onChange((value: string) => {
              this.email = value;
              this.errorMessage = '';
            })
            .accessibilityText(word(this.seen, 'signin.email'))

          Stack().height(SIGNIN_FIELD_GAP)

          if (this.mode === MODE_CODE) {
            TextInput({
              text: this.code,
              placeholder: word(this.seen, 'signin.code'),
            })
              .fontFamily(brandFont(this.seen))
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
                this.errorMessage = '';
              })
              .onSubmit(() => this.submit())
              .accessibilityText(word(this.seen, 'signin.code'))
          } else if (this.mode === MODE_SIGN_UP) {
            TextInput({
              text: this.firstName,
              placeholder: word(this.seen, 'profile.name'),
            })
              .fontFamily(brandFont(this.seen))
              .type(InputType.Normal)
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
              .enabled(!this.busy)
              .onChange((value: string) => {
                this.firstName = value;
                this.errorMessage = '';
              })
              .accessibilityText(word(this.seen, 'profile.name'))

            Stack().height(SIGNIN_FIELD_GAP)

            TextInput({
              text: this.password,
              placeholder: word(this.seen, 'signin.password'),
            })
              .fontFamily(brandFont(this.seen))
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
              .enabled(!this.busy)
              .onChange((value: string) => {
                this.password = value;
                this.errorMessage = '';
              })
              .onSubmit(() => this.submit())
              .accessibilityText(word(this.seen, 'signin.password'))
          } else if (this.mode === MODE_RECOVER) {
            if (this.recoverySent) {
              TextInput({
                text: this.code,
                placeholder: word(this.seen, 'signin.code'),
              })
                .fontFamily(brandFont(this.seen))
                .type(InputType.Normal)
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
                .enabled(!this.busy)
                .onChange((value: string) => {
                  this.code = value;
                  this.errorMessage = '';
                })
                .accessibilityText(word(this.seen, 'signin.code'))

              Stack().height(SIGNIN_FIELD_GAP)

              TextInput({
                text: this.newPassword,
                placeholder: word(this.seen, 'signin.new_password'),
              })
                .fontFamily(brandFont(this.seen))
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
                .enabled(!this.busy)
                .onChange((value: string) => {
                  this.newPassword = value;
                  this.errorMessage = '';
                })
                .onSubmit(() => this.submit())
                .accessibilityText(word(this.seen, 'signin.new_password'))
            }
          } else {
            TextInput({
              text: this.password,
              placeholder: word(this.seen, 'signin.password'),
            })
              .fontFamily(brandFont(this.seen))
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
                this.errorMessage = '';
              })
              .onSubmit(() => this.submit())
              .accessibilityText(word(this.seen, 'signin.password'))
          }

          Stack().height(SIGNIN_GAP)

          DoorButton({
            seen: this.seen,
            label: this.primaryLabel(),
            primary: true,
            tap: () => this.submit(),
          })

          if (this.statusMessage.length > 0) {
            Stack().height(SIGNIN_NOTICE_GAP)

            Text(this.statusMessage)
              .fontFamily(brandFont(this.seen))
              .fontSize(TITLE_SYNOPSIS_TYPE)
              .fontColor(INK)
          }

          if (this.errorMessage.length > 0) {
            Stack().height(SIGNIN_NOTICE_GAP)

            Text(this.errorMessage)
              .fontFamily(brandFont(this.seen))
              .fontSize(TITLE_SYNOPSIS_TYPE)
              .fontColor(JOIN)
          } else if (this.seen.notice !== null && this.seen.notice.length > 0) {
            Stack().height(SIGNIN_NOTICE_GAP)

            Text(this.seen.notice)
              .fontFamily(brandFont(this.seen))
              .fontSize(TITLE_SYNOPSIS_TYPE)
              .fontColor(JOIN)
          }

          Stack().height(SIGNIN_GAP)

          if (this.mode !== MODE_CODE) {
            DoorButton({
              seen: this.seen,
              label: word(this.seen, 'signin.code.send'),
              primary: false,
              tap: () => this.requestCode(),
            })

            Stack().height(DOOR_BUTTON_GAP)
          } else {
            DoorButton({
              seen: this.seen,
              label: word(this.seen, 'signin.password'),
              primary: false,
              tap: () => this.switchMode(MODE_PASSWORD),
            })

            Stack().height(DOOR_BUTTON_GAP)
          }

          if (this.mode !== MODE_RECOVER) {
            DoorButton({
              seen: this.seen,
              label: word(this.seen, 'signin.forgot'),
              primary: false,
              tap: () => this.switchMode(MODE_RECOVER),
            })

            Stack().height(DOOR_BUTTON_GAP)
          }

          if (this.mode !== MODE_SIGN_UP) {
            DoorButton({
              seen: this.seen,
              label: word(this.seen, 'door.join'),
              primary: false,
              tap: () => this.switchMode(MODE_SIGN_UP),
            })

            Stack().height(DOOR_BUTTON_GAP)
          }

          DoorButton({
            seen: this.seen,
            label: word(this.seen, 'door.help'),
            primary: false,
            tap: () => this.shell.go(ADDRESS.HELP),
          })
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

/** Approve or deny a television's device sign-in code (`target === 'activate'`). `door/Doors.kt:507`. */
@ComponentV2
export struct ActivateScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local code: string = '';
  @Local busy: boolean = false;
  @Local done: boolean = false;
  @Local errorMessage: string = '';

  aboutToAppear(): void {
    const initial = this.seen.route?.code ?? '';
    if (initial.length > 0) {
      this.code = initial.toUpperCase();
    }
  }

  private decide(path: string): void {
    const trimmed = this.code.trim().toUpperCase();
    if (this.busy || trimmed.length === 0) {
      return;
    }
    this.busy = true;
    this.errorMessage = '';
    this.shell.send('POST', path, encodeDeviceDecision(trimmed), (status: number, reply: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.done = true;
      } else {
        const parsed = readErrorBody(reply);
        if (parsed !== null && parsed.label.length > 0) {
          this.errorMessage = this.seen.words[parsed.label] ?? parsed.label;
        } else {
          this.errorMessage = word(this.seen, 'error.code');
        }
      }
    });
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
        Column({ space: SIGNIN_GAP }) {
          Text(word(this.seen, 'settings.pair_tv'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(SIGNIN_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .width('100%')

          Column({ space: SIGNIN_FIELD_GAP }) {
            if (this.done) {
              Text(word(this.seen, 'common.done'))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(TITLE_SYNOPSIS_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .width('100%')
              DoorButton({
                seen: this.seen,
                label: word(this.seen, 'common.back'),
                primary: true,
                tap: () => this.shell.back(),
              })
            } else {
              Text(word(this.seen, 'signin.step2'))
                .fontFamily(brandFont(this.seen))
                .fontSize(TITLE_SYNOPSIS_TYPE)
                .fontColor(MUTED)
                .width('100%')

              TextInput({
                text: this.code,
                placeholder: word(this.seen, 'signin.code'),
              })
                .fontFamily(brandFont(this.seen))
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
                .enabled(!this.busy)
                .onChange((value: string) => {
                  this.code = value.toUpperCase();
                  this.errorMessage = '';
                })
                .onSubmit(() => this.decide('/v1/auth/device/approve'))
                .accessibilityText(word(this.seen, 'signin.code'))

              if (this.errorMessage.length > 0) {
                Text(this.errorMessage)
                  .fontFamily(brandFont(this.seen))
                  .fontSize(TITLE_SYNOPSIS_TYPE)
                  .fontColor(JOIN)
                  .width('100%')
              }

              DoorButton({
                seen: this.seen,
                label: word(this.seen, 'common.done'),
                primary: true,
                tap: () => this.decide('/v1/auth/device/approve'),
              })

              DoorButton({
                seen: this.seen,
                label: word(this.seen, 'common.cancel'),
                primary: false,
                tap: () => this.decide('/v1/auth/device/deny'),
              })
            }
          }
          .width('100%')
          .padding(CARD_PAD)
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)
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
