// Falsifiable host test for Harmony HTTP gzip negotiation and streaming inflation (`HttpGzip.ts`).
//
// Compiles `HttpGzip.ts`, `wire_tables.ts`, and `wire.ts` with `tsc --strict --target ES2017` and
// tests real RFC 1952 gzipped protobuf payloads (including a realistic ~54 KB Home screen and
// contract `.pb` fixtures) through a faithful HarmonyOS `zlib.ZipSync` stream adapter backed by
// Node's `node:zlib`.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '../../../..');
const outDir = fs.mkdtempSync(path.join(os.tmpdir(), 'streams-harmony-gzip-test-'));

/**
 * Models HarmonyOS `@kit.BasicServicesKit`'s `zlib.ZipSync` (`inflateInit2` / `inflate` /
 * `getZStream` / `inflateEnd`) over real `node:zlib.gunzipSync` with chunked output delivery
 * matching `availableOut` / `totalOut` / `ZLIB_STREAM_END` semantics.
 */
function makeNodeZipSync() {
  let windowBits = 0;
  let inflated = null;
  let outPos = 0;
  let ended = false;
  let lastState = {};
  let inflateCalls = 0;
  let inflateEndCalls = 0;

  return {
    get inflateCalls() { return inflateCalls; },
    get inflateEndCalls() { return inflateEndCalls; },
    get windowBits() { return windowBits; },
    async inflateInit2(_strm, wb) {
      windowBits = wb;
      inflated = null;
      outPos = 0;
      ended = false;
      lastState = { availableIn: 0, availableOut: 0, totalIn: 0, totalOut: 0 };
      return 0; // ZLIB_OK
    },
    async inflate(strm, _flush) {
      inflateCalls++;
      if (windowBits < 24 || windowBits > 31) {
        return -2; // Z_STREAM_ERROR: gzip requires windowBits in [24, 31]
      }
      if (inflated === null) {
        const input = Buffer.from(strm.nextIn, 0, strm.availableIn ?? strm.nextIn.byteLength);
        try {
          inflated = zlib.gunzipSync(input);
        } catch {
          lastState = {
            nextIn: strm.nextIn,
            availableIn: 0,
            availableOut: strm.availableOut ?? 0,
            totalIn: input.length,
            totalOut: 0,
          };
          return -3; // Z_DATA_ERROR
        }
      }
      const outCap = strm.availableOut ?? strm.nextOut.byteLength;
      const remaining = inflated.length - outPos;
      const writeLen = Math.min(outCap, remaining);
      if (writeLen > 0) {
        new Uint8Array(strm.nextOut, 0, writeLen).set(inflated.subarray(outPos, outPos + writeLen));
        outPos += writeLen;
      }
      const done = outPos >= inflated.length;
      lastState = {
        nextIn: strm.nextIn,
        availableIn: done ? 0 : 1,
        nextOut: strm.nextOut,
        availableOut: outCap - writeLen,
        totalIn: strm.nextIn.byteLength,
        totalOut: outPos,
      };
      return done ? 1 : 0; // ZLIB_STREAM_END : ZLIB_OK
    },
    async getZStream() {
      return { ...lastState };
    },
    async inflateEnd(_strm) {
      ended = true;
      inflateEndCalls++;
      return 0;
    },
    get ended() { return ended; },
  };
}

try {
  const localTsc = path.join(process.env.HOME || '', '.local/node/bin/tsc');
  const devecoTsc = '/Applications/DevEco-Studio.app/Contents/tools/node/bin/tsc';
  const tscBin = fs.existsSync(localTsc) ? localTsc : (fs.existsSync(devecoTsc) ? devecoTsc : 'tsc');

  execFileSync(
    tscBin,
    [
      '--target', 'ES2017',
      '--module', 'CommonJS',
      '--strict',
      '--outDir', outDir,
      path.join(root, 'apps/harmony/adapters/HttpGzip.ts'),
      path.join(root, 'apps/harmony/contract/wire_tables.ts'),
      path.join(root, 'apps/harmony/contract/wire.ts'),
    ],
    { stdio: 'inherit' },
  );

  const gzipMod = await import(pathToFileURL(path.join(outDir, 'adapters/HttpGzip.js')).href);
  const wireMod = await import(pathToFileURL(path.join(outDir, 'contract/wire.js')).href);
  const { withGzipHeader, responseHeader, isGzipEncoded, gunzipWith, GZIP_WINDOW_BITS } = gzipMod;
  const { decode, encode } = wireMod;

  // 1. Request header injection preserves ETag/If-None-Match and does not mutate input.
  {
    const original = { Accept: 'application/x-protobuf', 'If-None-Match': '"v1-home"' };
    const sent = withGzipHeader(original);
    assert.equal(sent['Accept-Encoding'], 'gzip');
    assert.equal(sent['If-None-Match'], '"v1-home"');
    assert.equal(sent['Accept'], 'application/x-protobuf');
    assert.equal(original['Accept-Encoding'], undefined, 'caller header object must not be mutated');

    const explicit = withGzipHeader({ 'accept-encoding': 'identity', 'If-None-Match': '"abc"' });
    assert.equal(explicit['accept-encoding'], 'identity');
    assert.equal(explicit['Accept-Encoding'], undefined, 'must not duplicate caller accept-encoding');
  }

  // 2. ETag and Content-Encoding header lookup is case-insensitive; 304 empty body is untouched.
  {
    assert.equal(responseHeader({ ETag: '"tag-1"', 'Content-Encoding': 'gzip' }, 'etag'), '"tag-1"');
    assert.equal(responseHeader({ etag: 'W/"tag-2"' }, 'etag'), 'W/"tag-2"');
    assert.equal(isGzipEncoded({ 'Content-Encoding': 'gzip' }, new ArrayBuffer(0)), false, '304 empty body is not gunzipped');
  }

  // 3. Real `.pb` contract fixtures gzip -> gunzipWith -> wire.decode match byte-for-byte.
  const pbDir = path.join(root, 'platform/contract-proto/fixtures/2026-12-05');
  for (const [file, msgName] of [
    ['Screen.home.pb', 'contract.v1.Screen'],
    ['TitleDetail.series.pb', 'contract.v1.TitleDetail'],
    ['Strings.en.pb', 'contract.v1.Strings'],
  ]) {
    const plainBuf = fs.readFileSync(path.join(pbDir, file));
    const plainAb = plainBuf.buffer.slice(plainBuf.byteOffset, plainBuf.byteOffset + plainBuf.byteLength);
    const gzBuf = zlib.gzipSync(plainBuf);
    const gzAb = gzBuf.buffer.slice(gzBuf.byteOffset, gzBuf.byteOffset + gzBuf.byteLength);

    assert.equal(isGzipEncoded({ 'Content-Encoding': 'gzip' }, gzAb), true);
    assert.equal(isGzipEncoded({ 'Content-Encoding': 'gzip' }, plainAb), false, 'already-decoded protobuf is not double-decoded');
    assert.equal(isGzipEncoded({}, gzAb), false);

    const zip = makeNodeZipSync();
    const inflated = await gunzipWith(zip, gzAb);
    assert.equal(zip.windowBits, GZIP_WINDOW_BITS);
    assert.equal(zip.ended, true);
    assert.equal(zip.inflateEndCalls, 1);
    assert.deepEqual(Buffer.from(inflated), plainBuf);
    assert.deepEqual(decode(msgName, inflated), decode(msgName, plainAb));
  }

  // 4. Multi-chunk (~54 KB) Home Screen protobuf compresses >2.5x and inflates across multiple 16 KB chunks.
  {
    const sections = [];
    for (let r = 0; r < 14; r++) {
      const tiles = [];
      for (let i = 0; i < 15; i++) {
        tiles.push({
          title: `movie:${r * 100 + i + 1}`,
          name: `Featured Catalogue Film Row ${r} Entry ${i}`,
          images: [
            { role: 'poster', url: `https://cdn.example.invalid/posters/w342/row-${r}-item-${i}.jpg` },
            { role: 'backdrop', url: `https://cdn.example.invalid/backdrops/w780/row-${r}-item-${i}.jpg` },
          ],
          tags: ['Drama', 'Thriller', 'Award Winner'],
        });
      }
      sections.push({
        id: `row-${r}`,
        kind: 'row',
        title: `Curated Row Number ${r}`,
        tiles,
      });
    }
    const homeAb = encode('contract.v1.Screen', { name: 'home', ttl_s: 300, sections });
    const homeBuf = Buffer.from(homeAb);
    const homeGz = zlib.gzipSync(homeBuf);
    const homeGzAb = homeGz.buffer.slice(homeGz.byteOffset, homeGz.byteOffset + homeGz.byteLength);

    assert.ok(homeBuf.length > 40000, `expected >40 KB home payload, got ${homeBuf.length}`);
    assert.ok(homeGz.length < homeBuf.length / 2, `expected gzip < 50% of plain (${homeGz.length} vs ${homeBuf.length})`);

    const zip = makeNodeZipSync();
    const inflated = await gunzipWith(zip, homeGzAb);
    assert.ok(zip.inflateCalls >= 3, `expected multi-chunk inflate across 16 KB buffers, got ${zip.inflateCalls}`);
    assert.equal(zip.inflateEndCalls, 1);
    assert.deepEqual(Buffer.from(inflated), homeBuf);

    const decoded = decode('contract.v1.Screen', inflated);
    assert.equal(decoded.name, 'home');
    assert.equal(decoded.sections.length, 14);
    assert.equal(decoded.sections[13].tiles[14].title, 'movie:1315');

    console.log(
      `PASS harmony HTTP gzip tests (home screen protobuf: plain ${homeBuf.length} B -> gzip ${homeGz.length} B, ` +
        `${(homeBuf.length / homeGz.length).toFixed(2)}x smaller, ${zip.inflateCalls} inflate chunks)`,
    );
  }

  // 5. Corrupt gzip stream fails cleanly and still calls inflateEnd().
  {
    const bad = new Uint8Array([0x1f, 0x8b, 0x08, 0x00, 0xde, 0xad, 0xbe, 0xef]).buffer;
    const zip = makeNodeZipSync();
    await assert.rejects(() => gunzipWith(zip, bad), /gzip inflate failed/);
    assert.equal(zip.inflateEndCalls, 1, 'inflateEnd must run even on corrupt input');
  }

  // 6. Oversized inflated body is refused by maxBytes cap and still calls inflateEnd().
  {
    const big = Buffer.alloc(64 * 1024, 0x41);
    const bigGz = zlib.gzipSync(big);
    const bigGzAb = bigGz.buffer.slice(bigGz.byteOffset, bigGz.byteOffset + bigGz.byteLength);
    const zip = makeNodeZipSync();
    await assert.rejects(() => gunzipWith(zip, bigGzAb, 32 * 1024), /exceeded/);
    assert.equal(zip.inflateEndCalls, 1, 'inflateEnd must run when maxBytes is exceeded');
  }

  // 7. HttpNetwork.ets wires gzip negotiation, magic-byte-guarded inflation, and ETag lookup.
  {
    const netSrc = fs.readFileSync(path.join(root, 'apps/harmony/adapters/HttpNetwork.ets'), 'utf8');
    assert.ok(netSrc.includes("import { zlib } from '@kit.BasicServicesKit';"), 'HttpNetwork.ets must import zlib');
    assert.ok(netSrc.includes('header: withGzipHeader(call.headers)'), 'HttpNetwork.ets must negotiate Accept-Encoding: gzip');
    assert.ok(netSrc.includes('if (isGzipEncoded(headerObj, body))'), 'HttpNetwork.ets must guard gzip inflation');
    assert.ok(netSrc.includes('gunzipWith(zlib.createZipSync(), body)'), 'HttpNetwork.ets must inflate with zlib.createZipSync()');
    assert.ok(netSrc.includes("responseHeader(headerObj, 'etag')"), 'HttpNetwork.ets must preserve ETag extraction');
  }
} finally {
  fs.rmSync(outDir, { recursive: true, force: true });
}
