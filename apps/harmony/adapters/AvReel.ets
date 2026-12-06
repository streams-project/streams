// Brand/ambient reel adapter backed by a secondary @kit.MediaKit (`AVPlayer`), released whenever
// the title player wants the hardware decoder.
import { media } from '@kit.MediaKit';
import { Reel } from '../ports/Ports';

class ReelClip {
  av: media.AVPlayer | null = null;
  state: string = 'idle';
  wantedPlay: boolean = false;
  released: boolean = false;
  readonly loop: boolean;

  constructor(loop: boolean) {
    this.loop = loop;
  }
}

export class AvReel implements Reel {
  private readonly clips: Set<ReelClip> = new Set();
  private held: boolean = false;

  picture(
    _context: Object,
    url: string,
    loop: boolean,
    ready: () => void,
    ended: () => void,
  ): Object {
    const clip = new ReelClip(loop);
    this.clips.add(clip);
    try {
      media.createAVPlayer().then(
        (player: media.AVPlayer) => {
          if (clip.released) {
            player.release().catch(() => {});
            return;
          }
          clip.av = player;
          player.on('stateChange', (newState: string) => {
            clip.state = newState;
            if (newState === 'initialized') {
              player.prepare().catch(() => ended());
            } else if (newState === 'prepared') {
              player.loop = clip.loop;
              ready();
              if (clip.wantedPlay && !this.held) {
                player.play().catch(() => {});
              }
            } else if (newState === 'completed' && !clip.loop) {
              ended();
            } else if (newState === 'error') {
              ended();
            }
          });
          player.on('error', () => ended());
          player.url = url;
        },
        () => ended(),
      );
    } catch (_err) {
      ended();
    }
    return clip;
  }

  play(picture: Object, on: boolean): void {
    if (!(picture instanceof ReelClip) || picture.released) {
      return;
    }
    picture.wantedPlay = on;
    if (picture.av === null) {
      return;
    }
    if (on && !this.held) {
      if (picture.state === 'prepared' || picture.state === 'paused' || picture.state === 'completed') {
        picture.av.play().catch(() => {});
      }
    } else if (picture.state === 'playing') {
      picture.av.pause().catch(() => {});
    }
  }

  release(picture: Object): void {
    if (!(picture instanceof ReelClip)) {
      return;
    }
    picture.released = true;
    this.clips.delete(picture);
    const active = picture.av;
    picture.av = null;
    if (active !== null) {
      active.release().catch(() => {});
    }
  }

  hold(still: boolean): void {
    this.held = still;
    this.clips.forEach((clip: ReelClip) => {
      if (clip.av === null || clip.released) {
        return;
      }
      if (still) {
        if (clip.state === 'playing') {
          clip.av.pause().catch(() => {});
        }
      } else if (clip.wantedPlay) {
        if (clip.state === 'prepared' || clip.state === 'paused' || clip.state === 'completed') {
          clip.av.play().catch(() => {});
        }
      }
    });
  }
}
