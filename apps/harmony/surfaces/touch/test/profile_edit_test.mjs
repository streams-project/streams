import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const out = mkdtempSync(join(tmpdir(), 'harmony-profile-edit-'));
try {
  execFileSync('tsc', [
    '--strict', '--target', 'ES2017', '--module', 'CommonJS', '--outDir', out,
    fileURLToPath(new URL('../../../contract/wire_tables.ts', import.meta.url)),
    fileURLToPath(new URL('../../../contract/wire.ts', import.meta.url)),
    fileURLToPath(new URL('../ProfileEditSave.ts', import.meta.url)),
  ], { stdio: 'inherit' });

  const { decode } = await import(pathToFileURL(join(out, 'contract/wire.js')).href);
  const {
    encodeProfilePatch,
    ProfileEditSaver,
  } = await import(pathToFileURL(join(out, 'surfaces/touch/ProfileEditSave.js')).href);

  function decodeUpdate(buf) {
    return decode('contract.v1.ProfileUpdate', buf);
  }

  function makeHarness(overrides = {}, isActive = false) {
    const start = {
      id: 'p2',
      name: 'Rose',
      kids: false,
      main: false,
      language: 'en',
      avatar: '/avatars/1.webp',
      ...overrides,
    };
    const pending = [];
    const sent = [];
    const spoken = [];
    const views = [];
    let leaves = 0;
    let inFlight = 0;
    let maxInFlight = 0;

    const host = {
      patch(body, done) {
        inFlight++;
        if (inFlight > maxInFlight) maxInFlight = inFlight;
        const decoded = decodeUpdate(body);
        sent.push(decoded);
        pending.push({
          decoded,
          ok(keptOverrides = {}) {
            inFlight--;
            done({ ...start, ...keptOverrides }, '');
          },
          fail(error = 'Busy right now.') {
            inFlight--;
            done(null, error);
          },
        });
      },
      onSpeak(lang) { spoken.push(lang); },
      onLeave() { leaves++; },
      emptyNameError() { return 'Please enter your name.'; },
      onView(v) { views.push(v); },
    };

    const saver = new ProfileEditSaver(start, isActive, host);
    return {
      start,
      saver,
      pending,
      sent,
      spoken,
      views,
      get leaves() { return leaves; },
      get inFlight() { return inFlight; },
      get maxInFlight() { return maxInFlight; },
    };
  }

  // 1. Partial ProfileUpdate wire encoding: only the changed field is present.
  assert.deepEqual(decodeUpdate(encodeProfilePatch({ name: 'Rosalind' })), { name: 'Rosalind' });
  assert.deepEqual(decodeUpdate(encodeProfilePatch({ kids: true })), { kids: true });
  assert.deepEqual(decodeUpdate(encodeProfilePatch({ kids: false })), { kids: false });
  assert.deepEqual(decodeUpdate(encodeProfilePatch({ language: 'ar' })), { language: 'ar' });
  assert.deepEqual(decodeUpdate(encodeProfilePatch({ avatar: '/avatars/2.webp' })), { avatar: '/avatars/2.webp' });

  // 2. Typing does not send; Back sends only name, waits for reply, and does not re-send on disappear.
  {
    const h = makeHarness();
    h.saver.onNameInput('  Rosalind  ');
    assert.equal(h.sent.length, 0, 'nothing is sent while typing');
    h.saver.close();
    assert.equal(h.sent.length, 1);
    assert.deepEqual(h.sent[0], { name: 'Rosalind' });
    assert.equal(h.leaves, 0, 'waits for server confirmation before leaving');
    h.pending[0].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 1);
    h.saver.onDisappear();
    assert.equal(h.sent.length, 1, 'disappearing after save does not send again');
  }

  // 3. Blur saves name and stays on page; Back afterwards leaves immediately without re-sending.
  {
    const h = makeHarness();
    h.saver.setNameMax(8);
    h.saver.onNameInput('RosalindLong');
    h.saver.saveName();
    assert.deepEqual(h.sent, [{ name: 'Rosalind' }], 'name truncated to server limit');
    assert.equal(h.leaves, 0);
    h.pending[0].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 0);
    h.saver.close();
    assert.equal(h.sent.length, 1, 'kept name is not sent again');
    assert.equal(h.leaves, 1);
  }

  // 4. Blur followed immediately by Back (and reverse order) sends only ONE PATCH and leaves on reply.
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosalind');
    h.saver.saveName();
    h.saver.close();
    assert.equal(h.sent.length, 1, 'close reuses in-flight blur save');
    assert.equal(h.leaves, 0);
    h.pending[0].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 1);
  }
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosalind');
    h.saver.close();
    h.saver.saveName();
    assert.equal(h.sent.length, 1, 'blur after close does not duplicate');
    assert.equal(h.leaves, 0);
    h.pending[0].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 1);
  }

  // 5. External disappear and flushBeforeNavigate send unsaved typed name without data loss.
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosalind');
    h.saver.onDisappear();
    assert.deepEqual(h.sent, [{ name: 'Rosalind' }]);
    assert.equal(h.leaves, 0, 'disappear never calls onLeave');
    h.pending[0].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 0);
  }
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosalind');
    h.saver.markDeleted();
    h.saver.onDisappear();
    assert.equal(h.sent.length, 0, 'deleted profile is never patched on disappear');
  }

  // 6. Refused name stays visible with its error; first Back stays, second Back leaves.
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosalind');
    h.saver.close();
    h.pending[0].fail('Name is not allowed.');
    assert.equal(h.leaves, 0, 'first Back stays to show refusal');
    assert.equal(h.saver.view().name, 'Rosalind', 'refused name stays visible in the field');
    assert.equal(h.saver.view().nameError, 'Name is not allowed.');
    // Unrelated successful edit must not wipe the refused name or its error.
    h.saver.saveAvatar('/avatars/2.webp');
    h.pending[1].ok({ avatar: '/avatars/2.webp' });
    assert.equal(h.saver.view().name, 'Rosalind', 'refused name survives unrelated save');
    assert.equal(h.saver.view().nameError, 'Name is not allowed.', 'refused name error survives unrelated save');
    // Second Back leaves cleanly.
    h.saver.close();
    assert.equal(h.leaves, 1);
    assert.equal(h.sent.length, 2, 'second Back does not retry refused name');
  }

  // 7. Empty / whitespace name is refused locally, never sent, stays visible, and second Back leaves.
  {
    const h = makeHarness();
    h.saver.onNameInput('   ');
    h.saver.close();
    assert.equal(h.sent.length, 0, 'empty name is never sent');
    assert.equal(h.leaves, 0);
    assert.equal(h.saver.view().name, '   ', 'typed spaces stay visible');
    assert.equal(h.saver.view().nameError, 'Please enter your name.');
    h.saver.close();
    assert.equal(h.leaves, 1);
    assert.equal(h.sent.length, 0);
  }

  // 8. Non-name changes save immediately on change and roll back with visible error when refused.
  {
    const h = makeHarness();
    h.saver.saveKids(true);
    assert.deepEqual(h.sent, [{ kids: true }]);
    assert.equal(h.saver.view().kids, true);
    h.saver.saveKids(true); // duplicate echo from Toggle
    assert.equal(h.sent.length, 1, 'duplicate toggle echo is ignored');
    h.pending[0].fail('Busy right now.');
    assert.equal(h.saver.view().kids, false, 'refused Kids switch rolls back');
    assert.equal(h.saver.view().saveError, 'Busy right now.');
    // Turning it on again asks for true again.
    h.saver.saveKids(true);
    assert.deepEqual(h.sent[1], { kids: true });
    h.pending[1].ok({ kids: true });
    assert.equal(h.saver.view().kids, true);
    assert.equal(h.saver.view().saveError, '');
  }
  {
    const mainH = makeHarness({ main: true });
    mainH.saver.saveKids(true);
    assert.equal(mainH.sent.length, 0, 'main profile never sends kids toggle');
  }

  // 9. Language change calls onSpeak only for the active profile and never flickers mid-queue.
  {
    const inactive = makeHarness({}, false);
    inactive.saver.saveLanguage('ar');
    inactive.pending[0].ok({ language: 'ar' });
    assert.deepEqual(inactive.spoken, [], 'inactive profile does not change app language');

    const active = makeHarness({}, true);
    active.saver.saveLanguage('fr');
    active.saver.saveLanguage('ar');
    assert.equal(active.sent.length, 1, 'second language patch waits in serialized queue');
    active.pending[0].ok({ language: 'fr' });
    assert.deepEqual(active.spoken, [], 'waits for queued language before speaking');
    assert.equal(active.sent.length, 2);
    assert.deepEqual(active.sent[1], { language: 'ar' });
    active.pending[1].fail('Busy right now.');
    assert.equal(active.saver.view().language, 'fr', 'rolls back to server-confirmed fr');
    assert.equal(active.saver.view().saveError, 'Busy right now.');
    assert.deepEqual(active.spoken, ['fr'], 'speaks server-confirmed language once queue settles');
  }

  // 10. Strict FIFO serialization across mixed fields and no data loss when closing early.
  {
    const h = makeHarness();
    h.saver.saveKids(true);
    h.saver.saveAvatar('/avatars/3.webp');
    h.saver.saveLanguage('fr');
    h.saver.onNameInput('Rosalind');
    h.saver.close();

    assert.equal(h.maxInFlight, 1);
    assert.equal(h.sent.length, 1, 'only first patch is in flight');
    assert.deepEqual(h.sent[0], { kids: true });

    // Second Back while waiting leaves immediately, but queued patches MUST keep draining.
    h.saver.close();
    assert.equal(h.leaves, 1);
    h.saver.onDisappear();

    h.pending[0].ok({ kids: true });
    assert.deepEqual(h.sent[1], { avatar: '/avatars/3.webp' });
    h.pending[1].ok({ kids: true, avatar: '/avatars/3.webp' });
    assert.deepEqual(h.sent[2], { language: 'fr' });
    h.pending[2].ok({ kids: true, avatar: '/avatars/3.webp', language: 'fr' });
    assert.deepEqual(h.sent[3], { name: 'Rosalind' });
    h.pending[3].ok({ kids: true, avatar: '/avatars/3.webp', language: 'fr', name: 'Rosalind' });

    assert.equal(h.maxInFlight, 1, 'never more than one PATCH in flight');
    assert.equal(h.sent.length, 4, 'all four changes reached the server without loss');
    assert.equal(h.leaves, 1, 'onLeave called only once');
  }

  // 11. Rapid ABA name edits ("Rosa" -> "Rosalind" -> "Rosa") wait for the third reply.
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosa');
    h.saver.saveName();
    h.saver.onNameInput('Rosalind');
    h.saver.saveName();
    h.saver.onNameInput('Rosa');
    h.saver.close();

    assert.equal(h.sent.length, 1);
    assert.deepEqual(h.sent[0], { name: 'Rosa' });
    h.pending[0].ok({ name: 'Rosa' });
    assert.equal(h.leaves, 0, 'first Rosa reply must not close while newer edits are queued');
    assert.deepEqual(h.sent[1], { name: 'Rosalind' });
    h.pending[1].ok({ name: 'Rosalind' });
    assert.equal(h.leaves, 0);
    assert.deepEqual(h.sent[2], { name: 'Rosa' });
    h.pending[2].ok({ name: 'Rosa' });
    assert.equal(h.leaves, 1, 'leaves once final Rosa reply is confirmed');
  }

  // 12. Reverting back to original name while an edit is in flight still sends the revert.
  {
    const h = makeHarness();
    h.saver.onNameInput('Rosa');
    h.saver.saveName();
    h.saver.onNameInput('Rose');
    h.saver.close();

    assert.deepEqual(h.sent, [{ name: 'Rosa' }]);
    h.pending[0].ok({ name: 'Rosa' });
    assert.equal(h.leaves, 0);
    assert.deepEqual(h.sent[1], { name: 'Rose' });
    h.pending[1].ok({ name: 'Rose' });
    assert.equal(h.leaves, 1);
  }

  // 13. Rapid Kids toggles ON -> OFF -> ON: stale replies do not clobber newer intent.
  {
    const h = makeHarness();
    h.saver.saveKids(true);
    h.saver.saveKids(false);
    h.saver.saveKids(true);
    h.pending[0].fail('stale error');
    assert.equal(h.saver.view().kids, true, 'stale failure does not revert newer intent');
    assert.equal(h.saver.view().saveError, '');
    h.pending[1].ok({ kids: false });
    assert.equal(h.saver.view().kids, true, 'stale success does not overwrite newer intent');
    h.pending[2].fail('final error');
    assert.equal(h.saver.view().kids, false, 'final failure rolls back to server truth');
    assert.equal(h.saver.view().saveError, 'final error');
  }

  // 14. Source invariants on ProfileEdit.ets.
  const src = readFileSync(fileURLToPath(new URL('../ProfileEdit.ets', import.meta.url)), 'utf8');
  assert.ok(src.includes("from './Parts'"), 'ProfileEdit.ets must use shared Parts');
  assert.ok(src.includes('PageBar({'), 'ProfileEdit.ets must render PageBar');
  assert.ok(src.includes('PageSwitch({'), 'ProfileEdit.ets must render PageSwitch');
  assert.ok(src.includes('LineArrow({'), 'ProfileEdit.ets must render LineArrow');
  assert.ok(!src.includes('ICON_BACK'), 'ProfileEdit.ets must not draw its own back header');
  assert.ok(!src.includes('encodeProfileUpdate'), 'ProfileEdit.ets must send partial ProfileUpdate patches');
  assert.ok(src.includes('ProfileEditSaver'), 'ProfileEdit.ets must delegate saving to ProfileEditSaver');
  assert.ok(src.includes('.onBlur('), 'EditProfileScreen must commit name on blur');
  assert.ok(src.includes('aboutToDisappear'), 'EditProfileScreen must flush on disappear');
  assert.ok(src.includes('holdBack'), 'EditProfileScreen must intercept system Back');
  for (const [key, field] of [['autoplay_next', 'autoplayNext'], ['autoplay_previews', 'autoplayPreviews']]) {
    assert.ok(src.includes(`this.editedSettings.add(key)`), 'saving must mark the preference as edited');
    assert.match(src, new RegExp(`if \\(!this\\.editedSettings\\.has\\('${key}'\\)\\) \\{\\s*this\\.${field} = loaded\\.${key};`),
      `a delayed read must leave the edited ${key} alone`);
  }

  console.log('Harmony Edit Profile save-on-change, blur/back, refusal visibility, and serialization passed');
} finally {
  rmSync(out, { recursive: true, force: true });
}
