// Adding a profile, changing one, and the PIN before either, against a server that is a list of answers.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
  AvatarSetsSchema,
  ConfirmSchema,
  PinSetSchema,
  ProfileCreateSchema,
  ProfileEnterSchema,
  ProfileLimitsSchema,
  ProfileListSchema,
  ProfileSchema,
  ProfileUpdateSchema,
} from "../../wire/contract/v1/account_pb";
import { type DescMessage, fromBinary } from "../../wire/runtime/index.js";
import type { AvatarSets, Profile } from "../contract";
import { encode } from "../encode";
import { KeyboardFocus, PinFocus } from "../focus";
import type { Word } from "../keys";
import { NOTHING_SEEN, type Reply, type Seen } from "../ports";
import { PROFILE_LIMITS, PinCheck, ProfileEditor, ageSaid } from "../screens/saved";
import { KEY } from "../words";

const ROOT = join(__dirname, "..", "..", "..", "..");
const EN = JSON.parse(readFileSync(join(ROOT, "strings/en.json"), "utf8")) as Record<string, string>;
const VALID = join(ROOT, "platform/contract/fixtures/2026-11-05/valid");
const read = <T>(name: string): T => JSON.parse(readFileSync(join(VALID, name), "utf8")) as T;
const MAIN = read<Profile>("Profile.main.json");
const SAMIR: Profile = { id: "p2", name: "Samir", kids: false, has_pin: false, main: false, language: "en" };
const SETS = read<AvatarSets>("AvatarSets.basic.json");
const NONE = new Uint8Array(0);

interface Sent {
  method: string;
  path: string;
  body: Uint8Array;
  reply: Reply;
}

class Server {
  seen_: Seen = { ...NOTHING_SEEN, words: EN, language: "en", profiles: [MAIN, SAMIR] };
  readonly sent: Sent[] = [];
  readonly spoken: (string | null)[] = [];
  readonly left: (string | null)[] = [];

  seen(): Seen {
    return this.seen_;
  }
  ask(path: string, reply: Reply): void {
    this.sent.push({ method: "GET", path, body: NONE, reply });
  }
  send(method: string, path: string, body: Uint8Array, reply: Reply): void {
    this.sent.push({ method, path, body, reply });
  }
  speak(language: string | null): void {
    this.spoken.push(language);
  }
  keepProfiles(profiles: Profile[]): void {
    this.seen_ = { ...this.seen_, profiles };
  }

  /** The first request of this kind still waiting, taken off the list. */
  take(method: string, path: string): Sent {
    const at = this.sent.findIndex((one) => one.method === method && one.path === path);
    if (at < 0) throw new Error(`${method} ${path} was not asked for`);
    return this.sent.splice(at, 1)[0]!;
  }
  answer(method: string, path: string, status: number, desc?: DescMessage, value?: unknown): void {
    this.take(method, path).reply(status, desc === undefined ? NONE : encode(desc, value));
  }
  waiting(method: string): number {
    return this.sent.filter((one) => one.method === method).length;
  }

  editor(person: Profile | null): ProfileEditor {
    return new ProfileEditor(this, person, PROFILE_LIMITS, {
      changed: () => undefined,
      leave: (created) => this.left.push(created),
    });
  }
}

/** Put the remote on the last key, Done, and press it. */
function done(editor: ProfileEditor): void {
  editor.keys.row = 5;
  editor.keys.column = 9;
  editor.press("ok");
}

function presses(target: { press(word: Word): unknown }, ...words: Word[]): void {
  for (const word of words) target.press(word);
}

/** Down to a line of the menu, and OK. */
function choose(editor: ProfileEditor, line: string): void {
  const at = editor.lines().indexOf(line as never);
  while (editor.menuAt < at) editor.press("down");
  editor.press("ok");
}

describe("the letters", () => {
  it("open on the same key as the other televisions, and type where the remote is", () => {
    const keys = new KeyboardFocus();
    expect(keys.here.mark).toBe("g");
    presses(keys, "ok", "up", "ok");
    expect(keys.text).toBe("gt");
    presses(keys, "down", "down", "down", "right", "ok"); // Erase
    expect(keys.text).toBe("g");
  });

  it("type one capital after Shift, and stop at the longest name", () => {
    const keys = new KeyboardFocus("", 3);
    keys.row = 3;
    keys.column = 0;
    presses(keys, "ok", "right", "ok", "ok", "ok", "ok");
    expect(keys.text).toBe("Zzz");
  });

  it("answer from the last key of a row that stops short of the edge", () => {
    const keys = new KeyboardFocus();
    keys.page = "accents";
    keys.row = 3;
    keys.column = 9;
    presses(keys, "ok");
    expect(keys.text).toBe("ğ");
  });
});

describe("a PIN", () => {
  it("is turned digit by digit, and wraps at both ends", () => {
    const pin = new PinFocus(4);
    presses(pin, "up", "right", "down", "right", "right");
    expect(pin.pin).toBe("1900");
    expect(pin.press("right")).toBe("moved");
    expect(pin.at).toBe(3);
  });

  it("opens the profile only when the server takes it, and is called wrong only when the server says so", () => {
    const server = new Server();
    const opened: string[] = [];
    let left = 0;
    const check = new PinCheck(server, SAMIR, 4, {
      changed: () => undefined,
      unlocked: (pin) => opened.push(pin),
      leave: () => (left += 1),
    });
    const why: Record<number, string> = {
      0: KEY.errorNoServer,
      403: KEY.errorPinWrong,
      429: KEY.errorRateLimited,
      500: KEY.errorTryAgain,
    };
    for (const status of [0, 403, 429, 500]) {
      presses(check, "ok", "ok");
      expect(server.waiting("POST")).toBe(1);
      server.answer("POST", "/v1/profiles/p2/enter", status);
      expect(check.refused).toBe(why[status]);
    }
    check.press("up");
    expect(check.refused).toBeNull();
    check.press("ok");
    const sent = server.take("POST", "/v1/profiles/p2/enter");
    expect(fromBinary(ProfileEnterSchema, sent.body).pin).toBe("1000");
    sent.reply(200, NONE);
    expect(opened).toEqual(["1000"]);
    expect(left).toBe(0);
  });

  it("is left with Back, or with Left past the first digit, and a late answer opens nothing", () => {
    for (const word of ["back", "left"] as Word[]) {
      const server = new Server();
      let opened = 0;
      let left = 0;
      const check = new PinCheck(server, SAMIR, 4, {
        changed: () => undefined,
        unlocked: () => (opened += 1),
        leave: () => (left += 1),
      });
      presses(check, "ok", word);
      server.answer("POST", "/v1/profiles/p2/enter", 200);
      expect([opened, left]).toEqual([0, 1]);
    }
  });
});

describe("Add Profile", () => {
  it("asks for a name, then whether it is for kids, and goes back to the new profile", () => {
    const server = new Server();
    const editor = server.editor(null);
    expect(editor.page).toBe("add_name");
    done(editor);
    expect(editor.refused).toBe(KEY.errorName);
    editor.keys.text = " Lina ";
    done(editor);
    expect([editor.page, editor.refused]).toEqual(["add_kids", null]);
    presses(editor, "down", "ok", "ok");
    expect(server.waiting("POST")).toBe(1);
    const sent = server.take("POST", "/v1/profiles");
    const asked = fromBinary(ProfileCreateSchema, sent.body);
    expect([asked.name, asked.kids]).toEqual(["Lina", true]);
    const lina: Profile = { id: "p3", name: "Lina", kids: true, has_pin: false, main: false };
    sent.reply(201, encode(ProfileSchema, lina));
    editor.press("ok");
    expect(server.waiting("POST")).toBe(0);
    server.answer("GET", "/v1/profiles", 200, ProfileListSchema, { profiles: [MAIN, SAMIR, lina] });
    expect(server.left).toEqual(["p3"]);
    expect(server.seen_.profiles.map((one) => one.id)).toEqual([MAIN.id, "p2", "p3"]);
  });

  it("says why it was not added, and keeps the name for another try", () => {
    const server = new Server();
    const editor = server.editor(null);
    editor.keys.text = "Lina";
    done(editor);
    editor.press("ok");
    server.answer("POST", "/v1/profiles", 0);
    expect([editor.page, editor.refused, editor.keys.text]).toEqual(["add_kids", KEY.errorNoServer, "Lina"]);
    editor.press("back");
    expect([editor.page, editor.refused]).toEqual(["add_name", null]);
    editor.press("back");
    expect(server.left).toEqual([null]);
  });
});

describe("Edit Profile", () => {
  it("offers Icon when there are pictures, and Delete to everyone but the main profile", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    expect(editor.lines()).toEqual(["name", "language", "lock", "delete"]);
    presses(editor, "down");
    server.answer("GET", "/v1/profiles/p2/avatars", 200, AvatarSetsSchema, SETS);
    expect(editor.lines()).toEqual(["name", "icon", "language", "lock", "delete"]);
    // The remote stays on Language, which moved down by one.
    expect(editor.lines()[editor.menuAt]).toBe("language");
    expect(server.editor(MAIN).lines()).toEqual(["name", "language", "lock"]);
    expect(server.spoken).toEqual(["en", MAIN.language ?? null]);
  });

  it("saves a name, and returns to the menu with it", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    choose(editor, "name");
    expect(editor.keys.text).toBe("Samir");
    editor.keys.text = "Sam";
    done(editor);
    const sent = server.take("PATCH", "/v1/profiles/p2");
    expect(fromBinary(ProfileUpdateSchema, sent.body).name).toBe("Sam");
    sent.reply(200, encode(ProfileSchema, { ...SAMIR, name: "Sam" }));
    expect([editor.page, editor.person?.name]).toEqual(["menu", "Sam"]);
    expect(server.seen_.profiles[1]?.name).toBe("Sam");
  });

  it("stays on the page that asked, with the reason, when a change is refused", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    choose(editor, "name");
    done(editor);
    server.answer("PATCH", "/v1/profiles/p2", 500);
    expect([editor.page, editor.refused]).toEqual(["name", KEY.errorTryAgain]);
  });

  it("does not pull the viewer out of a page opened since", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    choose(editor, "name");
    done(editor);
    editor.press("back");
    choose(editor, "lock");
    server.answer("PATCH", "/v1/profiles/p2", 200, ProfileSchema, { ...SAMIR, name: "Sam" });
    expect([editor.page, editor.person?.name]).toEqual(["password", "Sam"]);
  });

  it("keeps the picture worn now in a row of its own, and saves another", () => {
    const server = new Server();
    const worn: Profile = { ...SAMIR, avatar: "/avatars/now.webp" };
    const editor = server.editor(worn);
    server.answer("GET", "/v1/profiles/p2/avatars", 200, AvatarSetsSchema, SETS);
    expect(editor.rows("History")[1]).toEqual({ label: "History", pictures: ["/avatars/now.webp"] });
    choose(editor, "icon");
    editor.press("ok");
    const sent = server.take("PATCH", "/v1/profiles/p2");
    expect(fromBinary(ProfileUpdateSchema, sent.body).avatar).toBe(SETS.sets[0]!.pictures[0]!.path);
  });

  it("reads the interface in the language chosen", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    editor.languages = [
      { code: "ar", name: "العربية" },
      { code: "en", name: "English" },
    ];
    choose(editor, "language");
    expect(editor.gridAt).toBe(1);
    presses(editor, "up", "ok");
    server.answer("PATCH", "/v1/profiles/p2", 200, ProfileSchema, { ...SAMIR, language: "ar" });
    expect(server.spoken).toEqual(["en", "ar"]);
    expect(editor.page).toBe("menu");
  });

  it("deletes only after a question that starts on Cancel", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    choose(editor, "delete");
    editor.press("ok");
    expect([editor.page, server.waiting("DELETE")]).toEqual(["menu", 0]);
    editor.press("ok");
    presses(editor, "up", "ok");
    server.answer("DELETE", "/v1/profiles/p2", 0);
    expect([editor.page, editor.refused]).toEqual(["delete", KEY.errorNoServer]);
    editor.press("ok");
    server.answer("DELETE", "/v1/profiles/p2", 204);
    server.answer("GET", "/v1/profiles", 500);
    expect(server.left).toEqual([null]);
    expect(server.seen_.profiles.map((one) => one.id)).toEqual([MAIN.id]);
  });

  it("puts a lock on after the password and the same PIN twice", () => {
    const server = new Server();
    const editor = server.editor(SAMIR);
    choose(editor, "lock");
    editor.keys.text = "a-password";
    done(editor);
    const sent = server.take("POST", "/v1/auth/confirm");
    expect(fromBinary(ConfirmSchema, sent.body).password).toBe("a-password");
    expect(editor.keys.text).toBe("");
    sent.reply(403, NONE);
    expect([editor.page, editor.refused]).toEqual(["password", KEY.errorSignIn]);
    editor.keys.text = "another";
    done(editor);
    server.answer("POST", "/v1/auth/confirm", 200);
    expect(editor.page).toBe("pin");
    presses(editor, "up", "ok", "ok");
    expect([editor.page, editor.refused]).toEqual(["pin", KEY.profileLockMismatch]);
    presses(editor, "up", "ok", "up", "ok");
    const saved = server.take("PUT", "/v1/profiles/p2/pin");
    expect(fromBinary(PinSetSchema, saved.body).pin).toBe("1000");
    saved.reply(204, NONE);
    server.answer("GET", "/v1/profiles", 0);
    expect([editor.page, editor.person?.has_pin]).toEqual(["menu", true]);
  });

  it("takes a lock off with the password alone", () => {
    const server = new Server();
    const editor = server.editor({ ...SAMIR, has_pin: true });
    choose(editor, "lock");
    editor.keys.text = "a-password";
    done(editor);
    server.answer("POST", "/v1/auth/confirm", 200);
    const saved = server.take("PUT", "/v1/profiles/p2/pin");
    expect(fromBinary(PinSetSchema, saved.body).pin).toBe(undefined);
    saved.reply(204, NONE);
    server.answer("GET", "/v1/profiles", 200, ProfileListSchema, { profiles: [MAIN, SAMIR] });
    expect([editor.page, editor.person?.has_pin]).toEqual(["menu", false]);
  });
});

describe("what a profile may watch", () => {
  it("is the server's limit, in words, with one certificate as its ticket", () => {
    expect(ageSaid(EN, { ...SAMIR, kids: true }, "12").chip).toBe("Kids");
    expect(ageSaid(EN, SAMIR, "18")).toEqual({
      chip: "All Age Ratings",
      line: "Showing titles of all age ratings for this profile.",
      ticket: null,
    });
    const server = new Server();
    const editor = server.editor(SAMIR);
    server.answer("GET", "/v1/profiles/p2/limits", 200, ProfileLimitsSchema, { age_rating: "15", blocked_titles: [] });
    expect(ageSaid(EN, SAMIR, editor.limit).ticket).toEqual({ before: "Up to", label: "15", after: "" });
  });
});
