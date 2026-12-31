// Search: 7-across on-screen keyboard and genres on the left, suggestions and 4-across posters on
// the right (`side-search.jpg`, `Search.kt`, `LetterGrid.kt`).
//
// Recommendations before anything is typed come from `GET /v1/screens/search` (`ecf5dc8c`). On a
// server that returns 404, the page renders cleanly without recommendations and never falls back
// to `/v1/screens/home`.

import { For, Show, createMemo, createSignal, onCleanup, onMount } from "@roku-sdk/solid";

import { ROUTE, tabAddress, titleAddress } from "../api";
import { ADDRESS, type NavItem, type Tile } from "../contract";
import { decodeScreen, decodeSuggestions } from "../decode";
import {
  SEARCH_ACROSS,
  SEARCH_CELL,
  SEARCH_GENRES_LIMIT,
  SEARCH_GENRES_WIDE,
  SEARCH_GRID_Y,
  SEARCH_HEADING_Y,
  SEARCH_RESULTS_WITH_SUGGEST_Y,
  SEARCH_RESULTS_Y,
  SEARCH_RIGHT_WIDE,
  SEARCH_RIGHT_X,
  SEARCH_SETTLE_MS,
  SEARCH_STEP,
  SEARCH_SUGGEST_GAP,
  SEARCH_SUGGEST_HIGH,
  SEARCH_SUGGEST_Y,
  SEARCH_TAB,
  SearchState,
  recommendedFromScreen,
  tilesFromSearchScreen,
  type ColRange,
  type LetterKeys,
  type LetterPlace,
  type SearchContext,
  type TopKey,
} from "../focus";
import { ICON, icon } from "../icons";
import type { Word } from "../keys";
import {
  COLOUR,
  PAGE_EDGE,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  across,
  lineStart,
} from "../numbers";
import { white } from "../parts";
import type { Shell, Stop } from "../ports";
import { eligible } from "../tier";
import { textWide } from "../type";
import { KEY, fill, number as formatNumber, say } from "../words";
import { PosterGrid } from "./PosterGrid";
import { ProfileMenu } from "./ProfileMenu";
import { TopBar, tabsOf } from "./TopBar";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

const GENRE_HIGH = 56;
const GENRE_GAP = 6;
const GRID_WIDE = SEARCH_ACROSS * SEARCH_STEP - 4;

/** Keeps Search state across Back navigation from an opened title page (`Search.kt:59`). */
const keptSearch = new Map<string, SearchState>();

const letterCellsCache = new WeakMap<LetterKeys, { line: number; col: number; letter: string }[]>();

function letterCellsOf(keys: LetterKeys): { line: number; col: number; letter: string }[] {
  const hit = letterCellsCache.get(keys);
  if (hit !== undefined) return hit;
  const out: { line: number; col: number; letter: string }[] = [];
  for (let line = 1; line < keys.lines; line++) {
    for (let col = 0; col < SEARCH_ACROSS; col++) {
      const ch = keys.at(line, col);
      if (ch !== null) out.push({ line, col, letter: ch });
    }
  }
  letterCellsCache.set(keys, out);
  return out;
}

function LetterGridView(props: {
  focus: LetterPlace | null;
  keys: LetterKeys;
  digits: string;
  rtl: boolean;
  scale?: string;
}) {
  const topOriginX = (): number => across(PAGE_EDGE, GRID_WIDE, props.rtl, SCREEN_WIDE);
  const cellX = (col: number, wide: number): number =>
    across(col * SEARCH_STEP, wide, props.rtl, GRID_WIDE);

  const letterCells = createMemo(() => letterCellsOf(props.keys));

  return (
    <group translation={[topOriginX(), SEARCH_GRID_Y]}>
      <For each={props.keys.parts as ColRange[]}>
        {(range: ColRange, index: () => number) => {
          const kind = (): TopKey => props.keys.tops[index()]!;
          const wide = (): number => (range.last - range.first + 1) * SEARCH_STEP - 4;
          const on = (): boolean =>
            props.focus !== null &&
            props.focus.line === 0 &&
            props.focus.column >= range.first &&
            props.focus.column <= range.last;
          const ink = (): string => (on() ? COLOUR.background : white(75));
          return (
            <group translation={[cellX(range.first, wide()), 0]}>
              <rectangle
                width={wide()}
                height={SEARCH_CELL}
                color={on() ? COLOUR.focus : white(10)}
                effect={<effect borderRadius={ROUND.key} />}
              />
              <Show
                when={kind() === "digits"}
                fallback={
                  <poster
                    width={34}
                    height={34}
                    translation={[Math.round((wide() - 34) / 2), Math.round((SEARCH_CELL - 34) / 2)]}
                    blendColor={ink()}
                    uri={icon(
                      kind() === "space"
                        ? ICON.space
                        : kind() === "globe"
                          ? ICON.globe
                          : ICON.erase,
                    )}
                  />
                }
              >
                <label
                  text={props.keys.switchWord}
                  width={wide()}
                  height={SEARCH_CELL}
                  horizAlign="center"
                  vertAlign="center"
                  font={scaledFont("small", true, props.scale)}
                  color={ink()}
                />
              </Show>
            </group>
          );
        }}
      </For>
      <For each={letterCells()}>
        {(cell: { line: number; col: number; letter: string }) => {
          const on = (): boolean =>
            props.focus !== null &&
            props.focus.line === cell.line &&
            props.focus.column === cell.col;
          return (
            <group translation={[cellX(cell.col, SEARCH_CELL), cell.line * SEARCH_STEP]}>
              <rectangle
                width={SEARCH_CELL}
                height={SEARCH_CELL}
                color={on() ? COLOUR.focus : white(10)}
                effect={<effect borderRadius={ROUND.key} />}
              />
              <label
                text={formatNumber(cell.letter, props.digits)}
                width={SEARCH_CELL}
                height={SEARCH_CELL}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("medium", on(), props.scale)}
                color={on() ? COLOUR.background : white(75)}
              />
            </group>
          );
        }}
      </For>
    </group>
  );
}

export function Search(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const profileKey = `${seen().server}|${seen().active ?? ""}`;
  let state = keptSearch.get(profileKey);
  if (state === undefined) {
    state = new SearchState();
    keptSearch.set(profileKey, state);
  }
  const search = state;

  const [tick, setTick] = createSignal(0);
  const [menuOpen, setMenuOpen] = createSignal(false);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  let debounceTimer: Stop | null = null;
  const clearDebounce = (): void => {
    if (debounceTimer !== null) {
      debounceTimer.stop();
      debounceTimer = null;
    }
  };

  const tabs = createMemo(() => tabsOf(seen().nav));
  const genres = createMemo(() =>
    seen().nav.filter((item) => item.screen === "genre").slice(0, SEARCH_GENRES_LIMIT),
  );
  const person = createMemo(() => {
    const all = seen().profiles;
    return all.find((one) => one.id === seen().active) ?? all[0] ?? null;
  });
  const blocked = (): readonly string[] | undefined => seen().limits?.blocked_titles;
  const allowed = (tiles: Tile[]): Tile[] =>
    tiles.filter((tile) => eligible(seen().tier, tile, blocked()));

  function context(): SearchContext {
    return {
      tabs: tabs(),
      genres: genres(),
      words: seen().words,
      rtl: seen().rtl,
      hasWho: seen().profiles.length > 0,
      // No bell on Search, as Android TV (`Search.kt` TopBar) and Apple TV (`bell: false`) draw it.
      hasBell: false,
      ...(person()?.name !== undefined ? { personName: person()!.name } : {}),
    };
  }

  function fetchSuggestions(rawQuery: string): void {
    const gen = search.nextSuggestGeneration();
    props.shell.ask(ROUTE.searchSuggest(rawQuery), (status, body) => {
      if (status < 200 || status > 299) {
        search.landSuggestions(gen, []);
        bump();
        return;
      }
      try {
        const parsed = decodeSuggestions(body);
        search.landSuggestions(gen, parsed.items ?? []);
      } catch {
        search.landSuggestions(gen, []);
      }
      bump();
    });
  }

  function fetchSearch(rawQuery: string, focusIfLetters = false): void {
    const trimmed = rawQuery.trim();
    const gen = search.nextSearchGeneration();
    if (trimmed === "") {
      search.results = [];
      search.result = 0;
      search.loadState = "idle";
      bump();
      return;
    }
    search.loadState = "loading";
    bump();
    props.shell.ask(ROUTE.search(trimmed), (status, body) => {
      if (status < 200 || status > 299) {
        search.landResults(gen, [], false);
        bump();
        return;
      }
      try {
        const parsed = decodeScreen(body);
        search.landResults(gen, allowed(tilesFromSearchScreen(parsed)), focusIfLetters);
      } catch {
        search.landResults(gen, [], false);
      }
      bump();
    });
  }

  function scheduleQuery(nextText: string): void {
    clearDebounce();
    const trimmed = nextText.trim();
    search.invalidateSuggestions();
    const run = (): void => {
      debounceTimer = null;
      if (trimmed === "") {
        fetchSuggestions("");
      } else {
        fetchSuggestions(trimmed);
        fetchSearch(trimmed, false);
      }
    };
    if (props.shell.after !== undefined) {
      debounceTimer = props.shell.after(SEARCH_SETTLE_MS, run);
    } else {
      run();
    }
  }

  onMount(() => {
    // Load server-recommended search titles from `GET /v1/screens/search` (`ecf5dc8c`).
    // A 404 on an older server simply leaves `offered` empty without falling back to Home.
    if (search.offered.length === 0) {
      props.shell.ask(ROUTE.screen("search"), (status, body) => {
        if (status < 200 || status > 299) return;
        try {
          const parsed = decodeScreen(body);
          const { title, tiles } = recommendedFromScreen(parsed);
          search.landRecommended(title, allowed(tiles));
          bump();
        } catch {
          // Ignore malformed recommendations silently; keyboard remains usable.
        }
      });
    }
    if (!search.initialSuggestStarted) {
      search.initialSuggestStarted = true;
      fetchSuggestions(search.text.trim());
    }
  });

  onCleanup(() => {
    clearDebounce();
    search.invalidateSuggestions();
  });

  function read(word: Word): boolean {
    const did = search.press(word, context());
    bump();
    switch (did.kind) {
      case "text":
        scheduleQuery(did.query);
        return true;
      case "activate_suggestion":
        clearDebounce();
        fetchSearch(did.query, true);
        return true;
      case "open_who":
        setMenuOpen(true);
        return true;
      case "open_notifications":
        props.shell.go(ADDRESS.NOTIFICATIONS);
        return true;
      case "go_tab":
        props.shell.go(tabAddress(did.item.screen, did.item.genre));
        return true;
      case "go_genre":
        props.shell.go(ADDRESS.GENRE + did.genre);
        return true;
      case "open_title":
        props.shell.go(titleAddress(did.title));
        return true;
      case "back":
        props.shell.back();
        return true;
      case "moved":
        return true;
      default:
        return true;
    }
  }

  const { ref, focus: focusSearch } = screenRemote({
    read,
    rtl: () => seen().rtl,
    says: () => {
      void tick();
      return search.saying(context());
    },
  });

  const keys = createMemo(() => {
    void tick();
    return search.keys(seen().words, seen().rtl);
  });
  const showSug = createMemo(() => {
    void tick();
    return search.showSuggestions();
  });
  const shown = createMemo(() => {
    void tick();
    return search.shown();
  });
  const zone = createMemo(() => {
    void tick();
    return search.zone;
  });
  const activeTabFocus = createMemo(() => {
    void tick();
    return search.zone === "top" ? search.tab : -1;
  });
  const heading = createMemo(() => {
    void tick();
    return search.heading(seen().words);
  });
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digitsScript = (): string => seen().words[KEY.digits] ?? "latn";
  const rtl = (): boolean => seen().rtl;

  const suggestionWindow = createMemo(() => {
    void tick();
    const list = search.suggestions;
    const scaleN = Number(scale());
    const factor = Number.isFinite(scaleN) && scaleN > 1 ? Math.min(scaleN, 1.35) : 1;
    // Scroll window starting from focused suggestion when it would overflow the 1280 px strip
    const wides = list.map((item) => Math.round(textWide(item, 26) * factor) + 48);
    let start = 0;
    if (search.zone === "suggestions") {
      let acc = 0;
      for (let i = 0; i <= search.suggestion; i++) acc += (wides[i] ?? 0) + SEARCH_SUGGEST_GAP;
      while (acc > SEARCH_RIGHT_WIDE && start < search.suggestion) {
        acc -= (wides[start] ?? 0) + SEARCH_SUGGEST_GAP;
        start += 1;
      }
    }
    const items: string[] = [];
    const places: { index: number; x: number; wide: number }[] = [];
    let cursor = 0;
    for (let i = start; i < list.length; i++) {
      const w = wides[i]!;
      if (cursor + w > SEARCH_RIGHT_WIDE && items.length > 0) break;
      items.push(list[i]!);
      places.push({
        index: i,
        x: across(SEARCH_RIGHT_X + cursor, w, rtl(), SCREEN_WIDE),
        wide: w,
      });
      cursor += w + SEARCH_SUGGEST_GAP;
    }
    return { items, places };
  });

  const isEmpty = createMemo(() => {
    void tick();
    return search.text.trim() !== "" && search.loadState === "empty" && search.results.length === 0;
  });
  const isLoading = createMemo(() => {
    void tick();
    return search.text.trim() !== "" && search.loadState === "loading";
  });

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <TopBar
        tabs={tabs()}
        active={SEARCH_TAB}
        focus={activeTabFocus()}
        person={person()}
        server={seen().server}
        words={seen().words}
        showBell={false}
        rtl={rtl()}
      />
      {/* Left column: 7-across keyboard + up to 6 genre shortcuts below. */}
      <LetterGridView
        focus={zone() === "letters" ? search.place : null}
        keys={keys()}
        digits={digitsScript()}
        rtl={rtl()}
        scale={scale()}
      />
      <group
        translation={[
          across(PAGE_EDGE, SEARCH_GENRES_WIDE, rtl(), SCREEN_WIDE),
          SEARCH_GRID_Y + keys().high + 18,
        ]}
      >
        <For each={genres()}>
          {(item: NavItem, index: () => number) => {
            const on = (): boolean => zone() === "genres" && search.genre === index();
            return (
              <group translation={[0, index() * (GENRE_HIGH + GENRE_GAP)]}>
                <rectangle
                  width={SEARCH_GENRES_WIDE}
                  height={GENRE_HIGH}
                  color={on() ? COLOUR.focus : COLOUR.none}
                  effect={<effect borderRadius={ROUND.button(GENRE_HIGH)} />}
                />
                <label
                  text={item.label}
                  translation={[24, 0]}
                  width={SEARCH_GENRES_WIDE - 48}
                  height={GENRE_HIGH}
                  horizAlign={lineStart(rtl())}
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont("small", on(), scale())}
                  color={on() ? COLOUR.background : COLOUR.text}
                />
              </group>
            );
          }}
        </For>
      </group>
      {/* Right column: typed query or server recommendations title. */}
      <label
        text={heading()}
        translation={[across(SEARCH_RIGHT_X, SEARCH_RIGHT_WIDE, rtl(), SCREEN_WIDE), SEARCH_HEADING_Y]}
        width={SEARCH_RIGHT_WIDE}
        horizAlign={lineStart(rtl())}
        maxLines={1}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />
      {/* Type-ahead suggestion pills. */}
      <Show when={showSug()}>
        <group>
          <For each={suggestionWindow().items}>
            {(item: string, localIdx: () => number) => {
              const place = () => suggestionWindow().places[localIdx()] ?? { index: 0, x: SEARCH_RIGHT_X, wide: 80 };
              const on = (): boolean => zone() === "suggestions" && search.suggestion === place().index;
              return (
                <group translation={[place().x, SEARCH_SUGGEST_Y]}>
                  <rectangle
                    width={place().wide}
                    height={SEARCH_SUGGEST_HIGH}
                    color={on() ? COLOUR.focus : COLOUR.tabHere}
                    effect={<effect borderRadius={ROUND.button(SEARCH_SUGGEST_HIGH)} />}
                  />
                  <label
                    text={item}
                    width={place().wide}
                    height={SEARCH_SUGGEST_HIGH}
                    horizAlign="center"
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont("small", on(), scale())}
                    color={on() ? COLOUR.background : COLOUR.text}
                  />
                </group>
              );
            }}
          </For>
        </group>
      </Show>
      {/* Right results area: clean blank while loading, explicit empty message on 0 matches, else 4-across grid. */}
      <Show when={!isLoading()}>
        <Show
          when={!isEmpty()}
          fallback={
            <label
              text={fill(say(seen().words, KEY.searchEmpty), "query", search.text.trim())}
              translation={[
                across(SEARCH_RIGHT_X, SEARCH_RIGHT_WIDE, rtl(), SCREEN_WIDE),
                (showSug() ? SEARCH_RESULTS_WITH_SUGGEST_Y : SEARCH_RESULTS_Y) + 120,
              ]}
              width={SEARCH_RIGHT_WIDE}
              horizAlign={lineStart(rtl())}
              wrap={true}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.muted}
            />
          }
        >
          <PosterGrid
            tiles={shown()}
            focus={zone() === "results" ? search.result : -1}
            left={SEARCH_RIGHT_X}
            top={showSug() ? SEARCH_RESULTS_WITH_SUGGEST_Y : SEARCH_RESULTS_Y}
            words={seen().words}
            rtl={rtl()}
          />
        </Show>
      </Show>
      <Show when={menuOpen()}>
        <ProfileMenu
          shell={props.shell}
          person={person()}
          leave={() => {
            setMenuOpen(false);
            focusSearch();
          }}
        />
      </Show>
    </group>
  );
}
