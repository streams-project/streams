// The player screen, its transport controls, track picker, and skip marks. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/watch/Watch.kt` and the time window
// reading of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/watch/Moments.kt:33-34`.
//
// Nothing ticks across the core boundary for skip marks: the core hands `PlayView.windows` over in
// `Seen.play`, and the surface compares `Seen.positionMs` against each `TimeWindow` to offer
// `player.skip_intro`, `player.skip_recap`, or `player.next`, seeking to `seek_to_ms` (or `end_ms`
// when absent) or swapping to `next_episode`.
//
import { accessibility } from '@kit.AccessibilityKit';
import { LengthMetrics } from '@kit.ArkUI';
import { Cue, DownloadView, Episode, PlayView, SeasonSummary, SubtitleLanguage, TimeWindow, TitleDetail, Track } from '../../contract/contract';
import {
  nextSubtitleFileAction, pauseAction, playAction, seekAction, selectAudioAction,
  selectTextAction, setRateAction, stopAction, unpauseAction,
} from '../../contract/effects';
import { good, readDownloadOffer, readSeason, readSubtitleBody, readTitle } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import {
  ICON_BACK, ICON_BACK_10, ICON_CHECK, ICON_EPISODES, ICON_FORWARD_10, ICON_LOCKED, ICON_NEXT, ICON_PAUSE,
  ICON_PLAY, ICON_REPORT, ICON_SUBTITLES,
} from './Icons';
import { reportOffered } from './ReportRules';
import { ReportSheet } from './ReportSheet';
import { watchEpisodeAddress, wide } from './Pick';
import { DownloadArrow, DownloadSheet } from './Downloads';
import { Art } from './Pictures';
import { fill, lead, number, word } from './Words';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import {
  brandFont, ACCENT, argb, BLACK, CORNER_BUTTON, CORNER_CARD, CORNER_CHIP, CORNER_FIELD, CORNER_PANEL, INK, JOIN, MUTED,
  PLATE, round,
} from './Theme';
import {
  BAR_BOX, BAR_ICON, CHIP_PAD, HAIRLINE, SEASON_CHIP_HIGH, SEASON_CHIP_TYPE, WATCH_ACTION_ICON,
  WATCH_ACTION_ICON_GAP, WATCH_ACTION_PAD_HIGH, WATCH_ACTION_PAD_SIDE, WATCH_ACTIONS_GAP,
  WATCH_ACTIONS_TOP, WATCH_BAR_GAP, WATCH_BAR_HIGH, WATCH_BAR_PAD_HIGH, WATCH_BAR_PAD_SIDE,
  WATCH_CLOCK_BOTTOM, WATCH_CLOCK_TYPE, WATCH_CONTROLS_MS, WATCH_EPISODE_TYPE,
  WATCH_OPTION_PAD_HIGH, WATCH_OPTION_PAD_SIDE, WATCH_OPTION_TYPE, WATCH_PAD,
  WATCH_PILL_PAD_HIGH, WATCH_PILL_PAD_SIDE, WATCH_PLAY_BOX, WATCH_PLAY_ICON, WATCH_SEEK_BOX,
  WATCH_SEEK_ICON, WATCH_SHEET_HIGH, WATCH_SHEET_PAD_HIGH, WATCH_SHEET_WIDE,
  WATCH_SKIP_SHOWN_BOTTOM, WATCH_SMALL_ICON, WATCH_TITLE_TYPE, WATCH_TRANSPORT_GAP,
  WATCH_UNLOCK_BOTTOM, WATCH_UNLOCK_PAD_SIDE,
} from './Sizes';

// The phone episode picker uses the same card and spacing as SurfacesPhone/watch/Tracks.swift.
const WATCH_EPISODE_CARD_WIDE: number = 208;
const WATCH_EPISODE_CARD_HIGH: number = 117;
const WATCH_EPISODE_CARD_GAP: number = 14;
const WATCH_EPISODE_CONTENT_GAP: number = 8;
const WATCH_EPISODE_PANEL_GAP: number = 12;

/** A position in milliseconds as `M:SS` or `H:MM:SS`, written in the language's digits. `watch/Watch.kt:106-110`. */
export function clock(ms: number): string {
  const whole = ms > 0 ? Math.floor(ms / 1000) : 0;
  const minutes = Math.floor(whole / 60) % 60;
  const seconds = whole % 60;
  const tail = (seconds < 10 ? '0' : '') + seconds.toString();
  if (whole >= 3600) {
    const hours = Math.floor(whole / 3600);
    const mid = (minutes < 10 ? '0' : '') + minutes.toString();
    return number(hours.toString() + ':' + mid + ':' + tail);
  }
  return number(minutes.toString() + ':' + tail);
}

/**
 * True when an active stream reports zero duration (`duration_ms == 0`), matching the live
 * channel guard (`apps/web/src/surfaces/watch.rs:714`).
 */
export function isLiveStream(seen: Seen): boolean {
  return seen.play !== null
    && seen.lengthMs <= 0
    && (seen.play.state === 'playing' || seen.play.state === 'paused' || seen.play.state === 'stalled');
}

/** True when playback is resolving, starting, stalled, or switching sources. */
export function isBufferingState(play: PlayView | null): boolean {
  if (play === null) {
    return false;
  }
  return play.state === 'resolving'
    || play.state === 'starting'
    || play.state === 'stalled'
    || play.state === 'switching';
}

/** True when playback reports a positive known duration and can seek or skip. */
export function canSeek(seen: Seen): boolean {
  return seen.lengthMs > 0;
}

/**
 * The skipable `TimeWindow` (`intro` or `recap`) the picture is inside now, or null.
 * Suppressed on live streams (`lengthMs === 0`). `tv/watch/Moments.kt:33-34`.
 */
export function skipWindow(seen: Seen): TimeWindow | null {
  if (seen.lengthMs === 0) {
    return null;
  }
  const windows = seen.play?.windows;
  if (windows === undefined) {
    return null;
  }
  for (const window of windows) {
    if ((window.kind === 'intro' || window.kind === 'recap')
      && seen.positionMs >= window.start_ms
      && seen.positionMs < window.end_ms) {
      return window;
    }
  }
  return null;
}

/** Where a skip window moves playback to: `seek_to_ms` when present, else `end_ms`. `tv/watch/Watch.kt:374`. */
export function skipTargetMs(window: TimeWindow): number {
  return window.seek_to_ms ?? window.end_ms;
}

export const PLAYBACK_RATES: number[] = [50, 75, 100, 125, 150, 200];

export function activeRatePercent(play: PlayView | null): number {
  if (play !== null && play.rate_percent !== undefined && play.rate_percent > 0) {
    return play.rate_percent;
  }
  return 100;
}

export function formatRate(percent: number): string {
  const safe = percent > 0 ? percent : 100;
  const whole = Math.floor(safe / 100);
  const frac = safe % 100;
  if (frac === 0) {
    return number(whole.toString()) + '.' + number('0') + 'x';
  }
  if (frac % 10 === 0) {
    return number(whole.toString()) + '.' + number(Math.floor(frac / 10).toString()) + 'x';
  }
  const padded = (frac < 10 ? '0' : '') + frac.toString();
  return number(whole.toString()) + '.' + number(padded) + 'x';
}

export interface SubtitleChoice {
  id: string;
  label: string;
  selected: boolean;
  sidecar: boolean;
}

function sameLanguage(a: string | undefined, b: string | undefined): boolean {
  if (a === undefined || b === undefined || a.length === 0 || b.length === 0) {
    return false;
  }
  return a.toLowerCase() === b.toLowerCase();
}

export function canCycleSubtitleFile(play: PlayView | null): boolean {
  const activeId = play?.active_subtitle_file;
  const languages = play?.subtitles?.languages;
  if (activeId === undefined || activeId.length === 0 || languages === undefined) {
    return false;
  }
  for (const lang of languages) {
    if (lang.files.length > 1) {
      for (const file of lang.files) {
        if (file.id === activeId) {
          return true;
        }
      }
    }
  }
  return false;
}

export function subtitleOptions(seen: Seen): SubtitleChoice[] {
  const play = seen.play;
  const activeId = play?.active_subtitle_file;
  const hasActiveSidecar = activeId !== undefined && activeId.length > 0;
  const rawLanguages = play?.subtitles?.languages ?? [];
  const sidecarLanguages: SubtitleLanguage[] = [];
  let activeLang: SubtitleLanguage | null = null;
  for (const lang of rawLanguages) {
    if (lang.files.length === 0) {
      continue;
    }
    sidecarLanguages.push(lang);
    if (hasActiveSidecar) {
      for (const file of lang.files) {
        if (file.id === activeId) {
          activeLang = lang;
          break;
        }
      }
    }
  }

  const embeddedAll = distinctTracks(seen.text);
  const embeddedKept: Track[] = [];
  const out: SubtitleChoice[] = [];
  for (const track of embeddedAll) {
    if (activeLang !== null && sameLanguage(track.lang, activeLang.lang)) {
      continue;
    }
    embeddedKept.push(track);
    const entry: SubtitleChoice = {
      id: track.id,
      label: trackName(track),
      selected: !hasActiveSidecar && track.selected === true,
      sidecar: false,
    };
    out.push(entry);
  }

  for (const lang of sidecarLanguages) {
    const isActive = activeLang !== null && lang.lang === activeLang.lang && hasActiveSidecar;
    if (!isActive) {
      let duplicate = false;
      for (const emb of embeddedKept) {
        if (sameLanguage(emb.lang, lang.lang)) {
          duplicate = true;
          break;
        }
      }
      if (duplicate) {
        continue;
      }
    }
    const fileId = isActive ? activeId! : lang.files[0].id;
    const label = lang.label.length > 0 ? lang.label : lang.lang;
    const entry: SubtitleChoice = {
      id: fileId,
      label: label,
      selected: isActive,
      sidecar: true,
    };
    out.push(entry);
  }
  return out;
}

export function activeCueTextAt(cues: Cue[], positionMs: number): string {
  let out = '';
  for (const cue of cues) {
    if (positionMs >= cue.start_ms && positionMs < cue.end_ms && cue.text.length > 0) {
      out = out.length > 0 ? (out + '\n' + cue.text) : cue.text;
    }
  }
  return out;
}

/** Hands the `XComponent` surface id to the player port once the surface is created. `Ports.ets:96-104`. */
class PictureSurface extends XComponentController {
  private readonly shell: Shell;

  constructor(shell: Shell) {
    super();
    this.shell = shell;
  }

  onSurfaceCreated(surfaceId: string): void {
    this.shell.player.picture(surfaceId);
  }
}

const SEEK_MS: number = 10000;

function seekTargetMs(positionMs: number, lengthMs: number, deltaMs: number): number {
  const next = positionMs + deltaMs;
  if (lengthMs > 0) {
    if (next < 0) {
      return 0;
    }
    return next > lengthMs ? lengthMs : next;
  }
  return next < 0 ? 0 : next;
}

function distinctTracks(tracks: Track[]): Track[] {
  const keys: string[] = [];
  const chosen: Track[] = [];
  for (const track of tracks) {
    const key = track.lang ?? track.id;
    const at = keys.indexOf(key);
    if (at < 0) {
      keys.push(key);
      chosen.push(track);
    } else if (track.selected === true) {
      chosen[at] = track;
    }
  }
  return chosen;
}

function trackName(track: Track): string {
  if (track.label !== undefined && track.label.length > 0) {
    return track.label;
  }
  if (track.lang !== undefined && track.lang.length > 0) {
    return track.lang;
  }
  return track.id;
}

@ComponentV2
export struct Watch {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;

  @Local shown: boolean = true;
  @Local locked: boolean = false;
  @Local showTracks: boolean = false;
  @Local showSpeed: boolean = false;
  @Local showEpisodes: boolean = false;
  /** The server says whether this series' episodes may be kept here. */
  @Local keeps: boolean = false;
  @Local downloadSheetItem: DownloadView | null = null;
  @Local showReport: boolean = false;
  @Local detail: TitleDetail | null = null;
  @Local season: number = 0;
  @Local episodes: Episode[] = [];
  @Local seasonLoading: boolean = false;
  @Local seasonRefused: boolean = false;
  private episodeSource: string = '';
  private requestedTitle: string = '';
  private seasonRequest: number = 0;
  private wasPlaying: boolean = false;
  private resumeAfterEpisodes: boolean = false;
  private exploring: boolean = false;
  private readonly touchGuideChanged: (enabled: boolean) => void = (enabled: boolean): void => {
    this.exploring = enabled;
    this.wake();
  };
  @Local scrubbing: boolean = false;
  @Local scrubMs: number = 0;
  @Local pendingSeekMs: number = -1;
  @Local sidecarCues: Cue[] = [];
  private requestedSubtitleFile: string = '';
  private subtitleRequest: number = 0;
  private seekSettledAt: number = 0;
  private hideTimer: number = 0;

  aboutToAppear(): void {
    this.shell.holdBack?.(() => {
      if (this.showReport) {
        this.closeReport();
        return true;
      }
      if (!this.showEpisodes) {
        return false;
      }
      if (this.downloadSheetItem !== null) {
        this.downloadSheetItem = null;
        return true;
      }
      this.closeEpisodes(true);
      return true;
    });
    this.wasPlaying = this.seen.play?.state === 'playing';
    try {
      this.exploring = accessibility.isOpenTouchGuideSync();
      accessibility.on('touchGuideStateChange', this.touchGuideChanged);
    } catch {
      // The preview runtime does not provide the system accessibility service.
    }
    this.wake();
    this.syncTitle();
    this.syncSidecarCues();
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null);
    try {
      accessibility.off('touchGuideStateChange', this.touchGuideChanged);
    } catch {
      // The preview runtime may have no listener to remove.
    }
    this.clearHide();
    this.requestedTitle = '';
    this.subtitleRequest += 1;
    this.seasonRequest += 1;
  }

  @Monitor('seen')
  onSeenChanged(): void {
    this.syncTitle();
    const playing = this.seen.play?.state === 'playing';
    if (playing !== this.wasPlaying) {
      this.wasPlaying = playing;
      this.wake();
    }
    if (this.showEpisodes && this.episodeSource !== this.playingEpisodeKey()) {
      this.closeEpisodes(false);
    }
    if (this.showSpeed && !canSeek(this.seen)) {
      this.showSpeed = false;
      this.wake();
    }
    if (this.pendingSeekMs >= 0) {
      const closeEnough = Math.abs(this.seen.positionMs - this.pendingSeekMs) <= 2000;
      const expired = Date.now() - this.seekSettledAt >= 1500;
      if (closeEnough || expired) {
        this.pendingSeekMs = -1;
      }
    }
    this.syncSidecarCues();
  }

  private playingEpisodeKey(): string {
    const play = this.seen.play;
    const ep = play?.episode;
    return play !== null && ep !== undefined
      ? watchEpisodeAddress(play.title, ep.season, ep.episode) : '';
  }

  private panelOpen(): boolean {
    return this.showTracks || this.showSpeed || this.showEpisodes || this.showReport;
  }

  private closeReport(): void {
    this.showReport = false;
    this.wake();
  }

  private syncTitle(): void {
    const title = this.seen.play?.title ?? '';
    if (title === this.requestedTitle) {
      return;
    }
    this.requestedTitle = title;
    this.detail = this.seen.detail?.title === title ? this.seen.detail : null;
    if (title.length === 0 || this.detail !== null) {
      return;
    }
    this.shell.ask('/v1/titles/' + title.replace(':', '/'), (status: number, body: ArrayBuffer): void => {
      if (this.requestedTitle === title && good(status)) {
        this.detail = readTitle(body);
      }
    });
  }

  private openEpisodes(): void {
    const episode = this.seen.play?.episode;
    if (episode === undefined) {
      return;
    }
    this.episodeSource = this.playingEpisodeKey();
    this.showEpisodes = true;
    this.resumeAfterEpisodes = this.seen.play?.state === 'playing';
    if (this.resumeAfterEpisodes) {
      this.shell.act(pauseAction());
    }
    this.clearHide();
    this.readEpisodes(episode.season);
    this.readKeeping();
  }

  private closeEpisodes(resume: boolean): void {
    this.seasonRequest += 1;
    this.showEpisodes = false;
    this.downloadSheetItem = null;
    if (resume && this.resumeAfterEpisodes) {
      this.shell.act(unpauseAction());
    }
    this.resumeAfterEpisodes = false;
    this.wake();
  }

  private readEpisodes(season: number): void {
    const detail = this.detail;
    if (detail === null) {
      return;
    }
    this.season = season;
    this.episodes = [];
    this.seasonLoading = true;
    this.seasonRefused = false;
    const request = ++this.seasonRequest;
    const path = '/v1/titles/' + detail.title.replace(':', '/') + '/seasons/' + season.toString();
    this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
      if (request !== this.seasonRequest) {
        return;
      }
      const found = good(status) ? readSeason(body) : null;
      this.episodes = found?.episodes ?? [];
      this.seasonRefused = found === null;
      this.seasonLoading = false;
    });
  }

  private readKeeping(): void {
    this.keeps = false;
    const detail = this.detail;
    if (detail === null || this.shell.downloads === undefined || this.seen.downloads === null) {
      return;
    }
    const path = '/v1/titles/' + detail.title.replace(':', '/') + '/download';
    this.shell.ask(path, (status: number, body: ArrayBuffer): void => {
      const offer = good(status) ? readDownloadOffer(body) : null;
      this.keeps = offer !== null && offer.total_bytes !== undefined;
    });
  }

  private syncSidecarCues(): void {
    const activeFile = this.seen.play?.active_subtitle_file ?? '';
    if (activeFile === this.requestedSubtitleFile) {
      return;
    }
    this.requestedSubtitleFile = activeFile;
    const request = ++this.subtitleRequest;
    this.sidecarCues = [];
    if (activeFile.length === 0) {
      return;
    }
    this.shell.ask('/v1/subtitles/' + encodeURIComponent(activeFile), (status: number, body: ArrayBuffer): void => {
      if (request !== this.subtitleRequest || !good(status)) {
        return;
      }
      const parsed = readSubtitleBody(body);
      this.sidecarCues = parsed !== null ? parsed.cues : [];
    });
  }

  private clearHide(): void {
    if (this.hideTimer !== 0) {
      clearTimeout(this.hideTimer);
      this.hideTimer = 0;
    }
  }

  private wake(): void {
    if (this.locked) {
      this.shown = false;
      this.clearHide();
      return;
    }
    this.shown = true;
    this.clearHide();
    if (!this.panelOpen() && !this.scrubbing && !this.exploring && this.seen.play?.state === 'playing') {
      this.hideTimer = setTimeout(() => {
        this.hideTimer = 0;
        this.shown = false;
      }, WATCH_CONTROLS_MS);
    }
  }

  private activePositionMs(): number {
    if (this.scrubbing) {
      return this.scrubMs;
    }
    if (this.pendingSeekMs >= 0) {
      return this.pendingSeekMs;
    }
    return this.seen.positionMs;
  }

  private toggle(): void {
    this.wake();
    const playing = this.seen.play?.state === 'playing';
    this.shell.act(playing ? pauseAction() : unpauseAction());
  }

  private seekTo(targetMs: number): void {
    if (!canSeek(this.seen)) {
      return;
    }
    const clamped = Math.max(0, Math.min(this.seen.lengthMs, Math.round(targetMs)));
    this.pendingSeekMs = clamped;
    this.seekSettledAt = Date.now();
    this.wake();
    this.shell.act(seekAction(clamped));
  }

  private seekBy(deltaMs: number): void {
    this.wake();
    if (!canSeek(this.seen)) {
      return;
    }
    this.seekTo(seekTargetMs(this.activePositionMs(), this.seen.lengthMs, deltaMs));
  }

  private skip(window: TimeWindow): void {
    this.wake();
    if (!canSeek(this.seen)) {
      return;
    }
    this.shell.act(seekAction(skipTargetMs(window)));
  }

  private leave(): void {
    this.shell.act(stopAction());
    this.shell.back();
  }

  private retryCurrent(): void {
    const play = this.seen.play;
    if (play === null) {
      return;
    }
    this.shell.act(playAction(play.title, play.episode));
  }

  private activeCue(): string {
    if (this.seen.play?.state === 'failed') {
      return '';
    }
    return activeCueTextAt(this.sidecarCues, this.seen.positionMs);
  }

  private stillAsking(): boolean {
    return canSeek(this.seen) && this.seen.play?.still_asking === true && this.seen.play?.state !== 'failed';
  }

  private creditsWindow(): TimeWindow | null {
    if (!canSeek(this.seen) || this.seen.play?.state === 'failed') {
      return null;
    }
    const play = this.seen.play;
    if (play === null || play.next_episode === undefined || play.windows === undefined) {
      return null;
    }
    for (const window of play.windows) {
      if (window.kind === 'credits'
        && this.seen.positionMs >= window.start_ms
        && this.seen.positionMs < window.end_ms) {
        return window;
      }
    }
    return null;
  }

  private goNext(): void {
    const play = this.seen.play;
    if (!canSeek(this.seen) || play === null || play.next_episode === undefined) {
      return;
    }
    this.shell.swap(watchEpisodeAddress(play.title, play.next_episode.season, play.next_episode.episode));
  }

  private leftMs(): number {
    return this.seen.lengthMs > 0 ? this.seen.lengthMs - this.activePositionMs() : this.activePositionMs();
  }

  private positionLabel(): string {
    if (isLiveStream(this.seen)) {
      return word(this.seen, 'player.live');
    }
    const atMs = this.activePositionMs();
    if (this.seen.lengthMs > 0) {
      const at = fill(word(this.seen, 'say.position'), 'at', clock(atMs));
      return fill(at, 'length', clock(this.seen.lengthMs));
    }
    return clock(atMs);
  }

  private sliderValue(): number {
    if (this.seen.lengthMs <= 0) {
      return 0;
    }
    const atMs = this.activePositionMs();
    if (atMs < 0) {
      return 0;
    }
    return atMs > this.seen.lengthMs ? this.seen.lengthMs : atMs;
  }

  build() {
    Stack({ alignContent: Alignment.BottomStart }) {
      XComponent({
        type: XComponentType.SURFACE,
        controller: new PictureSurface(this.shell),
      })
        .width('100%')
        .height('100%')
        .accessibilityLevel(SKIP_ALL)

      if (this.activeCue().length > 0) {
        this.cueOverlay()
      }

      if (isBufferingState(this.seen.play) && !this.shown && this.seen.play?.state !== 'failed') {
        Stack() {
          LoadingProgress()
            .width(WATCH_SEEK_BOX)
            .height(WATCH_SEEK_BOX)
            .color(INK)
            .accessibilityText(word(this.seen, 'say.loading'))
        }
        .width('100%')
        .height('100%')
        .hitTestBehavior(HitTestMode.None)
      }

      if (this.seen.play?.state === 'failed') {
        this.failedOverlay()
      }

      if (this.stillAsking()) {
        this.stillWatchingOverlay()
      }

      if (this.shown && !this.panelOpen() && !this.locked && this.seen.play?.state !== 'failed' && !this.stillAsking()) {
        Stack()
          .width('100%')
          .height('100%')
          .linearGradient({
            angle: 180,
            colors: [
              [argb(BLACK, 0.72), 0.0],
              [argb(BLACK, 0.22), 0.32],
              [argb(BLACK, 0.22), 0.68],
              [argb(BLACK, 0.85), 1.0],
            ],
          })
          .onClick(() => {
            this.shown = false;
            this.clearHide();
          })
          .accessibilityLevel(SKIP_ALL)

        this.topBar()

        this.centerTransport()
      }

      if ((skipWindow(this.seen) !== null || this.shown) && !this.panelOpen() && !this.locked && this.seen.play?.state !== 'failed' && !this.stillAsking()) {
        Column() {
          if (skipWindow(this.seen) !== null) {
            this.skipPill(skipWindow(this.seen)!)
          }

          if (skipWindow(this.seen) !== null && this.shown) {
            Stack().height(WATCH_CLOCK_BOTTOM)
          }

          if (this.shown && !this.locked) {
            this.bar()
          }
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(WATCH_PAD),
          end: LengthMetrics.vp(WATCH_PAD),
          top: LengthMetrics.vp(WATCH_PAD),
          bottom: LengthMetrics.vp(WATCH_PAD),
        })
        .alignItems(HorizontalAlign.Start)
      }

      if (!this.locked && !this.panelOpen() && !this.stillAsking() && skipWindow(this.seen) === null && this.creditsWindow() !== null) {
        this.nextEpisodePill()
      }

      if (this.locked) {
        this.unlockPill()
      }

      if (this.showTracks && !this.locked) {
        this.trackPickerSheet()
      }

      if (this.showSpeed && canSeek(this.seen) && !this.locked) {
        this.speedPickerSheet()
      }

      if (this.showEpisodes && this.detail !== null) {
        // The player is left to right; what is read over it follows the language.
        Stack() {
          this.episodesPanel(this.detail!)
          if (this.downloadSheetItem !== null) {
            DownloadSheet({
              shell: this.shell,
              seen: this.seen,
              item: this.downloadSheetItem,
              play: () => {
                if (this.downloadSheetItem !== null) {
                  this.shell.openDownload(this.downloadSheetItem.key, () => {});
                }
              },
              close: () => {
                this.downloadSheetItem = null;
              },
            })
          }
        }
        .width('100%')
        .height('100%')
        .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
      }

      if (this.showReport && !this.locked) {
        ReportSheet({ shell: this.shell, seen: this.seen, done: () => this.closeReport() })
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BLACK)
    .direction(Direction.Ltr)
    .onClick(() => {
      if (!this.locked && !this.shown && !this.showTracks && !this.showSpeed && !this.showReport && !this.stillAsking()) {
        this.wake();
      }
    })
  }

  @Builder
  topBar() {
    Row({ space: WATCH_BAR_GAP }) {
      Stack() {
        Image(ICON_BACK)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(BAR_BOX)
      .height(BAR_BOX)
      .borderRadius(round(CORNER_BUTTON, BAR_BOX))
      .onClick(() => this.leave())
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, 'player.back'))

      Row() {
        Column() {
          if (this.detail !== null && this.detail.name.length > 0) {
            Text(this.detail.name)
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WATCH_TITLE_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .maxLines(1)
              .textOverflow({ overflow: TextOverflow.Ellipsis })
          }
          if (this.seen.play?.episode !== undefined) {
            Text(fill(word(this.seen, 'title.season.number'), 'n', this.seen.play.episode.season)
              + ' · ' + fill(word(this.seen, 'title.episode'), 'n', this.seen.play.episode.episode))
              .fontFamily(brandFont(this.seen))
              .fontSize(WATCH_EPISODE_TYPE)
              .fontColor(argb(INK, 0.75))
              .maxLines(1)
          }
        }
        .alignItems(HorizontalAlign.Start)
      }
      .layoutWeight(1)
      .direction(Direction.Ltr)
      .justifyContent(FlexAlign.Start)

      if (reportOffered(this.seen.profiles.length, this.seen.words)) {
        Stack() {
          Image(ICON_REPORT)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .borderRadius(round(CORNER_BUTTON, BAR_BOX))
        .onClick(() => {
          this.showTracks = false;
          this.showSpeed = false;
          this.showReport = true;
          this.wake();
        })
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
        .accessibilityText(word(this.seen, 'report.problem'))
      }
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_BAR_PAD_SIDE),
      end: LengthMetrics.vp(WATCH_BAR_PAD_SIDE),
      top: LengthMetrics.vp(WATCH_BAR_PAD_HIGH),
      bottom: LengthMetrics.vp(WATCH_BAR_PAD_HIGH),
    })
    .alignItems(VerticalAlign.Center)
    .direction(Direction.Ltr)
    .position({ top: LengthMetrics.vp(0), start: LengthMetrics.vp(0) })
  }

  @Builder
  centerTransport() {
    Row({ space: WATCH_TRANSPORT_GAP }) {
      if (canSeek(this.seen)) {
        Stack() {
          Image(ICON_BACK_10)
            .width(WATCH_SEEK_ICON)
            .height(WATCH_SEEK_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(WATCH_SEEK_BOX)
        .height(WATCH_SEEK_BOX)
        .borderRadius(round(CORNER_BUTTON, WATCH_SEEK_BOX))
        .backgroundColor(argb(BLACK, 0.45))
        .onClick(() => this.seekBy(-SEEK_MS))
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
        .accessibilityText(word(this.seen, 'player.back_10'))
      }

      Stack() {
        if (isBufferingState(this.seen.play)) {
          LoadingProgress()
            .width(WATCH_PLAY_ICON)
            .height(WATCH_PLAY_ICON)
            .color(INK)
            .accessibilityLevel(SKIP_ALL)
        } else {
          Image(this.seen.play?.state === 'playing' ? ICON_PAUSE : ICON_PLAY)
            .width(WATCH_PLAY_ICON)
            .height(WATCH_PLAY_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
      }
      .width(WATCH_PLAY_BOX)
      .height(WATCH_PLAY_BOX)
      .borderRadius(round(CORNER_BUTTON, WATCH_PLAY_BOX))
      .backgroundColor(argb(BLACK, 0.55))
      .onClick(() => this.toggle())
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
      .accessibilityText(word(this.seen, this.seen.play?.state === 'playing' ? 'say.pause' : 'common.play'))
      .accessibilityDescription(this.positionLabel())

      if (canSeek(this.seen)) {
        Stack() {
          Image(ICON_FORWARD_10)
            .width(WATCH_SEEK_ICON)
            .height(WATCH_SEEK_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(WATCH_SEEK_BOX)
        .height(WATCH_SEEK_BOX)
        .borderRadius(round(CORNER_BUTTON, WATCH_SEEK_BOX))
        .backgroundColor(argb(BLACK, 0.45))
        .onClick(() => this.seekBy(SEEK_MS))
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
        .accessibilityText(word(this.seen, 'player.forward_10'))
      }
    }
    .width('100%')
    .height('100%')
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .direction(Direction.Ltr)
    .hitTestBehavior(HitTestMode.Transparent)
  }

  @Builder
  skipPill(window: TimeWindow) {
    Row() {
      Row() {
        Text(word(this.seen, window.kind === 'intro' ? 'player.skip_intro' : 'player.skip_recap'))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(SEASON_CHIP_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
      }
      .height(SEASON_CHIP_HIGH)
      .padding({
        start: LengthMetrics.vp(CHIP_PAD),
        end: LengthMetrics.vp(CHIP_PAD),
      })
      .backgroundColor(argb(BLACK, 0.75))
      .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
      .border({ width: HAIRLINE, color: argb(INK, 0.6) })
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.skip(window))
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
    }
    .width('100%')
    .justifyContent(FlexAlign.End)
  }

  @Builder
  nextEpisodePill() {
    Row() {
      Row({ space: WATCH_ACTION_ICON_GAP }) {
        Image(ICON_NEXT)
          .width(WATCH_SMALL_ICON)
          .height(WATCH_SMALL_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
        Text(word(this.seen, 'player.next'))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WATCH_CLOCK_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
      }
      .padding({
        start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
        end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
        top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
      })
      .backgroundColor(argb(BLACK, 0.78))
      .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
      .border({ width: HAIRLINE, color: argb(INK, 0.6) })
      .alignItems(VerticalAlign.Center)
      .onClick(() => this.goNext())
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
    }
    .width('100%')
    .padding({
      end: LengthMetrics.vp(WATCH_PAD),
      bottom: LengthMetrics.vp(this.shown ? WATCH_SKIP_SHOWN_BOTTOM : WATCH_PAD),
    })
    .justifyContent(FlexAlign.End)
  }

  @Builder
  unlockPill() {
    Row() {
      Row({ space: WATCH_ACTION_ICON_GAP }) {
        Image(ICON_LOCKED)
          .width(WATCH_ACTION_ICON)
          .height(WATCH_ACTION_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
        Text(word(this.seen, 'player.unlock'))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WATCH_CLOCK_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
      }
      .padding({
        start: LengthMetrics.vp(WATCH_UNLOCK_PAD_SIDE),
        end: LengthMetrics.vp(WATCH_UNLOCK_PAD_SIDE),
        top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
      })
      .backgroundColor(argb(BLACK, 0.78))
      .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
      .border({ width: HAIRLINE, color: argb(INK, 0.6) })
      .alignItems(VerticalAlign.Center)
      .onClick(() => {
        this.locked = false;
        this.wake();
      })
      .accessibilityGroup(true)
      .accessibilityLevel(READ_ANYWAY)
    }
    .width('100%')
    .padding({ bottom: LengthMetrics.vp(WATCH_UNLOCK_BOTTOM) })
    .justifyContent(FlexAlign.Center)
  }

  @Builder
  bar() {
    Column() {
      if (isLiveStream(this.seen)) {
        Row({ space: WATCH_ACTION_ICON_GAP }) {
          Row({ space: WATCH_ACTION_ICON_GAP }) {
            Stack()
              .width(WATCH_BAR_HIGH)
              .height(WATCH_BAR_HIGH)
              .borderRadius(round(CORNER_BUTTON, WATCH_BAR_HIGH))
              .backgroundColor(JOIN)
            Text(word(this.seen, 'player.live'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .maxLines(1)
          }
          .padding({
            start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
            bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          })
          .backgroundColor(argb(JOIN, 0.22))
          .border({ width: HAIRLINE, color: JOIN })
          .borderRadius(round(CORNER_CHIP, SEASON_CHIP_HIGH))
          .alignItems(VerticalAlign.Center)

          if (this.activePositionMs() > 0) {
            Text(clock(this.activePositionMs()))
              .fontFamily(brandFont(this.seen))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontColor(argb(INK, 0.85))
          }
        }
        .alignItems(VerticalAlign.Center)
        .direction(Direction.Ltr)
        .margin({ bottom: WATCH_CLOCK_BOTTOM })

        Stack()
          .width('100%')
          .height(WATCH_BAR_HIGH)
          .backgroundColor(JOIN)
          .borderRadius(round(CORNER_BUTTON, WATCH_BAR_HIGH))
      } else {
        Row({ space: WATCH_ACTION_PAD_HIGH }) {
          Slider({
            value: this.sliderValue(),
            min: 0,
            max: this.seen.lengthMs > 0 ? this.seen.lengthMs : 1,
            style: SliderStyle.OutSet,
          })
            .layoutWeight(1)
            .blockColor(ACCENT)
            .trackColor(argb(INK, 0.33))
            .selectedColor(ACCENT)
            .trackThickness(WATCH_BAR_HIGH)
            .direction(Direction.Ltr)
            .enabled(canSeek(this.seen))
            .onChange((value: number, mode: SliderChangeMode) => {
              if (!canSeek(this.seen)) {
                return;
              }
              const clamped = Math.max(0, Math.min(this.seen.lengthMs, Math.round(value)));
              if (mode === SliderChangeMode.Begin || mode === SliderChangeMode.Moving) {
                this.scrubbing = true;
                this.scrubMs = clamped;
                this.wake();
              } else {
                this.scrubbing = false;
                this.seekTo(clamped);
              }
            })
            .accessibilityText(this.positionLabel())

          // What is left, and not how long it is: that is what is wanted here.
          Text(clock(this.leftMs()))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontColor(INK)
            .maxLines(1)
        }
        .width('100%')
        .direction(Direction.Ltr)
      }

      Flex({ wrap: FlexWrap.Wrap, justifyContent: FlexAlign.SpaceAround, alignItems: ItemAlign.Center }) {
        if (canSeek(this.seen)) {
          Row({ space: WATCH_ACTION_ICON_GAP }) {
            Text(formatRate(activeRatePercent(this.seen.play)))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(activeRatePercent(this.seen.play) !== 100 ? ACCENT : INK)
            Text(word(this.seen, 'player.speed'))
              .fontFamily(brandFont(this.seen, 500))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontWeight(FontWeight.Medium)
              .fontColor(INK)
          }
          .padding({
            start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
            bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          })
          .margin({ end: LengthMetrics.vp(WATCH_ACTION_ICON_GAP) })
          .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
          .alignItems(VerticalAlign.Center)
          .onClick(() => {
            this.showTracks = false;
            this.showSpeed = true;
            this.wake();
          })
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }

        Row({ space: WATCH_ACTION_ICON_GAP }) {
          Image(ICON_LOCKED)
            .width(WATCH_ACTION_ICON)
            .height(WATCH_ACTION_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
          Text(word(this.seen, 'player.lock'))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Medium)
            .fontColor(INK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
        })
        .margin({ end: LengthMetrics.vp(WATCH_ACTION_ICON_GAP) })
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .alignItems(VerticalAlign.Center)
        .onClick(() => {
          this.locked = true;
          this.showTracks = false;
          this.showSpeed = false;
          this.scrubbing = false;
          this.shown = false;
          this.clearHide();
        })
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)

        Row({ space: WATCH_ACTION_ICON_GAP }) {
          Image(ICON_SUBTITLES)
            .width(WATCH_ACTION_ICON)
            .height(WATCH_ACTION_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
          Text(word(this.seen, 'player.audio_subtitles'))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Medium)
            .fontColor(INK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
        })
        .margin({ end: LengthMetrics.vp(WATCH_ACTION_ICON_GAP) })
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .alignItems(VerticalAlign.Center)
        .onClick(() => {
          this.showSpeed = false;
          this.showTracks = true;
          this.wake();
        })
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)

        if (canSeek(this.seen) && this.seen.play?.episode !== undefined && this.detail !== null) {
          Row({ space: WATCH_ACTION_ICON_GAP }) {
            Image(ICON_EPISODES)
              .width(WATCH_ACTION_ICON)
              .height(WATCH_ACTION_ICON)
              .fillColor(INK)
              .accessibilityLevel(SKIP_ALL)
            Text(word(this.seen, 'title.episodes_more'))
              .fontFamily(brandFont(this.seen, 500))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontColor(INK)
          }
          .constraintSize({ minHeight: BAR_BOX })
          .padding({ start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE), end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE) })
          .onClick(() => this.openEpisodes())
          .accessibilityGroup(true)
        }

        if (canSeek(this.seen) && this.seen.play?.next_episode !== undefined && this.creditsWindow() === null) {
          Row({ space: WATCH_ACTION_ICON_GAP }) {
            Image(ICON_NEXT)
              .width(WATCH_ACTION_ICON)
              .height(WATCH_ACTION_ICON)
              .fillColor(INK)
              .accessibilityLevel(SKIP_ALL)
            Text(word(this.seen, 'player.next'))
              .fontFamily(brandFont(this.seen, 500))
              .fontSize(WATCH_CLOCK_TYPE)
              .fontWeight(FontWeight.Medium)
              .fontColor(INK)
          }
          .padding({
            start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
            bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          })
          .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
          .alignItems(VerticalAlign.Center)
          .onClick(() => this.goNext())
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }
      }
      .width('100%')
      .direction(Direction.Ltr)
      .padding({ top: LengthMetrics.vp(WATCH_ACTIONS_TOP) })
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
  }

  @Builder
  episodesPanel(detail: TitleDetail) {
    Column({ space: WATCH_EPISODE_PANEL_GAP }) {
      Row({ space: WATCH_EPISODE_CONTENT_GAP }) {
        Stack() {
          Image(ICON_BACK)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => this.closeEpisodes(true))
        .accessibilityText(word(this.seen, 'say.close'))
        Text(detail.name)
          .textAlign(lead(this.seen, detail.name))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WATCH_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .layoutWeight(1)
      }
      .width('100%')
      .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
      if ((detail.seasons ?? []).length > 1) {
        Scroll() {
          Row({ space: WATCH_EPISODE_CONTENT_GAP }) {
            ForEach(detail.seasons ?? [], (choice: SeasonSummary) => {
              Text(fill(word(this.seen, 'title.season.number'), 'n', choice.number))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(WATCH_OPTION_TYPE)
                .fontColor(choice.number === this.season ? BLACK : INK)
                .constraintSize({ minHeight: BAR_BOX })
                .padding({ start: LengthMetrics.vp(WATCH_EPISODE_CARD_GAP), end: LengthMetrics.vp(WATCH_EPISODE_CARD_GAP) })
                .backgroundColor(choice.number === this.season ? INK : PLATE)
                .borderRadius(round(CORNER_BUTTON, BAR_BOX))
                .onClick(() => this.readEpisodes(choice.number))
                .accessibilitySelected(choice.number === this.season)
            }, (choice: SeasonSummary) => choice.number.toString())
          }
          .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
        }
        .scrollable(ScrollDirection.Horizontal)
        .scrollBar(BarState.Off)
        .align(Alignment.TopStart)
        .width('100%')
      }
      if (this.seasonLoading) {
        LoadingProgress()
          .width(WATCH_SEEK_BOX)
          .height(WATCH_SEEK_BOX)
          .color(INK)
          .accessibilityText(word(this.seen, 'say.loading'))
      } else if (this.seasonRefused) {
        Text(word(this.seen, 'say.try_again'))
          .fontFamily(brandFont(this.seen, 700))
          .fontColor(INK)
          .padding(WATCH_PAD)
          .onClick(() => this.readEpisodes(this.season))
      } else {
        List({ initialIndex: Math.max(0, this.episodes.findIndex((ep: Episode) => this.isCurrentEpisode(ep))),
          space: WATCH_EPISODE_CARD_GAP }) {
          Repeat<Episode>(this.episodes)
            .each((held: RepeatItem<Episode>) => {
              ListItem() {
                this.episodeCard(detail, held.item)
              }
            })
            .key((ep: Episode) => this.season.toString() + ':' + ep.number.toString())
            .virtualScroll()
        }
        .listDirection(Axis.Horizontal)
        .scrollBar(BarState.Off)
        .direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)
        .width('100%')
        .layoutWeight(1)
      }
    }
    .width('100%')
    .height('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_PAD),
      end: LengthMetrics.vp(WATCH_PAD),
      top: LengthMetrics.vp(WATCH_EPISODE_CONTENT_GAP),
      bottom: LengthMetrics.vp(WATCH_EPISODE_CONTENT_GAP),
    })
    .alignItems(HorizontalAlign.Start)
    .backgroundColor(argb(BLACK, 0.91))
  }

  private isCurrentEpisode(ep: Episode): boolean {
    const playing = this.seen.play?.episode;
    return playing !== undefined && playing.season === this.season && playing.episode === ep.number;
  }

  @Builder
  episodeCard(detail: TitleDetail, ep: Episode) {
    Stack({ alignContent: Alignment.TopEnd }) {
      Column({ space: WATCH_EPISODE_CONTENT_GAP }) {
        Stack() {
          Art({ url: wide(ep.images, this.getUIContext().vp2px(WATCH_EPISODE_CARD_WIDE)), wide: WATCH_EPISODE_CARD_WIDE, high: WATCH_EPISODE_CARD_HIGH, pictures: this.shell.pictures })
            .accessibilityLevel(SKIP_ALL)
          if (!this.isCurrentEpisode(ep)) {
            Image(ICON_PLAY).width(WATCH_ACTION_ICON).height(WATCH_ACTION_ICON).fillColor(INK).accessibilityLevel(SKIP_ALL)
          }
        }
        .width(WATCH_EPISODE_CARD_WIDE)
        .height(WATCH_EPISODE_CARD_HIGH)
        .borderRadius(CORNER_CARD)
        .border({ width: this.isCurrentEpisode(ep) ? 2 : 0, color: INK })
        .clip(true)
        Text(number(ep.number) + '. ' + ep.name)
          .textAlign(lead(this.seen, number(ep.number) + '. ' + ep.name))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(WATCH_OPTION_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
          .maxLines(2)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          // Room for the arrow, which lies over the card as a control of its own.
          .padding({ end: LengthMetrics.vp(this.keeps ? BAR_BOX : 0) })
        if (ep.runtime_min !== undefined && ep.runtime_min > 0) {
          Text(fill(word(this.seen, 'title.length.minutes'), 'm', ep.runtime_min))
            .textAlign(lead(this.seen, fill(word(this.seen, 'title.length.minutes'), 'm', ep.runtime_min)))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontColor(MUTED)
            .width('100%')
        }
        if ((ep.overview ?? '').length > 0) {
          Text(ep.overview ?? '')
            .textAlign(lead(this.seen, ep.overview ?? ''))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontColor(MUTED)
            .width('100%')
            .maxLines(3)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
        }
      }
      .width(WATCH_EPISODE_CARD_WIDE)
      .alignItems(HorizontalAlign.Start)
      .onClick(() => {
        const here = this.isCurrentEpisode(ep);
        this.closeEpisodes(here);
        if (!here) {
          this.shell.swap(watchEpisodeAddress(detail.title, this.season, ep.number));
        }
      })
      .accessibilityGroup(true)
      .accessibilitySelected(this.isCurrentEpisode(ep))
      if (this.keeps) {
        DownloadArrow({
          shell: this.shell,
          seen: this.seen,
          data: detail,
          season: this.season,
          episode: ep,
          openSheet: (item: DownloadView) => {
            this.downloadSheetItem = item;
          },
        })
          .margin({ top: WATCH_EPISODE_CARD_HIGH + WATCH_EPISODE_CONTENT_GAP })
      }
    }
  }

  @Builder
  trackPickerSheet() {
    Stack({ alignContent: Alignment.Bottom }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.72))
        .onClick(() => {
          this.showTracks = false;
          this.wake();
        })

      Column() {
        Row() {
          Blank()
          Row() {
            Text(word(this.seen, 'say.close'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WATCH_OPTION_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
          }
          .padding({
            start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
            bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          })
          .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
          .onClick(() => {
            this.showTracks = false;
            this.wake();
          })
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }
        .width('100%')

        Stack().height(WATCH_ACTION_ICON_GAP)

        Row({ space: WATCH_PAD }) {
          Scroll() {
            Column() {
              Text(word(this.seen, 'player.audio'))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(WATCH_EPISODE_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(MUTED)
                .margin({ bottom: WATCH_ACTION_ICON_GAP })

              ForEach(distinctTracks(this.seen.audio), (sound: Track) => {
                this.trackOptionRow(
                  trackName(sound),
                  sound.selected === true,
                  () => this.shell.act(selectAudioAction(sound.id)),
                )
              }, (sound: Track) => sound.id)
            }
            .width('100%')
            .alignItems(HorizontalAlign.Start)
          }
          .layoutWeight(1)
          .align(Alignment.TopStart)

          Scroll() {
            Column() {
              Text(word(this.seen, 'player.subtitles'))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(WATCH_EPISODE_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(MUTED)
                .margin({ bottom: WATCH_ACTION_ICON_GAP })

              this.trackOptionRow(
                word(this.seen, 'player.subtitles_off'),
                subtitleOptions(this.seen).every((item: SubtitleChoice) => !item.selected),
                () => this.shell.act(selectTextAction(undefined)),
              )

              ForEach(subtitleOptions(this.seen), (line: SubtitleChoice) => {
                this.trackOptionRow(
                  line.label,
                  line.selected,
                  () => this.shell.act(selectTextAction(line.id)),
                )
              }, (line: SubtitleChoice) => line.id)

              if (canCycleSubtitleFile(this.seen.play)) {
                this.trackOptionRow(
                  word(this.seen, 'player.next_subtitle'),
                  false,
                  () => this.shell.act(nextSubtitleFileAction()),
                )
              }
            }
            .width('100%')
            .alignItems(HorizontalAlign.Start)
          }
          .layoutWeight(1)
          .align(Alignment.TopStart)
        }
        .width('100%')
        .alignItems(VerticalAlign.Top)
      }
      .width('100%')
      .constraintSize({ maxWidth: WATCH_SHEET_WIDE, maxHeight: WATCH_SHEET_HIGH })
      .backgroundColor(PLATE)
      .borderRadius({ topLeft: CORNER_PANEL, topRight: CORNER_PANEL })
      .padding({
        start: LengthMetrics.vp(WATCH_PAD),
        end: LengthMetrics.vp(WATCH_PAD),
        top: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
      })
    }
    .width('100%')
    .height('100%')
  }

  @Builder
  trackOptionRow(label: string, chosen: boolean, pick: () => void) {
    Row() {
      Text(label)
        .textAlign(lead(this.seen, label))
        .fontFamily(brandFont(this.seen, chosen ? 700 : 400))
        .fontSize(WATCH_OPTION_TYPE)
        .fontWeight(chosen ? FontWeight.Bold : FontWeight.Normal)
        .fontColor(INK)
        .layoutWeight(1)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
      if (chosen) {
        Image(ICON_CHECK)
          .width(WATCH_SMALL_ICON)
          .height(WATCH_SMALL_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_OPTION_PAD_SIDE),
      end: LengthMetrics.vp(WATCH_OPTION_PAD_SIDE),
      top: LengthMetrics.vp(WATCH_OPTION_PAD_HIGH),
      bottom: LengthMetrics.vp(WATCH_OPTION_PAD_HIGH),
    })
    .borderRadius(CORNER_FIELD)
    .alignItems(VerticalAlign.Center)
    .onClick(pick)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
  }

  @Builder
  speedPickerSheet() {
    Stack({ alignContent: Alignment.Bottom }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.72))
        .onClick(() => {
          this.showSpeed = false;
          this.wake();
        })

      Column() {
        Row() {
          Text(word(this.seen, 'player.speed'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WATCH_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
          Blank()
          Row() {
            Text(word(this.seen, 'say.close'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WATCH_OPTION_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
          }
          .padding({
            start: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            end: LengthMetrics.vp(WATCH_ACTION_PAD_SIDE),
            top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
            bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
          })
          .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
          .onClick(() => {
            this.showSpeed = false;
            this.wake();
          })
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }
        .width('100%')
        .alignItems(VerticalAlign.Center)

        Stack().height(WATCH_ACTION_ICON_GAP)

        List({ space: WATCH_ACTION_ICON_GAP }) {
          Repeat<number>(PLAYBACK_RATES)
            .each((held: RepeatItem<number>) => {
              ListItem() {
                Row() {
                  Text(formatRate(held.item))
                    .fontFamily(brandFont(this.seen, activeRatePercent(this.seen.play) === held.item ? 700 : 500))
                    .fontSize(WATCH_OPTION_TYPE)
                    .fontWeight(activeRatePercent(this.seen.play) === held.item ? FontWeight.Bold : FontWeight.Medium)
                    .fontColor(activeRatePercent(this.seen.play) === held.item ? BLACK : INK)
                    .maxLines(1)
                }
                .height(SEASON_CHIP_HIGH)
                .padding({
                  start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
                  end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
                })
                .backgroundColor(activeRatePercent(this.seen.play) === held.item ? INK : argb(INK, 0.14))
                .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
                .alignItems(VerticalAlign.Center)
                .onClick(() => {
                  const percent = held.item;
                  if (canSeek(this.seen)) {
                    this.shell.act(setRateAction(percent));
                  }
                  this.showSpeed = false;
                  this.wake();
                })
                .accessibilityGroup(true)
                .accessibilityLevel(READ_ANYWAY)
              }
            })
            .key((percent: number) => percent.toString())
            .virtualScroll()
        }
        .listDirection(Axis.Horizontal)
        .scrollBar(BarState.Off)
        .width('100%')
        .height(SEASON_CHIP_HIGH)
      }
      .width('100%')
      .constraintSize({ maxWidth: WATCH_SHEET_WIDE, maxHeight: WATCH_SHEET_HIGH })
      .backgroundColor(PLATE)
      .borderRadius({ topLeft: CORNER_PANEL, topRight: CORNER_PANEL })
      .padding({
        start: LengthMetrics.vp(WATCH_PAD),
        end: LengthMetrics.vp(WATCH_PAD),
        top: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_SHEET_PAD_HIGH),
      })
    }
    .width('100%')
    .height('100%')
  }

  @Builder
  cueOverlay() {
    Row() {
      Row() {
        Text(this.activeCue())
          .fontFamily(brandFont(this.seen, 500))
          .fontSize(WATCH_TITLE_TYPE)
          .fontWeight(FontWeight.Medium)
          .fontColor(INK)
          .textAlign(TextAlign.Center)
      }
      .padding({
        start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
        end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
        top: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
        bottom: LengthMetrics.vp(WATCH_ACTION_PAD_HIGH),
      })
      .backgroundColor(argb(BLACK, 0.78))
      .borderRadius(CORNER_CHIP)
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_PAD),
      end: LengthMetrics.vp(WATCH_PAD),
      bottom: LengthMetrics.vp(this.shown && !this.locked ? WATCH_SKIP_SHOWN_BOTTOM : WATCH_UNLOCK_BOTTOM),
    })
    .justifyContent(FlexAlign.Center)
    .hitTestBehavior(HitTestMode.None)
  }

  @Builder
  failedOverlay() {
    Column({ space: WATCH_ACTIONS_GAP }) {
      Text(this.seen.notice ?? word(this.seen, 'error.no_source'))
        .fontFamily(brandFont(this.seen, 500))
        .fontSize(WATCH_TITLE_TYPE)
        .fontWeight(FontWeight.Medium)
        .fontColor(INK)
        .textAlign(TextAlign.Center)

      Row({ space: WATCH_BAR_GAP }) {
        Row() {
          Text(word(this.seen, 'problem.retry'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        })
        .backgroundColor(ACCENT)
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .onClick(() => this.retryCurrent())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)

        Row() {
          Text(word(this.seen, 'player.back'))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Medium)
            .fontColor(INK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        })
        .backgroundColor(PLATE)
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .border({ width: HAIRLINE, color: argb(INK, 0.25) })
        .onClick(() => this.leave())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
      }
    }
    .width('100%')
    .height('100%')
    .padding({ start: LengthMetrics.vp(WATCH_PAD), end: LengthMetrics.vp(WATCH_PAD) })
    .justifyContent(FlexAlign.Center)
    .alignItems(HorizontalAlign.Center)
  }

  @Builder
  stillWatchingOverlay() {
    Column({ space: WATCH_ACTIONS_GAP }) {
      Text(word(this.seen, 'player.still'))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(WATCH_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .textAlign(TextAlign.Center)

      Row({ space: WATCH_BAR_GAP }) {
        Row() {
          Text(word(this.seen, 'player.still.yes'))
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(BLACK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        })
        .backgroundColor(INK)
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .onClick(() => {
          if (this.seen.play?.next_episode !== undefined) {
            this.goNext();
          } else {
            this.shell.act(unpauseAction());
          }
        })
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)

        Row() {
          Text(word(this.seen, 'player.still.no'))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontWeight(FontWeight.Medium)
            .fontColor(INK)
        }
        .padding({
          start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
          top: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
          bottom: LengthMetrics.vp(WATCH_PILL_PAD_HIGH),
        })
        .backgroundColor(PLATE)
        .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
        .border({ width: HAIRLINE, color: argb(INK, 0.25) })
        .onClick(() => this.leave())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(argb(BLACK, 0.78))
    .padding({ start: LengthMetrics.vp(WATCH_PAD), end: LengthMetrics.vp(WATCH_PAD) })
    .justifyContent(FlexAlign.Center)
    .alignItems(HorizontalAlign.Center)
  }
}
