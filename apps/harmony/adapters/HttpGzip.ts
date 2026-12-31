// Gzip negotiation and streaming inflation helpers for Harmony's `@kit.NetworkKit` HTTP adapter.
//
// `@kit.NetworkKit` (`http.createHttp()`) does not inject `Accept-Encoding: gzip` or automatically
// decompress gzip response bodies. API calls therefore ask for `gzip` explicitly and inflate
// `Content-Encoding: gzip` replies using `@kit.BasicServicesKit`'s `zlib.createZipSync()` stream
// API (`inflateInit2` with `windowBits = 31` for gzip, API 12+).
//
// Pure ES2017 / ArkTS-safe TypeScript with no HarmonyOS runtime imports so the logic is compiled
// with `tsc --strict` and verified against real gzipped protobuf payloads on the host harness.

export const GZIP_WINDOW_BITS = 31; // 16 + 15: RFC 1952 gzip header/trailer decoding
export const ZLIB_NO_FLUSH = 0;
export const ZLIB_OK = 0;
export const ZLIB_STREAM_END = 1;
export const DEFAULT_MAX_INFLATED_BYTES = 16 * 1024 * 1024;
const CHUNK_SIZE = 16 * 1024;

export interface ZStreamState {
  nextIn?: ArrayBuffer;
  availableIn?: number;
  totalIn?: number;
  nextOut?: ArrayBuffer;
  availableOut?: number;
  totalOut?: number;
}

export interface GzipInflater {
  inflateInit2(strm: ZStreamState, windowBits: number): Promise<number>;
  inflate(strm: ZStreamState, flush: number): Promise<number>;
  getZStream(): Promise<ZStreamState>;
  inflateEnd(strm: ZStreamState): Promise<number>;
}

/**
 * Returns a copy of `headers` with `Accept-Encoding: gzip` added unless the caller already supplied
 * an `Accept-Encoding` header (matched case-insensitively). Leaves `If-None-Match` and every other
 * header untouched.
 */
export function withGzipHeader(headers: Record<string, string>): Record<string, string> {
  const out: Record<string, string> = {};
  const keys = Object.keys(headers);
  let hasAcceptEncoding = false;
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i];
    out[key] = headers[key];
    if (key.toLowerCase() === 'accept-encoding') {
      hasAcceptEncoding = true;
    }
  }
  if (!hasAcceptEncoding) {
    out['Accept-Encoding'] = 'gzip';
  }
  return out;
}

/** Case-insensitive lookup for a single string response header. */
export function responseHeader(
  headers: Record<string, Object> | undefined,
  lowerName: string,
): string | undefined {
  if (headers === undefined || typeof headers !== 'object') {
    return undefined;
  }
  const direct = headers[lowerName];
  if (typeof direct === 'string') {
    return direct;
  }
  const keys = Object.keys(headers);
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i];
    if (key.toLowerCase() === lowerName) {
      const value = headers[key];
      if (typeof value === 'string') {
        return value;
      }
    }
  }
  return undefined;
}

/**
 * True when the response advertises `Content-Encoding: gzip` AND the body begins with the RFC 1952
 * gzip magic bytes (`0x1f 0x8b`). Checking the magic bytes prevents double-decoding if a future
 * OS build decompresses transparently while keeping the `Content-Encoding` header (no valid
 * protobuf wire message can begin with `0x1f`, which has invalid wire type 7).
 */
export function isGzipEncoded(
  headers: Record<string, Object> | undefined,
  body: ArrayBuffer,
): boolean {
  if (body.byteLength < 2) {
    return false;
  }
  const enc = responseHeader(headers, 'content-encoding');
  if (enc === undefined) {
    return false;
  }
  const tokens = enc.toLowerCase().split(',');
  let hasGzip = false;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i].trim();
    if (token === 'gzip' || token === 'x-gzip') {
      hasGzip = true;
      break;
    }
  }
  if (!hasGzip) {
    return false;
  }
  const view = new Uint8Array(body, 0, 2);
  return view[0] === 0x1f && view[1] === 0x8b;
}

/**
 * Inflates an RFC 1952 gzip `ArrayBuffer` using HarmonyOS's `zlib.ZipSync` streaming interface.
 * Always calls `inflateEnd` before returning or throwing.
 */
export async function gunzipWith(
  inflater: GzipInflater,
  compressed: ArrayBuffer,
  maxBytes: number = DEFAULT_MAX_INFLATED_BYTES,
): Promise<ArrayBuffer> {
  if (compressed.byteLength === 0) {
    return new ArrayBuffer(0);
  }
  const strm: ZStreamState = {};
  const initStatus = await inflater.inflateInit2(strm, GZIP_WINDOW_BITS);
  if (initStatus !== ZLIB_OK) {
    throw new Error(`gzip inflateInit2 failed with status ${initStatus}`);
  }

  const outBuf = new ArrayBuffer(CHUNK_SIZE);
  const chunks: Uint8Array[] = [];
  let totalOut = 0;
  let status = ZLIB_OK;

  try {
    strm.nextIn = compressed;
    strm.availableIn = compressed.byteLength;

    while (status !== ZLIB_STREAM_END) {
      strm.nextOut = outBuf;
      strm.availableOut = CHUNK_SIZE;

      status = await inflater.inflate(strm, ZLIB_NO_FLUSH);
      const inner = await inflater.getZStream();
      strm.nextIn = inner.nextIn;
      strm.availableIn = inner.availableIn;
      strm.availableOut = inner.availableOut;
      strm.totalIn = inner.totalIn;
      strm.totalOut = inner.totalOut;

      const availOut = inner.availableOut !== undefined ? inner.availableOut : CHUNK_SIZE;
      const have = CHUNK_SIZE - availOut;
      if (have > 0) {
        totalOut += have;
        if (totalOut > maxBytes) {
          throw new Error(`gzip response exceeded ${maxBytes} bytes`);
        }
        const copy = new Uint8Array(have);
        copy.set(new Uint8Array(outBuf, 0, have));
        chunks.push(copy);
      }

      if (status === ZLIB_STREAM_END) {
        break;
      }
      if (status < 0) {
        throw new Error(`gzip inflate failed with status ${status}`);
      }
      const availIn = inner.availableIn !== undefined ? inner.availableIn : 0;
      if (have === 0 && availIn === 0) {
        throw new Error('gzip stream ended before trailer');
      }
    }
  } finally {
    try {
      await inflater.inflateEnd(strm);
    } catch (_ignored) {
    }
  }

  if (chunks.length === 0) {
    return new ArrayBuffer(0);
  }
  const mergedBuf = new ArrayBuffer(totalOut);
  const merged = new Uint8Array(mergedBuf);
  let offset = 0;
  for (let i = 0; i < chunks.length; i++) {
    merged.set(chunks[i], offset);
    offset += chunks[i].byteLength;
  }
  return mergedBuf;
}
