// One title of New & Popular. A port of `NewPopularCard` in
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/NewPopular.kt`.
import { LengthMetrics } from '@kit.ArkUI';
import { Tile, TitleDetail } from '../../contract/contract';
import { commandAction, listCommand, remindCommand } from '../../contract/effects';
import { good, readSeason } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { AgeTicket } from './AgeTicket';
import { DetailStore } from './Details';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { ICON_BELL, ICON_CHECK, ICON_PLAY, ICON_PLUS } from './Icons';
import { SECOND_INK } from './Parts';
import { isSeries, logo, tall, titleAddress, watchAddress, wide } from './Pick';
import { Art } from './Pictures';
import {
  HAIRLINE, NEW_AGE_EDGE, NEW_AGE_TYPE, NEW_DAY_TYPE, NEW_FOOT, NEW_LINE_GAP, NEW_LOGO_HIGH,
  NEW_LOGO_WIDE, NEW_NAME_LINE, NEW_NAME_TYPE, NEW_PAD, NEW_PRESS_GAP, NEW_PRESS_HIGH,
  NEW_PRESS_ICON, NEW_PRESS_ICON_GAP, NEW_PRESS_PAD, NEW_PRESS_TOP, NEW_PRESS_TYPE,
  NEW_STORY_LINE, NEW_STORY_LINES, NEW_STORY_TYPE, NEW_WAIT_HIGH, TITLE_ART_RATIO,
} from './Sizes';
import { argb, BACK, brandFont, CORNER_BUTTON, CORNER_PANEL, INK, PLATE, RAISED, round } from './Theme';
import { dayWords, fill, lead, word } from './Words';

/**
 * A wide picture with its age, the title's name, the day it comes or its place today, what it is
 * about, and what can be done now. What can be done waits for the title's details, its room kept:
 * until they are here nobody knows whether it can be played yet.
 */
@ComponentV2
export struct PopularCard {
  @Require @Param tile: Tile;
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param cardWidth: number;
  /** The title's place in a chart, or 0 outside one. */
  @Param place: number = 0;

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

  /** The day it comes, or its place in the chart. */
  private line(): string {
    const day = this.detail?.available_from;
    if (day !== undefined) {
      const seasons = isSeries(this.tile) && (this.detail?.seasons?.length ?? 0) > 1;
      const coming = seasons ? word(this.seen, 'gate.seasons_coming') : word(this.seen, 'gate.coming');
      const date = dayWords(this.seen, day);
      return date.length === 0 ? '' : fill(coming, 'date', date);
    }
    if (this.place > 0) {
      const chart = isSeries(this.tile) ? word(this.seen, 'gate.ranked.series') : word(this.seen, 'gate.ranked.films');
      return fill(chart, 'rank', this.place);
    }
    return '';
  }

  private lettering(): string | null {
    return logo(this.detail?.images ?? this.tile.images) ?? logo(this.tile.images);
  }

  build() {
    Column() {
      Stack({ alignContent: Alignment.TopEnd }) {
        Art({
          url: wide(this.tile.images, this.getUIContext().vp2px(this.cardWidth)) ??
            tall(this.tile.images, this.getUIContext().vp2px(this.cardWidth)),
          wide: this.cardWidth,
          high: Math.round(this.cardWidth / TITLE_ART_RATIO),
          pictures: this.pictures,
        })
        if (this.detail?.age !== undefined) {
          AgeTicket({ mark: this.detail.age, em: NEW_AGE_TYPE })
            .margin({ top: LengthMetrics.vp(NEW_AGE_EDGE), end: LengthMetrics.vp(NEW_AGE_EDGE) })
        }
      }
      .width('100%')
      .aspectRatio(TITLE_ART_RATIO)
      .backgroundColor(PLATE)

      Column({ space: NEW_LINE_GAP }) {
        if (this.lettering() !== null) {
          Art({
            url: this.lettering(),
            wide: NEW_LOGO_WIDE,
            high: NEW_LOGO_HIGH,
            whole: true,
            pictures: this.pictures,
          })
            .width(NEW_LOGO_WIDE)
            .height(NEW_LOGO_HIGH)
        } else {
          Text(this.tile.name)
            .textAlign(lead(this.seen, this.tile.name))
            .fontFamily(brandFont(this.seen, 800))
            .fontSize(NEW_NAME_TYPE)
            .lineHeight(NEW_NAME_LINE)
            .fontWeight(FontWeight.Bolder)
            .fontColor(INK)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
        }
        if (this.line().length > 0) {
          Text(this.line())
            .textAlign(lead(this.seen, this.line()))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(NEW_DAY_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .width('100%')
        }
        if (this.detail?.overview !== undefined && this.detail.overview.length > 0) {
          Text(this.detail.overview)
            .textAlign(lead(this.seen, this.detail.overview))
            .fontFamily(brandFont(this.seen))
            .fontSize(NEW_STORY_TYPE)
            .lineHeight(NEW_STORY_LINE)
            .fontColor(SECOND_INK)
            .maxLines(NEW_STORY_LINES)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
        }
        Row({ space: NEW_PRESS_GAP }) {
          if (this.detail !== null && this.detail.available_from !== undefined) {
            if (this.seen.active !== null) {
              this.press(
                this.reminded ? ICON_CHECK : ICON_BELL,
                this.reminded ? word(this.seen, 'remind.set') : word(this.seen, 'remind.me'),
                !this.reminded,
                () => this.remind(),
              )
            }
          } else if (this.detail !== null) {
            this.press(ICON_PLAY, word(this.seen, 'common.play'), true, () => this.play())
            if (this.seen.active !== null) {
              this.press(
                this.saved ? ICON_CHECK : ICON_PLUS,
                this.saved ? word(this.seen, 'list.added') : word(this.seen, 'list.add'),
                false,
                () => this.toggleList(),
              )
            }
          }
        }
        .width('100%')
        .constraintSize({ minHeight: NEW_PRESS_HIGH })
        .margin({ top: NEW_PRESS_TOP })
        .alignItems(VerticalAlign.Center)
      }
      .width('100%')
      .padding({ left: NEW_PAD, right: NEW_PAD, top: NEW_PAD, bottom: NEW_FOOT })
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .backgroundColor(BACK)
    .border({ width: HAIRLINE, color: argb(INK, 0.28) })
    .borderRadius(CORNER_PANEL)
    .clip(true)
    .alignItems(HorizontalAlign.Start)
    .onClick(() => this.shell.go(titleAddress(this.tile.title)))
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(this.tile.name)
  }

  /** What can be done with a title: white for the first, the raised grey for the second. */
  @Builder
  press(icon: Resource, label: string, light: boolean, go: () => void) {
    Row({ space: NEW_PRESS_ICON_GAP }) {
      Image(icon)
        .width(NEW_PRESS_ICON)
        .height(NEW_PRESS_ICON)
        .fillColor(light ? BACK : INK)
        .accessibilityLevel(SKIP_ALL)
      Text(label)
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(NEW_PRESS_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(light ? BACK : INK)
        .maxLines(1)
    }
    .constraintSize({ minHeight: NEW_PRESS_HIGH })
    .padding({ left: NEW_PRESS_PAD, right: NEW_PRESS_PAD })
    .alignItems(VerticalAlign.Center)
    .backgroundColor(light ? INK : RAISED)
    .borderRadius(round(CORNER_BUTTON, NEW_PRESS_HIGH))
    .onClick(go)
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
    .accessibilityText(label)
  }
}

/** A card before the page arrives. */
@ComponentV2
export struct PopularWaiting {
  @Require @Param cardWidth: number;

  build() {
    Stack()
      .width(this.cardWidth)
      .height(Math.round(this.cardWidth / TITLE_ART_RATIO) + NEW_WAIT_HIGH)
      .backgroundColor(PLATE)
      .borderRadius(CORNER_PANEL)
      .accessibilityLevel(SKIP_ALL)
  }
}
