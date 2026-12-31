// Profile Gate vertical column, PIN entry, GateLine formatting, and Profile Menu overlay tests.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import type { Profile } from "../contract";
import { kidsPlateWide } from "../parts";
import { GateFocus, ProfileMenuFocus, gateColumn, gateLineText } from "../focus";

const ROOT = join(__dirname, "..", "..", "..", "..");
const EN = JSON.parse(readFileSync(join(ROOT, "strings/en.json"), "utf8")) as Record<string, string>;
const AR = JSON.parse(readFileSync(join(ROOT, "strings/ar.json"), "utf8")) as Record<string, string>;

const PROFILES: Profile[] = [
  { id: "p1", name: "Nadia", kids: false, has_pin: false, main: true, language: "en" },
  { id: "p2", name: "Samir", kids: false, has_pin: true, main: false, language: "en" },
  { id: "p3", name: "Kids", kids: true, has_pin: false, main: false, language: "en" },
];

describe("GateFocus vertical TV column", () => {
  it("moves vertically through profiles and enters an unlocked profile on OK", () => {
    const gate = new GateFocus();
    expect(gate.press("up", PROFILES, false)).toEqual({ kind: "none" });
    expect(gate.press("ok", PROFILES, false)).toEqual({ kind: "enter", person: PROFILES[0] });
    expect(gate.press("down", PROFILES, false)).toEqual({ kind: "moved" });
    expect(gate.at).toBe(1);
    // Back stops at startup when no profile is active, returns when switching from inside
    expect(gate.press("back", PROFILES, false)).toEqual({ kind: "none" });
    expect(gate.press("back", PROFILES, true)).toEqual({ kind: "back" });
  });

  it("asks for the PIN of a locked profile, whether it is opened or changed", () => {
    const gate = new GateFocus();
    gate.press("down", PROFILES, false); // Samir (has_pin: true)
    expect(gate.press("ok", PROFILES, false)).toEqual({ kind: "pin", person: PROFILES[1], edit: false });
    gate.press("left", PROFILES, false);
    expect(gate.press("ok", PROFILES, false)).toEqual({ kind: "pin", person: PROFILES[1], edit: true });
  });

  it("changes a profile from the pencil on its left, and leaves the pencil with any other move", () => {
    const gate = new GateFocus();
    gate.press("left", PROFILES, false);
    expect(gate.pencil).toBe(true);
    expect(gate.press("ok", PROFILES, false)).toEqual({ kind: "edit", person: PROFILES[0] });
    gate.press("right", PROFILES, false);
    expect(gate.pencil).toBe(false);
    gate.press("left", PROFILES, false);
    gate.press("down", PROFILES, false);
    expect(gate.pencil).toBe(false);
  });

  it("offers Add Profile under the last one while there is room for another", () => {
    const gate = new GateFocus();
    for (let i = 0; i < 5; i++) gate.press("down", PROFILES, false, false);
    expect(gate.at).toBe(2);
    gate.press("down", PROFILES, false, true);
    expect(gate.at).toBe(3);
    expect(gate.press("left", PROFILES, false, true)).toEqual({ kind: "none" });
    expect(gate.press("ok", PROFILES, false, true)).toEqual({ kind: "add" });
    gate.hold(3, false);
    expect(gate.at).toBe(2);
  });

  it("scrolls the column from the fifth row, as the other televisions do", () => {
    expect(gateColumn(4, 0).map((row) => row.y)).toEqual([168, 388, 544, 700]);
    expect(gateColumn(6, 3).map((row) => row.index)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(gateColumn(6, 5).map((row) => row.index)).toEqual([2, 3, 4, 5]);
    expect(gateColumn(6, 5)[3]).toEqual({ index: 5, y: 168 + 3 * 156, focused: true });
  });

  it("formats GateLine variants without leaving raw placeholders", () => {
    const ranked = gateLineText({ kind: "ranked", rank: 2 }, "tv:101", EN);
    expect(ranked).toContain("2");
    expect(ranked).not.toContain("{rank}");

    const arRanked = gateLineText({ kind: "ranked", rank: 3 }, "movie:201", AR);
    expect(arRanked).toContain("٣");
    expect(arRanked).not.toContain("{rank}");

    const today = { year: 2026, month: 12, day: 29 };
    const coming = gateLineText({ kind: "coming", date: "2027-01-15" }, "movie:202", EN, "en", today);
    expect(coming).toContain("15 January");
    expect(coming).not.toContain("2027");
    expect(coming).not.toContain("{date}");

    const comingFar = gateLineText({ kind: "coming", date: "2028-01-15" }, "movie:202", EN, "en", today);
    expect(comingFar).toContain("15 January 2028");

    const seasonsComing = gateLineText({ kind: "seasons_coming", date: "2027-02-04" }, "tv:203", EN, "en", today);
    expect(seasonsComing).toContain("4 February");
    expect(seasonsComing).not.toContain("{date}");

    expect(gateLineText({ kind: "coming", date: "2026-13-45" }, "movie:204", EN, "en", today)).toBe("");
  });
});

/** How wide the word comes out at 24, measured in Arial Unicode with a bold face's 6% on top. */
const KIDS_DRAWN: Record<string, number> = {
  ar: 75, de: 95, en: 59, es: 81, fa: 89, fr: 119, he: 57, hi: 57, it: 105, ja: 76, ko: 51, nl: 59, pl: 84, pt: 113, ru: 68, sv: 70, tr: 91, zh: 51,
};

describe("the Kids plate on a face", () => {
  it("has room for its word in every language, and stays inside the face", () => {
    const folder = join(__dirname, "../../../../strings");
    const languages = readdirSync(folder).filter((name) => name.endsWith(".json")).map((name) => name.slice(0, -5));
    expect(Object.keys(KIDS_DRAWN).sort()).toEqual(languages.sort());
    for (const language of languages) {
      const words = JSON.parse(readFileSync(join(folder, `${language}.json`), "utf8")) as Record<string, string>;
      for (const size of [130, 194]) {
        const plate = kidsPlateWide(words["profile.badge.kids"]!.toUpperCase(), size);
        expect({ language, size, room: plate >= KIDS_DRAWN[language]! }).toEqual({ language, size, room: true });
        expect(plate).toBeLessThanOrEqual(size - 8);
      }
    }
  });
});

describe("ProfileMenuFocus overlay", () => {
  it("lists Switch Profiles, other profiles, Settings (non-kids only), and Get Help", () => {
    const adultMenu = new ProfileMenuFocus(PROFILES, PROFILES[0]!);
    expect(adultMenu.picks.map((p) => p.kind)).toEqual(["switch", "other", "other", "settings", "help"]);
    expect(adultMenu.press("ok")).toEqual({ kind: "choose", pick: { kind: "switch" } });
    adultMenu.press("down");
    expect(adultMenu.press("ok")).toEqual({ kind: "choose", pick: { kind: "other", person: PROFILES[1]! } });
    expect(adultMenu.press("left")).toEqual({ kind: "leave" });
    expect(adultMenu.press("back")).toEqual({ kind: "leave" });

    // Kids profile hides Settings
    const kidsMenu = new ProfileMenuFocus(PROFILES, PROFILES[2]!);
    expect(kidsMenu.picks.map((p) => p.kind)).toEqual(["switch", "other", "other", "help"]);
  });
});
