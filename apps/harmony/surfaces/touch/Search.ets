// Search recommendations come from `/v1/screens/search` in the server's own order and title, using
// the phone's landscape list. Results keep the poster grid. Only the current edit may display them.
import { LengthMetrics } from '@kit.ArkUI';
import { Screen, Tile } from '../../contract/contract';
import { good, readScreen, readSeason, readSuggestions } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { BarAtFoot, phoneBar } from './BottomBar';
import { Art } from './Pictures';
import { isSeries, tall, titleAddress, watchAddress, wide } from './Pick';
import { fill, lead, word } from './Words';
import { SKIP_ALL } from './Heard';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, CORNER_CHIP, INK, MUTED, PLATE,
  RAISED, round,
} from './Theme';
import { ICON_BACK, ICON_PLAY, ICON_SEARCH } from './Icons';
import {
  dedupeOrder, pickRecommendedIndex, recommendationTitle, recommendStatus,
  SEARCH_RECOMMENDATIONS_PATH, SearchRequests,
} from './SearchRequests';
import {
  BAR_BOX, BAR_BOX_EDGE, BAR_ICON, BAR_ROOM, BAR_WORD_GAP, GRID_ACROSS, GRID_BAR, GRID_BAR_GAP,
  GRID_EDGE_HIGH, GRID_TITLE_TYPE, HAIRLINE, ROW_NAME_TYPE, ROW_START, SEARCH_CHIP_GAP,
  SEARCH_CHIP_HIGH, SEARCH_CHIP_PAD, SEARCH_CHIP_TYPE, SEARCH_FIELD_TYPE, SEARCH_HEADING_BOTTOM,
  SEARCH_HEADING_HIGH, SEARCH_HEADING_TOP, SEARCH_ICON, SEARCH_ICON_GAP, SEARCH_PLAY_ICON,
  SEARCH_PLAY_RING, SEARCH_PLAY_STROKE, SEARCH_ROW_GAP, SEARCH_ROW_HIGH, SEARCH_THUMB_GAP,
  SEARCH_THUMB_WIDE, SEARCH_TITLE_TYPE, SETTLE_MS, TILE_GAP, TILE_RATIO, TITLE_CLOSE_GLYPH_TYPE,
} from './Sizes';

enum SearchState {
  Loading,
  Ready,
  Unavailable,
  Failed,
}

@ComponentV2
export struct SearchScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param screenWide: number;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;

  @Local typed: string = '';
  @Local results: Tile[] = [];
  @Local offered: Tile[] = [];
  @Local offeredTitle: string = '';
  @Local suggestions: string[] = [];
  @Local resultState: SearchState = SearchState.Loading;
  @Local offeredState: SearchState = SearchState.Loading;

  private settling: number = 0;
  private requests: SearchRequests = new SearchRequests();
  private suggestRequests: SearchRequests = new SearchRequests();
  private recommendations: SearchRequests = new SearchRequests();

  aboutToAppear(): void {
    this.loadOffered();
    this.loadSuggestions('');
  }

  aboutToDisappear(): void {
    this.stopSettling();
    this.requests.invalidate();
    this.suggestRequests.invalidate();
    this.recommendations.invalidate();
  }

  private loadSuggestions(query: string): void {
    this.suggestRequests.invalidate();
    const encoded = encodeURIComponent(query);
    this.suggestRequests.send(
      (path, reply) => this.ask(path, reply),
      '/v1/search/suggest?q=' + encoded,
      (status, body) => {
        this.suggestions = good(status) ? readSuggestions(body)?.items ?? [] : [];
      },
    );
  }

  private ask(path: string, reply: (status: number, body: ArrayBuffer) => void): void {
    this.shell.ask(path, reply);
  }

  private loadOffered(): void {
    this.recommendations.invalidate();
    this.offeredState = SearchState.Loading;
    this.offeredTitle = '';
    this.recommendations.send(
      (path, reply) => this.ask(path, reply),
      SEARCH_RECOMMENDATIONS_PATH,
      (status, body) => {
        const screen = good(status) ? readScreen(body) : null;
        const outcome = recommendStatus(status, screen !== null);
        if (outcome === 'unavailable') {
          this.offered = [];
          this.offeredTitle = '';
          this.offeredState = SearchState.Unavailable;
          return;
        }
        if (outcome !== 'ready' || screen === null) {
          this.offered = [];
          this.offeredTitle = '';
          this.offeredState = SearchState.Failed;
          return;
        }
        const ids: string[] = [];
        for (const section of screen.sections) {
          ids.push(section.id);
        }
        const pick = pickRecommendedIndex(ids);
        if (pick < 0) {
          this.offered = [];
          this.offeredTitle = '';
          this.offeredState = SearchState.Ready;
          return;
        }
        const section = screen.sections[pick];
        const raw = section.tiles ?? [];
        const keys: string[] = [];
        for (const tile of raw) {
          keys.push(tile.title);
        }
        const kept: Tile[] = [];
        for (const idx of dedupeOrder(keys)) {
          kept.push(raw[idx]);
        }
        this.offered = kept;
        this.offeredTitle = recommendationTitle(section.title, word(this.seen, 'search.recommended'));
        this.offeredState = SearchState.Ready;
      },
    );
  }

  private playRecommended(tile: Tile): void {
    if (!isSeries(tile)) {
      this.shell.go(watchAddress(tile.title));
      return;
    }
    const path = tile.title.replace(':', '/');
    this.shell.ask('/v1/titles/' + path + '/seasons/1', (status: number, body: ArrayBuffer): void => {
      let episode = 1;
      if (good(status)) {
        const read = readSeason(body);
        if (read !== null && read.episodes.length > 0) {
          episode = read.episodes[0].number;
        }
      }
      this.shell.go(watchAddress(tile.title) + '/1/' + episode.toString());
    });
  }

  private stopSettling(): void {
    if (this.settling !== 0) {
      clearTimeout(this.settling);
      this.settling = 0;
    }
  }

  private tilesOf(screen: Screen): Tile[] {
    const held: Tile[] = [];
    const seen = new Set<string>();
    for (const section of screen.sections) {
      for (const tile of section.tiles ?? []) {
        if (!seen.has(tile.title)) {
          seen.add(tile.title);
          held.push(tile);
        }
      }
    }
    return held;
  }

  private asked(text: string, submitted: boolean): void {
    this.stopSettling();
    this.requests.invalidate();
    this.suggestRequests.invalidate();
    this.typed = text;
    this.suggestions = [];
    this.results = [];
    const query = text.trim();
    if (query.length === 0) {
      this.loadSuggestions('');
      return;
    }
    this.resultState = SearchState.Loading;
    if (submitted) {
      this.query(query, false);
      return;
    }
    this.settling = setTimeout(() => {
      this.settling = 0;
      this.query(query, true);
    }, SETTLE_MS);
  }

  private query(query: string, suggest: boolean): void {
    const encoded = encodeURIComponent(query);
    const ask = (path: string, reply: (status: number, body: ArrayBuffer) => void): void => this.ask(path, reply);
    if (suggest) {
      this.loadSuggestions(query);
    }
    this.requests.send(ask, '/v1/search?q=' + encoded, (status, body) => {
      const screen = good(status) ? readScreen(body) : null;
      this.results = screen === null ? [] : this.tilesOf(screen);
      this.resultState = screen === null ? SearchState.Failed : SearchState.Ready;
    });
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        Row() {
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
          .onClick(() => this.shell.back())
          .focusable(true)
          .accessibilityGroup(true)
          .accessibilityText(word(this.seen, 'common.back'))

          Image(ICON_SEARCH)
            .width(SEARCH_ICON)
            .height(SEARCH_ICON)
            .fillColor(MUTED)
            .margin({ start: LengthMetrics.vp(BAR_WORD_GAP), end: LengthMetrics.vp(SEARCH_ICON_GAP) })
            .accessibilityLevel(SKIP_ALL)

          TextInput({ text: this.typed, placeholder: word(this.seen, 'nav.search') })
            .layoutWeight(1)
            .height('100%')
            .backgroundColor(argb(BACK, 0))
            .padding(0)
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(SEARCH_FIELD_TYPE)
            .fontColor(INK)
            .placeholderColor(MUTED)
            .placeholderFont({ size: SEARCH_FIELD_TYPE, family: brandFont(this.seen, 400) })
            .caretColor(INK)
            .enterKeyType(EnterKeyType.Search)
            .onChange((value: string) => {
              if (value !== this.typed) {
                this.asked(value, false);
              }
            })
            .onSubmit(() => this.asked(this.typed, true))

          if (this.typed.length > 0) {
            Stack() {
              Text('×')
                .fontFamily(brandFont(this.seen))
                .fontSize(TITLE_CLOSE_GLYPH_TYPE)
                .fontColor(INK)
                .accessibilityLevel(SKIP_ALL)
            }
            .width(BAR_BOX)
            .height(BAR_BOX)
            .onClick(() => this.asked('', false))
            .focusable(true)
            .accessibilityGroup(true)
            .accessibilityText(word(this.seen, 'say.delete'))
          }
        }
        .height(GRID_BAR)
        .width('100%')
        .backgroundColor(PLATE)
        .padding({ start: LengthMetrics.vp(BAR_BOX_EDGE), end: LengthMetrics.vp(BAR_BOX_EDGE) })
        .alignItems(VerticalAlign.Center)

        Stack()
          .width('100%')
          .height(HAIRLINE)
          .backgroundColor(argb(INK, 0.08))

        if (this.suggestions.length > 0) {
          this.suggestionChips()
        }

        if (this.typed.trim().length === 0) {
          if (this.offered.length > 0) {
            this.recommended()
          } else if (this.offeredState === SearchState.Loading || this.offeredState === SearchState.Failed) {
            this.status(this.offeredState, '', () => this.loadOffered())
          }
        } else {
          if (this.results.length > 0) {
            this.posters()
          } else {
            this.status(this.resultState, fill(word(this.seen, 'search.empty'), 'query', this.typed.trim()),
              () => this.asked(this.typed, true))
          }
        }
      }
      .width('100%')
      .height('100%')
      .padding({ top: LengthMetrics.vp(this.topInset) })
      .alignItems(HorizontalAlign.Start)

      BarAtFoot({
        items: phoneBar(this.shell, this.seen, 'search', (): void => {}),
        seen: this.seen,
        pictures: this.pictures,
        bottomInset: this.bottomInset,
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  suggestionChips() {
    List({ space: SEARCH_CHIP_GAP }) {
      Repeat<string>(this.suggestions)
        .each((held: RepeatItem<string>) => {
          ListItem() {
            Stack({ alignContent: Alignment.Center }) {
              Text(held.item)
                .fontFamily(brandFont(this.seen, 500))
                .fontSize(SEARCH_CHIP_TYPE)
                .fontWeight(FontWeight.Medium)
                .fontColor(INK)
                .maxLines(1)
            }
            .height(SEARCH_CHIP_HIGH)
            .padding({ start: LengthMetrics.vp(SEARCH_CHIP_PAD), end: LengthMetrics.vp(SEARCH_CHIP_PAD) })
            .backgroundColor(argb(INK, 0.08))
            .border({ width: HAIRLINE, color: argb(INK, 0.14) })
            .borderRadius(CORNER_CHIP)
            .onClick(() => this.asked(held.item, true))
            .accessibilityGroup(true)
          }
        })
        .key((item: string) => item)
        .virtualScroll()
    }
    .listDirection(Axis.Horizontal)
    .scrollBar(BarState.Off)
    .width('100%')
    .height(SEARCH_CHIP_HIGH)
    .contentStartOffset(ROW_START)
    .margin({ top: LengthMetrics.vp(ROW_START) })
  }

  @Builder
  status(state: SearchState, empty: string, retry: () => void) {
    Column({ space: GRID_BAR_GAP }) {
      if (state === SearchState.Loading) {
        LoadingProgress()
          .width(BAR_ICON)
          .height(BAR_ICON)
          .color(ACCENT)
          .accessibilityText(word(this.seen, 'say.loading'))
      } else {
        Text(state === SearchState.Failed ? word(this.seen, 'error.try_again') : empty)
          .textAlign(lead(this.seen, state === SearchState.Failed ? word(this.seen, 'error.try_again') : empty))
          .fontFamily(brandFont(this.seen))
          .fontSize(ROW_NAME_TYPE)
          .fontColor(MUTED)
          .width('100%')
        if (state === SearchState.Failed) {
          Button(word(this.seen, 'say.try_again'))
            .fontFamily(brandFont(this.seen))
            .backgroundColor(RAISED)
            .fontColor(INK)
            .onClick(retry)
        }
      }
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(ROW_START),
      end: LengthMetrics.vp(ROW_START),
      top: LengthMetrics.vp(GRID_EDGE_HIGH),
    })
    .alignItems(state === SearchState.Loading ? HorizontalAlign.Center : HorizontalAlign.Start)
  }

  @Builder
  recommended() {
    Stack({ alignContent: Alignment.Start }) {
      Text(this.offeredTitle.length > 0 ? this.offeredTitle : word(this.seen, 'search.recommended'))
        .textAlign(lead(this.seen, this.offeredTitle.length > 0 ? this.offeredTitle : word(this.seen, 'search.recommended')))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(GRID_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .width('100%')
    }
    .width('100%')
    .constraintSize({ minHeight: SEARCH_HEADING_HIGH })
    .padding({ start: LengthMetrics.vp(ROW_START), end: LengthMetrics.vp(ROW_START) })
    .margin({ top: LengthMetrics.vp(SEARCH_HEADING_TOP), bottom: LengthMetrics.vp(SEARCH_HEADING_BOTTOM) })

    List({ space: SEARCH_ROW_GAP }) {
      Repeat<Tile>(this.offered)
        .each((held: RepeatItem<Tile>) => {
          ListItem() {
            this.recommendation(held.item)
          }
        })
        .key((tile: Tile) => tile.title)
        .virtualScroll()
      ListItem() {
        Stack().height(BAR_ROOM)
      }
    }
    .width('100%')
    .layoutWeight(1)
    .scrollBar(BarState.Off)
    .padding({
      start: LengthMetrics.vp(ROW_START),
      end: LengthMetrics.vp(ROW_START),
    })
  }

  @Builder
  recommendation(tile: Tile) {
    Row() {
      Row({ space: SEARCH_THUMB_GAP }) {
        Stack() {
          Art({
            url: wide(tile.images, this.getUIContext().vp2px(SEARCH_THUMB_WIDE)) ??
              tall(tile.images, this.getUIContext().vp2px(SEARCH_THUMB_WIDE)),
            wide: SEARCH_THUMB_WIDE,
            high: SEARCH_ROW_HIGH,
            pictures: this.pictures,
          })
        }
        .width(SEARCH_THUMB_WIDE)
        .height(SEARCH_ROW_HIGH)
        .backgroundColor(RAISED)
        .borderRadius(CORNER_CARD)
        .clip(true)
        Text(tile.name)
          .textAlign(lead(this.seen, tile.name))
          .layoutWeight(1)
          .fontFamily(brandFont(this.seen, 600))
          .fontColor(INK)
          .fontSize(SEARCH_TITLE_TYPE)
          .fontWeight(FontWeight.Medium)
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
      }
      .layoutWeight(1)
      .height('100%')
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.shell.go(titleAddress(tile.title)))
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityText(tile.name)
      Stack() {
        Stack() {
          Image(ICON_PLAY)
            .width(SEARCH_PLAY_ICON)
            .height(SEARCH_PLAY_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(SEARCH_PLAY_RING)
        .height(SEARCH_PLAY_RING)
        .backgroundColor(argb(BLACK, 0.45))
        .border({ width: SEARCH_PLAY_STROKE, color: argb(INK, 0.85) })
        .borderRadius(round(CORNER_BUTTON, SEARCH_PLAY_RING))
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .onClick(() => this.playRecommended(tile))
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityText(word(this.seen, 'common.play') + ' ' + tile.name)
    }
    .width('100%')
    .height(SEARCH_ROW_HIGH)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  posters() {
    Grid() {
      Repeat<Tile>(this.results)
        .each((held: RepeatItem<Tile>) => {
          GridItem() {
            Stack() {
              Art({ url: tall(held.item.images, this.getUIContext().vp2px(this.cellWide())), wide: this.cellWide(), high: this.posterHigh(),
                pictures: this.pictures })
            }
            .width('100%')
            .height(this.posterHigh())
            .backgroundColor(RAISED)
            .borderRadius(CORNER_CARD)
            .clip(true)
            .onClick(() => this.shell.go(titleAddress(held.item.title)))
            .focusable(true)
            .accessibilityGroup(true)
            .accessibilityText(held.item.name)
          }
        })
        .key((tile: Tile) => tile.title)
        .virtualScroll()
    }
    .columnsTemplate(this.columns())
    .columnsGap(TILE_GAP)
    .rowsGap(TILE_GAP)
    .width('100%')
    .layoutWeight(1)
    .padding({
      start: LengthMetrics.vp(ROW_START),
      end: LengthMetrics.vp(ROW_START),
      top: LengthMetrics.vp(GRID_EDGE_HIGH),
      bottom: LengthMetrics.vp(BAR_ROOM),
    })
  }

  private columns(): string {
    const parts: string[] = [];
    for (let at = 0; at < GRID_ACROSS; at++) {
      parts.push('1fr');
    }
    return parts.join(' ');
  }

  private cellWide(): number {
    return (this.screenWide - ROW_START * 2 - TILE_GAP * (GRID_ACROSS - 1)) / GRID_ACROSS;
  }

  private posterHigh(): number {
    return Math.round(this.cellWide() / TILE_RATIO);
  }

}
