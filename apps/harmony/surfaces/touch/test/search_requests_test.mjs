import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-search-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2017', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../SearchRequests.ts', import.meta.url)),
  ], { stdio: 'inherit' });
  const {
    SearchRequests,
    SEARCH_RECOMMENDATIONS_PATH,
    recommendStatus,
    pickRecommendedIndex,
    dedupeOrder,
    recommendationTitle,
  } = await import(pathToFileURL(join(out, 'SearchRequests.js')).href);
  const pending = [];
  const received = [];
  const requests = new SearchRequests();
  const ask = (path, reply) => pending.push({ path, reply });
  const accept = (status) => received.push(status);

  requests.send(ask, '/v1/search?q=old', accept);
  requests.invalidate();
  requests.send(ask, '/v1/search?q=new', accept);
  requests.send(ask, '/v1/search/suggest?q=new', accept);
  pending[1].reply(200, new ArrayBuffer(0));
  pending[0].reply(503, new ArrayBuffer(0));
  pending[2].reply(201, new ArrayBuffer(0));
  assert.deepEqual(received, [200, 201], 'only requests for the current edit can update the view');

  requests.send(ask, '/v1/search?q=new', accept);
  requests.invalidate();
  pending[3].reply(200, new ArrayBuffer(0));
  assert.deepEqual(received, [200, 201], 'leaving or clearing search invalidates pending work');

  // Pre-query recommendations come from /v1/screens/search, never /v1/screens/home.
  assert.equal(SEARCH_RECOMMENDATIONS_PATH, '/v1/screens/search');
  assert.equal(recommendStatus(200, true), 'ready');
  assert.equal(recommendStatus(404, false), 'unavailable', '404 omits recommendations without error or home fallback');
  assert.equal(recommendStatus(503, false), 'failed');
  assert.equal(recommendStatus(0, false), 'failed');
  assert.equal(recommendStatus(200, false), 'failed');

  assert.equal(pickRecommendedIndex(['other', 'recommended', 'tail']), 1, 'prefers section id recommended');
  assert.equal(pickRecommendedIndex(['first', 'second']), 0, 'falls back to first section when id differs');
  assert.equal(pickRecommendedIndex([]), -1);

  const twentyFour = Array.from({ length: 24 }, (_, i) => `movie:${i + 1}`);
  assert.deepEqual(
    dedupeOrder([...twentyFour, 'movie:1', 'movie:24']),
    twentyFour.map((_, i) => i),
    'keeps server order and all 24 titles without slicing to 12',
  );

  assert.equal(recommendationTitle('Your Search Recommendations', 'fallback'), 'Your Search Recommendations');
  assert.equal(recommendationTitle('   ', 'fallback'), 'fallback');
  assert.equal(recommendationTitle(undefined, 'fallback'), 'fallback');

  const searchSrc = readFileSync(fileURLToPath(new URL('../Search.ets', import.meta.url)), 'utf8');
  assert.ok(!searchSrc.includes('/v1/screens/home'), 'Search.ets must not fall back to /v1/screens/home');
  assert.ok(searchSrc.includes('SEARCH_RECOMMENDATIONS_PATH'), 'Search.ets must load SEARCH_RECOMMENDATIONS_PATH');

  console.log('Harmony search request lifetime and recommendations passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
