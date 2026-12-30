// Pictures adapter using @kit.NetworkKit (`http`) and @kit.ImageKit (`image`).
//
// Rules from adapters/README.md and ports/Ports.ets:
// - `fetch` answers once, and a stopped read answers neither way (and releases any decoded PixelMap).
// - Decoding uses async `createPixelMap` off the UI thread, never `createPixelMapSync`.
// - Caches encoded bytes (`ArrayBuffer`), never shared `PixelMap` instances, so every `Art` node
//   owns and releases its own `PixelMap` safely.
import { http } from '@kit.NetworkKit';
import { image } from '@kit.ImageKit';
import { Picture, Pictures, Stop, Want } from '../ports/Ports';

const CACHE_CAP = 128;
const CACHE_MAX_BYTES = 24 * 1024 * 1024;
const FETCH_TIMEOUT_MS = 15000;

interface DownloadWaiter {
  handle: CancelHandle;
  done: (buf: ArrayBuffer | null, reason: string) => void;
}

class PendingDownload {
  readonly waiters: DownloadWaiter[] = [];
  req: http.HttpRequest | null = null;
  finished: boolean = false;
}

class CancelHandle implements Stop {
  cancelled: boolean = false;
  private onStop: (() => void) | null = null;

  bind(onStop: () => void): void {
    this.onStop = onStop;
    if (this.cancelled) {
      const fn = this.onStop;
      this.onStop = null;
      fn();
    }
  }

  detach(): void {
    this.onStop = null;
  }

  stop(): void {
    if (this.cancelled) {
      return;
    }
    this.cancelled = true;
    const fn = this.onStop;
    this.onStop = null;
    if (fn !== null) {
      fn();
    }
  }
}

export class ImagePictures implements Pictures {
  private readonly cache: Map<string, ArrayBuffer> = new Map();
  private readonly inFlight: Map<string, PendingDownload> = new Map();
  private cacheBytes: number = 0;

  fetch(want: Want, done: (picture: Picture) => void): Stop {
    const handle = new CancelHandle();
    const url = want.url.trim();
    if (url.length === 0) {
      done({ kind: 'unpainted', reason: 'empty url' });
      return handle;
    }

    const cached = this.touch(url);
    if (cached !== undefined) {
      this.decode(cached, want, handle, done);
      return handle;
    }

    this.download(url, handle, (buf: ArrayBuffer | null, reason: string) => {
      if (handle.cancelled) {
        return;
      }
      if (buf === null) {
        done({ kind: 'unpainted', reason: reason });
        return;
      }
      this.decode(buf, want, handle, done);
    });
    return handle;
  }

  warm(want: Want, done?: () => void): void {
    const url = want.url.trim();
    if (url.length === 0 || this.touch(url) !== undefined) {
      if (done !== undefined) {
        done();
      }
      return;
    }
    const handle = new CancelHandle();
    this.download(url, handle, (_buf: ArrayBuffer | null) => {
      if (done !== undefined) {
        done();
      }
    });
  }

  private touch(url: string): ArrayBuffer | undefined {
    const cached = this.cache.get(url);
    if (cached !== undefined) {
      this.cache.delete(url);
      this.cache.set(url, cached);
    }
    return cached;
  }

  private remember(url: string, buf: ArrayBuffer): void {
    const existing = this.cache.get(url);
    if (existing !== undefined) {
      this.cacheBytes -= existing.byteLength;
      this.cache.delete(url);
    }
    if (buf.byteLength > CACHE_MAX_BYTES) {
      return;
    }
    while (
      this.cache.size >= CACHE_CAP ||
      (this.cacheBytes + buf.byteLength > CACHE_MAX_BYTES && this.cache.size > 0)
    ) {
      const oldest = this.cache.keys().next();
      if (oldest.done) {
        break;
      }
      const evicted = this.cache.get(oldest.value);
      if (evicted !== undefined) {
        this.cacheBytes -= evicted.byteLength;
      }
      this.cache.delete(oldest.value);
    }
    this.cache.set(url, buf);
    this.cacheBytes += buf.byteLength;
  }

  private download(
    url: string,
    handle: CancelHandle,
    done: (buf: ArrayBuffer | null, reason: string) => void,
  ): void {
    let pending = this.inFlight.get(url);
    const waiter: DownloadWaiter = { handle: handle, done: done };
    if (pending !== undefined) {
      pending.waiters.push(waiter);
      handle.bind(() => this.cancelWaiter(url, pending!, waiter));
      return;
    }

    pending = new PendingDownload();
    pending.waiters.push(waiter);
    this.inFlight.set(url, pending);
    handle.bind(() => this.cancelWaiter(url, pending!, waiter));

    const req = http.createHttp();
    pending.req = req;
    const options: http.HttpRequestOptions = {
      method: http.RequestMethod.GET,
      connectTimeout: FETCH_TIMEOUT_MS,
      readTimeout: FETCH_TIMEOUT_MS,
      expectDataType: http.HttpDataType.ARRAY_BUFFER,
    };
    const activePending = pending;
    req.request(url, options, (err, data) => {
      activePending.finished = true;
      activePending.req = null;
      if (this.inFlight.get(url) === activePending) {
        this.inFlight.delete(url);
      }
      try {
        req.destroy();
      } catch (_ignored) {
      }
      let resultBuf: ArrayBuffer | null = null;
      let reason = '';
      if (err || data.responseCode < 200 || data.responseCode > 299) {
        reason = err ? 'network error' : `http ${data.responseCode}`;
      } else if (data.result instanceof ArrayBuffer && data.result.byteLength > 0) {
        resultBuf = data.result;
        this.remember(url, resultBuf);
      } else {
        reason = 'empty body';
      }
      const listeners = activePending.waiters.slice();
      activePending.waiters.length = 0;
      for (let i = 0; i < listeners.length; i++) {
        const w = listeners[i];
        w.handle.detach();
        if (!w.handle.cancelled) {
          w.done(resultBuf, reason);
        }
      }
    });
  }

  private cancelWaiter(url: string, pending: PendingDownload, waiter: DownloadWaiter): void {
    const idx = pending.waiters.indexOf(waiter);
    if (idx >= 0) {
      pending.waiters.splice(idx, 1);
    }
    if (pending.waiters.length === 0 && !pending.finished) {
      if (this.inFlight.get(url) === pending) {
        this.inFlight.delete(url);
      }
      const req = pending.req;
      pending.req = null;
      if (req !== null) {
        try {
          req.destroy();
        } catch (_ignored) {
        }
      }
    }
  }

  private decode(
    buf: ArrayBuffer,
    want: Want,
    handle: CancelHandle,
    done: (picture: Picture) => void,
  ): void {
    let source: image.ImageSource | null = null;
    try {
      source = image.createImageSource(buf);
    } catch (_err) {
      if (!handle.cancelled) {
        done({ kind: 'unpainted', reason: 'decode source failed' });
      }
      return;
    }

    const opts: image.DecodingOptions = {};
    if (want.wide !== undefined && want.high !== undefined && want.wide > 0 && want.high > 0) {
      opts.desiredSize = {
        width: Math.max(1, Math.round(want.wide)),
        height: Math.max(1, Math.round(want.high)),
      };
    }
    if (want.pixels === true) {
      opts.editable = true;
    }

    const ownedSource = source;
    ownedSource.createPixelMap(opts).then(
      (pixelMap: image.PixelMap) => {
        if (handle.cancelled) {
          ownedSource.release().catch(() => {});
          pixelMap.release().catch(() => {});
          return;
        }
        if (want.pixels === true) {
          const sampleOpts: image.DecodingOptions = {
            editable: true,
            desiredSize: { width: 32, height: 18 },
            desiredPixelFormat: image.PixelMapFormat.RGBA_8888,
          };
          ownedSource.createPixelMap(sampleOpts).then(
            (small: image.PixelMap) => {
              ownedSource.release().catch(() => {});
              const raw = new ArrayBuffer(32 * 18 * 4);
              small.readPixelsToBuffer(raw).then(
                () => {
                  small.release().catch(() => {});
                  if (handle.cancelled) {
                    pixelMap.release().catch(() => {});
                    return;
                  }
                  done({ kind: 'painted', picture: pixelMap, pixels: new Uint8Array(raw) });
                },
                () => {
                  small.release().catch(() => {});
                  if (!handle.cancelled) {
                    done({ kind: 'painted', picture: pixelMap });
                  } else {
                    pixelMap.release().catch(() => {});
                  }
                },
              );
            },
            () => {
              ownedSource.release().catch(() => {});
              if (!handle.cancelled) {
                done({ kind: 'painted', picture: pixelMap });
              } else {
                pixelMap.release().catch(() => {});
              }
            },
          );
          return;
        }
        ownedSource.release().catch(() => {});
        done({ kind: 'painted', picture: pixelMap });
      },
      () => {
        ownedSource.release().catch(() => {});
        if (!handle.cancelled) {
          done({ kind: 'unpainted', reason: 'decode failed' });
        }
      },
    );
  }
}
