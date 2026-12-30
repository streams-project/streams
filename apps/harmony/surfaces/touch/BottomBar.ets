// The bar at the foot of every main page, floating as the reference's does. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/parts/BottomBar.kt`.
//
// "It sits in the reading direction, so it turns with a right to left language. All shapes and
// corners come from brand.json, never hardcoded" (`parts/BottomBar.kt:49-52`).
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
// `LengthMetrics` is how a layout mirrors: `LocalizedPadding`, `LocalizedMargin` and
// `LocalizedBorderRadiuses` take `start`/`end` (and `topStart`/`topEnd`) rather than left and right,
// and their fields are typed `LengthMetrics` with no plain-number branch, so a bare number in one of
// them is refused. The reference's RTL guide is explicit: "use the generalized direction terms start
// and end as parameter types instead of absolute terms".
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, NavItem, Profile } from '../../contract/contract';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { SKIP_ALL } from './Heard';
import { ICON_CLIPS, ICON_HOME, ICON_SEARCH, ICON_USER } from './Icons';
import { argb, BACK, BAR_CHOSEN, BAR_FILL, BAR_IDLE_INK, brandFont, CORNER_BUTTON, INK, round } from './Theme';
import {
  BAR_FACE, BAR_FADE_TOP, BAR_HIGH, BAR_ITEM_GAP, BAR_ITEM_HIGH, BAR_ITEM_PAD, BAR_ITEM_WIDE,
  BAR_ITEM_WIDE_FULL, BAR_ITEM_WIDE_NARROW, BAR_LIFT, BAR_PAD, BAR_WORD_GAP, BAR_WORD_TYPE,
  HAIRLINE,
} from './Sizes';
import { word } from './Words';

/**
 * One place on the bar: its icon, its word, whether it is the page in view, and where it goes.
 * The bar shows the profile's face in place of an icon, as the reference shows the viewer's.
 */
export class BarItem {
  readonly icon: Resource | null;
  readonly word: string;
  readonly here: boolean;
  readonly face: Profile | null;
  readonly go: () => void;

  constructor(icon: Resource | null, word: string, here: boolean, face: Profile | null, go: () => void) {
    this.icon = icon;
    this.word = word;
    this.here = here;
    this.face = face;
    this.go = go;
  }
}

function placeOf(seen: Seen, screen: string): NavItem | null {
  for (const item of seen.nav) {
    if (item.screen === screen) {
      return item;
    }
  }
  return null;
}

/**
 * The bar, the same on every phone app: Home, Clips when the server's menu has it, Search, and the
 * personal tab. Downloads are an arrow in the header and a card in the personal tab, never a place
 * here. [here] is the page in view; the tab already open runs [again], which goes to its top.
 */
export function phoneBar(shell: Shell, seen: Seen, here: string, again: (() => void) | null): BarItem[] {
  const held: BarItem[] = [];
  const open = (name: string, address: string): (() => void) =>
    name === here && again !== null ? again : (): void => shell.go(address);
  const kids = placeOf(seen, 'kids');
  const home = kids !== null ? kids : placeOf(seen, 'home');
  held.push(new BarItem(ICON_HOME, home === null ? word(seen, 'nav.home') : home.label, here === 'home', null,
    open('home', kids !== null ? ADDRESS.KIDS : ADDRESS.HOME)));
  const clips = placeOf(seen, 'clips');
  if (clips !== null) {
    held.push(new BarItem(ICON_CLIPS, clips.label, here === 'clips', null, open('clips', ADDRESS.CLIPS)));
  }
  held.push(new BarItem(ICON_SEARCH, word(seen, 'nav.search'), here === 'search', null, open('search', ADDRESS.SEARCH)));
  const mine = placeOf(seen, 'mine');
  if (mine !== null) {
    let person: Profile | null = seen.profiles.length > 0 ? seen.profiles[0] : null;
    for (const one of seen.profiles) {
      if (one.id === seen.active) {
        person = one;
      }
    }
    held.push(new BarItem(ICON_USER, mine.label, here === 'mine', person, open('mine', ADDRESS.MINE)));
  }
  return held;
}

@ComponentV2
export struct BottomBar {
  @Require @Param seen: Seen;
  @Require @Param items: BarItem[];
  @Require @Param server: string;
  @Require @Param pictures: Pictures;
  @Param fontIdle: string = '';
  @Param fontChosen: string = '';

  build() {
    Stack() {
      Row({ space: BAR_ITEM_GAP }) {
        Repeat<BarItem>(this.items)
          .each((held: RepeatItem<BarItem>) => {
            this.one(held.item);
          })
          .key((item: BarItem, index: number) => item.word + '|' + index.toString())
      }
      .height(BAR_HIGH)
      .padding({ start: LengthMetrics.vp(BAR_PAD), end: LengthMetrics.vp(BAR_PAD) })
      .backgroundColor(BAR_FILL)
      .borderRadius(round(CORNER_BUTTON, BAR_HIGH))
      .justifyContent(FlexAlign.Center)
      .alignItems(VerticalAlign.Center)

      Stack()
        .position({ top: 0, bottom: 0, left: 0, right: 0 })
        .borderRadius(round(CORNER_BUTTON, BAR_HIGH))
        .border({ width: HAIRLINE, color: argb(INK, 0.1) })
        .hitTestBehavior(HitTestMode.None)
        .accessibilityLevel(SKIP_ALL)
    }
  }

  @Builder
  one(item: BarItem) {
    Column() {
      if (item.face !== null) {
        Face({
          seen: this.seen,
          person: item.face,
          server: this.server,
          pictures: this.pictures,
          box: BAR_FACE,
          letterType: 13,
          chosen: item.here,
        })
      } else if (item.icon !== null) {
        Image(item.icon)
          .width(BAR_FACE)
          .height(BAR_FACE)
          .fillColor(item.here ? INK : BAR_IDLE_INK)
          .accessibilityLevel(SKIP_ALL)
      }

      Stack().height(BAR_WORD_GAP)

      Text(item.word)
        .fontFamily(item.here ? this.fontChosen : this.fontIdle)
        .fontSize(BAR_WORD_TYPE)
        .fontWeight(item.here ? FontWeight.Medium : FontWeight.Regular)
        .fontColor(item.here ? INK : BAR_IDLE_INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .constraintSize({ minWidth: this.itemWide() })
    .height(BAR_ITEM_HIGH)
    .padding({ start: LengthMetrics.vp(BAR_ITEM_PAD), end: LengthMetrics.vp(BAR_ITEM_PAD) })
    .backgroundColor(item.here ? BAR_CHOSEN : argb(BAR_FILL, 0))
    .borderRadius(round(CORNER_BUTTON, BAR_ITEM_HIGH))
    .justifyContent(FlexAlign.Center)
    .onClick(item.go)
    // "Each place on the bar draws its own word under its icon. The face shown in place of an icon
    // is decoration, so what is gathered here is the word and nothing else"
    // (`parts/BottomBar.kt:77-79`).
    .accessibilityGroup(true)
  }

  /** Narrower once the server offers four or five places. `parts/BottomBar.kt`. */
  private itemWide(): number {
    if (this.items.length > 4) {
      return BAR_ITEM_WIDE_FULL;
    }
    return this.items.length > 3 ? BAR_ITEM_WIDE_NARROW : BAR_ITEM_WIDE;
  }
}

/**
 * The floating bar over a vertical fade to solid black (`FootFade` in Android `Home.kt:94` and
 * `BarAtFoot` in iPhone `BottomBar.swift`). Only the pill itself intercepts touches.
 */
@ComponentV2
export struct BarAtFoot {
  @Require @Param items: BarItem[];
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Param bottomInset: number = 0;

  build() {
    Row() {
      BottomBar({
        seen: this.seen,
        items: this.items,
        server: this.seen.server,
        pictures: this.pictures,
        fontIdle: brandFont(this.seen, 400),
        fontChosen: brandFont(this.seen, 600),
      })
        .hitTestBehavior(HitTestMode.Default)
    }
    .width('100%')
    .justifyContent(FlexAlign.Center)
    .padding({
      top: LengthMetrics.vp(BAR_FADE_TOP),
      bottom: LengthMetrics.vp(this.bottomInset + BAR_LIFT),
    })
    .linearGradient({
      angle: 180,
      colors: [
        [argb(BACK, 0), 0],
        [argb(BACK, 0.35), 0.35],
        [argb(BACK, 0.88), 0.75],
        [BACK, 1],
      ],
    })
    .hitTestBehavior(HitTestMode.Transparent)
    .position({ bottom: LengthMetrics.vp(0), start: LengthMetrics.vp(0) })
  }
}
