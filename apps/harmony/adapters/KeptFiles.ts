// Kept downloaded media files and validation rules for the HarmonyOS Downloads adapter.
//
// Pure TypeScript with an injected `FileAccess` interface so every rule (HTTPS-only, 64-hex
// lowercase SHA-256, 8 GiB file cap, 20 GiB total cap, 200 MiB device free floor, 30-day stale
// cleanup, expiry enforcement, renewal without re-downloading, and tamper detection on ready)
// is directly unit-tested outside HarmonyOS as well as wired to `@kit.CoreFileKit` on device.
import { TransferFile, TransferState } from '../contract/contract';

/** What is known of one download from the transfer order it came with. */
export interface KeptOrder {
  key: string;
  url: string;
  bytes: number;
  sha256: string;
  expiresAtMs: number;
  wifiOnly: boolean;
}

export interface DiskRoom {
  free: number;
  total: number;
}

export interface FileStat {
  size: number;
  mtimeMs: number;
}

/** Narrow filesystem + hash surface implemented by Harmony `@kit.CoreFileKit` or Node `fs` in tests. */
export interface FileAccess {
  ensureDir(dir: string): void;
  exists(path: string): boolean;
  stat(path: string): FileStat | null;
  readText(path: string): string | null;
  writeText(path: string, text: string): boolean;
  remove(path: string): void;
  move(fromPath: string, toPath: string): boolean;
  list(dir: string): string[];
  sha256File(path: string): Promise<string | null>;
  room(dir: string): Promise<DiskRoom>;
}

export const MAX_FILE_BYTES: number = 8 * 1024 * 1024 * 1024;
export const MAX_ALL_BYTES: number = 20 * 1024 * 1024 * 1024;
export const KEEP_FREE_BYTES: number = 200 * 1024 * 1024;
export const STALE_MS: number = 30 * 24 * 60 * 60 * 1000;

export function makeOrder(key: string, file: TransferFile): KeptOrder {
  return {
    key,
    url: file.url,
    bytes: file.total_bytes,
    sha256: file.sha256,
    expiresAtMs: file.expires_at_ms,
    wifiOnly: file.wifi_only === true,
  };
}

export function sameOrderFile(a: KeptOrder, b: KeptOrder): boolean {
  return a.sha256 === b.sha256 && a.bytes === b.bytes;
}

/** Strict 64-character lowercase hexadecimal SHA-256 check (no regex literal for ArkTS safety). */
export function isLowerHexSha256(value: string): boolean {
  if (value.length !== 64) {
    return false;
  }
  for (let i = 0; i < 64; i++) {
    const c = value.charCodeAt(i);
    const digit = c >= 0x30 && c <= 0x39;
    const lowerHex = c >= 0x61 && c <= 0x66;
    if (!digit && !lowerHex) {
      return false;
    }
  }
  return true;
}

/** True only for an `https://` URL with a non-empty host and no embedded `user[:pass]@` userinfo. */
export function isSafeHttpsUrl(raw: string): boolean {
  if (raw.length < 9) {
    return false;
  }
  const scheme = raw.substring(0, 8).toLowerCase();
  if (scheme !== 'https://') {
    return false;
  }
  const rest = raw.substring(8);
  const slash = rest.indexOf('/');
  const query = rest.indexOf('?');
  const hash = rest.indexOf('#');
  let authEnd = rest.length;
  if (slash >= 0 && slash < authEnd) authEnd = slash;
  if (query >= 0 && query < authEnd) authEnd = query;
  if (hash >= 0 && hash < authEnd) authEnd = hash;
  const authority = rest.substring(0, authEnd);
  if (authority.length === 0 || authority.indexOf('@') >= 0) {
    return false;
  }
  return true;
}

// Standard FIPS 180-4 SHA-256 over UTF-8 bytes for deterministic safe filenames from arbitrary keys.
const K: ReadonlyArray<number> = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

function rotr(x: number, n: number): number {
  return (x >>> n) | (x << (32 - n));
}

function utf8Bytes(text: string): Uint8Array {
  const out: number[] = [];
  for (let i = 0; i < text.length; i++) {
    let cp = text.charCodeAt(i);
    if (cp >= 0xd800 && cp <= 0xdbff && i + 1 < text.length) {
      const next = text.charCodeAt(i + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        cp = ((cp - 0xd800) << 10) + (next - 0xdc00) + 0x10000;
        i++;
      }
    }
    if (cp < 0x80) {
      out.push(cp);
    } else if (cp < 0x800) {
      out.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
    } else if (cp < 0x10000) {
      out.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
    } else {
      out.push(
        0xf0 | (cp >> 18),
        0x80 | ((cp >> 12) & 0x3f),
        0x80 | ((cp >> 6) & 0x3f),
        0x80 | (cp & 0x3f),
      );
    }
  }
  return new Uint8Array(out);
}

export function sha256Bytes(bytes: Uint8Array): string {
  const bitLenHi = Math.floor((bytes.length * 8) / 0x100000000);
  const bitLenLo = (bytes.length * 8) >>> 0;
  const paddedLen = Math.ceil((bytes.length + 9) / 64) * 64;
  const msg = new Uint8Array(paddedLen);
  msg.set(bytes);
  msg[bytes.length] = 0x80;
  const view = new DataView(msg.buffer);
  view.setUint32(paddedLen - 8, bitLenHi, false);
  view.setUint32(paddedLen - 4, bitLenLo, false);

  let h0 = 0x6a09e667;
  let h1 = 0xbb67ae85;
  let h2 = 0x3c6ef372;
  let h3 = 0xa54ff53a;
  let h4 = 0x510e527f;
  let h5 = 0x9b05688c;
  let h6 = 0x1f83d9ab;
  let h7 = 0x5be0cd19;

  const w = new Uint32Array(64);
  for (let off = 0; off < paddedLen; off += 64) {
    for (let i = 0; i < 16; i++) {
      w[i] = view.getUint32(off + i * 4, false);
    }
    for (let i = 16; i < 64; i++) {
      const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
      const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0;
    let b = h1;
    let c = h2;
    let d = h3;
    let e = h4;
    let f = h5;
    let g = h6;
    let h = h7;
    for (let i = 0; i < 64; i++) {
      const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + K[i] + w[i]) >>> 0;
      const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g;
      g = f;
      f = e;
      e = (d + t1) >>> 0;
      d = c;
      c = b;
      b = a;
      a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0;
    h1 = (h1 + b) >>> 0;
    h2 = (h2 + c) >>> 0;
    h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0;
    h5 = (h5 + f) >>> 0;
    h6 = (h6 + g) >>> 0;
    h7 = (h7 + h) >>> 0;
  }
  const hs = [h0, h1, h2, h3, h4, h5, h6, h7];
  let hex = '';
  for (const val of hs) {
    hex += val.toString(16).padStart(8, '0');
  }
  return hex;
}

export function sha256String(text: string): string {
  return sha256Bytes(utf8Bytes(text));
}

export class KeptFiles {
  readonly folder: string;
  private readonly fs: FileAccess;
  private readonly now: () => number;
  private readonly checked: Map<string, string> = new Map();

  constructor(folder: string, fs: FileAccess, now: () => number = () => Date.now()) {
    this.folder = folder.endsWith('/') ? folder.substring(0, folder.length - 1) : folder;
    this.fs = fs;
    this.now = now;
    this.fs.ensureDir(this.folder);
  }

  private at(key: string, ext: string): string {
    return `${this.folder}/${sha256String(key)}.${ext}`;
  }

  landing(key: string): string {
    return this.at(key, 'part');
  }

  began(order: KeptOrder): void {
    this.writeOrder(order, 'order');
  }

  order(key: string): KeptOrder | null {
    return this.readOrder(this.at(key, 'order'));
  }

  /** Whether an order is refused before any bytes move: `null` when allowed. */
  async refusal(order: KeptOrder, others: KeptOrder[] = []): Promise<TransferState | null> {
    if (order.bytes <= 0 || !isLowerHexSha256(order.sha256) || !isSafeHttpsUrl(order.url)) {
      return 'failed';
    }
    if (this.now() >= order.expiresAtMs) {
      return 'stale';
    }
    let need = order.bytes;
    for (const other of others) {
      need += other.bytes;
    }
    const disk = await this.fs.room(this.folder);
    if (
      order.bytes > MAX_FILE_BYTES
      || this.used() + need > MAX_ALL_BYTES
      || need > disk.free - KEEP_FREE_BYTES
    ) {
      return 'no_room';
    }
    return null;
  }

  /** Renews an already-verified whole file's expiry without network transfer. */
  async renew(order: KeptOrder, current: () => boolean = () => true): Promise<boolean> {
    if (this.now() >= order.expiresAtMs) {
      return false;
    }
    const held = this.kept(order.key);
    if (held === null || !sameOrderFile(held, order)) {
      return false;
    }
    if (!(await this.whole(held))) {
      return false;
    }
    return current() && this.writeOrder(order, 'meta');
  }

  /** Accepts a downloaded part file only after size and SHA-256 match the order. */
  async take(camePath: string, order: KeptOrder): Promise<TransferState> {
    const info = this.fs.stat(camePath);
    const digest = info !== null && info.size === order.bytes ? await this.fs.sha256File(camePath) : null;
    if (info === null || info.size !== order.bytes || digest === null || digest.toLowerCase() !== order.sha256) {
      this.fs.remove(camePath);
      return 'failed';
    }
    if (this.now() >= order.expiresAtMs) {
      this.fs.remove(camePath);
      return 'stale';
    }
    const metaPath = this.at(order.key, 'meta');
    const mp4Path = this.at(order.key, 'mp4');
    // Remove old metadata first so a crash can never pair old metadata with new bytes.
    this.fs.remove(metaPath);
    this.fs.remove(mp4Path);
    if (!this.fs.move(camePath, mp4Path)) {
      const disk = await this.fs.room(this.folder);
      return disk.free < KEEP_FREE_BYTES ? 'no_room' : 'failed';
    }
    if (!this.writeOrder(order, 'meta')) {
      return 'failed';
    }
    this.checked.set(order.key, this.stamp(mp4Path));
    this.fs.remove(this.at(order.key, 'order'));
    return 'done';
  }

  /** Returns the local file path if present, unexpired, and untampered; else null. */
  async ready(key: string): Promise<string | null> {
    const held = this.kept(key);
    if (held === null || held.expiresAtMs <= this.now()) {
      return null;
    }
    if (!(await this.whole(held))) {
      this.forget(key, ['mp4', 'meta']);
      return null;
    }
    return this.at(key, 'mp4');
  }

  remove(key: string): void {
    this.checked.delete(key);
    this.forget(key, ['mp4', 'meta', 'order', 'part']);
  }

  /** Returns all intact whole files, purging any older than 30 days past expiry or wrong-sized. */
  wholes(): KeptOrder[] {
    const kept: KeptOrder[] = [];
    const names = this.fs.list(this.folder);
    for (const name of names) {
      if (!name.endsWith('.meta')) {
        continue;
      }
      const held = this.readOrder(`${this.folder}/${name}`);
      if (held === null) {
        continue;
      }
      const info = this.fs.stat(this.at(held.key, 'mp4'));
      if (held.expiresAtMs + STALE_MS > this.now() && info !== null && info.size === held.bytes) {
        kept.push(held);
      } else {
        this.forget(held.key, ['mp4', 'meta']);
      }
    }
    return kept;
  }

  used(): number {
    let total = 0;
    const names = this.fs.list(this.folder);
    for (const name of names) {
      const info = this.fs.stat(`${this.folder}/${name}`);
      if (info !== null && info.size > 0) {
        total += info.size;
      }
    }
    return total;
  }

  /** `moving` is what the system says it has brought so far. It lands in this folder, so it is not added to the file it is in. */
  async storage(moving: number): Promise<{ used: number; free: number; total: number }> {
    const disk = await this.fs.room(this.folder);
    let landing = 0;
    for (const name of this.fs.list(this.folder)) {
      if (name.endsWith('.part')) {
        landing += this.fs.stat(`${this.folder}/${name}`)?.size ?? 0;
      }
    }
    return {
      used: this.used() - landing + Math.max(landing, moving),
      free: Math.max(0, disk.free),
      total: Math.max(0, disk.total),
    };
  }

  private forget(key: string, exts: string[]): void {
    for (const ext of exts) {
      this.fs.remove(this.at(key, ext));
    }
  }

  private kept(key: string): KeptOrder | null {
    const held = this.readOrder(this.at(key, 'meta'));
    return held !== null && held.key === key ? held : null;
  }

  private async whole(held: KeptOrder): Promise<boolean> {
    const mp4Path = this.at(held.key, 'mp4');
    const info = this.fs.stat(mp4Path);
    if (info === null || info.size !== held.bytes) {
      return false;
    }
    const mark = this.stamp(mp4Path);
    if (this.checked.get(held.key) === mark) {
      return true;
    }
    const digest = await this.fs.sha256File(mp4Path);
    if (digest === null || digest.toLowerCase() !== held.sha256) {
      return false;
    }
    this.checked.set(held.key, mark);
    return true;
  }

  private stamp(path: string): string {
    const info = this.fs.stat(path);
    return info === null ? '' : `${info.size} ${info.mtimeMs}`;
  }

  private readOrder(path: string): KeptOrder | null {
    const raw = this.fs.readText(path);
    if (raw === null) {
      return null;
    }
    try {
      const obj = JSON.parse(raw) as Partial<KeptOrder>;
      if (
        typeof obj.key === 'string'
        && typeof obj.url === 'string'
        && typeof obj.bytes === 'number'
        && typeof obj.sha256 === 'string'
        && typeof obj.expiresAtMs === 'number'
      ) {
        return {
          key: obj.key,
          url: obj.url,
          bytes: obj.bytes,
          sha256: obj.sha256,
          expiresAtMs: obj.expiresAtMs,
          wifiOnly: obj.wifiOnly === true,
        };
      }
      return null;
    } catch {
      return null;
    }
  }

  private writeOrder(order: KeptOrder, ext: string): boolean {
    try {
      return this.fs.writeText(this.at(order.key, ext), JSON.stringify(order));
    } catch {
      return false;
    }
  }
}
