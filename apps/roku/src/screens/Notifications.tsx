// Notifications feed for 16:9 television (`target === "screen" && screen === "notifications"`).
//
// Port of `apps/android/surfaces/tv/src/main/java/streams/tv/notifications/{Notices.java,Spot.java,NoticesView.java}`:
//   * Fetches `/v1/notifications` (and paginates via `cursor` as focus approaches the end).
//   * Displays rounded 459x261 stills (`ROUND.card`) with crisp concentric focus ring, unread
//     accent dot, localized `notification.*` kind, title name, and date.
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
import type { Shell } from "../ports";
import { KEY, dayWords, say, sayBoth } from "../words";
import { scaledFont, screenRemote } from "./remote";

const STILL_WIDE = 459;
const STILL_HIGH = 261;
const ROW_GAP = 25;
const ROW_STEP = STILL_HIGH + ROW_GAP;
const LIST_TOP = 186;
const VISIBLE_ROWS = 3;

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

  const visible = createMemo(() => {
    const list = items();
    const start = Math.max(0, Math.min(at(), Math.max(0, list.length - VISIBLE_ROWS)));
    return list.slice(start, start + VISIBLE_ROWS).map((item, idx) => ({ item, realIndex: start + idx }));
  });

  const textColStart = SUB_EDGE + STILL_WIDE + 42;
  const textColWide = SCREEN_WIDE - textColStart - SUB_EDGE;

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />

      <label
        text={say(words(), KEY.notificationsTitle)}
        translation={[SUB_EDGE, 78]}
        width={SCREEN_WIDE - SUB_EDGE * 2}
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
              width={SCREEN_WIDE - SUB_EDGE * 2}
              horizAlign={lineStart(rtl())}
              font={scaledFont("medium", false, scale())}
              color={COLOUR.muted}
            />
          </Show>
        }
      >
        <group translation={[0, LIST_TOP]}>
          <For each={visible()}>
            {(row: { item: NoticeItem; realIndex: number }, idx: () => number) => {
              const focused = () => row.realIndex === at();
              const stillUrl = () => wide(row.item.tile.images) ?? "";
              return (
                <group translation={[0, idx() * ROW_STEP]}>
                  <group translation={[across(SUB_EDGE, STILL_WIDE, rtl()), 0]}>
                    <rectangle
                      width={STILL_WIDE}
                      height={STILL_HIGH}
                      color={COLOUR.raised}
                      effect={
                        focused()
                          ? <effect borderRadius={ROUND.card} borderWidth={FOCUS_RING} borderColor={COLOUR.focus} />
                          : <effect borderRadius={ROUND.card} />
                      }
                    />
                    <Show when={stillUrl() !== ""}>
                      <poster
                        width={STILL_WIDE}
                        height={STILL_HIGH}
                        loadDisplayMode="scaleToZoom"
                        audioGuideText={row.item.tile.name}
                        shaderCompatible={true}
                        effect={
                          focused()
                            ? <effect borderRadius={ROUND.card} borderWidth={FOCUS_RING} borderColor={COLOUR.focus} />
                            : <effect borderRadius={ROUND.card} />
                        }
                        uri={stillUrl()}
                      />
                    </Show>
                  </group>

                  <group translation={[across(textColStart, textColWide, rtl()), 24]}>
                    <Show when={row.item.unread}>
                      <rectangle
                        translation={[across(0, 14, rtl(), textColWide), 12]}
                        width={14}
                        height={14}
                        color={COLOUR.accent}
                        effect={<effect borderRadius={14 / 2} />}
                      />
                    </Show>
                    <label
                      text={kindWord(row.item.kind, words())}
                      translation={[row.item.unread ? (rtl() ? 0 : 28) : 0, 0]}
                      width={row.item.unread ? textColWide - 28 : textColWide}
                      horizAlign={lineStart(rtl())}
                      font={scaledFont("small", true, scale())}
                      color={row.item.unread ? COLOUR.accent : COLOUR.muted}
                    />
                    <label
                      text={row.item.tile.name}
                      translation={[0, 48]}
                      width={textColWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={2}
                      wrap={true}
                      font={scaledFont("medium", focused(), scale())}
                      color={COLOUR.text}
                    />
                    <label
                      text={dayWords(row.item.date, seen().language, words()[KEY.digits])}
                      translation={[0, 144]}
                      width={textColWide}
                      horizAlign={lineStart(rtl())}
                      font={scaledFont("small", false, scale())}
                      color={COLOUR.muted}
                    />
                  </group>
                </group>
              );
            }}
          </For>
        </group>
      </Show>
    </group>
  );
}
