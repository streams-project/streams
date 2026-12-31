// Watch: 16:9 television playback surface (`target === "watch"`).
//
// Port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/watch/{Watch.kt,Choices.kt,TrackPanel.kt}`:
//   * Embeds RSG 2.0 `<video>` wired to `VideoBridgePlayer` (when supplied) for real stream control,
//     state/position/duration/error reporting, and embedded audio/subtitle track forwarding.
//   * Keeps left-to-right timeline & seek direction in every language (`Watch.kt:452`).
//   * Renders sidecar subtitle cues (lifting above transport controls when shown), `age_card` rating
//     badge, `TimeWindow` skip/next pill, top controls (`Back`, `Restart`, `Next Episode`), paused
//     rating pills, transport seek bar, quick choice strip (`Audio`, `{audio} with Subtitles`,
//     `Other…`, `Try another subtitle`, `Playback speed`), 3-column `TrackPanel` (`Audio`,
//     `Subtitles` + sidecar cycling, `Playback speed` `0.5x..2.0x`), `still_asking` prompt, and
//     `failed` recovery screen.

import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "@roku-sdk/solid";

import { ROUTE, watchAddress } from "../api";
import { logo } from "../art";
import type { Attempt, DriverCommand, Rating, Track } from "../contract";
import { ICON, RATING_ICONS, icon } from "../icons";
import { decodeProfileSettings } from "../decode";
import type { MediaWord, Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE } from "../numbers";
import { PILL, ageMarkOf, black, white } from "../parts";
import {
  PLAYBACK_RATES,
  activeAgeCard,
  activeCueAt,
  activeRatePercent,
  activeSkipWindow,
  canCycleSubtitleFile,
  canSeekStream,
  formatClock,
  formatRate,
  isLiveStream,
  mergedSubtitleLines,
  oneOfEachTrack,
  sidecarTracksOf,
  skipWindowTargetMs,
} from "../playback";
import type { Shell, VideoSurfacePort } from "../ports";
import { SUBTITLE_YELLOW, styleOf } from "./saved";
import { textWide } from "../type";
import {
  ENDED_WAIT_MS,
  PANEL_ROWS,
  SHOWN_MS,
  SPEED_WORKS,
  Waiting,
  cueLook,
  panelPushed,
  seekSeconds,
  stillYes,
} from "./watching";
import { KEY, fill, number as localizedDigits, say, sayBoth } from "../words";
import { AgeTicket, Pill, ageTicketWide, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

type Reach = "top" | "rate" | "bar" | "tracks";
type TopControl = "back" | "restart" | "next";

interface StripChoice {
  kind: "pair" | "other" | "next_subtitle" | "speed";
  word: string;
  ticked: boolean;
  audioId?: string;
  textId?: string | null;
  initialPanelCol?: 0 | 1 | 2;
}

const SEEK_MS = 10_000;
/** Between the two answers of a question over the film. (`Moments.kt`) */
const PAIR_GAP = 24;

const RATE_BUTTONS: readonly { rating: Rating; key: string; iconIndex: number }[] = [
  { rating: "down", key: KEY.playerDown, iconIndex: 0 },
  { rating: "up", key: KEY.playerUp, iconIndex: 1 },
  { rating: "love", key: KEY.playerLove, iconIndex: 2 },
];

function streamFormatOf(attempt: Attempt): string {
  if (attempt.kind === "dash") return "dash";
  if (attempt.kind === "hls") return "hls";
  const lower = attempt.url.toLowerCase();
  if (lower.includes(".mpd")) return "dash";
  if (lower.includes(".mkv")) return "mkv";
  if (lower.includes(".mp4")) return "mp4";
  return "hls";
}

function httpHeadersOf(attempt: Attempt): string[] {
  return Object.entries(attempt.headers).map(([k, v]) => `${k}: ${v}`);
}

export function Watch(props: { shell: Shell; player?: VideoSurfacePort | undefined }) {
  const seen = () => props.shell.seen();

  const [shown, setShown] = createSignal(true);
  const [zone, setZone] = createSignal<Reach>("bar");
  const [topAt, setTopAt] = createSignal(0);
  const [rateAt, setRateAt] = createSignal(1);
  /** The rating given here, or not yet one: then it is the one the title came with. */
  const [given, setRated] = createSignal<Rating | null | undefined>(undefined);
  const rated = (): Rating | null => {
    const now = given();
    return now === undefined ? (seen().detail?.rating ?? null) : now;
  };
  /** Why the rating just given here was not kept: it goes back to what it was. */
  const unsaved = createMemo(() => {
    const lost = seen().unsaved;
    return lost?.command.command === "rate" && lost.command.title === seen().play?.title ? lost : null;
  });
  createEffect(() => {
    const lost = unsaved();
    if (lost !== null) setRated(lost.was as Rating | null);
  });
  const [choiceAt, setChoiceAt] = createSignal(0);

  const [panelOpen, setPanelOpen] = createSignal(false);
  const [panelCol, setPanelCol] = createSignal<0 | 1 | 2>(1);
  const [panelRow, setPanelRow] = createSignal(0);

  const [stayAt, setStayAt] = createSignal<0 | 1>(0);
  const [failedAt, setFailedAt] = createSignal<0 | 1>(0);

  // Reactive `<video>` node fields driven by `VideoBridgePlayer` commands
  const [videoControl, setVideoControl] = createSignal<"none" | "play" | "pause" | "stop" | "resume">("play");
  const [videoSeekS, setVideoSeekS] = createSignal<number | undefined>(undefined);
  const [selectedAudioId, setSelectedAudioId] = createSignal<string | undefined>(undefined);
  const [selectedSubId, setSelectedSubId] = createSignal<string | undefined>(undefined);
  const [activeGen, setActiveGen] = createSignal(0);

  onMount(() => {
    const bridge = props.player;
    if (!bridge) return;
    setActiveGen(bridge.currentGeneration());
    const handleCommand = (cmd: DriverCommand): void => {
      switch (cmd.op) {
        case "open":
          setActiveGen(cmd.generation);
          setVideoControl("play");
          // This screen stays when the next episode starts, and so would the last one's seek.
          setVideoSeekS(cmd.start_at_ms > 0 ? seekSeconds(undefined, cmd.start_at_ms) : undefined);
          break;
        case "pause":
          setVideoControl("pause");
          break;
        case "seek":
          setVideoSeekS((last) => seekSeconds(last, cmd.to_ms));
          break;
        case "select_audio":
          setSelectedAudioId(cmd.track);
          break;
        case "select_text":
          setSelectedSubId(cmd.track);
          break;
        case "close":
          setVideoControl("stop");
          break;
        case "play":
          setVideoControl("resume");
          break;
        case "rate":
        case "volume":
          break;
      }
    };
    const sub = bridge.subscribe(handleCommand);
    onCleanup(() => sub.stop());
  });

  const play = () => seen().play;
  // Memos, because the position alone changes `seen` once a second, and what waits on these two
  // must start again only when they change.
  const paused = createMemo(() => play()?.state === "paused");
  const over = createMemo(() => play()?.state === "ended" && play()?.still_asking !== true);
  const failed = createMemo(() => play()?.state === "failed");
  const failedWhy = (): string => seen().notice ?? say(seen().words, KEY.errorNoSource);
  // Try Again first, and first again at every new failure.
  createEffect(() => {
    if (failed()) setFailedAt(0);
  });
  const asking = () => play()?.still_asking === true;
  const buffering = () => {
    const st = play()?.state;
    return st === undefined || st === "resolving" || st === "starting" || st === "stalled" || st === "switching";
  };

  const scale = (): string => seen().words[KEY.textScale] ?? "1";
  const digits = (): string => seen().words[KEY.digits] ?? "latn";
  const live = (): boolean => isLiveStream(play(), seen().lengthMs);
  const seekable = (): boolean => canSeekStream(seen().lengthMs);

  const speedOffered = (): boolean => SPEED_WORKS && seekable();

  const wait = (ms: number, run: () => void) => props.shell.after?.(ms, run);
  const hiding = new Waiting(wait);
  const leaving = new Waiting(wait);
  onCleanup(() => {
    hiding.stop();
    leaving.stop();
  });

  /** Show the controls, and count again from now until they go. (`Watch.kt:339-347`) */
  function wake(): void {
    setShown(true);
    if (paused() || panelOpen()) hiding.stop();
    else
      hiding.start(SHOWN_MS, () => {
        setShown(false);
        setZone("bar");
      });
  }

  // A pause, a play and a closed panel each count as a press.
  createEffect(wake);

  // When the next episode is starting, the state moves on and this never reaches the back.
  createEffect(() => {
    if (over()) leaving.start(ENDED_WAIT_MS, () => props.shell.back());
    else leaving.stop();
  });

  const [style, setStyle] = createSignal(styleOf(undefined));
  onMount(() => {
    props.shell.ask(ROUTE.profileSettings(), (status, body) => {
      if (status < 200 || status > 299) return;
      try {
        setStyle(styleOf(decodeProfileSettings(body).subtitle_style));
      } catch {
        // The standard look stays.
      }
    });
  });

  createEffect(() => {
    if (!seekable()) {
      if (panelCol() === 2) setPanelOpen(false);
      setTopAt(0);
    }
  });

  const topControls = (): TopControl[] => {
    const out: TopControl[] = ["back"];
    if (seekable()) {
      out.push("restart");
      if (play()?.next_episode !== undefined) out.push("next");
    }
    return out;
  };

  const audioLines = (): Track[] => oneOfEachTrack(seen().audio);
  const subtitleLines = (): Track[] => mergedSubtitleLines(seen().text, sidecarTracksOf(play()));

  const stripChoices = (): StripChoice[] => {
    const words = seen().words;
    const audios = audioLines();
    const subs = subtitleLines();
    const currentAudio = audios.find((a) => a.selected === true) ?? audios[0];
    const currentSub = subs.find((s) => s.selected === true) ?? null;
    const firstSub = currentSub ?? subs[0] ?? null;

    const out: StripChoice[] = [];
    if (currentAudio !== undefined && (audios.length >= 2 || subs.length > 0)) {
      const audioName = currentAudio.label ?? currentAudio.lang ?? currentAudio.id;
      out.push({
        kind: "pair",
        word: audioName,
        ticked: currentSub === null,
        audioId: currentAudio.id,
        textId: null,
      });
      if (firstSub !== null) {
        out.push({
          kind: "pair",
          word: fill(say(words, KEY.playerWithSubtitles), "audio", audioName),
          ticked: currentSub !== null && currentSub.id === firstSub.id,
          audioId: currentAudio.id,
          textId: firstSub.id,
        });
      }
      if (audios.length > 1 || subs.length > 1) {
        out.push({
          kind: "other",
          word: say(words, KEY.playerOther),
          ticked: false,
          initialPanelCol: subs.length > 0 ? 1 : 0,
        });
      }
    } else if (subs.length > 0) {
      out.push({
        kind: "other",
        word: say(words, KEY.playerSubtitles),
        ticked: currentSub !== null,
        initialPanelCol: 1,
      });
    }
    if (canCycleSubtitleFile(play())) {
      out.push({
        kind: "next_subtitle",
        word: say(words, KEY.playerNextSubtitle),
        ticked: false,
      });
    }
    if (speedOffered()) {
      const ratePct = activeRatePercent(play());
      out.push({
        kind: "speed",
        word: `${say(words, KEY.playerSpeed)} ${formatRate(ratePct, digits())}`.trim(),
        ticked: ratePct !== 100,
        initialPanelCol: 2,
      });
    }
    return out;
  };

  function panelItemsFor(col: 0 | 1 | 2): { id: string; label: string; active: boolean; kind: "audio" | "sub_off" | "sub" | "next_sub" | "rate"; rate?: number }[] {
    const words = seen().words;
    if (col === 0) {
      return audioLines().map((t) => ({
        id: t.id,
        label: t.label ?? t.lang ?? t.id,
        active: t.selected === true,
        kind: "audio" as const,
      }));
    }
    if (col === 1) {
      const subs = subtitleLines();
      const anySelected = subs.some((s) => s.selected === true);
      const items: { id: string; label: string; active: boolean; kind: "sub_off" | "sub" | "next_sub" }[] = [
        {
          id: "__off__",
          label: say(words, KEY.playerSubtitlesOff),
          active: !anySelected,
          kind: "sub_off",
        },
        ...subs.map((t) => ({
          id: t.id,
          label: t.label ?? t.lang ?? t.id,
          active: t.selected === true,
          kind: "sub" as const,
        })),
      ];
      if (canCycleSubtitleFile(play())) {
        items.push({
          id: "__next_sub__",
          label: say(words, KEY.playerNextSubtitle),
          active: false,
          kind: "next_sub",
        });
      }
      return items;
    }
    const currentRate = activeRatePercent(play());
    return PLAYBACK_RATES.map((pct) => ({
      id: `rate-${pct}`,
      label: formatRate(pct, digits()),
      active: currentRate === pct,
      kind: "rate" as const,
      rate: pct,
    }));
  }

  function openPanel(col: 0 | 1 | 2): void {
    const items = panelItemsFor(col);
    const activeIdx = Math.max(0, items.findIndex((i) => i.active));
    setPanelCol(col);
    setPanelRow(activeIdx);
    setPanelOpen(true);
  }

  function leave(): void {
    props.shell.act({ action: "stop" });
    props.shell.back();
  }

  function togglePlayPause(): void {
    props.shell.act({ action: paused() ? "unpause" : "pause" });
  }

  function seekBy(deltaMs: number): void {
    const len = seen().lengthMs;
    if (!canSeekStream(len)) return;
    const raw = seen().positionMs + deltaMs;
    const clamped = Math.min(len, Math.max(0, raw));
    props.shell.act({ action: "seek", to_ms: clamped });
  }

  function goNextEpisode(): void {
    const currentPlay = play();
    const nextEp = currentPlay?.next_episode;
    const title = currentPlay?.title ?? seen().route?.title;
    if (!seekable() || !nextEp || !title) return;
    props.shell.swap(watchAddress(title, nextEp.season, nextEp.episode));
  }

  function retryPlayback(): void {
    const title = play()?.title ?? seen().route?.title;
    const ep = play()?.episode ?? seen().route?.episode;
    if (title) {
      props.shell.act(ep ? { action: "play", title, episode: ep } : { action: "play", title });
    } else {
      props.shell.retry();
    }
  }

  function applyStripChoice(choice: StripChoice): void {
    if (choice.kind === "other" || choice.kind === "speed") {
      openPanel(choice.initialPanelCol ?? 1);
      return;
    }
    if (choice.kind === "next_subtitle") {
      props.shell.act({ action: "next_subtitle_file" });
      return;
    }
    if (choice.audioId !== undefined) {
      props.shell.act({ action: "select_audio", track: choice.audioId });
    }
    if (choice.textId === null) {
      props.shell.act({ action: "select_text" });
    } else if (choice.textId !== undefined) {
      props.shell.act({ action: "select_text", track: choice.textId });
    }
  }

  function read(word: Word): boolean {
    if (panelOpen()) {
      const col = panelCol();
      const items = panelItemsFor(col);
      switch (word) {
        case "back":
          setPanelOpen(false);
          return true;
        case "left":
          if (col > 0) {
            const nextCol = (col - 1) as 0 | 1 | 2;
            const nextItems = panelItemsFor(nextCol);
            setPanelCol(nextCol);
            setPanelRow(Math.max(0, nextItems.findIndex((i) => i.active)));
          }
          return true;
        case "right": {
          const maxCol: 1 | 2 = speedOffered() ? 2 : 1;
          if (col < maxCol) {
            const nextCol = (col + 1) as 0 | 1 | 2;
            const nextItems = panelItemsFor(nextCol);
            setPanelCol(nextCol);
            setPanelRow(Math.max(0, nextItems.findIndex((i) => i.active)));
          }
          return true;
        }
        case "up":
          if (panelRow() > 0) setPanelRow(panelRow() - 1);
          return true;
        case "down":
          if (panelRow() + 1 < items.length) setPanelRow(panelRow() + 1);
          return true;
        case "ok": {
          const picked = items[panelRow()];
          if (!picked) return true;
          if (picked.kind === "audio") {
            props.shell.act({ action: "select_audio", track: picked.id });
          } else if (picked.kind === "sub_off") {
            props.shell.act({ action: "select_text" });
          } else if (picked.kind === "sub") {
            props.shell.act({ action: "select_text", track: picked.id });
          } else if (picked.kind === "next_sub") {
            props.shell.act({ action: "next_subtitle_file" });
          } else if (picked.kind === "rate" && seekable() && picked.rate !== undefined) {
            props.shell.act({ action: "set_rate", percent: picked.rate });
          }
          return true;
        }
      }
    }

    if (asking()) {
      if (word === "back") {
        leave();
        return true;
      }
      if (word === "left") setStayAt(0);
      else if (word === "right") setStayAt(1);
      else if (word === "ok") {
        if (stayAt() === 0) {
          if (stillYes(play()) === "next") goNextEpisode();
          else props.shell.act({ action: "unpause" });
        } else {
          leave();
        }
      }
      return true;
    }

    if (failed()) {
      if (word === "back") {
        leave();
        return true;
      }
      if (word === "left") setFailedAt(0);
      else if (word === "right") setFailedAt(1);
      else if (word === "ok") {
        if (failedAt() === 0) retryPlayback();
        else leave();
      }
      return true;
    }

    if (word === "back") {
      if (!paused() && shown() && zone() !== "bar") {
        hiding.stop();
        setShown(false);
        setZone("bar");
        return true;
      }
      leave();
      return true;
    }

    const wasHidden = !shown();
    wake();

    const win = activeSkipWindow(play(), seen().positionMs, seen().lengthMs);
    if (word === "ok" && wasHidden) {
      if (win !== null) {
        if (win.kind === "credits") goNextEpisode();
        else if (seekable()) props.shell.act({ action: "seek", to_ms: skipWindowTargetMs(win) });
      } else {
        togglePlayPause();
      }
      return true;
    }

    switch (zone()) {
      case "bar":
        if (word === "ok") {
          if (win !== null && !paused()) {
            if (win.kind === "credits") goNextEpisode();
            else if (seekable()) props.shell.act({ action: "seek", to_ms: skipWindowTargetMs(win) });
          } else {
            togglePlayPause();
          }
        } else if (word === "left") {
          if (seekable()) seekBy(-SEEK_MS);
        } else if (word === "right") {
          if (seekable()) seekBy(SEEK_MS);
        } else if (word === "up" && !wasHidden) {
          setZone(paused() ? "rate" : "top");
        } else if (word === "down" && !wasHidden) {
          const choices = stripChoices();
          if (choices.length > 0) {
            setZone("tracks");
            const idx = choices.findIndex((c) => c.ticked);
            setChoiceAt(idx >= 0 ? idx : 0);
          }
        }
        return true;

      case "tracks":
        if (word === "left") {
          if (choiceAt() > 0) setChoiceAt(choiceAt() - 1);
        } else if (word === "right") {
          if (choiceAt() + 1 < stripChoices().length) setChoiceAt(choiceAt() + 1);
        } else if (word === "up") {
          setZone("bar");
        } else if (word === "ok") {
          const picked = stripChoices()[choiceAt()];
          if (picked) applyStripChoice(picked);
        }
        return true;

      case "rate":
        if (word === "left") {
          if (rateAt() > 0) setRateAt(rateAt() - 1);
        } else if (word === "right") {
          if (rateAt() + 1 < RATE_BUTTONS.length) setRateAt(rateAt() + 1);
        } else if (word === "up") {
          setZone("top");
        } else if (word === "down") {
          setZone("bar");
        } else if (word === "ok") {
          const btn = RATE_BUTTONS[rateAt()];
          const title = play()?.title ?? seen().route?.title;
          if (btn && title) {
            const nextRating = rated() === btn.rating ? null : btn.rating;
            setRated(nextRating);
            props.shell.act({
              action: "command",
              command:
                nextRating === null
                  ? { command: "rate", title }
                  : { command: "rate", title, rating: nextRating },
            });
          }
        }
        return true;

      case "top": {
        const controls = topControls();
        const clampedTop = Math.min(topAt(), controls.length - 1);
        if (word === "left") {
          if (clampedTop > 0) setTopAt(clampedTop - 1);
        } else if (word === "right") {
          if (clampedTop + 1 < controls.length) setTopAt(clampedTop + 1);
        } else if (word === "down") {
          setZone(paused() ? "rate" : "bar");
        } else if (word === "ok") {
          const ctrl = controls[clampedTop];
          if (ctrl === "back") leave();
          else if (ctrl === "restart" && seekable()) props.shell.act({ action: "seek", to_ms: 0 });
          else if (ctrl === "next") goNextEpisode();
        }
        return true;
      }
    }
  }

  function media(word: MediaWord): boolean {
    if (asking() || failed()) return false;
    switch (word) {
      case "play_pause":
        wake();
        togglePlayPause();
        return true;
      case "play":
        wake();
        props.shell.act({ action: "unpause" });
        return true;
      case "pause":
        wake();
        props.shell.act({ action: "pause" });
        return true;
      case "rewind":
        wake();
        if (seekable()) seekBy(-SEEK_MS);
        return true;
      case "fast_forward":
        wake();
        if (seekable()) seekBy(SEEK_MS);
        return true;
      case "replay":
        wake();
        if (seekable()) seekBy(-SEEK_MS);
        return true;
      case "options":
        if (panelOpen()) setPanelOpen(false);
        else openPanel(1);
        return true;
    }
  }

  function says(): string {
    const words = seen().words;
    if (panelOpen()) {
      return panelItemsFor(panelCol())[panelRow()]?.label ?? "";
    }
    if (asking()) {
      return say(words, stayAt() === 0 ? KEY.playerStillYes : KEY.playerStillNo);
    }
    if (failed()) {
      return sayBoth(failedWhy(), say(words, failedAt() === 0 ? KEY.problemRetry : KEY.playerBack));
    }
    if (!shown()) {
      return seen().detail?.name ?? "";
    }
    if (zone() === "top") {
      const ctrl = topControls()[Math.min(topAt(), topControls().length - 1)] ?? "back";
      return say(
        words,
        ctrl === "back" ? KEY.playerBack : ctrl === "restart" ? KEY.playerRestart : KEY.playerNext,
      );
    }
    if (zone() === "rate") {
      return sayBoth(unsaved()?.why ?? "", say(words, RATE_BUTTONS[rateAt()]?.key ?? KEY.playerUp));
    }
    if (zone() === "tracks") {
      return stripChoices()[choiceAt()]?.word ?? "";
    }
    return say(words, paused() ? KEY.play : KEY.sayPause);
  }

  // Player timeline is ALWAYS LTR (`Watch.kt:452`), regardless of interface reading direction.
  const { ref } = screenRemote({ read, rtl: () => false, says, media });

  /** The lines of a column above its top: only the one the remote is on moves. */
  const pushed = (col: 0 | 1 | 2): number => (panelCol() === col ? panelPushed(panelRow()) : 0);

  const look = () => cueLook(style());
  const cueText = (): string => activeCueAt(seen().cues, seen().positionMs);
  const ageText = (): string => activeAgeCard(play(), seen().positionMs);
  const skipWin = () => activeSkipWindow(play(), seen().positionMs, seen().lengthMs);
  const skipLabel = (): string => {
    const w = skipWin();
    if (!w) return "";
    const words = seen().words;
    if (w.kind === "intro") return say(words, KEY.playerSkipIntro);
    if (w.kind === "recap") return say(words, KEY.playerSkipRecap);
    if (w.kind === "credits") return say(words, KEY.playerNext);
    return "";
  };

  const hint = (): string => unsaved()?.why ?? say(seen().words, KEY.playerHint);

  /** Where two pills side by side start, so that together they stand in the middle in every language. */
  const pairStart = (first: string, second: string): number =>
    Math.round((SCREEN_WIDE - pillWide(first, null, scale()) - PAIR_GAP - pillWide(second, null, scale())) / 2);

  const progressRatio = (): number => {
    const len = seen().lengthMs;
    if (len <= 0) return 0;
    return Math.min(1, Math.max(0, seen().positionMs / len));
  };

  const BAR_X = 392;
  const BAR_W = 1220;
  const BAR_Y = 890;
  const titleName = (): string => seen().detail?.name ?? "";
  const titleMark = (): string | null => logo(seen().detail?.images);

  return (
    <group ref={ref}>
      <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color="0x000000ff" />

      {/* RSG 2.0 `<video>` SceneGraph node wired to active stream attempt and `VideoBridgePlayer` */}
      <Show when={seen().activeAttempt} keyed>
        {(attempt: Attempt) => (
          <video
            width={SCREEN_WIDE}
            height={SCREEN_HIGH}
            enableUI={false}
            notificationInterval={1}
            control={videoControl()}
            seek={videoSeekS()}
            audioTrack={selectedAudioId()}
            subtitleTrack={selectedSubId()}
            content={
              <contentNode
                url={attempt.url}
                streamFormat={streamFormatOf(attempt)}
                httpHeaders={httpHeadersOf(attempt)}
              />
            }
            onState={(state) => {
              const bridge = props.player;
              if (!bridge) return;
              const gen = activeGen();
              if (state === "playing") bridge.report(gen, { kind: "first_frame" });
              else if (state === "buffering") bridge.report(gen, { kind: "stalled" });
              else if (state === "finished") bridge.report(gen, { kind: "ended" });
              else if (state === "error") {
                bridge.report(gen, {
                  kind: "error",
                  class: "unknown",
                });
              }
            }}
            onPosition={(posSeconds) => {
              props.player?.report(activeGen(), {
                kind: "position",
                time_ms: Math.round(posSeconds * 1000),
                ...(seen().lengthMs > 0 ? { duration_ms: seen().lengthMs } : {}),
              });
            }}
            onDuration={(durSeconds) => {
              const durMs = Math.round(durSeconds * 1000);
              props.player?.report(activeGen(), {
                kind: "position",
                time_ms: seen().positionMs,
                duration_ms: Number.isFinite(durMs) ? Math.max(0, durMs) : 0,
              });
            }}
            onAvailableAudioTracks={(tracks) => {
              const mapped: Track[] = tracks.map((t, idx) => ({
                id: t.Track,
                label: t.Name || t.Language || t.Track,
                lang: t.Language,
                selected: selectedAudioId() ? t.Track === selectedAudioId() : idx === 0,
              }));
              props.player?.report(activeGen(), {
                kind: "tracks",
                audio: mapped,
                text: seen().text,
              });
            }}
            onAvailableSubtitleTracks={(tracks) => {
              const mapped: Track[] = tracks.map((t) => ({
                id: t.TrackName,
                label: t.Description || t.Language || t.TrackName,
                lang: t.Language,
                selected: selectedSubId() !== undefined && t.TrackName === selectedSubId(),
              }));
              props.player?.report(activeGen(), {
                kind: "tracks",
                audio: seen().audio,
                text: mapped,
              });
            }}
          />
        )}
      </Show>

      {/* Optional subtle backdrop wash while resolving / in headless SceneGraph snapshots */}
      <Show when={buffering() && !failed()}>
        <group translation={[912, 492]}>
          <rectangle
            width={96}
            height={96}
            color={white(22)}
            effect={<effect borderRadius={96 / 2} />}
          />
          <rectangle
            translation={[18, 18]}
            width={60}
            height={60}
            color={COLOUR.accent}
            effect={<effect borderRadius={60 / 2} />}
          />
        </group>
      </Show>

      {/* Age rating card window (`Watch.kt:533`, positioned below top controls when overlay is visible) */}
      <Show when={!failed() && ageText() !== ""}>
        {(() => {
          const parsed = () => {
            const raw = ageText().trim();
            const split = raw.split(/\s*[·|]\s*/);
            return {
              label: split[0] ?? raw,
              reasons: split.slice(1).join(" · "),
            };
          };
          const ratingLabel = () => parsed().label;
          const reasons = () => parsed().reasons;
          const cardY = () => (shown() && !panelOpen() && !asking() ? 252 : 96);
          const ticketW = () => ageTicketWide(ratingLabel(), scale());
          const reasonsW = () => (reasons() !== "" ? Math.min(540, textWide(reasons(), 24) + 28) : 0);
          const boxW = () => 32 + ticketW() + (reasons() !== "" ? 18 + reasonsW() : 0);
          const mark = () => ageMarkOf(ratingLabel(), seen().detail?.age);
          return (
            <group translation={[120, cardY()]}>
              <rectangle
                width={boxW()}
                height={58}
                color={black(74)}
                effect={<effect borderRadius={ROUND.chip} />}
              />
              <AgeTicket
                label={ratingLabel()}
                mark={mark()}
                x={16}
                y={12}
                scale={scale()}
              />
              <Show when={reasons() !== ""}>
                <label
                  text={reasons()}
                  translation={[16 + ticketW() + 18, 0]}
                  width={reasonsW()}
                  height={58}
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont("small", false, scale())}
                  color={COLOUR.text}
                />
              </Show>
            </group>
          );
        })()}
      </Show>

      {/* Sidecar subtitle cue overlay pill (lifts above transport bar when controls are shown) */}
      <Show when={!failed() && cueText() !== ""}>
        {(() => {
          const text = () => cueText();
          const lines = () => text().split("\n");
          const maxLine = () =>
            lines().reduce((m, line) => Math.max(m, textWide(line, 34) * look().grow), 160);
          const boxW = () => Math.round(Math.min(1440, Math.max(240, maxLine() + 72)));
          const boxH = () => Math.round(Math.max(66, lines().length * 46 * look().grow + 24));
          const boxY = () => (shown() ? 672 - (boxH() - 66) : 920 - (boxH() - 66));
          const boxX = () => Math.round((SCREEN_WIDE - boxW()) / 2);
          return (
            <group translation={[boxX(), boxY()]}>
              <rectangle
                width={boxW()}
                height={boxH()}
                color={black(look().dark)}
                effect={<effect borderRadius={ROUND.field} />}
              />
              <label
                text={text()}
                translation={[24, 10]}
                width={boxW() - 48}
                height={boxH() - 20}
                horizAlign="center"
                vertAlign="center"
                wrap={true}
                maxLines={3}
                font={scaledFont(look().font, false, scale())}
                color={look().yellow ? SUBTITLE_YELLOW : COLOUR.text}
              />
            </group>
          );
        })()}
      </Show>

      {/* Transport & choice controls overlay (`Watch.kt:520-531`) */}
      <Show when={!failed() && shown() && !panelOpen() && !asking()}>
        <group>
          {/* Top & bottom scrim gradients */}
          <rectangle
            width={SCREEN_WIDE}
            height={260}
            color={COLOUR.none}
            effect={
              <effect
                gradientStyle="linear"
                gradientAngle={90}
                gradientColors={["0x000000cc", "0x00000055", "0x00000000"]}
              />
            }
          />
          <rectangle
            translation={[0, SCREEN_HIGH - 360]}
            width={SCREEN_WIDE}
            height={360}
            color={COLOUR.none}
            effect={
              <effect
                gradientStyle="linear"
                gradientAngle={90}
                gradientColors={["0x00000000", "0x00000099", "0x000000ee"]}
              />
            }
          />

          {/* Top-left circular 72x72 icon buttons with focused label below (`side-watch.jpg`, `android-tv.md`) */}
          <For each={topControls()}>
            {(ctrl: TopControl, idx: () => number) => {
              const focused = () =>
                zone() === "top" && Math.min(topAt(), topControls().length - 1) === idx();
              const labelKey =
                ctrl === "back"
                  ? KEY.playerBack
                  : ctrl === "restart"
                    ? KEY.playerRestart
                    : KEY.playerNext;
              const iconName =
                ctrl === "back" ? ICON.back : ctrl === "restart" ? ICON.restart : ICON.next;
              const cx = 120 + idx() * 124;
              const word = () => say(seen().words, labelKey);
              return (
                <group>
                  <group translation={[cx, 112]}>
                    <rectangle
                      width={72}
                      height={72}
                      color={focused() ? COLOUR.focus : white(18)}
                      effect={<effect borderRadius={ROUND.button(72)} />}
                    />
                    <poster
                      translation={[15, 15]}
                      width={42}
                      height={42}
                      audioGuideText={word()}
                      blendColor={focused() ? COLOUR.background : COLOUR.text}
                      uri={icon(iconName)}
                    />
                  </group>
                  <Show when={focused() && word() !== ""}>
                    <label
                      text={word()}
                      translation={[Math.max(PAGE_EDGE, cx - 74), 196]}
                      width={220}
                      horizAlign="center"
                      maxLines={1}
                      font={scaledFont("small", true, scale())}
                      color={COLOUR.text}
                    />
                  </Show>
                </group>
              );
            }}
          </For>

          {/* Top-right title name (never raw wire id) and localized S:E label */}
          <group translation={[1060, 104]}>
            <Show when={titleName() !== ""}>
              <label
                text={titleName()}
                width={740}
                horizAlign="right"
                maxLines={1}
                font={scaledFont("large", true, scale())}
                color={COLOUR.text}
              />
            </Show>
            <Show when={play()?.episode ?? seen().route?.episode} keyed>
              {(ep) => (
                <label
                  text={`S${localizedDigits(ep.season, digits())}: E${localizedDigits(ep.episode, digits())}`}
                  translation={[0, 48]}
                  width={740}
                  horizAlign="right"
                  font={scaledFont("medium", false, scale())}
                  color={COLOUR.muted}
                />
              )}
            </Show>
          </group>

          {/* Paused show logo/title + labeled rating pills + player.hint (`side-watch.jpg`, `android-tv.md`) */}
          <Show when={paused()}>
            <group>
              <Show
                when={titleMark()}
                keyed
                fallback={
                  <Show when={titleName() !== ""}>
                    <label
                      text={titleName()}
                      translation={[120, 484]}
                      width={760}
                      maxLines={2}
                      wrap={true}
                      font={scaledFont("xlarge", true, scale())}
                      color={COLOUR.text}
                    />
                  </Show>
                }
              >
                {(markUrl: string) => (
                  <poster
                    translation={[120, 452]}
                    width={420}
                    height={104}
                    loadDisplayMode="scaleToFit"
                    audioGuideText={titleName()}
                    uri={markUrl}
                  />
                )}
              </Show>
              {(() => {
                let rx = 120;
                const placed = RATE_BUTTONS.map((btn, idx) => {
                  const word = say(seen().words, btn.key);
                  const w = Math.max(176, textWide(word, 26) + 92);
                  const item = { btn, idx, x: rx, w, word };
                  rx += w + 16;
                  return item;
                });
                return (
                  <For each={placed}>
                    {(item) => {
                      const focused = () => zone() === "rate" && rateAt() === item.idx;
                      const active = () => rated() === item.btn.rating;
                      const iconSpec = RATING_ICONS[item.btn.iconIndex];
                      const ink = () => (focused() ? COLOUR.background : COLOUR.text);
                      return (
                        <group translation={[item.x, 596]}>
                          <rectangle
                            width={item.w}
                            height={62}
                            color={focused() ? COLOUR.focus : active() ? white(32) : white(18)}
                            effect={<effect borderRadius={ROUND.button(62)} />}
                          />
                          <poster
                            translation={[22, 14]}
                            width={34}
                            height={34}
                            audioGuideText={item.word}
                            blendColor={ink()}
                            uri={icon(
                              active()
                                ? (iconSpec?.filled ?? ICON.thumbUp)
                                : (iconSpec?.plain ?? ICON.thumbUp),
                            )}
                          />
                          <label
                            text={item.word}
                            translation={[66, 0]}
                            width={item.w - 86}
                            height={62}
                            vertAlign="center"
                            maxLines={1}
                            font={scaledFont("small", focused() || active(), scale())}
                            color={ink()}
                          />
                        </group>
                      );
                    }}
                  </For>
                );
              })()}
              <Show when={hint() !== ""}>
                <label
                  text={hint()}
                  translation={[120, 676]}
                  width={1200}
                  maxLines={1}
                  font={scaledFont("small", false, scale())}
                  color={COLOUR.muted}
                />
              </Show>
            </group>
          </Show>

          {/* Transport play/pause circle + elapsed clock LEFT + track MIDDLE + total clock RIGHT */}
          <group translation={[120, BAR_Y - 35]}>
            <rectangle
              width={78}
              height={78}
              color={zone() === "bar" ? COLOUR.focus : white(22)}
              effect={<effect borderRadius={ROUND.button(78)} />}
            />
            <poster
              translation={[21, 21]}
              width={36}
              height={36}
              blendColor={zone() === "bar" ? COLOUR.background : COLOUR.text}
              uri={icon(paused() ? ICON.play : ICON.pause)}
            />
          </group>

          {/* Progress track (always LTR) or localized LIVE indicator when duration_ms == 0 */}
          <Show
            when={!live()}
            fallback={
              <group translation={[224, BAR_Y - 19]}>
                <rectangle
                  width={Math.max(126, textWide(say(seen().words, KEY.playerLive), 24) + 64)}
                  height={46}
                  color={white(16)}
                  effect={<effect borderRadius={ROUND.chip} />}
                />
                <rectangle
                  translation={[18, 16]}
                  width={14}
                  height={14}
                  color={COLOUR.join}
                  effect={<effect borderRadius={14 / 2} />}
                />
                <label
                  text={say(seen().words, KEY.playerLive)}
                  translation={[42, 0]}
                  width={Math.max(76, textWide(say(seen().words, KEY.playerLive), 24) + 12)}
                  height={46}
                  vertAlign="center"
                  maxLines={1}
                  font={scaledFont("small", true, scale())}
                  color={COLOUR.text}
                />
              </group>
            }
          >
            {/* Elapsed time on LEFT of bar (wide enough so 1:23:45 never wraps) */}
            <label
              text={formatClock(seen().positionMs, digits())}
              translation={[214, BAR_Y - 19]}
              width={158}
              height={46}
              horizAlign="right"
              vertAlign="center"
              maxLines={1}
              font={scaledFont("small", true, scale())}
              color={COLOUR.text}
            />
            <group translation={[BAR_X, BAR_Y]}>
              <rectangle
                width={BAR_W}
                height={8}
                color={white(28)}
                effect={<effect borderRadius={4} />}
              />
              <Show when={progressRatio() > 0}>
                <rectangle
                  width={Math.max(8, Math.round(BAR_W * progressRatio()))}
                  height={8}
                  color={COLOUR.accent}
                  effect={<effect borderRadius={4} />}
                />
              </Show>
              <Show when={seekable()}>
                <rectangle
                  translation={[Math.round(BAR_W * progressRatio()) - 12, -8]}
                  width={24}
                  height={24}
                  color={zone() === "bar" ? COLOUR.focus : COLOUR.accent}
                  effect={<effect borderRadius={12} />}
                />
              </Show>
            </group>
            {/* Total duration on RIGHT of bar */}
            <label
              text={formatClock(seen().lengthMs, digits())}
              translation={[BAR_X + BAR_W + 22, BAR_Y - 19]}
              width={168}
              height={46}
              horizAlign="left"
              vertAlign="center"
              maxLines={1}
              font={scaledFont("small", false, scale())}
              color={COLOUR.muted}
            />
          </Show>

          {/* Bottom quick choice strip with checkmark icon on active chips (`Choices.kt`, `side-watch.jpg`) */}
          {(() => {
            let x = 120;
            const placed = stripChoices().map((choice, idx) => {
              const hasIcon = choice.ticked || choice.kind === "speed";
              const w = Math.max(148, textWide(choice.word, 24) + (hasIcon ? 84 : 56));
              const entry = { choice, idx, x, w, hasIcon };
              x += w + 14;
              return entry;
            });
            return (
              <For each={placed}>
                {(entry) => {
                  const focused = () => zone() === "tracks" && choiceAt() === entry.idx;
                  const ink = () => (focused() ? COLOUR.background : COLOUR.text);
                  return (
                    <group translation={[entry.x, 954]}>
                      <rectangle
                        width={entry.w}
                        height={54}
                        color={
                          focused()
                            ? COLOUR.focus
                            : entry.choice.ticked
                              ? white(28)
                              : white(14)
                        }
                        effect={<effect borderRadius={ROUND.button(54)} />}
                      />
                      <Show when={entry.hasIcon}>
                        <poster
                          translation={[20, 14]}
                          width={26}
                          height={26}
                          blendColor={ink()}
                          uri={icon(entry.choice.ticked ? ICON.checkTick : ICON.speed)}
                        />
                      </Show>
                      <label
                        text={entry.choice.word}
                        translation={[entry.hasIcon ? 54 : 0, 0]}
                        width={entry.hasIcon ? entry.w - 72 : entry.w}
                        height={54}
                        horizAlign={entry.hasIcon ? "left" : "center"}
                        vertAlign="center"
                        maxLines={1}
                        font={scaledFont("small", focused() || entry.choice.ticked, scale())}
                        color={ink()}
                      />
                    </group>
                  );
                }}
              </For>
            );
          })()}
        </group>
      </Show>

      {/* Skip Intro / Skip Recap / Next Episode moment pill (`Watch.kt:534-540`) */}
      <Show when={!failed() && !panelOpen() && !asking() && skipLabel() !== ""}>
        {(() => {
          const word = () => skipLabel();
          const w = () => Math.max(220, textWide(word(), 30) + 76);
          const y = () => (shown() ? 738 : 892);
          return (
            <group translation={[SCREEN_WIDE - 120 - w(), y()]}>
              <rectangle
                width={w()}
                height={72}
                color={COLOUR.focus}
                effect={<effect borderRadius={ROUND.button(72)} />}
              />
              <label
                text={word()}
                width={w()}
                height={72}
                horizAlign="center"
                vertAlign="center"
                font={scaledFont("medium", true, scale())}
                color={COLOUR.background}
              />
            </group>
          );
        })()}
      </Show>

      {/* Full 3-column TrackPanel: Audio | Subtitles (+ Try another subtitle) | Playback speed */}
      <Show when={panelOpen()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(84)} />
          <group translation={[160, 136]}>
            <rectangle
              width={1600}
              height={808}
              color={COLOUR.surface}
              effect={<effect borderRadius={ROUND.panel} />}
            />

            <For
              each={speedOffered() ? [
                { col: 0 as const, x: 56, titleKey: KEY.playerAudio, w: 472 },
                { col: 1 as const, x: 564, titleKey: KEY.playerSubtitles, w: 512 },
                { col: 2 as const, x: 1112, titleKey: KEY.playerSpeed, w: 432 },
              ] : [
                { col: 0 as const, x: 56, titleKey: KEY.playerAudio, w: 726 },
                { col: 1 as const, x: 818, titleKey: KEY.playerSubtitles, w: 726 },
              ]}
            >
              {(column) => (
                <group translation={[column.x, 48]}>
                  <label
                    text={say(seen().words, column.titleKey)}
                    width={column.w}
                    font={scaledFont("large", true, scale())}
                    color={panelCol() === column.col ? COLOUR.text : COLOUR.muted}
                  />
                  <rectangle
                    translation={[0, 56]}
                    width={column.w}
                    height={3}
                    color={panelCol() === column.col ? COLOUR.accent : white(14)}
                  />

                  <For each={panelItemsFor(column.col).slice(pushed(column.col), pushed(column.col) + PANEL_ROWS)}>
                    {(item, rIdx: () => number) => {
                      const focused = () => panelCol() === column.col && panelRow() === rIdx() + pushed(column.col);
                      return (
                        <group translation={[0, 82 + rIdx() * 72]}>
                          <rectangle
                            width={column.w}
                            height={62}
                            color={
                              focused()
                                ? COLOUR.focus
                                : item.active
                                  ? COLOUR.tabHere
                                  : COLOUR.none
                            }
                            effect={<effect borderRadius={ROUND.button(62)} />}
                          />
                          <Show when={item.active}>
                            <poster
                              translation={[18, 17]}
                              width={28}
                              height={28}
                              blendColor={focused() ? COLOUR.background : COLOUR.accent}
                              uri={icon(ICON.checkTick)}
                            />
                          </Show>
                          <label
                            text={item.label}
                            translation={[52, 0]}
                            width={column.w - 76}
                            height={62}
                            vertAlign="center"
                            font={scaledFont("medium", focused() || item.active, scale())}
                            color={focused() ? COLOUR.background : COLOUR.text}
                          />
                        </group>
                      );
                    }}
                  </For>
                </group>
              )}
            </For>
          </group>
        </group>
      </Show>

      {/* "Still watching?" overlay (`Watch.kt:544`) */}
      <Show when={asking()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(84)} />
          <group translation={[460, 320]}>
            <rectangle
              width={1000}
              height={420}
              color={COLOUR.surface}
              effect={<effect borderRadius={ROUND.panel} />}
            />
            <label
              text={say(seen().words, KEY.playerStill)}
              translation={[80, 96]}
              width={840}
              horizAlign="center"
              wrap={true}
              maxLines={2}
              font={scaledFont("large", true, scale())}
              color={COLOUR.text}
            />
            <Pill
              word={say(seen().words, KEY.playerStillYes)}
              on={stayAt() === 0}
              x={pairStart(say(seen().words, KEY.playerStillYes), say(seen().words, KEY.playerStillNo)) - 460}
              y={264}
              scale={scale()}
            />
            <Pill
              word={say(seen().words, KEY.playerStillNo)}
              on={stayAt() === 1}
              x={
                pairStart(say(seen().words, KEY.playerStillYes), say(seen().words, KEY.playerStillNo)) -
                460 +
                pillWide(say(seen().words, KEY.playerStillYes), null, scale()) +
                PAIR_GAP
              }
              y={264}
              scale={scale()}
            />
          </group>
        </group>
      </Show>

      {/* Failed playback recovery overlay (`Watch.kt:502-519`) */}
      <Show when={failed()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(88)} />
          <label
            text={failedWhy()}
            translation={[410, 410]}
            width={1100}
            horizAlign="center"
            wrap={true}
            maxLines={3}
            font={scaledFont("large", true, scale())}
            color={COLOUR.text}
          />
          <group translation={[pairStart(say(seen().words, KEY.problemRetry), say(seen().words, KEY.playerBack)), 560]}>
            <Pill
              word={say(seen().words, KEY.problemRetry)}
              on={failedAt() === 0}
              x={0}
              y={0}
              scale={scale()}
            />
            <Pill
              word={say(seen().words, KEY.playerBack)}
              on={failedAt() === 1}
              x={pillWide(say(seen().words, KEY.problemRetry), null, scale()) + PAIR_GAP}
              y={0}
              scale={scale()}
            />
          </group>
        </group>
      </Show>
    </group>
  );
}

export const WATCH_LAYOUT = { pillHigh: PILL.high };
