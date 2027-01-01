// What the player says when a viewer reports a problem, held to the website's own report
// (`apps/web/src/surfaces/report.rs`), whose expected lines these are.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-report-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2020', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../ReportRules.ts', import.meta.url)),
  ], { stdio: 'inherit' });

  const { TROUBLE_KINDS, reportDetail, reportOffered } =
    await import(pathToFileURL(join(out, 'ReportRules.js')).href);

  assert.deepEqual(TROUBLE_KINDS.map((kind) => [kind.code, kind.label]), [
    ['viewer_playback', 'settings.playback'],
    ['viewer_audio', 'player.audio'],
    ['viewer_subtitles', 'player.subtitles'],
    ['viewer_other', 'player.other'],
  ]);

  // The sheet names these as it runs, out of the word sweep's reach.
  const book = JSON.parse(readFileSync(new URL('../../../../../strings/en.json', import.meta.url), 'utf8'));
  for (const key of [...TROUBLE_KINDS.map((kind) => kind.label), 'report.problem', 'report.sent']) {
    assert.ok(book[key], key);
  }

  assert.equal(
    reportDetail('tv:102', { season: 1, episode: 3 }, 61250, 'playing'),
    'title=tv:102 episode=1x3 at_ms=61250 state=playing',
  );
  assert.equal(reportDetail('movie:205', undefined, 0, 'failed'), 'title=movie:205 at_ms=0 state=failed');
  assert.equal(reportDetail('movie:205', undefined, -40, 'paused'), 'title=movie:205 at_ms=0 state=paused');

  // Members only, and nothing is drawn before both of its own lines have arrived.
  const both = { 'report.problem': 'Report a problem', 'report.sent': 'Thanks' };
  assert.equal(reportOffered(1, both), true);
  assert.equal(reportOffered(0, both), false);
  assert.equal(reportOffered(1, { 'report.problem': 'Report a problem' }), false);

  console.log('Harmony report tests passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
