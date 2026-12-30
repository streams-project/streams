import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { Clock, Stop } from "../ports";
import { PANEL_ROWS, SPEED_WORKS, Waiting, cueLook, panelPushed, seekSeconds, stillYes } from "../screens/watching";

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

describe("the subtitles over the film", () => {
  it("are drawn in the size, colour and background chosen in Settings", () => {
    expect(cueLook({ size: "1", color: "#ffffff", background: "none" })).toEqual({
      font: "large",
      grow: 1,
      yellow: false,
      dark: 60,
    });
    expect(cueLook({ size: "0", color: "#ffff00", background: "black" })).toEqual({
      font: "medium",
      grow: 0.8,
      yellow: true,
      dark: 92,
    });
    expect(cueLook({ size: "2", color: "#ffffff", background: "none" }).font).toBe("xlarge");
    expect(SCREEN).toContain("ROUTE.profileSettings()");
  });
});
