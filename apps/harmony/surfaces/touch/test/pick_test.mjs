import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = fileURLToPath(new URL('../../../../..', import.meta.url));
const out = mkdtempSync(join(tmpdir(), 'harmony-pick-'));
try {
  // Mirror the relative import `../../contract/contract` so `Pick.ets` compiles untouched as `.ts`.
  const srcTouch = join(out, 'src', 'surfaces', 'touch');
  const srcContract = join(out, 'src', 'contract');
  mkdirSync(srcTouch, { recursive: true });
  mkdirSync(srcContract, { recursive: true });
  copyFileSync(
    join(repoRoot, 'platform', 'contract', 'generated', 'types', 'contract.ts'),
    join(srcContract, 'contract.ts'),
  );
  const pickSource = readFileSync(
    join(repoRoot, 'apps', 'harmony', 'surfaces', 'touch', 'Pick.ets'),
    'utf8',
  );
  writeFileSync(join(srcTouch, 'Pick.ts'), pickSource);

  const built = join(out, 'built');
  execFileSync('tsc', [
    '--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', built,
    join(srcTouch, 'Pick.ts'),
  ], { stdio: 'inherit' });

  const { bare, tall, wide } = await import(
    pathToFileURL(join(built, 'surfaces', 'touch', 'Pick.js')).href
  );

  const backdrops = [
    { role: 'backdrop', url: 'https://img.example/w1280.jpg', width: 1280 },
    { role: 'backdrop', url: 'https://img.example/w780.jpg', width: 780 },
    { role: 'backdrop', url: 'https://img.example/w500.jpg', width: 500 },
  ];

  // Required widths: 400 -> 500, 600 -> 780, 1000 -> 1280, 1600 -> 1280 (never upscale).
  assert.equal(wide(backdrops, 400), 'https://img.example/w500.jpg');
  assert.equal(wide(backdrops, 600), 'https://img.example/w780.jpg');
  assert.equal(wide(backdrops, 1000), 'https://img.example/w1280.jpg');
  assert.equal(wide(backdrops, 1600), 'https://img.example/w1280.jpg');

  // No widths given: take first of role.
  const unsized = [
    { role: 'backdrop', url: 'https://img.example/first.jpg' },
    { role: 'backdrop', url: 'https://img.example/second.jpg' },
  ];
  assert.equal(wide(unsized, 400), 'https://img.example/first.jpg');
  assert.equal(wide(unsized, 1600), 'https://img.example/first.jpg');

  // Single picture only.
  const single = [{ role: 'backdrop', url: 'https://img.example/only.jpg', width: 780 }];
  assert.equal(wide(single, 400), 'https://img.example/only.jpg');
  assert.equal(wide(single, 1600), 'https://img.example/only.jpg');

  // tall() fallback to wide() preserves needed width; bare() selects art by width.
  assert.equal(tall(backdrops, 357), 'https://img.example/w500.jpg');
  assert.equal(tall(backdrops, 700), 'https://img.example/w780.jpg');
  assert.equal(tall(backdrops, 1100), 'https://img.example/w1280.jpg');

  const arts = [
    { role: 'art', url: 'https://img.example/art1280.jpg', width: 1280 },
    { role: 'art', url: 'https://img.example/art500.jpg', width: 500 },
  ];
  assert.equal(bare(arts, 400), 'https://img.example/art500.jpg');
  assert.equal(bare(arts, 1200), 'https://img.example/art1280.jpg');

  console.log('Harmony Pick right-sized picture tests passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
