import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { machineOf } from "../adapters";
import { ICON, icon } from "../icons";
import {
  HELP_LAYOUT,
  LOST_LAYOUT,
  NOTIFICATIONS_LAYOUT,
  PAGE_HEAD,
  SETTINGS_LAYOUT,
  helpLinesOf,
  helpPaneOf,
} from "../parts";

const ROOT = join(__dirname, "..", "..", "..", "..");
const EN = JSON.parse(readFileSync(join(ROOT, "strings/en.json"), "utf8")) as Record<string, string>;

const BASE_INPUT = {
  words: EN,
  brand: "Bramble",
  profileName: "Nadia",
  accountEmail: "nadia@example.test",
  languageName: "English",
  appVersion: "1.0",
  software: "Roku OS",
  model: "Roku",
  server: "https://watch.example.test",
  supportEmail: "",
  checked: null,
};

describe("Get Help says what the app and the Roku are, and offers what the other televisions do", () => {
  it("shows Member to a Kids profile, and keeps only Settings from it", () => {
    const grown = helpLinesOf(true, false);
    expect(grown).toEqual([
      "back", "member", "device", "network", "centre", "settings", "contact", "check", "reload", "sign_out",
    ]);
    expect(helpLinesOf(true, true)).toEqual(grown.filter((line) => line !== "settings"));
    expect(helpLinesOf(false, false)).toEqual(["back", "device", "network", "centre", "contact", "check", "reload"]);
  });

  it("names the version, system and model the firmware gives, and nothing when it gives none", () => {
    const device = {
      model: "4670X",
      modelDisplayName: "Roku Express 4K+",
      osVersion: { major: "16", minor: "0", revision: "4", build: "2981" },
    };
    expect(machineOf({ version: "1.0.1" }, device)).toEqual({
      appVersion: "1.0.1",
      software: "Roku OS 16.0.4",
      model: "Roku Express 4K+",
    });
    expect(machineOf(null, { ...device, modelDisplayName: "" }).model).toBe("4670X");
    expect(machineOf(null, null)).toEqual({ appVersion: "", software: "", model: "" });
  });
});

describe("Get Help right pane matches Android TV and Apple TV without a surrounding box", () => {
  it("stacks Member, Device, and Network as bold-head + muted-value facts, never inline colons", () => {
    const member = helpPaneOf("member", BASE_INPUT);
    expect(member).toEqual({
      kind: "facts",
      facts: [
        { head: EN["help.profile_name"], value: "Nadia" },
        { head: EN["help.account_email"], value: "nadia@example.test" },
        { head: EN["help.language"], value: "English" },
      ],
    });

    const device = helpPaneOf("device", BASE_INPUT);
    expect(device).toEqual({
      kind: "facts",
      facts: [
        { head: EN["help.app_version"], value: "1.0" },
        { head: EN["help.software"], value: "Roku OS" },
        { head: EN["help.model"], value: "Roku" },
      ],
    });

    const network = helpPaneOf("network", BASE_INPUT);
    expect(network).toEqual({
      kind: "facts",
      facts: [{ head: EN["help.server"], value: "https://watch.example.test" }],
    });
  });

  it("renders hints with {brand} filled and Back as empty", () => {
    expect(helpPaneOf("back", BASE_INPUT)).toEqual({ kind: "empty" });
    const reload = helpPaneOf("reload", BASE_INPUT);
    expect(reload.kind).toBe("hint");
    if (reload.kind === "hint") {
      expect(reload.text).toContain("Bramble");
      expect(reload.text).not.toContain("{brand}");
    }
    const signOut = helpPaneOf("sign_out", BASE_INPUT);
    expect(signOut.kind).toBe("hint");
    if (signOut.kind === "hint") {
      expect(signOut.text).toContain("Bramble");
      expect(signOut.text).not.toContain("{brand}");
    }
  });

  it("gives the support address the server names, and does not always say there is none", () => {
    const pane = helpPaneOf("contact", { ...BASE_INPUT, supportEmail: "help@example.test" });
    expect(pane.kind === "facts" ? pane.facts[0]?.value : "").toBe("help@example.test");
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Help.tsx"), "utf8");
    expect(src).not.toContain('supportEmail: ""');
    expect(src).toContain("ROUTE.hello()");
  });

  it("says when an article did not come, and does not open one after Back", () => {
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Help.tsx"), "utf8");
    const open = src.slice(src.indexOf("function openEntry"), src.indexOf("function runNetworkCheck"));
    expect(open.split("KEY.errorNoServer").length - 1).toBe(2);
    expect(open).toContain("if (mine !== asked || docTitle() === null) return;");
  });

  it("matches GetHelp.kt/GetHelp.swift coordinates and draws the right pane without a surface box", () => {
    expect(HELP_LAYOUT.paneX).toBe(720);
    expect(HELP_LAYOUT.paneY).toBe(136);
    expect(HELP_LAYOUT.paneWide).toBe(1040);
    expect(HELP_LAYOUT.railWide).toBe(560);
    expect(HELP_LAYOUT.railRowHigh).toBe(63);
    expect(HELP_LAYOUT.railStep).toBe(69);
    expect(HELP_LAYOUT.factHeadToValue).toBe(48);
    expect(HELP_LAYOUT.factStep).toBe(118);
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Help.tsx"), "utf8");
    const paneIdx = src.indexOf("HELP_LAYOUT.paneX");
    expect(paneIdx).toBeGreaterThan(0);
    const paneSlice = src.slice(paneIdx, paneIdx + 900);
    expect(paneSlice).not.toContain("COLOUR.surface");
    expect(paneSlice).not.toContain("<rectangle");
  });

  it("matches Android/Apple Settings layout with boxless right rows and shared rail step", () => {
    expect(SETTINGS_LAYOUT.firstLine).toBe(262);
    expect(SETTINGS_LAYOUT.railX).toBe(94);
    expect(SETTINGS_LAYOUT.railWide).toBe(480);
    expect(SETTINGS_LAYOUT.railRowHigh).toBe(63);
    expect(SETTINGS_LAYOUT.railStep).toBe(69);
    expect(SETTINGS_LAYOUT.paneX).toBe(700);
    expect(SETTINGS_LAYOUT.paneWide).toBe(1080);
    expect(SETTINGS_LAYOUT.rowStep).toBe(78);
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Settings.tsx"), "utf8");
    const panelStart = src.indexOf("SETTINGS_LAYOUT.paneX");
    const confirmStart = src.indexOf("Confirmation dialog");
    expect(panelStart).toBeGreaterThan(0);
    expect(confirmStart).toBeGreaterThan(panelStart);
    const panelSlice = src.slice(panelStart, confirmStart);
    expect(panelSlice).not.toContain("COLOUR.surface");
    expect(panelSlice).not.toContain("return COLOUR.raised;");
  });

  it("heads Settings as every other page of its kind is headed", () => {
    const kotlin = readFileSync(
      join(ROOT, "apps/android/surfaces/tv/src/main/kotlin/streams/tv/parts/PageHead.kt"),
      "utf8",
    );
    expect(kotlin).toContain(`${PAGE_HEAD.y}.ref), fontSize = ${PAGE_HEAD.size}.refType`);
    expect(kotlin).toContain(`${PAGE_HEAD.helpY}.ref), fontSize = ${PAGE_HEAD.help}.refType`);
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Settings.tsx"), "utf8");
    expect(src.split("<PageHead").length - 1).toBe(2);
  });

  it("turns the arrows of a right to left page round, and no other icon", () => {
    expect(icon(ICON.back, true)).toBe("pkg:/images/icons/back-rtl.png");
    expect(icon(ICON.back)).toBe("pkg:/images/icons/back.png");
    expect(icon(ICON.play, true)).toBe("pkg:/images/icons/play.png");
    const drawn = readdirSync(join(ROOT, "apps/roku/pkg/images/icons"));
    for (const name of [ICON.back, ICON.leave]) {
      expect(drawn).toContain(`${name}-rtl.png`);
    }
    expect(readFileSync(join(ROOT, "apps/roku/src/screens/Help.tsx"), "utf8")).toContain("icon(ICON.back, rtl())");
  });

  it("draws full-width Notifications cards with full-card focus outline matching Android TV and Apple TV", () => {
    expect(NOTIFICATIONS_LAYOUT.headingY).toBe(74);
    expect(NOTIFICATIONS_LAYOUT.firstY).toBe(203);
    expect(NOTIFICATIONS_LAYOUT.cardWide).toBe(1660);
    expect(NOTIFICATIONS_LAYOUT.stillWide).toBe(459);
    expect(NOTIFICATIONS_LAYOUT.stillHigh).toBe(261);
    expect(NOTIFICATIONS_LAYOUT.step).toBe(286);
    expect(NOTIFICATIONS_LAYOUT.wordsAt).toBe(484);
    expect(NOTIFICATIONS_LAYOUT.wordsWide).toBe(1151);
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Notifications.tsx"), "utf8");
    expect(src).toContain("width={L.cardWide}");
    expect(src).toContain("borderWidth={FOCUS_RING}");
    expect(src).not.toContain("width={14}"); // no tiny unread dot beside kind
  });

  it("wraps Lost screen error copy cleanly across multiple lines without single-line truncation", () => {
    expect(LOST_LAYOUT.bodyWide).toBe(1100);
    expect(LOST_LAYOUT.addressY - LOST_LAYOUT.troubleY).toBeGreaterThanOrEqual(120);
    expect(LOST_LAYOUT.buttonY - LOST_LAYOUT.addressY).toBeGreaterThanOrEqual(60);
    const src = readFileSync(join(ROOT, "apps/roku/src/screens/Lost.tsx"), "utf8");
    const troubleIdx = src.indexOf("text={lostTrouble(words())}");
    expect(troubleIdx).toBeGreaterThan(0);
    const troubleTag = src.slice(troubleIdx, troubleIdx + 300);
    expect(troubleTag).toContain("wrap={true}");
    expect(troubleTag).toContain("maxLines={3}");
  });
});
