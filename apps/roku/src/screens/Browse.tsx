// A page of rows. The parts draw, and this file only knows where the focus is and what a key does.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/browse/Browse.kt:154-301` and of
// the view that draws it today, `tv/src/main/java/streams/tv/browse/BrowseView.java:139-280`. The
// focus itself is `src/focus.ts`, which rows a page may draw is `src/page.ts`, and how a page
// follows its cursor is `src/growth.ts` - all three apart from the drawing and all three checked
// without a Roku.
//
// **What changed on 2026-11-13.** This file carried its own `PageGrowth` class and its own reading
// of the paging rule, written the day before `src/growth.ts` mirrored that rule from the Kotlin and
// held it to `platform/contract/fixtures/2026-11-05/valid/More.section.json`. Two readings of one
// rule is the drift the whole mirror exists to prevent, and the fixture-held one is the one that
// survives: the local class is gone and this page calls `PageGrowth` and `PageFocus.wantsMore`.
// The one case that fixture carries - a cursor with no sections behind it - is why it matters: a
// page that followed a cursor because it was there would read that file forever.

import { Show, createEffect, createMemo, createSignal, onCleanup } from "@roku-sdk/solid";

import { ROUTE, tabAddress, titleAddress, watchAddress } from "../api";
import { ADDRESS } from "../contract";
import { decodeMore, decodeTitle } from "../decode";
import type { More, Section, Tile, TitleDetail } from "../contract";
import { BELL_TAB, PageFocus, SEARCH_TAB, WHO_TAB } from "../focus";
import { PageGrowth } from "../growth";
import { COLOUR, PAGE_EDGE, ROW_NAME_SIZE, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import { answerIsThisPage, heroOn, rowsOn, screenOf } from "../page";
import type { Shell, Stop } from "../ports";
import { eligible } from "../tier";
import { KEY, say, sayBoth } from "../words";
import type { Word } from "../keys";
import { Hero } from "./Hero";
import { ProfileMenu } from "./ProfileMenu";
import { NextRow, OpenRow } from "./Rows";
import { TopBar, tabsOf } from "./TopBar";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

const DETAIL_SETTLE_MS = 120;
const DETAIL_CACHE_LIMIT = 64;

export function Browse(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const growth = new PageGrowth();
  const detailCache = new Map<string, TitleDetail>();
  const [extra, setExtra] = createSignal<Section[]>([]);
  const [detail, setDetail] = createSignal<TitleDetail | null>(null);
  const [menuOpen, setMenuOpen] = createSignal(false);

  const current = createMemo(() => screenOf(seen().route?.screen));
  const asked = createMemo(() => seen().route?.screen ?? null);
  const data = createMemo(() => seen().screen);
  const mine = createMemo(() => {
    const screen = data();
    return screen !== null && answerIsThisPage(current(), asked(), screen.name);
  });
  const blocked = (): readonly string[] | undefined => seen().limits?.blocked_titles;
  const rows = createMemo(() => {
    const screen = data();
    if (screen === null) return [];
    return rowsOn(current(), asked(), screen.name, screen.sections, extra(), seen().tier, blocked());
  });
  const lead = createMemo(() => heroOn(current(), data()?.sections ?? [], seen().tier, blocked()));
  const tabs = createMemo(() => tabsOf(seen().nav));
  const active = createMemo(() => {
    const at = tabs().findIndex((item) => item.screen === current());
    return at < 0 ? 0 : at;
  });
  const person = createMemo(() => {
    const all = seen().profiles;
    return all.find((one) => one.id === seen().active) ?? all[0] ?? null;
  });

  // The page's focus. It is built once for the page and then told what the page now holds, so a
  // fresh answer that reordered the rows does not throw away where the viewer was. (`Browse.kt:176-181`)
  const focus = new PageFocus(rows(), tabs().length, active(), lead() !== null);
  let userMoved = false;
  // `PageFocus` is plain mutable state, deliberately: it is the part that had to be checkable
  // without a renderer. SolidJS cannot see into it, so every read of it goes through this counter
  // and every press bumps it. One signal for the whole screen is also what the surface draws like:
  // a press moves the row, the card, the posters and the story at once.
  const [moved, setMoved] = createSignal(0);
  const again = (): void => {
    setMoved((n) => n + 1);
  };

  /**
   * The page reads its next rows as the focus comes within reach of the last one it holds. A remote
   * cannot flick past twelve rows, so the rows arrive before they are wanted rather than on a
   * gesture. Every branch of the rule is `src/growth.ts`; this is the part that has a network.
   * (`Browse.kt:196-216`)
   */
  function grow(): void {
    if (!mine()) return;
    const screen = data();
    if (screen === null) return;
    // A fresh answer is a fresh page: what was read past its first rows belongs to the answer it
    // came from. `answered` says when that happened, and the drawn rows follow it.
    if (growth.answered(screen.cursor)) setExtra([]);
    const cursor = growth.reads(focus.wantsMore());
    if (cursor === null) return;
    props.shell.ask(ROUTE.more(cursor), (status, body) => {
      if (status < 200 || status > 299) {
        growth.failed();
        return;
      }
      let more: More;
      try {
        more = decodeMore(body);
      } catch {
        growth.failed();
        return;
      }
      growth.took(more);
      setExtra(growth.extra);
      again();
    });
  }

  /**
   * The title the remote is on: the open row's tile, or the page's hero when the remote is above
   * the rows. Its own facts arrive after the move. (`BrowseView.java:165-176`, `Browse.kt:131-137`)
   */
  function onTile(): Tile | null {
    if (focus.where === "row") return (rows()[focus.row]?.tiles ?? [])[focus.column] ?? null;
    return lead();
  }

  let lookTimer: Stop | null = null;
  let lookEpoch = 0;
  let lastLookKey: string | null = null;

  const stopLookTimer = (): void => {
    if (lookTimer !== null) {
      lookTimer.stop();
      lookTimer = null;
    }
  };
  onCleanup(stopLookTimer);

  /** Reads what is known about that title, using a bounded cache and short settle delay on D-pad scrub. (`Rows.kt:123`) */
  function look(debounce = false): void {
    const tile = onTile();
    if (tile === null) {
      stopLookTimer();
      lastLookKey = null;
      setDetail(null);
      return;
    }
    const state = seen();
    const cacheKey = `${state.server}|${state.active ?? ""}|${state.language}|${tile.title}`;
    const existing = state.detail;
    if (existing !== null && existing.title === tile.title) {
      detailCache.set(cacheKey, existing);
      stopLookTimer();
      lastLookKey = cacheKey;
      setDetail(existing);
      return;
    }
    const cached = detailCache.get(cacheKey);
    if (cached !== undefined) {
      // Refresh LRU order.
      detailCache.delete(cacheKey);
      detailCache.set(cacheKey, cached);
      stopLookTimer();
      lastLookKey = cacheKey;
      setDetail(cached);
      return;
    }
    if (lastLookKey === cacheKey) return;
    lastLookKey = cacheKey;
    if (detail()?.title !== tile.title) {
      setDetail(null);
    }
    stopLookTimer();
    const epoch = ++lookEpoch;
    const fetchNow = (): void => {
      lookTimer = null;
      const [kind, id] = tile.title.split(":");
      props.shell.ask(ROUTE.title(kind!, id!), (status, body) => {
        if (epoch !== lookEpoch) return;
        if (status < 200 || status > 299) {
          if (lastLookKey === cacheKey) lastLookKey = null;
          return;
        }
        let got: TitleDetail;
        try {
          got = decodeTitle(body);
        } catch {
          if (lastLookKey === cacheKey) lastLookKey = null;
          return;
        }
        if (detailCache.size >= DETAIL_CACHE_LIMIT) {
          const oldest = detailCache.keys().next().value;
          if (oldest !== undefined) detailCache.delete(oldest);
        }
        detailCache.set(cacheKey, got);
        if (onTile()?.title === got.title) setDetail(got);
      });
    };
    if (debounce && props.shell.after !== undefined) {
      lookTimer = props.shell.after(DETAIL_SETTLE_MS, fetchNow);
    } else {
      fetchNow();
    }
  }

  /** What OK means where the remote is. (`Browse.kt:218-230`) */
  function choose(): void {
    const choice = focus.choose(lead());
    switch (choice.kind) {
      case "who":
        setMenuOpen(true);
        return;
      case "search":
        props.shell.go(tabAddress("search"));
        return;
      case "notifications":
        props.shell.go(ADDRESS.NOTIFICATIONS);
        return;
      case "tab": {
        const item = tabs()[choice.at];
        if (item !== undefined) props.shell.go(tabAddress(item.screen, item.genre));
        return;
      }
      case "title":
        props.shell.go(titleAddress(choice.title));
        return;
      case "watch": {
        const held = detail();
        if (held !== null && held.title === choice.title && !eligible(seen().tier, held, blocked())) {
          props.shell.go(titleAddress(choice.title));
          return;
        }
        props.shell.go(watchAddress(choice.title));
        return;
      }
      default:
        return;
    }
  }

  function read(word: Word): boolean {
    focus.rows = rows();
    focus.tabs = tabs().length;
    focus.hero = lead() !== null;
    focus.bell = seen().profiles.length > 0;
    if (word === "ok") {
      choose();
      return true;
    }
    const was = `${focus.where} ${focus.row} ${focus.column}`;
    if (focus.press(word)) {
      userMoved = true;
      again();
      if (`${focus.where} ${focus.row} ${focus.column}` !== was) look(true);
      grow();
      return true;
    }
    // Back from the top of any page but Home goes Home, and on Home it stops here: the app stays
    // open. The owner holds whether Back on Home should exit (`Browse.kt:238-251`, gap 7).
    if (word === "back") {
      if (current() !== "home") props.shell.go(ADDRESS.HOME);
      return true;
    }
    return false;
  }

  const { ref, focus: focusBrowse } = screenRemote({
    read,
    rtl: () => seen().rtl,
    says: () => here(),
  });

  /**
   * What a person hears as the remote moves. A television draws its own focus, so without this
   * nothing announces where the remote has arrived. (`Browse.kt:255-266`)
   */
  function here(): string {
    void moved();
    const words = seen().words;
    if (focus.where === "top" && focus.tab === WHO_TAB) return person()?.name ?? "";
    if (focus.where === "top" && focus.tab === SEARCH_TAB) return say(words, KEY.navSearch);
    if (focus.where === "top" && focus.tab === BELL_TAB) return say(words, KEY.notificationsTitle);
    if (focus.where === "top") return tabs()[focus.tab]?.label ?? "";
    if (focus.where === "hero") return say(words, focus.button === 1 ? KEY.moreInfo : KEY.play);
    const row = rows()[focus.row];
    return sayBoth((row?.tiles ?? [])[focus.column]?.name, row?.title);
  }

  const inRow = createMemo(() => {
    void moved();
    return focus.where === "row";
  });
  const open = createMemo(() => {
    void moved();
    return rows()[focus.row] ?? null;
  });
  const openColumn = createMemo(() => {
    void moved();
    return focus.column;
  });
  const below = createMemo(() => {
    void moved();
    return rows()[inRow() ? focus.row + 1 : 0] ?? null;
  });
  const belowColumn = createMemo(() => {
    void moved();
    return focus.columnOf(inRow() ? focus.row + 1 : 0);
  });
  /**
   * The bar's place the remote is on, or -1. Read through `moved` like every other read of the
   * focus: a bare `focus.where` here has no signal in it, so SolidJS would hand the bar its first
   * value forever and the Home tab would stay painted as focused after the remote left it.
   */
  const onBar = createMemo(() => {
    void moved();
    return focus.where === "top" ? focus.tab : -1;
  });
  /** 0 Play, 1 More info, and -1 when the remote is elsewhere. (`BrowseView.java:140-141,256`) */
  const onButton = createMemo(() => {
    void moved();
    return focus.where === "hero" ? focus.button : -1;
  });

  // Sync asynchronous screen arrivals into focus so cold boot lands on Hero/first row (`Browse.kt:176-181`).
  createEffect(() => {
    const currentRows = rows();
    const currentLead = lead();
    focus.rows = currentRows;
    focus.tabs = tabs().length;
    focus.hero = currentLead !== null;
    focus.bell = seen().profiles.length > 0;
    if (!userMoved && focus.where === "top") {
      if (currentLead !== null) {
        focus.where = "hero";
        again();
      } else if (currentRows.length > 0) {
        focus.where = "row";
        focus.row = 0;
        again();
      }
    }
    grow();
    if (!userMoved) look(false);
  });

  /**
   * True only while the destination tab's screen has not arrived yet (`00-netflix-on-the-tv-measured.md` §5,
   * `Waiting.kt`). While loading, only TopBar (with destination tab lit) + empty #141414 body render —
   * never flashing `mine.empty` or a spinner.
   */
  const waiting = createMemo(() => {
    if (current() === "games") return seen().reading && data() === null;
    return data() === null || !mine();
  });

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <TopBar
        tabs={tabs()}
        active={active()}
        focus={onBar()}
        person={person()}
        server={seen().server}
        words={seen().words}
        showBell={seen().profiles.length > 0}
        unread={seen().unreadNotifications}
        rtl={seen().rtl}
      />
      <Show when={!waiting()}>
        {/*
          The hero is the page's own card and the open row takes its place: a page shows one or the
          other, never both. (`BrowseView.java:253-256`)
        */}
        <Show when={inRow() ? null : lead()} keyed>
          {(tile: Tile) => (
            <Hero
              lead={tile}
              detail={detail()}
              words={seen().words}
              language={seen().language}
              button={onButton()}
              rtl={seen().rtl}
              eligible={
                detail()?.title === tile.title
                  ? eligible(seen().tier, detail(), blocked())
                  : eligible(seen().tier, tile, blocked())
              }
            />
          )}
        </Show>
        <Show when={inRow() ? open() : null} keyed>
          {(section: Section) => (
            <OpenRow
              section={section}
              at={openColumn()}
              detail={detail()}
              words={seen().words}
              language={seen().language}
              rtl={seen().rtl}
            />
          )}
        </Show>
        <Show when={!inRow() && lead() === null && rows().length === 0}>
          <label
            text={say(seen().words, current() === "games" ? KEY.gamesSoon : KEY.mineEmpty)}
            translation={[PAGE_EDGE, Math.round((SCREEN_HIGH - ROW_NAME_SIZE) / 2)]}
            width={SCREEN_WIDE - PAGE_EDGE * 2}
            horizAlign="center"
            font={scaledFont("medium", false, seen().words[KEY.textScale])}
            color={COLOUR.muted}
          />
        </Show>
        <Show when={below()} keyed>
          {(section: Section) => (
            <NextRow
              section={section}
              high={!inRow()}
              at={belowColumn()}
              words={seen().words}
              rtl={seen().rtl}
            />
          )}
        </Show>
      </Show>
      <Show when={menuOpen()}>
        <ProfileMenu
          shell={props.shell}
          person={person()}
          leave={() => {
            setMenuOpen(false);
            focusBrowse();
          }}
        />
      </Show>
    </group>
  );
}
