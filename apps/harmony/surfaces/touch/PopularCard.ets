import { LengthMetrics } from '@kit.ArkUI';
// Card presentation for server-built New & Popular sections.
import { Tile, TitleDetail } from '../../contract/contract';
import { commandAction, remindCommand } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { DetailStore } from './Details';
import { Art } from './Pictures';
import { titleAddress, wide } from './Pick';
import { fill, word } from './Words';
import { CARD_PAD, GRID_TITLE_TYPE, ROW_NAME_TYPE, TITLE_ART_RATIO, TITLE_PLAY_HIGH, TITLE_SYNOPSIS_LINES, WIDE_BUTTON_GAP } from './Sizes';
import { ACCENT, CORNER_CARD, INK, MUTED, PLATE, RAISED } from './Theme';

@ComponentV2
export struct PopularCard {
  @Require @Param tile: Tile;
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param cardWidth: number;

  @Local detail: TitleDetail | null = null;
  @Local reminded: boolean = false;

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
    this.store?.settle(this.tile.title, (detail: TitleDetail) => {
      if (detail.title === this.tile.title) {
        this.detail = detail;
        this.reminded = detail.reminder_set === true;
      }
    });
  }

  private remind(): void {
    this.reminded = !this.reminded;
    this.shell.act(commandAction(remindCommand(this.tile.title, this.reminded)));
  }

  build() {
    Column() {
      Column({ space: WIDE_BUTTON_GAP }) {
        Art({ url: wide(this.tile.images), wide: this.cardWidth, high: this.cardWidth / TITLE_ART_RATIO,
          pictures: this.pictures })
          .width('100%')
          .aspectRatio(TITLE_ART_RATIO)

        Column({ space: WIDE_BUTTON_GAP }) {
          Text(this.tile.name)
            .fontSize(GRID_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .width('100%')
          if (this.detail?.available_from !== undefined) {
            Text(fill(word(this.seen, 'gate.coming'), 'date', this.detail.available_from))
              .fontSize(ROW_NAME_TYPE)
              .fontColor(INK)
              .width('100%')
          }
          if (this.detail?.overview !== undefined) {
            Text(this.detail.overview)
              .fontSize(ROW_NAME_TYPE)
              .fontColor(MUTED)
              .maxLines(TITLE_SYNOPSIS_LINES)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
              .width('100%')
          }
        }
        .width('100%')
        .padding(CARD_PAD)
      }
      .width('100%')
      .onClick(() => this.shell.go(titleAddress(this.tile.title)))
      .focusable(true)
      .accessibilityGroup(true)

      if (this.detail?.available_from !== undefined && this.seen.active !== null) {
        Button(word(this.seen, this.reminded ? 'remind.set' : 'remind.me'))
          .constraintSize({ minHeight: TITLE_PLAY_HIGH })
          .backgroundColor(this.reminded ? RAISED : ACCENT)
          .fontColor(INK)
          .margin({ bottom: CARD_PAD, start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
          .onClick(() => this.remind())
      }
    }
    .width('100%')
    .backgroundColor(PLATE)
    .borderRadius(CORNER_CARD)
    .clip(true)
    .alignItems(HorizontalAlign.Start)
  }
}
