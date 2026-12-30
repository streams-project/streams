// Separate Get Help and Help Centre screen (`ADDRESS.HELP`) for touch devices.
//
// A port of `apps/android/surfaces/phone/src/main/kotlin/streams/phone/help/Help.kt`: live
// `/v1/ready` network check, `/v1/help` Help Centre articles and server policies when published,
// account/server/language diagnostics, Reload, Settings link for adult accounts, and Sign Out.
// Every length comes from `Sizes.ets` or `Theme.ets`, every word from `strings/*.json`, and every
// icon from `Icons.ets` (reusing already-drawn icons `ICON_BACK` and `ICON_INFO`).
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { LengthMetrics } from '@kit.ArkUI';
import {
  ADDRESS, Account, HelpArticle, HelpHome, HelpPolicy, HelpSection,
} from '../../contract/contract';
import { signOutAction } from '../../contract/effects';
import {
  good, readAccount, readHelpArticle, readHelpHome, readHelpPolicy,
} from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import { canManageAccount } from './Settings';
import { ICON_BACK, ICON_INFO } from './Icons';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { fill, word } from './Words';
import {
  brandFont, ACCENT, BACK, CORNER_BUTTON, CORNER_CARD, INK, JOIN, MUTED, PLATE, RAISED, round,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CARD_PAD, CHIP_PAD, NOTICE_BAR, NOTICE_BAR_EDGE, NOTICE_DATE_GAP,
  NOTICE_DATE_TYPE, NOTICE_LIST_PAD, NOTICE_NAME_TYPE, NOTICE_PAD_HIGH, NOTICE_PAD_SIDE,
  NOTICE_TITLE_TYPE, ROW_GAP, WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';

export interface HelpEntry {
  kind: string;
  slugOrId: string;
  title: string;
}

/** Flattens `HelpHome` popular articles, topic articles, and policies into a deduplicated list. */
export function helpEntries(home: HelpHome | null): HelpEntry[] {
  if (home === null) {
    return [];
  }
  const out: HelpEntry[] = [];
  const seenArticles: string[] = [];
  if (home.popular !== undefined) {
    for (const pop of home.popular) {
      out.push({ kind: 'article', slugOrId: pop.slug, title: pop.title });
      seenArticles.push(pop.slug);
    }
  }
  if (home.topics !== undefined) {
    for (const topic of home.topics) {
      if (topic.groups === undefined) {
        continue;
      }
      for (const group of topic.groups) {
        if (group.articles === undefined) {
          continue;
        }
        for (const art of group.articles) {
          if (seenArticles.indexOf(art.slug) < 0) {
            out.push({ kind: 'article', slugOrId: art.slug, title: art.title });
            seenArticles.push(art.slug);
          }
        }
      }
    }
  }
  if (home.policies !== undefined) {
    for (const pol of home.policies) {
      out.push({ kind: 'policy', slugOrId: pol.id, title: pol.title });
    }
  }
  return out;
}

/** Flattens `HelpSection[]` blocks into readable lines for the reader view. */
export function flattenHelpSections(sections: HelpSection[] | undefined): string[] {
  if (sections === undefined) {
    return [];
  }
  const out: string[] = [];
  for (const section of sections) {
    if (section.title !== undefined && section.title.length > 0) {
      out.push(section.title);
    }
    if (section.blocks === undefined) {
      continue;
    }
    for (const block of section.blocks) {
      if (block.lines === undefined) {
        continue;
      }
      for (let idx = 0; idx < block.lines.length; idx++) {
        const line = block.lines[idx];
        let text = '';
        if (line.runs !== undefined) {
          for (const run of line.runs) {
            text = text + run.text;
          }
        }
        if (text.length === 0) {
          continue;
        }
        if (block.kind === 'steps') {
          out.push((idx + 1).toString() + '. ' + text);
        } else if (block.kind === 'list') {
          out.push('• ' + text);
        } else {
          out.push(text);
        }
      }
    }
  }
  return out;
}

@ComponentV2
export struct HelpScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local account: Account | null = null;
  @Local helpHome: HelpHome | null = null;
  @Local helpLoading: boolean = true;
  @Local helpFailed: boolean = false;
  @Local checkingNetwork: boolean = false;
  @Local checkResult: string = '';
  @Local readerTitle: string = '';
  @Local readerLines: string[] = [];
  @Local askSignOut: boolean = false;

  aboutToAppear(): void {
    this.loadHelp();
    if (canManageAccount(this.seen)) {
      this.shell.ask('/v1/account', (status: number, body: ArrayBuffer): void => {
        if (good(status)) {
          this.account = readAccount(body);
        }
      });
    }
  }

  private signedIn(): boolean {
    return this.seen.profiles.length > 0;
  }

  private activeProfileName(): string {
    for (const person of this.seen.profiles) {
      if (person.id === this.seen.active) {
        return person.name;
      }
    }
    return this.seen.profiles.length > 0 ? this.seen.profiles[0].name : '';
  }

  private canOpenSettings(): boolean {
    return canManageAccount(this.seen);
  }

  private loadHelp(): void {
    this.helpLoading = true;
    this.helpFailed = false;
    const path = this.seen.language.length > 0
      ? '/v1/help?lang=' + encodeURIComponent(this.seen.language)
      : '/v1/help';
    this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
      this.helpLoading = false;
      if (!good(status)) {
        this.helpFailed = true;
        return;
      }
      const parsed = readHelpHome(body);
      if (parsed === null) {
        this.helpFailed = true;
        return;
      }
      this.helpHome = parsed;
    });
  }

  private openEntry(entry: HelpEntry): void {
    this.readerTitle = entry.title;
    this.readerLines = [];
    const query = this.seen.language.length > 0 ? '?lang=' + encodeURIComponent(this.seen.language) : '';
    const path = (entry.kind === 'article'
      ? '/v1/help/articles/' + encodeURIComponent(entry.slugOrId)
      : '/v1/help/policies/' + encodeURIComponent(entry.slugOrId)) + query;
    this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      if (entry.kind === 'article') {
        const art: HelpArticle | null = readHelpArticle(body);
        if (art !== null) {
          this.readerTitle = art.title;
          this.readerLines = flattenHelpSections(art.sections);
        }
      } else {
        const pol: HelpPolicy | null = readHelpPolicy(body);
        if (pol !== null) {
          this.readerTitle = pol.title;
          this.readerLines = flattenHelpSections(pol.sections);
        }
      }
    });
  }

  private checkNetwork(): void {
    if (this.checkingNetwork) {
      return;
    }
    this.checkingNetwork = true;
    const start = Date.now();
    this.shell.ask('/v1/ready', (status: number, _body: ArrayBuffer): void => {
      this.checkingNetwork = false;
      const elapsed = Math.max(1, Date.now() - start);
      if (good(status)) {
        const withBrand = fill(word(this.seen, 'help.check.ok'), 'brand', this.seen.brand);
        this.checkResult = fill(withBrand, 'ms', elapsed.toString());
      } else {
        this.checkResult = fill(word(this.seen, 'help.check.fail'), 'brand', this.seen.brand);
      }
    });
  }

  build() {
    Column() {
      this.bar()
      if (this.readerTitle.length > 0) {
        this.readerBody()
      } else {
        this.homeBody()
      }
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
          .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .onClick(() => {
        if (this.readerTitle.length > 0) {
          this.readerTitle = '';
          this.readerLines = [];
        } else {
          this.shell.back();
        }
      })
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'help.back'))

      Text(this.readerTitle.length > 0 ? this.readerTitle : word(this.seen, 'help.title'))
        .fontFamily(brandFont(this.seen, 700))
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
  readerBody() {
    Scroll() {
      Column({ space: ROW_GAP }) {
        ForEach(this.readerLines, (line: string, idx: number) => {
          Text(line)
            .fontFamily(brandFont(this.seen))
            .fontSize(NOTICE_NAME_TYPE)
            .fontColor(INK)
            .width('100%')
        }, (_line: string, idx: number) => idx.toString())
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
    .width('100%')
    .scrollBar(BarState.Off)
    .align(Alignment.TopStart)
  }

  @Builder
  homeBody() {
    Scroll() {
      Column({ space: WIDE_BUTTON_GAP }) {
        // Network diagnostics
        Column({ space: NOTICE_DATE_GAP }) {
          Row({ space: NOTICE_DATE_GAP }) {
            Image(ICON_INFO)
              .width(BAR_ICON)
              .height(BAR_ICON)
              .fillColor(ACCENT)
              .accessibilityLevel(SKIP_ALL)
            Text(word(this.seen, 'help.network'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(NOTICE_NAME_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
          }
          .alignItems(VerticalAlign.Center)

          if (this.seen.server.length > 0) {
            Text(word(this.seen, 'help.server') + ': ' + this.seen.server)
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
          }
          if (this.checkResult.length > 0) {
            Text(this.checkResult)
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(INK)
          }
          Row() {
            Text(this.checkingNetwork ? word(this.seen, 'say.loading') : word(this.seen, 'help.check'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WIDE_BUTTON_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
          }
          .width('100%')
          .height(WIDE_BUTTON_HIGH)
          .justifyContent(FlexAlign.Center)
          .alignItems(VerticalAlign.Center)
          .backgroundColor(ACCENT)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .onClick(() => this.checkNetwork())
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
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

        // Help Centre articles and server policies (`/v1/help`)
        Column({ space: NOTICE_DATE_GAP }) {
          Text(word(this.seen, 'help.centre'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(NOTICE_NAME_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)

          if (this.helpLoading) {
            LoadingProgress()
              .width(BAR_ICON)
              .height(BAR_ICON)
              .color(ACCENT)
              .accessibilityText(word(this.seen, 'say.loading'))
          } else if (this.helpFailed || helpEntries(this.helpHome).length === 0) {
            Text(word(this.seen, 'help.off'))
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
          } else {
            ForEach(helpEntries(this.helpHome), (entry: HelpEntry) => {
              Row() {
                Text(entry.title)
                  .fontFamily(brandFont(this.seen))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontColor(INK)
                  .maxLines(2)
                  .textOverflow({ overflow: TextOverflow.Ellipsis })
              }
              .width('100%')
              .padding({
                start: LengthMetrics.vp(CHIP_PAD),
                end: LengthMetrics.vp(CHIP_PAD),
                top: LengthMetrics.vp(NOTICE_PAD_HIGH),
                bottom: LengthMetrics.vp(NOTICE_PAD_HIGH),
              })
              .backgroundColor(RAISED)
              .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
              .onClick(() => this.openEntry(entry))
              .accessibilityGroup(true)
              .accessibilityLevel(READ_ANYWAY)
            }, (entry: HelpEntry) => entry.kind + ':' + entry.slugOrId)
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

        // Diagnostics summary
        Column({ space: NOTICE_DATE_GAP }) {
          Text(word(this.seen, 'help.device'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(NOTICE_NAME_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)

          if (this.seen.language.length > 0) {
            Text(word(this.seen, 'help.language') + ': ' + this.seen.language)
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
              .width('100%')
          }
          if (this.signedIn() && this.activeProfileName().length > 0) {
            Text(word(this.seen, 'help.profile_name') + ': ' + this.activeProfileName())
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
              .width('100%')
          }
          if (this.signedIn() && this.account !== null && this.account.email.length > 0) {
            Text(word(this.seen, 'help.account_email') + ': ' + this.account.email)
              .fontFamily(brandFont(this.seen))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
              .width('100%')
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

        if (this.canOpenSettings()) {
          Row() {
            Text(word(this.seen, 'help.settings'))
              .fontFamily(brandFont(this.seen, 700))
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
          .onClick(() => this.shell.go(ADDRESS.SETTINGS))
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }

        Row() {
          Text(fill(word(this.seen, 'help.reload'), 'brand', this.seen.brand))
            .fontFamily(brandFont(this.seen, 700))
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
        .onClick(() => this.shell.retry())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)

        if (this.signedIn()) {
          if (this.askSignOut) {
            Column({ space: NOTICE_DATE_GAP }) {
              Text(fill(word(this.seen, 'help.sign_out.hint'), 'brand', this.seen.brand))
                .fontFamily(brandFont(this.seen))
                .fontSize(NOTICE_NAME_TYPE)
                .fontColor(INK)
              Row({ space: ROW_GAP }) {
                Row() {
                  Text(word(this.seen, 'common.cancel'))
                    .fontFamily(brandFont(this.seen))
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
                  this.askSignOut = false;
                })
                Row() {
                  Text(word(this.seen, 'menu.sign_out'))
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
                .onClick(() => {
                  this.askSignOut = false;
                  this.shell.act(signOutAction(false));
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
              Text(word(this.seen, 'menu.sign_out'))
                .fontFamily(brandFont(this.seen, 700))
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
              this.askSignOut = true;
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
    .width('100%')
    .scrollBar(BarState.Off)
    .align(Alignment.TopStart)
  }
}
