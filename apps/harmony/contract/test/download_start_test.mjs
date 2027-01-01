import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { setImmediate } from 'node:timers/promises';
import { runInNewContext } from 'node:vm';

const source = readFileSync(new URL('../../adapters/RequestDownloads.ets', import.meta.url), 'utf8')
  .replace(/^import[\s\S]*?;\n/gm, '')
  .replace('export class RequestDownloads', 'class RequestDownloads');

function deferred() {
  let resolve;
  const promise = new Promise(done => { resolve = done; });
  return { promise, resolve };
}

for (const pending of ['renew', 'refusal', 'create']) {
  for (const action of ['pause', 'remove']) {
    const gate = deferred();
    const entered = deferred();
    const reports = [];
    let started = 0;
    let created = 0;
    let removed = 0;
    function answer(stage, value) {
      if (pending !== stage) return Promise.resolve(value);
      entered.resolve();
      return gate.promise.then(() => value);
    }

    const files = {
      wholes: () => [],
      renew: () => answer('renew', false),
      refusal: () => answer('refusal', null),
      began() {},
      landing: () => '/test/landing',
      remove() {},
    };
    const agent = {
      Action: { DOWNLOAD: 0 },
      Mode: { BACKGROUND: 0 },
      Network: { ANY: 0 },
      create() {
        created += 1;
        return answer('create', { tid: 'test', on() {}, start() { started += 1; } });
      },
      async remove() { removed += 1; },
    };
    const RequestDownloads = runInNewContext(
      stripTypeScriptTypes(source) + '\nRequestDownloads',
      {
        KeptFiles: function () { return files; },
        makeOrder: key => ({ key, bytes: 100 }),
        request: { agent },
      },
    );
    const port = new RequestDownloads('/test', () => ({}));
    port.listen((...args) => reports.push(args));
    port.start('film', {});
    await entered.promise;
    port[action]('film');
    gate.resolve();
    await setImmediate();

    assert.equal(started, 0, `${action} during ${pending} started the download`);
    assert.equal(created, pending === 'create' ? 1 : 0);
    assert.equal(removed, pending === 'create' ? 1 : 0);
    assert.deepEqual(reports, []);
  }
}

console.log('Harmony stop during download start passed');
