// Falsifiable tests for decoded PixelMap refcounting, byte budget eviction, and low-memory trimming.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = fileURLToPath(new URL('../../../..', import.meta.url));
const harmonyDir = join(repoRoot, 'apps', 'harmony');
const cacheTsPath = join(harmonyDir, 'adapters', 'PictureCache.ts');

assert.ok(existsSync(cacheTsPath), 'adapters/PictureCache.ts must exist');

const imagePicturesSrc = readFileSync(join(harmonyDir, 'adapters', 'ImagePictures.ets'), 'utf8');
const picturesSrc = readFileSync(join(harmonyDir, 'surfaces', 'touch', 'Pictures.ets'), 'utf8');
const doorSrc = readFileSync(join(harmonyDir, 'surfaces', 'touch', 'Door.ets'), 'utf8');
const portsSrc = readFileSync(join(harmonyDir, 'ports', 'Ports.ets'), 'utf8');
const abilitySrc = readFileSync(join(harmonyDir, 'app', 'entry', 'src', 'main', 'ets', 'entryability', 'EntryAbility.ets'), 'utf8');
const indexSrc = readFileSync(join(harmonyDir, 'app', 'entry', 'src', 'main', 'ets', 'pages', 'Index.ets'), 'utf8');

assert.ok(portsSrc.includes('drop?: () => void;'), 'Ports.ets Painted must include optional drop lease callback');
assert.ok(
  imagePicturesSrc.includes('PictureCache')
    && imagePicturesSrc.includes('onMemoryLevel(')
    && imagePicturesSrc.includes('getPixelBytesNumber'),
  'ImagePictures.ets must back decoded PixelMaps with PictureCache and onMemoryLevel trimming',
);
assert.ok(
  picturesSrc.includes('paintedDrop') && doorSrc.includes('letteringDrop'),
  'Art (Pictures.ets) and DoorTitle (Door.ets) must track and call Painted.drop() leases',
);
assert.ok(
  abilitySrc.includes('onMemoryLevel(') && indexSrc.includes('onMemoryLevel('),
  'EntryAbility.ets and Index.ets must forward system memory pressure to ImagePictures',
);

const out = mkdtempSync(join(tmpdir(), 'harmony-picture-cache-'));
try {
  execFileSync('tsc', ['--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', out, cacheTsPath], { stdio: 'inherit' });
  const { PictureCache, pictureKey } = await import(pathToFileURL(join(out, 'PictureCache.js')).href);

  // Key normalizes whitespace and pixel rounding consistently.
  assert.equal(pictureKey(' https://img/a.jpg ', 119.4, 166.6), 'https://img/a.jpg|119x167');
  assert.equal(pictureKey('https://img/a.jpg', 0, 0), 'https://img/a.jpg|0x0');

  const freed = [];
  let nextId = 1;
  const makePic = (tag) => ({ id: nextId++, tag });
  const cache = new PictureCache(1000, (pic) => freed.push(pic.tag));

  // 1 & 2. Two views of one picture: shared instance, single byte entry, refs == 2.
  const kA = pictureKey('https://img/posterA.jpg', 300, 450);
  const pmA = makePic('A');
  const view1 = cache.insertAndAcquire(kA, pmA, 500);
  assert.equal(cache.refsOf(kA), 1);
  assert.equal(cache.byteCount(), 500);

  const view2 = cache.acquire(kA, false);
  assert.notEqual(view2, null, 'second view must hit decoded cache');
  assert.equal(view2.picture, pmA, 'second view must reuse same decoded PixelMap');
  assert.equal(cache.refsOf(kA), 2);
  assert.equal(cache.byteCount(), 500, 'shared picture must count bytes once');

  // 3. One leaves: refs drops 2 -> 1, must NOT free! Double-release is idempotent.
  view1.release();
  view1.release();
  assert.equal(cache.refsOf(kA), 1);
  assert.deepEqual(freed, [], 'must not release while second view is still shown');

  // Second view leaves -> refs == 0, remains warm in cache for returning row!
  view2.release();
  assert.equal(cache.refsOf(kA), 0);
  assert.deepEqual(freed, [], 'idle entry under byte limit stays cached for scroll-back');
  assert.equal(cache.entryCount(), 1);
  assert.equal(cache.byteCount(), 500);

  // Returning row acquires A again -> no re-decode needed!
  const returningView = cache.acquire(kA, false);
  assert.notEqual(returningView, null);
  assert.equal(returningView.picture, pmA);
  assert.equal(cache.refsOf(kA), 1);

  // 4. Limit reached (maxBytes = 1000), NEVER free a picture still shown!
  // Currently A (500 B, refs=1, SHOWN!) is oldest. Add B (400 B, then leaves -> idle), then C (400 B).
  const kB = pictureKey('https://img/posterB.jpg', 300, 450);
  const pmB = makePic('B');
  const viewB = cache.insertAndAcquire(kB, pmB, 400);
  viewB.release(); // B is now idle (refs=0), A is still shown (refs=1) and OLDER than B!
  assert.equal(cache.byteCount(), 900);

  const kC = pictureKey('https://img/posterC.jpg', 300, 450);
  const pmC = makePic('C');
  const viewC = cache.insertAndAcquire(kC, pmC, 400);
  // Adding C (400) exceeds 1000 -> LRU scan MUST skip shown A (refs=1) and evict idle B (refs=0)!
  assert.deepEqual(freed, ['B'], 'LRU eviction must skip shown A (refs=1) and evict idle B');
  assert.equal(cache.refsOf(kA), 1);
  assert.equal(cache.refsOf(kB), 0);
  assert.equal(cache.byteCount(), 900, 'A (500) + C (400) = 900 B');

  // If ALL active shown pictures exceed 1000 B simultaneously, NONE are freed while shown.
  const kD = pictureKey('https://img/posterD.jpg', 300, 450);
  const pmD = makePic('D');
  const viewD = cache.insertAndAcquire(kD, pmD, 300);
  assert.deepEqual(freed, ['B'], 'must not free shown A or C even when budget exceeded');
  assert.equal(cache.byteCount(), 1200);

  // As soon as D leaves (refs -> 0), idle excess over 1000 B is trimmed immediately!
  viewD.release();
  assert.deepEqual(freed, ['B', 'D'], 'leaving while over byte budget immediately frees idle excess');
  assert.equal(cache.byteCount(), 900);

  // Release C so C becomes idle (400 B), keep A shown (refs=1, 500 B).
  viewC.release();
  assert.equal(cache.refsOf(kA), 1);
  assert.equal(cache.refsOf(kC), 0);

  // 5. Low memory: frees idle entries while NEVER freeing shown entries (refs > 0).
  const kE = pictureKey('https://img/posterE.jpg', 300, 450);
  const viewE = cache.insertAndAcquire(kE, makePic('E'), 100);
  viewE.release(); // idle C (400) and E (100), shown A (500) -> 1000 B total
  cache.onMemoryLevel(0); // MODERATE -> target <= 500 B -> frees idle C (400) & E (100) or half, stops at shown A
  assert.ok(freed.includes('C') || freed.includes('E'), 'moderate memory trims idle entries');
  assert.ok(!freed.includes('A'), 'moderate memory never frees shown A');

  // Add another idle item F (200 B) then trigger LOW (1): every idle item freed, shown A stays!
  const kF = pictureKey('https://img/posterF.jpg', 300, 450);
  const viewF = cache.insertAndAcquire(kF, makePic('F'), 200);
  viewF.release();
  cache.onMemoryLevel(1); // LOW -> evicts all idle (refs == 0)
  assert.equal(cache.acquire(kF, false), null, 'LOW memory must flush idle F');
  assert.equal(cache.acquire(kC, false), null, 'LOW memory must flush idle C');
  assert.ok(!freed.includes('A'), 'LOW memory must never free still-shown A');
  assert.equal(cache.byteCount(), 500, 'only shown A remains in cache');

  // Oversized single bitmap (> maxBytes): kept while shown, freed immediately on release without evicting cache.
  const kHuge = pictureKey('https://img/huge.jpg', 2000, 2000);
  const viewHuge = cache.insertAndAcquire(kHuge, makePic('HUGE'), 1500);
  assert.ok(!freed.includes('HUGE'), 'oversized picture kept while shown');
  viewHuge.release();
  assert.ok(freed.includes('HUGE'), 'oversized picture freed immediately when last viewer leaves');

  // Coalesced concurrent viewers + pixel upgrade replacement keeps old viewer alive until its lease drops.
  const kCo = pictureKey('https://img/billboard.jpg', 1000, 560);
  const pmCo1 = makePic('CO1');
  const [coView1, coView2] = cache.insertAndAcquireMany(kCo, pmCo1, 300, undefined, 2);
  assert.equal(cache.refsOf(kCo), 2);
  assert.equal(cache.acquire(kCo, true), null, 'missing tint pixels forces upgraded decode');
  const pmCo2 = makePic('CO2');
  const coPxView = cache.insertAndAcquire(kCo, pmCo2, 300, new Uint8Array([1, 2, 3, 4]));
  assert.ok(!freed.includes('CO1'), 'replaced entry stays alive while two old viewers hold leases');
  coView1.release();
  assert.ok(!freed.includes('CO1'), 'one old viewer left, second still holds CO1');
  coView2.release();
  assert.ok(freed.includes('CO1'), 'CO1 freed only once its last viewer released');
  coPxView.release();

  returningView.release();
  console.log('Harmony PictureCache refcounting, byte limit, and low-memory checks passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
