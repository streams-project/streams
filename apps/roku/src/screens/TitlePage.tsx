// One title: its artwork, its story, three ratings (with white focus tooltip pill), a menu with
// icons (transparent unfocused, white pill focused), plus Episodes and More Like This sub-pages.
//
// A port of `TitlePage.kt`, `Episodes.kt`, and `MoreLike.kt`, aligned with `side-title.jpg` and
// `05-episodes-screen-1920x1080.jpg`.

import { For, Match, Show, Switch, createEffect, createMemo, createSignal } from "@roku-sdk/solid";

import { ROUTE, watchAddress } from "../api";
import { logo, wide } from "../art";
import type { Season, TitleDetail } from "../contract";
import { decodeSeason } from "../decode";
import { ICON, RATING_ICONS, icon } from "../icons";
import type { Word } from "../keys";
import {
  COLOUR,
  PAGE_EDGE,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  TITLE_FACTS_Y,
  TITLE_LOGO,
  TITLE_MENU,
  TITLE_NAME_LINE,
  TITLE_NAME_SIZE,
  TITLE_REACTIONS,
  TITLE_CREDITS,
  TITLE_STORY,
  across,
  lineStart,
} from "../numbers";
import { white } from "../parts";
import type { Shell } from "../ports";
import { eligible } from "../tier";
import { FACES, REACTION_COUNT, TitleFocus, creditsOf, isSeries, lineWord, linesOf, type Line } from "../title";
import { lineGap, textWide, typeFactor, typeSize, wrappedLines } from "../type";
import { KEY, say, sayBoth } from "../words";
import { Episodes } from "./Episodes";
import { MoreLike } from "./MoreLike";
import { FactsLine } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

/** A reaction's icon and the colour of an unfocused circle: none. (`Reactions.kt`, `Modifier.size(38.ref)`) */
const REACTION_ICON = 38;
const CLEAR = "0x00000000";

/** How far apart the three reactions sit, and how big each one is. (`Reactions.kt:48-49`) */
const REACTION_STEP = 90;
const REACTION_SIZE = 64;
const TOOLTIP_HIGH = 42;
const TOOLTIP_GAP = 12;

/** A line of the menu: its height, icon size, and gap to the next (`Menu.kt`, `side-title.jpg`). */
const LINE_HIGH = 64;
const LINE_GAP = 8;
const LINE_ICON = 32;
const LINE_INSET = 34;
const LINE_ICON_GAP = 20;

type SubPage = "summary" | "episodes" | "more";

function lineIcon(line: Line, saved: boolean): string {
  switch (line) {
    case "play":
      return icon(ICON.play);
    case "episodes":
      return icon(ICON.episodes);
    case "more":
      return icon(ICON.grid);
    case "list":
      return icon(saved ? ICON.check : ICON.plus);
  }
}

function TitleSummary(props: {
  shell: Shell;
  held: TitleDetail;
  focus: TitleFocus;
  open: (sub: SubPage) => void;
}) {
  const seen = () => props.shell.seen();
  const blocked = (): readonly string[] | undefined => seen().limits?.blocked_titles;
  const [moved, setMoved] = createSignal(0);
  const bump = (): void => {
    setMoved((n) => n + 1);
  };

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

  // A refused rating or My List goes back to what it was, and the page says why until the next change.
  const unsaved = createMemo(() => seen().unsaved);
  createEffect(() => {
    const lost = unsaved();
    if (lost !== null && props.focus.putBack(lost, props.held.title)) bump();
  });
  const why = (): string => unsaved()?.why ?? "";

  function read(word: Word): boolean {
    const at = props.focus;
    const deed = at.press(word);
    bump();
    switch (deed.kind) {
      case "play":
        play(props.held);
        return true;
      case "episodes":
        props.open("episodes");
        return true;
      case "more":
        props.open("more");
        return true;
      case "list":
        props.shell.act({
          action: "command",
          command: { command: "list", in_list: at.saved, title: props.held.title },
        });
        return true;
      case "rate":
        props.shell.act({
          action: "command",
          command:
            deed.rating === null
              ? { command: "rate", title: props.held.title }
              : { command: "rate", rating: deed.rating, title: props.held.title },
        });
        return true;
      case "back":
        props.shell.back();
        return true;
      default:
        return true;
    }
  }

  const { ref } = screenRemote({
    read,
    rtl: () => seen().rtl,
    says: () => {
      void moved();
      const words = seen().words;
      if (props.focus.part === "reactions") {
        return sayBoth(why(), say(words, FACES[props.focus.reaction]?.word ?? ""));
      }
      const here = props.focus.here;
      if (here === null) return props.held.name;
      return sayBoth(why(), sayBoth(lineWord(here, props.held, props.focus.saved, words), props.held.name));
    },
  });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const scaleFactor = (): number => {
    const n = Number(scale());
    return Number.isFinite(n) && n > 1 ? Math.min(n, 1.35) : 1;
  };
  const labelWide = TITLE_MENU.wide - LINE_INSET * 2 - LINE_ICON - LINE_ICON_GAP;

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <Show when={wide(props.held.images, SCREEN_WIDE)} keyed>
        {(url: string) => (
          <poster
            width={SCREEN_WIDE}
            height={SCREEN_HIGH}
            loadWidth={SCREEN_WIDE}
            loadHeight={SCREEN_HIGH}
            loadDisplayMode="scaleToZoom"
            uri={url}
          />
        )}
      </Show>
      <rectangle
        width={SCREEN_WIDE}
        height={SCREEN_HIGH}
        color={COLOUR.none}
        effect={
          <effect
            gradientStyle="linear"
            gradientAngle={rtl() ? 180 : 0}
            gradientColors={["0x141414f5", "0x141414c4", "0x14141440"]}
            gradientStops={[0, 0.52, 1]}
          />
        }
      />
      <Show
        when={logo(props.held.images)}
        keyed
        fallback={
          <label
            text={props.held.name}
            translation={[
              across(TITLE_LOGO.x, TITLE_LOGO.wide, rtl(), SCREEN_WIDE),
              TITLE_LOGO.y + TITLE_LOGO.high - TITLE_NAME_LINE * 2,
            ]}
            width={TITLE_LOGO.wide}
            height={TITLE_NAME_LINE * 2}
            horizAlign={lineStart(rtl())}
            vertAlign="bottom"
            maxLines={2}
            wrap={true}
            font={scaledFont(TITLE_NAME_SIZE, true, scale())}
            color={COLOUR.text}
            lineSpacing={lineGap(TITLE_NAME_SIZE, TITLE_NAME_LINE, scale())}
          />
        }
      >
        {(url: string) => (
          <poster
            width={TITLE_LOGO.maxWide}
            height={TITLE_LOGO.maxHigh}
            loadWidth={TITLE_LOGO.maxWide}
            loadHeight={TITLE_LOGO.maxHigh}
            translation={[across(TITLE_LOGO.x, TITLE_LOGO.maxWide, rtl(), SCREEN_WIDE), TITLE_LOGO.y]}
            loadDisplayMode="scaleToFit"
            audioGuideText={props.held.name}
            uri={url}
          />
        )}
      </Show>
      <FactsLine
        detail={props.held}
        words={seen().words}
        language={seen().language}
        x={PAGE_EDGE}
        y={TITLE_FACTS_Y}
        rtl={rtl()}
        frame={SCREEN_WIDE}
      />
      <label
        text={props.held.overview ?? ""}
        translation={[across(PAGE_EDGE, TITLE_STORY.wide, rtl(), SCREEN_WIDE), TITLE_STORY.y]}
        width={TITLE_STORY.wide}
        horizAlign={lineStart(rtl())}
        maxLines={TITLE_STORY.lines}
        wrap={true}
        font={scaledFont(TITLE_STORY.size, false, scale())}
        color={white(85)}
        lineSpacing={lineGap(TITLE_STORY.size, TITLE_STORY.line, scale())}
      />
      {/* Who is in it and who made it, under the story, as the reference's title page (`Credits.kt`). */}
      <For each={creditsOf(props.held, seen().words, rtl())}>
        {(line: string, index: () => number) => (
          <label
            text={line}
            translation={[
              across(PAGE_EDGE, TITLE_STORY.wide, rtl(), SCREEN_WIDE),
              TITLE_STORY.y +
                Math.round(
                  wrappedLines(props.held.overview ?? "", typeSize(TITLE_STORY.size, scale()), TITLE_STORY.wide, TITLE_STORY.lines) *
                    TITLE_STORY.line *
                    typeFactor(scale()),
                ) +
                TITLE_CREDITS.gap +
                index() * TITLE_CREDITS.line,
            ]}
            width={TITLE_STORY.wide}
            horizAlign={lineStart(rtl())}
            maxLines={1}
            font={scaledFont(TITLE_CREDITS.size, false, scale())}
            color={COLOUR.muted}
          />
        )}
      </For>
      <Show
        when={eligible(seen().tier, props.held, blocked())}
        fallback={
          <label
            text={say(seen().words, KEY.titleRefused)}
            translation={[across(PAGE_EDGE, TITLE_MENU.wide, rtl(), SCREEN_WIDE), TITLE_MENU.y]}
            width={TITLE_MENU.wide}
            horizAlign={lineStart(rtl())}
            font={scaledFont("medium", false, scale())}
            color={COLOUR.muted}
          />
        }
      >
        <group>
          <For each={FACES}>
            {(face: { rating: string; word: string }, index: () => number) => {
              const on = (): boolean =>
                (moved(), props.focus.part === "reactions" && props.focus.reaction === index());
              const chosen = (): boolean => (moved(), props.focus.rating === face.rating);
              const tipText = (): string => say(seen().words, face.word);
              const tipWide = (): number =>
                Math.max(120, Math.round(textWide(tipText(), 24) * scaleFactor()) + 36);
              const rx = (): number =>
                across(TITLE_REACTIONS.x + index() * REACTION_STEP, REACTION_SIZE, rtl(), SCREEN_WIDE);
              const tipX = (): number => {
                const center = rx() + REACTION_SIZE / 2;
                const raw = Math.round(center - tipWide() / 2);
                return Math.max(PAGE_EDGE, Math.min(SCREEN_WIDE - PAGE_EDGE - tipWide(), raw));
              };
              return (
                <group>
                  {/* White tooltip pill above the focused reaction circle (`side-title.jpg`). */}
                  <Show when={on() && tipText() !== ""}>
                    <group translation={[tipX(), TITLE_REACTIONS.y - TOOLTIP_HIGH - TOOLTIP_GAP]}>
                      <rectangle
                        width={tipWide()}
                        height={TOOLTIP_HIGH}
                        color={COLOUR.focus}
                        effect={<effect borderRadius={ROUND.button(TOOLTIP_HIGH)} />}
                      />
                      <label
                        text={tipText()}
                        width={tipWide()}
                        height={TOOLTIP_HIGH}
                        horizAlign="center"
                        vertAlign="center"
                        maxLines={1}
                        font={scaledFont("small", true, scale())}
                        color={COLOUR.background}
                      />
                    </group>
                  </Show>
                  <group translation={[rx(), TITLE_REACTIONS.y]}>
                    <rectangle
                      width={REACTION_SIZE}
                      height={REACTION_SIZE}
                      /* Clear until focused, as Reactions.kt and Reactions.swift draw it. */
                      color={on() ? COLOUR.focus : CLEAR}
                      effect={<effect borderRadius={ROUND.button(REACTION_SIZE)} />}
                    />
                    <poster
                      width={REACTION_ICON}
                      height={REACTION_ICON}
                      translation={[(REACTION_SIZE - REACTION_ICON) / 2, (REACTION_SIZE - REACTION_ICON) / 2]}
                      audioGuideText={tipText()}
                      blendColor={on() ? COLOUR.background : COLOUR.text}
                      uri={icon(
                        chosen()
                          ? (RATING_ICONS[index()]?.filled ?? ICON.thumbUp)
                          : (RATING_ICONS[index()]?.plain ?? ICON.thumbUp),
                      )}
                    />
                  </group>
                </group>
              );
            }}
          </For>
          {/* Vertical action menu: icons on every row, transparent unfocused, white pill focused (`side-title.jpg`). */}
          <For each={linesOf(props.held, seen().tier, blocked())}>
            {(line: Line, index: () => number) => {
              const focused = (): boolean =>
                (moved(), props.focus.part === "menu" && props.focus.line === index());
              const saved = (): boolean => (moved(), props.focus.saved);
              const ink = (): string => (focused() ? COLOUR.background : COLOUR.text);
              return (
                <group
                  translation={[
                    across(PAGE_EDGE, TITLE_MENU.wide, rtl(), SCREEN_WIDE),
                    TITLE_MENU.y + index() * (LINE_HIGH + LINE_GAP),
                  ]}
                >
                  <rectangle
                    width={TITLE_MENU.wide}
                    height={LINE_HIGH}
                    color={focused() ? COLOUR.focus : COLOUR.none}
                    effect={<effect borderRadius={ROUND.button(LINE_HIGH)} />}
                  />
                  <poster
                    width={LINE_ICON}
                    height={LINE_ICON}
                    translation={[
                      across(LINE_INSET, LINE_ICON, rtl(), TITLE_MENU.wide),
                      Math.round((LINE_HIGH - LINE_ICON) / 2),
                    ]}
                    blendColor={ink()}
                    uri={lineIcon(line, saved())}
                  />
                  <label
                    text={lineWord(line, props.held, saved(), seen().words)}
                    translation={[
                      across(LINE_INSET + LINE_ICON + LINE_ICON_GAP, labelWide, rtl(), TITLE_MENU.wide),
                      0,
                    ]}
                    width={labelWide}
                    height={LINE_HIGH}
                    horizAlign={lineStart(rtl())}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont("medium", focused(), scale())}
                    color={ink()}
                  />
                </group>
              );
            }}
          </For>
          <Show when={why() !== ""}>
            <label
              text={why()}
              translation={[
                across(PAGE_EDGE, TITLE_STORY.wide, rtl(), SCREEN_WIDE),
                TITLE_MENU.y + linesOf(props.held, seen().tier, blocked()).length * (LINE_HIGH + LINE_GAP) + 12,
              ]}
              width={TITLE_STORY.wide}
              horizAlign={lineStart(rtl())}
              maxLines={1}
              font={scaledFont("small", false, scale())}
              color={COLOUR.muted}
            />
          </Show>
        </group>
      </Show>
    </group>
  );
}

export function TitlePage(props: { shell: Shell }) {
  const seen = () => props.shell.seen();
  const data = (): TitleDetail | null => {
    const held = seen().detail;
    if (held === null) return null;
    return held.title === seen().route?.title ? held : null;
  };
  const blocked = (): readonly string[] | undefined => seen().limits?.blocked_titles;
  const [sub, setSub] = createSignal<SubPage>("summary");

  let focus: TitleFocus | null = null;
  let heldFor: string | null = null;
  let heldTier: string | null = null;
  let heldBlocked: readonly string[] | undefined = undefined;

  function state(held: TitleDetail): TitleFocus {
    const tier = seen().tier;
    const refused = blocked();
    if (focus === null || heldFor !== held.title || heldTier !== tier || heldBlocked !== refused) {
      focus = new TitleFocus(held, 0, tier, refused);
      heldFor = held.title;
      heldTier = tier;
      heldBlocked = refused;
      setSub("summary");
    }
    return focus;
  }

  return (
    <group>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      <Show when={data()} keyed>
        {(held: TitleDetail) => (
          <Switch>
            <Match when={sub() === "episodes"}>
              <Episodes shell={props.shell} data={held} leave={() => setSub("summary")} />
            </Match>
            <Match when={sub() === "more"}>
              <MoreLike shell={props.shell} data={held} leave={() => setSub("summary")} />
            </Match>
            <Match when={sub() === "summary"}>
              <TitleSummary shell={props.shell} held={held} focus={state(held)} open={setSub} />
            </Match>
          </Switch>
        )}
      </Show>
    </group>
  );
}

/** The sizes this page's two biggest labels want. */
export const TITLE_TEXT = { name: TITLE_NAME_SIZE, story: TITLE_STORY.size, reactions: REACTION_COUNT };
