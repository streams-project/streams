// Notifications feed for 16:9 television (`target === "screen" && screen === "notifications"`).
//
// Port of `apps/android/surfaces/tv/src/main/java/streams/tv/notifications/{Notices.java,Spot.java,NoticesView.java}`:
//   * Fetches `/v1/notifications` (and paginates via `cursor` as focus approaches the end).
//   * Displays full-width rounded notification cards (`1660x261`, `ROUND.card`) with 459x261
//     stills, localized `notification.*` kind, title name (white unread, muted read), formatted
//     date, and a full-card 3 px white focus outline matching Android TV and Apple TV.
//   * OK marks the item read via `POST /v1/notifications/read` and navigates to `titleAddress`.
//   * RTL-aware via `across` / `lineStart`.

import { For, Show, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE, titleAddress } from "../api";
import { wide } from "../art";
import type { NoticeItem } from "../contract";
import { decodeNotifications } from "../decode";
import { encodeNotificationRead } from "../encode";
import type { Word } from "../keys";
import {
  COLOUR,
  FOCUS_RING,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  SUB_EDGE,
  across,
  lineStart,
} from "../numbers";
import { NOTIFICATIONS_LAYOUT } from "../parts";
import type { Shell } from "../ports";
import { KEY, dayWords, say, sayBoth } from "../words";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

const VISIBLE_ROWS = NOTIFICATIONS_LAYOUT.visibleRows;

function kindWord(kind: string, words: Record<string, string>): string {
  switch (kind) {
    case "coming":
      return say(words, KEY.notificationComing);
    case "reminder_live":
      return say(words, KEY.notificationReminderLive);
    case "new_arrival":
      return say(words, KEY.notificationNewArrival);
    case "new_season":
      return say(words, KEY.notificationNewSeason);
    case "new_episode":
      return say(words, KEY.notificationNewEpisode);
    default:
      return "";
  }
}

export function Notifications(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const rtl = () => seen().rtl;
  const words = () => seen().words;
  const scale = () => words()[KEY.textScale] ?? "1";

  const [items, setItems] = createSignal<NoticeItem[]>([]);
  const [cursor, setCursor] = createSignal<string | null>(null);
  const [loaded, setLoaded] = createSignal(false);
  const [at, setAt] = createSignal(0);
  let loadingMore = false;

  function fetchPage(nextCursor: string | null): void {
    if (loadingMore) return;
    loadingMore = true;
    props.shell.ask(ROUTE.notifications(nextCursor), (status, body) => {
      loadingMore = false;
      setLoaded(true);
      if (status < 200 || status > 299) return;
      try {
        const page = decodeNotifications(body);
        setItems((prev) => (nextCursor ? [...prev, ...(page.items ?? [])] : (page.items ?? [])));
        setCursor(page.cursor ?? null);
      } catch {
        // Ignore malformed notifications payload.
      }
    });
  }

  onMount(() => {
    fetchPage(null);
  });

  function maybeLoadMore(): void {
    const next = cursor();
    if (next && at() >= items().length - VISIBLE_ROWS) {
      fetchPage(next);
    }
  }

  function openSelected(): void {
    const item = items()[at()];
    if (!item) return;
    if (item.unread) {
      setItems((prev) => prev.map((row) => (row.id === item.id ? { ...row, unread: false } : row)));
      props.shell.send("POST", ROUTE.notificationsRead(), encodeNotificationRead({ up_to: item.id }), () => {});
    }
    props.shell.go(titleAddress(item.tile.title));
  }

  function read(word: Word): boolean {
    const list = items();
    switch (word) {
      case "back":
      case "left":
        props.shell.back();
        return true;
      case "up":
        if (at() > 0) setAt(at() - 1);
        return true;
      case "down":
        if (at() + 1 < list.length) {
          setAt(at() + 1);
          maybeLoadMore();
        }
        return true;
      case "ok":
        openSelected();
        return true;
      default:
        return false;
    }
  }

  function says(): string {
    const item = items()[at()];
    if (!item) {
      return sayBoth(say(words(), KEY.notificationsTitle), say(words(), KEY.notificationsEmpty));
    }
    return sayBoth(item.tile.name, kindWord(item.kind, words()));
  }

  const { ref } = screenRemote({ read, rtl, says });

  const windowStart = createMemo(() => {
    const list = items();
    return Math.max(0, Math.min(at(), Math.max(0, list.length - VISIBLE_ROWS)));
  });

  const visible = createMemo(() => {
    const start = windowStart();
    return items().slice(start, start + VISIBLE_ROWS);
  });

  const L = NOTIFICATIONS_LAYOUT;

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      <label
        text={say(words(), KEY.notificationsTitle)}
        translation={[SUB_EDGE, L.headingY]}
        width={L.cardWide}
        horizAlign={lineStart(rtl())}
        font={scaledFont("large", true, scale())}
        color={COLOUR.text}
      />

      <Show
        when={items().length > 0}
        fallback={
          <Show when={loaded()}>
            <label
              text={say(words(), KEY.notificationsEmpty)}
              translation={[SUB_EDGE, 260]}
              width={L.cardWide}
              horizAlign={lineStart(rtl())}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.muted}
            />
          </Show>
        }
      >
        <group translation={[0, L.firstY]}>
          <For each={visible()}>
            {(item: NoticeItem, idx: () => number) => {
              const focused = () => windowStart() + idx() === at();
              const stillUrl = () => wide(item.tile.images, L.stillWide) ?? "";
              return (
                <group translation={[SUB_EDGE, idx() * L.step]}>
                  {/* Full-width rounded card plate matching Android TV (`NoticesView.java`) and Apple TV (`Notices.swift`). */}
                  <rectangle
                    width={L.cardWide}
                    height={L.stillHigh}
                    color={COLOUR.raised}
                    effect={<effect borderRadius={ROUND.card} />}
                  />
                  <group translation={[across(0, L.stillWide, rtl(), L.cardWide), 0]}>
                    <rectangle
                      width={L.stillWide}
                      height={L.stillHigh}
                      color={COLOUR.surface}
                      effect={<effect borderRadius={ROUND.card} />}
                    />
                    <Show when={stillUrl() !== ""}>
                      <poster
                        width={L.stillWide}
                        height={L.stillHigh}
                        loadWidth={L.stillWide}
                        loadHeight={L.stillHigh}
                        loadDisplayMode="scaleToZoom"
                        audioGuideText={item.tile.name}
                        shaderCompatible={true}
                        effect={<effect borderRadius={ROUND.card} />}
                        uri={stillUrl()}
                      />
                    </Show>
                  </group>

                  <group translation={[across(L.wordsAt, L.wordsWide, rtl(), L.cardWide), L.wordsTop]}>
                    <label
                      text={kindWord(item.kind, words())}
                      translation={[0, 0]}
                      width={L.wordsWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={1}
                      font={scaledFont("small", true, scale())}
                      color={COLOUR.accent}
                    />
                    <label
                      text={item.tile.name}
                      translation={[0, 44]}
                      width={L.wordsWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={1}
                      font={scaledFont("large", true, scale())}
                      color={item.unread ? COLOUR.text : COLOUR.muted}
                    />
                    <label
                      text={dayWords(item.date, seen().language, words()[KEY.digits])}
                      translation={[0, 108]}
                      width={L.wordsWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={1}
                      font={scaledFont("small", false, scale())}
                      color={COLOUR.muted}
                    />
                  </group>

                  {/* Full-card 3 px white focus outline drawn on top so the thumbnail never covers it. */}
                  <Show when={focused()}>
                    <rectangle
                      width={L.cardWide}
                      height={L.stillHigh}
                      color={COLOUR.none}
                      effect={
                        <effect
                          borderRadius={ROUND.card}
                          borderWidth={FOCUS_RING}
                          borderColor={COLOUR.focus}
                        />
                      }
                    />
                  </Show>
                </group>
              );
            }}
          </For>
        </group>
      </Show>
    </group>
  );
}
