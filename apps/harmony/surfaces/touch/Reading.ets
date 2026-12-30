// An answer of the help with the ones like it, or a policy. A port of `help/Reading.kt` of the
// Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { HelpBlock, HelpLine, HelpLink, HelpRun, HelpSection } from '../../contract/contract';
import { good, readHelpArticle, readHelpPolicy } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { SKIP_ALL } from './Heard';
import { ICON_CARET_DOWN } from './Icons';
import { LineMark, OpenLine } from './Lines';
import { lineOf, Reason, Say, StepPage } from './Page';
import { argb, brandFont, CORNER_CARD, INK, RAISED } from './Theme';
import { number, sized, word } from './Words';
import {
  READ_ALIKE_FOOT, READ_ALIKE_GAP, READ_ALIKE_TOP, READ_CARET, READ_FOLD_HIGH, READ_FOLD_MS,
  READ_GAP, READ_LINE_GAP, READ_NAME_TYPE, READ_NOTE_GAP, READ_NOTE_PAD, READ_NOTE_TYPE,
  READ_NUMBER_WIDE, READ_PAD, READ_PART_GAP, READ_REASON_AIR, READ_STEP_BESIDE, READ_STEP_GAP,
  READ_TYPE, READ_WAIT, READ_WAIT_HIGH,
} from './Sizes';

/** The address, asking for the interface's own language. */
export function inLanguage(path: string, language: string): string {
  if (language.length === 0) {
    return path;
  }
  return path + (path.indexOf('?') < 0 ? '?' : '&') + 'lang=' + encodeURIComponent(language);
}

/** Only an address on the web, or of a mailbox, is a way out of the app. One inside the help is words. */
export function wayOut(link: string | undefined): string {
  if (link === undefined) {
    return '';
  }
  return link.startsWith('https://') || link.startsWith('mailto:') ? link : '';
}

/** One line of an answer, its bold words bold and its ways out of the app underlined. */
@ComponentV2
struct Words {
  @Require @Param seen: Seen;
  @Require @Param shell: Shell;
  @Require @Param line: HelpLine;
  @Param type: number = READ_TYPE;
  @Param bold: boolean = false;

  build() {
    Text() {
      ForEach(this.line.runs, (run: HelpRun) => {
        if (wayOut(run.link).length > 0) {
          Span(run.text)
            .fontFamily(brandFont(this.seen, this.bold || run.bold === true ? 700 : 400))
            .fontWeight(this.bold || run.bold === true ? FontWeight.Bold : FontWeight.Normal)
            .fontColor(INK)
            .decoration({ type: TextDecorationType.Underline, color: INK })
            .onClick(() => this.shell.sharing.open?.(wayOut(run.link)))
        } else {
          Span(run.text)
            .fontFamily(brandFont(this.seen, this.bold || run.bold === true ? 700 : 400))
            .fontWeight(this.bold || run.bold === true ? FontWeight.Bold : FontWeight.Normal)
        }
      }, (run: HelpRun, at: number) => at.toString() + run.text)
    }
    .fontFamily(brandFont(this.seen, this.bold ? 700 : 400))
    .fontSize(sized(this.seen, this.type))
    .fontColor(argb(INK, this.bold ? 1 : 0.88))
    .lineHeight(lineOf(sized(this.seen, this.type)) + READ_LINE_GAP)
    .margin({ top: -READ_LINE_GAP / 2, bottom: -READ_LINE_GAP / 2 })
    .width('100%')
    .textAlign(TextAlign.Start)
  }
}

/** One part of it, under its own name. A folded part stands closed until its name is pressed. */
@ComponentV2
struct Part {
  @Require @Param seen: Seen;
  @Require @Param shell: Shell;
  @Require @Param section: HelpSection;

  @Local open: boolean = true;

  aboutToAppear(): void {
    this.open = this.section.folded !== true;
  }

  private title(): string {
    return this.section.title ?? '';
  }

  build() {
    Column({ space: READ_PART_GAP }) {
      if (this.title().length > 0) {
        if (this.section.folded === true) {
          Row({ space: READ_PART_GAP }) {
            Column() {
              Say({ seen: this.seen, words: this.title(), type: READ_NAME_TYPE, weight: 700 })
            }
            .layoutWeight(1)
            .alignItems(HorizontalAlign.Start)
            Image(ICON_CARET_DOWN)
              .width(READ_CARET)
              .height(READ_CARET)
              .fillColor(INK)
              .rotate({ angle: this.open ? 180 : 0 })
              .animation({ duration: READ_FOLD_MS })
              .accessibilityLevel(SKIP_ALL)
          }
          .width('100%')
          .constraintSize({ minHeight: READ_FOLD_HIGH })
          .alignItems(VerticalAlign.Center)
          .onClick(() => {
            this.open = !this.open;
          })
          .accessibilityGroup(true)
          .accessibilityText(this.title())
          .accessibilitySelected(this.open)
        } else {
          Say({ seen: this.seen, words: this.title(), type: READ_NAME_TYPE, weight: 700 })
        }
      }
      if (this.open) {
        ForEach(this.section.blocks, (block: HelpBlock) => {
          this.block(block)
        }, (block: HelpBlock, at: number) => at.toString())
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  /**
   * One block of it: a paragraph, a heading, steps, a list or a note. What a tool does stands in
   * the app's own pages; one this app has not got is left out, as the contract asks.
   */
  @Builder
  block(block: HelpBlock) {
    if (block.kind === 'steps' || block.kind === 'list') {
      Column({ space: READ_STEP_GAP }) {
        ForEach(block.lines ?? [], (line: HelpLine, at: number) => {
          Row({ space: READ_STEP_BESIDE }) {
            Row() {
              Say({ seen: this.seen, words: block.kind === 'steps' ? number(at + 1) : '•', type: READ_TYPE, weight: 700 })
            }
            .constraintSize({ minWidth: READ_NUMBER_WIDE })
            Column() {
              Words({ seen: this.seen, shell: this.shell, line: line })
            }
            .layoutWeight(1)
            .alignItems(HorizontalAlign.Start)
          }
          .width('100%')
          .alignItems(VerticalAlign.Top)
          .accessibilityGroup(true)
        }, (line: HelpLine, at: number) => at.toString())
      }
      .width('100%')
    } else if (block.kind === 'note') {
      Column({ space: READ_NOTE_GAP }) {
        ForEach(block.lines ?? [], (line: HelpLine) => {
          Words({ seen: this.seen, shell: this.shell, line: line, type: READ_NOTE_TYPE })
        }, (line: HelpLine, at: number) => at.toString())
      }
      .width('100%')
      .padding(READ_NOTE_PAD)
      .backgroundColor(RAISED)
      .borderRadius(CORNER_CARD)
      .alignItems(HorizontalAlign.Start)
    } else if (block.kind !== 'tool') {
      ForEach(block.lines ?? [], (line: HelpLine) => {
        Words({ seen: this.seen, shell: this.shell, line: line, bold: block.kind === 'heading' })
      }, (line: HelpLine, at: number) => at.toString())
    }
  }
}

/** Something of the service's to read through: an answer with the ones like it, or a policy. */
@ComponentV2
export struct Reading {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param name: string;
  @Require @Param address: string;
  @Param policy: boolean = false;
  @Event back: () => void = () => {};
  @Event open: (link: HelpLink) => void = () => {};

  @Local sections: HelpSection[] | null = null;
  @Local related: HelpLink[] = [];
  @Local refused: boolean = false;
  private loadedAddress: string = '';
  private loadedLanguage: string = '';
  private standing: boolean = true;

  aboutToAppear(): void {
    this.read();
  }

  aboutToDisappear(): void {
    this.standing = false;
  }

  @Monitor('address', 'seen')
  changed(): void {
    if (this.address !== this.loadedAddress || this.seen.language !== this.loadedLanguage) {
      this.sections = null;
      this.related = [];
      this.read();
    }
  }

  private read(): void {
    this.loadedAddress = this.address;
    this.loadedLanguage = this.seen.language;
    this.refused = false;
    this.shell.ask(inLanguage(this.address, this.seen.language), (status: number, body: ArrayBuffer): void => {
      if (!this.standing) {
        return;
      }
      if (!good(status)) {
        this.refused = true;
        return;
      }
      if (this.policy) {
        this.sections = readHelpPolicy(body)?.sections ?? null;
      } else {
        const found = readHelpArticle(body);
        this.sections = found?.sections ?? null;
        this.related = found?.related ?? [];
      }
      this.refused = this.sections === null;
    });
  }

  build() {
    StepPage({ seen: this.seen, name: this.name, back: () => this.back() }) {
      this.page()
    }
  }

  @Builder
  page() {
    if (this.refused) {
      Column() {
        Reason({
          seen: this.seen, title: word(this.seen, 'error.no_server'), action: word(this.seen, 'say.try_again'),
          go: () => this.read(),
        })
      }
      .width('100%')
      .padding({ top: READ_REASON_AIR, bottom: READ_REASON_AIR })
      .alignItems(HorizontalAlign.Center)
    } else {
      Column({ space: READ_GAP }) {
        if (this.sections === null) {
          Stack() {
            LoadingProgress().width(READ_WAIT).height(READ_WAIT).color(INK)
          }
          .width('100%')
          .height(READ_WAIT_HIGH)
          .accessibilityGroup(true)
          .accessibilityText(word(this.seen, 'say.loading'))
        }
        ForEach(this.sections ?? [], (section: HelpSection) => {
          Part({ seen: this.seen, shell: this.shell, section: section })
        }, (section: HelpSection, at: number) => at.toString())
        if (this.related.length > 0) {
          Column({ space: READ_ALIKE_GAP }) {
            ForEach(this.related, (link: HelpLink) => {
              OpenLine({
                seen: this.seen, mark: LineMark.PAGE, name: link.title, help: link.summary ?? '', card: true,
                go: () => this.open(link),
              })
            }, (link: HelpLink) => link.slug)
          }
          .width('100%')
          .padding({ top: LengthMetrics.vp(READ_ALIKE_TOP), bottom: LengthMetrics.vp(READ_ALIKE_FOOT) })
        }
      }
      .width('100%')
      .padding(READ_PAD)
      .alignItems(HorizontalAlign.Start)
    }
  }
}
