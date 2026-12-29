// Search recommendations come from `/v1/screens/search` in the server's own order and title, using
// the phone's landscape list. Results keep the poster grid. Only the current edit may display them.
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, NavItem, Profile, Screen, Tile } from '../../contract/contract';
import { good, readScreen, readSeason, readSuggestions } from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { BarItem, BottomBar } from './BottomBar';
import { Art } from './Pictures';
import { Chip, ChipRow } from './Header';
import { isSeries, tall, titleAddress, watchAddress, wide } from './Pick';
import { fill, word } from './Words';
import { SKIP_ALL } from './Heard';
import { ACCENT, argb, BACK, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, INK, MUTED, RAISED, round } from './Theme';
import { ICON_BACK, ICON_CLIPS, ICON_HOME, ICON_PLAY, ICON_SEARCH, ICON_USER } from './Icons';
import {
  dedupeOrder, pickRecommendedIndex, recommendationTitle, recommendStatus,
  SEARCH_RECOMMENDATIONS_PATH, SearchRequests,
} from './SearchRequests';
import {
  BAR_BOX, BAR_ICON, BAR_LIFT, BAR_ROOM, EPISODE_ART_WIDE, EPISODE_RING, EPISODE_RING_EDGE,
  EPISODE_RING_ICON, GRID_ACROSS, GRID_BAR, GRID_BAR_GAP, GRID_EDGE_HIGH, GRID_TITLE_TYPE,
  ROW_NAME_TYPE, ROW_START, SETTLE_MS, TILE_GAP, TILE_RATIO, TITLE_ART_RATIO,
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

  @Local typed: string = '';
  @Local results: Tile[] = [];
  @Local offered: Tile[] = [];
  @Local offeredTitle: string = '';
  @Local suggestions: string[] = [];
  @Local resultState: SearchState = SearchState.Loading;
  @Local offeredState: SearchState = SearchState.Loading;

  private settling: number = 0;
  private requests: SearchRequests = new SearchRequests();
  private recommendations: SearchRequests = new SearchRequests();

  aboutToAppear(): void {
    this.loadOffered();
  }

  aboutToDisappear(): void {
    this.stopSettling();
    this.requests.invalidate();
    this.recommendations.invalidate();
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
    this.typed = text;
    this.suggestions = [];
    this.results = [];
    const query = text.trim();
    if (query.length === 0) {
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
      this.requests.send(ask, '/v1/search/suggest?q=' + encoded, (status, body) => {
        this.suggestions = good(status) ? readSuggestions(body)?.items ?? [] : [];
      });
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

          Search({ value: this.typed, placeholder: word(this.seen, 'nav.search') })
            .layoutWeight(1)
            .defaultFocus(true)
            .backgroundColor(RAISED)
            .borderRadius(CORNER_FIELD)
            .placeholderColor(MUTED)
            .fontColor(INK)
            .caretStyle({ color: INK })
            .onChange((value: string) => {
              if (value !== this.typed) {
                this.asked(value, false);
              }
            })
            .onSubmit((value: string) => this.asked(value, true))
        }
        .height(GRID_BAR)
        .width('100%')
        .padding({ end: LengthMetrics.vp(ROW_START) })
        .alignItems(VerticalAlign.Center)

        if (this.typed.trim().length === 0) {
          if (this.offered.length > 0) {
            this.recommended()
          } else if (this.offeredState === SearchState.Loading || this.offeredState === SearchState.Failed) {
            this.status(this.offeredState, '', () => this.loadOffered())
          }
        } else {
          if (this.suggestions.length > 0) {
            ChipRow({ seen: this.seen, chips: this.chips(), shown: 1 })
          }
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
      .alignItems(HorizontalAlign.Start)

      Row() {
        BottomBar({
          items: this.bar(),
          server: this.seen.server,
          pictures: this.pictures,
        })
      }
      .width('100%')
      .justifyContent(FlexAlign.Center)
      .position({ bottom: LengthMetrics.vp(BAR_LIFT), start: LengthMetrics.vp(0) })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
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
          .fontSize(ROW_NAME_TYPE)
          .fontColor(MUTED)
          .width('100%')
        if (state === SearchState.Failed) {
          Button(word(this.seen, 'say.try_again'))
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
    List({ space: GRID_BAR_GAP }) {
      ListItem() {
        Text(this.offeredTitle.length > 0 ? this.offeredTitle : word(this.seen, 'search.recommended'))
          .fontSize(GRID_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
      }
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
      top: LengthMetrics.vp(GRID_EDGE_HIGH),
    })
  }

  @Builder
  recommendation(tile: Tile) {
    Row({ space: GRID_BAR_GAP }) {
      Row({ space: GRID_BAR_GAP }) {
        Stack() {
          Art({ url: wide(tile.images) ?? tall(tile.images), wide: this.recThumbWide(), high: this.thumbnailHigh(),
            pictures: this.pictures })
        }
        .width(this.recThumbWide())
        .height(this.thumbnailHigh())
        .backgroundColor(RAISED)
        .borderRadius(CORNER_CARD)
        .clip(true)
        Text(tile.name)
          .layoutWeight(1)
          .fontColor(INK)
          .fontSize(ROW_NAME_TYPE)
          .fontWeight(FontWeight.Medium)
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
      }
      .layoutWeight(1)
      .onClick(() => this.shell.go(titleAddress(tile.title)))
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityText(tile.name)
      Stack() {
        Stack() {
          Image(ICON_PLAY)
            .width(EPISODE_RING_ICON)
            .height(EPISODE_RING_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(EPISODE_RING)
        .height(EPISODE_RING)
        .border({ width: EPISODE_RING_EDGE, color: argb(INK, 0.8) })
        .borderRadius(round(CORNER_BUTTON, EPISODE_RING))
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .onClick(() => this.playRecommended(tile))
      .focusable(true)
      .accessibilityGroup(true)
      .accessibilityText(word(this.seen, 'common.play') + ' ' + tile.name)
    }
    .width('100%')
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  posters() {
    Grid() {
      Repeat<Tile>(this.results)
        .each((held: RepeatItem<Tile>) => {
          GridItem() {
            Stack() {
              Art({ url: tall(held.item.images), wide: this.cellWide(), high: this.posterHigh(),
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

  private chips(): Chip[] {
    return this.suggestions.map((name: string) => new Chip(name, false, false, () => this.asked(name, true)));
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

  private recThumbWide(): number {
    const cell = this.cellWide();
    return cell < EPISODE_ART_WIDE ? cell : EPISODE_ART_WIDE;
  }

  private thumbnailHigh(): number {
    return Math.round(this.recThumbWide() / TITLE_ART_RATIO);
  }

  private posterHigh(): number {
    return Math.round(this.cellWide() / TILE_RATIO);
  }

  private person(): Profile | null {
    for (const profile of this.seen.profiles) {
      if (profile.id === this.seen.active) {
        return profile;
      }
    }
    return null;
  }

  private navOf(screen: string): NavItem | null {
    for (const item of this.seen.nav) {
      if (item.screen === screen) {
        return item;
      }
    }
    return null;
  }

  private navLabel(screen: string): string {
    const found = this.navOf(screen);
    return found === null ? '' : found.label;
  }

  private bar(): BarItem[] {
    const held: BarItem[] = [];
    const kids = this.person()?.kids === true;
    held.push(new BarItem(ICON_HOME, this.navLabel(kids ? 'kids' : 'home'), false, null, () => {
      this.shell.go(kids ? ADDRESS.KIDS : ADDRESS.HOME);
    }));
    const clips = this.navOf('clips');
    if (clips !== null) {
      held.push(new BarItem(ICON_CLIPS, clips.label, false, null, () => {
        this.shell.go(ADDRESS.CLIPS);
      }));
    }
    held.push(new BarItem(ICON_SEARCH, word(this.seen, 'nav.search'), true, null, () => {}));
    const mine = this.navOf('mine');
    if (mine !== null) {
      held.push(new BarItem(ICON_USER, mine.label, false, this.person(), () => {
        this.shell.go(ADDRESS.MINE);
      }));
    }
    return held;
  }
}
