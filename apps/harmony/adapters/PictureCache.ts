// Reference-counted LRU cache of decoded pictures with a fixed byte budget and low-memory trim.
// Keeps decoded pictures alive while any viewer holds a lease (`refs > 0`), retains idle pictures
// for returning rows up to `maxBytes`, and releases idle pictures oldest-first or under memory pressure.

/** Compute a stable cache key matching decode box dimensions. */
export function pictureKey(url: string, wide: number, high: number): string {
  const w = wide > 0 ? Math.max(1, Math.round(wide)) : 0;
  const h = high > 0 ? Math.max(1, Math.round(high)) : 0;
  return url.trim() + '|' + w.toString() + 'x' + h.toString();
}

/** One active lease on a decoded picture; calling `release` is idempotent. */
export interface DecodedLease<T> {
  readonly picture: T;
  readonly pixels?: Uint8Array;
  readonly release: () => void;
}

interface CacheEntry<T> {
  readonly key: string;
  readonly picture: T;
  readonly bytes: number;
  readonly pixels?: Uint8Array;
  refs: number;
  inMap: boolean;
}

/** Default decoded PixelMap memory ceiling (48 MiB). */
export const DECODED_CACHE_MAX_BYTES: number = 48 * 1024 * 1024;

export class PictureCache<T> {
  private readonly maxBytes: number;
  private readonly onRelease: (picture: T) => void;
  private readonly map: Map<string, CacheEntry<T>> = new Map();
  private readonly detached: Set<CacheEntry<T>> = new Set();
  private totalBytes: number = 0;

  constructor(maxBytes: number = DECODED_CACHE_MAX_BYTES, onRelease: (picture: T) => void = (): void => {}) {
    this.maxBytes = maxBytes;
    this.onRelease = onRelease;
  }

  entryCount(): number {
    return this.map.size;
  }

  byteCount(): number {
    return this.totalBytes;
  }

  refsOf(key: string): number {
    const entry = this.map.get(key);
    return entry !== undefined ? entry.refs : 0;
  }

  /** Acquire a live lease for an already-decoded entry, or null if absent (or missing required tint pixels). */
  acquire(key: string, needPixels: boolean): DecodedLease<T> | null {
    const entry = this.map.get(key);
    if (entry === undefined) {
      return null;
    }
    if (needPixels && entry.pixels === undefined) {
      return null;
    }
    this.map.delete(key);
    this.map.set(key, entry);
    entry.refs += 1;
    return this.leaseFor(entry);
  }

  /**
   * Insert a freshly decoded picture under `key` and hand out one lease (`refs = 1`).
   * Idle entries are evicted oldest-first to stay within `maxBytes`; shown entries (`refs > 0`) are never freed.
   */
  insertAndAcquire(key: string, picture: T, bytes: number, pixels?: Uint8Array): DecodedLease<T> {
    return this.insertAndAcquireMany(key, picture, bytes, pixels, 1)[0];
  }

  /** Insert once and hand out `leaseCount` independent one-shot leases (coalescing concurrent viewers). */
  insertAndAcquireMany(
    key: string,
    picture: T,
    bytes: number,
    pixels: Uint8Array | undefined,
    leaseCount: number,
  ): Array<DecodedLease<T>> {
    const existing = this.map.get(key);
    if (existing !== undefined) {
      this.map.delete(key);
      this.totalBytes -= existing.bytes;
      existing.inMap = false;
      if (existing.refs === 0) {
        this.onRelease(existing.picture);
      } else {
        this.detached.add(existing);
      }
    }

    const count = leaseCount > 0 ? leaseCount : 1;
    const safeBytes = bytes > 0 ? bytes : 1;
    const entry: CacheEntry<T> = {
      key: key,
      picture: picture,
      bytes: safeBytes,
      pixels: pixels,
      refs: count,
      inMap: false,
    };

    if (this.maxBytes > 0 && safeBytes <= this.maxBytes) {
      const target = this.maxBytes - safeBytes;
      this.trimTo(target >= 0 ? target : 0);
      this.map.set(key, entry);
      entry.inMap = true;
      this.totalBytes += safeBytes;
    } else {
      this.detached.add(entry);
    }

    const leases: Array<DecodedLease<T>> = [];
    for (let i = 0; i < count; i++) {
      leases.push(this.leaseFor(entry));
    }
    return leases;
  }

  /** React to system memory pressure levels (0 = moderate, >= 1 = low/critical) without freeing shown pictures. */
  onMemoryLevel(level: number): void {
    if (level <= 0) {
      this.trimTo(Math.floor(this.maxBytes / 2));
      return;
    }
    this.trimTo(0);
  }

  /** Free oldest idle (`refs === 0`) entries until cached bytes do not exceed `limitBytes`. */
  trimTo(limitBytes: number): void {
    if (this.totalBytes <= limitBytes) {
      return;
    }
    const keys: string[] = [];
    this.map.forEach((_val: CacheEntry<T>, key: string) => {
      keys.push(key);
    });
    for (let i = 0; i < keys.length && this.totalBytes > limitBytes; i++) {
      const key = keys[i];
      const entry = this.map.get(key);
      if (entry === undefined || entry.refs > 0) {
        continue;
      }
      this.map.delete(key);
      this.totalBytes -= entry.bytes;
      entry.inMap = false;
      this.onRelease(entry.picture);
    }
  }

  private leaseFor(entry: CacheEntry<T>): DecodedLease<T> {
    let released = false;
    return {
      picture: entry.picture,
      pixels: entry.pixels,
      release: (): void => {
        if (released) {
          return;
        }
        released = true;
        entry.refs -= 1;
        if (entry.refs <= 0) {
          entry.refs = 0;
          if (!entry.inMap) {
            this.detached.delete(entry);
            this.onRelease(entry.picture);
          } else if (this.totalBytes > this.maxBytes) {
            this.trimTo(this.maxBytes);
          }
        }
      },
    };
  }
}
