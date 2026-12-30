// Account & Settings screen (`ADDRESS.SETTINGS`) for touch devices.
//
// A port of `apps/android/surfaces/phone/src/main/kotlin/streams/phone/settings/Settings.kt`
// (App Settings + Account scopes from `08-account-settings-hierarchy-android.md`): active profile
// edit shortcut, playback autoplay toggles, audio/subtitle languages, subtitle appearance with
// live preview, viewing history clear, signed-in devices with step-up confirmation, account
// summary, Sign Out, Sign Out Everywhere, and permanent Account Deletion gated to non-Kids
// signed-in accounts behind explicit confirmation and password verification.
import { LengthMetrics } from '@kit.ArkUI';
import {
  ADDRESS, Account, DeviceSession, Language, Profile, ProfileSettings, SettingKey,
} from '../../contract/contract';
import {
  clearHistoryCommand, commandAction, settingCommand, signOutAction,
} from '../../contract/effects';
import {
  encodeConfirm, good, readAccount, readDeviceList, readLanguageList, readProfileSettings,
} from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { ICON_BACK, ICON_CHECK, ICON_ONWARD, ICON_PENCIL } from './Icons';
import { EditProfileScreen } from './ProfileEdit';
import { fill, word } from './Words';
import {
  ACCENT, argb, BACK, BLACK, CORNER_BUTTON, CORNER_CARD, CORNER_CHIP, CORNER_FIELD, CORNER_PANEL,
  INK, JOIN, MUTED, PLATE, RAISED, round, SUBTITLE_YELLOW,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CARD_PAD, CHIP_CARET, FACE_BOX, HAIRLINE, NOTICE_BAR,
  NOTICE_BAR_EDGE, NOTICE_DATE_GAP, NOTICE_DATE_TYPE, NOTICE_LIST_PAD, NOTICE_NAME_TYPE,
  NOTICE_PAD_HIGH, NOTICE_PAD_SIDE, NOTICE_TITLE_TYPE, ROW_GAP, ROW_NAME_TYPE, TILE_GAP,
  TITLE_AGE_PAD_SIDE, TITLE_AGE_PAD_TOP, TITLE_FACTS_TYPE, TITLE_NAME_TYPE, TITLE_SYNOPSIS_TYPE,
  WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';

/** True when a signed-in non-Kids profile may perform account-level actions like deletion. */
export function canManageAccount(seen: Seen): boolean {
  if (seen.profiles.length === 0) {
    return false;
  }
  const active = seen.profiles.find((p) => p.id === seen.active);
  return active !== undefined && active.kids === false;
}

const CONFIRM_NONE: number = 0;
const CONFIRM_CLEAR_HISTORY: number = 1;
const CONFIRM_SIGN_OUT: number = 2;
const CONFIRM_SIGN_OUT_ALL: number = 3;
const CONFIRM_SIGN_OUT_OTHERS: number = 4;
const CONFIRM_REMOVE_DEVICE: number = 5;
const CONFIRM_DELETE_ACCOUNT: number = 6;

const STEP_NONE: number = 0;
const STEP_LOAD_DEVICES: number = 1;
const STEP_REMOVE_OTHERS: number = 2;
const STEP_REMOVE_DEVICE: number = 3;
const STEP_DELETE_ACCOUNT: number = 4;

const LANG_NONE: number = 0;
const LANG_AUDIO: number = 1;
const LANG_SUBTITLE: number = 2;

@ComponentV2
export struct SettingsScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;

  @Local account: Account | null = null;
  @Local autoplayNext: boolean = true;
  @Local autoplayPreviews: boolean = true;
  @Local audioLang: string = '';
  @Local subLang: string = '';
  @Local subSize: string = '1';
  @Local subColor: string = '';
  @Local subBg: string = 'none';
  @Local historyCleared: boolean = false;
  @Local languages: Language[] = [];
  @Local devices: DeviceSession[] = [];
  @Local confirm: number = CONFIRM_NONE;
  @Local pendingDevice: DeviceSession | null = null;
  @Local langPicker: number = LANG_NONE;
  @Local stepUp: number = STEP_NONE;
  @Local stepUpDeviceId: string = '';
  @Local password: string = '';
  @Local busy: boolean = false;
  @Local statusMessage: string = '';
  @Local editingProfile: Profile | null = null;

  aboutToAppear(): void {
    this.loadInitial();
  }

  private signedIn(): boolean {
    return this.seen.profiles.length > 0;
  }

  private activeProfile(): Profile | null {
    for (const person of this.seen.profiles) {
      if (person.id === this.seen.active) {
        return person;
      }
    }
    return this.seen.profiles.length > 0 ? this.seen.profiles[0] : null;
  }

  private loadInitial(): void {
    this.shell.ask('/v1/languages', (status: number, body: ArrayBuffer): void => {
      if (good(status)) {
        const list = readLanguageList(body);
        if (list !== null) {
          this.languages = list.languages;
        }
      }
    });
    if (!this.signedIn()) {
      return;
    }
    this.shell.ask('/v1/profiles/me/settings', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const loaded: ProfileSettings | null = readProfileSettings(body);
      if (loaded === null) {
        return;
      }
      this.autoplayNext = loaded.autoplay_next;
      this.autoplayPreviews = loaded.autoplay_previews;
      this.audioLang = loaded.audio_language ?? '';
      this.subLang = loaded.subtitle_language ?? '';
      const style = loaded.subtitle_style;
      if (style !== undefined) {
        this.subSize = style['size'] ?? '1';
        this.subColor = style['color'] ?? '';
        this.subBg = style['background'] ?? 'none';
      }
    });
    if (canManageAccount(this.seen)) {
      this.shell.ask('/v1/account', (status: number, body: ArrayBuffer): void => {
        if (good(status)) {
          this.account = readAccount(body);
        }
      });
      this.loadDevices();
    }
  }

  private loadDevices(): void {
    this.shell.ask('/v1/devices', (status: number, body: ArrayBuffer): void => {
      if (good(status)) {
        const list = readDeviceList(body);
        if (list !== null) {
          this.devices = list.devices;
        }
      } else if (status === 403) {
        this.requestStepUp(STEP_LOAD_DEVICES, '');
      }
    });
  }

  private removeDevice(id: string): void {
    this.busy = true;
    this.shell.send('DELETE', '/v1/devices?id=' + encodeURIComponent(id), new ArrayBuffer(0), (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.loadDevices();
      } else if (status === 403) {
        this.requestStepUp(STEP_REMOVE_DEVICE, id);
      } else {
        this.statusMessage = word(this.seen, 'error.no_server');
      }
    });
  }

  private removeOtherDevices(): void {
    this.busy = true;
    this.shell.send('DELETE', '/v1/devices', new ArrayBuffer(0), (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.loadDevices();
      } else if (status === 403) {
        this.requestStepUp(STEP_REMOVE_OTHERS, '');
      } else {
        this.statusMessage = word(this.seen, 'error.no_server');
      }
    });
  }

  private deleteAccount(): void {
    if (!canManageAccount(this.seen) || this.busy) {
      return;
    }
    this.busy = true;
    this.confirm = CONFIRM_NONE;
    this.shell.send('DELETE', '/v1/account', new ArrayBuffer(0), (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (good(status)) {
        this.shell.act(signOutAction(true));
      } else if (status === 403) {
        this.requestStepUp(STEP_DELETE_ACCOUNT, '');
      } else {
        this.statusMessage = word(this.seen, 'error.no_server');
      }
    });
  }

  private requestStepUp(kind: number, deviceId: string): void {
    this.stepUp = kind;
    this.stepUpDeviceId = deviceId;
    this.password = '';
    this.statusMessage = '';
  }

  private cancelStepUp(): void {
    this.stepUp = STEP_NONE;
    this.stepUpDeviceId = '';
    this.password = '';
    this.statusMessage = '';
  }

  private verify(): void {
    if (this.busy || this.stepUp === STEP_NONE || !canManageAccount(this.seen) || this.password.length === 0) {
      return;
    }
    const kind = this.stepUp;
    const deviceId = this.stepUpDeviceId;
    const body = encodeConfirm(this.password);
    this.password = '';
    this.busy = true;
    this.shell.send('POST', '/v1/auth/confirm', body, (status: number, _body: ArrayBuffer): void => {
      this.busy = false;
      if (this.stepUp === STEP_NONE) {
        return;
      }
      if (good(status)) {
        this.stepUp = STEP_NONE;
        this.stepUpDeviceId = '';
        this.statusMessage = '';
        if (kind === STEP_LOAD_DEVICES) {
          this.loadDevices();
        } else if (kind === STEP_REMOVE_OTHERS) {
          this.removeOtherDevices();
        } else if (kind === STEP_REMOVE_DEVICE) {
          this.removeDevice(deviceId);
        } else if (kind === STEP_DELETE_ACCOUNT) {
          this.confirm = CONFIRM_DELETE_ACCOUNT;
        }
      } else {
        this.statusMessage = word(this.seen, status === 0 ? 'error.no_server' : 'error.sign_in');
      }
    });
  }

  private sendSetting(key: SettingKey, value: string): void {
    this.shell.act(commandAction(settingCommand(key, value)));
  }

  private sendSubtitleStyle(): void {
    const color = this.isYellow() ? SUBTITLE_YELLOW : INK;
    const bg = this.hasBlackBg() ? 'black' : 'none';
    const json = '{"size":"' + this.subSize + '","color":"' + color + '","background":"' + bg + '"}';
    this.sendSetting('subtitle_style', json);
  }

  private isYellow(): boolean {
    return this.subColor.toLowerCase() === SUBTITLE_YELLOW;
  }

  private hasBlackBg(): boolean {
    return this.subBg === 'black' || this.subBg === BLACK;
  }

  private previewFontSize(): number {
    if (this.subSize === '0') {
      return TITLE_FACTS_TYPE;
    }
    if (this.subSize === '2') {
      return TITLE_NAME_TYPE;
    }
    return TITLE_SYNOPSIS_TYPE;
  }

  private languageLabel(code: string, isSubtitle: boolean): string {
    if (code.length === 0) {
      return isSubtitle ? word(this.seen, 'player.subtitles_off') : word(this.seen, 'language.name');
    }
    for (const item of this.languages) {
      if (item.code === code) {
        return item.name;
      }
    }
    return code;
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

  private hasOtherDevices(): boolean {
    for (const dev of this.devices) {
      if (!dev.current) {
        return true;
      }
    }
    return false;
  }

  build() {
    if (this.editingProfile !== null) {
      EditProfileScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        start: this.editingProfile,
        leave: () => { this.editingProfile = null; },
      })
    } else {
      Stack({ alignContent: Alignment.TopStart }) {
        Column() {
          this.bar()
          Scroll() {
            Column({ space: WIDE_BUTTON_GAP }) {
              if (this.statusMessage.length > 0) {
                Text(this.statusMessage)
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(JOIN)
                  .width('100%')
              }

              if (this.stepUp !== STEP_NONE) {
                this.stepUpCard()
              }

              if (canManageAccount(this.seen)) {
                if (this.activeProfile() !== null) {
                  this.profileCard(this.activeProfile()!)
                }
                this.playbackCard()
                if (this.languages.length > 0) {
                  this.languagesCard()
                }
                this.subtitlesCard()
                this.historyCard()
                if (this.devices.length > 0) {
                  this.devicesCard()
                }
              }

              this.accountCard()
            }
            .width('100%')
            .padding({
              start: LengthMetrics.vp(NOTICE_PAD_SIDE),
              end: LengthMetrics.vp(NOTICE_PAD_SIDE),
              top: LengthMetrics.vp(NOTICE_LIST_PAD),
              bottom: LengthMetrics.vp(CARD_PAD),
            })
            .alignItems(HorizontalAlign.Start)
          }
          .layoutWeight(1)
          .width('100%')
          .scrollBar(BarState.Off)
          .align(Alignment.TopStart)
        }
        .width('100%')
        .height('100%')

        if (this.langPicker !== LANG_NONE) {
          this.languagePickerOverlay()
        }

        if (this.confirm !== CONFIRM_NONE) {
          this.confirmOverlay()
        }
      }
      .width('100%')
      .height('100%')
      .backgroundColor(BACK)
    }
  }

  @Builder
  bar() {
    Row({ space: NOTICE_BAR_EDGE }) {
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
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'common.back'))

      Text(word(this.seen, 'settings.title'))
        .fontSize(NOTICE_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .layoutWeight(1)
    }
    .width('100%')
    .height(NOTICE_BAR)
    .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  stepUpCard() {
    Column({ space: ROW_GAP }) {
      Text(word(this.seen, 'settings.confirm_identity'))
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      TextInput({ text: this.password, placeholder: word(this.seen, 'signin.password') })
        .type(InputType.Password)
        .width('100%')
        .height(WIDE_BUTTON_HIGH)
        .backgroundColor(RAISED)
        .fontColor(INK)
        .borderRadius(CORNER_FIELD)
        .enabled(!this.busy)
        .onChange((value: string) => { this.password = value; })
        .onSubmit(() => this.verify())
        .accessibilityText(word(this.seen, 'settings.confirm_identity'))
      Row({ space: ROW_GAP }) {
        Button(word(this.seen, 'common.cancel'))
          .layoutWeight(1)
          .height(WIDE_BUTTON_HIGH)
          .backgroundColor(RAISED)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .fontColor(INK)
          .onClick(() => this.cancelStepUp())
        Button(word(this.seen, 'common.done'))
          .layoutWeight(1)
          .height(WIDE_BUTTON_HIGH)
          .backgroundColor(ACCENT)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .fontColor(INK)
          .enabled(!this.busy && this.password.length > 0)
          .onClick(() => this.verify())
      }
      .width('100%')
    }
    .width('100%')
    .padding(CARD_PAD)
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(ACCENT, 0.6) })
    .borderRadius(CORNER_CARD)
  }

  @Builder
  profileCard(person: Profile) {
    Row({ space: ROW_GAP }) {
      Face({
        person: person,
        server: this.seen.server,
        pictures: this.pictures,
        box: BAR_BOX,
        letterType: ROW_NAME_TYPE,
      })
      Column({ space: NOTICE_DATE_GAP }) {
        Text(person.name)
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
        Text(word(this.seen, 'profile.edit'))
          .fontSize(NOTICE_DATE_TYPE)
          .fontColor(MUTED)
          .maxLines(1)
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)

      Stack() {
        Image(ICON_PENCIL)
          .width(CHIP_CARET)
          .height(CHIP_CARET)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .backgroundColor(RAISED)
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .onClick(() => { this.editingProfile = person; })
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityText(word(this.seen, 'profile.edit'))
    }
    .width('100%')
    .padding(CARD_PAD)
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  playbackCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.playback'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        this.toggleRow(word(this.seen, 'settings.autoplay_next'), this.autoplayNext, (on: boolean) => {
          this.autoplayNext = on;
          this.sendSetting('autoplay_next', on ? 'true' : 'false');
        })
        Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        this.toggleRow(word(this.seen, 'settings.autoplay_previews'), this.autoplayPreviews, (on: boolean) => {
          this.autoplayPreviews = on;
          this.sendSetting('autoplay_previews', on ? 'true' : 'false');
        })
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  languagesCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.languages'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        this.actionRow(
          word(this.seen, 'settings.audio_language'),
          this.languageLabel(this.audioLang, false),
          false,
          true,
          () => { this.langPicker = LANG_AUDIO; },
        )
        Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        this.actionRow(
          word(this.seen, 'settings.subtitle_language'),
          this.languageLabel(this.subLang, true),
          false,
          true,
          () => { this.langPicker = LANG_SUBTITLE; },
        )
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  subtitlesCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.subtitles'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        Stack() {
          Text(word(this.seen, 'settings.subtitle_preview'))
            .fontSize(this.previewFontSize())
            .fontWeight(FontWeight.Medium)
            .fontColor(this.isYellow() ? SUBTITLE_YELLOW : INK)
            .backgroundColor(this.hasBlackBg() ? BLACK : argb(BLACK, 0))
            .borderRadius(CORNER_CHIP)
            .padding({
              start: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
              end: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
              top: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
              bottom: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
            })
        }
        .width('100%')
        .constraintSize({ minHeight: FACE_BOX })
        .backgroundColor(BLACK)

        Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))

        this.actionRow(
          word(this.seen, 'settings.subtitle_size'),
          this.subSize === '0'
            ? word(this.seen, 'settings.size_small')
            : (this.subSize === '2' ? word(this.seen, 'settings.size_large') : word(this.seen, 'settings.size_medium')),
          false,
          true,
          () => {
            this.subSize = this.subSize === '0' ? '1' : (this.subSize === '1' ? '2' : '0');
            this.sendSubtitleStyle();
          },
        )
        Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        this.actionRow(
          word(this.seen, 'settings.subtitle_color'),
          this.isYellow() ? word(this.seen, 'settings.color_yellow') : word(this.seen, 'settings.color_white'),
          false,
          true,
          () => {
            this.subColor = this.isYellow() ? INK : SUBTITLE_YELLOW;
            this.sendSubtitleStyle();
          },
        )
        Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        this.actionRow(
          word(this.seen, 'settings.subtitle_background'),
          this.hasBlackBg() ? word(this.seen, 'settings.bg_black') : word(this.seen, 'settings.bg_none'),
          false,
          true,
          () => {
            this.subBg = this.hasBlackBg() ? 'none' : 'black';
            this.sendSubtitleStyle();
          },
        )
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  historyCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.history'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        this.actionRow(
          word(this.seen, 'settings.clear_history'),
          this.historyCleared ? word(this.seen, 'settings.cleared') : '',
          false,
          true,
          () => { this.confirm = CONFIRM_CLEAR_HISTORY; },
        )
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  devicesCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.devices'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        ForEach(this.devices, (dev: DeviceSession, idx: number) => {
          Column() {
            if (idx > 0) {
              Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
            }
            this.actionRow(
              dev.name.length > 0 ? dev.name : dev.id,
              dev.current ? word(this.seen, 'settings.device_this') : word(this.seen, 'settings.device_remove'),
              !dev.current,
              !dev.current,
              () => {
                if (!dev.current) {
                  this.pendingDevice = dev;
                  this.confirm = CONFIRM_REMOVE_DEVICE;
                }
              },
            )
          }
          .width('100%')
        }, (dev: DeviceSession) => dev.id)
        if (this.hasOtherDevices()) {
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
          this.actionRow(
            word(this.seen, 'settings.devices_sign_out_others'),
            '',
            true,
            false,
            () => { this.confirm = CONFIRM_SIGN_OUT_OTHERS; },
          )
        }
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  accountCard() {
    Column({ space: NOTICE_DATE_GAP }) {
      Text(word(this.seen, 'settings.account'))
        .fontSize(ROW_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Column() {
        if (canManageAccount(this.seen) && this.account !== null && this.account.email.length > 0) {
          this.infoLine(word(this.seen, 'settings.account_email'), this.account.email)
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        }
        if (canManageAccount(this.seen) && this.fullName().length > 0) {
          this.infoLine(word(this.seen, 'settings.account_name'), this.fullName())
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        }
        if (this.seen.server.length > 0) {
          this.infoLine(word(this.seen, 'help.server'), this.seen.server)
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        }
        if (canManageAccount(this.seen)) {
          this.actionRow(word(this.seen, 'settings.pair_tv'), '', false, true, () => this.shell.go(ADDRESS.ACTIVATE))
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
        }
        this.actionRow(word(this.seen, 'menu.help'), '', false, true, () => this.shell.go(ADDRESS.HELP))
        if (this.signedIn()) {
          Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
          this.actionRow(word(this.seen, 'menu.sign_out'), '', true, false, () => { this.confirm = CONFIRM_SIGN_OUT; })
          if (canManageAccount(this.seen)) {
            Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
            this.actionRow(
              word(this.seen, 'settings.sign_out_everywhere'),
              '',
              true,
              false,
              () => { this.confirm = CONFIRM_SIGN_OUT_ALL; },
            )
            Stack().width('100%').height(HAIRLINE).backgroundColor(argb(INK, 0.08))
            this.actionRow(
              word(this.seen, 'settings.delete_account'),
              '',
              true,
              false,
              () => { this.confirm = CONFIRM_DELETE_ACCOUNT; },
            )
          }
        }
      }
      .width('100%')
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.08) })
      .borderRadius(CORNER_CARD)
      .clip(true)

      if (!this.signedIn()) {
        Button(word(this.seen, 'door.sign_in'))
          .width('100%')
          .height(WIDE_BUTTON_HIGH)
          .backgroundColor(ACCENT)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .fontColor(INK)
          .onClick(() => this.shell.go(ADDRESS.SIGN_IN))
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  infoLine(label: string, value: string) {
    Row({ space: ROW_GAP }) {
      Text(label)
        .fontSize(NOTICE_NAME_TYPE)
        .fontColor(MUTED)
        .maxLines(1)
      Blank()
      Text(value)
        .fontSize(NOTICE_DATE_TYPE)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .flexShrink(1)
    }
    .width('100%')
    .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
    .padding({
      start: LengthMetrics.vp(CARD_PAD),
      end: LengthMetrics.vp(CARD_PAD),
      top: LengthMetrics.vp(NOTICE_PAD_HIGH),
      bottom: LengthMetrics.vp(NOTICE_PAD_HIGH),
    })
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  toggleRow(label: string, checked: boolean, changed: (on: boolean) => void) {
    Row({ space: ROW_GAP }) {
      Text(label)
        .fontSize(NOTICE_NAME_TYPE)
        .fontColor(INK)
        .layoutWeight(1)
      Toggle({ type: ToggleType.Switch, isOn: checked })
        .selectedColor(ACCENT)
        .onChange(changed)
        .accessibilityText(label)
    }
    .width('100%')
    .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
    .padding({
      start: LengthMetrics.vp(CARD_PAD),
      end: LengthMetrics.vp(CARD_PAD),
      top: LengthMetrics.vp(NOTICE_PAD_HIGH),
      bottom: LengthMetrics.vp(NOTICE_PAD_HIGH),
    })
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  actionRow(label: string, value: string, warn: boolean, chevron: boolean, run: () => void) {
    Row({ space: ROW_GAP }) {
      Text(label)
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(warn ? FontWeight.Bold : FontWeight.Normal)
        .fontColor(warn ? JOIN : INK)
        .layoutWeight(1)
        .maxLines(2)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
      if (value.length > 0) {
        Text(value)
          .fontSize(NOTICE_DATE_TYPE)
          .fontColor(MUTED)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
      }
      if (chevron) {
        Image(ICON_ONWARD)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(MUTED)
          .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
    .padding({
      start: LengthMetrics.vp(CARD_PAD),
      end: LengthMetrics.vp(CARD_PAD),
      top: LengthMetrics.vp(NOTICE_PAD_HIGH),
      bottom: LengthMetrics.vp(NOTICE_PAD_HIGH),
    })
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
  }

  @Builder
  languagePickerOverlay() {
    Column() {
      Row({ space: NOTICE_BAR_EDGE }) {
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
        .onClick(() => { this.langPicker = LANG_NONE; })
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.back'))

        Text(this.langPicker === LANG_SUBTITLE
          ? word(this.seen, 'settings.subtitle_language')
          : word(this.seen, 'settings.audio_language'))
          .fontSize(NOTICE_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .layoutWeight(1)
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      List({ space: TILE_GAP }) {
        if (this.langPicker === LANG_SUBTITLE) {
          ListItem() {
            this.languageChoice(word(this.seen, 'player.subtitles_off'), this.subLang.length === 0, () => {
              this.subLang = '';
              this.sendSetting('subtitle_language', '');
              this.langPicker = LANG_NONE;
            })
          }
        }
        ForEach(this.languages, (item: Language) => {
          ListItem() {
            this.languageChoice(
              item.name,
              this.langPicker === LANG_SUBTITLE ? this.subLang === item.code : this.audioLang === item.code,
              () => {
                if (this.langPicker === LANG_SUBTITLE) {
                  this.subLang = item.code;
                  this.sendSetting('subtitle_language', item.code);
                } else {
                  this.audioLang = item.code;
                  this.sendSetting('audio_language', item.code);
                }
                this.langPicker = LANG_NONE;
              },
            )
          }
        }, (item: Language) => item.code)
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .padding({
        start: LengthMetrics.vp(NOTICE_PAD_SIDE),
        end: LengthMetrics.vp(NOTICE_PAD_SIDE),
        top: LengthMetrics.vp(NOTICE_LIST_PAD),
        bottom: LengthMetrics.vp(CARD_PAD),
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  languageChoice(label: string, chosen: boolean, pick: () => void) {
    Row() {
      Text(label)
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(chosen ? FontWeight.Bold : FontWeight.Normal)
        .fontColor(chosen ? ACCENT : INK)
        .layoutWeight(1)
      if (chosen) {
        Image(ICON_CHECK)
          .width(CHIP_CARET)
          .height(CHIP_CARET)
          .fillColor(ACCENT)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    .backgroundColor(PLATE)
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(pick)
    .focusable(true)
    .accessibilityGroup(true)
  }

  private confirmQuestion(): string {
    if (this.confirm === CONFIRM_CLEAR_HISTORY) {
      return word(this.seen, 'settings.clear_history.ask');
    }
    if (this.confirm === CONFIRM_SIGN_OUT) {
      return fill(word(this.seen, 'help.sign_out.hint'), 'brand', this.seen.brand);
    }
    if (this.confirm === CONFIRM_SIGN_OUT_ALL) {
      return word(this.seen, 'settings.sign_out_everywhere.ask_here');
    }
    if (this.confirm === CONFIRM_SIGN_OUT_OTHERS) {
      return word(this.seen, 'settings.devices_sign_out_others.ask');
    }
    if (this.confirm === CONFIRM_REMOVE_DEVICE) {
      return word(this.seen, 'settings.device_remove.ask');
    }
    return word(this.seen, 'settings.delete_account.ask');
  }

  private confirmActionLabel(): string {
    if (this.confirm === CONFIRM_DELETE_ACCOUNT) {
      return word(this.seen, 'say.delete');
    }
    if (this.confirm === CONFIRM_CLEAR_HISTORY) {
      return word(this.seen, 'common.done');
    }
    return word(this.seen, 'menu.sign_out');
  }

  private runConfirm(): void {
    const kind = this.confirm;
    const device = this.pendingDevice;
    this.confirm = CONFIRM_NONE;
    this.pendingDevice = null;
    if (kind === CONFIRM_CLEAR_HISTORY) {
      this.historyCleared = true;
      this.shell.act(commandAction(clearHistoryCommand()));
    } else if (kind === CONFIRM_SIGN_OUT) {
      this.shell.act(signOutAction(false));
    } else if (kind === CONFIRM_SIGN_OUT_ALL) {
      this.shell.act(signOutAction(true));
    } else if (kind === CONFIRM_SIGN_OUT_OTHERS) {
      this.removeOtherDevices();
    } else if (kind === CONFIRM_REMOVE_DEVICE && device !== null) {
      this.removeDevice(device.id);
    } else if (kind === CONFIRM_DELETE_ACCOUNT) {
      this.deleteAccount();
    }
  }

  @Builder
  confirmOverlay() {
    Stack({ alignContent: Alignment.Center }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.78))
        .onClick(() => {
          this.confirm = CONFIRM_NONE;
          this.pendingDevice = null;
        })

      Column() {
        Column({ space: WIDE_BUTTON_GAP }) {
          Text(this.confirmQuestion())
            .fontSize(NOTICE_NAME_TYPE)
            .fontColor(INK)
            .width('100%')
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
              this.confirm = CONFIRM_NONE;
              this.pendingDevice = null;
            })

            Row() {
              Text(this.confirmActionLabel())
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
            .onClick(() => this.runConfirm())
          }
          .width('100%')
        }
        .width('100%')
        .padding(CARD_PAD)
        .backgroundColor(PLATE)
        .border({ width: HAIRLINE, color: argb(INK, 0.14) })
        .borderRadius(CORNER_PANEL)
      }
      .width('100%')
      .padding({ start: LengthMetrics.vp(NOTICE_PAD_SIDE), end: LengthMetrics.vp(NOTICE_PAD_SIDE) })
    }
    .width('100%')
    .height('100%')
  }
}
