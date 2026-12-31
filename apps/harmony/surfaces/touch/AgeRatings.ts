// What a profile may watch up to, kept free of ArkUI so every rule is tested directly
// (`test/age_ratings_test.mjs`). Mirrors Android `profiles/AgeRatings.kt`.

/** The levels the server knows, lowest first. A Kids profile is offered the first two. */
export const AGE_RATINGS: string[] = ['U', 'PG', '12', '15', '18'];

export function ageLevels(kids: boolean): string[] {
  return kids ? AGE_RATINGS.slice(0, 2) : AGE_RATINGS;
}

/** The words for one level, by key; `age` fills the sentence that names it. */
export interface AgeWording {
  name: string;
  help: string;
  age: string;
}

export function ageWording(rating: string, kids: boolean): AgeWording {
  if (kids) {
    return { name: 'profile.age.kids', help: 'profile.age.kids.help', age: '' };
  }
  if (rating === AGE_RATINGS[AGE_RATINGS.length - 1]) {
    return { name: 'profile.age.18', help: 'profile.age.18.help', age: '' };
  }
  return { name: 'profile.age.limit', help: 'profile.age.limit.help', age: rating };
}

/** `contract.v1.ProfileLimits`: the level, and the titles shut out by name. */
export interface Limits {
  age_rating: string;
  blocked_titles: string[];
}

/** What the screen shows. `failed` and `refused` are word keys, empty when nothing is wrong. */
export interface AgeView {
  rating: string;
  failed: string;
  asking: boolean;
  busy: boolean;
  refused: string;
}

// Function properties rather than methods, so a screen may hand over a plain object.
export interface AgeHost {
  put: (next: Limits, done: (status: number) => void) => void;
  confirm: (password: string, done: (status: number) => void) => void;
  onView: (view: AgeView) => void;
}

function kept2xx(status: number): boolean {
  return status >= 200 && status <= 299;
}

/**
 * Changes the level one request at a time. The server refuses the change without the account's
 * password, so a 403 asks for it and then sends the change again, once.
 */
export class AgeLimit {
  private readonly host: AgeHost;
  private kept: Limits | null = null;
  private going: Limits | null = null;
  private waiting: Limits | null = null;
  private busy: boolean = false;
  private failed: string = '';
  private refused: string = '';
  private sent: number = 0;
  // A password step that was left must not be answered later.
  private asked: number = 0;

  constructor(host: AgeHost) {
    this.host = host;
  }

  view(): AgeView {
    const shown = this.going ?? this.kept;
    return {
      rating: shown === null ? '' : shown.age_rating,
      failed: this.failed,
      asking: this.waiting !== null,
      busy: this.busy,
      refused: this.refused,
    };
  }

  /** Taken before the limits are asked for, and handed to `hold` with the answer. */
  mark(): number {
    return this.going === null ? this.sent : -1;
  }

  /** Takes what the server says it keeps, unless a change has gone out that it may not know of. */
  hold(limits: Limits, mark: number): void {
    if (mark !== this.sent) {
      return;
    }
    this.kept = limits;
    this.emit();
  }

  pick(rating: string): void {
    const kept = this.kept;
    if (kept === null || this.going !== null || this.waiting !== null || kept.age_rating === rating) {
      return;
    }
    this.send({ age_rating: rating, blocked_titles: kept.blocked_titles }, false);
  }

  password(text: string): void {
    const next = this.waiting;
    if (next === null || this.busy || text.length === 0) {
      return;
    }
    this.busy = true;
    this.refused = '';
    const asked = this.asked;
    this.emit();
    this.host.confirm(text, (status: number): void => {
      if (asked !== this.asked) {
        return;
      }
      this.busy = false;
      if (!kept2xx(status)) {
        this.refused = status === 0 ? 'error.no_server' : 'error.sign_in';
        this.emit();
        return;
      }
      this.waiting = null;
      this.send(next, true);
    });
  }

  dismiss(): void {
    this.asked++;
    this.waiting = null;
    this.busy = false;
    this.refused = '';
    this.emit();
  }

  private send(next: Limits, confirmed: boolean): void {
    this.going = next;
    this.sent++;
    this.failed = '';
    this.emit();
    this.host.put(next, (status: number): void => {
      this.going = null;
      if (kept2xx(status)) {
        this.kept = next;
      } else if (status === 403 && !confirmed) {
        this.refused = '';
        this.waiting = next;
      } else {
        this.failed = 'error.try_again';
      }
      this.emit();
    });
  }

  private emit(): void {
    this.host.onView(this.view());
  }
}
