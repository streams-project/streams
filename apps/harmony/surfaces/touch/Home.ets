// A main page (Home, Series, Films, a genre, `nav.mine`, search results): the pinned header, the
// billboard, the rows and the floating bar. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Home.kt`.
//
// "laid out and behaving as the reference's. The page behind the header takes the billboard's
// colour at the top and turns black as it scrolls; the chips slide away while the page scrolls down
// and come back as soon as it scrolls up" (`browse/Home.kt:85-89`).
//
// Exactly one row sits under the billboard on the first screen, the top bar does NOT hide on
// scroll, and a tile carries no words -- all three measured
// (`apps/harmony/surfaces/touch/README.md`).
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, NavItem, Profile, Screen, Section, Tile, TitleDetail } from '../../contract/contract';
// Every action this page raises is built on the TypeScript side of the seam. An object literal in
// ArkTS has to be typed by a named class or interface with no methods
// (`arkts-no-untyped-obj-literals`, 10605038), and the contract writes `Action` and `Command` as
// unions of anonymous shapes -- so no `.ets` file in this folder writes one.
import { commandAction, hideCommand, listCommand } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { ambientSides, colourGone, headerAlpha, parseHexRgb, pickHeroRgb, Rgb } from './Ambient';
import { Billboard } from './Billboard';
import { ProfileMenu } from './ProfileMenu';
import { litPart, NewLine, newLines, NewPart } from './NewLines';
import { NewPills } from './NewPills';
import { PageBar } from './Parts';
import { PopularCard, PopularWaiting } from './PopularCard';
import { BarAtFoot, phoneBar } from './BottomBar';
import { savedItems } from './Downloads';
import { Chip, ChipRow, TopBar } from './Header';
import { ICON_DOWNLOAD, ICON_ONWARD } from './Icons';
import { Depth, Page } from './Paging';
import { DetailStore } from './Details';
import { WaitingRows } from './Empty';
import { isRow, RowGrid, SectionRow } from './Rows';
import { genreAddress, isSeries, pageOfGenre, tabAddress, titleAddress, watchAddress } from './Pick';
import { rankOf } from './Tiles';
import { lead, number, word } from './Words';
import { SKIP_ALL } from './Heard';
import {
  ACCENT, argb, BACK, brandFont, CORNER_BUTTON, CORNER_CARD, FIRST_TINT, INK,
  MUTED, PLATE, RAISED, round,
} from './Theme';
import {
  AT_TOP_WITHIN, BAR_ROOM, BILLBOARD_GAP, CARD_PAD, CHIP_ROW, CHIPS_MS, COLOUR_GONE,
  DOWNLOAD_ROW_MAX, DOWNLOADS_CARD_COUNT_PAD_X, DOWNLOADS_CARD_COUNT_PAD_Y,
  DOWNLOADS_CARD_COUNT_TYPE, DOWNLOADS_CARD_EDGE, DOWNLOADS_CARD_GAP, DOWNLOADS_CARD_GAP_BELOW,
  DOWNLOADS_CARD_HELP_INDENT, DOWNLOADS_CARD_HELP_TYPE, DOWNLOADS_CARD_ICON,
  DOWNLOADS_CARD_ICON_GAP, DOWNLOADS_CARD_PAD_X, DOWNLOADS_CARD_PAD_Y, DOWNLOADS_CARD_TITLE_TYPE,
  GENRES_AIR, GENRES_EDGE, GENRES_EDGE_HOME, GENRES_LINE, GENRES_PAD, GENRES_TYPE, GENRES_WIDE,
  HAIRLINE, MINE_LIST_TOP, NEW_GAP, NEW_LIST_TOP, NEW_SECTION_TOP, NEW_SECTION_TYPE, NEW_WIDE,
  PILL_ROW, ROW_NAME_TYPE, ROW_SEE_ALL_ICON, ROW_START, TINT_HIGH, TINT_MS,
  TITLE_BODY_EDGE, TOP_BAR, WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';

/** The pages the chips offer, in the reference's order. `browse/Home.kt:82`. */
const CHIP_SCREENS: string[] = ['series', 'films', 'games', 'new'];

@ComponentV2
export struct Home {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param screenWide: number;
  @Require @Param screenHigh: number;
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Param hasDownloads: boolean = false;
  @Event openDownloads: () => void = () => {};

  /** Every section the page can reach: the answer's, plus every part read since. */
  @Local sections: Section[] = [];
  /**
   * The billboard's title, and the rows under it.
   *
   * Held rather than worked out inside `build()`, for two reasons. ArkUI calls `build()` on every
   * change and a method call in it would walk the sections each time; and a `@Param` cannot be
   * given the result of a method that answers `Tile | null`, because narrowing an `if` around a call
   * is not something the compiler can carry into the call below it.
   */
  @Local lead: Tile | null = null;
  @Local rowList: Section[] = [];
  /** The billboard's colour behind the top of the page. */
  @Local tintRgb: Rgb = parseHexRgb(FIRST_TINT);
  @Local ambientStart: string = ambientSides(parseHexRgb(FIRST_TINT))[0];
  @Local ambientEnd: string = ambientSides(parseHexRgb(FIRST_TINT))[1];
  @Local scrollY: number = 0;
  @Local washGone: number = 0;
  @Local chipsHidden: boolean = false;
  @Local atTop: boolean = true;
  @Local categories: boolean = false;
  @Local profileOpen: boolean = false;
  /** New & Popular: every section one after another, the section in view, and the pill last tapped. */
  @Local newLines: NewLine[] = [];
  @Local newLit: number = 0;
  @Local newTapped: number = -1;
  /** The row a name opened as a page, and the titles it had when it opened. */
  @Local gridOf: Section | null = null;
  @Local gridTiles: Tile[] = [];
  /** What the viewer just did to the lead title's list state, before the server has agreed. */
  @Local saved: boolean = false;
  @Local sawSaved: boolean = false;
  @Local detail: TitleDetail | null = null;

  private page: Page | null = null;
  private depth: Depth | null = null;
  private store: DetailStore | null = null;
  private routeKey: string = '';
  private pageSource: Screen | null = null;
  private scroller: Scroller = new Scroller();
  private firstShown: number = 0;

  aboutToAppear(): void {
    this.store = new DetailStore(this.shell);
    this.shell.holdBack?.(() => this.handleBack(), 'home');
    this.build_page();
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null, 'home');
  }

  private handleBack(): boolean {
    if (this.categories) {
      this.categories = false;
      return true;
    }
    if (this.gridOf !== null) {
      this.gridOf = null;
      return true;
    }
    return false;
  }

  @Monitor('seen')
  stepped(): void {
    const source = this.currentScreen();
    if (source !== this.pageSource || this.screenKey() !== this.routeKey) {
      this.build_page();
    }
  }

  private build_page(): void {
    const key = this.screenKey();
    if (key !== this.routeKey) {
      this.categories = false;
      this.profileOpen = false;
      this.gridOf = null;
      this.chipsHidden = false;
      if (this.routeKey.length > 0) {
        this.scroller.scrollToIndex(0);
      }
      this.newLit = 0;
      this.newTapped = -1;
    }
    this.routeKey = key;
    this.pageSource = this.currentScreen();
    const page = new Page(this.shell, this.pageSource);
    page.listen((sections: Section[]): void => {
      if (this.page === page) {
        this.sections = sections;
        this.split();
      }
    });
    this.page = page;
    this.depth = new Depth(this.shell);
    this.sections = page.sections();
    this.split();
    this.sawSaved = false;
    this.detail = null;
    const lead = this.lead;
    const store = this.store;
    if (lead !== null && store !== null) {
      store.immediate(lead.title, (detail: TitleDetail): void => {
        if (this.page === page && this.lead?.title === detail.title) {
          this.detail = detail;
        }
      });
    }
  }

  /** The hero and the rows, out of the sections, once per change rather than once per draw. */
  private split(): void {
    let lead: Tile | null = null;
    const rows: Section[] = [];
    for (const section of this.sections) {
      if (section.kind === 'hero') {
        const tiles = section.tiles;
        if (lead === null && tiles !== undefined && tiles.length > 0) {
          lead = tiles[0];
        }
      } else if (isRow(section)) {
        rows.push(section);
      }
    }
    this.lead = lead;
    this.rowList = rows;
    if (this.onPopular()) {
      this.newLines = newLines(rows.map((row: Section): NewPart => {
        return { id: row.id, titles: (row.tiles ?? []).map((tile: Tile): string => tile.title) };
      }));
    }
  }

  build() {
    Stack({ alignContent: Alignment.Top }) {
      Stack({ alignContent: Alignment.Top }) {
      // The billboard's colour behind the top of the page, held to the shared Android/iPhone
      // ambient wash: horizontal (start, end) + vertical fade to pure black + scroll fade-out.
      if (!this.onMine() && !this.onPopular() && this.washGone < 1) {
        Stack() {
          Stack()
            .width('100%')
            .height('100%')
            .linearGradient({
              angle: this.seen.rtl ? 270 : 90,
              colors: [[this.ambientStart, 0], [this.ambientEnd, 1]],
            })
            .animation({ duration: TINT_MS })
          Stack()
            .width('100%')
            .height('100%')
            .linearGradient({
              angle: 180,
              colors: [
                [argb(BACK, 0), 0],
                [argb(BACK, 0), 0.20],
                [argb(BACK, 0.26), 0.45],
                [argb(BACK, 0.60), 0.72],
                [BACK, 1],
              ],
            })
        }
        .width('100%')
        .height(this.topInset + TINT_HIGH)
        .opacity(1 - this.washGone)
        .hitTestBehavior(HitTestMode.None)
        .accessibilityLevel(SKIP_ALL)
      }

      // The reference "puts nothing else in an empty body, however long it stays empty"
      // (`browse/Home.kt:118-120`), so the placeholder rows are what an unarrived page shows, and
      // they go on showing.
      if (!this.hasScreen() && this.rowList.length === 0) {
        Column() {
          if (this.onPopular()) {
            Column({ space: NEW_GAP }) {
              PopularWaiting({ cardWidth: this.newWide() })
              PopularWaiting({ cardWidth: this.newWide() })
            }
            .padding({ top: NEW_LIST_TOP })
          } else {
            WaitingRows({ screenWide: this.screenWide })
          }
        }
        .width('100%')
        .alignItems(HorizontalAlign.Center)
        .padding({ top: this.headerRoom(), bottom: BAR_ROOM })
      }

      List({ scroller: this.scroller }) {
        if (this.lead !== null) {
          ListItem() {
            Billboard({
              tile: this.lead,
              seen: this.seen,
              pictures: this.pictures,
              screenWide: this.screenWide,
              screenHigh: this.screenHigh,
              saved: this.inList(),
              play: () => this.playLead(),
              list: () => this.listLead(),
              open: () => this.open(this.lead),
              tint: (sample: Uint8Array) => {
                const rgb = pickHeroRgb(sample);
                this.tintRgb = rgb;
                const sides = ambientSides(rgb);
                this.ambientStart = sides[0];
                this.ambientEnd = sides[1];
              },
            })
          }
          ListItem() {
            Stack().height(BILLBOARD_GAP)
          }
        }
        if (this.onMine()) {
          if (this.hasDownloads) {
            ListItem() {
              this.downloadsCard()
            }
          } else {
            ListItem() {
              Stack().height(TITLE_BODY_EDGE)
            }
          }
        }
        if (this.onPopular()) {
          Repeat<NewLine>(this.newLines)
            .each((held: RepeatItem<NewLine>) => {
              ListItem() {
                this.newLine(held.item);
              }
              .padding({ top: held.index === 0 ? NEW_LIST_TOP : 0, bottom: NEW_GAP })
            })
            .key((line: NewLine) => line.key)
            .virtualScroll()
        } else {
          Repeat<Section>(this.rowList)
            .each((held: RepeatItem<Section>) => {
              ListItem() {
                this.aRow(held.item);
              }
            })
            .key((section: Section, index: number) => section.id)
          // ArkUI's per-kind reuse pool is `.templateId()` plus a `.template()` per kind, which is
          // what Compose's `contentType` gives `browse/Home.kt:202-208`. It is deliberately NOT
          // wired here: all four row kinds build the same component, so four templates would be
          // four copies of one line, and whether separate pools are worth anything is a question
          // about fling cost on a device nobody has. It is an open item in the note, with the
          // measurement that would settle it.
            .virtualScroll()
        }
        if ((this.onMine() || this.onPopular()) && this.hasScreen() && this.rowList.length === 0) {
          ListItem() {
            Column({ space: WIDE_BUTTON_GAP }) {
              Text(this.onMine() ? word(this.seen, 'mine.empty') : word(this.seen, 'error.not_found'))
                .textAlign(lead(this.seen, this.onMine() ? word(this.seen, 'mine.empty') : word(this.seen, 'error.not_found')))
                .fontFamily(brandFont(this.seen))
                .fontSize(ROW_NAME_TYPE)
                .fontColor(MUTED)
                .width('100%')
              if (this.onMine()) {
                Button(word(this.seen, 'nav.home'))
                  .fontFamily(brandFont(this.seen))
                  .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
                  .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                  .backgroundColor(RAISED)
                  .fontColor(INK)
                  .fontSize(WIDE_BUTTON_TYPE)
                  .onClick(() => this.shell.go(this.isKids() ? ADDRESS.KIDS : ADDRESS.HOME))
              }
            }
            .width('100%')
            .padding(CARD_PAD)
            .backgroundColor(PLATE)
            .borderRadius(CORNER_CARD)
            .border({ width: HAIRLINE, color: argb(INK, 0.1) })
            .alignItems(HorizontalAlign.Start)
          }
          .padding({
            start: LengthMetrics.vp(ROW_START),
            end: LengthMetrics.vp(ROW_START),
            top: LengthMetrics.vp(ROW_START),
          })
        }
        // Room at the foot of the page for the floating bar. `browse/Home.kt:177` gets it from
        // `contentPadding`; `contentStartOffset` is verified on `List` (API 11) and a matching end
        // offset was not read off the reference, so this is one item of empty space, which is the
        // same picture and needs no attribute.
        ListItem() {
          Stack().height(BAR_ROOM)
        }
      }
      .width('100%')
      .height('100%')
      .scrollBar(BarState.Off)
      .contentStartOffset(this.headerRoom())
      .onDidScroll((y: number, state: ScrollState) => {
        this.travelled(y);
        if (this.onPopular()) {
          // What passes by on the way to a tapped pill's section lights nothing: that pill stays lit
          // until the viewer moves the list by hand.
          if (state === ScrollState.Scroll) {
            this.newTapped = -1;
          }
          this.lightPill();
        }
      })
      .onScrollIndex((start: number, end: number) => {
        const page = this.page;
        this.firstShown = start;
        if (this.onPopular()) {
          this.lightPill();
          page?.near(this.newLines.length, end);
        } else if (page !== null) {
          // The billboard and the gap under it are two items of the list, so the rows start two in.
          page.near(this.rowList.length + (this.lead === null ? (this.onMine() ? 1 : 0) : 2), end);
        }
      })

      // The pinned header: clear over the colour at the top, black once the page moves. It does NOT
      // hide on scroll -- measured (`surfaces/touch/README.md`).
      Column() {
        if (this.onPopular()) {
          PageBar({ seen: this.seen, name: this.pageName(), back: () => this.shell.back() })
          if (this.newSections().length > 0) {
            NewPills({
              seen: this.seen,
              sections: this.newSections(),
              lit: this.newId(this.newTapped >= 0 ? this.newTapped : this.newLit),
              open: (section: Section) => this.openPill(section),
            })
          }
        } else {
          TopBar({
            seen: this.seen,
            pictures: this.pictures,
            name: this.onMine() ? (this.person()?.name ?? this.pageName()) : this.pageName(),
            person: this.onMine() ? this.person() : null,
            back: !this.onHome() && !this.onMine(),
            hasBell: (this.onHome() || this.onMine()) && !this.isKids(),
            hasDownloads: (this.onHome() || this.onMine()) && this.hasDownloads,
            savedCount: savedItems(this.seen).length,
            goPerson: () => { this.profileOpen = true; },
            unread: this.seen.unreadNotifications,
            goBack: () => this.shell.back(),
            goDownloads: () => this.openDownloads(),
            goBell: () => this.shell.go(ADDRESS.NOTIFICATIONS),
          })
          if (!this.onMine()) {
            Stack({ alignContent: Alignment.Top }) {
              ChipRow({
                seen: this.seen,
                chips: this.chips(),
                shown: this.chipsHidden ? 0 : 1,
              })
            }
            .width('100%')
            .height(this.chipsHidden ? 0 : CHIP_ROW)
            .clip(true)
            .animation({ duration: CHIPS_MS })
          }
        }
      }
      .width('100%')
      .padding({ top: LengthMetrics.vp(this.topInset) })
      .backgroundColor(
        this.onMine() || this.onPopular() ? BACK : argb(BACK, headerAlpha(this.scrollY)),
      )
      .bindSheet(this.profileOpen, this.profileSheet(), {
        height: SheetSize.LARGE,
        backgroundColor: PLATE,
        onDisappear: () => { this.profileOpen = false; },
      })

      // The floating bar over a vertical black fade matching Android and iPhone.
      BarAtFoot({
        items: phoneBar(this.shell, this.seen, this.onMine() ? 'mine' : 'home', this.onHome() || this.onMine() ? (): void => this.scroller.scrollToIndex(0) : null),
        seen: this.seen,
        pictures: this.pictures,
        bottomInset: this.bottomInset,
      })
      }
      .width('100%')
      .height('100%')
      .accessibilityLevel(this.categories || this.gridOf !== null ? SKIP_ALL : 'auto')

      if (this.categories) {
        this.genreList()
      }

      if (this.gridOf !== null) {
        RowGrid({
          section: this.gridOf,
          tiles: this.gridTiles,
          seen: this.seen,
          pictures: this.pictures,
          depth: this.depth!,
          open: (tile: Tile) => this.open(tile),
          close: () => {
            this.gridOf = null;
          },
        })
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  downloadsCard() {
    Column() {
      Column({ space: DOWNLOADS_CARD_GAP }) {
        Row({ space: DOWNLOADS_CARD_ICON_GAP }) {
          Image(ICON_DOWNLOAD)
            .width(DOWNLOADS_CARD_ICON)
            .height(DOWNLOADS_CARD_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
          Text(word(this.seen, 'downloads.title'))
            .textAlign(lead(this.seen, word(this.seen, 'downloads.title')))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(DOWNLOADS_CARD_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .layoutWeight(1)
          if (savedItems(this.seen).length > 0) {
            Text(number(savedItems(this.seen).length))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(DOWNLOADS_CARD_COUNT_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .backgroundColor(ACCENT)
              .borderRadius(round(CORNER_BUTTON, DOWNLOADS_CARD_ICON))
              .padding({
                start: LengthMetrics.vp(DOWNLOADS_CARD_COUNT_PAD_X),
                end: LengthMetrics.vp(DOWNLOADS_CARD_COUNT_PAD_X),
                top: LengthMetrics.vp(DOWNLOADS_CARD_COUNT_PAD_Y),
                bottom: LengthMetrics.vp(DOWNLOADS_CARD_COUNT_PAD_Y),
              })
          }
          Image(ICON_ONWARD)
            .width(ROW_SEE_ALL_ICON)
            .height(ROW_SEE_ALL_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width('100%')
        .alignItems(VerticalAlign.Center)

        Text(word(this.seen, 'downloads.help'))
          .textAlign(lead(this.seen, word(this.seen, 'downloads.help')))
          .fontFamily(brandFont(this.seen, 400))
          .fontSize(DOWNLOADS_CARD_HELP_TYPE)
          .fontColor(MUTED)
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .padding({ start: LengthMetrics.vp(DOWNLOADS_CARD_HELP_INDENT) })
      }
      .constraintSize({ maxWidth: DOWNLOAD_ROW_MAX })
      .width('100%')
      .padding({
        start: LengthMetrics.vp(DOWNLOADS_CARD_PAD_X),
        end: LengthMetrics.vp(DOWNLOADS_CARD_PAD_X),
        top: LengthMetrics.vp(DOWNLOADS_CARD_PAD_Y),
        bottom: LengthMetrics.vp(DOWNLOADS_CARD_PAD_Y),
      })
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.14) })
      .borderRadius(CORNER_CARD)
      .alignItems(HorizontalAlign.Start)
      .onClick(() => this.openDownloads())
      .focusable(true)
      .accessibilityGroup(true)
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(DOWNLOADS_CARD_EDGE),
      end: LengthMetrics.vp(DOWNLOADS_CARD_EDGE),
      top: LengthMetrics.vp(MINE_LIST_TOP),
      bottom: LengthMetrics.vp(DOWNLOADS_CARD_GAP_BELOW),
    })
    .alignItems(HorizontalAlign.Center)
  }

  @Builder
  profileSheet() {
    ProfileMenu({
      shell: this.shell,
      seen: this.seen,
      pictures: this.pictures,
      topInset: this.topInset,
      bottomInset: this.bottomInset,
      close: () => { this.profileOpen = false; },
    })
  }

  @Builder
  aRow(section: Section) {
    SectionRow({
      section: section,
      seen: this.seen,
      pictures: this.pictures,
      depth: this.depth!,
      hasShare: this.onMine() && section.id === 'liked',
      open: (tile: Tile) => this.open(tile),
      openInfo: (tile: Tile) => this.shell.go(titleAddress(tile.title)),
      remove: (tile: Tile) => this.hide(tile),
      share: (tile: Tile) => this.shell.sharing.text(tile.name),
      openGrid: (held: Section, tiles: Tile[]) => {
        this.gridOf = held;
        this.gridTiles = tiles;
      },
    })
  }

  /**
   * The list of genres: a plate hung under the status bar, over the chips it was opened from
   * (captures 161107 and 161129). A press beside it shuts it. `browse/Genres.kt`.
   */
  @Builder
  genreList() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column()
        .width('100%')
        .height('100%')
        .onClick(() => {
          this.categories = false;
        })
        .accessibilityText(word(this.seen, 'say.close'))
      List() {
        Repeat<NavItem>(this.genres())
          .each((held: RepeatItem<NavItem>) => {
            ListItem() {
              Text(this.genreName(held.item))
                .textAlign(lead(this.seen, this.genreName(held.item)))
                .fontFamily(brandFont(this.seen, this.chosenGenre(held.item) ? 700 : 400))
                .fontSize(GENRES_TYPE)
                .fontWeight(this.chosenGenre(held.item) ? FontWeight.Bold : FontWeight.Normal)
                .fontColor(INK)
                .width('100%')
                .constraintSize({ minHeight: GENRES_LINE })
                .padding({ left: GENRES_PAD, right: GENRES_PAD })
                .onClick(() => {
                  this.categories = false;
                  this.shell.go(genreAddress(held.item.genre ?? ''));
                })
            }
          })
          .key((item: NavItem, index: number) => item.id)
          .virtualScroll()
      }
      .width(GENRES_WIDE)
      .constraintSize({ maxHeight: '100%' })
      .scrollBar(BarState.Off)
      .padding({ top: GENRES_AIR, bottom: GENRES_AIR })
      .backgroundColor(argb(RAISED, 0.96))
      .borderRadius(CORNER_CARD)
      .clip(true)
      .margin({ start: LengthMetrics.vp(this.onHome() ? GENRES_EDGE_HOME : GENRES_EDGE) })
    }
    .width('100%')
    .height('100%')
    .padding({ top: this.topInset + GENRES_AIR, bottom: this.bottomInset + GENRES_AIR })
  }

  // --- what the page is -------------------------------------------------------------------------

  private here(): string {
    const route = this.seen.route;
    return route?.screen ?? (route?.target === 'kids_home' ? 'kids' : 'home');
  }

  private onHome(): boolean {
    const here = this.here();
    return here === 'home' || here === 'kids';
  }

  private onMine(): boolean {
    return this.here() === 'mine';
  }

  private onPopular(): boolean {
    return this.here() === 'new';
  }

  // --- New & Popular ----------------------------------------------------------------------------

  /** One line of the page: the name of a section, or a card. */
  @Builder
  newLine(line: NewLine) {
    Row() {
      if (line.card < 0) {
        Text(this.rowList[line.part].title ?? '')
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NEW_SECTION_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width(this.newWide())
          .margin({ top: NEW_SECTION_TOP })
      } else {
        PopularCard({
          tile: this.rowList[line.part].tiles![line.card],
          place: this.newPlace(line),
          shell: this.shell,
          seen: this.seen,
          pictures: this.pictures,
          cardWidth: this.newWide(),
        })
          .width(this.newWide())
      }
    }
    .width('100%')
    .justifyContent(FlexAlign.Center)
  }

  private newWide(): number {
    return Math.min(NEW_WIDE, this.screenWide - ROW_START * 2);
  }

  /** The sections with a title in them, which are the ones with a pill. */
  private newSections(): Section[] {
    return this.onPopular() ? this.rowList.filter((row: Section) => (row.tiles ?? []).length > 0) : [];
  }

  private newId(part: number): string {
    return part >= 0 && part < this.rowList.length ? this.rowList[part].id : '';
  }

  /** A title's place in a chart: the server's, or where it stands. 0 outside a chart. */
  private newPlace(line: NewLine): number {
    const section = this.rowList[line.part];
    if (section.kind !== 'ranked') {
      return 0;
    }
    const said = rankOf(section.tiles![line.card]);
    return said > 0 ? said : line.card + 1;
  }

  /** Lights the pill of the section whose line is the topmost under the pinned bar. */
  private lightPill(): void {
    let top = this.firstShown;
    while (top < this.newLines.length - 1) {
      const at = this.scroller.getItemRect(top);
      if (at === undefined || at.height === 0 || at.y + at.height > this.headerRoom()) {
        break;
      }
      top += 1;
    }
    this.newLit = litPart(this.newLines, top, this.scrollY > 0 && this.scroller.isAtEnd());
  }

  private openPill(section: Section): void {
    const part = this.rowList.findIndex((row: Section) => row.id === section.id);
    const line = this.newLines.findIndex((each: NewLine) => each.part === part);
    if (line >= 0) {
      this.newTapped = part;
      this.scroller.scrollToIndex(line, true, ScrollAlign.START);
    }
  }

  private headerRoom(): number {
    if (this.onPopular()) {
      return this.topInset + TOP_BAR + PILL_ROW;
    }
    return this.topInset + (this.onMine() ? TOP_BAR : TOP_BAR + CHIP_ROW);
  }

  /** `browse/Home.kt:102`. */
  private screenKey(): string {
    return this.here() + ':' + (this.seen.route?.genre ?? '');
  }

  /** The genre the route names, when it names one. `browse/Home.kt:95-97`. */
  private pickedGenre(): NavItem | null {
    if (this.here() !== 'genre') {
      return null;
    }
    for (const item of this.seen.nav) {
      if (item.screen === 'genre' && item.genre === this.seen.route?.genre) {
        return item;
      }
    }
    return null;
  }

  /**
   * The page's name, which the server translated. `browse/Home.kt:103-107`.
   *
   * Ends on the brand, which is `seen.brand` and not a word of any language: the chosen genre, then
   * the menu's label for this page, then `app.title`, then the brand.
   *
   * CORRECTED 2026-11-13. This file was written on 2026-11-12 against a Kotlin that ended on
   * `words["app.title"]`, and it recorded in this comment that there is no `app.title` key in
   * `strings/` and that the header therefore draws nothing. That is a defect, not a finding, and
   * the Kotlin had already been fixed the same day (`browse/Home.kt:98-106` records it): a page the
   * menu has no label for drew an empty header. The Apple surface has always fallen through to the
   * brand (`apps/apple/Sources/SurfacesPhone/browse/Home.swift:55`); all three do now.
   *
   * `app.title` stays in the chain rather than being dropped, for the reason
   * `apps/android/surfaces/phone/src/test/kotlin/streams/phone/WordsTest.kt` gives: whether the key
   * is wanted at all is the owner's question, and until he takes it the chain is written the way
   * all three families write it. It is read through `seen.words` directly and not through `word`,
   * so this surface asks for no key that `strings/en.json` does not have -- which is what
   * `touch_check.py`'s empty gap set says.
   */
  private pageName(): string {
    // The page of one genre goes on being called Films or Series, and its chip names the genre (161103).
    const kind = this.kindPage();
    for (const item of this.seen.nav) {
      if (kind.length > 0 && item.screen === kind) {
        return item.label;
      }
    }
    const picked = this.pickedGenre();
    if (picked !== null) {
      return picked.label;
    }
    const here = this.here();
    for (const item of this.seen.nav) {
      if (item.screen === here) {
        return item.label;
      }
    }
    const titled = this.seen.words['app.title'];
    if (titled !== undefined && titled.length > 0) {
      return titled;
    }
    return this.seen.brand;
  }

  private currentScreen(): Screen | null {
    const screen = this.seen.screen;
    return screen?.name === this.here() ? screen : null;
  }

  private hasScreen(): boolean {
    return this.currentScreen() !== null;
  }

  /** Films or Series, where the page is one of them or one of their genres. */
  private kindPage(): string {
    const here = this.here();
    if (here === 'genre') {
      return pageOfGenre(this.seen.route?.genre);
    }
    return here === 'films' || here === 'series' ? here : '';
  }

  /** The genres this page offers, by name: Films its own, Series its own, any other page every one. */
  private genres(): NavItem[] {
    const kind = this.kindPage();
    const held: NavItem[] = [];
    for (const item of this.seen.nav) {
      const own = pageOfGenre(item.genre);
      if (item.screen === 'genre' && (kind.length === 0 || own.length === 0 || own === kind)) {
        held.push(item);
      }
    }
    return held.sort((a: NavItem, b: NavItem) => this.genreName(a).localeCompare(this.genreName(b)));
  }

  /** Where every genre is listed, a name that comes for films and for series says which it is. */
  private genreName(item: NavItem): string {
    if (this.kindPage().length > 0) {
      return item.label;
    }
    const own = pageOfGenre(item.genre);
    let times = 0;
    let kind = '';
    for (const each of this.seen.nav) {
      if (each.screen === 'genre' && each.label === item.label) {
        times += 1;
      }
      if (own.length > 0 && each.screen === own) {
        kind = each.label;
      }
    }
    return times > 1 && kind.length > 0 ? `${item.label} · ${kind}` : item.label;
  }

  private chosenGenre(item: NavItem): boolean {
    return this.here() === 'genre' && item.genre === this.seen.route?.genre;
  }

  // --- what the viewer did ----------------------------------------------------------------------

  private open(tile: Tile | null): void {
    if (tile !== null) {
      this.shell.go(titleAddress(tile.title));
    }
  }

  /** A series opens its page; a film plays. `browse/Home.kt:191`. */
  private playLead(): void {
    const lead = this.lead;
    if (lead === null) {
      return;
    }
    this.shell.go(isSeries(lead) ? titleAddress(lead.title) : watchAddress(lead.title));
  }

  /** `browse/Home.kt:192-196`. */
  private listLead(): void {
    const lead = this.lead;
    if (lead === null) {
      return;
    }
    const next = !this.inList();
    this.saved = next;
    this.sawSaved = true;
    this.shell.act(commandAction(listCommand(lead.title, next)));
  }

  /** What the viewer did if they did anything, else what the server says. `browse/Home.kt:146-147`. */
  private inList(): boolean {
    if (this.sawSaved) {
      return this.saved;
    }
    return this.detail?.in_list ?? false;
  }

  private hide(tile: Tile): void {
    this.shell.act(commandAction(hideCommand(tile.title)));
  }

  /**
   * The page moved. The chips slide away while it scrolls down and come back as soon as it scrolls
   * up, and the header stops being clear once the page is off its top. `browse/Home.kt:133-142`.
   */
  private travelled(y: number): void {
    if (y > 2) {
      this.chipsHidden = true;
    } else if (y < -2) {
      this.chipsHidden = false;
    }
    // `currentOffset()` is documented as able to answer `undefined` when the scroller is not bound
    // to a component yet, and the typed-as-non-null `offset()` that replaces it is API 23. So this
    // reads it defensively rather than trusting the declared type.
    const now = this.scroller.currentOffset();
    const offset = now === undefined ? 0 : (now.yOffset < 0 ? 0 : now.yOffset);
    // Scroll only drives headerAlpha (0..HEADER_BLACK) and colourGone (0..COLOUR_GONE).
    // Clamping here stops `@Local scrollY` from re-evaluating `Home.build()` on every frame
    // once the viewer has scrolled below the billboard.
    const clamped = offset > COLOUR_GONE ? COLOUR_GONE : offset;
    if (clamped !== this.scrollY) {
      this.scrollY = clamped;
      this.washGone = colourGone(clamped);
    }
    const nextTop = offset < AT_TOP_WITHIN;
    if (nextTop !== this.atTop) {
      this.atTop = nextTop;
    }
  }

  // --- the chips and the bar --------------------------------------------------------------------

  /** On Home the pages the reference lists, on a page the Categories menu alone. `browse/Home.kt:324-343`. */
  private chips(): Chip[] {
    const held: Chip[] = [];
    if (this.onHome()) {
      for (const screen of CHIP_SCREENS) {
        for (const item of this.seen.nav) {
          if (item.screen === screen) {
            held.push(new Chip(item.label, false, false, () => this.shell.go(tabAddress(screen))));
            break;
          }
        }
      }
      held.push(new Chip(word(this.seen, 'nav.categories'), false, true, () => {
        this.categories = true;
      }));
      return held;
    }
    const picked = this.pickedGenre();
    const label = picked !== null ? picked.label : word(this.seen, 'nav.categories');
    held.push(new Chip(label, false, true, () => {
      this.categories = true;
    }));
    return held;
  }

  /**
   * Home, Clips when the server offers it, Search, and the personal tab with the profile's face.
   * `browse/Home.kt:345-355`.
   */
  private isKids(): boolean {
    return this.person()?.kids === true;
  }

  private person(): Profile | null {
    for (const profile of this.seen.profiles) {
      if (profile.id === this.seen.active) {
        return profile;
      }
    }
    return null;
  }
}
