// Pure-TypeScript binary protobuf encoder and decoder for `contract.v1`.
//
// Zero external dependencies, ES2017 compatible, no `BigInt` or `TextEncoder`/`TextDecoder`
// assumption. Driven by `wire_tables.ts` (generated from `contract.descriptor.binpb`).
//
// In runtime mode (`bytesAsText = false`), `bytes` fields (`Effect.http.body`,
// `Event.http_done.body`, `Effect.store.value`, `Effect.secret.value`, `Action.request.body`,
// `ScreenBody.body`) stay raw `ArrayBuffer` values so binary protobuf payloads cross untouched.

import {
  CLOSED,
  ENUMS,
  EXPLICIT,
  FieldSpec,
  LOST,
  MAP,
  MESSAGES,
  ONEOF,
  OPTIONAL,
  REPEATED,
  REQUIRED,
} from './wire_tables';

export class WireRefused extends Error {}

const ONEOF_TAG: Record<string, string> = {
  'contract.v1.Command': 'command',
  'contract.v1.Change': 'change',
  'contract.v1.Action': 'action',
  'contract.v1.Event': 'type',
  'contract.v1.Effect': 'kind',
  'contract.v1.DriverCommand': 'op',
  'contract.v1.DriverEvent': 'kind',
};

const CONST_TYPE: Record<string, string> = {
  'contract.v1.CoreConfig': 'core_config',
  'contract.v1.CoreIn': 'core_in',
  'contract.v1.CoreOut': 'core_out',
};

const DEFAULTS: Record<string, Record<string, unknown>> = {
  'contract.v1.Features': { accounts_required: true },
  'contract.v1.Strings': { dir: 'ltr' },
  'contract.v1.Language': { dir: 'ltr' },
};

const MAX_TITLE_ID = 2147483647;
const MAX_SAFE = 9007199254740991;

// --- Pure-JS UTF-8 (WHATWG replacement on malformed sequences) -----------------------------------

export function utf8Encode(text: string): Uint8Array {
  const out: number[] = [];
  for (let i = 0; i < text.length; i++) {
    let cp = text.charCodeAt(i);
    if (cp >= 0xd800 && cp <= 0xdbff) {
      if (i + 1 < text.length) {
        const next = text.charCodeAt(i + 1);
        if (next >= 0xdc00 && next <= 0xdfff) {
          cp = 0x10000 + ((cp - 0xd800) << 10) + (next - 0xdc00);
          i++;
        } else {
          cp = 0xfffd;
        }
      } else {
        cp = 0xfffd;
      }
    } else if (cp >= 0xdc00 && cp <= 0xdfff) {
      cp = 0xfffd;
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

export function utf8Decode(bytes: Uint8Array): string {
  let out = '';
  let i = 0;
  const n = bytes.length;
  while (i < n) {
    const b0 = bytes[i];
    if (b0 < 0x80) {
      out += String.fromCharCode(b0);
      i++;
    } else if (b0 >= 0xc2 && b0 <= 0xdf) {
      if (i + 1 < n && (bytes[i + 1] & 0xc0) === 0x80) {
        out += String.fromCharCode(((b0 & 0x1f) << 6) | (bytes[i + 1] & 0x3f));
        i += 2;
      } else {
        out += '\ufffd';
        i++;
      }
    } else if (b0 >= 0xe0 && b0 <= 0xef) {
      if (i + 2 < n && (bytes[i + 1] & 0xc0) === 0x80 && (bytes[i + 2] & 0xc0) === 0x80) {
        const b1 = bytes[i + 1];
        const b2 = bytes[i + 2];
        const valid =
          (b0 === 0xe0 ? b1 >= 0xa0 : true) &&
          (b0 === 0xed ? b1 <= 0x9f : true);
        if (valid) {
          out += String.fromCharCode(((b0 & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f));
          i += 3;
          continue;
        }
      }
      out += '\ufffd';
      i++;
    } else if (b0 >= 0xf0 && b0 <= 0xf4) {
      if (
        i + 3 < n &&
        (bytes[i + 1] & 0xc0) === 0x80 &&
        (bytes[i + 2] & 0xc0) === 0x80 &&
        (bytes[i + 3] & 0xc0) === 0x80
      ) {
        const b1 = bytes[i + 1];
        const b2 = bytes[i + 2];
        const b3 = bytes[i + 3];
        const valid =
          (b0 === 0xf0 ? b1 >= 0x90 : true) &&
          (b0 === 0xf4 ? b1 <= 0x8f : true);
        if (valid) {
          const cp =
            (((b0 & 0x07) << 18) | ((b1 & 0x3f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f)) -
            0x10000;
          out += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));
          i += 4;
          continue;
        }
      }
      out += '\ufffd';
      i++;
    } else {
      out += '\ufffd';
      i++;
    }
  }
  return out;
}

// --- Low-level binary reader & writer ------------------------------------------------------------

class Reader {
  pos = 0;
  readonly len: number;

  constructor(readonly buf: Uint8Array) {
    this.len = buf.length;
  }

  /** Unsigned varint up to 64 bits returned as [lo32, hi32] unsigned pair. */
  varint64(): [number, number] {
    let lo = 0;
    let hi = 0;
    for (let i = 0; i < 10; i++) {
      if (this.pos >= this.len) throw new WireRefused('truncated varint');
      const b = this.buf[this.pos++];
      const low7 = b & 0x7f;
      if (i < 4) {
        lo |= low7 << (i * 7);
      } else if (i === 4) {
        lo |= (low7 & 0x0f) << 28;
        hi |= low7 >>> 4;
      } else {
        hi |= low7 << ((i - 5) * 7 + 3);
      }
      if ((b & 0x80) === 0) {
        return [lo >>> 0, hi >>> 0];
      }
    }
    throw new WireRefused('varint exceeds 10 bytes');
  }

  uint(): number {
    const [lo, hi] = this.varint64();
    if (hi > 0x1fffff) throw new WireRefused('uint64 exceeds 2^53 - 1');
    return hi * 4294967296 + lo;
  }

  sint(): number {
    const [lo, hi] = this.varint64();
    if ((hi & 0x80000000) !== 0) {
      // Negative two's complement 64-bit integer.
      const invLo = (~lo) >>> 0;
      const invHi = (~hi) >>> 0;
      const mag = invHi * 4294967296 + invLo + 1;
      if (mag > MAX_SAFE) throw new WireRefused('sint64 below -2^53 + 1');
      return -mag;
    }
    if (hi > 0x1fffff) throw new WireRefused('sint64 exceeds 2^53 - 1');
    return hi * 4294967296 + lo;
  }

  double(): number {
    if (this.pos + 8 > this.len) throw new WireRefused('truncated fixed64');
    const view = new DataView(this.buf.buffer, this.buf.byteOffset + this.pos, 8);
    this.pos += 8;
    return view.getFloat64(0, true);
  }

  bytes(): Uint8Array {
    const size = this.uint();
    if (this.pos + size > this.len) throw new WireRefused('truncated length-delimited field');
    const slice = this.buf.subarray(this.pos, this.pos + size);
    this.pos += size;
    return slice;
  }

  skip(wireType: number): void {
    if (wireType === 0) {
      this.varint64();
    } else if (wireType === 1) {
      if (this.pos + 8 > this.len) throw new WireRefused('truncated fixed64');
      this.pos += 8;
    } else if (wireType === 2) {
      this.bytes();
    } else if (wireType === 5) {
      if (this.pos + 4 > this.len) throw new WireRefused('truncated fixed32');
      this.pos += 4;
    } else {
      throw new WireRefused(`unsupported wire type ${wireType}`);
    }
  }
}

class Writer {
  private readonly parts: number[] = [];

  tag(fieldNumber: number, wireType: number): void {
    this.uint(fieldNumber * 8 + wireType);
  }

  uint(value: number): void {
    if (!isFinite(value) || value < 0 || value > MAX_SAFE) {
      throw new WireRefused(`invalid unsigned varint ${value}`);
    }
    let v = Math.floor(value);
    while (v >= 0x80) {
      this.parts.push((v % 0x80) | 0x80);
      v = Math.floor(v / 0x80);
    }
    this.parts.push(v);
  }

  sint(value: number): void {
    if (!isFinite(value) || value < -MAX_SAFE || value > MAX_SAFE) {
      throw new WireRefused(`invalid signed varint ${value}`);
    }
    const v = Math.trunc(value);
    if (v >= 0) {
      this.uint(v);
      return;
    }
    // Two's complement 64-bit negative integer (always 10 bytes).
    const mag = -v;
    const magLo = mag % 4294967296;
    const magHi = Math.floor(mag / 4294967296);
    let lo = (~magLo + 1) >>> 0;
    let hi = (~magHi + (lo === 0 ? 1 : 0)) >>> 0;
    for (let i = 0; i < 9; i++) {
      this.parts.push((lo & 0x7f) | 0x80);
      const carry = hi & 0x7f;
      lo = ((lo >>> 7) | (carry << 25)) >>> 0;
      hi = hi >>> 7;
    }
    this.parts.push(lo & 0x01);
  }

  double(value: number): void {
    const ab = new ArrayBuffer(8);
    new DataView(ab).setFloat64(0, value, true);
    const bytes = new Uint8Array(ab);
    for (let i = 0; i < 8; i++) this.parts.push(bytes[i]);
  }

  raw(bytes: Uint8Array): void {
    this.uint(bytes.length);
    for (let i = 0; i < bytes.length; i++) this.parts.push(bytes[i]);
  }

  finish(): Uint8Array {
    return new Uint8Array(this.parts);
  }
}

// --- Domain helpers ------------------------------------------------------------------------------

function pad(n: number, width: number): string {
  let s = String(n);
  while (s.length < width) s = '0' + s;
  return s;
}

function toArrayBuffer(slice: Uint8Array): ArrayBuffer {
  const copy = new Uint8Array(slice.length);
  copy.set(slice);
  return copy.buffer;
}

function fromBytesInput(value: unknown): Uint8Array {
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  if (typeof value === 'string') return utf8Encode(value);
  throw new WireRefused('expected ArrayBuffer, Uint8Array, or string for bytes field');
}

function decodeDay(msgName: string, packed: number | undefined): string {
  if (packed === undefined) throw new WireRefused(`${msgName}.ymd missing`);
  const year = Math.floor(packed / 10000);
  const month = Math.floor(packed / 100) % 100;
  const day = packed % 100;
  if (packed > 99991231 || year < 0 || month < 1 || month > 12 || day < 1 || day > 31) {
    throw new WireRefused(`${msgName} invalid day ${packed}`);
  }
  return `${pad(year, 4)}-${pad(month, 2)}-${pad(day, 2)}`;
}

function encodeDay(text: string): Uint8Array {
  const parts = text.split('-');
  if (parts.length !== 3) throw new WireRefused(`invalid date ${text}`);
  const y = Number(parts[0]);
  const m = Number(parts[1]);
  const d = Number(parts[2]);
  if (!isFinite(y) || !isFinite(m) || !isFinite(d)) throw new WireRefused(`invalid date ${text}`);
  const w = new Writer();
  w.tag(1, 0);
  w.uint(y * 10000 + m * 100 + d);
  return w.finish();
}

function decodeTitleKey(bytes: Uint8Array): string {
  const r = new Reader(bytes);
  let kind = 0;
  let id: number | undefined = undefined;
  while (r.pos < r.len) {
    const tag = r.uint();
    const num = Math.floor(tag / 8);
    const wt = tag & 7;
    if (num === 1 && wt === 0) {
      kind = r.uint();
    } else if (num === 2 && wt === 0) {
      id = r.uint();
    } else {
      r.skip(wt);
    }
  }
  const word = kind === 1 ? 'movie' : kind === 2 ? 'tv' : '';
  if (word === '' || id === undefined || id > MAX_TITLE_ID) {
    throw new WireRefused(`invalid TitleKey (${kind}, ${String(id)})`);
  }
  return `${word}:${id}`;
}

function encodeTitleKey(text: string): Uint8Array {
  const parts = text.split(':');
  const kind = parts[0] === 'movie' ? 1 : parts[0] === 'tv' ? 2 : 0;
  const idText = parts[1] ?? '';
  if (kind === 0 || parts.length !== 2 || !/^[0-9]{1,10}$/.test(idText)) {
    throw new WireRefused(`invalid TitleKey ${text}`);
  }
  const id = Number(idText);
  if (id > MAX_TITLE_ID) throw new WireRefused(`TitleKey id too large: ${text}`);
  const w = new Writer();
  w.tag(1, 0);
  w.uint(kind);
  w.tag(2, 0);
  w.uint(id);
  return w.finish();
}

function decodeStringMapWrapper(bytes: Uint8Array): Record<string, string> {
  const r = new Reader(bytes);
  const out: Record<string, string> = {};
  while (r.pos < r.len) {
    const tag = r.uint();
    const num = Math.floor(tag / 8);
    const wt = tag & 7;
    if (num === 1 && wt === 2) {
      const entry = new Reader(r.bytes());
      let k = '';
      let v = '';
      while (entry.pos < entry.len) {
        const etag = entry.uint();
        const en = Math.floor(etag / 8);
        const ewt = etag & 7;
        if (en === 1 && ewt === 2) k = utf8Decode(entry.bytes());
        else if (en === 2 && ewt === 2) v = utf8Decode(entry.bytes());
        else entry.skip(ewt);
      }
      out[k] = v;
    } else {
      r.skip(wt);
    }
  }
  return out;
}

function encodeStringMapWrapper(obj: Record<string, string>): Uint8Array {
  const w = new Writer();
  const keys = Object.keys(obj);
  for (let i = 0; i < keys.length; i++) {
    const k = keys[i];
    const ew = new Writer();
    ew.tag(1, 2);
    ew.raw(utf8Encode(k));
    ew.tag(2, 2);
    ew.raw(utf8Encode(obj[k]));
    w.tag(1, 2);
    w.raw(ew.finish());
  }
  return w.finish();
}

function decodeEnumWord(enumName: string, num: number, closed: boolean): string | null {
  const table = ENUMS[enumName];
  if (table === undefined) throw new WireRefused(`unknown enum ${enumName}`);
  const key = String(num);
  if (Object.prototype.hasOwnProperty.call(table, key)) {
    const word = table[key];
    if (word === null) {
      if (closed) throw new WireRefused(`unspecified value for closed enum ${enumName}`);
      return 'unknown';
    }
    return word;
  }
  if (closed) throw new WireRefused(`unknown value ${num} for closed enum ${enumName}`);
  return 'unknown';
}

function encodeEnumWord(enumName: string, word: string): number {
  const table = ENUMS[enumName];
  if (table === undefined) throw new WireRefused(`unknown enum ${enumName}`);
  const keys = Object.keys(table);
  for (let i = 0; i < keys.length; i++) {
    if (table[keys[i]] === word) return Number(keys[i]);
  }
  if (word === 'unknown') return 0;
  throw new WireRefused(`unknown enum word ${JSON.stringify(word)} for ${enumName}`);
}

// --- Generic decoder -----------------------------------------------------------------------------

export interface CodecOptions {
  /** Decode/encode `bytes` fields as UTF-8 strings (for JSON fixture comparison). Default false. */
  bytesAsText?: boolean;
}

function decodeScalar(kind: FieldSpec[2], ref: string, flags: number, r: Reader, wt: number, opts: CodecOptions): unknown {
  if (kind === 'bool') {
    if (wt !== 0) throw new WireRefused('expected varint for bool');
    return r.uint() !== 0;
  }
  if (kind === 'uint') {
    if (wt !== 0) throw new WireRefused('expected varint for uint');
    return r.uint();
  }
  if (kind === 'sint') {
    if (wt !== 0) throw new WireRefused('expected varint for sint');
    return r.sint();
  }
  if (kind === 'double') {
    if (wt !== 1) throw new WireRefused('expected fixed64 for double');
    return r.double();
  }
  if (kind === 'string') {
    if (wt !== 2) throw new WireRefused('expected bytes for string');
    return utf8Decode(r.bytes());
  }
  if (kind === 'bytes') {
    if (wt !== 2) throw new WireRefused('expected bytes for bytes');
    const slice = r.bytes();
    return opts.bytesAsText === true ? utf8Decode(slice) : toArrayBuffer(slice);
  }
  if (kind === 'enum') {
    if (wt !== 0) throw new WireRefused('expected varint for enum');
    return decodeEnumWord(ref, r.uint(), (flags & CLOSED) !== 0);
  }
  if (kind === 'message') {
    if (wt !== 2) throw new WireRefused('expected bytes for message');
    return decodeMessageBytes(ref, r.bytes(), opts);
  }
  throw new WireRefused(`unknown kind ${kind}`);
}

function decodeMessageBytes(msgName: string, bytes: Uint8Array, opts: CodecOptions): unknown {
  if (msgName === 'contract.v1.TitleKey') return decodeTitleKey(bytes);
  if (msgName === 'contract.v1.Headers' || msgName === 'contract.v1.TextMap') {
    return decodeStringMapWrapper(bytes);
  }
  if (msgName === 'contract.v1.CalendarDay' || msgName === 'contract.v1.ContractDate') {
    const r = new Reader(bytes);
    let ymd: number | undefined = undefined;
    while (r.pos < r.len) {
      const tag = r.uint();
      const num = Math.floor(tag / 8);
      const wt = tag & 7;
      if (num === 1 && wt === 0) ymd = r.uint();
      else r.skip(wt);
    }
    return decodeDay(msgName, ymd);
  }

  const specs = MESSAGES[msgName];
  if (specs === undefined) throw new WireRefused(`unknown message ${msgName}`);
  const byNum: Record<number, FieldSpec> = {};
  for (let i = 0; i < specs.length; i++) byNum[specs[i][0]] = specs[i];

  const seen: Record<string, boolean> = {};
  const out: Record<string, unknown> = {};
  const constTag = CONST_TYPE[msgName];
  if (constTag !== undefined) out['type'] = constTag;

  let oneofArm: { name: string; value: Record<string, unknown> } | null = null;

  const r = new Reader(bytes);
  while (r.pos < r.len) {
    const tag = r.uint();
    const num = Math.floor(tag / 8);
    const wt = tag & 7;
    const spec = byNum[num];
    if (spec === undefined) {
      r.skip(wt);
      continue;
    }
    const fname = spec[1];
    const kind = spec[2];
    const flags = spec[3];
    const ref = spec[4];

    if ((flags & MAP) !== 0) {
      if (wt !== 2) throw new WireRefused(`expected bytes for map ${msgName}.${fname}`);
      const entry = new Reader(r.bytes());
      let k = '';
      let v: unknown = kind === 'string' ? '' : kind === 'bool' ? false : kind === 'message' ? undefined : 0;
      while (entry.pos < entry.len) {
        const etag = entry.uint();
        const en = Math.floor(etag / 8);
        const ewt = etag & 7;
        if (en === 1 && ewt === 2) k = utf8Decode(entry.bytes());
        else if (en === 2) v = decodeScalar(kind, ref, flags, entry, ewt, opts);
        else entry.skip(ewt);
      }
      if (!seen[fname]) {
        out[fname] = {};
        seen[fname] = true;
      }
      (out[fname] as Record<string, unknown>)[k] = v;
    } else if ((flags & REPEATED) !== 0) {
      if (!seen[fname]) {
        out[fname] = [];
        seen[fname] = true;
      }
      const arr = out[fname] as unknown[];
      const packable = kind === 'bool' || kind === 'uint' || kind === 'sint' || kind === 'double' || kind === 'enum';
      if (packable && wt === 2) {
        const sub = new Reader(r.bytes());
        const elemWt = kind === 'double' ? 1 : 0;
        while (sub.pos < sub.len) {
          arr.push(decodeScalar(kind, ref, flags, sub, elemWt, opts));
        }
      } else {
        arr.push(decodeScalar(kind, ref, flags, r, wt, opts));
      }
    } else if ((flags & ONEOF) !== 0) {
      const val = decodeScalar(kind, ref, flags, r, wt, opts);
      oneofArm = { name: fname, value: (val ?? {}) as Record<string, unknown> };
      seen[fname] = true;
    } else {
      out[fname] = decodeScalar(kind, ref, flags, r, wt, opts);
      seen[fname] = true;
    }
  }

  // Apply defaults, empty repeated lists, and required checks.
  const defaults = DEFAULTS[msgName];
  for (let i = 0; i < specs.length; i++) {
    const [, fname, kind, flags, ref] = specs[i];
    if ((flags & ONEOF) !== 0) continue;
    if (seen[fname]) continue;

    if ((flags & REQUIRED) !== 0) {
      throw new WireRefused(`${msgName}.${fname} is required`);
    }
    if (defaults !== undefined && Object.prototype.hasOwnProperty.call(defaults, fname)) {
      out[fname] = defaults[fname];
      continue;
    }
    if ((flags & REPEATED) !== 0) {
      if ((flags & OPTIONAL) === 0) {
        out[fname] = [];
      }
      continue;
    }
    if ((flags & MAP) !== 0) {
      if ((flags & OPTIONAL) === 0) {
        out[fname] = {};
      }
      continue;
    }
    // Plain proto3 scalar (not explicit optional, not message): carries its zero default.
    if ((flags & EXPLICIT) === 0 && kind !== 'message') {
      if (kind === 'bool') out[fname] = false;
      else if (kind === 'uint' || kind === 'sint' || kind === 'double') out[fname] = 0;
      else if (kind === 'string') out[fname] = '';
      else if (kind === 'bytes') out[fname] = opts.bytesAsText === true ? '' : new ArrayBuffer(0);
      else if (kind === 'enum') out[fname] = decodeEnumWord(ref, 0, (flags & CLOSED) !== 0);
    }
  }

  const tagField = ONEOF_TAG[msgName];
  if (tagField !== undefined) {
    if (oneofArm === null) {
      out[tagField] = 'unknown';
    } else {
      out[tagField] = oneofArm.name;
      const armKeys = Object.keys(oneofArm.value);
      for (let i = 0; i < armKeys.length; i++) {
        out[armKeys[i]] = oneofArm.value[armKeys[i]];
      }
    }
  }

  // `CommandOp` flattens its nested `command` oneof in the JSON contract (`{ op_id, age_ms?, command: "...", ... }`).
  if (msgName === 'contract.v1.CommandOp' && out['command'] !== undefined && typeof out['command'] === 'object') {
    const cmd = out['command'] as Record<string, unknown>;
    delete out['command'];
    const ck = Object.keys(cmd);
    for (let i = 0; i < ck.length; i++) out[ck[i]] = cmd[ck[i]];
  }

  return out;
}

export function decode<T>(msgName: string, input: ArrayBuffer | Uint8Array, opts: CodecOptions = {}): T {
  const bytes = input instanceof Uint8Array ? input : new Uint8Array(input);
  return decodeMessageBytes(msgName, bytes, opts) as T;
}

// --- Generic encoder -----------------------------------------------------------------------------

function writeFieldValue(w: Writer, num: number, kind: FieldSpec[2], ref: string, value: unknown): void {
  if (kind === 'bool') {
    w.tag(num, 0);
    w.uint(value ? 1 : 0);
  } else if (kind === 'uint') {
    w.tag(num, 0);
    w.uint(value as number);
  } else if (kind === 'sint') {
    w.tag(num, 0);
    w.sint(value as number);
  } else if (kind === 'double') {
    w.tag(num, 1);
    w.double(value as number);
  } else if (kind === 'string') {
    w.tag(num, 2);
    w.raw(utf8Encode(value as string));
  } else if (kind === 'bytes') {
    w.tag(num, 2);
    w.raw(fromBytesInput(value));
  } else if (kind === 'enum') {
    w.tag(num, 0);
    w.uint(encodeEnumWord(ref, value as string));
  } else if (kind === 'message') {
    w.tag(num, 2);
    w.raw(encodeMessageBytes(ref, value));
  }
}

function encodeMessageBytes(msgName: string, value: unknown): Uint8Array {
  if (msgName === 'contract.v1.TitleKey') return encodeTitleKey(value as string);
  if (msgName === 'contract.v1.CalendarDay' || msgName === 'contract.v1.ContractDate') {
    return encodeDay(value as string);
  }
  if (msgName === 'contract.v1.Headers' || msgName === 'contract.v1.TextMap') {
    return encodeStringMapWrapper(value as Record<string, string>);
  }

  const specs = MESSAGES[msgName];
  if (specs === undefined) throw new WireRefused(`unknown message ${msgName}`);
  let plain = value as Record<string, unknown>;

  // Re-nest flattened `CommandOp` (`{ op_id, age_ms?, command: "list", ... }`).
  if (msgName === 'contract.v1.CommandOp' && typeof plain['command'] === 'string') {
    const cmd: Record<string, unknown> = {};
    const rest: Record<string, unknown> = {};
    const keys = Object.keys(plain);
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i];
      if (k === 'op_id' || k === 'age_ms') rest[k] = plain[k];
      else cmd[k] = plain[k];
    }
    rest['command'] = cmd;
    plain = rest;
  }

  const w = new Writer();
  const tagField = ONEOF_TAG[msgName];
  const activeArm = tagField !== undefined ? (plain[tagField] as string | undefined) : undefined;

  for (let i = 0; i < specs.length; i++) {
    const [num, fname, kind, flags, ref] = specs[i];
    if ((flags & ONEOF) !== 0) {
      if (activeArm === fname) {
        writeFieldValue(w, num, kind, ref, plain);
      }
      continue;
    }
    const given = plain[fname];
    if (given === undefined || given === null) continue;

    if ((flags & MAP) !== 0) {
      const rec = given as Record<string, unknown>;
      const mkeys = Object.keys(rec);
      for (let j = 0; j < mkeys.length; j++) {
        const mk = mkeys[j];
        const ew = new Writer();
        ew.tag(1, 2);
        ew.raw(utf8Encode(mk));
        writeFieldValue(ew, 2, kind, ref, rec[mk]);
        w.tag(num, 2);
        w.raw(ew.finish());
      }
    } else if ((flags & REPEATED) !== 0) {
      const arr = given as unknown[];
      for (let j = 0; j < arr.length; j++) {
        writeFieldValue(w, num, kind, ref, arr[j]);
      }
    } else {
      // Omit implicit proto3 zero defaults only when not explicitly present? Actually writing them
      // when explicit or non-zero matches proto3 canonical wire rules.
      if ((flags & EXPLICIT) === 0 && kind !== 'message') {
        if (kind === 'bool' && given === false) continue;
        if ((kind === 'uint' || kind === 'sint' || kind === 'double') && given === 0) continue;
        if (kind === 'string' && given === '') continue;
        if (kind === 'bytes' && fromBytesInput(given).length === 0) continue;
        if (kind === 'enum' && encodeEnumWord(ref, given as string) === 0) continue;
      }
      writeFieldValue(w, num, kind, ref, given);
    }
  }
  return w.finish();
}

export function encode(msgName: string, value: unknown): ArrayBuffer {
  return toArrayBuffer(encodeMessageBytes(msgName, value));
}
