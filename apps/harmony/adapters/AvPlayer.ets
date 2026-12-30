// Title player adapter backed by @kit.MediaKit (`AVPlayer`).
//
// Obeys adapters/README.md: reports facts (first_frame, position, stalled, ended, tracks, error)
// and decides nothing — never retries, re-ranks, or picks a source.
import { fileIo } from '@kit.CoreFileKit';
import { media } from '@kit.MediaKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { DriverCommand, DriverEvent, Track } from '../contract/contract';
import {
  asDriverOpen, asDriverRate, asDriverSeek, asDriverSelectAudio, asDriverSelectText, asDriverVolume,
  endedDriverEvent, errorDriverEvent, firstFrameDriverEvent, positionDriverEvent, stalledDriverEvent,
  tracksDriverEvent,
} from '../contract/effects';
import { Player } from '../ports/Ports';

const DOMAIN = 0x0000;
const TAG = 'AvPlayer';

export class AvPlayer implements Player {
  private av: media.AVPlayer | null = null;
  private surfaceId: string = '';
  private generation: number = 0;
  private state: string = 'idle';
  private pendingStartMs: number = 0;
  private pendingRatePercent: number = 100;
  private sentFirstFrame: boolean = false;
  private lastPositionMs: number = 0;
  private durationMs: number = 0;
  private videoWidth: number = 0;
  private listeners: ((generation: number, event: DriverEvent) => void)[] = [];
  private selectedTextTrack: number = -1;
  private openLocalFile: fileIo.File | null = null;

  picture(surfaceId: string): void {
    this.surfaceId = surfaceId;
    if (this.av !== null && this.surfaceId.length > 0 && this.state === 'initialized') {
      try {
        this.av.surfaceId = this.surfaceId;
      } catch (_err) {
      }
    }
  }

  listen(report: (generation: number, event: DriverEvent) => void): void {
    this.listeners.push(report);
  }

  now(): number {
    return this.lastPositionMs;
  }

  lift(_share: number): void {
    // Subtitles are drawn by the surface/overlay; kept as no-op until subtitle overlay wiring lands.
  }

  wordsLook(_size: number, _color: string, _background: string): void {
  }

  command(given: DriverCommand): void {
    switch (given.op) {
      case 'open': {
        const openCmd = asDriverOpen(given);
        this.openStream(openCmd.generation, openCmd.url, openCmd.headers, openCmd.start_at_ms);
        break;
      }
      case 'play':
        if (this.av !== null && (this.state === 'prepared' || this.state === 'paused' || this.state === 'completed')) {
          this.av.play().catch(() => {});
        }
        break;
      case 'pause':
        if (this.av !== null && this.state === 'playing') {
          this.av.pause().catch(() => {});
        }
        break;
      case 'seek': {
        const seekCmd = asDriverSeek(given);
        if (this.av !== null && (this.state === 'prepared' || this.state === 'playing' || this.state === 'paused' || this.state === 'completed')) {
          this.av.seek(Math.max(0, Math.round(seekCmd.to_ms)));
        }
        break;
      }
      case 'rate': {
        const rateCmd = asDriverRate(given);
        this.pendingRatePercent = rateCmd.percent > 0 ? rateCmd.percent : 100;
        if (this.av !== null && (this.state === 'prepared' || this.state === 'playing' || this.state === 'paused' || this.state === 'completed')) {
          const speed = this.toPlaybackSpeed(this.pendingRatePercent);
          try {
            this.av.setSpeed(speed);
          } catch (_err) {
          }
        }
        break;
      }
      case 'volume': {
        const volCmd = asDriverVolume(given);
        if (this.av !== null && (this.state === 'prepared' || this.state === 'playing' || this.state === 'paused' || this.state === 'completed')) {
          const clamped = Math.max(0, Math.min(100, volCmd.percent)) / 100.0;
          try {
            this.av.setVolume(clamped);
          } catch (_err) {
          }
        }
        break;
      }
      case 'select_audio': {
        const audioCmd = asDriverSelectAudio(given);
        const idx = Number.parseInt(audioCmd.track, 10);
        if (this.av !== null && !Number.isNaN(idx)) {
          this.av.selectTrack(idx).catch(() => {});
        }
        break;
      }
      case 'select_text': {
        const textCmd = asDriverSelectText(given);
        if (this.av === null) {
          break;
        }
        if (textCmd.track === undefined || textCmd.track.length === 0) {
          if (this.selectedTextTrack >= 0) {
            this.av.deselectTrack(this.selectedTextTrack).catch(() => {});
            this.selectedTextTrack = -1;
          }
        } else {
          const idx = Number.parseInt(textCmd.track, 10);
          if (!Number.isNaN(idx)) {
            this.selectedTextTrack = idx;
            this.av.selectTrack(idx).catch(() => {});
          }
        }
        break;
      }
      case 'close':
        this.closeStream();
        break;
      default:
        break;
    }
  }

  private emit(gen: number, event: DriverEvent): void {
    if (gen !== this.generation) {
      return;
    }
    for (const listener of this.listeners) {
      listener(gen, event);
    }
  }

  private toPlaybackSpeed(percent: number): media.PlaybackSpeed {
    if (percent <= 62) {
      return media.PlaybackSpeed.SPEED_FORWARD_0_50_X;
    }
    if (percent <= 85) {
      return media.PlaybackSpeed.SPEED_FORWARD_0_75_X;
    }
    if (percent <= 112) {
      return media.PlaybackSpeed.SPEED_FORWARD_1_00_X;
    }
    if (percent <= 137) {
      return media.PlaybackSpeed.SPEED_FORWARD_1_25_X;
    }
    if (percent <= 162) {
      return media.PlaybackSpeed.SPEED_FORWARD_1_50_X;
    }
    if (percent <= 187) {
      return media.PlaybackSpeed.SPEED_FORWARD_1_75_X;
    }
    return media.PlaybackSpeed.SPEED_FORWARD_2_00_X;
  }

  private closeStream(): void {
    this.generation += 1;
    this.sentFirstFrame = false;
    this.lastPositionMs = 0;
    this.durationMs = 0;
    this.videoWidth = 0;
    this.selectedTextTrack = -1;
    this.pendingRatePercent = 100;
    const active = this.av;
    this.av = null;
    this.state = 'released';
    this.closeLocalFd();
    if (active !== null) {
      active.release().catch(() => {});
    }
  }

  private closeLocalFd(): void {
    const opened = this.openLocalFile;
    this.openLocalFile = null;
    if (opened !== null) {
      try {
        fileIo.closeSync(opened);
      } catch (_err) {
      }
    }
  }

  private openStream(
    generation: number,
    url: string,
    headers: Record<string, string>,
    startAtMs: number,
  ): void {
    const previous = this.av;
    this.av = null;
    this.closeLocalFd();
    if (previous !== null) {
      previous.release().catch(() => {});
    }
    this.generation = generation;
    this.state = 'idle';
    this.pendingStartMs = startAtMs > 0 ? startAtMs : 0;
    this.sentFirstFrame = false;
    this.lastPositionMs = 0;
    this.durationMs = 0;
    this.videoWidth = 0;
    this.selectedTextTrack = -1;

    try {
      media.createAVPlayer().then(
        (player: media.AVPlayer) => {
          if (generation !== this.generation) {
            player.release().catch(() => {});
            return;
          }
          this.av = player;
          this.attachCallbacks(player, generation);
          const headerKeys = Object.keys(headers);
          if (url.startsWith('/') || url.startsWith('file://')) {
            const path = url.startsWith('file://') ? url.substring(7) : url;
            try {
              const local = fileIo.openSync(path, fileIo.OpenMode.READ_ONLY);
              const stat = fileIo.statSync(local.fd);
              this.openLocalFile = local;
              player.fdSrc = { fd: local.fd, offset: 0, length: stat.size };
            } catch (_err) {
              this.emit(generation, errorDriverEvent('decode'));
            }
          } else if (headerKeys.length > 0) {
            try {
              const src = media.createMediaSourceWithUrl(url, headers);
              player.setMediaSource(src).catch(() => {
                this.emit(generation, errorDriverEvent('network'));
              });
            } catch (_err) {
              player.url = url;
            }
          } else {
            player.url = url;
          }
        },
        () => {
          this.emit(generation, errorDriverEvent('decode'));
        },
      );
    } catch (_err) {
      this.emit(generation, errorDriverEvent('decode'));
    }
  }

  private attachCallbacks(player: media.AVPlayer, gen: number): void {
    player.on('stateChange', (newState: string) => {
      if (gen !== this.generation) {
        return;
      }
      this.state = newState;
      hilog.info(DOMAIN, TAG, 'gen=%{public}d state=%{public}s', gen, newState);
      if (newState === 'initialized') {
        if (this.surfaceId.length > 0) {
          try {
            player.surfaceId = this.surfaceId;
          } catch (_err) {
          }
        }
        player.prepare().catch(() => {
          this.emit(gen, errorDriverEvent('decode'));
        });
      } else if (newState === 'prepared') {
        this.readTracks(player, gen);
        if (this.pendingStartMs > 0) {
          player.seek(Math.round(this.pendingStartMs));
          this.pendingStartMs = 0;
        }
        if (this.pendingRatePercent !== 100) {
          try {
            player.setSpeed(this.toPlaybackSpeed(this.pendingRatePercent));
          } catch (_err) {
          }
        }
        player.play().catch(() => {
          this.emit(gen, errorDriverEvent('decode'));
        });
      } else if (newState === 'completed') {
        this.emit(gen, endedDriverEvent());
      } else if (newState === 'error') {
        this.emit(gen, errorDriverEvent('decode'));
      }
    });

    player.on('startRenderFrame', () => {
      if (gen !== this.generation || this.sentFirstFrame) {
        return;
      }
      this.sentFirstFrame = true;
      hilog.info(DOMAIN, TAG, 'gen=%{public}d first_frame', gen);
      this.emit(gen, firstFrameDriverEvent());
    });

    player.on('videoSizeChange', (width: number, _height: number) => {
      if (gen !== this.generation) {
        return;
      }
      this.videoWidth = width;
    });

    player.on('durationUpdate', (duration: number) => {
      if (gen !== this.generation) {
        return;
      }
      if (duration > 0) {
        this.durationMs = duration;
      }
    });

    player.on('timeUpdate', (time: number) => {
      if (gen !== this.generation) {
        return;
      }
      this.lastPositionMs = time;
      if (!this.sentFirstFrame && time > 0) {
        this.sentFirstFrame = true;
        hilog.info(DOMAIN, TAG, 'gen=%{public}d first_frame (via timeUpdate=%{public}d)', gen, time);
        this.emit(gen, firstFrameDriverEvent());
      }
      this.emit(
        gen,
        positionDriverEvent(
          time,
          this.durationMs > 0 ? this.durationMs : undefined,
          this.videoWidth > 0 ? true : undefined,
          this.videoWidth > 0 ? this.videoWidth : undefined,
        ),
      );
    });

    player.on('bufferingUpdate', (infoType: media.BufferingInfoType, _value: number) => {
      if (gen !== this.generation) {
        return;
      }
      if (infoType === media.BufferingInfoType.BUFFERING_START) {
        this.emit(gen, stalledDriverEvent());
      }
    });

    player.on('error', (err) => {
      if (gen !== this.generation) {
        return;
      }
      hilog.error(DOMAIN, TAG, 'gen=%{public}d error=%{public}s', gen, JSON.stringify(err));
      this.emit(gen, errorDriverEvent('decode'));
    });
  }

  private readTracks(player: media.AVPlayer, gen: number): void {
    try {
      player.getTrackDescription().then(
        (descs: Array<media.MediaDescription>) => {
          if (gen !== this.generation) {
            return;
          }
          const audio: Track[] = [];
          const text: Track[] = [];
          for (const desc of descs) {
            const trackType = desc[media.MediaDescriptionKey.MD_KEY_TRACK_TYPE];
            const trackIndex = desc[media.MediaDescriptionKey.MD_KEY_TRACK_INDEX];
            const langRaw = desc[media.MediaDescriptionKey.MD_KEY_LANGUAGE];
            const id = trackIndex !== undefined ? `${trackIndex}` : '';
            const lang = typeof langRaw === 'string' && langRaw.length > 0 ? langRaw : undefined;
            if (trackType === media.MediaType.MEDIA_TYPE_AUD && id.length > 0) {
              audio.push({ id: id, lang: lang, label: lang ?? id });
            } else if (trackType === media.MediaType.MEDIA_TYPE_SUBTITLE && id.length > 0) {
              text.push({ id: id, lang: lang, label: lang ?? id });
            }
          }
          if (audio.length > 0 || text.length > 0) {
            this.emit(gen, tracksDriverEvent(audio, text));
          }
        },
        () => {},
      );
    } catch (_err) {
    }
  }
}
