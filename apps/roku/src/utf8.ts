// UTF-8 for a runtime that may not have `TextEncoder` and `TextDecoder` (decision 86).
//
// The protobuf runtime turns every string field into bytes and back through those two, and throws on
// the first one when they are missing: a Roku without them would decode nothing at all. Whether
// Roku's Hermes has them is not known (two searches on 2026-12-05 found no page that says), so this
// installs a plain implementation through the runtime's own hook, and only when the globals are
// absent. `src/tests/utf8.test.ts` runs it against the native codec on every string of the fixture
// corpus, so the fallback is held to the thing it stands in for.

import { configureTextEncoding } from "../wire/runtime/wire/index.js";

/** A string as UTF-8. A lone surrogate becomes U+FFFD, as the native encoder does. */
export function encodeUtf8(text: string): Uint8Array {
  const out: number[] = [];
  for (let i = 0; i < text.length; i++) {
    let point = text.charCodeAt(i);
    if (point >= 0xd800 && point <= 0xdbff && i + 1 < text.length) {
      const next = text.charCodeAt(i + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        point = 0x10000 + ((point - 0xd800) << 10) + (next - 0xdc00);
        i += 1;
      }
    }
    if (point >= 0xd800 && point <= 0xdfff) point = 0xfffd;
    if (point < 0x80) out.push(point);
    else if (point < 0x800) out.push(0xc0 | (point >> 6), 0x80 | (point & 63));
    else if (point < 0x10000) out.push(0xe0 | (point >> 12), 0x80 | ((point >> 6) & 63), 0x80 | (point & 63));
    else out.push(0xf0 | (point >> 18), 0x80 | ((point >> 12) & 63), 0x80 | ((point >> 6) & 63), 0x80 | (point & 63));
  }
  return Uint8Array.from(out);
}

/**
 * UTF-8 as a string, by the WHATWG decoder's rules: a byte that cannot continue a sequence becomes
 * one U+FFFD and is read again as the start of the next, so the same bytes give the same string as
 * the native decoder.
 */
export function decodeUtf8(bytes: Uint8Array): string {
  let out = "";
  let i = 0;
  while (i < bytes.length) {
    const first = bytes[i] ?? 0;
    i += 1;
    if (first < 0x80) {
      out += String.fromCharCode(first);
      continue;
    }
    let need = 0;
    let point = 0;
    let lower = 0x80;
    let upper = 0xbf;
    if (first >= 0xc2 && first <= 0xdf) {
      need = 1;
      point = first & 0x1f;
    } else if (first >= 0xe0 && first <= 0xef) {
      need = 2;
      point = first & 0x0f;
      if (first === 0xe0) lower = 0xa0;
      if (first === 0xed) upper = 0x9f;
    } else if (first >= 0xf0 && first <= 0xf4) {
      need = 3;
      point = first & 0x07;
      if (first === 0xf0) lower = 0x90;
      if (first === 0xf4) upper = 0x8f;
    } else {
      out += "\ufffd";
      continue;
    }
    let broken = false;
    for (let seen = 0; seen < need; seen++) {
      const next = bytes[i];
      if (next === undefined || next < lower || next > upper) {
        broken = true;
        break;
      }
      lower = 0x80;
      upper = 0xbf;
      point = (point << 6) | (next & 63);
      i += 1;
    }
    if (broken) {
      out += "\ufffd";
      continue;
    }
    if (point >= 0x10000) {
      const reduced = point - 0x10000;
      out += String.fromCharCode(0xd800 + (reduced >> 10), 0xdc00 + (reduced & 0x3ff));
    } else {
      out += String.fromCharCode(point);
    }
  }
  return out;
}

/** What the protobuf runtime is given when the runtime has no native codec. */
export const FALLBACK = {
  encodeUtf8,
  decodeUtf8,
  checkUtf8(text: string): boolean {
    try {
      encodeURIComponent(text);
      return true;
    } catch {
      return false;
    }
  },
};

/** Install the fallback if, and only if, the runtime has no `TextEncoder` or no `TextDecoder`. */
export function ensureUtf8(): void {
  const here = globalThis as { TextEncoder?: unknown; TextDecoder?: unknown };
  if (here.TextEncoder === undefined || here.TextDecoder === undefined) configureTextEncoding(FALLBACK);
}
