import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
  GRID_LINES,
  OFF,
  SETTINGS_SECTIONS,
  SettingsShown,
  gridStep,
  nextStyle,
  pushedUp,
  removalAnswer,
  styleOf,
  styleText,
} from "../screens/saved";

import { encode } from "../encode";
import { KEY } from "../words";
import { ErrorBodySchema } from "../../wire/contract/v1/error_pb";

const ROOT = join(__dirname, "..", "..", "..", "..");
const SCREEN = readFileSync(join(ROOT, "apps/roku/src/screens/Settings.tsx"), "utf8");
const ROUTER = readFileSync(join(ROOT, "server/crates/server-api/src/router.rs"), "utf8");

describe("a changed setting", () => {
  it("reads and sets through what Settings shows", () => {
    expect(SCREEN).toContain("kept.set(key, next)");
    expect(SCREEN).toContain("kept.reading(");
    expect(SCREEN).toContain("kept.refused(");
  });
  it("is sent as the setting command, because the server has no route that takes the settings whole", () => {
    expect(ROUTER).toContain('.route("/v1/profiles/me/settings", get(commands::settings))');
    expect(SCREEN).not.toContain('"PUT"');
    expect(SCREEN).toContain('command: { command: "setting", key, value }');
  });
});

describe("what Settings shows", () => {
  const read = { autoplay_next: true, autoplay_previews: true };
  const opened = (): SettingsShown => {
    const page = new SettingsShown(read);
    page.reading()(read);
    return page;
  };
  it("keeps a line set while the settings were being read", () => {
    const page = new SettingsShown(read);
    const answer = page.reading();
    page.set("autoplay_next", { autoplay_next: false });
    answer({ autoplay_next: true, autoplay_previews: false });
    expect(page.shown).toEqual({ autoplay_next: false, autoplay_previews: false });
  });

  it("puts back the refused line alone, when nothing can be read either", () => {
    const page = opened();
    page.set("autoplay_next", { autoplay_next: false });
    page.set("autoplay_previews", { autoplay_previews: false });
    page.refused("autoplay_next", null);
    expect(page.shown).toEqual({ autoplay_next: true, autoplay_previews: false });
  });

  it("takes only the refused line from the reading that follows", () => {
    const page = opened();
    page.set("autoplay_next", { autoplay_next: false });
    page.set("autoplay_previews", { autoplay_previews: false });
    page.refused("autoplay_next", null);
    page.reading("autoplay_next")(read);
    expect(page.shown).toEqual({ autoplay_next: true, autoplay_previews: false });
  });

  it("goes back to what the server last took, not to what was first read", () => {
    const page = opened();
    page.set("autoplay_next", { autoplay_next: false });
    page.set("autoplay_next", { autoplay_next: true });
    page.set("autoplay_next", { autoplay_next: false });
    page.refused("autoplay_next", "false");
    expect(page.shown.autoplay_next).toBe(false);
  });

  it("reads a refused look and language back from the words the command carried", () => {
    const page = opened();
    page.refused("subtitle_style", styleText({ size: "2", color: "#ffff00", background: "black" }));
    page.refused("audio_language", "ja");
    expect(page.shown.subtitle_style).toEqual({ size: "2", color: "#ffff00", background: "black" });
    expect(page.shown.audio_language).toBe("ja");
  });
});

describe("the sections of Settings", () => {
  it("are the seven of the other televisions, in their order, whoever is watching", () => {
    const rows = readFileSync(join(ROOT, "apps/android/surfaces/tv/src/main/kotlin/streams/tv/settings/SettingsRows.kt"), "utf8");
    const theirs = [...rows.matchAll(/^    [A-Z]+\("settings\.([a-z]+)"\)/gm)].map((hit) => hit[1]);
    expect(theirs.length).toBe(7);
    expect([...SETTINGS_SECTIONS]).toEqual(theirs);
    // The way in is hidden from a Kids profile and the server refuses it, so the page has no rule of its own.
    expect(SCREEN).not.toContain("kids");
  });
});

describe("the check of the password before an account is deleted", () => {
  it("calls the password wrong only when the server said so", () => {
    expect(SCREEN).toContain("refusalKey(status, KEY.errorSignIn)");
  });
});

describe("the subtitle look, as every app saves it", () => {
  it("starts at medium, white, no background", () => {
    expect(styleOf(undefined)).toEqual({ size: "1", color: "#ffffff", background: "none" });
    expect(styleOf({})).toEqual({ size: "1", color: "#ffffff", background: "none" });
  });

  it("reads what the other apps wrote, whichever way they spell yellow", () => {
    for (const yellow of ["#ffff00", "#FFFF00", "#ffd54f", "yellow"]) {
      expect(styleOf({ size: "2", color: yellow, background: "black" })).toEqual({
        size: "2",
        color: "#ffff00",
        background: "black",
      });
    }
  });

  it("steps through the same values as the other televisions", () => {
    const start = styleOf(undefined);
    expect(nextStyle(start, "size").size).toBe("2");
    expect(nextStyle(nextStyle(start, "size"), "size").size).toBe("0");
    expect(nextStyle(start, "color").color).toBe("#ffff00");
    expect(nextStyle(nextStyle(start, "color"), "color").color).toBe("#ffffff");
    expect(nextStyle(start, "background").background).toBe("black");
  });

  it("is sent as the JSON text the setting command carries", () => {
    expect(JSON.parse(styleText(styleOf({ size: "0" })))).toEqual({
      size: "0",
      color: "#ffffff",
      background: "none",
    });
  });
});

describe("the language grid", () => {
  const COUNT = 18;

  it("keeps subtitles off as the empty language, as the other apps do", () => {
    expect(OFF).toBe("");
  });

  it("goes down a column, then to Cancel, and back up to the end of the first column", () => {
    expect(gridStep(0, COUNT, "down")).toEqual({ at: 1 });
    expect(gridStep(GRID_LINES - 1, COUNT, "down")).toEqual({ at: COUNT });
    expect(gridStep(COUNT - 1, COUNT, "down")).toEqual({ at: COUNT });
    expect(gridStep(COUNT, COUNT, "down")).toEqual({ at: COUNT });
    expect(gridStep(COUNT, COUNT, "up")).toEqual({ at: GRID_LINES - 1 });
    expect(gridStep(0, COUNT, "up")).toEqual({ at: 0 });
  });

  it("moves a column at a time, and Left from the first column leaves", () => {
    expect(gridStep(0, COUNT, "right")).toEqual({ at: GRID_LINES });
    expect(gridStep(GRID_LINES * 2, COUNT, "right")).toEqual({ at: GRID_LINES * 2 });
    expect(gridStep(GRID_LINES, COUNT, "left")).toEqual({ at: 0 });
    expect(gridStep(3, COUNT, "left")).toBe("leave");
    expect(gridStep(COUNT, COUNT, "left")).toBe("leave");
  });

  it("chooses with OK, and leaves with Back or OK on Cancel", () => {
    expect(gridStep(4, COUNT, "ok")).toBe("choose");
    expect(gridStep(COUNT, COUNT, "ok")).toBe("leave");
    expect(gridStep(4, COUNT, "back")).toBe("leave");
  });

  it("never leaves the remote stuck when the languages did not arrive", () => {
    expect(gridStep(0, 0, "up")).toEqual({ at: 0 });
    expect(gridStep(0, 0, "ok")).toBe("leave");
  });
});

describe("a long list of devices", () => {
  it("moves up under the remote once it is past the eighth line", () => {
    expect(pushedUp(0)).toBe(0);
    expect(pushedUp(7)).toBe(0);
    expect(pushedUp(8)).toBe(1);
    expect(pushedUp(20)).toBe(13);
  });

  it("draws every device and not the first six", () => {
    expect(SCREEN).not.toContain("slice(0, 6)");
    expect(SCREEN).toContain("pushedUp(");
  });
});

describe("a request the server did not take", () => {
  it("is said when a device could not be signed out", () => {
    // One path for both removals; what it says for each answer is checked below.
    const from = SCREEN.indexOf('item.kind === "remove_device" || item.kind === "sign_out_others"');
    const until = SCREEN.indexOf("ROUTE.account(), new Uint8Array(0)");
    expect(from).toBeGreaterThan(0);
    expect(SCREEN.slice(from, until)).toContain("setStatusMessage(say(words(), answer.says))");
  });

  it("stops being said when the remote goes to another section", () => {
    const moves = SCREEN.split("setSecAt(cur").slice(1);
    expect(moves).toHaveLength(2);
    for (const move of moves) expect(move.slice(0, 120)).toContain("setStatusMessage(null)");
  });
});

describe("signing a device out", () => {
  const needed = encode(ErrorBodySchema, { build: "b1", code: "step_up_required", label: "error.step_up_required" });

  it("asks for the password when that is all the server wants", () => {
    expect(removalAnswer(403, needed)).toBe("password");
  });
  it("is done when the server took it, and otherwise says why not", () => {
    expect(removalAnswer(204, new Uint8Array(0))).toBe("done");
    expect(removalAnswer(0, new Uint8Array(0))).toEqual({ says: KEY.errorNoServer });
    expect(removalAnswer(403, new Uint8Array(0))).toEqual({ says: KEY.errorTryAgain });
    expect(removalAnswer(429, new Uint8Array(0))).toEqual({ says: KEY.errorRateLimited });
  });
  it("asks for it from Settings, and removes again once it has it", () => {
    expect(SCREEN).toContain("removalAnswer(status, body)");
    expect(SCREEN).toContain("props.challenge(item)");
  });
});
