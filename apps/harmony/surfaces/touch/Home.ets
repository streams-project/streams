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
import { image } from '@kit.ImageKit';
import { ADDRESS, NavItem, Profile, Screen, Section, Tile, TitleDetail } from '../../contract/contract';
// Every action this page raises is built on the TypeScript side of the seam. An object literal in
// ArkTS has to be typed by a named class or interface with no methods
// (`arkts-no-untyped-obj-literals`, 10605038), and the contract writes `Action` and `Command` as
// unions of anonymous shapes -- so no `.ets` file in this folder writes one.
import { commandAction, hideCommand, listCommand } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Billboard } from './Billboard';
import { ProfileMenu } from './ProfileMenu';
import { PopularCard } from './PopularCard';
import { BarItem, BottomBar } from './BottomBar';
import { Chip, ChipRow, TopBar } from './Header';
import { Depth, Page } from './Paging';
import { DetailStore } from './Details';
import { WaitingRows } from './Empty';
import { isRow, RowGrid, SectionRow } from './Rows';
import { mainColour } from './Pictures';
import { genreAddress, isSeries, tabAddress, titleAddress, watchAddress } from './Pick';
import { word } from './Words';
import { SKIP_ALL } from './Heard';
import {
  argb, BACK, CATEGORY_IDLE_INK, CORNER_BUTTON, CORNER_CARD, FIRST_TINT, INK, MUTED, PLATE, RAISED,
  round,
} from './Theme';
import { ICON_CLIPS, ICON_HOME, ICON_SEARCH, ICON_USER } from './Icons';
import {
  AT_TOP_WITHIN, BAR_LIFT, BAR_ROOM, BILLBOARD_GAP, CARD_PAD, CATEGORY_PAD_HIGH, CATEGORY_PAD_SIDE,
  CATEGORY_TOP, CATEGORY_TYPE, CHIP_ROW, CHIPS_MS, CLOSE_BOX, CLOSE_GLYPH_TYPE, CLOSE_LIFT,
  HAIRLINE, ROW_NAME_TYPE, ROW_START, TINT_HIGH, TINT_MS, TOP_BAR, WIDE_BUTTON_GAP,
  WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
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
  @Local tint: string = FIRST_TINT;
  @Local chipsHidden: boolean = false;
  @Local atTop: boolean = true;
  @Local categories: boolean = false;
  @Local profileOpen: boolean = false;
  @Local popularSection: string = '';
  @Local popularTiles: Tile[] = [];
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

  aboutToAppear(): void {
    this.store = new DetailStore(this.shell);
    this.build_page();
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
      this.popularSection = '';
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
      store.settle(lead.title, (detail: TitleDetail): void => {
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
      const selected = rows.find((row: Section) => row.id === this.popularSection);
      this.pickPopular(selected ?? rows[0] ?? null);
    }
  }

  build() {
    Stack({ alignContent: Alignment.Top }) {
      // The billboard's colour behind the top of the page, fading to black. Only shown on pages
      // with a billboard so personal and feed tabs stay on pure background.
      if (!this.onMine() && !this.onPopular()) {
        Stack()
          .width('100%')
          .height(TINT_HIGH)
          .linearGradient({
            angle: 180,
            colors: [[argb(this.tint, 0.95), 0], [BACK, 1]],
          })
          .animation({ duration: TINT_MS })
          .accessibilityLevel(SKIP_ALL)
      }

      // The reference "puts nothing else in an empty body, however long it stays empty"
      // (`browse/Home.kt:118-120`), so the placeholder rows are what an unarrived page shows, and
      // they go on showing.
      if (!this.hasScreen() && this.rowList.length === 0) {
        Column() {
          WaitingRows({ screenWide: this.screenWide })
        }
        .width('100%')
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
              tint: (picture: image.PixelMap) => {
                mainColour(picture).then((found: string | null) => {
                  if (found !== null) {
                    this.tint = found;
                  }
                });
              },
            })
          }
          ListItem() {
            Stack().height(BILLBOARD_GAP)
          }
        }
        if (this.onPopular()) {
          Repeat<Tile>(this.popularTiles)
            .each((held: RepeatItem<Tile>) => {
              ListItem() {
                PopularCard({
                  tile: held.item,
                  shell: this.shell,
                  seen: this.seen,
                  pictures: this.pictures,
                  cardWidth: this.screenWide - ROW_START * 2,
                })
              }
              .padding({
                start: LengthMetrics.vp(ROW_START),
                end: LengthMetrics.vp(ROW_START),
                bottom: LengthMetrics.vp(ROW_START),
              })
            })
            .key((tile: Tile) => tile.title)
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
                .fontSize(ROW_NAME_TYPE)
                .fontColor(MUTED)
                .width('100%')
              if (this.onMine()) {
                Button(word(this.seen, 'nav.home'))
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
      .onDidScroll((y: number, _state: ScrollState) => this.travelled(y))
      .onScrollIndex((start: number, end: number) => {
        const page = this.page;
        if (this.onPopular()) {
          this.morePopular(end);
        } else if (page !== null) {
          // The billboard and the gap under it are two items of the list, so the rows start two in.
          page.near(this.rowList.length + (this.lead === null ? 0 : 2), end);
        }
      })

      // The pinned header: clear over the colour at the top, black once the page moves. It does NOT
      // hide on scroll -- measured (`surfaces/touch/README.md`).
      Column() {
        TopBar({
          seen: this.seen,
          pictures: this.pictures,
          name: this.onMine() ? (this.person()?.name ?? this.pageName()) : this.pageName(),
          person: this.onMine() ? this.person() : null,
          back: !this.onHome() && !this.onMine(),
          hasBell: (this.onHome() || this.onMine()) && !this.isKids(),
          hasMore: this.onMine(),
          goPerson: () => { this.profileOpen = true; },
          goMore: () => { this.profileOpen = true; },
          unread: this.seen.unreadNotifications,
          goBack: () => this.shell.back(),
          goBell: () => this.shell.go(ADDRESS.NOTIFICATIONS),
        })
        if (!this.onMine() && (!this.onPopular() || this.rowList.length > 0)) {
          Stack({ alignContent: Alignment.Top }) {
            ChipRow({
              seen: this.seen,
              chips: this.chips(),
              shown: this.chipsHidden && !this.onPopular() ? 0 : 1,
              separate: this.onPopular(),
            })
          }
          .width('100%')
          .height(this.chipsHidden && !this.onPopular() ? 0 : CHIP_ROW)
          .clip(true)
          .animation({ duration: CHIPS_MS })
        }
      }
      .width('100%')
      .backgroundColor(this.onMine() || this.onPopular() || !this.atTop ? BACK : argb(BACK, 0))
      .bindSheet(this.profileOpen, this.profileSheet(), {
        height: SheetSize.LARGE,
        backgroundColor: PLATE,
        onDisappear: () => { this.profileOpen = false; },
      })

      // The floating bar, lifted off the foot of the page. Positioned rather than laid out in a
      // full-size overlay, so that only the bar's own strip catches a tap -- an overlay the size of
      // the page "blocks all user interactions with components beneath it".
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

      if (this.categories) {
        this.categoryPage()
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
  profileSheet() {
    ProfileMenu({
      shell: this.shell,
      seen: this.seen,
      pictures: this.pictures,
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
      open: (tile: Tile) => this.open(tile),
      openInfo: (tile: Tile) => this.shell.go(titleAddress(tile.title)),
      remove: (tile: Tile) => this.hide(tile),
      openGrid: (held: Section, tiles: Tile[]) => {
        this.gridOf = held;
        this.gridTiles = tiles;
      },
    })
  }

  /**
   * Every genre the server has, over the page. `browse/Home.kt:248-321`.
   *
   * The Kotlin sorts them with a `Collator` for the interface's language, which ArkTS has no
   * equivalent of in this folder -- `@ohos.i18n` has one, and reaching it from a surface is the
   * network-past-its-port mistake in a quieter form. So the server's order stands here, and that is
   * an OPEN ITEM in the note rather than a decision: the right answer is probably that the server
   * sorts `/v1/nav`, because it already knows the language and every other family would stop
   * carrying a collator.
   */
  @Builder
  categoryPage() {
    Column() {
      List() {
        Repeat<NavItem>(this.genres())
          .each((held: RepeatItem<NavItem>) => {
            ListItem() {
              Stack() {
                Text(held.item.label)
                  .fontSize(CATEGORY_TYPE)
                  .fontWeight(this.chosenGenre(held.item) ? FontWeight.Bold : FontWeight.Medium)
                  .fontColor(this.chosenGenre(held.item) ? INK : CATEGORY_IDLE_INK)
                  .textAlign(TextAlign.Center)
              }
              .width('100%')
              .padding({ top: CATEGORY_PAD_HIGH, bottom: CATEGORY_PAD_HIGH, left: CATEGORY_PAD_SIDE, right: CATEGORY_PAD_SIDE })
              .onClick(() => {
                this.categories = false;
                this.shell.go(genreAddress(held.item.genre ?? ''));
              })
              .accessibilityGroup(true)
            }
          })
          .key((item: NavItem, index: number) => item.id)
          .virtualScroll()
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .contentStartOffset(CATEGORY_TOP)

      // A cross drawn on a canvas has nothing for a reader to gather, so this control is given
      // words (`browse/Home.kt:296-298`).
      Stack() {
        Text('×')
          .fontSize(CLOSE_GLYPH_TYPE)
          .fontColor(BACK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(CLOSE_BOX)
      .height(CLOSE_BOX)
      .backgroundColor(INK)
      .borderRadius(round(CORNER_BUTTON, CLOSE_BOX))
      .margin({ bottom: CLOSE_LIFT })
      .onClick(() => {
        this.categories = false;
      })
      .accessibilityGroup(true)
      .accessibilityText(word(this.seen, 'say.close'))
    }
    .width('100%')
    .height('100%')
    .backgroundColor(argb(BACK, 0.9))
    .alignItems(HorizontalAlign.Center)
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

  private pickPopular(section: Section | null): void {
    this.popularSection = section?.id ?? '';
    this.popularTiles = section === null ? [] : this.depth?.tiles(section) ?? section.tiles ?? [];
  }

  private morePopular(end: number): void {
    const section = this.rowList.find((row: Section) => row.id === this.popularSection);
    const depth = this.depth;
    if (section !== undefined && depth !== null) {
      depth.listen(section.id, (tiles: Tile[]) => {
        if (this.depth === depth && section.id === this.popularSection) {
          this.popularTiles = tiles;
        }
      });
      depth.reach(section, this.popularTiles.length, end);
    }
  }

  private headerRoom(): number {
    return this.onMine() ? TOP_BAR : TOP_BAR + CHIP_ROW;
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

  private genres(): NavItem[] {
    const held: NavItem[] = [];
    for (const item of this.seen.nav) {
      if (item.screen === 'genre') {
        held.push(item);
      }
    }
    return held;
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
    this.atTop = now === undefined ? true : now.yOffset < AT_TOP_WITHIN;
  }

  // --- the chips and the bar --------------------------------------------------------------------

  /** On Home the pages the reference lists, on a page the Categories menu alone. `browse/Home.kt:324-343`. */
  private chips(): Chip[] {
    const held: Chip[] = [];
    if (this.onPopular()) {
      for (const section of this.rowList) {
        const label = section.title ?? '';
        if (label.length > 0) {
          held.push(new Chip(label, section.id === this.popularSection, false, () => {
            if (section.id !== this.popularSection) {
              this.pickPopular(section);
              this.scroller.scrollToIndex(0);
            }
          }));
        }
      }
      return held;
    }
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

  private bar(): BarItem[] {
    const held: BarItem[] = [];
    const kids = this.isKids();
    held.push(new BarItem(ICON_HOME, this.navLabel(kids ? 'kids' : 'home'), this.onHome(), null, () => {
      if (this.onHome()) {
        this.scroller.scrollToIndex(0);
      } else {
        this.shell.go(kids ? ADDRESS.KIDS : ADDRESS.HOME);
      }
    }));
    const clips = this.navOf('clips');
    if (clips !== null) {
      held.push(new BarItem(ICON_CLIPS, clips.label, false, null, () => {
        this.shell.go(ADDRESS.CLIPS);
      }));
    }
    held.push(new BarItem(ICON_SEARCH, word(this.seen, 'nav.search'), false, null, () => {
      this.shell.go(ADDRESS.SEARCH);
    }));
    const mine = this.navOf('mine');
    if (mine !== null) {
      held.push(new BarItem(ICON_USER, mine.label, this.onMine(), this.person(), () => {
        if (this.onMine()) {
          this.scroller.scrollToIndex(0);
        } else {
          this.shell.go(ADDRESS.MINE);
        }
      }));
    }
    return held;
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

  private person(): Profile | null {
    for (const profile of this.seen.profiles) {
      if (profile.id === this.seen.active) {
        return profile;
      }
    }
    return null;
  }
}
