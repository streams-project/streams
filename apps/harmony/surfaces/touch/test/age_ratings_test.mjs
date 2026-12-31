// What a profile may watch up to: the levels, their words, and what a change asks of the server
// before it is kept. Mirrors Android `profiles/AgeRatings.kt` and iPhone `profiles/AgeRatings.swift`.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-age-ratings-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2017', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../AgeRatings.ts', import.meta.url)),
  ], { stdio: 'inherit' });

  const { ageLevels, ageWording, AgeLimit } =
    await import(pathToFileURL(join(out, 'AgeRatings.js')).href);

  assert.deepEqual(ageLevels(false), ['U', 'PG', '12', '15', '18']);
  assert.deepEqual(ageLevels(true), ['U', 'PG']);
  assert.deepEqual(ageWording('12', false), { name: 'profile.age.limit', help: 'profile.age.limit.help', age: '12' });
  assert.deepEqual(ageWording('18', false), { name: 'profile.age.18', help: 'profile.age.18.help', age: '' });
  assert.deepEqual(ageWording('PG', true), { name: 'profile.age.kids', help: 'profile.age.kids.help', age: '' });

  function harness() {
    const puts = [];
    const confirms = [];
    const views = [];
    const limit = new AgeLimit({
      put: (next, done) => puts.push({ next, done }),
      confirm: (password, done) => confirms.push({ password, done }),
      onView: (view) => views.push(view),
    });
    return { limit, puts, confirms, last: () => views[views.length - 1] };
  }

  // Nothing is sent before the server has said what it keeps.
  {
    const h = harness();
    h.limit.pick('12');
    assert.equal(h.puts.length, 0);
    assert.equal(h.limit.view().rating, '');
  }

  // A pick is sent with the blocked titles as they were, and shown while it is on its way.
  {
    const h = harness();
    h.limit.hold({ age_rating: '18', blocked_titles: ['tv:7'] });
    assert.equal(h.last().rating, '18');
    h.limit.pick('12');
    assert.deepEqual(h.puts[0].next, { age_rating: '12', blocked_titles: ['tv:7'] });
    assert.equal(h.last().rating, '12');
    h.limit.pick('15');
    assert.equal(h.puts.length, 1, 'one change at a time');
    h.puts[0].done(204);
    assert.equal(h.last().rating, '12');
    assert.equal(h.last().failed, '');
    h.limit.pick('12');
    assert.equal(h.puts.length, 1, 'the level already kept is not sent again');
  }

  // A refusal puts the kept level back and says so.
  {
    const h = harness();
    h.limit.hold({ age_rating: '18', blocked_titles: [] });
    h.limit.pick('U');
    h.puts[0].done(500);
    assert.equal(h.last().rating, '18');
    assert.equal(h.last().failed, 'error.try_again');
    assert.equal(h.last().asking, false);
  }

  // A 403 asks for the account's password, confirms it, and sends the change again, once.
  {
    const h = harness();
    h.limit.hold({ age_rating: '12', blocked_titles: [] });
    h.limit.pick('15');
    h.puts[0].done(403);
    assert.equal(h.last().asking, true);
    assert.equal(h.last().rating, '12');
    assert.equal(h.last().failed, '');
    h.limit.password('');
    assert.equal(h.confirms.length, 0);
    h.limit.password('wrong');
    assert.equal(h.last().busy, true);
    h.limit.password('wrong');
    assert.equal(h.confirms.length, 1);
    h.confirms[0].done(403);
    assert.equal(h.last().asking, true);
    assert.equal(h.last().busy, false);
    assert.equal(h.last().refused, 'error.sign_in');
    h.limit.password('right');
    assert.equal(h.last().refused, '');
    h.confirms[1].done(0);
    assert.equal(h.last().refused, 'error.no_server');
    h.limit.password('right');
    h.confirms[2].done(204);
    assert.equal(h.last().asking, false);
    assert.equal(h.puts.length, 2);
    assert.deepEqual(h.puts[1].next, { age_rating: '15', blocked_titles: [] });
    h.puts[1].done(403);
    assert.equal(h.last().asking, false, 'not asked twice');
    assert.equal(h.last().failed, 'error.try_again');
    assert.equal(h.last().rating, '12');
  }

  // Leaving the password step drops the change, and a confirmation that comes late sends nothing.
  {
    const h = harness();
    h.limit.hold({ age_rating: '12', blocked_titles: [] });
    h.limit.pick('15');
    h.puts[0].done(403);
    h.limit.password('right');
    h.limit.dismiss();
    assert.equal(h.last().asking, false);
    assert.equal(h.last().busy, false);
    h.confirms[0].done(204);
    assert.equal(h.puts.length, 1);
    assert.equal(h.last().rating, '12');
  }

  // The editor reads what the server keeps, and writes it back.
  const screen = readFileSync(new URL('../ProfileEdit.ets', import.meta.url), 'utf8').replace(/\/\/.*$/gm, '');
  const editor = screen.slice(screen.indexOf('export struct EditProfileScreen'));
  const limits = "'/v1/profiles/' + encodeURIComponent(this.start.id) + '/limits'";
  assert.ok(editor.includes('this.shell.ask(' + limits), 'the limits are asked for');
  assert.ok(editor.includes("this.shell.send('PUT', " + limits + ', encodeProfileLimits(limits)'), 'and written back');
  assert.ok(editor.includes("this.shell.send('POST', '/v1/auth/confirm', encodeConfirm(password)"), 'after the password');

  // The main page has one card for the age rating; the Kids switch is on the page it opens.
  const main = editor.slice(editor.indexOf('  build() {'), editor.indexOf('  optionCard(icon'));
  assert.ok(main.includes('ICON_REPORT'), 'the card is on the main page');
  // A builder keeps the words it was first handed, so the card is rebuilt when they change.
  assert.ok(main.includes('ForEach(this.ageCard()'), 'and is made again for a new level');
  assert.ok(!main.includes("'profile.add.kids'"), 'and the switch is not');
  const page = editor.slice(editor.indexOf('  agePageOverlay() {'), editor.indexOf('  agePasswordOverlay() {'));
  assert.ok(page.includes("'profile.add.kids'") && page.includes('!this.start.main'), 'but on the age page');

  // Back leaves the password step before the age page.
  const back = editor.slice(editor.indexOf('private handleBack()'), editor.indexOf('private handleBack()') + 500);
  assert.ok(back.indexOf('this.age?.dismiss()') > 0
    && back.indexOf('this.age?.dismiss()') < back.indexOf('this.showAges = false'));

  console.log('age ratings: ok');
} finally {
  rmSync(out, { recursive: true, force: true });
}
