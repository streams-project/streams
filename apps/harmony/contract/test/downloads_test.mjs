// Falsifiable tests for Harmony Downloads:
//   1. `effects.ts` + `read.ts` protobuf round-trip for downloads config, actions, transfer events,
//      and download offers against `wire.ts` / `wire_tables.ts`.
//   2. `KeptFiles.ts` integrity, expiry, renewal, tamper detection, URL/SHA-256/room refusals,
//      30-day stale cleanup, and storage accounting against a real temporary directory.
//   3. `BuiltInWords.ts` completeness against `strings/built-in.txt` and `strings/*.json`.

import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '../../../..');
const outDir = fs.mkdtempSync(path.join(os.tmpdir(), 'streams-harmony-downloads-test-'));

try {
  // Stage contract.ts alongside Harmony's contract/adapters/core TS files for strict tsc compile.
  const stage = path.join(outDir, 'src');
  fs.mkdirSync(path.join(stage, 'contract'), { recursive: true });
  fs.mkdirSync(path.join(stage, 'adapters'), { recursive: true });
  fs.mkdirSync(path.join(stage, 'core'), { recursive: true });
  fs.copyFileSync(
    path.join(root, 'platform/contract/generated/types/contract.ts'),
    path.join(stage, 'contract/contract.ts'),
  );
  for (const f of ['wire_tables.ts', 'wire.ts', 'effects.ts', 'read.ts']) {
    fs.copyFileSync(path.join(root, 'apps/harmony/contract', f), path.join(stage, 'contract', f));
  }
  fs.copyFileSync(path.join(root, 'apps/harmony/adapters/KeptFiles.ts'), path.join(stage, 'adapters/KeptFiles.ts'));
  fs.copyFileSync(path.join(root, 'apps/harmony/core/BuiltInWords.ts'), path.join(stage, 'core/BuiltInWords.ts'));

  const devecoTsc = '/Applications/DevEco-Studio.app/Contents/tools/node/bin/tsc';
  const localTsc = path.join(process.env.HOME || '', '.local/node/bin/tsc');
  const tscBin = fs.existsSync(localTsc) ? localTsc : (fs.existsSync(devecoTsc) ? devecoTsc : 'tsc');
  const compiled = path.join(outDir, 'out');
  execFileSync(
    tscBin,
    [
      '--target', 'ES2017',
      '--module', 'CommonJS',
      '--strict',
      '--skipLibCheck',
      '--outDir', compiled,
      path.join(stage, 'contract/wire_tables.ts'),
      path.join(stage, 'contract/wire.ts'),
      path.join(stage, 'contract/effects.ts'),
      path.join(stage, 'contract/read.ts'),
      path.join(stage, 'adapters/KeptFiles.ts'),
      path.join(stage, 'core/BuiltInWords.ts'),
    ],
    { stdio: 'inherit' },
  );

  const { decode, encode } = await import(path.join(compiled, 'contract/wire.js'));
  const effects = await import(path.join(compiled, 'contract/effects.js'));
  const read = await import(path.join(compiled, 'contract/read.js'));
  const kept = await import(path.join(compiled, 'adapters/KeptFiles.js'));
  const builtIn = await import(path.join(compiled, 'core/BuiltInWords.js'));

  // ---------------------------------------------------------------------------
  // 1. Protobuf round-trip of contract download messages via effects.ts + read.ts
  // ---------------------------------------------------------------------------
  {
    const seed = '0123456789abcdef0123456789abcdef';
    const cfgBytes = effects.coreConfigBytes('harmony', 'phone', 'phone', 'harmony', seed, '0.1.0', true);
    const cfg = decode('contract.v1.CoreConfig', cfgBytes);
    assert.equal(cfg.layer.downloads_only, true, 'downloadsOnly enables downloads-only offline layer');
    assert.equal(cfg.layer.storage_bytes, 1_000_000);
    assert.equal(cfg.layer.boot_id, seed);

    const plainCfgBytes = effects.coreConfigBytes('harmony', 'phone', 'phone', 'harmony', seed, '0.1.0', false);
    const plainCfg = decode('contract.v1.CoreConfig', plainCfgBytes);
    assert.equal(plainCfg.layer, undefined, 'layer stays absent when downloadsOnly is false');

    const addAct = effects.downloadAction(
      'add',
      'tv:101',
      { season: 1, episode: 2 },
      { name: 'Northern Harbour', episode_name: 'The Lighthouse Keeper', image: '/art/h.jpg', runtime_min: 48 },
    );
    const wifiAct = effects.downloadsWifiOnlyAction(false);
    const xferEvt = effects.transferEvent('u1/p1\ntv:101\n1:2', 'running', 210_000_000);
    const inBytes = effects.coreInBytes(
      [effects.actionEvent(addAct), effects.actionEvent(wifiAct), xferEvt],
      1000,
      2000,
    );
    const decodedIn = decode('contract.v1.CoreIn', inBytes);
    assert.equal(decodedIn.events.length, 3);
    assert.equal(decodedIn.events[0].action.action, 'download');
    assert.equal(decodedIn.events[0].action.op, 'add');
    assert.equal(decodedIn.events[0].action.title, 'tv:101');
    assert.equal(decodedIn.events[0].action.episode.season, 1);
    assert.equal(decodedIn.events[0].action.episode.episode, 2);
    assert.equal(decodedIn.events[0].action.card.name, 'Northern Harbour');
    assert.equal(decodedIn.events[0].action.card.episode_name, 'The Lighthouse Keeper');
    assert.equal(decodedIn.events[0].action.card.runtime_min, 48);
    assert.equal(decodedIn.events[1].action.action, 'downloads_wifi_only');
    assert.equal(decodedIn.events[1].action.on, false);
    assert.equal(decodedIn.events[2].type, 'transfer');
    assert.equal(decodedIn.events[2].key, 'u1/p1\ntv:101\n1:2');
    assert.equal(decodedIn.events[2].state, 'running');
    assert.equal(decodedIn.events[2].bytes, 210_000_000);

    const offerBuf = encode('contract.v1.DownloadOffer', { total_bytes: 1_240_000_000 });
    const offer = read.readDownloadOffer(offerBuf);
    assert.equal(offer.total_bytes, 1_240_000_000);

    const emptyOffer = read.readDownloadOffer(encode('contract.v1.DownloadOffer', {}));
    assert.equal(emptyOffer.total_bytes, undefined);

    const transferEffect = {
      kind: 'transfer',
      id: 'fx-1',
      key: 'k1',
      op: 'start',
      file: {
        url: 'https://media.example/film.mp4',
        total_bytes: 5000,
        sha256: 'a'.repeat(64),
        expires_at_ms: 999999,
        wifi_only: true,
      },
    };
    const coreOutBuf = encode('contract.v1.CoreOut', {
      contract: '2026-12-05',
      type: 'core_out',
      effects: [transferEffect],
      view: {
        downloads: {
          wifi_only: true,
          items: [
            {
              key: 'k1',
              title: 'movie:114',
              state: 'done',
              bytes: 5000,
              total_bytes: 5000,
              card: { name: 'Night Ferry', runtime_min: 108 },
            },
          ],
        },
      },
    });
    const out = effects.readCoreOut(coreOutBuf);
    assert.equal(out.view.downloads.wifi_only, true);
    assert.equal(out.view.downloads.items.length, 1);
    assert.equal(out.view.downloads.items[0].state, 'done');
    assert.equal(effects.effectKind(out.effects[0]), 'transfer');
    assert.equal(effects.asTransfer(out.effects[0]).file.wifi_only, true);
  }

  // ---------------------------------------------------------------------------
  // 2. KeptFiles integrity, expiry, renewal, tamper detection, refusals, storage
  // ---------------------------------------------------------------------------
  {
    const payload = Buffer.alloc(128 * 1024);
    for (let i = 0; i < payload.length; i++) payload[i] = (i * 7) & 0xff;
    const expectedSha = crypto.createHash('sha256').update(payload).digest('hex');
    assert.equal(kept.sha256Bytes(new Uint8Array(payload)), expectedSha, 'pure-TS SHA-256 matches Node crypto');

    let now = 1_000;
    let free = 10 * 1024 * 1024 * 1024;
    const total = 64 * 1024 * 1024 * 1024;
    const folder = path.join(outDir, 'kept');

    const nodeFs = {
      ensureDir: (d) => fs.mkdirSync(d, { recursive: true }),
      exists: (p) => fs.existsSync(p),
      stat: (p) => {
        if (!fs.existsSync(p)) return null;
        const s = fs.statSync(p);
        return { size: s.size, mtimeMs: s.mtimeMs };
      },
      readText: (p) => (fs.existsSync(p) ? fs.readFileSync(p, 'utf8') : null),
      writeText: (p, text) => {
        fs.writeFileSync(p, text, 'utf8');
        return true;
      },
      remove: (p) => {
        if (fs.existsSync(p)) fs.unlinkSync(p);
      },
      move: (a, b) => {
        fs.renameSync(a, b);
        return true;
      },
      list: (d) => (fs.existsSync(d) ? fs.readdirSync(d) : []),
      sha256File: async (p) => {
        if (!fs.existsSync(p)) return null;
        return crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
      },
      room: async () => ({ free, total }),
    };

    const makeOrder = (overrides = {}) =>
      kept.makeOrder('u1/p1\nmovie:1\n0', {
        url: 'https://media.example/film.mp4',
        total_bytes: payload.length,
        sha256: expectedSha,
        expires_at_ms: 2_000,
        wifi_only: false,
        ...overrides,
      });

    const files = new kept.KeptFiles(folder, nodeFs, () => now);

    // Pre-flight refusals: insecure HTTP, userinfo URL, bad sha256, expired, low free space, > 8 GiB.
    assert.equal(await files.refusal(makeOrder()), null);
    assert.equal(await files.refusal(makeOrder({ url: 'http://media.example/film.mp4' })), 'failed');
    assert.equal(await files.refusal(makeOrder({ url: 'https://user:pass@media.example/film.mp4' })), 'failed');
    assert.equal(await files.refusal(makeOrder({ sha256: expectedSha.toUpperCase() })), 'failed');
    assert.equal(await files.refusal(makeOrder({ expires_at_ms: 1_000 })), 'stale');
    assert.equal(await files.refusal(makeOrder({ total_bytes: kept.MAX_FILE_BYTES + 1 })), 'no_room');
    free = kept.KEEP_FREE_BYTES + 10;
    assert.equal(await files.refusal(makeOrder()), 'no_room');
    free = 10 * 1024 * 1024 * 1024;

    // 1-bit tamper refused and deleted.
    const bad = Buffer.from(payload);
    bad[9] ^= 1;
    const partBad = files.landing('u1/p1\nmovie:1\n0');
    fs.writeFileSync(partBad, bad);
    assert.equal(await files.take(partBad, makeOrder()), 'failed');
    assert.equal(fs.existsSync(partBad), false, 'tampered part is deleted');
    assert.equal(await files.ready('u1/p1\nmovie:1\n0'), null);

    // A file on its way is in the folder already, so what the system says it brought is not added to it.
    const moving = files.landing('moving');
    fs.writeFileSync(moving, payload);
    const rest = files.used() - payload.length;
    assert.equal((await files.storage(payload.length)).used, rest + payload.length, 'a moving file is counted once');
    assert.equal((await files.storage(payload.length + 10)).used, rest + payload.length + 10);
    fs.unlinkSync(moving);

    // Exact promised bytes accepted, readable, persisted across reload, counted in storage.
    const partOk = files.landing('u1/p1\nmovie:1\n0');
    fs.writeFileSync(partOk, payload);
    assert.equal(await files.take(partOk, makeOrder()), 'done');
    const readyPath = await files.ready('u1/p1\nmovie:1\n0');
    assert.ok(readyPath && fs.readFileSync(readyPath).equals(payload));
    const reloaded = new kept.KeptFiles(folder, nodeFs, () => now);
    assert.deepEqual(reloaded.wholes().map((o) => o.key), ['u1/p1\nmovie:1\n0']);
    const store = await reloaded.storage(50_000);
    assert.ok(store.used >= payload.length + 50_000);
    assert.equal(store.free, free);
    assert.equal(store.total, total);

    // Expiry blocks playback until renewed with matching file; different sha256 cannot renew.
    now = 2_000;
    assert.equal(await files.ready('u1/p1\nmovie:1\n0'), null, 'expired download refuses playback');
    assert.equal(await files.renew(makeOrder({ expires_at_ms: 5_000, sha256: '0'.repeat(64) })), false);
    assert.equal(await files.renew(makeOrder({ expires_at_ms: 5_000 })), true);
    assert.ok(await files.ready('u1/p1\nmovie:1\n0'), 'renewed download plays without re-downloading');

    // On-disk tampering invalidates ready() and removes compromised file.
    const freshCheck = new kept.KeptFiles(folder, nodeFs, () => now);
    fs.writeFileSync(readyPath, Buffer.alloc(payload.length, 0));
    assert.equal(await freshCheck.ready('u1/p1\nmovie:1\n0'), null);
    assert.equal(fs.existsSync(readyPath), false, 'tampered kept file is purged');

    // Stale file older than 30 days past expiry is cleared by wholes().
    const part2 = files.landing('u1/p1\nmovie:1\n0');
    fs.writeFileSync(part2, payload);
    assert.equal(await files.take(part2, makeOrder({ expires_at_ms: 5_000 })), 'done');
    now = 5_000 + kept.STALE_MS;
    assert.deepEqual(files.wholes(), []);
    assert.equal(files.used(), 0);
  }

  // ---------------------------------------------------------------------------
  // 3. BuiltInWords completeness against strings/built-in.txt
  // ---------------------------------------------------------------------------
  {
    const keys = fs
      .readFileSync(path.join(root, 'strings/built-in.txt'), 'utf8')
      .split('\n')
      .map((l) => l.trim())
      .filter((l) => l.length > 0 && !l.startsWith('#'));
    const enJson = JSON.parse(fs.readFileSync(path.join(root, 'strings/en.json'), 'utf8'));
    const arJson = JSON.parse(fs.readFileSync(path.join(root, 'strings/ar.json'), 'utf8'));
    for (const k of keys) {
      assert.equal(builtIn.BUILT_IN_WORDS.en[k], enJson[k], `BuiltInWords.en[${k}] matches strings/en.json`);
      assert.equal(builtIn.BUILT_IN_WORDS.ar[k], arJson[k], `BuiltInWords.ar[${k}] matches strings/ar.json`);
    }
    assert.equal(Object.keys(builtIn.BUILT_IN_WORDS).length, 18, 'all 18 languages bundled');
  }

  console.log('PASS harmony downloads tests (protobuf seam + KeptFiles integrity/expiry/refusals + BuiltInWords)');
} finally {
  fs.rmSync(outDir, { recursive: true, force: true });
}
