// Falsifiable checks for Speed 10 first step: offloading answer decoding (Screen, Nav, Title,
// NotificationCount, Strings) off the ArkUI main thread via AnswerDecoder + TaskPoolDecoder.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = fileURLToPath(new URL('../../../..', import.meta.url));
const harmonyDir = join(repoRoot, 'apps', 'harmony');
const portsSrc = readFileSync(join(harmonyDir, 'ports', 'Ports.ets'), 'utf8');
const hostSrc = readFileSync(join(harmonyDir, 'core', 'Host.ets'), 'utf8');
const indexSrc = readFileSync(join(harmonyDir, 'app', 'entry', 'src', 'main', 'ets', 'pages', 'Index.ets'), 'utf8');
const decoderPath = join(harmonyDir, 'adapters', 'TaskPoolDecoder.ets');

assert.ok(existsSync(decoderPath), 'adapters/TaskPoolDecoder.ets must exist');
const decoderSrc = readFileSync(decoderPath, 'utf8');

assert.ok(
  portsSrc.includes('export interface AnswerDecoder'),
  'Ports.ets must declare AnswerDecoder port interface without importing ArkTS kits',
);
assert.ok(
  !portsSrc.includes('@kit.ArkTS') && !hostSrc.includes('@kit.ArkTS'),
  'Ports.ets and Host.ets must keep @kit.ArkTS inside adapters',
);
assert.ok(
  decoderSrc.includes('@Concurrent')
    && decoderSrc.includes('taskpool.execute')
    && decoderSrc.includes('setTransferList')
    && decoderSrc.includes('readScreen')
    && decoderSrc.includes('readStrings')
    && decoderSrc.includes('readNav')
    && decoderSrc.includes('readTitle')
    && decoderSrc.includes('readNotificationCount'),
  'TaskPoolDecoder.ets must run all answer decoders via @Concurrent taskpool tasks',
);
assert.ok(
  hostSrc.includes('decoder?: AnswerDecoder')
    && hostSrc.includes('screenDecodeSeq')
    && hostSrc.includes('wordsDecodeSeq')
    && hostSrc.includes('titleDecodeSeq')
    && hostSrc.includes('navDecodeSeq')
    && hostSrc.includes('notifDecodeSeq'),
  'Host.ets must wire AnswerDecoder with per-slot generation guards against stale async completions',
);
assert.ok(
  indexSrc.includes('new TaskPoolDecoder()'),
  'Index.ets must wire TaskPoolDecoder into Host',
);

// Runtime verification of Host answer decode offloading & stale-generation guards using real Host code.
const out = mkdtempSync(join(tmpdir(), 'harmony-decoder-test-'));
try {
  // Stage contract + ports + Host + stub NativeCore for strict tsc + Node execution.
  const stage = join(out, 'src');
  const execDir = join(out, 'built');
  execFileSync('mkdir', ['-p', join(stage, 'contract'), join(stage, 'ports'), join(stage, 'core')]);
  const copy = (from, to) => writeFileSync(to, readFileSync(from, 'utf8'));
  copy(join(repoRoot, 'platform/contract/generated/types/contract.ts'), join(stage, 'contract/contract.ts'));
  for (const f of ['wire_tables.ts', 'wire.ts', 'effects.ts', 'read.ts']) {
    copy(join(repoRoot, 'apps/harmony/contract', f), join(stage, 'contract', f));
  }
  copy(join(harmonyDir, 'ports/Ports.ets'), join(stage, 'ports/Ports.ts'));
  // Swap NativeCore import inside Host.ets with a synchronous fake core for testing answer decoding & races.
  writeFileSync(join(stage, 'core/NativeCore.ts'), `
export function abi(): number { return 2; }
export function open(_cfg: ArrayBuffer): number { return 1; }
export function step(_h: number, _in: ArrayBuffer): ArrayBuffer { return new ArrayBuffer(0); }
export function close(_h: number): void {}
`);
  const cleanHost = hostSrc
    .replace("from './NativeCore'", "from './NativeCore'")
    .replace(/from '\.\.\/ports\/Ports'/g, "from '../ports/Ports'");
  writeFileSync(join(stage, 'core/Host.ts'), cleanHost);

  execFileSync('tsc', [
    '--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', execDir,
    join(stage, 'contract/wire_tables.ts'),
    join(stage, 'contract/wire.ts'),
    join(stage, 'contract/effects.ts'),
    join(stage, 'contract/read.ts'),
    join(stage, 'ports/Ports.ts'),
    join(stage, 'core/NativeCore.ts'),
    join(stage, 'core/Host.ts'),
  ], { stdio: 'inherit' });

  const wire = await import(pathToFileURL(join(execDir, 'contract/wire.js')).href);
  const { Host } = await import(pathToFileURL(join(execDir, 'core/Host.js')).href);
  const { encode } = wire;
  const brandName = JSON.parse(readFileSync(join(repoRoot, 'brand.json'), 'utf8')).name;

  // Deferred mock AnswerDecoder simulating background taskpool scheduling out-of-order completion.
  const screenQueue = [];
  const wordsQueue = [];
  const testDecoder = {
    screen(body) {
      return new Promise((resolve) => screenQueue.push({ body, resolve }));
    },
    nav(body) {
      return Promise.resolve(wire.decode('contract.v1.Nav', body));
    },
    title(body) {
      return Promise.resolve(wire.decode('contract.v1.TitleDetail', body));
    },
    notificationCount(body) {
      return Promise.resolve(wire.decode('contract.v1.NotificationCount', body));
    },
    strings(body, brand) {
      return new Promise((resolve) => {
        const read = wire.decode('contract.v1.Strings', body);
        const texts = {};
        for (const k of Object.keys(read.texts)) {
          texts[k] = read.texts[k].replace('{brand}', brand);
        }
        wordsQueue.push({ resolve: () => resolve({ lang: read.lang, dir: read.dir, texts }) });
      });
    },
  };

  const noopNet = { send() {}, watch() {} };
  const noopSecrets = { get() { return null; }, put() { return true; }, drop() {} };
  const noopStore = { get() { return null; }, put() {}, delete() {}, keys() { return []; } };
  const noopPlayer = { picture() {}, command() {}, listen() {}, now() { return 0; }, lift() {}, wordsLook() {} };
  const noopReel = { picture() { return {}; }, play() {}, release() {}, hold() {} };
  const noopPictures = { fetch() { return { stop() {} }; }, warm(_w, d) { d?.(); } };
  const noopSharing = { text() {} };
  const machine = { monoMs() { return 1; }, seedHex() { return '0123456789abcdef0123456789abcdef'; }, language() { return 'en'; } };

  const host = new Host(
    noopNet, noopSecrets, noopStore, noopPlayer, noopReel, noopPictures, noopSharing, machine,
    'phone', 'phone', '0.1.0', 'http://127.0.0.1:1', undefined, undefined, testDecoder,
  );

  // Verify out-of-order Screen decodes: newer films decode finishes before older slow home decode -> home stays dropped!
  const seenSnapshots = [];
  host.watch((s) => seenSnapshots.push(s));
  host.seen.active = 'p1';
  const r1 = { target: 'screen', screen: 'home' };
  host.seen.route = r1;
  const homeAb = encode('contract.v1.Screen', { name: 'home', ttl_s: 60, sections: [] });
  host.read('/v1/screens/home', homeAb);
  assert.equal(host.seen.screen, null, 'decode must be deferred off-main via AnswerDecoder');
  assert.equal(screenQueue.length, 1);

  // Route changes to films and a second decode starts.
  const r2 = { target: 'screen', screen: 'films' };
  host.seen.route = r2;
  const filmsAb = encode('contract.v1.Screen', { name: 'films', ttl_s: 60, sections: [] });
  host.read('/v1/screens/films', filmsAb);
  assert.equal(screenQueue.length, 2);

  // Resolve newer films decode first.
  screenQueue[1].resolve(wire.decode('contract.v1.Screen', screenQueue[1].body));
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(host.seen.screen?.name, 'films');

  // Now stale home decode resolves late -> must NOT overwrite films!
  screenQueue[0].resolve(wire.decode('contract.v1.Screen', screenQueue[0].body));
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(host.seen.screen?.name, 'films', 'stale slower Screen decode must not overwrite current route');

  // Another profile comes in: what the one before was shown goes, its menu too.
  host.handle = 0;
  host.seen.nav = [{ id: 'games', label: 'Games', screen: 'games' }];
  host.apply({ effects: [], view: { session: { state: 'signed_in', profile: 'p1' } } });
  assert.equal(host.seen.nav.length, 1, 'the same profile said again changes nothing');
  host.apply({ effects: [], view: { session: { state: 'signed_in', profile: 'p2' } } });
  assert.equal(host.seen.screen, null);
  assert.equal(host.seen.nav.length, 0, 'the menu of the profile that was left is still up');

  // Who is watching is asked again after time away, in place of whatever is up.
  const people = [{ id: 'p1', name: 'Ada' }, { id: 'p2', name: 'Bo' }];
  host.apply({ effects: [], view: { profiles: { profiles: people }, route: { target: 'title', title: 'movie:7' } } });
  host.trail = ['/browse'];
  host.seen.localPlayback = '/a/kept/film';
  assert.equal(host.seen.stands(), 'title');
  const went = [];
  const realBack = host.back;
  host.back = () => went.push('back');
  host.apply({ effects: [], view: { gate: { ask: true } } });
  assert.equal(host.seen.stands(), 'profiles', 'the picker is up');
  assert.equal(host.seen.copy().stands(), 'profiles', 'the copy a screen draws says so too');
  assert.equal(host.seen.localPlayback, null, 'a kept film does not lie over it');
  assert.equal(host.systemBack(), false, 'Back is the system\'s, as on any first page');
  assert.deepEqual(went, [], 'and goes past it to nothing');
  host.apply({ effects: [], view: {} });
  host.apply({ effects: [], view: { session: { state: 'signed_in', profile: 'p2' } } });
  assert.equal(host.seen.stands(), 'profiles', 'a view that says nothing of it changes nothing');
  host.apply({ effects: [], view: { gate: { ask: false } } });
  assert.equal(host.seen.stands(), 'title', 'the page that was up is back');
  assert.equal(host.systemBack(), true);
  assert.deepEqual(went, ['back']);
  host.apply({ effects: [], view: { gate: { ask: true } } });
  host.apply({ effects: [], view: { session: { state: 'signed_out' } } });
  assert.equal(host.seen.asksWho(), false, 'signing out answers it');
  host.back = realBack;

  // Verify Strings brand substitution & generation guard.
  host.applyDecodedStrings(
    wire.decode('contract.v1.Strings', encode('contract.v1.Strings', { lang: 'en', dir: 'ltr', texts: { k: 'Welcome to {brand}' } })),
    brandName,
    999, // mismatched seq must be ignored
    1,
    true,
  );
  assert.equal(host.seen.words['k'], undefined, 'mismatched words generation must be ignored');

  // Verify off-main decode via ask callback applies branded words when seq matches.
  const pendingAskCallbacks = [];
  host.ask = (_path, reply) => pendingAskCallbacks.push(reply);
  host.readWords('ar', brandName);
  assert.equal(pendingAskCallbacks.length, 1);
  pendingAskCallbacks[0](200, encode('contract.v1.Strings', { lang: 'ar', dir: 'rtl', texts: { k: 'Hello {brand}' } }));
  assert.equal(wordsQueue.length, 1);
  wordsQueue[0].resolve();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(host.seen.words['k'], `Hello ${brandName}`);
  assert.equal(host.seen.rtl, true);
  assert.equal(host.seen.language, 'ar');

  console.log('Harmony AnswerDecoder offload and generation guard checks passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
