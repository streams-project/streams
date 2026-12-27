// One title: its artwork, its story, three ratings and a menu of what to do next.
//
// A port of the summary screen of
// `apps/android/surfaces/tv/src/main/kotlin/streams/tv/title/TitlePage.kt:85-231`. The lines, the
// key map and what each line does are `src/title.ts`, apart from the drawing and checked without a
// Roku. Episodes and More Like This are their own screens and are not written yet: the README says
// so.

import { For, Show, createSignal } from "@roku-sdk/solid";

import { ROUTE, watchAddress } from "../api";
import { logo, wide } from "../art";
import type { Season, TitleDetail } from "../contract";
import { decodeSeason } from "../decode";
import {
  COLOUR,
  ROUND,
  PAGE_EDGE,
  SCREEN_HIGH,
  SCREEN_WIDE,
  TITLE_FACTS_Y,
  TITLE_LOGO,
  TITLE_MENU,
  TITLE_NAME_LINE,
  TITLE_NAME_SIZE,
  TITLE_REACTIONS,
  TITLE_STORY,
} from "../numbers";
import type { Shell } from "../ports";
import { ICON, RATING_ICONS, icon } from "../icons";
import { eligible } from "../tier";
import { FACES, REACTION_COUNT, TitleFocus, isSeries, lineWord, linesOf } from "../title";
import { FactsLine } from "./Parts";
import { KEY, say } from "../words";
import type { Word } from "../keys";
import { scaledFont, screenRemote } from "./remote";

/** How far apart the three reactions sit, and how big each one is. (`Reactions.kt:48-49`) */
const REACTION_STEP = 90;
const REACTION_SIZE = 64;

/** A line of the menu: its height and the gap to the next, as `parts/Menu.kt` draws them. */
const LINE_HIGH = 64;
const LINE_GAP = 8;

export function TitlePage(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const data = (): TitleDetail | null => {
    const held = seen().detail;
    if (held === null) return null;
    return held.title === seen().route?.title ? held : null;
  };

  const blocked = (): readonly string[] | undefined => seen().limits?.blocked_titles;

  // A new title starts at its summary, and the line opened there is kept for coming back to it.
  // (`TitlePage.kt:89-90`, and note 187's row for this page)
  let focus: TitleFocus | null = null;
  let heldFor: string | null = null;
  let heldTier: string | null = null;
  let heldBlocked: readonly string[] | undefined = undefined;
  function state(): TitleFocus | null {
    const held = data();
    if (held === null) return null;
    const tier = seen().tier;
    const refused = blocked();
    if (focus === null || heldFor !== held.title || heldTier !== tier || heldBlocked !== refused) {
      focus = new TitleFocus(held, 0, tier, refused);
      heldFor = held.title;
      heldTier = tier;
      heldBlocked = refused;
    }
    return focus;
  }

  /** Play: a film from where it was left, a series from the episode the viewer is on. (`TitlePage.kt:114-130`) */
  function play(held: TitleDetail): void {
    if (!eligible(seen().tier, held, blocked())) return;
    if (!isSeries(held)) {
      props.shell.go(watchAddress(held.title));
      return;
    }
    const next = held.resume?.episode;
    if (next !== undefined) {
      props.shell.go(`${watchAddress(held.title)}/${next.season}/${next.episode}`);
      return;
    }
    const number = held.seasons?.[0]?.number ?? 1;
    const [kind, id] = held.title.split(":");
    props.shell.ask(ROUTE.season(kind!, id!, number), (status, body) => {
      let first = 1;
      if (status >= 200 && status <= 299) {
        // A season that cannot be read starts the first episode, as one that did not arrive does:
        // the viewer asked to play, and a refused answer must not be the reason nothing happens.
        try {
          const season: Season = decodeSeason(body);
          first = season.episodes?.[0]?.number ?? 1;
        } catch {
          first = 1;
        }
      }
      props.shell.go(`${watchAddress(held.title)}/${number}/${first}`);
    });
  }

  const [moved, setMoved] = createSignal(0);
  const bump = (): void => {
    setMoved(moved() + 1);
  };

  function read(word: Word): boolean {
    const held = data();
    const at = state();
    if (held === null || at === null) return false;
    const deed = at.press(word);
    bump();
    switch (deed.kind) {
      case "play":
        play(held);
        return true;
      // A change the viewer made goes through the rules, as `TitlePage.kt:135,140` does, and not
      // as a request this screen builds: the rules queue it, retry it and hold the token.
      case "list":
        props.shell.act({
          action: "command",
          command: { command: "list", in_list: at.saved, title: held.title },
        });
        return true;
      // `rating` is left out rather than sent as null when the viewer took a rating back: "An
      // optional field is left out and never sent as null" (`platform/contract/README.md:40`).
      case "rate":
        props.shell.act({
          action: "command",
          command:
            deed.rating === null
              ? { command: "rate", title: held.title }
              : { command: "rate", rating: deed.rating, title: held.title },
        });
        return true;
      case "back":
        props.shell.back();
        return true;
      // Episodes and More Like This are not written yet, so their lines do nothing rather than
      // opening a screen that is not there.
      default:
        return true;
    }
  }

  const { ref } = screenRemote({ read, rtl: () => seen().rtl });

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <Show when={data()} keyed>
        {(held: TitleDetail) => (
          <group>
            <Show when={wide(held.images)} keyed>
              {(url: string) => (
                <poster width={SCREEN_WIDE} height={SCREEN_HIGH} loadDisplayMode="scaleToZoom" uri={url} />
              )}
            </Show>
            <rectangle
              width={SCREEN_WIDE}
              height={SCREEN_HIGH}
              color="0x0b0b10cc"
              effect={
                <effect
                  gradientStyle="linear"
                  gradientAngle={0}
                  gradientColors={["0x0b0b10f2", "0x0b0b10b8", "0x0b0b1055"]}
                />
              }
            />
            <Show
              when={logo(held.images)}
              keyed
              fallback={
                <label
                  text={held.name}
                  translation={[TITLE_LOGO.x, TITLE_LOGO.y + TITLE_LOGO.high - TITLE_NAME_LINE * 2]}
                  width={TITLE_LOGO.wide}
                  maxLines={2}
                  wrap={true}
                  font={scaledFont("xlarge", true, seen().words[KEY.textScale])}
                  color={COLOUR.text}
                />
              }
            >
              {(url: string) => (
                <poster
                  width={TITLE_LOGO.maxWide}
                  height={TITLE_LOGO.maxHigh}
                  translation={[TITLE_LOGO.x, TITLE_LOGO.y]}
                  loadDisplayMode="scaleToFit"
                  audioGuideText={held.name}
                  uri={url}
                />
              )}
            </Show>
            <label
              text={held.overview ?? ""}
              translation={[PAGE_EDGE, TITLE_STORY.y]}
              width={TITLE_STORY.wide}
              maxLines={TITLE_STORY.lines}
              wrap={true}
              font={scaledFont("medium", false, seen().words[KEY.textScale])}
              color={COLOUR.muted}
              lineSpacing={TITLE_STORY.line - TITLE_STORY.size}
            />
            <Show
              when={eligible(seen().tier, held, blocked())}
              fallback={
                <label
                  text={say(seen().words, KEY.titleRefused)}
                  translation={[PAGE_EDGE, TITLE_MENU.y]}
                  width={TITLE_MENU.wide}
                  font={scaledFont("medium", false, seen().words[KEY.textScale])}
                  color={COLOUR.muted}
                />
              }
            >
              <group>
                <For each={FACES}>
                  {(face: { rating: string; word: string }, index: () => number) => (
                    <group
                      translation={[TITLE_REACTIONS.x + index() * REACTION_STEP, TITLE_REACTIONS.y]}
                    >
                      <rectangle
                        width={REACTION_SIZE}
                        height={REACTION_SIZE}
                        color={
                          (moved(), state()?.part === "reactions" && state()?.reaction === index())
                            ? COLOUR.focus
                            : COLOUR.tabHere
                        }
                        effect={<effect borderRadius={ROUND.button(REACTION_SIZE)} />}
                      />
                      <poster
                        width={38}
                        height={38}
                        translation={[(REACTION_SIZE - 38) / 2, (REACTION_SIZE - 38) / 2]}
                        audioGuideText={say(seen().words, face.word)}
                        blendColor={
                          (moved(), state()?.part === "reactions" && state()?.reaction === index())
                            ? COLOUR.background
                            : COLOUR.text
                        }
                        uri={icon(
                          (moved(), state()?.rating === face.rating)
                            ? (RATING_ICONS[index()]?.filled ?? ICON.thumbUp)
                            : (RATING_ICONS[index()]?.plain ?? ICON.thumbUp),
                        )}
                      />
                    </group>
                  )}
                </For>
                <For each={linesOf(held, seen().tier, blocked())}>
                  {(line, index: () => number) => {
                    const focused = () => (moved(), state()?.part === "menu" && state()?.line === index());
                    return (
                      <group
                        translation={[PAGE_EDGE, TITLE_MENU.y + index() * (LINE_HIGH + LINE_GAP)]}
                      >
                        <rectangle
                          width={TITLE_MENU.wide}
                          height={LINE_HIGH}
                          color={focused() ? COLOUR.focus : COLOUR.tabHere}
                          effect={<effect borderRadius={ROUND.button(LINE_HIGH)} />}
                        />
                        <label
                          text={lineWord(line, held, (moved(), state()?.saved ?? false), seen().words)}
                          translation={[24, 0]}
                          width={TITLE_MENU.wide - 48}
                          height={LINE_HIGH}
                          vertAlign="center"
                          font={scaledFont("medium", focused(), seen().words[KEY.textScale])}
                          color={focused() ? COLOUR.background : COLOUR.text}
                        />
                      </group>
                    );
                  }}
                </For>
              </group>
            </Show>
            <FactsLine
              detail={held}
              words={seen().words}
              language={seen().language}
              x={PAGE_EDGE}
              y={TITLE_FACTS_Y}
            />
          </group>
        )}
      </Show>
    </group>
  );
}

/** The sizes this page's two biggest labels want. */
export const TITLE_TEXT = { name: TITLE_NAME_SIZE, story: TITLE_STORY.size, reactions: REACTION_COUNT };
