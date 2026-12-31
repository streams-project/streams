// The Door: the landing screen shown only when `accounts_required` is true and the viewer is signed out.
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/Door.kt` on the 1920x1080 grid.
// Per controlling owner decision `96fbcb2a`:
//   * When `accounts_required` is false, `/` skips the Door altogether (`wait -> home`).
//   * When the Door is shown, the showreel card carries strictly three stops — Help, Sign In, and
//     Get Started — with NO guest Home button.

import { For, Show, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE } from "../api";
import { logo, wide } from "../art";
import { ADDRESS, type TitleDetail } from "../contract";
import { decodePublicTitles } from "../decode";
import type { Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import { PILL, black, white } from "../parts";
import type { Pictures, Shell } from "../ports";
import { textWide } from "../type";
import { KEY, say } from "../words";
import { FactsLine, Pill, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

type DoorStop = "home" | "tab" | "top_sign_in" | "help" | "sign_in" | "join" | "watch";

const SHOWREEL_STOPS: readonly DoorStop[] = ["help", "sign_in", "join"];

const CARD_WIDE = 1542;
const CARD_HIGH = 864;
const CARD_TOP = 169;
const CARD_STEP = 1581;
const CARD_INSET = 74;
const ROW_MID = 104;
const ROW_HIGH = 72;
const LOCKUP_HIGH = 58;

export function Door(props: { shell: Shell; pictures?: Pictures | undefined }) {
  const seen = () => props.shell.seen();
  const pictureOf = (url: string | null | undefined): string | null =>
    props.pictures !== undefined ? props.pictures.of(url) : (url ?? null);

  const [titles, setTitles] = createSignal<TitleDetail[]>([]);
  const [page, setPage] = createSignal(0);
  const [stop, setStop] = createSignal<DoorStop>("join");

  onMount(() => {
    props.shell.ask(ROUTE.publicTrending(), (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        setTitles(decodePublicTitles(body).titles);
      } catch {
        setTitles([]);
      }
    });
  });

  const onTop = (): boolean => {
    const at = stop();
    return at === "home" || at === "tab" || at === "top_sign_in";
  };

  function cardStop(): DoorStop {
    return page() === 0 ? "join" : "watch";
  }

  function showCard(nextPage: number): void {
    const clamped = Math.max(0, Math.min(nextPage, titles().length));
    setPage(clamped);
    setStop(clamped === 0 ? "join" : "watch");
  }

  function read(word: Word): boolean {
    const at = stop();
    const current = page();
    const list = titles();

    if (word === "back") {
      if (onTop()) {
        setStop(cardStop());
        return true;
      }
      if (current > 0) {
        showCard(0);
        return true;
      }
      return false;
    }

    if (onTop()) {
      switch (word) {
        case "left":
          setStop(at === "top_sign_in" ? "tab" : "home");
          return true;
        case "right":
          if (at === "home" && list.length > 0) setStop("tab");
          else if (at === "tab" && current > 0) setStop("top_sign_in");
          return true;
        case "down":
          setStop(cardStop());
          return true;
        case "ok":
          if (at === "home") showCard(0);
          else if (at === "tab") showCard(Math.max(current, 1));
          else props.shell.go(ADDRESS.SIGN_IN);
          return true;
        default:
          return true;
      }
    }

    if (current === 0) {
      const idx = Math.max(0, SHOWREEL_STOPS.indexOf(at));
      switch (word) {
        case "left":
          if (idx > 0) setStop(SHOWREEL_STOPS[idx - 1] ?? "help");
          return true;
        case "right":
          if (idx + 1 < SHOWREEL_STOPS.length) {
            setStop(SHOWREEL_STOPS[idx + 1] ?? "join");
          } else if (list.length > 0) {
            showCard(1);
          }
          return true;
        case "up":
          setStop("home");
          return true;
        case "ok":
          props.shell.go(at === "help" ? ADDRESS.HELP : ADDRESS.SIGN_IN);
          return true;
        default:
          return true;
      }
    }

    switch (word) {
      case "left":
        showCard(current - 1);
        return true;
      case "right":
        if (current < list.length) showCard(current + 1);
        return true;
      case "up":
        setStop("tab");
        return true;
      case "ok":
        props.shell.go(ADDRESS.SIGN_IN);
        return true;
      default:
        return true;
    }
  }

  function says(): string {
    const words = seen().words;
    const at = stop();
    switch (at) {
      case "home":
        return seen().brand;
      case "tab":
        return say(words, KEY.doorTrending);
      case "top_sign_in":
      case "sign_in":
        return say(words, KEY.doorSignIn);
      case "help":
        return say(words, KEY.doorHelp);
      case "join":
        return say(words, KEY.doorJoin);
      case "watch": {
        const activeTitle = titles()[page() - 1];
        const watchWord = say(words, KEY.doorWatch);
        return activeTitle ? `${activeTitle.name}\n${watchWord}` : watchWord;
      }
    }
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl, says });

  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const rtl = (): boolean => seen().rtl;
  const cardBaseX = (): number => (rtl() ? SCREEN_WIDE - PAGE_EDGE - CARD_WIDE : PAGE_EDGE);
  const stepDir = (): number => (rtl() ? -1 : 1);

  function placeTop(xFromStart: number, widePx: number): number {
    return rtl() ? SCREEN_WIDE - xFromStart - widePx : xFromStart;
  }

  function cardX(cardIndex: number): number {
    return cardBaseX() + (cardIndex - page()) * CARD_STEP * stepDir();
  }

  const visibleCards = (): { cardIndex: number; title: TitleDetail }[] => {
    const cur = page();
    const out: { cardIndex: number; title: TitleDetail }[] = [];
    titles().forEach((title, idx) => {
      const cardIndex = idx + 1;
      if (cardIndex >= cur - 1 && cardIndex <= cur + 1) {
        out.push({ cardIndex, title });
      }
    });
    return out;
  };

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      {/* Violet ambient corner glow behind the showreel card (`Door.kt:98-105`) */}
      <rectangle
        width={SCREEN_WIDE}
        height={SCREEN_HIGH}
        color="0x5f28eb00"
        effect={
          <effect
            gradientStyle="linear"
            gradientAngle={rtl() ? 225 : 315}
            gradientColors={["0x5f28eb55", "0x5f28eb14", "0x14141400"]}
          />
        }
      />

      {/* Top row: brand lockup when resting on showreel, or Home circle + Trending tab + Sign In when raised */}
      <Show
        when={onTop() || page() > 0}
        fallback={
          <label
            text={seen().brand}
            translation={[placeTop(PAGE_EDGE, 640), Math.round(ROW_MID - LOCKUP_HIGH / 2)]}
            width={640}
            height={LOCKUP_HIGH}
            horizAlign={rtl() ? "right" : "left"}
            vertAlign="center"
            font={scaledFont("xlarge", true, scale())}
            color={COLOUR.accent}
          />
        }
      >
        <group>
          <group translation={[placeTop(PAGE_EDGE, ROW_HIGH), Math.round(ROW_MID - ROW_HIGH / 2)]}>
            <rectangle
              width={ROW_HIGH}
              height={ROW_HIGH}
              color={stop() === "home" ? COLOUR.focus : white(14)}
              effect={<effect borderRadius={ROUND.button(ROW_HIGH)} />}
            />
            <label
              text={(seen().brand || "•").slice(0, 1)}
              width={ROW_HIGH}
              height={ROW_HIGH}
              horizAlign="center"
              vertAlign="center"
              font={scaledFont("large", true, scale())}
              color={stop() === "home" ? COLOUR.background : COLOUR.text}
            />
          </group>

          <Show when={titles().length > 0}>
            {(() => {
              const tabWord = () => say(seen().words, KEY.doorTrending);
              const tabWide = () => Math.max(160, textWide(tabWord(), 28) + 64);
              const focused = () => stop() === "tab";
              return (
                <group
                  translation={[
                    placeTop(PAGE_EDGE + ROW_HIGH + 16, tabWide()),
                    Math.round(ROW_MID - ROW_HIGH / 2),
                  ]}
                >
                  <rectangle
                    width={tabWide()}
                    height={ROW_HIGH}
                    color={focused() ? COLOUR.focus : page() > 0 ? COLOUR.tabHere : COLOUR.none}
                    effect={<effect borderRadius={ROUND.button(ROW_HIGH)} />}
                  />
                  <label
                    text={tabWord()}
                    width={tabWide()}
                    height={ROW_HIGH}
                    horizAlign="center"
                    vertAlign="center"
                    font={scaledFont("medium", true, scale())}
                    color={focused() ? COLOUR.background : COLOUR.text}
                  />
                </group>
              );
            })()}
          </Show>

          <Show when={page() > 0}>
            {(() => {
              const signWord = () => say(seen().words, KEY.doorSignIn);
              const signWide = () => Math.max(200, textWide(signWord(), 28) + 80);
              const focused = () => stop() === "top_sign_in";
              return (
                <group
                  translation={[
                    placeTop(SCREEN_WIDE - PAGE_EDGE - signWide(), signWide()),
                    Math.round(ROW_MID - ROW_HIGH / 2),
                  ]}
                >
                  <rectangle
                    width={signWide()}
                    height={ROW_HIGH}
                    color={focused() ? COLOUR.focus : white(18)}
                    effect={<effect borderRadius={ROUND.button(ROW_HIGH)} />}
                  />
                  <label
                    text={signWord()}
                    width={signWide()}
                    height={ROW_HIGH}
                    horizAlign="center"
                    vertAlign="center"
                    font={scaledFont("medium", true, scale())}
                    color={focused() ? COLOUR.background : COLOUR.text}
                  />
                </group>
              );
            })()}
          </Show>
        </group>
      </Show>

      {/* Showreel card (`page === 0`, or peeking adjacent) */}
      <Show when={page() <= 1}>
        <group translation={[cardX(0), CARD_TOP]}>
          {/* Subtle light border rim (`CardEdge` 0xFFC4E4FB in `Door.kt:93`) */}
          <rectangle
            translation={[-3, -3]}
            width={CARD_WIDE + 6}
            height={CARD_HIGH + 6}
            color="0xc4e4fb99"
            effect={<effect borderRadius={ROUND.panel + 3} />}
          />
          <rectangle
            width={CARD_WIDE}
            height={CARD_HIGH}
            color="0x2b3a78ff"
            effect={
              <effect
                borderRadius={ROUND.panel}
                gradientStyle="linear"
                gradientAngle={270}
                gradientColors={["0x2b3a78ff", "0x42549cff", "0x141730ff"]}
              />
            }
          />
          {/* Optional preview backdrop from first trending title inside the showreel stage */}
          <Show when={pictureOf(wide(titles()[0]?.images, CARD_WIDE))} keyed>
            {(url: string) => (
              <poster
                width={CARD_WIDE}
                height={CARD_HIGH}
                loadDisplayMode="scaleToZoom"
                uri={url}
                opacity={0.42}
              />
            )}
          </Show>
          <rectangle
            translation={[0, CARD_HIGH - 280]}
            width={CARD_WIDE}
            height={280}
            color={COLOUR.none}
            effect={
              <effect
                borderRadius={[0, 0, ROUND.panel, ROUND.panel]}
                gradientStyle="linear"
                gradientAngle={90}
                gradientColors={["0x14173000", "0x141414dd"]}
              />
            }
          />

          <label
            text={seen().brand}
            translation={[CARD_INSET, 88]}
            width={CARD_WIDE - CARD_INSET * 2}
            horizAlign={rtl() ? "right" : "left"}
            font={scaledFont("xlarge", true, scale())}
            color={COLOUR.text}
          />

          {/* Strictly three showreel stops: Help, Sign In, Get Started (`96fbcb2a` — NO guest Home) */}
          {(() => {
            const words = () => seen().words;
            const helpWord = () => say(words(), KEY.doorHelp);
            const signWord = () => say(words(), KEY.doorSignIn);
            const joinWord = () => say(words(), KEY.doorJoin);
            const helpW = () => Math.max(140, textWide(helpWord(), 24) + 48);
            const signW = () => pillWide(signWord(), null, scale());
            const joinW = () => pillWide(joinWord(), null, scale());

            const helpX = () => (rtl() ? CARD_WIDE - (CARD_INSET - 24) - helpW() : CARD_INSET - 24);
            const joinX = () => (rtl() ? CARD_INSET : CARD_WIDE - CARD_INSET - joinW());
            const signX = () => (rtl() ? CARD_INSET + joinW() + 32 : joinX() - 32 - signW());

            return (
              <group>
                <Show when={helpWord() !== ""}>
                  <group translation={[helpX(), 734]}>
                    <rectangle
                      width={helpW()}
                      height={60}
                      color={stop() === "help" && page() === 0 ? COLOUR.focus : white(12)}
                      effect={<effect borderRadius={ROUND.button(60)} />}
                    />
                    <label
                      text={helpWord()}
                      width={helpW()}
                      height={60}
                      horizAlign="center"
                      vertAlign="center"
                      font={scaledFont("small", true, scale())}
                      color={stop() === "help" && page() === 0 ? COLOUR.background : COLOUR.text}
                    />
                  </group>
                </Show>

                <Pill
                  word={signWord()}
                  on={stop() === "sign_in" && page() === 0}
                  x={signX()}
                  y={720}
                  scale={scale()}
                />

                <Pill
                  word={joinWord()}
                  on={stop() === "join" && page() === 0}
                  x={joinX()}
                  y={720}
                  fillOn={COLOUR.join}
                  inkOn={COLOUR.text}
                  scale={scale()}
                />
              </group>
            );
          })()}
        </group>
      </Show>

      {/* Trending title cards (`page >= 1`, plus peeking card 1 on the showreel edge) */}
      <For each={visibleCards()}>
        {(item: { cardIndex: number; title: TitleDetail }) => {
          const isCurrent = () => item.cardIndex === page();
          const watchFocused = () => isCurrent() && stop() === "watch";
          const watchWord = () => say(seen().words, KEY.doorWatch);
          const watchW = () => pillWide(watchWord(), null, scale());
          const contentX = () => (rtl() ? CARD_WIDE - CARD_INSET - 780 : CARD_INSET);
          const buttonX = () => (rtl() ? CARD_WIDE - CARD_INSET - watchW() : CARD_INSET);

          return (
            <group translation={[cardX(item.cardIndex), CARD_TOP]}>
              <rectangle
                translation={[-2, -2]}
                width={CARD_WIDE + 4}
                height={CARD_HIGH + 4}
                color={isCurrent() ? COLOUR.focus : white(22)}
                effect={<effect borderRadius={ROUND.panel + 2} />}
              />
              <rectangle
                width={CARD_WIDE}
                height={CARD_HIGH}
                color={COLOUR.raised}
                effect={<effect borderRadius={ROUND.panel} />}
              />
              <Show when={pictureOf(wide(item.title.images, CARD_WIDE))} keyed>
                {(url: string) => (
                  <poster
                    width={CARD_WIDE}
                    height={CARD_HIGH}
                    loadDisplayMode="scaleToZoom"
                    uri={url}
                  />
                )}
              </Show>
              <rectangle
                width={CARD_WIDE}
                height={CARD_HIGH}
                color={black(48)}
                effect={
                  <effect
                    borderRadius={ROUND.panel}
                    gradientStyle="linear"
                    gradientAngle={rtl() ? 180 : 0}
                    gradientColors={["0x141414e6", "0x14141488", "0x14141422"]}
                  />
                }
              />
              <Show
                when={pictureOf(logo(item.title.images))}
                keyed
                fallback={
                  <label
                    text={item.title.name}
                    translation={[contentX(), 340]}
                    width={780}
                    maxLines={2}
                    wrap={true}
                    horizAlign={rtl() ? "right" : "left"}
                    font={scaledFont("xlarge", true, scale())}
                    color={COLOUR.text}
                  />
                }
              >
                {(logoUrl: string) => (
                  <poster
                    translation={[contentX(), 300]}
                    width={520}
                    height={160}
                    loadDisplayMode="scaleToFit"
                    audioGuideText={item.title.name}
                    uri={logoUrl}
                  />
                )}
              </Show>

              <FactsLine
                detail={item.title}
                words={seen().words}
                language={seen().language}
                x={CARD_INSET}
                y={496}
                rtl={rtl()}
                frame={CARD_WIDE}
              />

              <label
                text={item.title.overview ?? ""}
                translation={[contentX(), 544]}
                width={780}
                maxLines={3}
                wrap={true}
                horizAlign={rtl() ? "right" : "left"}
                font={scaledFont("medium", false, scale())}
                color={COLOUR.muted}
              />

              <Pill
                word={watchWord()}
                on={watchFocused()}
                x={buttonX()}
                y={720}
                scale={scale()}
              />
            </group>
          );
        }}
      </For>
    </group>
  );
}
