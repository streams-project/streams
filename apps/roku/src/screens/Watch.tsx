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
import { encodeReport } from "../encode";
import { logo } from "../art";
import type { Attempt, DriverCommand, Rating, TitleDetail, Track } from "../contract";
import { ICON, RATING_ICONS, icon } from "../icons";
import { decodeProfileSettings } from "../decode";
import type { MediaWord, Word } from "../keys";
import { COLOUR, PAGE_EDGE, ROUND, SCREEN_HIGH, SCREEN_WIDE, across, lineStart } from "../numbers";
import { AGE_TICKET, PILL, ageMarkOf, black, seeThrough, white } from "../parts";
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
import { lineGap, textWide, typeFactor, typeSize } from "../type";
import {
  BUILD,
  ENDED_WAIT_MS,
  PANEL,
  PANEL_ROWS,
  PLAYER,
  REPORT_KINDS,
  SHOWN_MS,
  SPEED_WORKS,
  Waiting,
  cueLook,
  episodesOffered,
  isPlaying,
  knobAt,
  pairPlaces,
  panelColumns,
  panelPushed,
  placesOf,
  reportDetail,
  reportOffered,
  reportOpened,
  reportPress,
  seekSeconds,
  stillYes,
  topControlsOf,
  type ReportPanel,
  type TopControl,
} from "./watching";
import { KEY, fill, number as localizedDigits, say, sayBoth } from "../words";
import { Episodes } from "./Episodes";
import { AgeTicket, Pill, pillWide } from "./Parts";
import { scaledFont } from "./TypeFace";
import { screenRemote } from "./remote";

type Reach = "top" | "rate" | "bar" | "tracks";

interface StripChoice {
  kind: "pair" | "other" | "next_subtitle" | "speed";
  word: string;
  ticked: boolean;
  audioId?: string;
  textId?: string | null;
  initialPanelCol?: 0 | 1 | 2;
}

const SEEK_MS = 10_000;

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

  /** The report open over the film, or none. */
  const [report, setReport] = createSignal<ReportPanel | null>(null);
  /** The episodes over the film, which waits for them. */
  const [browsing, setBrowsing] = createSignal(false);
  let listed = false;
  let waited = false;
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

  const topControls = (): TopControl[] =>
    topControlsOf({
      seekable: seekable(),
      next: play()?.next_episode !== undefined,
      episodes: episodesOffered(play(), seen().detail),
      report: reportOffered(seen().profiles.length, seen().words),
    });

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

  function browse(): void {
    waited = !paused();
    if (waited) props.shell.act({ action: "pause" });
    listed = true;
    setBrowsing(true);
  }

  /** Takes the episodes down and the remote back. */
  function closeEpisodes(): boolean {
    if (!listed) return false;
    listed = false;
    setBrowsing(false);
    focusFilm();
    return true;
  }

  function stopBrowsing(): void {
    if (!closeEpisodes()) return;
    if (waited) props.shell.act({ action: "unpause" });
    wake();
  }

  function chooseEpisode(season: number, episode: number): void {
    const now = play();
    if (!now || isPlaying(now.episode, season, episode)) stopBrowsing();
    else props.shell.swap(watchAddress(now.title, season, episode));
  }

  // They close when the film moves on to another episode.
  const onFilm = createMemo(() => `${play()?.title} ${play()?.episode?.season}x${play()?.episode?.episode}`);
  createEffect(() => {
    onFilm();
    closeEpisodes();
  });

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

  function sendReport(code: string): void {
    const now = play();
    if (!now) return;
    const detail = reportDetail(now.title, now.episode, seen().positionMs, now.state);
    const sending = report();
    props.shell.send("POST", ROUTE.reports(), encodeReport({ code, build: BUILD, detail }), (status) => {
      // Closed before the answer came: nothing to say it in.
      if (report() === null || sending === null) return;
      setReport({ at: sending.at, stands: status >= 200 && status < 300 ? "sent" : "failed" });
    });
  }

  function read(word: Word): boolean {
    const open = report();
    if (report() !== null) {
      const pressed = reportPress(open!, word);
      setReport(pressed.panel);
      if (pressed.send !== undefined) sendReport(pressed.send);
      return true;
    }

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
          else if (ctrl === "episodes") browse();
          else if (ctrl === "report") setReport(reportOpened());
        }
        return true;
      }
    }
  }

  function media(word: MediaWord): boolean {
    if (browsing() || asking() || failed()) return false;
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
        if (report() !== null) return true;
        if (panelOpen()) setPanelOpen(false);
        else openPanel(1);
        return true;
    }
  }

  function says(): string {
    const words = seen().words;
    const open = report();
    if (open !== null) {
      if (open.stands === "sent") return say(words, KEY.reportSent);
      const kind = say(words, REPORT_KINDS[open.at]!.key);
      return open.stands === "failed" ? sayBoth(say(words, KEY.problemFailed), kind) : sayBoth(say(words, KEY.reportProblem), kind);
    }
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
        ctrl === "back"
          ? KEY.playerBack
          : ctrl === "restart"
            ? KEY.playerRestart
            : ctrl === "report"
              ? KEY.reportProblem
              : ctrl === "episodes"
                ? KEY.titleEpisodes
                : KEY.playerNext,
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
  const { ref, focus: focusFilm } = screenRemote({ read, rtl: () => false, says, media });

  /** The lines of a column above its top: only the one the remote is on moves. */
  const pushed = (col: 0 | 1 | 2): number => (panelCol() === col ? panelPushed(panelRow()) : 0);

  const look = () => cueLook(style());
  const cueText = (): string => activeCueAt(seen().cues, seen().positionMs);
  const ageText = (): string => activeAgeCard(play(), seen().positionMs);
  /** The mark in the viewer's language. (`Facts.kt`, `ageWords`) */
  const ageLabel = (): string => seen().words[`age.${ageText()}`] ?? localizedDigits(ageText(), digits());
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

  /** Two answers side by side, together in the middle of the page in every language. */
  const pair = (first: string, second: string, at: () => number, y: number) => {
    const spots = () => pairPlaces([pillWide(first, null, scale()), pillWide(second, null, scale())]);
    return (
      <group>
        <Pill word={first} on={at() === 0} x={spots()[0]!} y={y} scale={scale()} />
        <Pill word={second} on={at() === 1} x={spots()[1]!} y={y} scale={scale()} />
      </group>
    );
  };

  const rateButtons = createMemo(() => {
    const words = RATE_BUTTONS.map((btn) => say(seen().words, btn.key));
    const wides = words.map(
      (word) => PLAYER.rate.inset * 2 + PLAYER.rate.glyph + PLAYER.rate.gap + textWide(word, typeSize(PLAYER.rate.size, scale())),
    );
    const at = placesOf(wides, PLAYER.rate.beside);
    return RATE_BUTTONS.map((btn, idx) => ({ btn, idx, word: words[idx]!, wide: wides[idx]!, x: PLAYER.rate.x + at[idx]! }));
  });

  const chips = createMemo(() => {
    const list = stripChoices();
    const wides = list.map(
      (choice) =>
        PLAYER.strip.inset * 2 +
        (choice.ticked ? PLAYER.strip.tick + PLAYER.strip.tickGap : 0) +
        textWide(choice.word, typeSize(PLAYER.strip.size, scale())),
    );
    const at = placesOf(wides, PLAYER.strip.beside);
    return list.map((choice, idx) => ({ choice, idx, x: at[idx]!, wide: wides[idx]! }));
  });

  const momentWide = (): number => textWide(skipLabel(), typeSize(30, scale())) + PLAYER.moment.inset * 2;
  const liveWide = (): number => textWide(say(seen().words, KEY.playerLive), typeSize(24, scale())) + 36 + 14;

  const progressRatio = (): number => {
    const len = seen().lengthMs;
    if (len <= 0) return 0;
    return Math.min(1, Math.max(0, seen().positionMs / len));
  };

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

      <Show when={buffering() && !failed()}>
        <busySpinner
          control="start"
          translation={[(SCREEN_WIDE - PLAYER.spinner) / 2, (SCREEN_HIGH - PLAYER.spinner) / 2]}
          uri="pkg:/images/spinner.png"
        />
      </Show>

      {/* The age rating, once, as play starts. (`Moments.kt`, `AgeNote`) */}
      <Show when={!failed() && !panelOpen() && ageText() !== ""}>
        <group translation={[PLAYER.age.x, PLAYER.age.y]}>
          <rectangle width={PLAYER.age.line} height={PLAYER.age.high} color={COLOUR.accent} />
          <AgeTicket
            label={ageLabel()}
            mark={ageMarkOf(ageText(), seen().detail?.age)}
            x={PLAYER.age.line + PLAYER.age.gap}
            y={Math.round((PLAYER.age.high - AGE_TICKET.high * (PLAYER.age.size / AGE_TICKET.type) * typeFactor(scale())) / 2)}
            size={PLAYER.age.size}
            scale={scale()}
          />
        </group>
      </Show>

      {/* Sidecar subtitle cue overlay pill (lifts above transport bar when controls are shown) */}
      <Show when={!failed() && cueText() !== ""}>
        {(() => {
          const text = () => cueText();
          const lines = () => text().split("\n");
          const high = () => Math.round(typeSize(PLAYER.cue.line, scale()) * look().grow);
          const widest = () => Math.max(...lines().map((line) => textWide(line, typeSize(look().size, scale()))));
          const wide = () => Math.min(PLAYER.cue.wide, widest() + PLAYER.cue.across * 2);
          const rows = () =>
            lines().reduce(
              (sum, line) =>
                sum + Math.max(1, Math.ceil(textWide(line, typeSize(look().size, scale())) / (PLAYER.cue.wide - PLAYER.cue.across * 2))),
              0,
            );
          const boxH = () => rows() * high() + PLAYER.cue.down * 2;
          const boxY = () => SCREEN_HIGH - (shown() ? PLAYER.cue.raised : PLAYER.cue.resting) - boxH();
          return (
            <group translation={[Math.round((SCREEN_WIDE - wide()) / 2), boxY()]}>
              <rectangle
                width={wide()}
                height={boxH()}
                color={black(look().dark)}
                effect={<effect borderRadius={ROUND.chip} />}
              />
              <label
                text={text()}
                translation={[PLAYER.cue.across, PLAYER.cue.down]}
                width={wide() - PLAYER.cue.across * 2}
                height={boxH() - PLAYER.cue.down * 2}
                horizAlign="center"
                vertAlign="center"
                wrap={true}
                maxLines={rows()}
                lineSpacing={lineGap(look().size, Math.round(PLAYER.cue.line * look().grow), scale())}
                font={scaledFont(look().size, false, scale())}
                color={look().yellow ? SUBTITLE_YELLOW : COLOUR.text}
              />
            </group>
          );
        })()}
      </Show>

      {/* Transport & choice controls overlay (`Watch.kt:520-531`) */}
      <Show when={!failed() && shown() && !panelOpen() && !asking() && !browsing() && report() === null}>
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

          {/* The word under a glyph is drawn only for the one the remote is on. (`Watch.kt`, `TopIcons`) */}
          <For each={topControls()}>
            {(ctrl: TopControl, idx: () => number) => {
              const focused = () =>
                zone() === "top" && Math.min(topAt(), topControls().length - 1) === idx();
              const labelKey =
                ctrl === "back"
                  ? KEY.playerBack
                  : ctrl === "restart"
                    ? KEY.playerRestart
                    : ctrl === "report"
                      ? KEY.reportProblem
                      : ctrl === "episodes"
                        ? KEY.titleEpisodes
                        : KEY.playerNext;
              const iconName =
                ctrl === "back"
                  ? ICON.back
                  : ctrl === "restart"
                    ? ICON.restart
                    : ctrl === "report"
                      ? ICON.report
                      : ctrl === "episodes"
                        ? ICON.episodes
                        : ICON.next;
              // Read where it is drawn: a control joins the row later, when the film can be moved
              // about or its episodes are known, and a place read once would leave two on one spot.
              const cx = () => PLAYER.top.x + idx() * PLAYER.top.step;
              const word = () => say(seen().words, labelKey);
              return (
                <group>
                  <group translation={[cx(), PLAYER.top.y]}>
                    <rectangle
                      width={PLAYER.top.size}
                      height={PLAYER.top.size}
                      color={focused() ? COLOUR.focus : COLOUR.none}
                      effect={<effect borderRadius={ROUND.button(PLAYER.top.size)} />}
                    />
                    <poster
                      translation={[(PLAYER.top.size - PLAYER.top.glyph) / 2, (PLAYER.top.size - PLAYER.top.glyph) / 2]}
                      width={PLAYER.top.glyph}
                      height={PLAYER.top.glyph}
                      audioGuideText={word()}
                      blendColor={focused() ? COLOUR.background : COLOUR.text}
                      uri={icon(iconName)}
                    />
                  </group>
                  <Show when={focused() && word() !== ""}>
                    <label
                      text={word()}
                      translation={[cx() - 90, PLAYER.top.wordY]}
                      width={252}
                      horizAlign="center"
                      font={scaledFont(PLAYER.top.word, false, scale())}
                      color={COLOUR.text}
                    />
                  </Show>
                </group>
              );
            }}
          </For>

          {/* The name and the episode, at the top on the right. (`Watch.kt`, padding 96 and 124) */}
          <group translation={[SCREEN_WIDE - PLAYER.name.right - PLAYER.name.wide, PLAYER.name.y]}>
            <Show when={titleName() !== ""}>
              <label
                text={titleName()}
                width={PLAYER.name.wide}
                height={PLAYER.name.line}
                horizAlign="right"
                vertAlign="center"
                maxLines={1}
                font={scaledFont(PLAYER.name.size, true, scale())}
                color={COLOUR.text}
              />
            </Show>
            <Show when={play()?.episode ?? seen().route?.episode} keyed>
              {(ep) => (
                <label
                  text={`S${localizedDigits(ep.season, digits())}: E${localizedDigits(ep.episode, digits())}`}
                  translation={[0, PLAYER.name.line]}
                  width={PLAYER.name.wide}
                  height={PLAYER.name.line}
                  horizAlign="right"
                  vertAlign="center"
                  font={scaledFont(30, false, scale())}
                  color={white(75)}
                />
              )}
            </Show>
          </group>

          {/* Paused: the lettering, the three ratings and what they are for. (`Watch.kt`, `RatePills`) */}
          <Show when={paused()}>
            <group>
              <Show when={titleMark()} keyed>
                {(markUrl: string) => (
                  <poster
                    translation={[PLAYER.rate.x, PLAYER.logo.y]}
                    width={PLAYER.logo.wide}
                    height={PLAYER.logo.high}
                    loadDisplayMode="scaleToFit"
                    audioGuideText={titleName()}
                    uri={markUrl}
                  />
                )}
              </Show>
              <For each={rateButtons()}>
                {(item) => {
                  const focused = () => zone() === "rate" && rateAt() === item.idx;
                  const active = () => rated() === item.btn.rating;
                  const spec = RATING_ICONS[item.btn.iconIndex]!;
                  const ink = () => (focused() ? COLOUR.background : COLOUR.text);
                  return (
                    <group translation={[item.x, PLAYER.rate.y]}>
                      <rectangle
                        width={item.wide}
                        height={PLAYER.rate.high}
                        color={focused() ? COLOUR.focus : white(active() ? 40 : 20)}
                        effect={<effect borderRadius={ROUND.button(PLAYER.rate.high)} />}
                      />
                      <poster
                        translation={[PLAYER.rate.inset, (PLAYER.rate.high - PLAYER.rate.glyph) / 2]}
                        width={PLAYER.rate.glyph}
                        height={PLAYER.rate.glyph}
                        audioGuideText={item.word}
                        blendColor={ink()}
                        uri={icon(spec.plain)}
                      />
                      <label
                        text={item.word}
                        translation={[PLAYER.rate.inset + PLAYER.rate.glyph + PLAYER.rate.gap, 0]}
                        width={item.wide - PLAYER.rate.inset * 2 - PLAYER.rate.glyph - PLAYER.rate.gap}
                        height={PLAYER.rate.high}
                        vertAlign="center"
                        maxLines={1}
                        font={scaledFont(PLAYER.rate.size, true, scale())}
                        color={ink()}
                      />
                    </group>
                  );
                }}
              </For>
              <Show when={hint() !== ""}>
                <label
                  text={hint()}
                  translation={[PLAYER.rate.x, PLAYER.rate.hintY]}
                  width={SCREEN_WIDE - PLAYER.rate.x * 2}
                  maxLines={1}
                  font={scaledFont(PLAYER.rate.size, false, scale())}
                  color={COLOUR.text}
                />
              </Show>
            </group>
          </Show>

          {/* The button, the time it is at, the line and the whole length. (`Watch.kt`, `Bar`) */}
          <group translation={[PLAYER.play.x, PLAYER.play.y]}>
            <rectangle
              width={PLAYER.play.size}
              height={PLAYER.play.size}
              color={zone() === "bar" ? COLOUR.focus : COLOUR.none}
              effect={<effect borderRadius={ROUND.button(PLAYER.play.size)} />}
            />
            <poster
              translation={[(PLAYER.play.size - PLAYER.play.glyph) / 2, (PLAYER.play.size - PLAYER.play.glyph) / 2]}
              width={PLAYER.play.glyph}
              height={PLAYER.play.glyph}
              blendColor={zone() === "bar" ? COLOUR.background : COLOUR.text}
              uri={icon(paused() ? ICON.play : ICON.pause)}
            />
          </group>

          <Show
            when={!live()}
            fallback={
              <group>
                <group translation={[PLAYER.live.x, PLAYER.live.y]}>
                  <rectangle
                    width={liveWide()}
                    height={PLAYER.live.high}
                    color={seeThrough(COLOUR.join, 25)}
                    effect={<effect borderRadius={ROUND.chip} borderWidth={2} borderColor={COLOUR.join} />}
                  />
                  <rectangle
                    translation={[14, (PLAYER.live.high - 12) / 2]}
                    width={12}
                    height={12}
                    color={COLOUR.join}
                    effect={<effect borderRadius={6} />}
                  />
                  <label
                    text={say(seen().words, KEY.playerLive)}
                    translation={[36, 0]}
                    width={liveWide() - 36}
                    height={PLAYER.live.high}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont(24, true, scale())}
                    color={COLOUR.text}
                  />
                </group>
                <rectangle
                  translation={[PLAYER.live.barX, PLAYER.bar.y]}
                  width={PLAYER.live.barWide}
                  height={PLAYER.bar.high}
                  color={COLOUR.join}
                  effect={<effect borderRadius={PLAYER.bar.high / 2} />}
                />
                <Show when={seen().positionMs > 0}>
                  <label
                    text={formatClock(seen().positionMs, digits())}
                    translation={[PLAYER.clock.endX, PLAYER.clock.y]}
                    height={PLAYER.clock.high}
                    vertAlign="center"
                    font={scaledFont(30, false, scale())}
                    color={COLOUR.text}
                  />
                </Show>
              </group>
            }
          >
            <label
              text={formatClock(seen().positionMs, digits())}
              translation={[PLAYER.clock.x, PLAYER.clock.y]}
              width={PLAYER.clock.wide}
              height={PLAYER.clock.high}
              horizAlign="right"
              vertAlign="center"
              maxLines={1}
              font={scaledFont(30, false, scale())}
              color={COLOUR.text}
            />
            <group translation={[PLAYER.bar.x, PLAYER.bar.y]}>
              <rectangle
                width={PLAYER.bar.wide}
                height={PLAYER.bar.high}
                color={white(40)}
                effect={<effect borderRadius={PLAYER.bar.high / 2} />}
              />
              <Show when={progressRatio() > 0}>
                <rectangle
                  width={Math.max(PLAYER.bar.high, Math.round(PLAYER.bar.wide * progressRatio()))}
                  height={PLAYER.bar.high}
                  color={COLOUR.accent}
                  effect={<effect borderRadius={PLAYER.bar.high / 2} />}
                />
              </Show>
              <Show when={seekable() && zone() === "bar"}>
                <rectangle
                  translation={[knobAt(progressRatio()), (PLAYER.bar.high - PLAYER.bar.knob) / 2]}
                  width={PLAYER.bar.knob}
                  height={PLAYER.bar.knob}
                  color={COLOUR.focus}
                  effect={<effect borderRadius={PLAYER.bar.knob / 2} />}
                />
              </Show>
            </group>
            <label
              text={formatClock(seen().lengthMs, digits())}
              translation={[PLAYER.clock.endX, PLAYER.clock.y]}
              height={PLAYER.clock.high}
              vertAlign="center"
              maxLines={1}
              font={scaledFont(30, false, scale())}
              color={COLOUR.text}
            />
          </Show>

          {/* The row under the bar. (`TrackStrip.kt`) */}
          <group translation={[PLAYER.strip.x, PLAYER.strip.y]}>
            <For each={chips()}>
              {(chip) => {
                const focused = () => zone() === "tracks" && choiceAt() === chip.idx;
                const ink = () => (focused() ? COLOUR.background : COLOUR.text);
                const wordX = PLAYER.strip.inset + (chip.choice.ticked ? PLAYER.strip.tick + PLAYER.strip.tickGap : 0);
                return (
                  <group translation={[chip.x, 0]}>
                    <rectangle
                      width={chip.wide}
                      height={PLAYER.strip.high}
                      color={focused() ? COLOUR.focus : white(16)}
                      effect={<effect borderRadius={ROUND.button(PLAYER.strip.high)} />}
                    />
                    <Show when={chip.choice.ticked}>
                      <poster
                        translation={[PLAYER.strip.inset, (PLAYER.strip.high - PLAYER.strip.tick) / 2]}
                        width={PLAYER.strip.tick}
                        height={PLAYER.strip.tick}
                        blendColor={ink()}
                        uri={icon(ICON.check)}
                      />
                    </Show>
                    <label
                      text={chip.choice.word}
                      translation={[wordX, 0]}
                      width={chip.wide - wordX - PLAYER.strip.inset}
                      height={PLAYER.strip.high}
                      horizAlign={chip.choice.ticked ? "left" : "center"}
                      vertAlign="center"
                      maxLines={1}
                      font={scaledFont(PLAYER.strip.size, true, scale())}
                      color={ink()}
                    />
                  </group>
                );
              }}
            </For>
          </group>
        </group>
      </Show>

      {/* Skip this part, or go on to the next episode: white while OK presses it. (`Moments.kt`, `MomentPill`) */}
      <Show when={!failed() && !panelOpen() && !asking() && report() === null && skipLabel() !== ""}>
        <group
          translation={[
            SCREEN_WIDE - PLAYER.moment.right - momentWide(),
            SCREEN_HIGH - (shown() ? PLAYER.moment.raised : PLAYER.moment.resting) - PLAYER.moment.high,
          ]}
        >
          <rectangle
            width={momentWide()}
            height={PLAYER.moment.high}
            color={shown() ? white(20) : COLOUR.focus}
            effect={<effect borderRadius={ROUND.button(PLAYER.moment.high)} />}
          />
          <label
            text={skipLabel()}
            width={momentWide()}
            height={PLAYER.moment.high}
            horizAlign="center"
            vertAlign="center"
            font={scaledFont(30, true, scale())}
            color={shown() ? COLOUR.text : COLOUR.background}
          />
        </group>
      </Show>

      {/* What is wrong with what is playing: a kind is sent by OK, and the answer is said here. */}
      <Show when={report()} keyed>
        {(open: ReportPanel) => {
          const at = PLAYER.report;
          const rows = open.stands === "sent" ? 1 : REPORT_KINDS.length + (open.stands === "failed" ? 1 : 0);
          const high = at.pad * 2 + at.head + rows * at.step;
          const x = Math.round((SCREEN_WIDE - at.wide) / 2);
          const y = Math.round((SCREEN_HIGH - high) / 2);
          const line = (text: string, row: number, chosen: boolean, size: number) => (
            <group translation={[x + at.pad, y + at.pad + at.head + row * at.step]}>
              <rectangle
                width={at.wide - at.pad * 2}
                height={at.high}
                color={chosen ? COLOUR.focus : COLOUR.none}
                effect={<effect borderRadius={ROUND.button(at.high)} />}
              />
              <label
                text={text}
                translation={[PANEL.inset, 0]}
                width={at.wide - at.pad * 2 - PANEL.inset * 2}
                height={at.high}
                horizAlign={lineStart(seen().rtl)}
                vertAlign="center"
                maxLines={2}
                wrap={true}
                font={scaledFont(size, chosen, scale())}
                color={chosen ? COLOUR.background : COLOUR.text}
              />
            </group>
          );
          return (
            <group>
              <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(82)} />
              <rectangle
                translation={[x, y]}
                width={at.wide}
                height={high}
                color={seeThrough(COLOUR.surface, 96)}
                effect={<effect borderRadius={ROUND.panel} borderWidth={2} borderColor={white(14)} />}
              />
              <label
                text={say(seen().words, KEY.reportProblem)}
                translation={[x + at.pad + PANEL.inset, y + at.pad]}
                width={at.wide - at.pad * 2 - PANEL.inset * 2}
                height={at.head}
                horizAlign={lineStart(seen().rtl)}
                vertAlign="center"
                maxLines={1}
                font={scaledFont(34, true, scale())}
                color={COLOUR.text}
              />
              <Show
                when={open.stands !== "sent"}
                fallback={line(say(seen().words, KEY.reportSent), 0, false, at.size)}
              >
                <For each={REPORT_KINDS.map((kind, index) => ({ kind, index }))}>
                  {(row) => line(say(seen().words, row.kind.key), row.index, row.index === open.at, at.size)}
                </For>
                <Show when={open.stands === "failed"}>
                  {line(say(seen().words, KEY.problemFailed), REPORT_KINDS.length, false, 26)}
                </Show>
              </Show>
            </group>
          );
        }}
      </Show>

      {/* Every sound, every subtitle and the speed. (`TrackPanel.kt`) */}
      <Show when={panelOpen()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(82)} />
          <rectangle
            translation={[PAGE_EDGE, PANEL.y]}
            width={SCREEN_WIDE - PAGE_EDGE * 2}
            height={SCREEN_HIGH - PANEL.y * 2}
            color={seeThrough(COLOUR.surface, 96)}
            effect={<effect borderRadius={ROUND.panel} borderWidth={2} borderColor={white(14)} />}
          />
          <For each={panelColumns(speedOffered())}>
            {(column) => {
              const here = () => panelCol() === column.col;
              const items = () => panelItemsFor(column.col);
              const kept = () => Math.max(0, items().findIndex((item) => item.active));
              const headWide = column.wide - PANEL.inset * 2;
              return (
                <group translation={[column.x, PANEL.y + PANEL.down]}>
                  <label
                    text={say(seen().words, [KEY.playerAudio, KEY.playerSubtitles, KEY.playerSpeed][column.col]!)}
                    translation={[PANEL.inset, 0]}
                    width={headWide}
                    height={PANEL.head}
                    horizAlign={lineStart(seen().rtl)}
                    vertAlign="center"
                    maxLines={1}
                    font={scaledFont(34, true, scale())}
                    color={here() ? COLOUR.text : white(68)}
                  />
                  <Show when={items().length > PANEL_ROWS}>
                    <label
                      text={`${localizedDigits((here() ? panelRow() : kept()) + 1, digits())} / ${localizedDigits(items().length, digits())}`}
                      translation={[PANEL.inset, 0]}
                      width={headWide}
                      height={PANEL.head}
                      horizAlign={lineStart(!seen().rtl)}
                      vertAlign="center"
                      font={scaledFont(22, true, scale())}
                      color={here() ? COLOUR.text : COLOUR.muted}
                    />
                  </Show>
                  <rectangle
                    translation={[0, PANEL.head + PANEL.gap]}
                    width={column.wide}
                    height={3}
                    color={here() ? COLOUR.text : white(14)}
                  />
                  <For each={items().slice(pushed(column.col), pushed(column.col) + PANEL_ROWS)}>
                    {(item, rIdx: () => number) => {
                      const focused = () => here() && panelRow() === rIdx() + pushed(column.col);
                      const wordWide = column.wide - PANEL.inset * 2 - PANEL.tickBox - PANEL.gap;
                      return (
                        <group translation={[0, PANEL.rows + rIdx() * PANEL.step]}>
                          <rectangle
                            width={column.wide}
                            height={PANEL.high}
                            color={focused() ? COLOUR.focus : item.active ? white(14) : COLOUR.none}
                            effect={<effect borderRadius={ROUND.button(PANEL.high)} />}
                          />
                          <Show when={item.active}>
                            <poster
                              translation={[
                                across(PANEL.inset + (PANEL.tickBox - PANEL.tick) / 2, PANEL.tick, seen().rtl, column.wide),
                                (PANEL.high - PANEL.tick) / 2,
                              ]}
                              width={PANEL.tick}
                              height={PANEL.tick}
                              blendColor={focused() ? COLOUR.background : COLOUR.text}
                              uri={icon(ICON.check)}
                            />
                          </Show>
                          <label
                            text={item.label}
                            translation={[
                              across(PANEL.inset + PANEL.tickBox + PANEL.gap, wordWide, seen().rtl, column.wide),
                              0,
                            ]}
                            width={wordWide}
                            height={PANEL.high}
                            horizAlign={lineStart(seen().rtl)}
                            vertAlign="center"
                            maxLines={1}
                            font={scaledFont(28, focused() || item.active, scale())}
                            color={focused() ? COLOUR.background : COLOUR.text}
                          />
                        </group>
                      );
                    }}
                  </For>
                </group>
              );
            }}
          </For>
        </group>
      </Show>

      {/* Several episodes went by with nobody touching the remote. (`Moments.kt`, `StillAsking`) */}
      <Show when={asking()}>
        <group>
          <rectangle width={SCREEN_WIDE} height={SCREEN_HIGH} color={black(80)} />
          <label
            text={say(seen().words, KEY.playerStill)}
            translation={[PAGE_EDGE, 432]}
            width={SCREEN_WIDE - PAGE_EDGE * 2}
            height={84}
            horizAlign="center"
            vertAlign="center"
            maxLines={1}
            font={scaledFont(56, true, scale())}
            color={COLOUR.text}
          />
          {pair(say(seen().words, KEY.playerStillYes), say(seen().words, KEY.playerStillNo), stayAt, 564)}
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
          {pair(say(seen().words, KEY.problemRetry), say(seen().words, KEY.playerBack), failedAt, 560)}
        </group>
      </Show>

      {/* Another episode, over the film. (`Episodes.kt`) */}
      <Show when={browsing() && seen().detail} keyed>
        {(series: TitleDetail) => (
          <Episodes
            shell={props.shell}
            data={series}
            on={play()?.episode}
            open={chooseEpisode}
            leave={stopBrowsing}
            focusId={{ id: "player-episodes" }}
          />
        )}
      </Show>
    </group>
  );
}

export const WATCH_LAYOUT = { pillHigh: PILL.high };
