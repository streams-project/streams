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

const CACHE_CAP = 32;
const FETCH_TIMEOUT_MS = 15000;

class CancelHandle implements Stop {
  cancelled: boolean = false;
  private req: http.HttpRequest | null = null;

  attach(req: http.HttpRequest): void {
    this.req = req;
    if (this.cancelled) {
      this.destroyReq();
    }
  }

  detach(): void {
    this.req = null;
  }

  stop(): void {
    if (this.cancelled) {
      return;
    }
    this.cancelled = true;
    this.destroyReq();
  }

  private destroyReq(): void {
    const active = this.req;
    this.req = null;
    if (active !== null) {
      try {
        active.destroy();
      } catch (_ignored) {
      }
    }
  }
}

export class ImagePictures implements Pictures {
  private readonly cache: Map<string, ArrayBuffer> = new Map();

  fetch(want: Want, done: (picture: Picture) => void): Stop {
    const handle = new CancelHandle();
    const url = want.url.trim();
    if (url.length === 0) {
      done({ kind: 'unpainted', reason: 'empty url' });
      return handle;
    }

    const cached = this.cache.get(url);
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
      this.remember(url, buf);
      this.decode(buf, want, handle, done);
    });
    return handle;
  }

  warm(want: Want, done?: () => void): void {
    const url = want.url.trim();
    if (url.length === 0 || this.cache.has(url)) {
      if (done !== undefined) {
        done();
      }
      return;
    }
    const handle = new CancelHandle();
    this.download(url, handle, (buf: ArrayBuffer | null) => {
      if (buf !== null) {
        this.remember(url, buf);
      }
      if (done !== undefined) {
        done();
      }
    });
  }

  private remember(url: string, buf: ArrayBuffer): void {
    if (this.cache.has(url)) {
      this.cache.delete(url);
    } else if (this.cache.size >= CACHE_CAP) {
      const oldest = this.cache.keys().next();
      if (!oldest.done) {
        this.cache.delete(oldest.value);
      }
    }
    this.cache.set(url, buf);
  }

  private download(
    url: string,
    handle: CancelHandle,
    done: (buf: ArrayBuffer | null, reason: string) => void,
  ): void {
    const req = http.createHttp();
    handle.attach(req);
    const options: http.HttpRequestOptions = {
      method: http.RequestMethod.GET,
      connectTimeout: FETCH_TIMEOUT_MS,
      readTimeout: FETCH_TIMEOUT_MS,
      expectDataType: http.HttpDataType.ARRAY_BUFFER,
    };
    req.request(url, options, (err, data) => {
      handle.detach();
      try {
        req.destroy();
      } catch (_ignored) {
      }
      if (handle.cancelled) {
        return;
      }
      if (err || data.responseCode < 200 || data.responseCode > 299) {
        done(null, err ? 'network error' : `http ${data.responseCode}`);
        return;
      }
      if (data.result instanceof ArrayBuffer && data.result.byteLength > 0) {
        done(data.result, '');
        return;
      }
      done(null, 'empty body');
    });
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
