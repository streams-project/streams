import { PageBar } from './Parts';
// A look at the network: whether the service can be reached from here, and how long it took to
// answer. A port of `help/Network.kt` of the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { good } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { Drawing, Drawn } from './Drawn';
import { LightButton, QUIET, Say } from './Page';
import { ACCENT, BACK, INK, JOIN } from './Theme';
import { fill, word } from './Words';
import {
  NET_FOOT, NET_HIGH, NET_LINE, NET_NAME_TYPE, NET_PULSE_MS, NET_SHARE, NET_SIDE, NET_TOP, NET_TYPE,
  NET_WIDE, NET_WORDS_FOOT, NET_WORDS_TOP,
} from './Sizes';

enum Found {
  NOTHING,
  LOOKING,
  ANSWERED,
  SILENT,
}

@ComponentV2
export struct Reach {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Event back: () => void = () => {};

  @Local found: Found = Found.NOTHING;
  @Local took: number = 0;
  @Local dim: number = 1;
  /** How high the page under the bar is, or 0 before it has been measured. */
  @Local high: number = 0;
  private standing: boolean = true;

  aboutToDisappear(): void {
    this.standing = false;
  }

  private look(): void {
    if (this.found === Found.LOOKING) {
      return;
    }
    this.found = Found.LOOKING;
    const from = Date.now();
    this.getUIContext().animateTo({ duration: NET_PULSE_MS, iterations: -1, playMode: PlayMode.Alternate }, () => {
      this.dim = 0.45;
    });
    this.shell.ask('/v1/ready', (status: number, _body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.took = Math.max(1, Date.now() - from);
      this.found = good(status) ? Found.ANSWERED : Found.SILENT;
      this.getUIContext().animateTo({ duration: 0 }, () => {
        this.dim = 1;
      });
    });
  }

  private said(): string {
    if (this.found === Found.ANSWERED) {
      return fill(fill(word(this.seen, 'help.check.ok'), 'brand', this.seen.brand), 'ms', this.took);
    }
    return this.found === Found.SILENT
      ? fill(word(this.seen, 'help.check.fail'), 'brand', this.seen.brand)
      : word(this.seen, 'help.check.hint');
  }

  private action(): string {
    if (this.found === Found.NOTHING) {
      return word(this.seen, 'help.check');
    }
    return this.found === Found.LOOKING ? word(this.seen, 'say.loading') : word(this.seen, 'say.try_again');
  }

  private colour(): string {
    if (this.found === Found.ANSWERED) {
      return ACCENT;
    }
    return this.found === Found.SILENT ? JOIN : INK;
  }

  build() {
    Column() {
      PageBar({ seen: this.seen, name: word(this.seen, 'help.check'), back: () => this.back() })
      Stack() {
        if (this.high > 0) {
          Scroll() {
            Column() {
              // The picture stands in the middle of what the words under it leave.
              Stack().height(NET_TOP)
              Drawn({
                what: Drawing.MAST,
                wide: NET_WIDE + NET_LINE,
                high: Math.min(NET_HIGH, this.high * NET_SHARE) + NET_LINE,
                line: NET_LINE,
                colour: this.colour(),
                strength: this.found === Found.ANSWERED || this.found === Found.SILENT ? 1 : 0.28,
              })
                .opacity(this.dim)
              Column() {
                Say({ seen: this.seen, words: word(this.seen, 'help.network'), type: NET_NAME_TYPE, weight: 600 })
                Say({ seen: this.seen, words: this.said(), type: NET_TYPE, ink: QUIET, sits: TextAlign.Center })
                  .padding({
                    start: LengthMetrics.vp(NET_SIDE),
                    end: LengthMetrics.vp(NET_SIDE),
                    top: LengthMetrics.vp(NET_WORDS_TOP),
                    bottom: LengthMetrics.vp(NET_WORDS_FOOT),
                  })
                LightButton({
                  seen: this.seen, label: this.action(), on: this.found !== Found.LOOKING, go: () => this.look(),
                })
              }
              .padding({ top: NET_TOP, bottom: NET_FOOT })
              .alignItems(HorizontalAlign.Center)
            }
            .width('100%')
            .constraintSize({ minHeight: this.high })
            .justifyContent(FlexAlign.SpaceBetween)
            .alignItems(HorizontalAlign.Center)
          }
          .width('100%')
          .height('100%')
          .scrollBar(BarState.Off)
        }
      }
      .width('100%')
      .layoutWeight(1)
      .onAreaChange((_old: Area, now: Area) => {
        this.high = Number.parseFloat(now.height.toString());
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}
