// App Settings (`ADDRESS.SETTINGS`) and its Devices / Account / Network sub-pages for touch
// devices, ported from `apps/android/surfaces/phone/src/main/kotlin/streams/phone/settings/Settings.kt`
// with capture `161811` rounded row cards. Per-profile playback, languages, subtitle appearance,
// and viewing history live in `ProfileEdit.ets`.
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, Account, DeviceSession } from '../../contract/contract';
import { downloadsWifiOnlyAction, signOutAction } from '../../contract/effects';
import { encodeConfirm, good, readAccount, readDeviceList } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { StorageBar } from './Downloads';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import {
  ICON_CAST, ICON_DOWNLOAD, ICON_PERSON, ICON_QUESTION,
} from './Icons';
import { DrawnMark, LineArrow, LineIcon, Mark, PageBar, PageSwitch, SECOND_INK } from './Parts';
import { fill, lead, word } from './Words';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, CORNER_PANEL,
  INK, JOIN, MUTED, PLATE, RAISED, round,
} from './Theme';
import {
  CARD_PAD, HAIRLINE, NETWORK_ICON, NOTICE_BAR_EDGE,
  NOTICE_DATE_TYPE, NOTICE_NAME_TYPE, ROW_GAP, SETTINGS_ROW_HIGH,
  SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SETTINGS_SECTION_GAP, SETTINGS_SECTION_TOP,
  SETTINGS_SUB_GAP, SETTINGS_TITLE_TYPE, WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH,
  WIDE_BUTTON_TYPE,
} from './Sizes';

export const SETTINGS_PAGE_APP: number = 0;
export const SETTINGS_PAGE_DEVICES: number = 1;
export const SETTINGS_PAGE_ACCOUNT: number = 2;
export const SETTINGS_PAGE_NETWORK: number = 3;

/** True when a signed-in non-Kids profile may perform account-level actions like deletion. */
export function canManageAccount(seen: Seen): boolean {
  if (seen.profiles.length === 0) {
    return false;
  }
  const active = seen.profiles.find((p) => p.id === seen.active);
  return active !== undefined && active.kids === false;
}

/** About/Device summary matching Android and iPhone without exposing language codes or server URLs. */
export function deviceSummaryOf(seen: Seen): string {
  const parts: string[] = [];
  if (seen.appVersion.length > 0) {
    parts.push(word(seen, 'help.app_version') + ': \u2068' + seen.appVersion + '\u2069');
  }
  if (seen.softwareVersion.length > 0) {
    parts.push(word(seen, 'help.software') + ': \u2068' + seen.softwareVersion + '\u2069');
  }
  if (seen.deviceModel.length > 0) {
    parts.push(word(seen, 'help.model') + ': \u2068' + seen.deviceModel + '\u2069');
  }
  return parts.join('\n');
}

const CONFIRM_NONE: number = 0;
const CONFIRM_SIGN_OUT: number = 1;
const CONFIRM_SIGN_OUT_ALL: number = 2;
const CONFIRM_SIGN_OUT_OTHERS: number = 3;
const CONFIRM_REMOVE_DEVICE: number = 4;
const CONFIRM_DELETE_ACCOUNT: number = 5;

const STEP_NONE: number = 0;
const STEP_LOAD_DEVICES: number = 1;
const STEP_REMOVE_OTHERS: number = 2;
const STEP_REMOVE_DEVICE: number = 3;
const STEP_DELETE_ACCOUNT: number = 4;

@ComponentV2
export struct SettingsScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Param initialPage: number = SETTINGS_PAGE_APP;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Event onClose: () => void = () => {};

  @Local stack: number[] = [];
  @Local account: Account | null = null;
  @Local devices: DeviceSession[] = [];
  @Local devicesLoaded: boolean = false;
  @Local confirm: number = CONFIRM_NONE;
  @Local pendingDevice: DeviceSession | null = null;
  @Local stepUp: number = STEP_NONE;
  @Local stepUpDeviceId: string = '';
  @Local password: string = '';
  @Local busy: boolean = false;
  @Local statusMessage: string = '';
  @Local networkBusy: boolean = false;
  @Local networkMessage: string = '';
  @Local networkState: number = 0;

  aboutToAppear(): void {
    this.stack = [this.initialPage];
    this.shell.holdBack?.(() => this.handleSystemBack(), 'settings');
    this.loadInitial();
    if (this.initialPage === SETTINGS_PAGE_DEVICES && canManageAccount(this.seen)) {
      this.loadDevices();
    }
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null, 'settings');
  }

  private handleSystemBack(): boolean {
    if (this.confirm !== CONFIRM_NONE) {
      this.confirm = CONFIRM_NONE;
      this.pendingDevice = null;
      return true;
    }
    if (this.stepUp !== STEP_NONE) {
      this.cancelStepUp();
      return true;
    }
    if (this.stack.length > 1 || this.initialPage !== SETTINGS_PAGE_APP) {
      this.popPage();
      return true;
    }
    return false;
  }

  private currentPage(): number {
    return this.stack.length > 0 ? this.stack[this.stack.length - 1] : this.initialPage;
  }

  private pushPage(next: number): void {
    this.stack = this.stack.concat([next]);
    if (next === SETTINGS_PAGE_DEVICES && canManageAccount(this.seen)) {
      this.loadDevices();
    }
  }

  private popPage(): void {
    if (this.stack.length > 1) {
      this.stack = this.stack.slice(0, this.stack.length - 1);
    } else if (this.initialPage !== SETTINGS_PAGE_APP) {
      this.onClose();
    } else {
      this.shell.back();
    }
  }

  private signedIn(): boolean {
    return this.seen.profiles.length > 0;
  }

  private loadInitial(): void {
    if (!this.signedIn()) {
      return;
    }
    if (canManageAccount(this.seen)) {
      this.shell.ask('/v1/account', (status: number, body: ArrayBuffer): void => {
        if (good(status)) {
          this.account = readAccount(body);
        }
      });
    }
  }

  private loadDevices(): void {
    this.shell.ask('/v1/devices', (status: number, body: ArrayBuffer): void => {
      if (good(status)) {
        const list = readDeviceList(body);
        if (list !== null) {
          const sorted = list.devices.slice().sort((a: DeviceSession, b: DeviceSession): number => {
            if (a.current && !b.current) {
              return -1;
            }
            if (!a.current && b.current) {
              return 1;
            }
            return 0;
          });
          this.devices = sorted;
          this.devicesLoaded = true;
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
          this.deleteAccount();
        }
      } else {
        this.statusMessage = word(this.seen, status === 0 ? 'error.no_server' : 'error.sign_in');
      }
    });
  }

  private runNetworkCheck(): void {
    if (this.networkBusy) {
      return;
    }
    this.networkBusy = true;
    const started = Date.now();
    this.shell.ask('/v1/ready', (status: number, _body: ArrayBuffer): void => {
      this.networkBusy = false;
      const ms = Math.max(1, Date.now() - started);
      if (good(status)) {
        this.networkState = 1;
        this.networkMessage = fill(fill(word(this.seen, 'help.check.ok'), 'brand', this.seen.brand), 'ms', ms.toString());
      } else {
        this.networkState = -1;
        this.networkMessage = fill(word(this.seen, 'help.check.fail'), 'brand', this.seen.brand);
      }
    });
  }

  private pageHeading(): string {
    const page = this.currentPage();
    if (page === SETTINGS_PAGE_DEVICES) {
      return word(this.seen, 'settings.devices');
    }
    if (page === SETTINGS_PAGE_ACCOUNT) {
      return word(this.seen, 'settings.account');
    }
    if (page === SETTINGS_PAGE_NETWORK) {
      return word(this.seen, 'help.check');
    }
    return word(this.seen, 'settings.title');
  }

  private deviceSummary(): string {
    return deviceSummaryOf(this.seen);
  }

  private emailSubtitle(): string {
    if (this.account === null || this.account.email.length === 0) {
      return '';
    }
    return word(this.seen, 'settings.account_email') + ': ' + this.account.email;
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

  private deviceIcon(dev: DeviceSession): Resource | Mark {
    return dev.class === 'tv' || dev.class === 'box' ? ICON_CAST : Mark.PHONE;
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
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        PageBar({ seen: this.seen, name: this.pageHeading(), back: () => this.popPage() })
        if (this.stepUp !== STEP_NONE) {
          this.stepUpCard()
        }
        Scroll() {
          Column({ space: SETTINGS_SECTION_GAP }) {
            if (this.statusMessage.length > 0) {
              Text(this.statusMessage)
                .textAlign(lead(this.seen, this.statusMessage))
                .fontFamily(brandFont(this.seen, 500))
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(JOIN)
                .width('100%')
            }

            if (this.currentPage() === SETTINGS_PAGE_APP) {
              this.appSettingsBody()
            } else if (this.currentPage() === SETTINGS_PAGE_DEVICES) {
              this.devicesBody()
            } else if (this.currentPage() === SETTINGS_PAGE_ACCOUNT) {
              this.accountBody()
            } else {
              this.networkBody()
            }
          }
          .width('100%')
          .padding({
            start: LengthMetrics.vp(CARD_PAD),
            end: LengthMetrics.vp(CARD_PAD),
            top: LengthMetrics.vp(NOTICE_BAR_EDGE),
            bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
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
      .padding({ top: LengthMetrics.vp(this.topInset) })
      .accessibilityLevel(this.confirm === CONFIRM_NONE ? 'auto' : SKIP_ALL)

      if (this.confirm !== CONFIRM_NONE) {
        this.confirmOverlay()
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  appSettingsBody() {
    if (this.shell.downloads !== undefined && this.seen.downloads !== null) {
      this.sectionTitle(word(this.seen, 'downloads.title'))
      this.switchCard(
        ICON_DOWNLOAD,
        word(this.seen, 'downloads.wifi_only'),
        word(this.seen, 'downloads.wifi_only.help'),
        this.seen.downloads.wifi_only !== false,
        (on: boolean) => {
          this.shell.act(downloadsWifiOnlyAction(on));
        },
      )
      StorageBar({ shell: this.shell, seen: this.seen, framed: true })
    }

    if (canManageAccount(this.seen)) {
      this.sectionTitle(word(this.seen, 'settings.devices'))
      this.openCard(Mark.PHONE, word(this.seen, 'settings.devices'), '', false, () => this.pushPage(SETTINGS_PAGE_DEVICES))
      this.openCard(ICON_CAST, word(this.seen, 'settings.pair_tv'), '', false, () => this.shell.go(ADDRESS.ACTIVATE))
    }

    this.sectionTitle(word(this.seen, 'help.network'))
    this.openCard(Mark.AERIAL, word(this.seen, 'help.check'), '', false, () => this.pushPage(SETTINGS_PAGE_NETWORK))
    this.openCard(ICON_QUESTION, word(this.seen, 'help.title'), '', false, () => this.shell.go(ADDRESS.HELP))

    this.sectionTitle(word(this.seen, 'settings.about'))
    if (this.deviceSummary().length > 0) {
      this.infoCard(Mark.PHONE, word(this.seen, 'help.device'), this.deviceSummary())
    }
    if (canManageAccount(this.seen)) {
      this.openCard(ICON_PERSON, word(this.seen, 'settings.account'), this.emailSubtitle(), false, () => this.pushPage(SETTINGS_PAGE_ACCOUNT))
    } else if (!this.signedIn()) {
      Row() {
        Text(word(this.seen, 'door.sign_in'))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WIDE_BUTTON_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
      }
      .width('100%')
      .height(WIDE_BUTTON_HIGH)
      .margin({ top: LengthMetrics.vp(ROW_GAP) })
      .backgroundColor(ACCENT)
      .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
      .justifyContent(FlexAlign.Center)
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.shell.go(ADDRESS.SIGN_IN))
      .accessibilityGroup(true)
    }
  }

  @Builder
  devicesBody() {
    if (!this.devicesLoaded && this.stepUp === STEP_NONE) {
      Text(word(this.seen, 'say.loading'))
        .fontFamily(brandFont(this.seen, 400))
        .fontSize(NOTICE_DATE_TYPE)
        .fontColor(MUTED)
        .padding({ top: LengthMetrics.vp(CARD_PAD), bottom: LengthMetrics.vp(CARD_PAD) })
    }
    ForEach(this.devices, (dev: DeviceSession) => {
      if (dev.current) {
        this.infoCard(
          this.deviceIcon(dev),
          dev.name.length > 0 ? dev.name : dev.id,
          word(this.seen, 'settings.device_this'),
        )
      } else {
        this.openCard(
          this.deviceIcon(dev),
          dev.name.length > 0 ? dev.name : dev.id,
          word(this.seen, 'settings.device_remove'),
          true,
          () => {
            this.pendingDevice = dev;
            this.confirm = CONFIRM_REMOVE_DEVICE;
          },
        )
      }
    }, (dev: DeviceSession) => dev.id)

    if (this.hasOtherDevices()) {
      Column() {
        this.edgedButton(word(this.seen, 'settings.devices_sign_out_others'), false, () => {
          this.confirm = CONFIRM_SIGN_OUT_OTHERS;
        })
      }
      .width('100%')
      .padding({ top: LengthMetrics.vp(CARD_PAD) })
    }
  }

  @Builder
  accountBody() {
    this.infoCard(
      ICON_PERSON,
      this.fullName().length > 0 ? this.fullName() : (this.account?.email ?? word(this.seen, 'settings.account')),
      this.fullName().length > 0 ? (this.account?.email ?? '') : '',
    )

    if (canManageAccount(this.seen)) {
      this.sectionTitle(word(this.seen, 'settings.devices'))
      this.openCard(Mark.PHONE, word(this.seen, 'settings.devices'), '', false, () => this.pushPage(SETTINGS_PAGE_DEVICES))
      this.openCard(ICON_CAST, word(this.seen, 'settings.pair_tv'), '', false, () => this.shell.go(ADDRESS.ACTIVATE))
    }

    Column({ space: ROW_GAP }) {
      if (this.signedIn()) {
        this.edgedButton(word(this.seen, 'menu.sign_out'), false, () => {
          this.confirm = CONFIRM_SIGN_OUT;
        })
      }
      if (canManageAccount(this.seen)) {
        this.edgedButton(word(this.seen, 'settings.sign_out_everywhere'), false, () => {
          this.confirm = CONFIRM_SIGN_OUT_ALL;
        })
        this.edgedButton(word(this.seen, 'settings.delete_account'), true, () => {
          this.confirm = CONFIRM_DELETE_ACCOUNT;
        })
      }
    }
    .width('100%')
    .padding({ top: LengthMetrics.vp(SETTINGS_SECTION_TOP) })
  }

  @Builder
  networkBody() {
    Column({ space: CARD_PAD }) {
      DrawnMark({
        mark: Mark.AERIAL,
        box: NETWORK_ICON,
        colour: this.networkState > 0 ? ACCENT : (this.networkState < 0 ? JOIN : argb(INK, 0.35)),
      })
      Text(word(this.seen, 'help.network'))
        .fontFamily(brandFont(this.seen, 600))
        .fontSize(SETTINGS_TITLE_TYPE)
        .fontWeight(FontWeight.Medium)
        .fontColor(INK)
      Text(this.networkMessage.length > 0 ? this.networkMessage : word(this.seen, 'help.check.hint'))
        .fontFamily(brandFont(this.seen, 400))
        .fontSize(WIDE_BUTTON_TYPE)
        .fontColor(MUTED)
        .textAlign(TextAlign.Center)
      Row() {
        Text(this.networkBusy
          ? word(this.seen, 'say.loading')
          : (this.networkMessage.length === 0 ? word(this.seen, 'help.check') : word(this.seen, 'say.try_again')))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WIDE_BUTTON_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(BACK)
      }
      .height(WIDE_BUTTON_HIGH)
      .padding({ start: LengthMetrics.vp(SETTINGS_SECTION_TOP), end: LengthMetrics.vp(SETTINGS_SECTION_TOP) })
      .backgroundColor(INK)
      .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
      .justifyContent(FlexAlign.Center)
      .alignItems(VerticalAlign.Center)
      .enabled(!this.networkBusy)
      .onClick(() => this.runNetworkCheck())
      .focusable(true)
      .accessibilityGroup(true)
    }
    .width('100%')
    .padding({ top: LengthMetrics.vp(SETTINGS_SECTION_TOP), start: LengthMetrics.vp(ROW_GAP), end: LengthMetrics.vp(ROW_GAP) })
    .alignItems(HorizontalAlign.Center)
  }

  @Builder
  sectionTitle(title: string) {
    Text(title)
      .textAlign(lead(this.seen, title))
      .fontFamily(brandFont(this.seen, 700))
      .fontSize(NOTICE_NAME_TYPE)
      .fontWeight(FontWeight.Bold)
      .fontColor(INK)
      .padding({ top: LengthMetrics.vp(SETTINGS_SECTION_TOP), bottom: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .width('100%')
  }

  @Builder
  switchCard(icon: Resource | Mark, title: string, subtitle: string, on: boolean, changed: (v: boolean) => void) {
    Row({ space: ROW_GAP }) {
      LineIcon({ icon: icon })
      Column({ space: SETTINGS_SUB_GAP }) {
        Text(title)
          .textAlign(lead(this.seen, title))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
        if (subtitle.length > 0) {
          Text(subtitle)
            .textAlign(lead(this.seen, subtitle))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(SECOND_INK)
            .width('100%')
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
      PageSwitch({ on: on, says: title, changed: changed })
    }
    .width('100%')
    .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
    .padding({
      start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
      bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
    })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  infoCard(icon: Resource | Mark, title: string, subtitle: string) {
    Row({ space: ROW_GAP }) {
      LineIcon({ icon: icon })
      Column({ space: SETTINGS_SUB_GAP }) {
        Text(title)
          .textAlign(lead(this.seen, title))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
        if (subtitle.length > 0) {
          Text(subtitle)
            .textAlign(lead(this.seen, subtitle))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(SECOND_INK)
            .width('100%')
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
    .padding({
      start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
      bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
    })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  openCard(icon: Resource | Mark, title: string, subtitle: string, warn: boolean, run: () => void) {
    Row({ space: ROW_GAP }) {
      LineIcon({ icon: icon, colour: warn ? JOIN : INK })
      Column({ space: SETTINGS_SUB_GAP }) {
        Text(title)
          .textAlign(lead(this.seen, title))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(warn ? JOIN : INK)
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .width('100%')
        if (subtitle.length > 0) {
          Text(subtitle)
            .textAlign(lead(this.seen, subtitle))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(warn ? JOIN : SECOND_INK)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
      LineArrow({ seen: this.seen })
    }
    .width('100%')
    .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
    .padding({
      start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
      bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
    })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
  }

  @Builder
  edgedButton(label: string, danger: boolean, run: () => void) {
    Row() {
      Text(label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(WIDE_BUTTON_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(danger ? JOIN : INK)
    }
    .width('100%')
    .height(WIDE_BUTTON_HIGH)
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .border({ width: HAIRLINE, color: danger ? JOIN : argb(INK, 0.4) })
    .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
  }

  @Builder
  stepUpCard() {
    Column({ space: ROW_GAP }) {
      Text(word(this.seen, 'settings.confirm_identity'))
        .textAlign(lead(this.seen, word(this.seen, 'settings.confirm_identity')))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      TextInput({ text: this.password, placeholder: word(this.seen, 'signin.password') })
        .fontFamily(brandFont(this.seen))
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
          .fontFamily(brandFont(this.seen))
          .layoutWeight(1)
          .height(WIDE_BUTTON_HIGH)
          .backgroundColor(RAISED)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .fontColor(INK)
          .onClick(() => this.cancelStepUp())
        Button(word(this.seen, 'common.done'))
          .fontFamily(brandFont(this.seen))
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
    .margin({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD), bottom: LengthMetrics.vp(SETTINGS_SECTION_GAP) })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(ACCENT, 0.6) })
    .borderRadius(CORNER_CARD)
  }

  private confirmQuestion(): string {
    if (this.confirm === CONFIRM_SIGN_OUT) {
      return word(this.seen, 'menu.sign_out.ask_here');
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
      return word(this.seen, 'settings.delete_account');
    }
    return word(this.seen, 'menu.sign_out');
  }

  private runConfirm(): void {
    const kind = this.confirm;
    const device = this.pendingDevice;
    this.confirm = CONFIRM_NONE;
    this.pendingDevice = null;
    if (kind === CONFIRM_SIGN_OUT) {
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
        .accessibilityLevel(SKIP_ALL)
        .onClick(() => {
          this.confirm = CONFIRM_NONE;
          this.pendingDevice = null;
        })

      Column() {
        Column({ space: WIDE_BUTTON_GAP }) {
          Text(this.confirmQuestion())
            .textAlign(lead(this.seen, this.confirmQuestion()))
            .fontFamily(brandFont(this.seen, 600))
            .fontSize(NOTICE_NAME_TYPE)
            .fontColor(INK)
            .width('100%')
          Row({ space: ROW_GAP }) {
            Row() {
              Text(word(this.seen, 'common.cancel'))
                .fontFamily(brandFont(this.seen, 600))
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
                .fontFamily(brandFont(this.seen, 700))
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
      .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    }
    .width('100%')
    .height('100%')
  }
}
