import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-new-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2017', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../ReleaseDays.ts', import.meta.url)),
    fileURLToPath(new URL('../NewLines.ts', import.meta.url)),
  ], { stdio: 'inherit' });
  const { newLines, litPart, pillArt } = await import(pathToFileURL(join(out, 'NewLines.js')).href);

  const { dayOf, needsYear } = await import(pathToFileURL(join(out, 'ReleaseDays.js')).href);
  const today = dayOf('2026-03-31');
  assert.equal(needsYear(dayOf('2027-02-28'), today), false);
  assert.equal(needsYear(dayOf('2027-03-01'), today), true);
  assert.equal(needsYear(dayOf('2028-02-29'), dayOf('2027-03-31')), false);
  assert.equal(dayOf('2027-02-29'), null);
  assert.equal(dayOf('2026-12-24junk'), null);

  const parts = [
    { id: 'coming', titles: ['movie:1', 'tv:2', 'movie:1'] },
    { id: 'empty', titles: [] },
    { id: 'watching', titles: ['movie:1', 'movie:3'] },
    { id: 'top', titles: ['tv:4'] },
  ];
  const lines = newLines(parts);
  assert.deepEqual(lines.map((line) => line.key), [
    'coming|movie:1', 'coming|tv:2',
    'watching', 'watching|movie:1', 'watching|movie:3',
    'top', 'top|tv:4',
  ], 'the first section has no name, an empty one nothing, and a title twice in a section is one line');
  assert.equal(new Set(lines.map((line) => line.key)).size, lines.length, 'no two lines share a key');

  assert.equal(litPart(lines, 0, false), 0, 'on opening the first section is lit, though the next is in view');
  assert.equal(litPart(lines, 1, false), 0);
  assert.equal(litPart(lines, 2, false), 2, 'the name of a section is already that section');
  assert.equal(litPart(lines, 4, false), 2);
  assert.equal(litPart(lines, 4, true), 3, 'a last section too short to reach the top is lit at the end');
  assert.equal(litPart(lines, 99, false), 0);
  assert.equal(litPart([], 0, false), -1);

  assert.equal(pillArt('ranked', 'new.coming'), 'flame');
  assert.equal(pillArt('row', 'new.coming'), 'calendar');
  assert.equal(pillArt('row', 'worth_the_wait'), 'calendar');
  assert.equal(pillArt('row', 'new.popular'), 'spark');
  console.log('New & Popular: one list, the pill of the section in view');
} finally {
  rmSync(out, { recursive: true, force: true });
}
