// What the pages that save something decide, Settings and the profiles, apart from the drawing, so it is checked without a Roku.
//
// The values are the ones every app saves (`apps/android/surfaces/tv/.../settings/Settings.kt`,
// `SettingsRows.swift`, `settings.cpp`). A profile is used on more than one device, so a word of
// this app's own here would read as nothing on all the others.

import { ROUTE } from "../api";
import type { AvatarSet, Language, Profile, ProfileSettings, ProfileUpdate, SettingKey } from "../contract";
import {
  decodeAvatarSets,
  decodeErrorBody,
  decodeLanguageList,
  decodeLimits,
  decodeProfile,
  decodeProfileList,
} from "../decode";
import { encodeConfirm, encodePinSet, encodeProfileCreate, encodeProfileEnter, encodeProfileUpdate } from "../encode";
import { KeyboardFocus, PictureFocus, PinFocus, type PictureRow } from "../focus";
import type { Word } from "../keys";
import type { Shell } from "../ports";
import { KEY, number, refusalKey, say } from "../words";

/** The sections of Settings, the same seven for every profile and in the order of `SettingsRows.kt`. */
export const SETTINGS_SECTIONS = ["playback", "languages", "subtitles", "history", "devices", "account", "about"] as const;

function codeOf(body: Uint8Array): string {
  try {
    return body.length > 0 ? decodeErrorBody(body).code : "";
  } catch {
    return "";
  }
}

/**
 * What the answer to signing a device out asks of Settings. A refusal that only wants the password
 * first is not the server being away: the page asks for it and removes again.
 */
export function removalAnswer(status: number, body: Uint8Array): "done" | "password" | { says: string } {
  if (status >= 200 && status <= 299) return "done";
  if (status === 403 && codeOf(body) === "step_up_required") return "password";
  return { says: refusalKey(status, KEY.errorTryAgain) };
}

/** The lines of Settings that are kept on the server. */
const LINES: readonly SettingKey[] = ["autoplay_next", "autoplay_previews", "audio_language", "subtitle_language", "subtitle_style"];

/** A copy of `to` with one line as `from` has it. */
function withLine(to: ProfileSettings, from: ProfileSettings, key: SettingKey): ProfileSettings {
  const next: Record<string, unknown> = { ...to };
  const value = (from as unknown as Record<string, unknown>)[key];
  if (value === undefined) delete next[key];
  else next[key] = value;
  return next as unknown as ProfileSettings;
}

/** One line's value from the words its command carries. */
function lineSaid(key: SettingKey, word: string): ProfileSettings {
  const value = key === "autoplay_next" || key === "autoplay_previews" ? word === "true" : key === "subtitle_style" ? JSON.parse(word) : word;
  return { [key]: value } as unknown as ProfileSettings;
}

/** What Settings shows, as it is read, set and refused. */
export class SettingsShown {
  /** What the server is known to hold, for a line to go back to. */
  private held: ProfileSettings;
  /** How often the viewer has set each line, so a read asked before a change does not undo it. */
  private readonly times = new Map<SettingKey, number>();

  constructor(public shown: ProfileSettings) {
    this.held = shown;
  }

  set(key: SettingKey, next: Partial<ProfileSettings>): void {
    this.times.set(key, (this.times.get(key) ?? 0) + 1);
    this.shown = { ...this.shown, ...next };
  }

  /** Begin a read: its answer is taken for the lines, or the one line, not set from here on. */
  reading(only?: SettingKey): (answer: ProfileSettings) => void {
    const asked = new Map(this.times);
    return (answer) => {
      for (const key of only === undefined ? LINES : [only]) {
        this.held = withLine(this.held, answer, key);
        if (this.times.get(key) === asked.get(key)) this.shown = withLine(this.shown, answer, key);
      }
    };
  }

  /** A line the server did not take goes back by itself. `was` is what it last took, in the command's words. */
  refused(key: SettingKey, was: string | null): void {
    if (was !== null) this.held = withLine(this.held, lineSaid(key, was), key);
    this.shown = withLine(this.shown, this.held, key);
  }
}

/** Subtitles off, as a language: the empty one. */
export const OFF = "";

export interface SubtitleStyle {
  /** `0` small, `1` medium, `2` large. */
  size: string;
  color: string;
  background: string;
}

const WHITE = "#ffffff";
const YELLOW = "#ffff00";
/** Every way an app has written yellow. The phones write the second. */
const YELLOWS: readonly string[] = [YELLOW, "#ffd54f", "yellow"];

/** The yellow of the subtitles themselves, as a Roku writes it. It is no colour of the page. */
export const SUBTITLE_YELLOW = "0xffff00ff";

/** The saved look, or the look a profile starts with. */
export function styleOf(saved: Record<string, string> | undefined): SubtitleStyle {
  const size = saved?.["size"] ?? "";
  return {
    size: size === "0" || size === "2" ? size : "1",
    color: YELLOWS.includes((saved?.["color"] ?? "").toLowerCase()) ? YELLOW : WHITE,
    background: saved?.["background"] === "black" ? "black" : "none",
  };
}

export function isYellow(style: SubtitleStyle): boolean {
  return style.color === YELLOW;
}

/** The look after OK on one of its three lines. */
export function nextStyle(style: SubtitleStyle, line: keyof SubtitleStyle): SubtitleStyle {
  switch (line) {
    case "size":
      return { ...style, size: style.size === "0" ? "1" : style.size === "1" ? "2" : "0" };
    case "color":
      return { ...style, color: isYellow(style) ? WHITE : YELLOW };
    case "background":
      return { ...style, background: style.background === "black" ? "none" : "black" };
  }
}

/** The look as the text the `setting` command carries. */
export function styleText(style: SubtitleStyle): string {
  return JSON.stringify({ size: style.size, color: style.color, background: style.background });
}

/** How many lines a column of the language grid holds. (`TickGrid.kt:23`) */
export const GRID_LINES = 8;

/**
 * One press on the language grid of `count` languages. Cancel sits below them, at `count`.
 * (`EditSteps.kt:231-249`)
 */
export function gridStep(at: number, count: number, word: Word): { at: number } | "choose" | "leave" {
  const onCancel = at >= count;
  switch (word) {
    case "up":
      if (onCancel) return { at: Math.max(0, Math.min(GRID_LINES, count) - 1) };
      return { at: at % GRID_LINES > 0 ? at - 1 : at };
    case "down":
      if (onCancel) return { at };
      return { at: at % GRID_LINES === GRID_LINES - 1 || at === count - 1 ? count : at + 1 };
    case "left":
      return !onCancel && at >= GRID_LINES ? { at: at - GRID_LINES } : "leave";
    case "right":
      return { at: !onCancel && at + GRID_LINES < count ? at + GRID_LINES : at };
    case "ok":
      return onCancel ? "leave" : "choose";
    case "back":
      return "leave";
  }
}

/** How many lines are above the top of the list when the remote is on `line`. (`Settings.kt`) */
export function pushedUp(line: number): number {
  return Math.max(0, line - 7);
}

// ----------------------------------------------------------------------- profiles

const good = (status: number): boolean => status >= 200 && status <= 299;

/** The numbers of `Hello.limits` these pages keep to, and what stands until it has answered. (`Profiles.kt`) */
export const PROFILE_LIMITS = { profiles_max: 5, profile_name_max: 32, pin_digits: 4 };

/** The PIN of a locked profile, asked before it is opened or changed. It goes to the server and is not kept. (`PinPanel.kt`) */
export class PinCheck {
  readonly pin: PinFocus;
  /** Why the PIN did not open the profile, as a key of `strings/`. */
  refused: string | null = null;
  private busy = false;
  private gone = false;

  constructor(
    private readonly shell: Pick<Shell, "send">,
    readonly person: Profile,
    digits: number,
    private readonly told: { changed(): void; unlocked(pin: string): void; leave(): void },
  ) {
    this.pin = new PinFocus(digits);
  }

  press(word: Word): void {
    const did = this.pin.press(word);
    if (did === "turned") this.refused = null;
    if (did === "done") this.check();
    // Left past the first digit goes back, as Back does.
    if (did === "leave" || did === "edge") {
      this.gone = true;
      this.told.leave();
      return;
    }
    this.told.changed();
  }

  private check(): void {
    if (this.busy) return;
    this.busy = true;
    const pin = this.pin.pin;
    this.shell.send("POST", ROUTE.profileEnter(this.person.id), encodeProfileEnter({ pin }), (status) => {
      this.busy = false;
      if (this.gone) return;
      if (good(status)) {
        this.gone = true;
        this.told.unlocked(pin);
        return;
      }
      this.refused = refusalKey(status, KEY.errorPinWrong);
      this.told.changed();
    });
  }
}

/** The pages of Add Profile and Edit Profile. (`AddProfile.kt`, `EditProfile.kt`, `LockSteps.kt`) */
export type ProfilePage =
  | "add_name"
  | "add_kids"
  | "menu"
  | "delete"
  | "name"
  | "icon"
  | "language"
  | "password"
  | "pin"
  | "pin_again";

export type ProfileLine = "name" | "icon" | "language" | "lock" | "delete";

type EditorShell = Pick<Shell, "seen" | "ask" | "send" | "speak" | "keepProfiles">;

/** Adds a profile, or changes one: which page is open, what each press does there, and what the server said to it. */
export class ProfileEditor {
  page: ProfilePage;
  keys: KeyboardFocus;
  pin: PinFocus;
  readonly pictures = new PictureFocus();
  /** What was asked for and did not happen, as a key of `strings/`, said until the page is left. */
  refused: string | null = null;
  menuAt = 0;
  askAt = 1;
  kidsAt = 0;
  gridAt = 0;
  sets: AvatarSet[] = [];
  languages: Language[] = [];
  /** The age rating this profile watches up to. The server holds the rule. */
  limit = "";
  private firstPin = "";
  private busy = false;
  private gone = false;

  constructor(
    private readonly shell: EditorShell,
    /** The profile being changed. None when one is being added. */
    public person: Profile | null,
    private readonly limits: { profile_name_max: number; pin_digits: number },
    private readonly told: { changed(): void; leave(created: string | null): void },
  ) {
    this.page = person === null ? "add_name" : "menu";
    this.keys = new KeyboardFocus("", limits.profile_name_max);
    this.pin = new PinFocus(limits.pin_digits);
    if (person !== null) this.read(person);
  }

  private read(person: Profile): void {
    this.shell.speak(person.language ?? null);
    const take = (path: string, took: (body: Uint8Array) => void): void => {
      this.shell.ask(path, (status, body) => {
        if (this.gone || !good(status)) return;
        try {
          took(body);
        } catch {
          return;
        }
        this.told.changed();
      });
    };
    take(ROUTE.profileAvatars(person.id), (body) => {
      const line = this.lines()[this.menuAt];
      this.sets = decodeAvatarSets(body).sets;
      // Icon comes into the menu above the line the remote is on, which it stays on.
      if (this.menuAt > 0) this.menuAt = line === undefined ? this.lines().length : this.lines().indexOf(line);
    });
    take(ROUTE.languages(), (body) => {
      this.languages = decodeLanguageList(body).languages;
    });
    take(ROUTE.profileLimits(person.id), (body) => {
      this.limit = decodeLimits(body).age_rating;
    });
  }

  /** The lines of the first page. Done stands below them, at their count. */
  lines(): ProfileLine[] {
    const out: ProfileLine[] = ["name"];
    if (this.sets.length > 0) out.push("icon");
    out.push("language", "lock");
    if (this.person?.main !== true) out.push("delete");
    return out;
  }

  /** The picture worn now stands in a row of its own after the first. (`EditProfile.kt`) */
  rows(history: string): PictureRow[] {
    const rows = this.sets.map((set) => ({ label: set.name, pictures: set.pictures.map((one) => one.path) }));
    const worn = this.person?.avatar;
    if (worn === undefined || !worn.startsWith("/")) return rows;
    return [...rows.slice(0, 1), { label: history, pictures: [worn] }, ...rows.slice(1)];
  }

  ticked(): number {
    const code = this.person?.language ?? this.shell.seen().language;
    return Math.max(0, this.languages.findIndex((one) => one.code === code));
  }

  press(word: Word): void {
    this.answer(word);
    if (!this.gone) this.told.changed();
  }

  private answer(word: Word): void {
    switch (this.page) {
      case "add_name":
        return this.typed(word, () => {
          if (this.keys.text.trim() === "") {
            this.refused = KEY.errorName;
            return;
          }
          this.keys.text = this.keys.text.trim();
          this.open("add_kids");
        });
      case "add_kids":
        if (word === "up") this.kidsAt = 0;
        else if (word === "down") this.kidsAt = 1;
        else if (word === "back") this.open("add_name");
        else if (word === "ok") this.create();
        return;
      case "menu":
        return this.onMenu(word);
      case "delete":
        if (word === "up") this.askAt = 0;
        else if (word === "down") this.askAt = 1;
        else if (word === "ok" && this.askAt === 0) this.remove();
        else if (word !== "right") this.open("menu");
        return;
      case "name":
        return this.typed(word, () => {
          const name = this.keys.text.trim();
          if (name === "") this.refused = KEY.errorName;
          else this.save({ name });
        });
      case "icon": {
        const rows = this.rows("");
        if (word === "back") return this.open("menu");
        if (word !== "ok") return this.pictures.press(word, rows);
        const avatar = this.pictures.chosen(rows);
        return avatar === null ? this.open("menu") : this.save({ avatar });
      }
      case "language": {
        const did = gridStep(this.gridAt, this.languages.length, word);
        if (did === "leave") return this.open("menu");
        if (did !== "choose") {
          this.gridAt = did.at;
          return;
        }
        const language = this.languages[this.gridAt]?.code;
        if (language !== undefined) this.save({ language });
        return;
      }
      case "password":
        return this.typed(word, () => {
          const password = this.keys.text;
          this.keys.text = "";
          if (password === "") this.refused = KEY.errorSignIn;
          else this.confirm(password);
        });
      case "pin":
      case "pin_again":
        return this.onPin(word);
    }
  }

  private open(page: ProfilePage): void {
    this.refused = null;
    this.page = page;
  }

  private leave(created: string | null): void {
    this.gone = true;
    this.told.leave(created);
  }

  /** A press on the letters. Cancel, and Back with it, returns to the page before. */
  private typed(word: Word, done: () => void): void {
    const did = this.keys.press(word);
    if (did === "done") return done();
    if (did !== "cancel") return;
    this.keys.text = "";
    if (this.page === "add_name") this.leave(null);
    else this.open("menu");
  }

  private onMenu(word: Word): void {
    const lines = this.lines();
    switch (word) {
      case "up":
        this.menuAt = Math.max(0, this.menuAt - 1);
        return;
      case "down":
        this.menuAt = Math.min(lines.length, this.menuAt + 1);
        return;
      case "right":
        return;
      // The menu is the left edge of the page: Left goes back, as Back does.
      case "left":
      case "back":
        return this.leave(null);
      case "ok":
        break;
    }
    const line = lines[this.menuAt];
    switch (line) {
      case undefined:
        return this.leave(null);
      case "name":
        this.keys = new KeyboardFocus(this.person?.name ?? "", this.limits.profile_name_max);
        return this.open("name");
      case "language":
        this.gridAt = this.ticked();
        return this.open("language");
      case "lock":
        this.keys = new KeyboardFocus();
        return this.open("password");
      case "delete":
        this.askAt = 1;
        return this.open("delete");
      case "icon":
        return this.open("icon");
    }
  }

  private onPin(word: Word): void {
    const did = this.pin.press(word);
    if (did === "turned") this.refused = null;
    if (did === "leave") this.open("menu");
    if (did !== "done") return;
    const entered = this.pin.pin;
    if (this.page === "pin") {
      this.firstPin = entered;
      this.openPin("pin_again");
    } else if (entered === this.firstPin) {
      this.savePin(entered);
    } else {
      this.openPin("pin");
      this.refused = KEY.profileLockMismatch;
    }
  }

  private openPin(page: "pin" | "pin_again"): void {
    this.pin = new PinFocus(this.limits.pin_digits);
    this.open(page);
  }

  /** One change at a time. The answer is drawn unless the pages have been left. */
  private change(
    method: string,
    path: string,
    body: Uint8Array,
    /** `here` is false when the viewer has gone on to another page since. */
    took: (body: Uint8Array, here: boolean) => void,
    wrong: string,
  ): void {
    if (this.busy) return;
    this.busy = true;
    const asked = this.page;
    this.refused = null;
    this.shell.send(method, path, body, (status, answer) => {
      this.busy = false;
      if (good(status)) {
        try {
          took(answer, !this.gone && this.page === asked);
        } catch {
          this.refused = KEY.errorTryAgain;
        }
      } else {
        this.refused = refusalKey(status, wrong);
      }
      if (!this.gone) this.told.changed();
    });
  }

  /** The list as the server now has it, or `fallback` when it does not say. */
  private reread(fallback: Profile[], then: (profiles: Profile[]) => void): void {
    this.busy = true;
    this.shell.ask(ROUTE.profiles(), (status, body) => {
      this.busy = false;
      let list = fallback;
      if (good(status)) {
        try {
          list = decodeProfileList(body).profiles;
        } catch {
          list = fallback;
        }
      }
      this.shell.keepProfiles(list);
      if (this.gone) return;
      then(list);
      if (!this.gone) this.told.changed();
    });
  }

  private create(): void {
    this.change(
      "POST",
      ROUTE.profiles(),
      encodeProfileCreate({ kids: this.kidsAt === 1, name: this.keys.text }),
      (body) => {
        const made = decodeProfile(body);
        this.reread([...this.shell.seen().profiles, made], () => this.leave(made.id));
      },
      KEY.errorTryAgain,
    );
  }

  private save(update: ProfileUpdate): void {
    const person = this.person;
    if (person === null) return;
    this.change(
      "PATCH",
      ROUTE.profile(person.id),
      encodeProfileUpdate(update),
      (body, here) => {
        const updated = decodeProfile(body);
        this.person = updated;
        this.shell.keepProfiles(this.shell.seen().profiles.map((one) => (one.id === updated.id ? updated : one)));
        if (this.gone) return;
        if (updated.language !== person.language) this.shell.speak(updated.language ?? null);
        if (here) this.open("menu");
      },
      KEY.errorTryAgain,
    );
  }

  private remove(): void {
    const person = this.person;
    if (person === null) return;
    this.change(
      "DELETE",
      ROUTE.profile(person.id),
      new Uint8Array(0),
      () => this.reread(this.shell.seen().profiles.filter((one) => one.id !== person.id), () => this.leave(null)),
      KEY.errorTryAgain,
    );
  }

  private confirm(password: string): void {
    this.change(
      "POST",
      ROUTE.accountConfirm(),
      encodeConfirm({ password }),
      (_body, here) => {
        if (!here) return;
        if (this.person?.has_pin === true) this.savePin(null);
        else this.openPin("pin");
      },
      KEY.errorSignIn,
    );
  }

  private savePin(pin: string | null): void {
    const person = this.person;
    if (person === null) return;
    const changed = { ...person, has_pin: pin !== null };
    this.change(
      "PUT",
      ROUTE.profilePin(person.id),
      encodePinSet(pin === null ? {} : { pin }),
      (_body, here) =>
        this.reread(
          this.shell.seen().profiles.map((one) => (one.id === person.id ? changed : one)),
          (list) => {
            this.person = list.find((one) => one.id === person.id) ?? changed;
            if (here) this.open("menu");
          },
        ),
      KEY.errorTryAgain,
    );
  }
}

/** What this profile may watch, in words. A limit that is one certificate is drawn as its ticket. (`EditSteps.kt`) */
export interface AgeSaid {
  chip: string;
  line: string;
  ticket: { before: string; label: string; after: string } | null;
}

export function ageSaid(words: Record<string, string>, person: Profile, limit: string): AgeSaid {
  const key = person.kids ? "kids" : limit;
  const named = words[`profile.age.${key}`];
  const label = words[`age.${limit}`] ?? number(limit, say(words, KEY.digits));
  const [before = "", after] = say(words, KEY.profileAgeLimit).split("{age}");
  return {
    chip: named ?? `${before}${label}${after ?? ""}`,
    line: words[`profile.age.${key}.help`] ?? say(words, KEY.profileAgeLimitHelp),
    ticket: named === undefined && limit !== "" && after !== undefined ? { before: before.trim(), label, after: after.trim() } : null,
  };
}
