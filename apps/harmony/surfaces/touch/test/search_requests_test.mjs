import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-search-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2017', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../SearchRequests.ts', import.meta.url)),
  ], { stdio: 'inherit' });
  const { SearchRequests } = await import(pathToFileURL(join(out, 'SearchRequests.js')).href);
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
  console.log('Harmony search request lifetime passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
