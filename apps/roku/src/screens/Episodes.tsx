// Episodes sub-page of a series title (`05-episodes-screen-1920x1080.jpg`, `Episodes.kt`).
//
// Left column: show logo/name, facts + AgeTicket, and scrollable seasons pill list (`546x62`).
// Right column: clipped episode cards (`459x261` 16:9 still at `775, 138`, step `284`, white focus
// outline on still ONLY, `COLOUR.accent` watched progress bar, title + overview + runtime beside).
// While fetching a season, the right column stays cleanly empty so stale episodes never flash.

import type { FocusId } from "@roku-sdk/navigation";
import { For, Show, createMemo, createSignal, onMount } from "@roku-sdk/solid";

import { ROUTE, watchAddress } from "../api";
import { logo, wide } from "../art";
import type { Episode, EpisodeRef, SeasonSummary, TitleDetail } from "../contract";
import { decodeSeason } from "../decode";
import type { Word } from "../keys";
import {
  COLOUR,
  PAGE_EDGE,
  PROGRESS_HIGH,
  PROGRESS_INSET,
  ROUND,
  SCREEN_HIGH,
  SCREEN_WIDE,
  SLIDE_MS,
  across,
  SUB_NAME,
  lineStart,
} from "../numbers";
import { black, white } from "../parts";
import { factsUnder, lineGap } from "../type";
import type { Shell } from "../ports";
import { EPISODES_LAYOUT, EpisodesFocus } from "../title";
import { KEY, counted, fill, number as formatNumber, say } from "../words";
import { FactsLine, SlideGroup } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

const SEASONS_VISIBLE = 9;

export function Episodes(props: {
  shell: Shell;
  data: TitleDetail;
  leave: () => void;
  /** Over the player: the episode on screen, what choosing a card does, and a focus of its own. */
  on?: EpisodeRef | undefined;
  open?: ((season: number, episode: number) => void) | undefined;
  focusId?: FocusId | undefined;
}) {
  const seen = () => props.shell.seen();
  const focus = new EpisodesFocus(props.data, props.on);
  const [tick, setTick] = createSignal(0);
  const bump = (): void => {
    setTick((n) => n + 1);
  };

  let fetchGen = 0;

  function loadSeason(seasonNumber: number): void {
    fetchGen += 1;
    const gen = fetchGen;
    const [kind, id] = props.data.title.split(":");
    props.shell.ask(ROUTE.season(kind!, id!, seasonNumber), (status, body) => {
      if (gen !== fetchGen) return;
      if (status < 200 || status > 299) {
        focus.land(seasonNumber, []);
        bump();
        return;
      }
      try {
        const parsed = decodeSeason(body);
        focus.land(seasonNumber, parsed.episodes ?? []);
      } catch {
        focus.land(seasonNumber, []);
      }
      bump();
    });
  }

  onMount(() => {
    loadSeason(focus.seasonNumber);
  });

  function read(word: Word): boolean {
    const did = focus.press(word);
    bump();
    switch (did.kind) {
      case "season":
        loadSeason(did.season);
        return true;
      case "watch":
        if (props.open !== undefined) props.open(did.season, did.episode);
        else props.shell.go(`${watchAddress(props.data.title)}/${did.season}/${did.episode}`);
        return true;
      case "leave":
        props.leave();
        return true;
      default:
        return true;
    }
  }

  const { ref } = screenRemote({
    ...(props.focusId !== undefined ? { focusId: props.focusId } : {}),
    read,
    rtl: () => seen().rtl,
    says: () => {
      void tick();
      const words = seen().words;
      const digits = words[KEY.digits] ?? "latn";
      if (focus.inList) {
        const s = focus.seasons[focus.line];
        return s !== undefined
          ? fill(say(words, KEY.titleSeasonNumber), "n", formatNumber(s.number, digits))
          : "";
      }
      return focus.episodes[focus.card]?.name ?? "";
    },
  });

  const rtl = (): boolean => seen().rtl;
  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digits = (): string => seen().words[KEY.digits] ?? "latn";
  const mark = (): string | null => logo(props.data.images);

  const seasonWindowStart = createMemo(() => {
    void tick();
    const list = focus.seasons;
    const anchor = focus.inList ? focus.line : focus.chosen;
    const maxStart = Math.max(0, list.length - SEASONS_VISIBLE);
    return Math.max(0, Math.min(anchor - 2, maxStart));
  });

  const visibleSeasons = createMemo((): SeasonSummary[] => {
    void tick();
    const start = seasonWindowStart();
    return focus.seasons.slice(start, start + SEASONS_VISIBLE);
  });

  const episodeWindowStart = createMemo(() => {
    void tick();
    return Math.max(0, focus.card - 1);
  });

  const visibleEpisodes = createMemo((): Episode[] => {
    void tick();
    const start = episodeWindowStart();
    const end = Math.min(focus.episodes.length, focus.card + EPISODES_LAYOUT.near + 1);
    return focus.episodes.slice(start, end);
  });

  const cardOffset = (): number => {
    void tick();
    return focus.card;
  };
  const inList = (): boolean => {
    void tick();
    return focus.inList;
  };

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={COLOUR.background} />
      {/* Subtle backdrop tint behind the dark ground (`android-tv.md`). */}
      <Show when={wide(props.data.images, SCREEN_WIDE)} keyed>
        {(url: string) => (
          <poster
            width={SCREEN_WIDE}
            height={SCREEN_HIGH}
            loadWidth={SCREEN_WIDE}
            loadHeight={SCREEN_HIGH}
            opacity={0.18}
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
            gradientColors={["0x141414f0", "0x141414d9", "0x141414b8"]}
          />
        }
      />

      {/* Left column: show logo or name, facts + AgeTicket, seasons list. */}
      <Show
        when={mark()}
        keyed
        fallback={
          // With no wordmark of its own the title is set in capitals, as one would be.
          <label
            text={props.data.name.toUpperCase()}
            translation={[
              across(PAGE_EDGE, EPISODES_LAYOUT.leftWide, rtl(), SCREEN_WIDE),
              EPISODES_LAYOUT.headY,
            ]}
            width={EPISODES_LAYOUT.leftWide}
            horizAlign={lineStart(rtl())}
            maxLines={2}
            wrap={true}
            font={scaledFont(SUB_NAME.size, true, scale())}
            color={COLOUR.text}
            lineSpacing={lineGap(SUB_NAME.size, SUB_NAME.line, scale())}
          />
        }
      >
        {(url: string) => (
          <poster
            width={EPISODES_LAYOUT.logoWide}
            height={EPISODES_LAYOUT.logoHigh}
            loadWidth={EPISODES_LAYOUT.logoWide}
            loadHeight={EPISODES_LAYOUT.logoHigh}
            translation={[
              across(PAGE_EDGE, EPISODES_LAYOUT.logoWide, rtl(), SCREEN_WIDE),
              EPISODES_LAYOUT.headY,
            ]}
            loadDisplayMode="scaleToFit"
            audioGuideText={props.data.name}
            uri={url}
          />
        )}
      </Show>

      <FactsLine
        detail={props.data}
        words={seen().words}
        language={seen().language}
        x={PAGE_EDGE}
        y={factsUnder(mark() === null ? props.data.name.toUpperCase() : null, EPISODES_LAYOUT.leftWide, 2, scale())}
        rtl={rtl()}
        frame={SCREEN_WIDE}
      />

      <group
        translation={[
          across(PAGE_EDGE, EPISODES_LAYOUT.seasonWide, rtl(), SCREEN_WIDE),
          EPISODES_LAYOUT.seasonY,
        ]}
      >
        <For each={visibleSeasons()}>
          {(season: SeasonSummary, slot: () => number) => {
            const index = (): number => seasonWindowStart() + slot();
            const on = (): boolean => (tick(), focus.inList && focus.line === index());
            const chosen = (): boolean => (tick(), focus.chosen === index());
            const back = (): string => {
              if (on()) return COLOUR.focus;
              if (chosen()) return COLOUR.tabHere;
              return COLOUR.none;
            };
            const ink = (): string => (on() ? COLOUR.background : COLOUR.text);
            const seasonLabel = (): string =>
              fill(
                say(seen().words, KEY.titleSeasonNumber),
                "n",
                formatNumber(season.number, digits()),
              );
            const countLabel = (): string =>
              fill(
                say(seen().words, KEY.titleEpisodesCount),
                "n",
                formatNumber(season.episode_count, digits()),
              );
            return (
              <group
                translation={[
                  0,
                  slot() * (EPISODES_LAYOUT.seasonHigh + EPISODES_LAYOUT.seasonGap),
                ]}
              >
                <rectangle
                  width={EPISODES_LAYOUT.seasonWide}
                  height={EPISODES_LAYOUT.seasonHigh}
                  color={back()}
                  effect={<effect borderRadius={ROUND.button(EPISODES_LAYOUT.seasonHigh)} />}
                />
                <label
                  text={seasonLabel()}
                  translation={[
                    across(32, 260, rtl(), EPISODES_LAYOUT.seasonWide),
                    0,
                  ]}
                  width={260}
                  height={EPISODES_LAYOUT.seasonHigh}
                  horizAlign={lineStart(rtl())}
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont("medium", on() || chosen(), scale())}
                  color={ink()}
                />
                <label
                  text={countLabel()}
                  translation={[
                    across(EPISODES_LAYOUT.seasonWide - 232, 200, rtl(), EPISODES_LAYOUT.seasonWide),
                    0,
                  ]}
                  width={200}
                  height={EPISODES_LAYOUT.seasonHigh}
                  horizAlign={rtl() ? "left" : "right"}
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont("small", false, scale())}
                  color={on() ? COLOUR.background : COLOUR.muted}
                />
              </group>
            );
          }}
        </For>
      </group>

      {/* Right column: clipped scrolling list of episode cards. Empty while season is fetching. */}
      <group
        clippingRect={[
          0,
          EPISODES_LAYOUT.stillY - 10,
          SCREEN_WIDE,
          SCREEN_HIGH - EPISODES_LAYOUT.stillY + 10,
        ]}
      >
        <SlideGroup
          x={0}
          y={EPISODES_LAYOUT.stillY - cardOffset() * EPISODES_LAYOUT.cardStep}
          ms={SLIDE_MS}
        >
          <For each={visibleEpisodes()}>
            {(ep: Episode, localIdx: () => number) => {
              const index = (): number => episodeWindowStart() + localIdx();
              const on = (): boolean => !inList() && cardOffset() === index();
              const epTag = (): string =>
                fill(
                  say(seen().words, KEY.titleEpisode),
                  "n",
                  formatNumber(ep.number, digits()),
                );
              const runtime = (): string =>
                ep.runtime_min !== undefined && ep.runtime_min > 0
                  ? `(${counted(seen().words, "title.length.minutes", ep.runtime_min, seen().language)})`
                  : "";
              const progress = Math.max(0, Math.min(100, ep.percent ?? 0));
              const trackWide = EPISODES_LAYOUT.stillWide - PROGRESS_INSET * 2;
              const fillWide = Math.round((trackWide * progress) / 100);
              const stillX = across(
                EPISODES_LAYOUT.stillX,
                EPISODES_LAYOUT.stillWide,
                rtl(),
                SCREEN_WIDE,
              );
              const wordsX = across(
                EPISODES_LAYOUT.wordsX,
                EPISODES_LAYOUT.wordsWide,
                rtl(),
                SCREEN_WIDE,
              );
              return (
                <group translation={[0, index() * EPISODES_LAYOUT.cardStep]}>
                  {/* 459x261 still: white focus ring sits on the still ONLY (`05-episodes-screen-1920x1080.jpg`). */}
                  <group translation={[stillX, 0]}>
                    <rectangle
                      width={EPISODES_LAYOUT.stillWide}
                      height={EPISODES_LAYOUT.stillHigh}
                      color={COLOUR.raised}
                      effect={<effect borderRadius={ROUND.card} />}
                    />
                    <Show when={wide(ep.images, EPISODES_LAYOUT.stillWide)} keyed>
                      {(url: string) => (
                        <poster
                          width={EPISODES_LAYOUT.stillWide}
                          height={EPISODES_LAYOUT.stillHigh}
                          loadWidth={EPISODES_LAYOUT.stillWide}
                          loadHeight={EPISODES_LAYOUT.stillHigh}
                          loadDisplayMode="scaleToZoom"
                          shaderCompatible={true}
                          effect={<effect borderRadius={ROUND.card} />}
                          uri={url}
                        />
                      )}
                    </Show>
                    <rectangle
                      translation={[0, Math.round(EPISODES_LAYOUT.stillHigh / 2)]}
                      width={EPISODES_LAYOUT.stillWide}
                      height={Math.round(EPISODES_LAYOUT.stillHigh / 2)}
                      color={COLOUR.none}
                      effect={
                        <effect
                          borderRadius={[0, 0, ROUND.card, ROUND.card]}
                          gradientStyle="linear"
                          gradientAngle={90}
                          gradientColors={["0x00000000", black(72)]}
                        />
                      }
                    />
                    <label
                      text={epTag()}
                      translation={[
                        across(20, EPISODES_LAYOUT.stillWide - 40, rtl(), EPISODES_LAYOUT.stillWide),
                        EPISODES_LAYOUT.stillHigh - (progress > 0 ? 52 : 40),
                      ]}
                      width={EPISODES_LAYOUT.stillWide - 40}
                      horizAlign={lineStart(rtl())}
                      maxLines={1}
                      font={scaledFont("small", true, scale())}
                      color={COLOUR.text}
                    />
                    <Show when={progress > 0}>
                      <group translation={[PROGRESS_INSET, EPISODES_LAYOUT.stillHigh - PROGRESS_HIGH - 10]}>
                        <rectangle
                          width={trackWide}
                          height={PROGRESS_HIGH}
                          color={white(28)}
                          effect={<effect borderRadius={Math.trunc(PROGRESS_HIGH / 2)} />}
                        />
                        <rectangle
                          translation={[across(0, fillWide, rtl(), trackWide), 0]}
                          width={fillWide}
                          height={PROGRESS_HIGH}
                          color={COLOUR.accent}
                          effect={<effect borderRadius={Math.trunc(PROGRESS_HIGH / 2)} />}
                        />
                      </group>
                    </Show>
                    <Show when={on()}>
                      <rectangle
                        width={EPISODES_LAYOUT.stillWide}
                        height={EPISODES_LAYOUT.stillHigh}
                        color={COLOUR.none}
                        effect={
                          <effect
                            borderRadius={ROUND.card}
                            borderWidth={4}
                            borderColor={COLOUR.focus}
                          />
                        }
                      />
                    </Show>
                  </group>

                  {/* Episode title, 3-line overview, and runtime beside the still. */}
                  <group translation={[wordsX, 34]}>
                    <label
                      text={ep.name}
                      width={EPISODES_LAYOUT.wordsWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={1}
                      font={scaledFont("medium", true, scale())}
                      color={COLOUR.text}
                    />
                    <label
                      text={ep.overview ?? ""}
                      translation={[0, 44]}
                      width={EPISODES_LAYOUT.wordsWide}
                      horizAlign={lineStart(rtl())}
                      maxLines={3}
                      wrap={true}
                      lineSpacing={6}
                      font={scaledFont("small", false, scale())}
                      color={white(80)}
                    />
                    <Show when={runtime() !== ""}>
                      <label
                        text={runtime()}
                        translation={[0, 152]}
                        width={EPISODES_LAYOUT.wordsWide}
                        horizAlign={lineStart(rtl())}
                        maxLines={1}
                        font={scaledFont("small", false, scale())}
                        color={COLOUR.muted}
                      />
                    </Show>
                  </group>
                </group>
              );
            }}
          </For>
        </SlideGroup>
      </group>
    </group>
  );
}
