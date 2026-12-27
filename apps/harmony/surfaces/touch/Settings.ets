// Account & Settings screen (`ADDRESS.SETTINGS`) for touch devices.
//
// A port of `apps/android/surfaces/phone/src/main/kotlin/streams/phone/settings/Settings.kt`
// (Account scope from `08-account-settings-hierarchy-android.md`): displays `/v1/account` email
// and name, Sign Out Everywhere (`ActionSignOut(everywhere: true)`), and permanent Account
// Deletion (`DELETE /v1/account`) gated to non-Kids signed-in accounts behind an explicit
// confirmation dialog, surfacing `settings.confirm_identity` on 403 step-up challenges.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { LengthMetrics } from '@kit.ArkUI';
import { Account } from '../../contract/contract';
import { signOutAction } from '../../contract/effects';
import { encodeConfirm, good, readAccount } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { ICON_BACK } from './Icons';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { word } from './Words';
import {
  ACCENT, BACK, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, INK, JOIN, MUTED, PLATE, RAISED, round,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CARD_PAD, NOTICE_BAR, NOTICE_BAR_EDGE, NOTICE_DATE_GAP, NOTICE_DATE_TYPE,
  NOTICE_LIST_PAD, NOTICE_NAME_TYPE, NOTICE_PAD_SIDE, NOTICE_TITLE_TYPE, ROW_GAP, WIDE_BUTTON_GAP,
  WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';

/** True when a signed-in non-Kids profile may perform account-level actions like deletion. */
export function canManageAccount(seen: Seen): boolean {
  if (seen.profiles.length === 0) {
    return false;
  }
  const active = seen.profiles.find((p) => p.id === seen.active);
  return active !== undefined && active.kids === false;
}

@ComponentV2
export struct SettingsScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local account: Account | null = null;
  @Local verifying: boolean = false;
  @Local password: string = '';
  @Local busy: boolean = false;
  @Local askDelete: boolean = false;
  @Local askSignOutAll: boolean = false;
  @Local statusMessage: string = '';

  aboutToAppear(): void {
    if (canManageAccount(this.seen)) {
      this.shell.ask('/v1/account', (status: number, body: ArrayBuffer): void => {
        if (good(status)) {
          this.account = readAccount(body);
        }
      });
    }
  }

  private fullName(): string {
    if (this.account === null) {
      return '';
    }
    const first = this.account.first_name ?? '';
    const last = this.account.last_name ?? '';
    if (first.length > 0 && last.length > 0) {
      return first + ' ' + last;
    }
    return first.length > 0 ? first : last;
  }

  private cancelDelete(): void {
    this.verifying = false;
    this.password = '';
    this.askDelete = false;
    this.statusMessage = '';
  }

  private verify(): void {
    if (this.busy || !this.verifying || !canManageAccount(this.seen) || this.password.length === 0) {
      return;
    }
    const body = encodeConfirm(this.password);
    this.password = '';
    this.busy = true;
    this.shell.send('POST', '/v1/auth/confirm', body, (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (!this.verifying) {
        return;
      }
      if (good(status)) {
        this.verifying = false;
        this.statusMessage = '';
        this.askDelete = true;
      } else {
        this.statusMessage = word(this.seen, status === 0 ? 'error.no_server' : 'error.sign_in');
      }
    });
  }

  private deleteAccount(): void {
    if (!this.askDelete || !canManageAccount(this.seen) || this.busy) {
      return;
    }
    this.busy = true;
    this.askDelete = false;
    this.shell.send('DELETE', '/v1/account', new ArrayBuffer(0), (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.shell.act(signOutAction(true));
      } else if (status === 403) {
        this.verifying = true;
        this.statusMessage = word(this.seen, 'settings.confirm_identity');
      } else {
        this.statusMessage = word(this.seen, 'error.no_server');
      }
    });
  }

  build() {
    Column() {
      this.bar()
      Scroll() {
        Column({ space: WIDE_BUTTON_GAP }) {
          if (canManageAccount(this.seen)) {
            Column({ space: NOTICE_DATE_GAP }) {
              Text(word(this.seen, 'settings.account'))
                .fontSize(NOTICE_NAME_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
              if (this.account !== null && this.account.email.length > 0) {
                Text(word(this.seen, 'settings.account_email') + ': ' + this.account.email)
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(MUTED)
              }
              if (this.fullName().length > 0) {
                Text(word(this.seen, 'settings.account_name') + ': ' + this.fullName())
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(MUTED)
              }
            }
            .width('100%')
            .padding({
              start: LengthMetrics.vp(CARD_PAD),
              end: LengthMetrics.vp(CARD_PAD),
              top: LengthMetrics.vp(CARD_PAD),
              bottom: LengthMetrics.vp(CARD_PAD),
            })
            .backgroundColor(PLATE)
            .borderRadius(round(CORNER_CARD, WIDE_BUTTON_HIGH))
            .alignItems(HorizontalAlign.Start)

            if (this.statusMessage.length > 0) {
              Text(this.statusMessage)
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(JOIN)
                .width('100%')
            }

            if (this.askSignOutAll) {
              Column({ space: NOTICE_DATE_GAP }) {
                Text(word(this.seen, 'settings.sign_out_everywhere.ask'))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontColor(INK)
                Row({ space: ROW_GAP }) {
                  Row() {
                    Text(word(this.seen, 'common.cancel'))
                      .fontSize(WIDE_BUTTON_TYPE)
                      .fontColor(INK)
                  }
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .justifyContent(FlexAlign.Center)
                  .alignItems(VerticalAlign.Center)
                  .backgroundColor(RAISED)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .onClick(() => {
                    this.askSignOutAll = false;
                  })

                  Row() {
                    Text(word(this.seen, 'menu.sign_out'))
                      .fontSize(WIDE_BUTTON_TYPE)
                      .fontWeight(FontWeight.Bold)
                      .fontColor(INK)
                  }
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .justifyContent(FlexAlign.Center)
                  .alignItems(VerticalAlign.Center)
                  .backgroundColor(JOIN)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .onClick(() => {
                    this.askSignOutAll = false;
                    this.shell.act(signOutAction(true));
                  })
                }
                .width('100%')
              }
              .width('100%')
              .padding({
                start: LengthMetrics.vp(CARD_PAD),
                end: LengthMetrics.vp(CARD_PAD),
                top: LengthMetrics.vp(CARD_PAD),
                bottom: LengthMetrics.vp(CARD_PAD),
              })
              .backgroundColor(PLATE)
              .borderRadius(round(CORNER_CARD, WIDE_BUTTON_HIGH))
            } else {
              Row() {
                Text(word(this.seen, 'settings.sign_out_everywhere'))
                  .fontSize(WIDE_BUTTON_TYPE)
                  .fontWeight(FontWeight.Bold)
                  .fontColor(INK)
              }
              .width('100%')
              .height(WIDE_BUTTON_HIGH)
              .justifyContent(FlexAlign.Center)
              .alignItems(VerticalAlign.Center)
              .backgroundColor(RAISED)
              .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
              .onClick(() => {
                this.cancelDelete();
                this.askSignOutAll = true;
              })
              .accessibilityGroup(true)
              .accessibilityLevel(READ_ANYWAY)
            }

            if (this.verifying) {
              TextInput({ text: this.password, placeholder: word(this.seen, 'signin.password') })
                .type(InputType.Password)
                .width('100%')
                .height(WIDE_BUTTON_HIGH)
                .backgroundColor(RAISED)
                .fontColor(INK)
                .borderRadius(CORNER_FIELD)
                .onChange((value: string) => { this.password = value; })
                .accessibilityText(word(this.seen, 'settings.confirm_identity'))
              Row({ space: ROW_GAP }) {
                Button(word(this.seen, 'common.cancel'))
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .backgroundColor(RAISED)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .onClick(() => this.cancelDelete())
                Button(word(this.seen, 'common.done'))
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .backgroundColor(ACCENT)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .enabled(!this.busy && this.password.length > 0)
                  .onClick(() => this.verify())
              }
              .width('100%')
            } else if (this.askDelete) {
              Column({ space: NOTICE_DATE_GAP }) {
                Text(word(this.seen, 'settings.delete_account.ask'))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontColor(INK)
                Row({ space: ROW_GAP }) {
                  Row() {
                    Text(word(this.seen, 'common.cancel'))
                      .fontSize(WIDE_BUTTON_TYPE)
                      .fontColor(INK)
                  }
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .justifyContent(FlexAlign.Center)
                  .alignItems(VerticalAlign.Center)
                  .backgroundColor(RAISED)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .onClick(() => {
                    this.askDelete = false;
                  })

                  Row() {
                    Text(word(this.seen, 'say.delete'))
                      .fontSize(WIDE_BUTTON_TYPE)
                      .fontWeight(FontWeight.Bold)
                      .fontColor(INK)
                  }
                  .layoutWeight(1)
                  .height(WIDE_BUTTON_HIGH)
                  .justifyContent(FlexAlign.Center)
                  .alignItems(VerticalAlign.Center)
                  .backgroundColor(JOIN)
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .onClick(() => this.deleteAccount())
                }
                .width('100%')
              }
              .width('100%')
              .padding({
                start: LengthMetrics.vp(CARD_PAD),
                end: LengthMetrics.vp(CARD_PAD),
                top: LengthMetrics.vp(CARD_PAD),
                bottom: LengthMetrics.vp(CARD_PAD),
              })
              .backgroundColor(PLATE)
              .borderRadius(round(CORNER_CARD, WIDE_BUTTON_HIGH))
            } else {
              Row() {
                Text(word(this.seen, 'settings.delete_account'))
                  .fontSize(WIDE_BUTTON_TYPE)
                  .fontWeight(FontWeight.Bold)
                  .fontColor(JOIN)
              }
              .width('100%')
              .height(WIDE_BUTTON_HIGH)
              .justifyContent(FlexAlign.Center)
              .alignItems(VerticalAlign.Center)
              .backgroundColor(PLATE)
              .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
              .onClick(() => {
                this.askSignOutAll = false;
                this.askDelete = true;
              })
              .accessibilityGroup(true)
              .accessibilityLevel(READ_ANYWAY)
            }
          }
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(NOTICE_PAD_SIDE),
          end: LengthMetrics.vp(NOTICE_PAD_SIDE),
          top: LengthMetrics.vp(NOTICE_LIST_PAD),
          bottom: LengthMetrics.vp(NOTICE_LIST_PAD),
        })
      }
      .layoutWeight(1)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  bar() {
    Row({ space: NOTICE_BAR_EDGE }) {
      Stack() {
        Image(ICON_BACK)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .onClick(() => this.shell.back())
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'help.back'))

      Text(word(this.seen, 'help.settings'))
        .fontSize(NOTICE_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .layoutWeight(1)
    }
    .width('100%')
    .height(NOTICE_BAR)
    .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
    .alignItems(VerticalAlign.Center)
  }
}
