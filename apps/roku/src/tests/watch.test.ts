import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { Clock, Stop } from "../ports";
import {
  PANEL,
  PANEL_ROWS,
  PLAYER,
  SPEED_WORKS,
  Waiting,
  cueLook,
  knobAt,
  pairPlaces,
  panelColumns,
  panelPushed,
  seekSeconds,
  stillYes,
} from "../screens/watching";
import { BUILD, REPORT_KINDS, reportDetail, reportOffered, reportOpened, reportPress } from "../screens/watching";
import { episodesOffered, isPlaying, topControlsOf } from "../screens/watching";
import type { TitleDetail } from "../contract";
import { EpisodesFocus } from "../title";

const ROOT = join(__dirname, "..", "..", "..", "..");
const SCREEN = readFileSync(join(ROOT, "apps/roku/src/screens/Watch.tsx"), "utf8");

/** A clock whose waits cannot be taken back, which is what some devices have. */
class Hand implements Clock {
  readonly waits: { ms: number; run: () => void }[] = [];
  after(ms: number, run: () => void): Stop {
    this.waits.push({ ms, run });
    return { stop: () => undefined };
  }
}

describe("the controls over a playing film", () => {
  it("go away by themselves, counted from the last press", () => {
    const hand = new Hand();
    const waiting = new Waiting((ms, run) => hand.after(ms, run));
    let gone = 0;
    waiting.start(3000, () => (gone += 1));
    waiting.start(3000, () => (gone += 1));
    hand.waits[0]?.run();
    expect(gone).toBe(0);
    hand.waits[1]?.run();
    expect(gone).toBe(1);
  });

  it("stay while something else is waiting for the viewer", () => {
    const hand = new Hand();
    const waiting = new Waiting((ms, run) => hand.after(ms, run));
    let gone = 0;
    waiting.start(3000, () => (gone += 1));
    waiting.stop();
    hand.waits[0]?.run();
    expect(gone).toBe(0);
  });

  it("are timed by the player screen, and not only taken away by Back", () => {
    expect(SCREEN).toContain("hiding.start(SHOWN_MS");
    expect(SCREEN).toContain("if (paused() || panelOpen()) hiding.stop();");
    // `seen` changes once a second with the position. Without the memo that counts as a press.
    expect(SCREEN).toContain('const paused = createMemo(() => play()?.state === "paused");');
  });
});

describe("a film that ends with nothing after it", () => {
  it("goes back to where it was started from", () => {
    expect(SCREEN).toContain("leaving.start(ENDED_WAIT_MS");
  });
});

describe("Yes to still watching", () => {
  it("starts the next episode, because the one on the screen is over", () => {
    expect(stillYes({ next_episode: { season: 1, episode: 4 } })).toBe("next");
    expect(stillYes({})).toBe("unpause");
    expect(SCREEN).toContain("stillYes(");
  });
});

describe("a seek", () => {
  it("reaches the player a second time when it is to the same place", () => {
    const first = seekSeconds(undefined, 0);
    const again = seekSeconds(first, 0);
    expect(first).toBe(0);
    expect(again).not.toBe(first);
    expect(Math.floor(again)).toBe(0);
    expect(seekSeconds(again, 0)).toBe(0);
    expect(seekSeconds(12, 90_400)).toBe(90);
  });

  it("of the last episode is not carried into the next one", () => {
    const open = SCREEN.slice(SCREEN.indexOf('case "open":'), SCREEN.indexOf('case "pause":'));
    expect(open).toContain("setVideoSeekS(cmd.start_at_ms > 0 ? seekSeconds(undefined, cmd.start_at_ms) : undefined)");
  });
});

describe("the list of sound and subtitles", () => {
  it("moves up under the remote, so the focus is never on a line that is not drawn", () => {
    expect(panelPushed(0)).toBe(0);
    expect(panelPushed(PANEL_ROWS - 1)).toBe(0);
    expect(panelPushed(PANEL_ROWS)).toBe(1);
    expect(panelPushed(19)).toBe(20 - PANEL_ROWS);
    expect(SCREEN).not.toContain("slice(0, 9)");
  });

  it("does not offer a speed the player would not play at", () => {
    // `rate` reaches the video node nowhere: the node has no field for it.
    const rate = SCREEN.slice(SCREEN.indexOf('case "rate":\n        case "volume":'));
    expect(rate.slice(0, 60)).toContain("break;");
    expect(SPEED_WORKS).toBe(false);
    expect(SCREEN).toContain("SPEED_WORKS && seekable()");
  });
});

describe("where the controls stand", () => {
  const TV = "apps/android/surfaces/tv/src/main/kotlin/streams/tv/watch";
  const kotlin = ["Watch.kt", "Moments.kt", "TrackStrip.kt", "TrackPanel.kt", "SideWords.kt"]
    .map((name) => readFileSync(join(ROOT, TV, name), "utf8"))
    .join("\n");

  it("is where the other televisions have them", () => {
    const { bar, play, clock, rate, top, strip, logo, age, moment, live, cue } = PLAYER;
    for (const said of [
      `val x = ${top.x} + index * ${top.step}`,
      `.offset(x.ref, ${top.y}.ref)`,
      `Modifier.size(${top.glyph}.ref)`,
      `Modifier.offset((x - 90).ref, ${top.wordY}.ref)`,
      `.offset(${play.x}.ref, ${play.y}.ref)`,
      `Modifier.size(${play.glyph}.ref)`,
      `.offset(344.ref, ${clock.y + 5}.ref).width(120.ref)`,
      `Modifier.offset(${clock.endX}.ref, ${clock.y + 5}.ref)`,
      `val barX = if (live) ${live.barX} else ${bar.x}`,
      `val barW = if (live) ${live.barWide} else ${bar.wide}`,
      `.offset(barX.ref, ${bar.y}.ref)`,
      `.size(barW.ref, ${bar.high}.ref)`,
      `Modifier.offset(${rate.x}.ref, ${rate.y}.ref)`,
      `Modifier.offset(${rate.x}.ref, ${rate.hintY}.ref)`,
      `Modifier.offset(${rate.x}.ref, ${logo.y}.ref).size(${logo.wide}.ref, ${logo.high}.ref)`,
      `STRIP_X = ${strip.x}`,
      `STRIP_Y = ${strip.y}`,
      `Modifier.offset(${age.x}.ref, ${age.y}.ref).height(${age.high}.ref)`,
      `end = ${moment.right}.ref, bottom = (if (raised) ${moment.raised} else ${moment.resting}).ref`,
      `RAISED = ${cue.raised}`,
      `RESTING = ${cue.resting}`,
      `PANEL_PAD_V = ${PANEL.y}`,
      `PANEL_INNER_H = ${PANEL.across}`,
      `PANEL_INNER_V = ${PANEL.down}`,
      `COL_GAP = ${PANEL.beside}`,
      `ROW_HIGH = ${PANEL.high}`,
      `ROW_GAP = ${PANEL.step - PANEL.high}`,
    ]) {
      expect({ said, there: kotlin.includes(said) }).toEqual({ said, there: true });
    }
    // The time ends 12 before the line, as Android's 344 and 120 do.
    expect(clock.x + clock.wide).toBe(344 + 120);
  });

  it("keeps the knob on the line, and two answers in the middle of the page", () => {
    expect(knobAt(0)).toBe(0);
    expect(knobAt(0.5)).toBe(516);
    expect(knobAt(1)).toBe(1032);
    const [first, second] = pairPlaces([300, 200]);
    expect(first).toBe(1920 - (second! + 200));
    expect(second! - (first! + 300)).toBe(24);
  });

  it("marks what is chosen in the panel in white, as the menus do, and never in the accent", () => {
    const panel = SCREEN.slice(SCREEN.indexOf("<Show when={panelOpen()}>"), SCREEN.indexOf("<Show when={asking()}>"));
    expect(panel).toContain("item.active ? white(14)");
    expect(panel).not.toContain("COLOUR.accent");
  });

  it("fits the panel's columns and lines inside it", () => {
    for (const speed of [true, false]) {
      const last = panelColumns(speed)[speed ? 2 : 1]!;
      expect(last.x + last.wide).toBeLessThanOrEqual(1920 - 72 - PANEL.across);
      expect(last.x + last.wide).toBeGreaterThan(1920 - 72 - PANEL.across - 4);
    }
    const foot = PANEL.y + PANEL.down + PANEL.rows + PANEL_ROWS * PANEL.step - (PANEL.step - PANEL.high);
    expect(foot).toBeLessThanOrEqual(1080 - PANEL.y - PANEL.down);
  });
});

describe("the subtitles over the film", () => {
  it("are drawn in the size, colour and background chosen in Settings", () => {
    expect(cueLook({ size: "1", color: "#ffffff", background: "none" })).toEqual({
      size: 40,
      grow: 1,
      yellow: false,
      dark: 60,
    });
    expect(cueLook({ size: "0", color: "#ffff00", background: "black" })).toEqual({
      size: 32,
      grow: 0.8,
      yellow: true,
      dark: 92,
    });
    expect(cueLook({ size: "2", color: "#ffffff", background: "none" }).size).toBe(52);
    expect(SCREEN).toContain("ROUTE.profileSettings()");
  });
});

describe("saying something is wrong with what is playing", () => {
  it("asks about the website's four things, in its words and under its codes", () => {
    expect(REPORT_KINDS.map((kind) => [kind.code, kind.key])).toEqual([
      ["viewer_playback", "settings.playback"],
      ["viewer_audio", "player.audio"],
      ["viewer_subtitles", "player.subtitles"],
      ["viewer_other", "player.other"],
    ]);
  });

  it("names this build", () => {
    const config = readFileSync(join(ROOT, "apps/roku/roku-config.ts"), "utf8");
    const part = (name: string) => config.match(new RegExp(`${name}_version: (\\d+)`))?.[1];
    expect(BUILD).toBe(`roku ${part("major")}.${part("minor")}.${part("build")}`);
  });

  it("says where in what, and nobody's name", () => {
    expect(reportDetail("tv:102", { season: 1, episode: 3 }, 61_250, "playing")).toBe(
      "title=tv:102 episode=1x3 at_ms=61250 state=playing",
    );
    expect(reportDetail("movie:205", undefined, -40, "failed")).toBe("title=movie:205 at_ms=0 state=failed");
  });

  it("is offered to members, and only with its own words", () => {
    const both = { "report.problem": "Report a problem", "report.sent": "Thanks" };
    expect(reportOffered(1, both)).toBe(true);
    expect(reportOffered(0, both)).toBe(false);
    expect(reportOffered(1, { "report.problem": "Report a problem" })).toBe(false);
  });

  it("sends the line the remote is on, once, and closes on Back", () => {
    const down = reportPress(reportOpened(), "down").panel!;
    expect(down.at).toBe(1);
    const sent = reportPress(down, "ok");
    expect(sent.send).toBe("viewer_audio");
    expect(reportPress(sent.panel!, "ok").send).toBeUndefined();
    expect(reportPress(sent.panel!, "back").panel).toBeNull();
    expect(reportPress({ at: 1, stands: "sent" }, "ok").panel).toBeNull();
    expect(reportPress({ at: 1, stands: "failed" }, "ok").send).toBe("viewer_audio");
  });

  it("keeps the arrows to itself, and says thanks only for an answer the server means as one", () => {
    expect(SCREEN.indexOf("if (report() !== null) {")).toBeGreaterThan(-1);
    expect(SCREEN.indexOf("if (report() !== null) {")).toBeLessThan(SCREEN.indexOf("if (panelOpen()) {\n      const col"));
    expect(SCREEN).toContain('props.shell.send("POST", ROUTE.reports()');
    expect(SCREEN).toContain('stands: status >= 200 && status < 300 ? "sent" : "failed"');
  });
});

describe("choosing another episode from the player", () => {
  const series = {
    title: "tv:102",
    seasons: [{ number: 1, episode_count: 2 }, { number: 2, episode_count: 2 }],
    resume: { episode: { season: 1, episode: 1 } },
  } as unknown as TitleDetail;

  it("has its button between the next episode and the flag, as the other televisions do", () => {
    expect(topControlsOf({ seekable: true, next: true, episodes: true, report: true })).toEqual([
      "back",
      "restart",
      "next",
      "episodes",
      "report",
    ]);
    expect(topControlsOf({ seekable: false, next: true, episodes: true, report: false })).toEqual(["back"]);
  });

  it("is offered for an episode of the series in hand, and not for a film or another title's seasons", () => {
    expect(episodesOffered({ title: "tv:102", episode: { season: 1, episode: 1 } }, series)).toBe(true);
    expect(episodesOffered({ title: "movie:205" }, series)).toBe(false);
    expect(episodesOffered({ title: "tv:7", episode: { season: 1, episode: 1 } }, series)).toBe(false);
    expect(episodesOffered({ title: "tv:102", episode: { season: 1, episode: 1 } }, null)).toBe(false);
  });

  it("opens on the episode playing, not the one kept to go on from", () => {
    const focus = new EpisodesFocus(series, { season: 2, episode: 2 });
    expect(focus.seasonNumber).toBe(2);
    focus.land(2, [{ number: 1 }, { number: 2 }] as never);
    expect(focus.card).toBe(1);
  });

  it("goes back to the one playing rather than starting it again", () => {
    expect(isPlaying({ season: 2, episode: 2 }, 2, 2)).toBe(true);
    expect(isPlaying({ season: 2, episode: 2 }, 1, 2)).toBe(false);
    expect(isPlaying(undefined, 1, 1)).toBe(false);
  });

  it("draws the page over the film, which takes the keys until it is left", () => {
    expect(SCREEN).toContain("<Episodes");
    expect(SCREEN).toContain('focusId={{ id: "player-episodes" }}');
    expect(SCREEN).toContain("if (browsing() || asking() || failed()) return false;");
    expect(SCREEN).toContain("!panelOpen() && !asking() && !browsing() && report() === null");
  });
});
