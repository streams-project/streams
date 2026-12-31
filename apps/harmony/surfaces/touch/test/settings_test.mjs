// Falsifiable checks for Settings About/Device metadata and Arabic RTL storage legend bidi order.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = fileURLToPath(new URL('../../../../..', import.meta.url));
const touchDir = join(repoRoot, 'apps', 'harmony', 'surfaces', 'touch');
const enWords = JSON.parse(readFileSync(join(repoRoot, 'strings', 'en.json'), 'utf8'));
const arWords = JSON.parse(readFileSync(join(repoRoot, 'strings', 'ar.json'), 'utf8'));
const brandName = JSON.parse(readFileSync(join(repoRoot, 'brand.json'), 'utf8')).name;

function readTouch(name) {
  return readFileSync(join(touchDir, name), 'utf8');
}

function readHarmony(relPath) {
  return readFileSync(join(repoRoot, 'apps', 'harmony', relPath), 'utf8');
}

function extractFunction(src, fnName) {
  const sig = `export function ${fnName}(`;
  const start = src.indexOf(sig);
  assert.notEqual(start, -1, `expected export function ${fnName} in source`);
  const brace = src.indexOf('{', start);
  let depth = 0;
  for (let i = brace; i < src.length; i++) {
    if (src[i] === '{') depth++;
    else if (src[i] === '}') {
      depth--;
      if (depth === 0) return src.slice(start, i + 1);
    }
  }
  throw new Error(`unclosed function ${fnName}`);
}

const settingsSrc = readTouch('Settings.ets');
const downloadsSrc = readTouch('Downloads.ets');
const wordsSrc = readTouch('Words.ets');
const releaseDaysSrc = readTouch('ReleaseDays.ts');
const portsSrc = readHarmony('ports/Ports.ets');
const hostSrc = readHarmony('core/Host.ets');
const machineSrc = readHarmony('adapters/HarmonyMachine.ets');

// 1. Sub-item: raw 'ar'/'en' and server URL in Settings must be replaced with App Version / Software Version / Device Model.
assert.ok(
  !settingsSrc.includes("word(this.seen, 'help.language')")
    && !settingsSrc.includes("word(this.seen, 'help.server')")
    && !settingsSrc.includes('seen.language'),
  'Settings.ets must not render seen.language or help.server in Device summary',
);
assert.ok(
  !/accountBody[\s\S]*?seen\.server/.test(settingsSrc),
  'Settings.ets accountBody() must not fall back to seen.server when fullName() is empty',
);
assert.ok(
  settingsSrc.includes('export function deviceSummaryOf('),
  'Settings.ets must export pure helper deviceSummaryOf(seen)',
);

// 2. Sub-item: StorageBar Arabic legend bidi order around brand name.
assert.ok(
  downloadsSrc.includes('export function storageLegendText('),
  'Downloads.ets must export pure helper storageLegendText(seen, label, bytes)',
);
assert.ok(
  downloadsSrc.includes('storageLegendText(this.seen, label, bytes)')
    && downloadsSrc.includes('.direction(this.seen.rtl ? Direction.Rtl : Direction.Ltr)'),
  'Downloads.ets StorageBar legend must format with storageLegendText and explicit RTL/LTR Text direction',
);

// 3. Sub-item: Check "clipped heading" is not a layout/heading clipping bug in Settings.ets (Scroll + bottomInset + unbounded width).
assert.ok(
  settingsSrc.includes('.layoutWeight(1)')
    && settingsSrc.includes('bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset)')
    && /sectionTitle[\s\S]*?\.width\('100%'\)/.test(settingsSrc),
  'Settings.ets places sections inside layoutWeight(1) Scroll() with CARD_PAD + bottomInset and full-width sectionTitle',
);

// 4. Wiring: Ports.ets Seen.copy(), Host.ets, and HarmonyMachine.ets propagate version/OS/model through Machine.
assert.ok(
  portsSrc.includes('appVersion:')
    && portsSrc.includes('softwareVersion:')
    && portsSrc.includes('deviceModel:')
    && portsSrc.includes('made.appVersion = this.appVersion')
    && portsSrc.includes('made.softwareVersion = this.softwareVersion')
    && portsSrc.includes('made.deviceModel = this.deviceModel'),
  'Ports.ets Seen must define and copy appVersion, softwareVersion, and deviceModel',
);
assert.ok(
  hostSrc.includes('this.seen.appVersion =')
    && hostSrc.includes('this.seen.softwareVersion =')
    && hostSrc.includes('this.seen.deviceModel ='),
  'Host.ets must populate appVersion, softwareVersion, and deviceModel on Seen',
);
assert.ok(
  machineSrc.includes('appVersion()')
    && machineSrc.includes('softwareVersion()')
    && machineSrc.includes('deviceModel()')
    && machineSrc.includes('deviceInfo')
    && machineSrc.includes('bundleManager'),
  'HarmonyMachine.ets must provide appVersion, softwareVersion, and deviceModel via BundleManager and deviceInfo',
);

// 5. Compile & execute extracted pure ArkTS helpers under strict TypeScript + Node.
const out = mkdtempSync(join(tmpdir(), 'harmony-settings-test-'));
try {
  const wordsClean = wordsSrc
    .replace(/^import\s+\{[^}]*\}\s+from\s+['"][^'"]+['"];\r?\n?/gm, '')
    .replace(/\bSeen\b/g, 'any');

  const harnessTs = [
    'enum TextAlign { Start = "start", End = "end" }',
    'type Storage = { used: number; free: number; total: number };',
    'interface SeenLike { brand: string; server: string; language: string; rtl: boolean; words: Record<string, string>; offlineWords: Record<string, string>; appVersion: string; softwareVersion: string; deviceModel: string; }',
    releaseDaysSrc,
    wordsClean,
    extractFunction(settingsSrc, 'deviceSummaryOf').replace(/\bSeen\b/g, 'SeenLike'),
    extractFunction(downloadsSrc, 'fileSize').replace(/\bSeen\b/g, 'SeenLike'),
    extractFunction(downloadsSrc, 'storageLegendText').replace(/\bSeen\b/g, 'SeenLike'),
  ].join('\n\n');

  const tsPath = join(out, 'harness.ts');
  writeFileSync(tsPath, harnessTs);
  execFileSync('tsc', ['--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', out, tsPath], { stdio: 'inherit' });

  const mod = await import(pathToFileURL(join(out, 'harness.js')).href);

  // Test deviceSummaryOf EN & AR: localized labels, device info shown, no raw lang code or loopback server.
  const enSeen = {
    brand: brandName,
    server: 'http://127.0.0.1:47811',
    language: 'en',
    rtl: false,
    words: enWords,
    offlineWords: enWords,
    appVersion: '0.1.0',
    softwareVersion: 'HarmonyOS 5.0.0',
    deviceModel: 'Mate 60',
  };
  mod.Speaking.read(enSeen);
  const enSummary = mod.deviceSummaryOf(enSeen);
  assert.ok(enSummary.includes('App Version: '), enSummary);
  assert.ok(enSummary.includes('0.1.0'), enSummary);
  assert.ok(enSummary.includes('Software Version: ') && enSummary.includes('HarmonyOS 5.0.0'), enSummary);
  assert.ok(enSummary.includes('Device Model: ') && enSummary.includes('Mate 60'), enSummary);
  assert.ok(!enSummary.includes('127.0.0.1'), 'must not show server URL');
  assert.ok(!enSummary.includes('Language:'), 'must not show raw language');

  const arSeen = {
    brand: brandName,
    server: 'http://127.0.0.1:47811',
    language: 'ar',
    rtl: true,
    words: arWords,
    offlineWords: arWords,
    appVersion: '0.1.0',
    softwareVersion: 'HarmonyOS 5.0.0',
    deviceModel: 'Mate 60',
  };
  mod.Speaking.read(arSeen);
  const arSummary = mod.deviceSummaryOf(arSeen);
  assert.ok(arSummary.includes(arWords['help.app_version'] + ': '), arSummary);
  assert.ok(arSummary.includes(arWords['help.software'] + ': '), arSummary);
  assert.ok(arSummary.includes(arWords['help.model'] + ': '), arSummary);
  assert.ok(!arSummary.includes(': ar'), 'must not leak raw ar code');
  assert.ok(!arSummary.includes('127.0.0.1'), 'must not leak server URL');

  const emptyDeviceSeen = { ...arSeen, appVersion: '', softwareVersion: '', deviceModel: '' };
  assert.equal(mod.deviceSummaryOf(emptyDeviceSeen), '');

  // Test storageLegendText in Arabic RTL:
  // 1) Brand label must be wrapped in FSI..PDI (\u2068...\u2069) so first-strong character resolves outside it to Arabic unit 'غ' (RTL).
  const brandLegend = mod.storageLegendText(arSeen, brandName, 1_600_000_000);
  assert.equal(brandLegend, `\u2068${brandName}\u2069 • \u2068١.٦\u2069 غ.ب`);

  // Check UAX #9 P2/P3 first strong character outside FSI..PDI isolates resolves to RTL ('غ'), NOT 'S' in brandName.
  const withoutIsolates = brandLegend.replace(/\u2068[^\u2069]*\u2069/g, '');
  const firstStrong = withoutIsolates.match(/[A-Za-z\u0600-\u06FF]/);
  assert.ok(firstStrong && /[\u0600-\u06FF]/.test(firstStrong[0]),
    `expected RTL first-strong outside isolates, got "${withoutIsolates}"`);

  // Check Used & Free Arabic items stay clean & consistent RTL order.
  const usedLegend = mod.storageLegendText(arSeen, arWords['downloads.used'], 94_000_000_000);
  const freeLegend = mod.storageLegendText(arSeen, arWords['downloads.free'], 32_000_000_000);
  assert.equal(usedLegend, `\u2068${arWords['downloads.used']}\u2069 • \u2068٩٤\u2069 غ.ب`);
  assert.equal(freeLegend, `\u2068${arWords['downloads.free']}\u2069 • \u2068٣٢\u2069 غ.ب`);

  // English LTR stays plain without extra isolates around label.
  mod.Speaking.read(enSeen);
  assert.equal(mod.storageLegendText(enSeen, brandName, 1_600_000_000), `${brandName} • \u20681.6\u2069 GB`);

  console.log('Harmony Settings metadata and RTL storage legend checks passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
