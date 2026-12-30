// Save-on-change, blur/back name commit, refusal visibility, and serialized PATCH queue for
// Edit Profile on touch devices. Kept free of ArkUI so every rule is unit-tested directly
// (`test/profile_edit_test.mjs`). Mirrors Android `profiles/EditProfile.kt` and iPhone
// `profiles/EditProfile.swift`.

import { encode } from '../../contract/wire';

export const DEFAULT_PROFILE_NAME_MAX: number = 32;

/** Fields that may be sent in a partial `contract.v1.ProfileUpdate` PATCH. */
export interface ProfilePatch {
  name?: string;
  kids?: boolean;
  language?: string;
  avatar?: string;
}

/** Server-confirmed values tracked for one profile while editing. */
export interface ProfileSnapshot {
  id: string;
  name: string;
  kids: boolean;
  main: boolean;
  language: string;
  avatar: string;
}

/** Current visible fields and refusal messages for the Edit Profile screen. */
export interface ProfileEditView {
  name: string;
  kids: boolean;
  language: string;
  avatar: string;
  nameError: string;
  saveError: string;
}

/** Host callbacks supplied by `EditProfileScreen` (or a test double). */
export interface ProfileEditHost {
  /** Sends one partial `ProfileUpdate` PATCH and reports the parsed server profile or refusal. */
  patch(body: ArrayBuffer, done: (kept: ProfileSnapshot | null, error: string) => void): void;
  /** Updates the app's spoken language when the active profile's language changes. */
  onSpeak(language: string): void;
  /** Leaves the Edit Profile screen. Called at most once. */
  onLeave(): void;
  /** Localized refusal message for an empty or whitespace-only name. */
  emptyNameError(): string;
  /** Delivers updated visible state to the screen while it is still mounted. */
  onView(view: ProfileEditView): void;
}

type JobKind = 'name' | 'kids' | 'language' | 'avatar';

interface QueuedPatch {
  kind: JobKind;
  seq: number;
  patch: ProfilePatch;
  nameValue: string;
}

/**
 * Encodes a partial `contract.v1.ProfileUpdate` with only the provided fields set.
 * Unspecified fields remain absent on the wire so independent edits never overwrite one another.
 */
export function encodeProfilePatch(patch: ProfilePatch): ArrayBuffer {
  const payload: ProfilePatch = {};
  if (patch.name !== undefined) {
    payload.name = patch.name;
  }
  if (patch.kids !== undefined) {
    payload.kids = patch.kids;
  }
  if (patch.language !== undefined) {
    payload.language = patch.language;
  }
  if (patch.avatar !== undefined) {
    payload.avatar = patch.avatar;
  }
  return encode('contract.v1.ProfileUpdate', payload);
}

/**
 * Owns Edit Profile's draft values, refusal messages, and serialized PATCH queue.
 *
 * - Non-name changes (Kids, avatar, language) save immediately on change.
 * - Name edits save on blur, keyboard submit, Back/close, or external disappear.
 * - Refused name edits stay visible in the field with the refusal message beneath it; the first
 *   Back stays to show the refusal, and a second Back leaves so an offline viewer is never trapped.
 * - Refused Kids/avatar/language edits roll back to the last server-confirmed value (when no newer
 *   edit for that field is queued) and show the refusal message.
 * - All PATCH requests execute strictly one at a time in FIFO order and continue draining even
 *   after the screen closes or unmounts, preventing races and data loss.
 */
export class ProfileEditSaver {
  private readonly host: ProfileEditHost;
  private readonly main: boolean;
  private readonly isActive: boolean;

  private nameMax: number = DEFAULT_PROFILE_NAME_MAX;

  // Draft values currently shown on screen.
  private typedName: string;
  private kids: boolean;
  private language: string;
  private avatar: string;

  // Last server-confirmed values.
  private keptName: string;
  private keptKids: boolean;
  private keptLanguage: string;
  private keptAvatar: string;
  private spokenLanguage: string;

  // Refusal messages currently shown on screen.
  private nameError: string = '';
  private saveError: string = '';

  // Name commit / close lifecycle.
  private nameSeq: number = 0;
  private naming: string | null = null;
  private refusedName: string | null = null;
  private closing: boolean = false;
  private gone: boolean = false;
  private disappeared: boolean = false;
  private deleted: boolean = false;

  // Per-field sequence counters so stale replies never clobber newer edits.
  private kidsSeq: number = 0;
  private languageSeq: number = 0;
  private languagePending: number = 0;
  private avatarSeq: number = 0;

  // FIFO serialization queue: at most one PATCH is in flight at any time.
  private readonly queue: QueuedPatch[] = [];
  private inFlight: boolean = false;

  constructor(start: ProfileSnapshot, isActive: boolean, host: ProfileEditHost) {
    this.host = host;
    this.main = start.main;
    this.isActive = isActive;

    this.typedName = start.name;
    this.kids = start.kids;
    this.language = start.language;
    this.avatar = start.avatar;

    this.keptName = start.name;
    this.keptKids = start.kids;
    this.keptLanguage = start.language;
    this.keptAvatar = start.avatar;
    this.spokenLanguage = start.language;
  }

  /** Returns a fresh snapshot of the visible state. */
  view(): ProfileEditView {
    return {
      name: this.typedName,
      kids: this.kids,
      language: this.language,
      avatar: this.avatar,
      nameError: this.nameError,
      saveError: this.saveError,
    };
  }

  setNameMax(max: number): void {
    if (max > 0) {
      this.nameMax = max;
    }
  }

  /** Updates the typed name draft without sending a PATCH. */
  onNameInput(value: string): void {
    if (value === this.typedName) {
      return;
    }
    this.typedName = value;
    this.nameError = '';
    this.refusedName = null;
    this.closing = false;
    this.emitView();
  }

  /** Commits the current name draft if it differs from what is kept or already in flight. */
  saveName(): void {
    if (this.deleted) {
      return;
    }
    const trimmed = this.trimmedName();
    if (trimmed === this.naming) {
      return;
    }
    if (trimmed === this.keptName && this.naming === null) {
      if (this.nameError.length > 0 || this.refusedName !== null) {
        this.nameError = '';
        this.refusedName = null;
        this.emitView();
      }
      return;
    }
    if (trimmed.length === 0) {
      this.nameSeq++;
      this.naming = null;
      this.refusedName = '';
      this.nameError = this.host.emptyNameError();
      this.closing = false;
      this.emitView();
      return;
    }
    this.nameSeq++;
    const seq = this.nameSeq;
    this.naming = trimmed;
    this.nameError = '';
    this.refusedName = null;
    this.emitView();
    this.enqueue({
      kind: 'name',
      seq: seq,
      patch: { name: trimmed },
      nameValue: trimmed,
    });
  }

  /**
   * Handles Back / close. Saves any unsaved name and waits for confirmation before leaving;
   * if refused, stays to show the refusal. A second Back leaves immediately so nobody without
   * a connection is trapped on the page.
   */
  close(): void {
    const trimmed = this.trimmedName();
    if (
      this.closing
      || trimmed === this.refusedName
      || (trimmed === this.keptName && this.naming === null)
    ) {
      this.out();
      return;
    }
    this.closing = true;
    this.saveName();
  }

  /** Saves any non-empty, non-refused name draft when navigating away to another page. */
  flushBeforeNavigate(): void {
    this.gone = true;
    if (this.deleted) {
      return;
    }
    const trimmed = this.trimmedName();
    if (trimmed.length > 0 && trimmed !== this.refusedName) {
      this.saveName();
    }
  }

  /** Called when the screen unmounts externally (tab switch, back stack pop, app close). */
  onDisappear(): void {
    this.disappeared = true;
    this.flushBeforeNavigate();
  }

  /** Marks the profile as deleted so unmounting never PATCHes a deleted profile. */
  markDeleted(): void {
    this.deleted = true;
    this.gone = true;
    this.closing = false;
    this.queue.length = 0;
  }

  /** Reports an error from an out-of-band operation (such as a failed DELETE). */
  reportError(message: string): void {
    this.saveError = message;
    this.emitView();
  }

  /** Saves a Kids switch toggle immediately on change. */
  saveKids(on: boolean): void {
    if (this.main || this.deleted || on === this.kids) {
      return;
    }
    this.kidsSeq++;
    this.kids = on;
    this.saveError = '';
    this.emitView();
    this.enqueue({
      kind: 'kids',
      seq: this.kidsSeq,
      patch: { kids: on },
      nameValue: '',
    });
  }

  /** Saves a selected avatar path immediately on change. */
  saveAvatar(path: string): void {
    if (this.deleted || path.length === 0 || path === this.avatar) {
      return;
    }
    this.avatarSeq++;
    this.avatar = path;
    this.saveError = '';
    this.emitView();
    this.enqueue({
      kind: 'avatar',
      seq: this.avatarSeq,
      patch: { avatar: path },
      nameValue: '',
    });
  }

  /** Saves a selected display language immediately on change. */
  saveLanguage(code: string): void {
    if (this.deleted || code.length === 0 || code === this.language) {
      return;
    }
    this.languageSeq++;
    this.languagePending++;
    this.language = code;
    this.saveError = '';
    this.emitView();
    this.enqueue({
      kind: 'language',
      seq: this.languageSeq,
      patch: { language: code },
      nameValue: '',
    });
  }

  private trimmedName(): string {
    return this.typedName.trim().slice(0, this.nameMax);
  }

  private out(): void {
    if (this.gone) {
      return;
    }
    this.gone = true;
    this.closing = false;
    this.host.onLeave();
  }

  private emitView(): void {
    if (this.disappeared) {
      return;
    }
    this.host.onView(this.view());
  }

  private enqueue(job: QueuedPatch): void {
    this.queue.push(job);
    this.pump();
  }

  private pump(): void {
    if (this.inFlight || this.queue.length === 0) {
      return;
    }
    const job = this.queue.shift()!;
    this.inFlight = true;
    const body = encodeProfilePatch(job.patch);
    this.host.patch(body, (kept: ProfileSnapshot | null, error: string): void => {
      this.inFlight = false;
      this.finishJob(job, kept, error);
      this.pump();
    });
  }

  private finishJob(job: QueuedPatch, kept: ProfileSnapshot | null, error: string): void {
    if (kept !== null) {
      this.keptName = kept.name;
      this.keptKids = kept.kids;
      if (kept.language.length > 0) {
        this.keptLanguage = kept.language;
      }
      if (kept.avatar.length > 0) {
        this.keptAvatar = kept.avatar;
      }
    }

    if (job.kind === 'name') {
      if (job.seq !== this.nameSeq) {
        // A newer name edit is already queued or in flight; its reply decides the UI state.
        return;
      }
      this.naming = null;
      if (kept !== null) {
        if (this.closing) {
          this.out();
        }
      } else if (this.trimmedName() === job.nameValue) {
        this.refusedName = job.nameValue;
        this.nameError = error;
        this.closing = false;
        this.emitView();
      }
      return;
    }

    if (job.kind === 'kids') {
      if (job.seq === this.kidsSeq) {
        if (kept !== null) {
          this.kids = this.keptKids;
        } else {
          this.kids = this.keptKids;
          this.saveError = error;
        }
        this.emitView();
      }
      return;
    }

    if (job.kind === 'avatar') {
      if (job.seq === this.avatarSeq) {
        if (kept !== null) {
          this.avatar = this.keptAvatar;
        } else {
          this.avatar = this.keptAvatar;
          this.saveError = error;
        }
        this.emitView();
      }
      return;
    }

    // job.kind === 'language'
    this.languagePending--;
    if (job.seq === this.languageSeq) {
      if (kept !== null) {
        this.language = this.keptLanguage;
      } else {
        this.language = this.keptLanguage;
        this.saveError = error;
      }
      this.emitView();
    }
    if (this.languagePending === 0 && this.isActive && this.keptLanguage !== this.spokenLanguage) {
      this.spokenLanguage = this.keptLanguage;
      this.host.onSpeak(this.keptLanguage);
    }
  }
}
