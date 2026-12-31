// Falsifiable checks for High and Medium Harmony findings in review-words.md (HM1-HM4, HM6).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = fileURLToPath(new URL('../../../../..', import.meta.url));
const harmonyDir = join(repoRoot, 'apps', 'harmony');
const touchDir = join(harmonyDir, 'surfaces', 'touch');
const enWords = JSON.parse(readFileSync(join(repoRoot, 'strings', 'en.json'), 'utf8'));
const arWords = JSON.parse(readFileSync(join(repoRoot, 'strings', 'ar.json'), 'utf8'));
const brandJson = JSON.parse(readFileSync(join(repoRoot, 'brand.json'), 'utf8'));

function readTouch(name) {
  return readFileSync(join(touchDir, name), 'utf8');
}

function readHarmony(rel) {
  return readFileSync(join(harmonyDir, rel), 'utf8');
}

function extractFunction(src, fnName) {
  const sig = `export function ${fnName}(`;
  const start = src.indexOf(sig);
  assert.notEqual(start, -1, `expected export function ${fnName}`);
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

const hostSrc = readHarmony('core/Host.ets');
const portsSrc = readHarmony('ports/Ports.ets');
const builtInSrc = readHarmony('core/BuiltInWords.ts');
const homeSrc = readTouch('Home.ets');
const downloadsSrc = readTouch('Downloads.ets');
const settingsSrc = readTouch('Settings.ets');
const titleMoreSrc = readTouch('TitleMore.ets');
const profileMenuSrc = readTouch('ProfileMenu.ets');
const wordsSrc = readTouch('Words.ets');
const themeSrc = readTouch('Theme.ets');
const releaseDaysSrc = readTouch('ReleaseDays.ts');

// HM1: Scoped LIFO holdBack stack in Host/Ports + handlers & modal SKIP_ALL in allowed overlays.
assert.ok(
  hostSrc.includes('backStack') && portsSrc.includes('owner?: string'),
  'Host.ets and Ports.ets must support owner-scoped holdBack stack so stacked views do not clear each other',
);
assert.ok(
  downloadsSrc.includes("holdBack?.(") && downloadsSrc.includes("'local-watch'") && downloadsSrc.includes("'downloads'"),
  'Downloads.ets must intercept system Back for LocalWatch and DownloadsScreen',
);
assert.ok(
  homeSrc.includes("holdBack?.(") && homeSrc.includes("'home'")
    && /categories[\s\S]*gridOf[\s\S]*SKIP_ALL|this\.categories \|\| this\.gridOf !== null \? SKIP_ALL : 'auto'/.test(homeSrc),
  'Home.ets must register holdBack and hide underlying controls with SKIP_ALL while genreList or RowGrid is open',
);
assert.ok(
  settingsSrc.includes("holdBack?.(") && settingsSrc.includes("'settings'")
    && settingsSrc.includes("this.confirm === CONFIRM_NONE ? 'auto' : SKIP_ALL")
    && /confirmOverlay[\s\S]*?\.accessibilityLevel\(SKIP_ALL\)/.test(settingsSrc),
  'Settings.ets must register holdBack and isolate confirmOverlay with SKIP_ALL on background and backdrop',
);
assert.ok(
  downloadsSrc.includes('.accessibilityLevel(SKIP_ALL)')
    && /DownloadSheet[\s\S]*?argb\(BLACK, 0\.65\)[\s\S]*?\.accessibilityLevel\(SKIP_ALL\)/.test(downloadsSrc),
  'DownloadSheet backdrop Stack must set .accessibilityLevel(SKIP_ALL)',
);
assert.ok(
  titleMoreSrc.includes('SKIP_ONE') && /\.onClick\(\(\) => \{\}\)\s*\.accessibilityLevel\(SKIP_ONE\)/.test(titleMoreSrc),
  'TitleMore.ets empty backdrop click blocker must set .accessibilityLevel(SKIP_ONE) so it is not an unlabelled control',
);
assert.ok(
  profileMenuSrc.includes("holdBack?.(") && profileMenuSrc.includes("'profile-menu'"),
  'ProfileMenu.ets must register scoped holdBack for internal locked/confirm/managing states',
);

// HM2: ProfileMenu.ets must mirror ICON_LEAVE in RTL (matching Android icon_leave autoMirrored).
assert.ok(
  /sheetRow\(ICON_LEAVE[\s\S]*?,\s*true\)/.test(profileMenuSrc)
    && /sheetRow\([^\n]*mirror:\s*boolean/.test(profileMenuSrc)
    && profileMenuSrc.includes('.scale(this.seen.rtl && mirror ? { x: -1 } : { x: 1 })'),
  'ProfileMenu.ets must mirror ICON_LEAVE in RTL without flipping symmetric icons',
);

// HM3: Offline Arabic cold start sets offlineLanguage/rtl in Host/Ports, uses offlineWords in counted() and lettersHeld().
assert.ok(
  portsSrc.includes('offlineLanguage: string = \'\';')
    && portsSrc.includes('made.offlineLanguage = this.offlineLanguage;')
    && hostSrc.includes('this.seen.offlineLanguage =')
    && hostSrc.includes('this.seen.rtl ='),
  'Ports.ets and Host.ets must propagate offlineLanguage and cold-start rtl without mutating seen.language',
);

// HM4: Downloads.ets episodeMark must take (seen, episode) and format with title.season.number & title.episode.
assert.ok(
  downloadsSrc.includes('export function episodeMark(seen: Seen, episode: EpisodeRef): string')
    && !downloadsSrc.includes("'S' + number(episode.season)"),
  'Downloads.ets episodeMark must use strings/ localization instead of hardcoded S:E',
);

// HM6: Verify measured WCAG 2.1 luminance findings for shared color tokens (reported in Shared-File Requests).
function relLum(hex) {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) =>
    v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4),
  );
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function contrast(a, b) {
  const la = relLum(a);
  const lb = relLum(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}
assert.ok(contrast(brandJson.colors.join, brandJson.colors.sheet_phone) < 4.5, 'HM6: JOIN on SHEET_FILL < 4.5:1');
assert.ok(contrast(brandJson.colors.accent, brandJson.colors.surface) < 4.5, 'HM6: ACCENT on PLATE < 4.5:1');
assert.ok(contrast(brandJson.colors.text, brandJson.colors.accent) < 4.5, 'HM6: INK on ACCENT < 4.5:1');
assert.ok(contrast(brandJson.colors.text, brandJson.colors.join) < 4.5, 'HM6: INK on JOIN < 4.5:1');

// Compile & run pure runtime checks (Words.ets, Theme.ets, episodeMark, Host LIFO holdBack).
const out = mkdtempSync(join(tmpdir(), 'harmony-review-words-'));
try {
  const wordsClean = wordsSrc
    .replace(/^import\s+\{[^}]*\}\s+from\s+['"][^'"]+['"];\r?\n?/gm, '')
    .replace(/\bSeen\b/g, 'any');
  const themeClean = themeSrc
    .replace(/^import\s+\{[^}]*\}\s+from\s+['"][^'"]+['"];\r?\n?/gm, '')
    .replace(/\bSeen\b/g, 'any');

  // Extract Host holdBack/systemBack logic verbatim to verify stacked owner-scoped Back precedence.
  const holdBackStart = hostSrc.indexOf('private backStack:');
  const holdBackEnd = hostSrc.indexOf('private readonly offlineWordsByLanguage');
  assert.ok(holdBackStart !== -1 && holdBackEnd > holdBackStart);
  const sysBackStart = hostSrc.indexOf('systemBack(): boolean {');
  const sysBackEnd = hostSrc.indexOf('shown(visible: boolean)');
  assert.ok(sysBackStart !== -1 && sysBackEnd > sysBackStart);

  const harnessTs = [
    'enum TextAlign { Start = "start", End = "end" }',
    'interface BackHandlerEntry { owner: string; fn: () => boolean; }',
    'interface Seen { brand: string; server: string; language: string; offlineLanguage: string; rtl: boolean; words: Record<string, string>; offlineWords: Record<string, string>; }',
    'type EpisodeRef = { season: number; episode: number };',
    builtInSrc,
    releaseDaysSrc,
    wordsClean,
    themeClean,
    extractFunction(downloadsSrc, 'episodeMark'),
    'export class BackHarness {',
    '  seen: { route: { target: string } | null } = { route: null };',
    '  trail: string[] = ["/home"];',
    '  backs: number = 0;',
    hostSrc.slice(holdBackStart, holdBackEnd),
    hostSrc.slice(sysBackStart, sysBackEnd),
    '  private back(): void { this.trail.pop(); this.backs++; }',
    '  private act(_a: unknown): void {}',
    '}',
    'function stopAction(): unknown { return {}; }',
  ].join('\n\n');

  const tsPath = join(out, 'harness.ts');
  writeFileSync(tsPath, harnessTs);
  execFileSync('tsc', ['--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', out, tsPath], { stdio: 'inherit' });
  const mod = await import(pathToFileURL(join(out, 'harness.js')).href);

  // HM1 runtime: owner-scoped LIFO holdBack stack prevents disappearing sibling from clearing top overlay handler.
  const bh = new mod.BackHarness();
  let homeHandled = false;
  let editHandled = false;
  bh.holdBack(() => { homeHandled = true; return false; }, 'home');
  bh.holdBack(() => { editHandled = true; return true; }, 'default');
  // Unmounting Home later clears only 'home', leaving 'default' active!
  bh.holdBack(null, 'home');
  assert.equal(bh.systemBack(), true);
  assert.equal(editHandled, true, 'HM1: default overlay handler must remain active after home clears its own scope');
  assert.equal(homeHandled, false, 'HM1: cleared home handler must not run');
  // Mounting Downloads over Home, then disappearing Downloads pops back to Home's handler.
  let dlClosed = false;
  bh.holdBack(() => { homeHandled = true; return true; }, 'home');
  bh.holdBack(() => { dlClosed = true; return true; }, 'downloads');
  assert.equal(bh.systemBack(), true);
  assert.equal(dlClosed, true);
  bh.holdBack(null, 'downloads');
  assert.equal(bh.systemBack(), true);
  assert.equal(homeHandled, true, 'HM1: Home handler underneath resumes once Downloads unmounts');

  // HM3 runtime: cold-start offline Arabic (`words = {}`, `language = ''`, `offlineLanguage = 'ar'`).
  const offlineArSeen = {
    brand: brandJson.name,
    server: '',
    language: '',
    offlineLanguage: 'ar',
    rtl: true,
    words: {},
    offlineWords: mod.BUILT_IN_WORDS.ar,
  };
  mod.Speaking.read(offlineArSeen);
  assert.equal(mod.Speaking.code, 'ar', 'HM3: Speaking.code must fall back to offlineLanguage when words/language not yet fetched');
  assert.equal(mod.Speaking.digits, 'arab', 'HM3: Arabic offline digits must resolve to arab');
  assert.equal(mod.brandFont(offlineArSeen, 400), '', 'HM3: Arabic offline text must use system font rather than Latin-only inter-400');

  // counted() plural fallback to seen.offlineWords when seen.words lacks the key.
  const offlineCountSeen = {
    ...offlineArSeen,
    offlineWords: { ...mod.BUILT_IN_WORDS.ar, 'title.season.two': arWords['title.season.two'], 'title.season.other': arWords['title.season.other'] },
  };
  assert.equal(mod.counted(offlineCountSeen, 'title.season', 2), arWords['title.season.two']);

  // HM4 runtime: episodeMark in English and Arabic with title.season.number and title.episode.
  const enSeen = {
    brand: brandJson.name,
    server: '',
    language: 'en',
    offlineLanguage: 'en',
    rtl: false,
    words: enWords,
    offlineWords: mod.BUILT_IN_WORDS.en,
  };
  mod.Speaking.read(enSeen);
  assert.equal(mod.episodeMark(enSeen, { season: 1, episode: 2 }), 'Season \u20681\u2069 · Episode \u20682\u2069');

  const arSeen = {
    brand: brandJson.name,
    server: '',
    language: 'ar',
    offlineLanguage: 'ar',
    rtl: true,
    words: arWords,
    offlineWords: mod.BUILT_IN_WORDS.ar,
  };
  mod.Speaking.read(arSeen);
  const arEp = mod.episodeMark(arSeen, { season: 1, episode: 2 });
  assert.ok(!arEp.includes('S') && !arEp.includes('E'), `must not contain S:E, got ${arEp}`);
  assert.ok(arEp.includes('١') && arEp.includes('٢'), `must localize digits in Arabic episodeMark, got ${arEp}`);

  // When offline before title.episode is added to built-in.txt, gracefully return localized season without dangling separator.
  mod.Speaking.read(offlineArSeen);
  assert.equal(mod.episodeMark(offlineArSeen, { season: 3, episode: 4 }), arWords['title.season.number'].replace('{n}', '\u2068٣\u2069'));

  console.log('Harmony review-words High & Medium checks passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
