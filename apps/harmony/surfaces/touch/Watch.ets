// The player screen, its transport controls, track picker, and skip marks. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/watch/Watch.kt` and the time window
// reading of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/watch/Moments.kt:33-34`.
//
// Nothing ticks across the core boundary for skip marks: the core hands `PlayView.windows` over in
// `Seen.play`, and the surface compares `Seen.positionMs` against each `TimeWindow` to offer
// `player.skip_intro`, `player.skip_recap`, or `player.next`, seeking to `seek_to_ms` (or `end_ms`
// when absent) or swapping to `next_episode`.
//
// NOT COMPILED. See ../../OPEN-QUESTIONS.md.
import { LengthMetrics } from '@kit.ArkUI';
import { Cue, PlayView, SubtitleLanguage, TimeWindow, Track } from '../../contract/contract';
import {
  nextSubtitleFileAction, pauseAction, playAction, seekAction, selectAudioAction,
  selectTextAction, setRateAction, stopAction, unpauseAction,
} from '../../contract/effects';
import { good, readSubtitleBody } from '../../contract/read';
import { Seen, Shell } from '../../ports/Ports';
import {
  ICON_BACK, ICON_BACK_10, ICON_CHECK, ICON_FORWARD_10, ICON_LOCKED, ICON_NEXT, ICON_PAUSE,
  ICON_PLAY, ICON_SUBTITLES,
} from './Icons';
import { watchEpisodeAddress } from './Pick';
import { fill, number, word } from './Words';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import {
  brandFont, ACCENT, argb, BLACK, CORNER_BUTTON, CORNER_CHIP, CORNER_FIELD, CORNER_PANEL, INK, JOIN, MUTED,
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
  @Local scrubbing: boolean = false;
  @Local scrubMs: number = 0;
  @Local pendingSeekMs: number = -1;
  @Local loadedSubtitleFile: string = '';
  @Local sidecarCues: Cue[] = [];
  private requestedSubtitleFile: string = '';
  private seekSettledAt: number = 0;
  private hideTimer: number = 0;

  aboutToAppear(): void {
    this.wake();
    this.syncSidecarCues();
  }

  aboutToDisappear(): void {
    this.clearHide();
  }

  @Monitor('seen')
  onSeenChanged(): void {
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

  private syncSidecarCues(): void {
    const activeFile = this.seen.play?.active_subtitle_file ?? '';
    if (activeFile.length === 0) {
      if (this.loadedSubtitleFile.length > 0 || this.sidecarCues.length > 0) {
        this.loadedSubtitleFile = '';
        this.requestedSubtitleFile = '';
        this.sidecarCues = [];
      }
      return;
    }
    if (activeFile === this.loadedSubtitleFile || activeFile === this.requestedSubtitleFile) {
      return;
    }
    this.requestedSubtitleFile = activeFile;
    this.shell.ask('/v1/subtitles/' + encodeURIComponent(activeFile), (status: number, body: ArrayBuffer): void => {
      if (this.requestedSubtitleFile !== activeFile) {
        return;
      }
      if (!good(status)) {
        this.sidecarCues = [];
        return;
      }
      const parsed = readSubtitleBody(body);
      this.loadedSubtitleFile = activeFile;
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
    if (!this.showTracks && !this.showSpeed && !this.scrubbing) {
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
    if (!canSeek(this.seen)) {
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

      if (this.shown && !this.locked && this.seen.play?.state !== 'failed' && !this.stillAsking()) {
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

        this.topBar()

        this.centerTransport()
      }

      if ((skipWindow(this.seen) !== null || this.shown) && this.seen.play?.state !== 'failed' && !this.stillAsking()) {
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

      if (!this.locked && !this.showTracks && !this.showSpeed && !this.stillAsking() && skipWindow(this.seen) === null && this.creditsWindow() !== null) {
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
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BLACK)
    .direction(Direction.Ltr)
    .onClick(() => {
      if (!this.locked && !this.shown && !this.showTracks && !this.showSpeed && !this.stillAsking()) {
        this.wake();
      }
    })
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, this.seen.play?.state === 'playing' ? 'say.pause' : 'common.play'))
    .accessibilityDescription(this.positionLabel())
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

      Column() {
        if (this.seen.detail !== null && this.seen.detail.name.length > 0) {
          Text(this.seen.detail.name)
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(WATCH_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
        }
        if (this.seen.play?.episode !== undefined) {
          Text(number(this.seen.play.episode.season.toString()) + ':' + number(this.seen.play.episode.episode.toString()))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_EPISODE_TYPE)
            .fontColor(argb(INK, 0.75))
            .maxLines(1)
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .padding({
      start: LengthMetrics.vp(WATCH_BAR_PAD_SIDE),
      end: LengthMetrics.vp(WATCH_BAR_PAD_SIDE),
      top: LengthMetrics.vp(WATCH_BAR_PAD_HIGH),
      bottom: LengthMetrics.vp(WATCH_BAR_PAD_HIGH),
    })
    .alignItems(VerticalAlign.Center)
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
        .margin({ bottom: WATCH_CLOCK_BOTTOM })

        Stack()
          .width('100%')
          .height(WATCH_BAR_HIGH)
          .backgroundColor(JOIN)
          .borderRadius(round(CORNER_BUTTON, WATCH_BAR_HIGH))
      } else {
        Row() {
          Text(clock(this.activePositionMs()))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontColor(INK)
          Blank()
          Text(clock(this.seen.lengthMs))
            .fontFamily(brandFont(this.seen))
            .fontSize(WATCH_CLOCK_TYPE)
            .fontColor(argb(INK, 0.78))
        }
        .width('100%')
        .margin({ bottom: WATCH_ACTION_PAD_HIGH })

        Slider({
          value: this.sliderValue(),
          min: 0,
          max: this.seen.lengthMs > 0 ? this.seen.lengthMs : 1,
          style: SliderStyle.OutSet,
        })
          .width('100%')
          .blockColor(ACCENT)
          .trackColor(argb(INK, 0.33))
          .selectedColor(ACCENT)
          .trackThickness(WATCH_BAR_HIGH)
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

        if (canSeek(this.seen) && this.seen.play?.next_episode !== undefined) {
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
      .padding({ top: LengthMetrics.vp(WATCH_ACTIONS_TOP) })
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .accessibilityGroup(true)
    .accessibilityText(this.positionLabel())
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
        .fontFamily(brandFont(this.seen, chosen ? 700 : 400))
        .fontSize(WATCH_OPTION_TYPE)
        .fontWeight(chosen ? FontWeight.Bold : FontWeight.Normal)
        .fontColor(chosen ? ACCENT : INK)
        .layoutWeight(1)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
      if (chosen) {
        Image(ICON_CHECK)
          .width(WATCH_SMALL_ICON)
          .height(WATCH_SMALL_ICON)
          .fillColor(ACCENT)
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
          ForEach(PLAYBACK_RATES, (percent: number) => {
            ListItem() {
              Row() {
                Text(formatRate(percent))
                  .fontFamily(brandFont(this.seen, activeRatePercent(this.seen.play) === percent ? 700 : 500))
                  .fontSize(WATCH_OPTION_TYPE)
                  .fontWeight(activeRatePercent(this.seen.play) === percent ? FontWeight.Bold : FontWeight.Medium)
                  .fontColor(activeRatePercent(this.seen.play) === percent ? BLACK : INK)
                  .maxLines(1)
              }
              .height(SEASON_CHIP_HIGH)
              .padding({
                start: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
                end: LengthMetrics.vp(WATCH_PILL_PAD_SIDE),
              })
              .backgroundColor(activeRatePercent(this.seen.play) === percent ? INK : argb(INK, 0.14))
              .borderRadius(round(CORNER_BUTTON, SEASON_CHIP_HIGH))
              .alignItems(VerticalAlign.Center)
              .onClick(() => {
                if (canSeek(this.seen)) {
                  this.shell.act(setRateAction(percent));
                }
                this.showSpeed = false;
                this.wake();
              })
              .accessibilityGroup(true)
              .accessibilityLevel(READ_ANYWAY)
            }
          }, (percent: number) => percent.toString())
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
