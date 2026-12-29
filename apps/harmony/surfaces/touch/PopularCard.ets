import { LengthMetrics } from '@kit.ArkUI';
// Card presentation for server-built New & Popular sections, matching the Android phone feed.
import { Tile, TitleDetail } from '../../contract/contract';
import { commandAction, listCommand, remindCommand } from '../../contract/effects';
import { good, readSeason } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { DetailStore } from './Details';
import { SKIP_ALL } from './Heard';
import { ICON_BELL, ICON_CHECK, ICON_PLAY, ICON_PLUS } from './Icons';
import { Art } from './Pictures';
import { isSeries, logo, titleAddress, watchAddress, wide } from './Pick';
import { fill, word } from './Words';
import {
  BADGE_EDGE, CARD_PAD, GRID_TITLE_TYPE, HAIRLINE, TITLE_AGE_PAD_SIDE, TITLE_AGE_PAD_TOP,
  TITLE_AGE_TYPE, TITLE_ART_RATIO, TITLE_BUTTON_WORD_GAP, TITLE_COMING_TYPE, TITLE_LOGO_HIGH,
  TITLE_LOGO_SHARE, TITLE_PLAY_HIGH, TITLE_PLAY_ICON, TITLE_SYNOPSIS_LINE, TITLE_SYNOPSIS_LINES,
  TITLE_SYNOPSIS_TYPE, WIDE_BUTTON_GAP, WIDE_BUTTON_TYPE,
} from './Sizes';
import { argb, BLACK, CORNER_BUTTON, CORNER_CARD, INK, MUTED, PLATE, RAISED, round } from './Theme';

@ComponentV2
export struct PopularCard {
  @Require @Param tile: Tile;
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param cardWidth: number;

  @Local detail: TitleDetail | null = null;
  @Local reminded: boolean = false;
  @Local saved: boolean = false;

  private store: DetailStore | null = null;

  aboutToAppear(): void {
    this.store = new DetailStore(this.shell);
    this.load();
  }

  @Monitor('tile')
  tileChanged(): void {
    if (this.detail?.title !== this.tile.title) {
      this.load();
    }
  }

  private load(): void {
    this.detail = null;
    this.reminded = false;
    this.saved = false;
    this.store?.settle(this.tile.title, (detail: TitleDetail) => {
      if (detail.title === this.tile.title) {
        this.detail = detail;
        this.reminded = detail.reminder_set === true;
        this.saved = detail.in_list === true;
      }
    });
  }

  private remind(): void {
    this.reminded = !this.reminded;
    this.shell.act(commandAction(remindCommand(this.tile.title, this.reminded)));
  }

  private toggleList(): void {
    this.saved = !this.saved;
    this.shell.act(commandAction(listCommand(this.tile.title, this.saved)));
  }

  private play(): void {
    if (!isSeries(this.tile)) {
      this.shell.go(watchAddress(this.tile.title));
      return;
    }
    const next = this.detail?.resume?.episode;
    if (next !== undefined) {
      this.shell.go(watchAddress(this.tile.title) + '/' + next.season.toString() + '/' + next.episode.toString());
      return;
    }
    const seasons = this.detail?.seasons;
    const first = seasons !== undefined && seasons.length > 0 ? seasons[0].number : 1;
    const path = this.tile.title.replace(':', '/');
    this.shell.ask('/v1/titles/' + path + '/seasons/' + first.toString(), (status: number, body: ArrayBuffer): void => {
      let episode = 1;
      if (good(status)) {
        const read = readSeason(body);
        if (read !== null && read.episodes.length > 0) {
          episode = read.episodes[0].number;
        }
      }
      this.shell.go(watchAddress(this.tile.title) + '/' + first.toString() + '/' + episode.toString());
    });
  }

  build() {
    Column() {
      Column() {
        Stack({ alignContent: Alignment.TopEnd }) {
          Art({
            url: wide(this.tile.images),
            wide: this.cardWidth,
            high: Math.round(this.cardWidth / TITLE_ART_RATIO),
            pictures: this.pictures,
          })
          if (this.detail?.age !== undefined) {
            Text(this.detail.age.label)
              .fontSize(TITLE_AGE_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .backgroundColor(argb(BLACK, 0.72))
              .border({ width: HAIRLINE, color: argb(INK, 0.45) })
              .borderRadius(round(CORNER_BUTTON, TITLE_PLAY_ICON))
              .padding({
                start: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
                end: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
                top: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
                bottom: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
              })
              .margin({ top: LengthMetrics.vp(BADGE_EDGE), end: LengthMetrics.vp(BADGE_EDGE) })
          }
        }
        .width('100%')
        .aspectRatio(TITLE_ART_RATIO)
        .backgroundColor(RAISED)

        Column({ space: TITLE_BUTTON_WORD_GAP }) {
          if (logo(this.tile.images) !== null) {
            Art({
              url: logo(this.tile.images),
              wide: Math.round((this.cardWidth - CARD_PAD * 2) * TITLE_LOGO_SHARE),
              high: TITLE_LOGO_HIGH,
              pictures: this.pictures,
            })
              .width((this.cardWidth - CARD_PAD * 2) * TITLE_LOGO_SHARE)
              .height(TITLE_LOGO_HIGH)
          } else {
            Text(this.tile.name)
              .fontSize(GRID_TITLE_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .maxLines(2)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .width('100%')
          }
          if (this.detail?.available_from !== undefined) {
            Text(fill(word(this.seen, 'gate.coming'), 'date', this.detail.available_from))
              .fontSize(TITLE_COMING_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .width('100%')
          }
          if (this.detail?.overview !== undefined && this.detail.overview.length > 0) {
            Text(this.detail.overview)
              .fontSize(TITLE_SYNOPSIS_TYPE)
              .lineHeight(TITLE_SYNOPSIS_LINE)
              .fontColor(MUTED)
              .maxLines(TITLE_SYNOPSIS_LINES)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .width('100%')
          }
        }
        .width('100%')
        .padding(CARD_PAD)
        .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      .onClick(() => this.shell.go(titleAddress(this.tile.title)))
      .focusable(true)
      .accessibilityGroup(true)

      if (this.detail !== null && this.detail.available_from !== undefined && this.seen.active !== null) {
        Row({ space: TITLE_BUTTON_WORD_GAP }) {
          Image(this.reminded ? ICON_CHECK : ICON_BELL)
            .width(TITLE_PLAY_ICON)
            .height(TITLE_PLAY_ICON)
            .fillColor(this.reminded ? INK : BLACK)
            .accessibilityLevel(SKIP_ALL)
          Text(word(this.seen, this.reminded ? 'remind.set' : 'remind.me'))
            .fontSize(WIDE_BUTTON_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.reminded ? INK : BLACK)
        }
        .height(TITLE_PLAY_HIGH)
        .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
        .backgroundColor(this.reminded ? RAISED : INK)
        .borderRadius(round(CORNER_BUTTON, TITLE_PLAY_HIGH))
        .margin({
          bottom: LengthMetrics.vp(CARD_PAD),
          start: LengthMetrics.vp(CARD_PAD),
          end: LengthMetrics.vp(CARD_PAD),
        })
        .alignItems(VerticalAlign.Center)
        .onClick(() => this.remind())
        .focusable(true)
        .accessibilityGroup(true)
      } else if (this.detail !== null && this.detail.available_from === undefined) {
        Row({ space: WIDE_BUTTON_GAP }) {
          Row({ space: TITLE_BUTTON_WORD_GAP }) {
            Image(ICON_PLAY)
              .width(TITLE_PLAY_ICON)
              .height(TITLE_PLAY_ICON)
              .fillColor(BLACK)
              .accessibilityLevel(SKIP_ALL)
            Text(word(this.seen, 'common.play'))
              .fontSize(WIDE_BUTTON_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(BLACK)
          }
          .height(TITLE_PLAY_HIGH)
          .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
          .backgroundColor(INK)
          .borderRadius(round(CORNER_BUTTON, TITLE_PLAY_HIGH))
          .alignItems(VerticalAlign.Center)
          .onClick(() => this.play())
          .focusable(true)
          .accessibilityGroup(true)

          if (this.seen.active !== null) {
            Row({ space: TITLE_BUTTON_WORD_GAP }) {
              Image(this.saved ? ICON_CHECK : ICON_PLUS)
                .width(TITLE_PLAY_ICON)
                .height(TITLE_PLAY_ICON)
                .fillColor(INK)
                .accessibilityLevel(SKIP_ALL)
              Text(word(this.seen, this.saved ? 'list.added' : 'list.add'))
                .fontSize(WIDE_BUTTON_TYPE)
                .fontWeight(FontWeight.Medium)
                .fontColor(INK)
            }
            .height(TITLE_PLAY_HIGH)
            .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
            .backgroundColor(RAISED)
            .borderRadius(round(CORNER_BUTTON, TITLE_PLAY_HIGH))
            .alignItems(VerticalAlign.Center)
            .onClick(() => this.toggleList())
            .focusable(true)
            .accessibilityGroup(true)
          }
        }
        .margin({
          bottom: LengthMetrics.vp(CARD_PAD),
          start: LengthMetrics.vp(CARD_PAD),
          end: LengthMetrics.vp(CARD_PAD),
        })
        .alignItems(VerticalAlign.Center)
      }
    }
    .width('100%')
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.14) })
    .borderRadius(CORNER_CARD)
    .clip(true)
    .alignItems(HorizontalAlign.Start)
  }
}
