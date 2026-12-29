// Profile Gate vertical column, PIN entry, GateLine formatting, and Profile Menu overlay tests.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { Profile } from "../contract";
import { GateFocus, ProfileMenuFocus, gateLineText } from "../focus";

const ROOT = join(__dirname, "..", "..", "..", "..");
const EN = JSON.parse(readFileSync(join(ROOT, "strings/en.json"), "utf8")) as Record<string, string>;
const AR = JSON.parse(readFileSync(join(ROOT, "strings/ar.json"), "utf8")) as Record<string, string>;

const PROFILES: Profile[] = [
  { id: "p1", name: "Nadia", kids: false, has_pin: false, main: true, language: "en" },
  { id: "p2", name: "Samir", kids: false, has_pin: true, main: false, language: "en" },
  { id: "p3", name: "Kids", kids: true, has_pin: false, main: false, language: "en" },
];

describe("GateFocus vertical TV column and PIN modal", () => {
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

  it("opens PIN modal for a locked profile, collects 4 digits, supports delete, and submits", () => {
    const gate = new GateFocus();
    gate.press("down", PROFILES, false); // Samir (has_pin: true)
    expect(gate.press("ok", PROFILES, false)).toEqual({ kind: "moved" });
    expect(gate.locked?.id).toBe("p2");

    // Enter '1', '2', delete '2', then '2', '3', '4'
    gate.press("ok", PROFILES, false); // '1'
    gate.press("right", PROFILES, false);
    gate.press("ok", PROFILES, false); // '2'
    expect(gate.pin).toBe("12");
    for (let i = 0; i < 9; i++) gate.press("right", PROFILES, false); // key 10 = delete
    gate.press("ok", PROFILES, false);
    expect(gate.pin).toBe("1");

    for (let i = 0; i < 9; i++) gate.press("left", PROFILES, false); // back to '2'
    gate.press("ok", PROFILES, false); // '12'
    gate.press("right", PROFILES, false);
    gate.press("ok", PROFILES, false); // '123'
    gate.press("right", PROFILES, false);
    const submit = gate.press("ok", PROFILES, false); // '1234'
    expect(submit).toEqual({ kind: "enter", person: PROFILES[1], pin: "1234" });
    expect(gate.locked).toBeNull();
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
