// The first page (`start`), sign-in (`sign_in`) and letting a television in (`activate`). A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/door/Doors.kt`.
//
// `LengthMetrics` is how a layout mirrors: `LocalizedPadding` and `LocalizedMargin` take
// `start`/`end` rather than left and right, and their fields are typed `LengthMetrics` with no
// plain-number branch.
import { LengthMetrics } from '@kit.ArkUI';
import { AccountStepView, ADDRESS, TitleDetail } from '../../contract/contract';
import { sendCodeAction, signInAction, signInCodeAction } from '../../contract/effects';
import {
  encodeDeviceDecision, encodeRecoveryFinish, encodeRecoveryStart, encodeSignUp, good,
  readPublicTitles,
} from '../../contract/read';
import { Painted, Picture, Pictures, Seen, Shell, Stop } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_CHECK } from './Icons';
import {
  BackBox, FinishButton, LightButton, QUIET, refusal, Say, StepPage, together, WideButton,
  WordButton, Wrong,
} from './Page';
import { bare, logo, tall, wide } from './Pick';
import { Art } from './Pictures';
import { Typed } from './Typed';
import { fill, number, word, wordFor } from './Words';
import { ACCENT, argb, BACK, CORNER_CARD, INK, JOIN, RAISED } from './Theme';
import {
  FIRST_BAR_SIDE, FIRST_BAR_TOP, FIRST_DOT, FIRST_DOTS_FOOT, FIRST_DOTS_TOP, FIRST_FOOT,
  FIRST_HELP_SIDE, FIRST_LARGE_MARK, FIRST_LEAD_FOOT, FIRST_LEAD_TYPE, FIRST_LOGO_HIGH,
  FIRST_LOGO_WIDE, FIRST_MARK, FIRST_MARK_GAP, FIRST_NAME_TYPE, FIRST_PRESS_GAP, FIRST_PRESS_HIGH,
  FIRST_PRESS_TYPE, FIRST_SIDE, FIRST_STANDS_MS, FIRST_TITLE_GAP, FIRST_TRENDING_TYPE,
  FIRST_TURNS_MS, FIRST_WIDE, PAIR_CHECK, PAIR_CORNER, PAIR_DONE_TYPE, PAIR_EDGE, PAIR_EDGE_HIGH,
  PAIR_EDGE_WIDE, PAIR_GAP, PAIR_HIGH, PAIR_MARK, PAIR_STAND_TOP, PAIR_STAND_WIDE, PAIR_TOP,
  PAIR_WIDE, SIGN_ASK_TYPE, SIGN_BAR_SIDE, SIGN_BESIDE_GAP, SIGN_FINISH_TOP, SIGN_FOOT, SIGN_GAP,
  SIGN_GOOD_PAD, SIGN_GOOD_TYPE, SIGN_HELP_SIDE, SIGN_HINT_TYPE, SIGN_LEAD_GAP, SIGN_LEAD_TYPE,
  SIGN_MARK, SIGN_OR_AIR, SIGN_OR_TYPE, SIGN_TITLE_TYPE, SIGN_TOP, SIGN_WAYS_GAP, TOP_BAR,
  WORD_HIGH,
} from './Sizes';

/** How near a picture has drawn by the time the next one takes its place. */
const NEAR: number = 1.06;

/** The mark in a square of [box]. Its own file leaves the room round it. */
@ComponentV2
struct DoorMark {
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param box: number;
  @Param says: string = '';

  build() {
    Stack() {
      Art({
        url: this.seen.server + '/mark.svg',
        wide: this.box,
        high: this.box,
        pictures: this.pictures,
      })
        .accessibilityLevel(SKIP_ALL)
    }
    .width(this.box)
    .height(this.box)
    .accessibilityGroup(this.says.length > 0)
    .accessibilityText(this.says)
    .accessibilityLevel(this.says.length > 0 ? 'yes' : SKIP_ALL)
  }
}

/** A title's picture behind the first page, drawn a little nearer all the while it stands. */
@ComponentV2
struct DoorPicture {
  @Require @Param title: TitleDetail;
  @Require @Param pictures: Pictures;
  @Require @Param here: boolean;
  @Require @Param wide: number;
  @Require @Param high: number;

  @Local grown: number = 1;

  aboutToAppear(): void {
    this.stand();
  }

  @Monitor('here')
  stand(): void {
    if (!this.here) {
      return;
    }
    this.grown = 1;
    this.getUIContext().animateTo({ duration: FIRST_STANDS_MS, curve: Curve.Linear }, () => {
      this.grown = NEAR;
    });
  }

  private url(): string | null {
    const images = this.title.images;
    const widthPx = this.getUIContext().vp2px(this.wide);
    return this.wide > this.high
      ? wide(images, widthPx)
      : bare(images, widthPx) ?? tall(images, widthPx) ?? wide(images, widthPx);
  }

  build() {
    Stack() {
      Stack() {
        Art({ url: this.url(), wide: this.wide, high: this.high, pictures: this.pictures })
      }
      .width('100%')
      .height('100%')
      .scale({ x: this.grown, y: this.grown })
    }
    .width('100%')
    .height('100%')
    .clip(true)
    .opacity(this.here ? 1 : 0)
    .animation({ duration: FIRST_TURNS_MS })
  }
}

/** One of today's titles over its picture: what it is, and its own lettering or its name. */
@ComponentV2
struct DoorTitle {
  @Require @Param seen: Seen;
  @Require @Param title: TitleDetail;
  @Require @Param pictures: Pictures;

  @Local lettering: PixelMap | null = null;
  /** The size it is drawn at: as large as its box holds, and standing on the foot of it. */
  @Local letteringWide: number = FIRST_LOGO_WIDE;
  @Local letteringHigh: number = FIRST_LOGO_HIGH;
  private reading: Stop | null = null;
  private letteringDrop: (() => void) | null = null;
  private alive: boolean = false;

  aboutToAppear(): void {
    this.alive = true;
    const url = logo(this.title.images);
    if (url === null || url.length === 0) {
      return;
    }
    const context = this.getUIContext();
    let settled = false;
    const stop = this.pictures.fetch({
      url: url,
      wide: context.vp2px(FIRST_LOGO_WIDE),
      high: context.vp2px(FIRST_LOGO_HIGH),
      pixels: false,
    }, (picture: Picture): void => {
      settled = true;
      this.reading = null;
      if (picture.kind === 'painted') {
        const painted = picture as Painted;
        if (!this.alive) {
          if (painted.drop !== undefined) {
            painted.drop();
          }
          return;
        }
        if (this.letteringDrop !== null) {
          this.letteringDrop();
        }
        this.letteringDrop = painted.drop ?? null;
        this.lettering = painted.picture as PixelMap;
      }
    });
    if (!settled) {
      this.reading = stop;
    }
  }

  aboutToDisappear(): void {
    this.alive = false;
    this.reading?.stop();
    this.reading = null;
    this.lettering = null;
    if (this.letteringDrop !== null) {
      this.letteringDrop();
      this.letteringDrop = null;
    }
  }

  build() {
    Column({ space: FIRST_TITLE_GAP }) {
      Say({
        seen: this.seen, words: word(this.seen, 'door.trending'), type: FIRST_TRENDING_TYPE, ink: QUIET,
        weight: 700, sits: TextAlign.Center,
      })
      if (this.lettering !== null) {
        Stack({ alignContent: Alignment.Bottom }) {
          Image(this.lettering)
            .width(this.letteringWide)
            .height(this.letteringHigh)
            .objectFit(ImageFit.Contain)
            .draggable(false)
            .accessibilityLevel(SKIP_ALL)
            .onComplete((drawn) => {
              if (drawn !== undefined && drawn.width > 0 && drawn.height > 0) {
                const share = Math.min(FIRST_LOGO_WIDE / drawn.width, FIRST_LOGO_HIGH / drawn.height);
                this.letteringWide = drawn.width * share;
                this.letteringHigh = drawn.height * share;
              }
            })
        }
        .width(FIRST_LOGO_WIDE)
        .height(FIRST_LOGO_HIGH)
      } else {
        Say({
          seen: this.seen, words: this.title.name, type: FIRST_NAME_TYPE, weight: 800,
          sits: TextAlign.Center, most: 2,
        })
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Center)
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, 'door.trending') + ', ' + this.title.name)
  }
}

/**
 * The first page for someone who has not signed in (`target === 'start'`): today's titles, one
 * after another behind the words, and the two ways in. A server offers a visitor those titles only
 * when its owner has said it may; with none the page stands on its mark.
 */
@ComponentV2
export struct DoorScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Param screenWide: number = 0;
  @Param screenHigh: number = 0;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  /** Told that the way in was to join, so the page it opens starts there. */
  @Event joins: (joining: boolean) => void = () => {};

  @Local titles: TitleDetail[] = [];
  @Local at: number = 0;
  private turning: number = -1;
  private standing: boolean = true;

  aboutToAppear(): void {
    this.shell.ask('/v1/public/trending', (status: number, body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      const found = good(status) ? readPublicTitles(body)?.titles ?? [] : [];
      this.titles = found
        .filter((one: TitleDetail) => wide(one.images) !== null || tall(one.images) !== null)
        .slice(0, 6);
      if (this.titles.length > 1) {
        this.turning = setInterval(() => {
          this.at = (this.at + 1) % this.titles.length;
        }, FIRST_STANDS_MS);
      }
    });
  }

  aboutToDisappear(): void {
    this.standing = false;
    clearInterval(this.turning);
  }

  private enter(joining: boolean): void {
    this.joins(joining);
    this.shell.go(ADDRESS.SIGN_IN);
  }

  /** The picture in view, the one it took over from and the one that is next. */
  private near(index: number): boolean {
    const count = this.titles.length;
    return index === this.at || index === (this.at + 1) % count || index === (this.at + count - 1) % count;
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      if (this.titles.length > 0) {
        Stack() {
          ForEach(this.titles, (title: TitleDetail, index: number) => {
            if (this.near(index)) {
              DoorPicture({
                title: title,
                pictures: this.shell.pictures,
                here: index === this.at,
                wide: this.screenWide,
                high: this.screenHigh,
              })
            }
          }, (title: TitleDetail) => title.title)
          Stack()
            .width('100%')
            .height('100%')
            .linearGradient({
              angle: 180,
              colors: [
                [argb(BACK, 0.7), 0],
                [argb(BACK, 0), 0.2],
                [argb(BACK, 0), 0.38],
                [argb(BACK, 0.94), 0.7],
                [BACK, 1],
              ],
            })
        }
        .width('100%')
        .height('100%')
        .accessibilityLevel(SKIP_ALL)
      }

      Column() {
        Row() {
          DoorMark({ seen: this.seen, pictures: this.shell.pictures, box: FIRST_MARK, says: this.seen.brand })
          WordButton({
            seen: this.seen,
            label: word(this.seen, 'door.help'),
            side: FIRST_HELP_SIDE,
            go: () => this.shell.go(ADDRESS.HELP),
          })
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(FIRST_BAR_SIDE),
          end: LengthMetrics.vp(FIRST_BAR_SIDE),
          top: LengthMetrics.vp(FIRST_BAR_TOP),
        })
        .justifyContent(FlexAlign.SpaceBetween)
        .alignItems(VerticalAlign.Center)

        Stack({ alignContent: Alignment.Bottom }) {
          Scroll() {
            Column() {
              if (this.titles.length === 0) {
                DoorMark({ seen: this.seen, pictures: this.shell.pictures, box: FIRST_LARGE_MARK })
                Stack().height(FIRST_MARK_GAP)
              } else {
                Stack() {
                  ForEach([this.titles[this.at]], (title: TitleDetail) => {
                    DoorTitle({ seen: this.seen, title: title, pictures: this.shell.pictures })
                      .transition(TransitionEffect.OPACITY.animation({ duration: FIRST_TURNS_MS }))
                  }, (title: TitleDetail) => title.title)
                }
                .width('100%')
                this.dots()
              }
              Say({
                seen: this.seen, words: together(word(this.seen, 'door.lead')), type: FIRST_LEAD_TYPE,
                weight: 500, sits: TextAlign.Center,
              })
              Column({ space: FIRST_PRESS_GAP }) {
                WideButton({
                  seen: this.seen, label: word(this.seen, 'door.join'), high: FIRST_PRESS_HIGH,
                  type: FIRST_PRESS_TYPE, fill: JOIN, go: () => this.enter(true),
                })
                WideButton({
                  seen: this.seen, label: word(this.seen, 'door.sign_in'), high: FIRST_PRESS_HIGH,
                  type: FIRST_PRESS_TYPE, fill: argb(INK, 0.16), go: () => this.enter(false),
                })
              }
              .width('100%')
              .margin({ top: FIRST_LEAD_FOOT })
            }
            .width('100%')
            .constraintSize({ maxWidth: FIRST_WIDE })
            .alignItems(HorizontalAlign.Center)
          }
          .width('100%')
          .constraintSize({ maxHeight: '100%' })
          .scrollBar(BarState.Off)
          .padding({
            start: LengthMetrics.vp(FIRST_SIDE),
            end: LengthMetrics.vp(FIRST_SIDE),
            bottom: LengthMetrics.vp(FIRST_FOOT),
          })
        }
        .width('100%')
        .layoutWeight(1)
      }
      .width('100%')
      .height('100%')
      .padding({ top: LengthMetrics.vp(this.topInset), bottom: LengthMetrics.vp(this.bottomInset) })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  dots() {
    Row({ space: FIRST_DOT }) {
      ForEach(this.titles, (title: TitleDetail, index: number) => {
        Stack()
          .width(FIRST_DOT)
          .height(FIRST_DOT)
          .borderRadius(FIRST_DOT / 2)
          .backgroundColor(argb(INK, index === this.at ? 1 : 0.35))
      }, (title: TitleDetail) => title.title)
    }
    .margin({ top: FIRST_DOTS_TOP, bottom: FIRST_DOTS_FOOT })
    .accessibilityLevel(SKIP_ALL)
  }
}

enum Way {
  PASSWORD,
  CODE,
  JOIN,
  RECOVER,
}

/**
 * Signing in with a password or a code sent by mail, joining, and choosing a new password
 * (`target === 'sign_in'`). The core signs people in and says how far it has got; joining and a new
 * password are asked for from here.
 */
@ComponentV2
export struct SignInScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  /** Opens the page on joining. */
  @Param joining: boolean = false;

  @Local way: Way = Way.PASSWORD;
  @Local email: string = '';
  @Local password: string = '';
  @Local firstName: string = '';
  @Local code: string = '';
  @Local fresh: string = '';
  /** The mail with the new password's code has been asked for. */
  @Local recovering: boolean = false;
  /** The mail with the code to sign in by has gone out. */
  @Local mailed: boolean = false;
  @Local working: boolean = false;
  @Local done: string = '';
  @Local wrong: string = '';
  /** Whole seconds until another code may be asked for. */
  @Local left: number = 0;

  /** How many notices had been said when the core was last asked, or -1. Only a later one is its answer. */
  private before: number = -1;
  private again: number = 0;
  private ticking: number = -1;
  /** Where the last visit got to is not news to this one. */
  private known: AccountStepView | null = null;
  /** Whether the page is still in view when a slow answer arrives. */
  private standing: boolean = true;

  aboutToAppear(): void {
    this.way = this.joining ? Way.JOIN : Way.PASSWORD;
    this.known = this.seen.account;
    this.shell.holdBack?.(() => {
      if (this.way === Way.PASSWORD) {
        return false;
      }
      this.turn(Way.PASSWORD);
      return true;
    });
  }

  aboutToDisappear(): void {
    this.standing = false;
    clearInterval(this.ticking);
    this.shell.holdBack?.(null);
  }

  @Monitor('seen')
  told(): void {
    const step = this.seen.account;
    const known = this.known;
    if (step !== null && (known === null || step.step !== known.step || step.state !== known.state
      || step.resend_in !== known.resend_in || step.expires_in !== known.expires_in)) {
      this.known = step;
      if (step.step === 'send_code' && step.state === 'done') {
        this.mailed = true;
        this.wait(step.resend_in ?? 0);
      }
    }
    if (this.before >= 0 && this.seen.notices > this.before) {
      const notice = this.seen.notice ?? '';
      const said = notice.length > 0 ? wordFor(this.seen, notice) : '';
      this.wrong = said.length > 0 ? said : (notice.length > 0 ? notice : word(this.seen, 'error.try_again'));
      this.before = -1;
    }
  }

  private wait(seconds: number): void {
    clearInterval(this.ticking);
    this.again = Date.now() + seconds * 1000;
    this.left = seconds;
    if (seconds > 0) {
      this.ticking = setInterval(() => {
        this.left = Math.max(0, Math.ceil((this.again - Date.now()) / 1000));
        if (this.left === 0) {
          clearInterval(this.ticking);
        }
      }, 250);
    }
  }

  private turn(to: Way): void {
    this.way = to;
    this.wrong = '';
    this.done = '';
    this.code = '';
    this.fresh = '';
    this.password = '';
    this.before = -1;
    this.recovering = false;
    this.mailed = false;
  }

  private address(): string {
    return this.email.trim();
  }

  private busy(): boolean {
    return this.working || this.seen.account?.state === 'sending';
  }

  private sent(): boolean {
    return this.way === Way.CODE && this.mailed;
  }

  private ready(): boolean {
    if (this.address().indexOf('@') < 0) {
      return false;
    }
    if (this.way === Way.PASSWORD) {
      return this.password.length > 0;
    }
    if (this.way === Way.CODE) {
      return !this.mailed || this.code.trim().length > 0;
    }
    if (this.way === Way.JOIN) {
      return this.password.length > 0 && this.firstName.trim().length > 0;
    }
    return !this.recovering || (this.code.trim().length > 0 && this.fresh.length > 0);
  }

  /** What is typed is as long as the server asks, counted by letters and not by halves of them. */
  private longEnough(typed: string): boolean {
    if (Array.from(typed).length >= (this.seen.limits?.password_min ?? 0)) {
      return true;
    }
    this.wrong = word(this.seen, 'error.password');
    return false;
  }

  private asked(): void {
    this.wrong = '';
    this.done = '';
    this.before = this.seen.notices;
  }

  private sendCode(): void {
    this.asked();
    this.shell.act(sendCodeAction(this.address()));
  }

  private post(path: string, body: ArrayBuffer, done: () => void): void {
    this.working = true;
    this.wrong = '';
    this.done = '';
    this.shell.send('POST', path, body, (status: number, reply: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.working = false;
      if (good(status)) {
        done();
      } else {
        this.wrong = refusal(this.seen, reply);
      }
    });
  }

  private submit(): void {
    if (this.busy() || !this.ready()) {
      return;
    }
    if (this.way === Way.PASSWORD) {
      this.asked();
      this.shell.act(signInAction(this.address(), this.password));
    } else if (this.way === Way.CODE) {
      if (this.mailed) {
        this.asked();
        this.shell.act(signInCodeAction(this.address(), this.code.trim()));
      } else {
        this.sendCode();
      }
    } else if (this.way === Way.JOIN) {
      if (this.longEnough(this.password)) {
        const body = encodeSignUp(this.address(), this.password, this.firstName.trim(), '');
        this.post('/v1/auth/signup', body, () => {
          this.turn(Way.PASSWORD);
          this.done = word(this.seen, 'signin.join_done');
        });
      }
    } else if (!this.recovering) {
      this.post('/v1/auth/recovery/start', encodeRecoveryStart(this.address()), () => {
        this.recovering = true;
      });
    } else if (this.longEnough(this.fresh)) {
      const chosen = this.fresh;
      this.post('/v1/auth/recovery/finish', encodeRecoveryFinish(this.address(), this.code.trim(), chosen), () => {
        this.turn(Way.PASSWORD);
        this.password = chosen;
      });
    }
  }

  private back(): void {
    if (this.way === Way.PASSWORD) {
      this.shell.back();
    } else {
      this.turn(Way.PASSWORD);
    }
  }

  private heading(): string {
    if (this.way === Way.JOIN) {
      return word(this.seen, 'signup.title');
    }
    if (this.way === Way.RECOVER) {
      return word(this.seen, 'recover.title');
    }
    return word(this.seen, 'door.sign_in');
  }

  private lead(): string {
    if (this.way === Way.JOIN) {
      return fill(word(this.seen, 'signup.lead'), 'brand', this.seen.brand);
    }
    if (this.way === Way.RECOVER && !this.recovering) {
      return word(this.seen, 'recover.lead');
    }
    if (this.sent() || this.recovering) {
      const given = this.seen.account?.expires_in ?? 0;
      const lives = given > 0 ? given : this.seen.limits?.code_valid_s ?? 0;
      const long = fill(word(this.seen, 'signin.code.sent'), 'n', this.seen.limits?.code_digits ?? 0);
      return fill(fill(long, 'email', this.address()), 'minutes', Math.max(1, Math.floor(lives / 60)));
    }
    return '';
  }

  private finish(): string {
    if (this.way === Way.PASSWORD) {
      return word(this.seen, 'door.sign_in');
    }
    if (this.way === Way.CODE) {
      return this.sent() ? word(this.seen, 'door.sign_in') : word(this.seen, 'signin.code.send');
    }
    if (this.way === Way.JOIN) {
      return word(this.seen, 'door.join');
    }
    return this.recovering ? word(this.seen, 'signin.reset_password') : word(this.seen, 'recover.send');
  }

  build() {
    Column() {
      this.bar()
      Scroll() {
        Column() {
          Column({ space: SIGN_GAP }) {
            Say({ seen: this.seen, words: this.heading(), type: SIGN_TITLE_TYPE, weight: 700 })
            if (this.lead().length > 0) {
              Say({ seen: this.seen, words: this.lead(), type: SIGN_LEAD_TYPE, ink: QUIET, gap: SIGN_LEAD_GAP })
            }
            if (this.done.length > 0) {
              Column() {
                Say({ seen: this.seen, words: this.done, type: SIGN_GOOD_TYPE, weight: 500 })
              }
              .width('100%')
              .padding(SIGN_GOOD_PAD)
              .backgroundColor(RAISED)
              .borderRadius(CORNER_CARD)
              .alignItems(HorizontalAlign.Start)
            }
            this.fields()
            FinishButton({
              seen: this.seen, label: this.finish(), on: this.ready(), working: this.busy(),
              go: () => this.submit(),
            })
              .margin({ top: SIGN_FINISH_TOP })
            this.ways()
          }
          .width('100%')
          .constraintSize({ maxWidth: FIRST_WIDE })
          .alignItems(HorizontalAlign.Start)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(FIRST_SIDE),
          end: LengthMetrics.vp(FIRST_SIDE),
          top: LengthMetrics.vp(SIGN_TOP),
          bottom: LengthMetrics.vp(SIGN_FOOT),
        })
        .alignItems(HorizontalAlign.Center)
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .align(Alignment.Top)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  bar() {
    Stack() {
      Row() {
        BackBox({ seen: this.seen, back: () => this.back() })
        WordButton({
          seen: this.seen,
          label: word(this.seen, 'door.help'),
          side: SIGN_HELP_SIDE,
          go: () => this.shell.go(ADDRESS.HELP),
        })
      }
      .width('100%')
      .justifyContent(FlexAlign.SpaceBetween)
      .alignItems(VerticalAlign.Center)
      DoorMark({ seen: this.seen, pictures: this.shell.pictures, box: SIGN_MARK })
    }
    .width('100%')
    .height(TOP_BAR)
    .padding({ start: LengthMetrics.vp(SIGN_BAR_SIDE), end: LengthMetrics.vp(SIGN_BAR_SIDE) })
  }

  @Builder
  fields() {
    if (this.way === Way.JOIN) {
      Typed({
        seen: this.seen, name: word(this.seen, 'profile.name'), text: this.firstName,
        fill: ContentType.PERSON_FIRST_NAME,
        change: (value: string) => {
          this.firstName = value;
        },
      })
    }
    if (!this.sent() && !this.recovering) {
      Typed({
        seen: this.seen, name: word(this.seen, 'signin.email'), text: this.email, kind: InputType.Email,
        fill: ContentType.USER_NAME,
        wrong: this.way === Way.JOIN ? '' : this.wrong,
        last: this.way === Way.CODE || this.way === Way.RECOVER,
        change: (value: string) => {
          this.email = value;
        },
        submit: () => this.submit(),
      })
    } else {
      Typed({
        seen: this.seen, name: word(this.seen, 'signin.code'), text: this.code, kind: InputType.Number,
        wrong: this.wrong, last: this.sent(),
        change: (value: string) => {
          this.code = value;
        },
        submit: () => this.submit(),
      })
    }
    if (this.way === Way.PASSWORD || this.way === Way.JOIN) {
      Typed({
        seen: this.seen, name: word(this.seen, 'signin.password'), text: this.password,
        fill: this.way === Way.JOIN ? ContentType.NEW_PASSWORD : ContentType.PASSWORD,
        show: word(this.seen, 'signin.password.show'), hide: word(this.seen, 'signin.password.hide'),
        wrong: this.wrong, last: true,
        change: (value: string) => {
          this.password = value;
        },
        submit: () => this.submit(),
      })
    }
    if (this.recovering) {
      Typed({
        seen: this.seen, name: word(this.seen, 'signin.new_password'), text: this.fresh,
        fill: ContentType.NEW_PASSWORD,
        show: word(this.seen, 'signin.password.show'), hide: word(this.seen, 'signin.password.hide'),
        wrong: this.wrong, last: true,
        change: (value: string) => {
          this.fresh = value;
        },
        submit: () => this.submit(),
      })
    }
    if ((this.way === Way.JOIN || this.recovering) && (this.seen.limits?.password_min ?? 0) > 0) {
      Say({
        seen: this.seen, words: fill(word(this.seen, 'signup.password.hint'), 'n', this.seen.limits?.password_min ?? 0),
        type: SIGN_HINT_TYPE, ink: QUIET,
      })
    }
    if (this.wrong.length > 0) {
      Wrong({ seen: this.seen, words: this.wrong })
    }
  }

  /** The other ways, under the main one. */
  @Builder
  ways() {
    Column({ space: SIGN_WAYS_GAP }) {
      if (this.way === Way.PASSWORD) {
        this.or()
        WideButton({
          seen: this.seen, label: word(this.seen, 'signin.use_code'), on: !this.busy(),
          go: () => this.turn(Way.CODE),
        })
        WordButton({
          seen: this.seen, label: word(this.seen, 'signin.forgot'), on: !this.busy(),
          go: () => this.turn(Way.RECOVER),
        })
        this.beside(fill(word(this.seen, 'signin.new_here'), 'brand', this.seen.brand),
          word(this.seen, 'door.join'), Way.JOIN)
      } else if (this.way === Way.CODE) {
        if (this.sent()) {
          this.resend()
        }
        this.or()
        WideButton({
          seen: this.seen, label: word(this.seen, 'signin.use_password'), on: !this.busy(),
          go: () => this.turn(Way.PASSWORD),
        })
      } else if (this.way === Way.JOIN) {
        this.beside(word(this.seen, 'signin.have_account'), word(this.seen, 'door.sign_in'), Way.PASSWORD)
      } else {
        WordButton({
          seen: this.seen, label: word(this.seen, 'recover.back'), on: !this.busy(),
          go: () => this.turn(Way.PASSWORD),
        })
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Center)
  }

  @Builder
  or() {
    Say({ seen: this.seen, words: word(this.seen, 'signin.or'), type: SIGN_OR_TYPE, ink: QUIET, weight: 500 })
      .margin({ top: SIGN_OR_AIR, bottom: SIGN_OR_AIR })
  }

  /** A question and the way it is answered beside it, or under it where the words are long. */
  @Builder
  beside(question: string, answer: string, to: Way) {
    Flex({
      wrap: FlexWrap.Wrap,
      justifyContent: FlexAlign.Center,
      alignItems: ItemAlign.Center,
      space: { main: LengthMetrics.vp(SIGN_BESIDE_GAP), cross: LengthMetrics.vp(0) },
    }) {
      Say({ seen: this.seen, words: question, type: SIGN_ASK_TYPE, ink: QUIET })
      WordButton({ seen: this.seen, label: answer, on: !this.busy(), go: () => this.turn(to) })
    }
    .width('100%')
  }

  /** Asking for another code, once the server will send one. */
  @Builder
  resend() {
    if (this.left > 0) {
      Row() {
        Say({
          seen: this.seen,
          words: fill(word(this.seen, 'signin.code.resend_in'), 'time',
            number(Math.floor(this.left / 60).toString() + ':' + (this.left % 60).toString().padStart(2, '0'))),
          type: SIGN_ASK_TYPE, ink: QUIET, weight: 500,
        })
      }
      .constraintSize({ minHeight: WORD_HIGH })
      .alignItems(VerticalAlign.Center)
    } else {
      WordButton({
        seen: this.seen, label: word(this.seen, 'signin.code.resend'), on: !this.busy(),
        go: () => this.sendCode(),
      })
    }
  }
}

/**
 * Letting a television in (`target === 'activate'`, from Settings and from the address it shows):
 * the code is typed here, or came with the address, and is said yes or no to.
 */
@ComponentV2
export struct ActivateScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local code: string = '';
  @Local yes: boolean = false;
  @Local no: boolean = false;
  @Local done: boolean = false;
  @Local wrong: string = '';
  private given: string = '';
  private standing: boolean = true;

  aboutToAppear(): void {
    this.given = (this.seen.route?.code ?? '').toUpperCase();
    this.code = this.given;
  }

  aboutToDisappear(): void {
    this.standing = false;
  }

  @Monitor('seen')
  routeChanged(): void {
    const next = (this.seen.route?.code ?? '').toUpperCase();
    if (next !== this.given) {
      this.given = next;
      this.code = next;
    }
  }

  private typed(): string {
    return this.code.trim().toUpperCase();
  }

  private decide(yes: boolean): void {
    if (this.typed().length === 0 || this.yes || this.no) {
      return;
    }
    this.yes = yes;
    this.no = !yes;
    this.wrong = '';
    const path = yes ? '/v1/auth/device/approve' : '/v1/auth/device/deny';
    this.shell.send('POST', path, encodeDeviceDecision(this.typed()), (status: number, reply: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.yes = false;
      this.no = false;
      if (!good(status)) {
        this.wrong = refusal(this.seen, reply);
      } else if (yes) {
        this.done = true;
      } else {
        this.shell.back();
      }
    });
  }

  build() {
    StepPage({ seen: this.seen, name: word(this.seen, 'settings.pair_tv'), back: () => this.shell.back() }) {
      this.page()
    }
  }

  @Builder
  page() {
    Column() {
      Column({ space: PAIR_GAP }) {
        this.television()
        if (this.done) {
          Say({ seen: this.seen, words: word(this.seen, 'common.done'), type: PAIR_DONE_TYPE, weight: 700 })
          LightButton({ seen: this.seen, label: word(this.seen, 'common.back'), go: () => this.shell.back() })
        } else {
          Say({
            seen: this.seen, words: together(word(this.seen, 'signin.step2')), type: SIGN_LEAD_TYPE, ink: QUIET,
            sits: TextAlign.Center,
          })
          Typed({
            seen: this.seen, name: word(this.seen, 'signin.code'), text: this.code, wrong: this.wrong, last: true,
            change: (value: string) => {
              this.code = value.toUpperCase();
            },
            submit: () => this.decide(true),
          })
          if (this.wrong.length > 0) {
            Wrong({ seen: this.seen, words: this.wrong })
          }
          FinishButton({
            seen: this.seen, label: word(this.seen, 'common.done'), on: this.typed().length > 0 && !this.no,
            working: this.yes, go: () => this.decide(true),
          })
          WideButton({
            seen: this.seen, label: word(this.seen, 'common.cancel'), on: !this.yes && !this.no, edged: true,
            go: () => {
              if (this.typed().length === 0) {
                this.shell.back();
              } else {
                this.decide(false);
              }
            },
          })
        }
      }
      .width('100%')
      .constraintSize({ maxWidth: FIRST_WIDE })
      .alignItems(HorizontalAlign.Center)
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(FIRST_SIDE),
      end: LengthMetrics.vp(FIRST_SIDE),
      top: LengthMetrics.vp(PAIR_TOP),
    })
    .alignItems(HorizontalAlign.Center)
  }

  /** The television being let in: this service's mark on it, and a tick once it is. */
  @Builder
  television() {
    Column() {
      Stack() {
        // The line stands half in and half out of the screen's own edge.
        Stack()
          .width(PAIR_EDGE_WIDE)
          .height(PAIR_EDGE_HIGH)
          .border({ width: PAIR_EDGE, color: this.done ? ACCENT : INK })
          .borderRadius(PAIR_CORNER)
          .position({ x: (PAIR_WIDE - PAIR_EDGE_WIDE) / 2, y: (PAIR_HIGH - PAIR_EDGE_HIGH) / 2 })
        if (this.done) {
          Image(ICON_CHECK).width(PAIR_CHECK).height(PAIR_CHECK).fillColor(INK)
        } else {
          DoorMark({ seen: this.seen, pictures: this.shell.pictures, box: PAIR_MARK })
        }
      }
      .width(PAIR_WIDE)
      .height(PAIR_HIGH)
      Stack()
        .width(PAIR_STAND_WIDE)
        .height(PAIR_EDGE)
        .margin({ top: PAIR_STAND_TOP })
        .borderRadius(PAIR_EDGE / 2)
        .backgroundColor(this.done ? ACCENT : INK)
    }
    .accessibilityLevel(SKIP_ALL)
  }
}
