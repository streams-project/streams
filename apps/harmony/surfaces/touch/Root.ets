// The one place that picks a screen. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/Root.kt`.
//
// It is also the one place that holds `Seen`, measures the window, and sets the language's digits.
// Everything under it is handed what it needs and reaches nothing itself.
//
// `start` and `sign_in` are drawn by `Door.ets` (`door/Doors.kt`), `screen` = notifications is
// drawn by `Notifications.ets`, `screen` = search is drawn by `Search.ets`, and `watch` is drawn
// by `Watch.ets` from `watch/Watch.kt` and `tv/watch/Moments.kt`.
//
// The opening, connection failure and utility routes are drawn by Problem.
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS } from '../../contract/contract';
import { Seen, Shell } from '../../ports/Ports';
import { ActivateScreen, DoorScreen, SignInScreen } from './Door';
import { DownloadsScreen, LocalWatch } from './Downloads';
import { SKIP_ALL } from './Heard';
import { HelpScreen } from './Help';
import { Home } from './Home';
import { ICON_DOWNLOAD } from './Icons';
import { ProblemScreen, WaitingScreen } from './Problem';
import { Gate } from './Gate';
import { SearchScreen } from './Search';
import { SettingsScreen } from './Settings';
import { NotificationsScreen } from './Notifications';
import {
  HAIRLINE, OFFLINE_PILL_BOTTOM, OFFLINE_PILL_GAP, OFFLINE_PILL_ICON, OFFLINE_PILL_PAD_X,
  OFFLINE_PILL_PAD_Y, OFFLINE_PILL_TYPE,
} from './Sizes';
import { Title } from './Title';
import { Watch } from './Watch';
import { Speaking, word } from './Words';
import {
  argb, BACK, BRAND_FONT_400, BRAND_FONT_500, BRAND_FONT_600, BRAND_FONT_700, BRAND_FONT_800,
  brandFont, CORNER_BUTTON, INK, PLATE, round,
} from './Theme';

@ComponentV2
export struct Root {
  @Require @Param shell: Shell;
  /** Top safe-area inset (status bar) in vp, passed by EntryAbility or the rig harness. */
  @Param topInset: number = 0;
  /** Bottom safe-area inset (gesture bar) in vp, passed by EntryAbility or the rig harness. */
  @Param bottomInset: number = 0;

  /**
   * Everything a screen knows.
   *
   * One `@Local`, and the host hands it a fresh object on every change (`Seen.copy`), which is what
   * makes this assignment a redraw. `@ObservedV2`/`@Trace` on `Seen` would do the same without the
   * copy and is refused in `ports/Ports.ets` for putting a UI decorator in the ports ring. This is
   * the whole of OPEN QUESTION Q4's answer.
   */
  @Local seen: Seen = new Seen();
  /** The window, in vp, measured rather than asked of a display. */
  @Local wide: number = 0;
  @Local high: number = 0;
  @Local downloadsOpen: boolean = false;
  /** Whether the way in chosen at the door was to join. Any other way there starts at signing in. */
  @Local joining: boolean = false;

  aboutToAppear(): void {
    try {
      const font = this.getUIContext().getFont();
      font.registerFont({ familyName: BRAND_FONT_400, familySrc: $rawfile('inter_400.ttf') });
      font.registerFont({ familyName: BRAND_FONT_500, familySrc: $rawfile('inter_500.ttf') });
      font.registerFont({ familyName: BRAND_FONT_600, familySrc: $rawfile('inter_600.ttf') });
      font.registerFont({ familyName: BRAND_FONT_700, familySrc: $rawfile('inter_700.ttf') });
      font.registerFont({ familyName: BRAND_FONT_800, familySrc: $rawfile('inter_800.ttf') });
    } catch (_ignored) {
    }
    this.seen = this.shell.seen.copy();
    Speaking.read(this.seen);
    this.shell.watch((seen: Seen): void => {
      this.seen = seen;
      // Who is watching is asked again in place of whatever is up, the saved films too.
      if (seen.asksWho()) {
        this.downloadsOpen = false;
      }
      if (this.target() !== 'start' && this.target() !== 'sign_in') {
        this.joining = false;
      }
      // The language decides digits and plural forms, as on the television; read once per change
      // rather than per draw.
      Speaking.read(seen);
    });
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      if (this.wide > 0) {
        if (this.seen.localPlayback !== null) {
          LocalWatch({
            shell: this.shell,
            seen: this.seen,
            path: this.seen.localPlayback,
            topInset: this.topInset,
          })
        } else if (this.downloadsOpen) {
          DownloadsScreen({
            shell: this.shell,
            seen: this.seen,
            pictures: this.shell.pictures,
            offline: this.isOfflineDoor(),
            topInset: this.topInset,
            bottomInset: this.bottomInset,
            onBack: () => {
              this.downloadsOpen = false;
            },
          })
        } else {
          Stack({ alignContent: Alignment.TopStart }) {
            this.screen()
          }
          .width('100%')
          .height('100%')
          .padding({
            top: LengthMetrics.vp(this.goesUnderBars() ? 0 : this.topInset),
            bottom: LengthMetrics.vp(this.goesUnderBars() ? 0 : this.bottomInset),
          })
          if (this.canBrowseDownloads() && this.isOfflineDoor()) {
            Stack({ alignContent: Alignment.Bottom }) {
              Row({ space: OFFLINE_PILL_GAP }) {
                Image(ICON_DOWNLOAD)
                  .width(OFFLINE_PILL_ICON)
                  .height(OFFLINE_PILL_ICON)
                  .fillColor(INK)
                  .accessibilityLevel(SKIP_ALL)
                Text(word(this.seen, 'downloads.title'))
                  .fontFamily(brandFont(this.seen, 600))
                  .fontSize(OFFLINE_PILL_TYPE)
                  .fontWeight(FontWeight.Medium)
                  .fontColor(INK)
              }
              .padding({
                start: LengthMetrics.vp(OFFLINE_PILL_PAD_X),
                end: LengthMetrics.vp(OFFLINE_PILL_PAD_X),
                top: LengthMetrics.vp(OFFLINE_PILL_PAD_Y),
                bottom: LengthMetrics.vp(OFFLINE_PILL_PAD_Y),
              })
              .margin({ bottom: LengthMetrics.vp(OFFLINE_PILL_BOTTOM + this.bottomInset) })
              .backgroundColor(PLATE)
              .border({ width: HAIRLINE, color: argb(INK, 0.18) })
              .borderRadius(round(CORNER_BUTTON, OFFLINE_PILL_PAD_X + OFFLINE_PILL_PAD_Y * 2))
              .alignItems(VerticalAlign.Center)
              .onClick(() => {
                this.downloadsOpen = true;
              })
              .accessibilityGroup(true)
            }
            .width('100%')
            .height('100%')
            .hitTestBehavior(HitTestMode.Transparent)
          }
        }
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
    // The interface mirrors for a right to left language and the player never does. ArkUI activates
    // mirroring per component: `Direction.Rtl` turns this node, `Direction.Auto` follows the system
    // language. The reference lists `List`, `Grid`, `Scroll`, `Row`, `Column`, `Flex`, `Stack`,
    // `Text`, `TextInput` and `Search` among the components that mirror, and the universal
    // attributes `padding`, `margin`, `borderRadius`, `position` and `offset` among those that do --
    // which is why every one of those in this folder is written with `start`/`end` through
    // `LengthMetrics`, as the RTL guide says to.
    //
    // It is set from the LANGUAGE THE SERVER SENT (`Seen.rtl`, out of `/v1/strings/{lang}`'s `dir`)
    // and not from `Direction.Auto`, because the profile's language is the interface's language and
    // the device's is not: a viewer reading Arabic on an English phone gets a mirrored interface,
    // and `Direction.Auto` would give them an unmirrored one.
    //
    // ASSUMED, and it is the one assumption in this folder that would be visible on every screen:
    // the reference never says `direction` is inherited down a subtree, only that mirroring is
    // "activated on a component" when its own `direction` is `Rtl`. If it turns out not to
    // inherit, every mirroring container in this folder needs the attribute of its own, which is
    // one line per container and no change of shape. The note says what would settle it.
    //
    // One rule from the reference that this layout already obeys: "The setting does not take effect
    // in the Column component." The root here is a `Stack`.
    .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
    .onAreaChange((old: Area, now: Area) => {
      this.wide = Number.parseFloat(now.width.toString());
      this.high = Number.parseFloat(now.height.toString());
    })
  }

  @Builder
  screen() {
    if (this.target() === 'wait' || this.target() === '') {
      WaitingScreen({ seen: this.seen, shell: this.shell })
    } else if (this.target() === 'upgrade') {
      ProblemScreen({ seen: this.seen, title: word(this.seen, 'problem.upgrade'), message: word(this.seen, 'problem.upgrade.help') })
    } else if (this.seen.asksWho()) {
      // A branch of its own, so the picker of before goes with the PIN half typed in it.
      Gate({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        screenWide: this.wide,
        screenHigh: this.high,
        bottomInset: this.bottomInset,
      })
    } else if (this.target() === 'profiles') {
      Gate({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        screenWide: this.wide,
        screenHigh: this.high,
        bottomInset: this.bottomInset,
      })
    } else if (this.target() === 'start') {
      DoorScreen({
        shell: this.shell,
        seen: this.seen,
        screenWide: this.wide,
        screenHigh: this.high,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
        joins: (joining: boolean) => {
          this.joining = joining;
        },
      })
    } else if (this.target() === 'sign_in') {
      SignInScreen({
        shell: this.shell,
        seen: this.seen,
        joining: this.joining,
      })
    } else if (this.target() === 'activate') {
      ActivateScreen({
        shell: this.shell,
        seen: this.seen,
      })
    } else if (this.target() === 'title') {
      Title({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        screenWide: this.wide,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
      })
    } else if (this.target() === 'watch') {
      Watch({
        shell: this.shell,
        seen: this.seen,
      })
    } else if (this.isNotifications()) {
      NotificationsScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
      })
    } else if (this.isHelp()) {
      HelpScreen({
        shell: this.shell,
        seen: this.seen,
      })
    } else if (this.isSettings()) {
      SettingsScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
      })
    } else if (this.isSearch()) {
      SearchScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        screenWide: this.wide,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
      })
    } else if (this.isBrowse()) {
      Home({
        shell: this.shell,
        seen: this.seen,
        pictures: this.shell.pictures,
        screenWide: this.wide,
        screenHigh: this.high,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
        hasDownloads: this.canBrowseDownloads(),
        openDownloads: () => {
          this.downloadsOpen = true;
        },
      })
    } else {
      ProblemScreen({
        seen: this.seen,
        title: word(this.seen, 'problem.not_found'),
        message: word(this.seen, 'problem.not_found.help'),
        action: word(this.seen, 'nav.home'),
        act: () => this.shell.go(ADDRESS.HOME),
      })
    }
  }

  /** The pages that draw under the status bar and the gesture bar and keep their own room there. */
  private goesUnderBars(): boolean {
    return this.target() === 'profiles' || this.target() === 'title' || this.target() === 'start'
      || this.target() === 'watch'
      || this.isNotifications() || this.isSettings() || this.isSearch() || this.isBrowse();
  }

  private canBrowseDownloads(): boolean {
    return this.shell.downloads !== undefined && this.seen.active !== null && this.seen.active.length > 0;
  }

  private isOfflineDoor(): boolean {
    const t = this.target();
    return t === '' || t === 'wait';
  }

  private target(): string {
    return this.seen.stands();
  }

  /**
   * `/search` is a `screen` target whose name is `search`. The Android phone surface draws it as
   * rows through `Home`; this family draws it as a search screen, because a touch surface can carry
   * a field and the television cannot carry one at all. `Search.ets` says what in it is measured.
   */
  private isSearch(): boolean {
    return this.target() === 'screen' && this.seen.route?.screen === 'search';
  }

  /** `notifications` is a `screen` target with a screen of its own, so it is not sent to `Home`. */
  private isNotifications(): boolean {
    return this.target() === 'screen' && this.seen.route?.screen === 'notifications';
  }

  /** `help` is a `screen` target handled by `HelpScreen` (`/v1/help` + `/v1/ready`). */
  private isHelp(): boolean {
    return this.target() === 'screen' && this.seen.route?.screen === 'help';
  }

  /** `settings` is a `screen` target handled by `SettingsScreen` (account + deletion). */
  private isSettings(): boolean {
    return this.target() === 'screen' && this.seen.route?.screen === 'settings';
  }

  /** `app/Root.kt:74-75`: home, the kids' home, and every other server-built page. */
  private isBrowse(): boolean {
    const target = this.target();
    if (target === 'home' || target === 'kids_home') {
      return true;
    }
    if (this.isHelp() || this.isSettings()) {
      return false;
    }
    return target === 'screen' && !this.isNotifications() && !this.isSearch();
  }
}
