// Help (`ADDRESS.HELP`), open to every profile and to a visitor: a search over the answers, every
// topic with its own, the policies, a look at the network, and the way to a person. A port of
// `help/Help.kt` of the Android phone. What it opens stands over it, one page on another, and Back
// goes down them one at a time.
import { LengthMetrics } from '@kit.ArkUI';
import { HelpGroup, HelpHome, HelpLink, HelpPolicyLink, HelpTopic } from '../../contract/contract';
import { good, readHello, readHelpHome, readHelpResults } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_SEARCH } from './Icons';
import { GroupName, LineMark, OpenLine } from './Lines';
import { QUIET, RoundClose, Say, StepPage, together } from './Page';
import { Reach } from './Reach';
import { inLanguage, Reading } from './Reading';
import { argb, brandFont, CORNER_FIELD, INK, RAISED } from './Theme';
import { fill, sized, word } from './Words';
import {
  HELP_ASK_CROSS, HELP_ASK_FOOT, HELP_ASK_GAP, HELP_ASK_HIGH, HELP_ASK_ICON, HELP_ASK_MS,
  HELP_ASK_SIDE, HELP_ASK_TYPE, HELP_INTRO_FOOT, HELP_INTRO_TOP, HELP_INTRO_TYPE, HELP_LINE_GAP,
  HELP_QUIET_TYPE, HELP_SIDE, STACK_IN_MS, STACK_OUT_MS,
} from './Sizes';

/** A topic's answers, one group after another. */
export function answersOf(topic: HelpTopic): HelpLink[] {
  const held: HelpLink[] = [];
  topic.groups.forEach((group: HelpGroup) => group.articles.forEach((one: HelpLink) => held.push(one)));
  return held;
}

/** A page opened from the help, or from another page of it. */
class Opened {
  /** Where it is read from, or nothing for the look at the network. */
  readonly address: string;
  readonly name: string;
  readonly policy: boolean;

  constructor(address: string, name: string, policy: boolean) {
    this.address = address;
    this.name = name;
    this.policy = policy;
  }
}

@ComponentV2
export struct HelpScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local home: HelpHome | null = null;
  @Local refused: boolean = false;
  @Local mail: string = '';
  @Local asked: string = '';
  @Local found: HelpLink[] | null = null;
  @Local reading: Opened[] = [];

  private language: string = '';
  private waiting: number = -1;
  /** Which search was asked for last. Only its answer is shown. */
  private turn: number = 0;
  private standing: boolean = true;

  aboutToAppear(): void {
    this.read();
    this.shell.ask('/v1/hello', (status: number, body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.mail = good(status) ? readHello(body)?.brand.support_email ?? '' : '';
    });
    this.shell.holdBack?.(() => {
      if (this.reading.length === 0) {
        return false;
      }
      this.pop();
      return true;
    });
  }

  aboutToDisappear(): void {
    this.standing = false;
    clearTimeout(this.waiting);
    this.shell.holdBack?.(null);
  }

  @Monitor('seen')
  spoken(): void {
    if (this.seen.language !== this.language) {
      this.read();
    }
  }

  private read(): void {
    this.language = this.seen.language;
    this.refused = false;
    this.shell.ask(inLanguage('/v1/help', this.seen.language), (status: number, body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      this.home = good(status) ? readHelpHome(body) : null;
      this.refused = this.home === null;
    });
  }

  /** Not on every letter: the last one typed is the one meant. */
  private ask(typed: string): void {
    this.asked = typed;
    clearTimeout(this.waiting);
    this.turn += 1;
    const turn = this.turn;
    if (typed.trim().length === 0) {
      this.found = null;
      return;
    }
    this.waiting = setTimeout(() => {
      const path = inLanguage('/v1/help/search?q=' + encodeURIComponent(typed.trim()), this.seen.language);
      this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
        if (this.standing && turn === this.turn) {
          this.found = good(status) ? readHelpResults(body)?.articles ?? [] : [];
        }
      });
    }, HELP_ASK_MS);
  }

  private push(open: Opened): void {
    this.reading = this.reading.concat([open]);
  }

  private pop(): void {
    this.reading = this.reading.slice(0, -1);
  }

  private answer(link: HelpLink): void {
    this.push(new Opened('/v1/help/articles/' + encodeURIComponent(link.slug), link.title, false));
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Stack() {
        StepPage({ seen: this.seen, name: word(this.seen, 'help.title'), back: () => this.shell.back() }) {
          this.page()
        }
      }
      .width('100%')
      .height('100%')
      .accessibilityLevel(this.reading.length === 0 ? 'auto' : SKIP_ALL)

      ForEach(this.reading, (open: Opened, at: number) => {
        Stack() {
          if (open.address.length === 0) {
            Reach({ shell: this.shell, seen: this.seen, back: () => this.pop() })
          } else {
            Reading({
              shell: this.shell, seen: this.seen, name: open.name, address: open.address, policy: open.policy,
              back: () => this.pop(), open: (link: HelpLink) => this.answer(link),
            })
          }
        }
        .width('100%')
        .height('100%')
        // What lies under this page is not reached through it.
        .onClick(() => {})
        .accessibilityLevel(at === this.reading.length - 1 ? 'auto' : SKIP_ALL)
        .transition(TransitionEffect.asymmetric(
          TransitionEffect.translate({ x: this.seen.rtl ? '-100%' : '100%' })
            .animation({ duration: STACK_IN_MS, curve: Curve.LinearOutSlowIn }),
          TransitionEffect.translate({ x: this.seen.rtl ? '-100%' : '100%' })
            .animation({ duration: STACK_OUT_MS, curve: Curve.LinearOutSlowIn }),
        ))
      }, (open: Opened, at: number) => at.toString() + open.address)
    }
    .width('100%')
    .height('100%')
    .clip(true)
  }

  @Builder
  page() {
    Row() {
      Say({ seen: this.seen, words: together(word(this.seen, 'help.intro')), type: HELP_INTRO_TYPE, ink: QUIET })
    }
    .padding({
      start: LengthMetrics.vp(HELP_SIDE),
      end: LengthMetrics.vp(HELP_SIDE),
      top: LengthMetrics.vp(HELP_INTRO_TOP),
      bottom: LengthMetrics.vp(HELP_INTRO_FOOT),
    })
    if (this.home !== null) {
      this.search()
    }
    Column({ space: HELP_LINE_GAP }) {
      if (this.found !== null && this.asked.trim().length > 0) {
        this.answers(this.found)
        if (this.found.length === 0) {
          this.quiet(word(this.seen, 'error.not_found'))
        }
      } else {
        if (this.refused) {
          this.quiet(word(this.seen, 'help.off'))
        }
        ForEach(this.home?.topics ?? [], (topic: HelpTopic) => {
          GroupName({ seen: this.seen, words: topic.title })
          this.answers(answersOf(topic))
        }, (topic: HelpTopic) => topic.id)
        if ((this.home?.policies ?? []).length > 0) {
          GroupName({ seen: this.seen, words: word(this.seen, 'help.policies') })
        }
        ForEach(this.home?.policies ?? [], (policy: HelpPolicyLink) => {
          OpenLine({
            seen: this.seen, mark: LineMark.PAGE, name: policy.title,
            go: () => this.push(new Opened('/v1/help/policies/' + encodeURIComponent(policy.id), policy.title, true)),
          })
        }, (policy: HelpPolicyLink) => policy.id)
        GroupName({ seen: this.seen, words: word(this.seen, 'help.network') })
        OpenLine({
          seen: this.seen, mark: LineMark.MAST, name: word(this.seen, 'help.check'),
          go: () => this.push(new Opened('', '', false)),
        })
        this.contact()
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  answers(links: HelpLink[]) {
    ForEach(links, (link: HelpLink) => {
      OpenLine({
        seen: this.seen, mark: LineMark.PAGE, name: link.title, help: link.summary ?? '',
        go: () => this.answer(link),
      })
    }, (link: HelpLink) => link.slug)
  }

  @Builder
  contact() {
    GroupName({ seen: this.seen, words: word(this.seen, 'help.contact') })
    if (this.mail.length === 0) {
      Row() {
        Say({ seen: this.seen, words: word(this.seen, 'help.contact.none'), type: HELP_INTRO_TYPE, ink: QUIET })
      }
      .padding({ start: LengthMetrics.vp(HELP_SIDE), end: LengthMetrics.vp(HELP_SIDE) })
    } else {
      OpenLine({
        seen: this.seen, mark: LineMark.QUESTION, name: this.mail,
        help: fill(word(this.seen, 'help.contact.hint'), 'brand', this.seen.brand),
        go: () => this.shell.sharing.open?.('mailto:' + this.mail),
      })
    }
  }

  @Builder
  quiet(words: string) {
    Row() {
      Say({ seen: this.seen, words: words, type: HELP_QUIET_TYPE, ink: QUIET })
    }
    .padding(HELP_SIDE)
  }

  @Builder
  search() {
    Column() {
      Row({ space: HELP_ASK_GAP }) {
        Image(ICON_SEARCH)
          .width(HELP_ASK_ICON)
          .height(HELP_ASK_ICON)
          .fillColor(QUIET)
          .accessibilityLevel(SKIP_ALL)
        TextInput({ text: this.asked, placeholder: word(this.seen, 'nav.search') })
          .fontFamily(brandFont(this.seen))
          .fontSize(sized(this.seen, HELP_ASK_TYPE))
          .fontColor(INK)
          .placeholderColor(QUIET)
          .placeholderFont({ size: sized(this.seen, HELP_ASK_TYPE), family: brandFont(this.seen) })
          .caretColor(INK)
          .enterKeyType(EnterKeyType.Search)
          .layoutWeight(1)
          .height(HELP_ASK_HIGH)
          .padding(0)
          .backgroundColor(argb(INK, 0))
          .onChange((value: string) => {
            if (value !== this.asked) {
              this.ask(value);
            }
          })
          .accessibilityText(word(this.seen, 'nav.search'))
        if (this.asked.length > 0) {
          RoundClose({ says: word(this.seen, 'say.close'), disc: HELP_ASK_CROSS, go: () => this.ask('') })
        }
      }
      .width('100%')
      .height(HELP_ASK_HIGH)
      .padding({ start: LengthMetrics.vp(HELP_ASK_SIDE), end: LengthMetrics.vp(HELP_ASK_SIDE) })
      .backgroundColor(RAISED)
      .borderRadius(CORNER_FIELD)
      .alignItems(VerticalAlign.Center)
    }
    .padding({
      start: LengthMetrics.vp(HELP_SIDE),
      end: LengthMetrics.vp(HELP_SIDE),
      bottom: LengthMetrics.vp(HELP_ASK_FOOT),
    })
  }
}
