// Who is watching, search, the tabs and the mark, at the top of every signed in page.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/browse/TopBar.kt`. The bar draws
// and nothing else: which tab the remote is on is the page's state, handed in as `focus`.
//
// `words` is here for the two parts that are a picture and nothing else - the profile and search -
// because a picture with no words is unreachable from a remote. The tabs carry the names the server
// sent with them, and the mark is decoration. (`TopBar.kt:63-70`)
//
// OPEN: the mark. Every other surface draws `{server}/mark.svg`
// (`apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Header.kt:87`,
// the deleted television page's `topbar.js` (gone 2026-11-12; `apps/android/surfaces/tv/.../TopBar.kt:37-39` holds these numbers)) and the brand ships SVG
// (`brand/streams/README.md:8-9`). Whether a Roku Poster reads SVG at all was not established, so
// the address below asks for PNG. Either the server grows one or the package carries it.
//
// The search glyph is not a server address: it is a name from the shared icon set, through
// `src/icons.ts`. Nothing produces the file yet - see that file.

import { For, Show, createMemo } from "@roku-sdk/solid";

import type { NavItem, Profile } from "../contract";
import {
  BAR_CARET,
  BAR_COUNT_HIGH,
  BAR_HIGH,
  BAR_MID,
  BELL_X,
  COLOUR,
  ROUND,
  FACE,
  FOCUS_RING,
  MARK_X,
  PAGE_EDGE,
  SEARCH_X,
  TABS_X,
  TAB_GAP,
  TAB_INSET,
  TAB_LIMIT,
  TAB_SIZE,
  across,
} from "../numbers";
import { ICON, icon } from "../icons";
import { faceColour } from "../parts";
import { textWide } from "../type";
import { KEY, fill, number as formatNumber, say } from "../words";
import { BELL_TAB, SEARCH_TAB, WHO_TAB } from "../focus";
import { scaledFont } from "./TypeFace";

/** The tabs that fit the bar. Genres live on their own pages. (`TopBar.kt:42`) */
export function tabsOf(nav: NavItem[]): NavItem[] {
  return nav.filter((item) => item.screen !== "genre").slice(0, TAB_LIMIT);
}

/**
 * How wide a tab's pill is: its word, with the inset on each side.
 */
function tabWide(label: string, scale = "1"): number {
  const n = Number(scale);
  const factor = Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  return Math.round(textWide(label, Math.max(TAB_SIZE, 30)) * 1.06 * factor) + TAB_INSET * 2;
}

function Tab(props: { item: NavItem; active: boolean; on: boolean; x: number; wide: number; scale?: string }) {
  const back = (): string => {
    if (props.on) return COLOUR.focus;
    if (props.active) return COLOUR.tabHere;
    return COLOUR.none;
  };
  return (
    <group translation={[props.x, BAR_MID - BAR_HIGH / 2]}>
      <rectangle
        width={props.wide}
        height={BAR_HIGH}
        color={back()}
        effect={<effect borderRadius={ROUND.button(BAR_HIGH)} />}
      />
      <label
        text={props.item.label}
        width={props.wide}
        height={BAR_HIGH}
        horizAlign="center"
        vertAlign="center"
        font={scaledFont("medium", props.on || props.active, props.scale)}
        color={props.on ? COLOUR.background : COLOUR.text}
      />
    </group>
  );
}

export function TopBar(props: {
  tabs: NavItem[];
  active: number;
  /** Which part the remote is on, or -1 when it is elsewhere on the page. */
  focus: number;
  person: Profile | null;
  server: string;
  words: Record<string, string>;
  /** True when signed in so the Notifications bell appears beside the brand mark (`BarView.java:68`). */
  showBell?: boolean;
  /** Unread notification count from `/v1/notifications/count`; draws a badge pill on the bell when > 0. */
  unread?: number;
  /**
   * True on a right to left page. The bar turns about the screen's middle - the face and search at
   * the right, the tabs running leftwards, the bell and mark at the left - so the turned arrows
   * walk it the way it is drawn. (`TopBar.kt`, laid out by Compose in `LayoutDirection.Rtl`)
   */
  rtl?: boolean;
}) {
  const scale = (): string => props.words[KEY.textScale] ?? "1";
  const rtl = (): boolean => props.rtl === true;
  const digits = (): string => props.words[KEY.digits] ?? "latn";
  const unreadCount = (): number => Math.max(0, Math.trunc(props.unread ?? 0));
  const unreadLabel = (): string =>
    unreadCount() > 99 ? `${formatNumber(99, digits())}+` : formatNumber(unreadCount(), digits());
  const unreadWide = (): number =>
    Math.max(BAR_COUNT_HIGH, textWide(unreadLabel(), 20) + 16);
  const tabLimitX = (): number => (props.showBell === true ? BELL_X : MARK_X) - TAB_GAP;
  const places = createMemo((): { x: number; wide: number }[] => {
    const count = props.tabs.length;
    if (count === 0) return [];
    const available = Math.max(200, tabLimitX() - TABS_X);
    const natural = props.tabs.map((item) => tabWide(item.label, scale()));
    const gapTotal = TAB_GAP * Math.max(0, count - 1);
    const sum = natural.reduce((acc, w) => acc + w, 0) + gapTotal;
    // Shrink pill horizontal inset only when localized/scaled labels would otherwise collide with the Bell/Mark.
    const ratio = sum > available ? (available - gapTotal) / Math.max(1, sum - gapTotal) : 1;
    let x = TABS_X;
    return props.tabs.map((_item, at) => {
      const wide = Math.max(64, Math.floor(natural[at]! * ratio));
      const place = { x: across(x, wide, rtl()), wide };
      x += wide + TAB_GAP;
      return place;
    });
  });
  const searchBack = (): string => {
    if (props.focus === SEARCH_TAB) return COLOUR.focus;
    if (props.active === SEARCH_TAB) return COLOUR.tabHere;
    return COLOUR.none;
  };
  const bellGuide = (): string => {
    const count = unreadCount();
    if (count > 0) {
      const template = say(props.words, KEY.sayNotificationsUnread);
      if (template !== "") return fill(template, "count", formatNumber(count, digits()));
    }
    return say(props.words, KEY.notificationsTitle);
  };
  return (
    <group>
      {/* Who is watching: avatar + drop-down caret beside it (`02-home-first-screen-hero-1920x1080.jpg`, `TopBar.kt`). */}
      <group translation={[across(PAGE_EDGE - FOCUS_RING, FACE + FOCUS_RING * 2, rtl()), BAR_MID - FACE / 2 - FOCUS_RING]}>
        <rectangle
          width={FACE + FOCUS_RING * 2}
          height={FACE + FOCUS_RING * 2}
          color={props.focus === WHO_TAB ? COLOUR.focus : COLOUR.none}
          effect={<effect borderRadius={ROUND.compact + FOCUS_RING} />}
        />
        <rectangle
          translation={[FOCUS_RING, FOCUS_RING]}
          width={FACE}
          height={FACE}
          color={faceColour(props.person)}
          effect={<effect borderRadius={ROUND.compact} />}
        />
        <Show when={props.person} keyed>
          {(person: Profile) => (
            <Show
              when={person.avatar && person.avatar.startsWith("http") ? person.avatar : person.avatar && person.avatar.startsWith("/") ? `${props.server}${person.avatar}` : null}
              keyed
              fallback={
                <label
                  text={person.name.slice(0, 1).toUpperCase()}
                  translation={[FOCUS_RING, FOCUS_RING]}
                  width={FACE}
                  height={FACE}
                  horizAlign="center"
                  vertAlign="center"
                  font={scaledFont("small", true)}
                  color={COLOUR.text}
                />
              }
            >
              {(avatarUrl: string) => (
                <poster
                  width={FACE}
                  height={FACE}
                  loadWidth={FACE}
                  loadHeight={FACE}
                  translation={[FOCUS_RING, FOCUS_RING]}
                  audioGuideText={person.name}
                  blendColor={COLOUR.text}
                  shaderCompatible={true}
                  effect={<effect borderRadius={ROUND.compact} />}
                  uri={avatarUrl}
                />
              )}
            </Show>
          )}
        </Show>
      </group>
      <Show when={props.person !== null}>
        <poster
          width={BAR_CARET + 4}
          height={BAR_CARET + 4}
          translation={[across(PAGE_EDGE + FACE + 10, BAR_CARET + 4, rtl()), Math.round(BAR_MID - (BAR_CARET + 4) / 2)]}
          blendColor={props.focus === WHO_TAB ? COLOUR.focus : COLOUR.text}
          uri={icon(ICON.caretDown)}
        />
      </Show>
      {/* Search. A picture with no words, so it carries the key's word. */}
      <group translation={[across(SEARCH_X, BAR_HIGH, rtl()), BAR_MID - BAR_HIGH / 2]}>
        <rectangle
          width={BAR_HIGH}
          height={BAR_HIGH}
          color={searchBack()}
          effect={<effect borderRadius={ROUND.button(BAR_HIGH)} />}
        />
        <poster
          width={34}
          height={34}
          translation={[(BAR_HIGH - 34) / 2, (BAR_HIGH - 34) / 2]}
          audioGuideText={say(props.words, KEY.navSearch)}
          blendColor={props.focus === SEARCH_TAB ? COLOUR.background : COLOUR.text}
          uri={icon(ICON.search)}
        />
      </group>
      <For each={props.tabs}>
        {(item: NavItem, index: () => number) => {
          const place = (): { x: number; wide: number } => places()[index()] ?? { x: TABS_X, wide: 64 };
          return (
            <Tab
              item={item}
              active={index() === props.active}
              on={index() === props.focus}
              x={place().x}
              wide={place().wide}
              scale={scale()}
            />
          );
        }}
      </For>
      {/* Notifications bell beside the mark when signed in (`BarView.java:144-150`). */}
      <Show when={props.showBell === true}>
        <group translation={[across(BELL_X, BAR_HIGH, rtl()), BAR_MID - BAR_HIGH / 2]}>
          <rectangle
            width={BAR_HIGH}
            height={BAR_HIGH}
            color={props.focus === BELL_TAB ? COLOUR.focus : COLOUR.none}
            effect={<effect borderRadius={ROUND.button(BAR_HIGH)} />}
          />
          <poster
            width={34}
            height={34}
            translation={[(BAR_HIGH - 34) / 2, (BAR_HIGH - 34) / 2]}
            audioGuideText={bellGuide()}
            blendColor={props.focus === BELL_TAB ? COLOUR.background : COLOUR.text}
            uri={icon(ICON.bell)}
          />
          <Show when={unreadCount() > 0}>
            <group
              translation={[
                across(BAR_HIGH - unreadWide() + 8, unreadWide(), rtl(), BAR_HIGH),
                -6,
              ]}
            >
              <rectangle
                width={unreadWide()}
                height={BAR_COUNT_HIGH}
                color={COLOUR.accent}
                effect={<effect borderRadius={ROUND.button(BAR_COUNT_HIGH)} />}
              />
              <label
                text={unreadLabel()}
                width={unreadWide()}
                height={BAR_COUNT_HIGH}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("small", true)}
                color={COLOUR.text}
              />
            </group>
          </Show>
        </group>
      </Show>
      {/* The mark: the same on every page, and it says nothing a viewer needs. (`TopBar.kt:117`) */}
      <poster
        uri={`${props.server}/mark.png`}
        width={BAR_HIGH}
        height={BAR_HIGH}
        loadWidth={BAR_HIGH}
        loadHeight={BAR_HIGH}
        translation={[across(MARK_X, BAR_HIGH, rtl()), BAR_MID - BAR_HIGH / 2]}
      />
    </group>
  );
}
