// A title's page: which lines it has, and what each key does. Needs no SDK and no Roku.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import type { Episode, TitleDetail } from "../contract";
import { MENU_LINE, REACTION_TIP, tipPlaces } from "../numbers";
import { factsUnder } from "../type";
import { comingOn } from "../words";
import {
  EpisodesFocus,
  MoreLikeFocus,
  REACTION_COUNT,
  REMINDER,
  ReminderAsk,
  TitleFocus,
  cardIn,
  cardsOf,
  creditsOf,
  lineWord,
  linesOf,
  playWord,
} from "../title";

const WORDS: Record<string, string> = {
  "common.play": "P",
  "title.resume": "R",
  "title.play_episode": "E{n}",
  "title.continue_episode": "C{n}",
  "title.episodes_more": "EM",
  "title.more_like": "ML",
  "list.add": "A",
  "list.added": "D",
  "remind.me": "RM",
  "remind.set": "RS",
  "gate.coming": "On {date}",
};

function film(extra: Partial<TitleDetail> = {}): TitleDetail {
  return { name: "f", title: "movie:1", ...extra };
}

function series(extra: Partial<TitleDetail> = {}): TitleDetail {
  return { name: "s", title: "tv:1", seasons: [{ number: 1, episode_count: 8 }], ...extra };
}

describe("the numbers of the menu and of the word over a reaction", () => {
  const TV = join(__dirname, "..", "..", "..", "..", "apps/android/surfaces/tv/src/main/kotlin/streams/tv");

  it("are the other televisions'", () => {
    const menu = readFileSync(join(TV, "parts/Menu.kt"), "utf8");
    for (const said of [
      `.height(${MENU_LINE.high}.ref)`,
      `spacedBy(${MENU_LINE.gap}.ref)`,
      `offset(${MENU_LINE.iconX}.ref).size(${MENU_LINE.icon}.ref)`,
      `if (lines.any { it.icon != null }) ${MENU_LINE.wordsX}`,
      `end = ${MENU_LINE.wordsEnd}.ref`,
    ]) {
      expect({ said, there: menu.includes(said) }).toEqual({ said, there: true });
    }
    const reactions = readFileSync(join(TV, "title/Reactions.kt"), "utf8");
    for (const said of [
      `(top - ${REACTION_TIP.above}).ref`,
      `.height(${REACTION_TIP.high}.ref)`,
      `padding(horizontal = ${REACTION_TIP.inset}.ref)`,
      `fontSize = ${REACTION_TIP.size}.refType`,
      `Modifier.size(${REACTION_TIP.pointWide}.ref, ${REACTION_TIP.pointHigh}.ref)`,
    ]) {
      expect({ said, there: reactions.includes(said) }).toEqual({ said, there: true });
    }
  });

  it("keep the word inside the page and its point under the reaction, in both directions", () => {
    // The first reaction's middle is at 122: a long word starts at the page's edge, its point does not move.
    expect(tipPlaces(122, 200, false)).toEqual({ x: 72, point: 114 });
    expect(tipPlaces(122, 60, false)).toEqual({ x: 92, point: 114 });
    // The point stays off the round end.
    expect(tipPlaces(80, 100, false)).toEqual({ x: 72, point: 88 });
    expect(tipPlaces(1920 - 122, 200, true)).toEqual({ x: 1920 - 72 - 200, point: 1920 - 114 - 16 });
  });
});

describe("a title that has not arrived", () => {
  const soon = (extra: Partial<TitleDetail> = {}): TitleDetail => film({ available_from: "2027-01-14", ...extra });

  it("has a last line to be reminded of it, and no other title has", () => {
    expect(linesOf(soon())).toEqual(["play", "list", "remind"]);
    expect(linesOf(film())).toEqual(["play", "list"]);
    expect(lineWord("remind", soon(), false, WORDS)).toBe("RM");
    expect(lineWord("remind", soon(), false, WORDS, true)).toBe("RS");
  });

  it("opens the question from that line, and holds what was answered", () => {
    const focus = new TitleFocus(soon({ reminder_set: true }), 2);
    expect(focus.reminded).toBe(true);
    expect(focus.press("ok")).toEqual({ kind: "remind" });
    const title = soon().title;
    expect(focus.putBack({ command: { command: "remind", on: true, title }, was: false, why: "" }, title)).toBe(true);
    expect(focus.reminded).toBe(false);
    expect(focus.saved).toBe(false);
  });

  it("asks with the line that leaves in focus, and turns only on the other", () => {
    const ask = new ReminderAsk();
    expect(ask.press("ok")).toBe("leave");
    expect(ask.press("up")).toBe(null);
    expect(ask.press("ok")).toBe("turn");
    expect(ask.at).toBe(0);
    expect(ask.press("left")).toBe("leave");
    expect(ask.press("back")).toBe("leave");
    ask.press("down");
    expect(ask.at).toBe(1);
  });

  it("says its day with the year only when it is far off", () => {
    const today = { year: 2026, month: 12, day: 31 };
    expect(comingOn(WORDS, "2027-01-14", "en", today)).toBe("On \u206814 January\u2069");
    expect(comingOn(WORDS, "2028-01-14", "en", today)).toBe("On \u206814 January 2028\u2069");
    expect(comingOn(WORDS, "soon", "en", today)).toBe("");
  });

  it("has its poster and lines where Android TV has them", () => {
    const view = readFileSync(
      join(__dirname, "..", "..", "..", "..", "apps/android/surfaces/tv/src/main/java/streams/tv/reminder/ReminderView.java"),
      "utf8",
    );
    expect(view).toContain(`POSTER_WIDE = ${REMINDER.posterWide};`);
    expect(view).toContain(`POSTER_HIGH = ${REMINDER.posterHigh};`);
    expect(view).toContain(`GAP = ${REMINDER.gap};`);
    expect(view).toContain(`HEAD = ${REMINDER.top - REMINDER.gap};`);
  });
});

describe("the head of a title's other pages", () => {
  it("puts the facts under the name, however many lines it takes, or under the logo", () => {
    expect(factsUnder(null, 640, 2, "1")).toBe(220);
    expect(factsUnder("Low Tide", 640, 2, "1")).toBe(152);
    expect(factsUnder("Northern Harbour", 440, 3, "1")).toBe(214);
    expect(factsUnder("A name that is far too long for the room this page has to give it", 440, 3, "1")).toBe(276);
  });

  it("allows for the width of capitals, so a heading on two lines does not lie under the facts", () => {
    expect(factsUnder("NORTHERN HARBOUR", 640, 2, "1")).toBe(214);
  });
});

describe("the menu's lines", () => {
  it("gives a plain film two lines: play, and the list", () => {
    expect(linesOf(film())).toEqual(["play", "list"]);
  });

  it("adds episodes for anything with seasons, and the grid for anything with titles like it", () => {
    expect(linesOf(series())).toEqual(["play", "episodes", "list"]);
    expect(linesOf(film({ more_like_this: [{ name: "x", title: "movie:2" }] }))).toEqual([
      "play",
      "more",
      "list",
    ]);
  });

  it("does not add a line for an empty list of seasons or an empty grid", () => {
    expect(linesOf(film({ seasons: [], more_like_this: [] }))).toEqual(["play", "list"]);
  });
});

describe("what the first line says", () => {
  it("says play for a film, and resume for one already started", () => {
    expect(playWord(film(), WORDS)).toBe("P");
    expect(playWord(film({ resume: { position_s: 400 } }), WORDS)).toBe("R");
  });

  it("names the episode for a series, and carries on with one already started", () => {
    expect(playWord(series(), WORDS)).toBe("E⁨1⁩");
    const started = series({ resume: { position_s: 90, episode: { season: 2, episode: 4 } } });
    expect(playWord(started, WORDS)).toBe("C⁨4⁩");
  });

  it("names the episode rather than carrying on when the position is zero", () => {
    const fresh = series({ resume: { position_s: 0, episode: { season: 1, episode: 3 } } });
    expect(playWord(fresh, WORDS)).toBe("E⁨3⁩");
  });

  it("isolates the number, so a right to left line keeps it in its own order", () => {
    expect(playWord(series(), WORDS)).toContain("⁨");
    expect(playWord(series(), WORDS)).toContain("⁩");
  });
});

describe("the remote on a title's page", () => {
  it("opens on the menu's first line", () => {
    const focus = new TitleFocus(series());
    expect(focus.part).toBe("menu");
    expect(focus.here).toBe("play");
  });

  it("opens on the line the page was left on, when coming back", () => {
    expect(new TitleFocus(series(), 1).here).toBe("episodes");
    // A line that no longer exists cannot be opened on.
    expect(new TitleFocus(film(), 5).here).toBe("list");
  });

  it("stays at the last line on Down, as note 187 asks", () => {
    const focus = new TitleFocus(film());
    focus.press("down");
    expect(focus.here).toBe("list");
    focus.press("down");
    expect(focus.here).toBe("list");
  });

  it("goes up from the first line to the three ratings", () => {
    const focus = new TitleFocus(film());
    focus.press("up");
    expect(focus.part).toBe("reactions");
  });

  it("goes back on Left from the menu, as Back does", () => {
    expect(new TitleFocus(film()).press("left")).toEqual({ kind: "back" });
  });

  it("goes back to what the server has when a rating or My List is refused, and only on its own page", () => {
    const focus = new TitleFocus(film({ in_list: false, rating: "up" }));
    const title = film().title;
    focus.saved = true;
    focus.rating = "down";
    expect(focus.putBack({ command: { command: "list", in_list: true, title: "movie:0" }, was: false, why: "" }, title)).toBe(false);
    expect(focus.saved).toBe(true);
    expect(focus.putBack({ command: { command: "list", in_list: true, title }, was: false, why: "" }, title)).toBe(true);
    expect(focus.saved).toBe(false);
    expect(focus.rating).toBe("down");
    expect(focus.putBack({ command: { command: "rate", rating: "down", title }, was: "up", why: "" }, title)).toBe(true);
    expect(focus.rating).toBe("up");
  });

  it("moves along the three ratings on Left and Right, and stops at each end", () => {
    const focus = new TitleFocus(film());
    focus.press("up");
    expect(focus.reaction).toBe(1);
    focus.press("left");
    expect(focus.reaction).toBe(0);
    focus.press("left");
    expect(focus.reaction).toBe(0);
    focus.press("right");
    focus.press("right");
    expect(focus.reaction).toBe(REACTION_COUNT - 1);
    focus.press("right");
    expect(focus.reaction).toBe(REACTION_COUNT - 1);
  });

  it("returns from the ratings to the menu on Back, and only then leaves", () => {
    const focus = new TitleFocus(film());
    focus.press("up");
    expect(focus.press("back")).toEqual({ kind: "nothing" });
    expect(focus.part).toBe("menu");
    expect(focus.press("back")).toEqual({ kind: "back" });
  });
});

describe("what a press does", () => {
  it("plays, opens episodes, opens the grid", () => {
    const focus = new TitleFocus(series({ more_like_this: [{ name: "x", title: "movie:2" }] }));
    expect(focus.press("ok")).toEqual({ kind: "play" });
    focus.press("down");
    expect(focus.press("ok")).toEqual({ kind: "episodes" });
    focus.press("down");
    expect(focus.press("ok")).toEqual({ kind: "more" });
  });

  it("saves to the list and takes it back, and the line's word follows", () => {
    const focus = new TitleFocus(film());
    focus.press("down");
    expect(focus.saved).toBe(false);
    expect(focus.press("ok")).toEqual({ kind: "list" });
    expect(focus.saved).toBe(true);
    focus.press("ok");
    expect(focus.saved).toBe(false);
  });

  it("starts from what the server said about the title", () => {
    expect(new TitleFocus(film({ in_list: true })).saved).toBe(true);
    expect(new TitleFocus(film({ rating: "love" })).rating).toBe("love");
  });

  it("sets a rating, and takes it back when the same one is pressed again", () => {
    const focus = new TitleFocus(film());
    focus.press("up");
    expect(focus.press("ok")).toEqual({ kind: "rate", rating: "up" });
    expect(focus.press("ok")).toEqual({ kind: "rate", rating: null });
    focus.press("left");
    expect(focus.press("ok")).toEqual({ kind: "rate", rating: "down" });
  });
});

describe("title eligibility against active tier and blocked titles", () => {
  it("hides menu actions and blocks playback when the certificate exceeds the tier", () => {
    const mature = film({ age: { label: "15", tone: "red" } });
    expect(linesOf(mature, "older_kids")).toEqual([]);
    const blocked = new TitleFocus(mature, 0, "older_kids");
    expect(blocked.allowed).toBe(false);
    expect(blocked.press("ok")).toEqual({ kind: "nothing" });
    expect(blocked.press("up")).toEqual({ kind: "nothing" });
    expect(blocked.press("back")).toEqual({ kind: "back" });
    expect(blocked.press("left")).toEqual({ kind: "back" });

    expect(linesOf(mature, "fifteen")).toEqual(["play", "list"]);
    const allowed = new TitleFocus(mature, 0, "fifteen");
    expect(allowed.allowed).toBe(true);
    expect(allowed.press("ok")).toEqual({ kind: "play" });
  });

  it("blocks titles named in blocked_titles regardless of tier", () => {
    const named = film({ name: "Sample Film" });
    expect(linesOf(named, "adult", ["Sample Film"])).toEqual([]);
    const focus = new TitleFocus(named, 0, "adult", ["Sample Film"]);
    expect(focus.allowed).toBe(false);
    expect(focus.press("ok")).toEqual({ kind: "nothing" });
  });

  it("keeps unrated titles eligible when the server delivered them", () => {
    const unrated = film();
    expect(linesOf(unrated, "little_kids")).toEqual(["play", "list"]);
    expect(new TitleFocus(unrated, 0, "little_kids").allowed).toBe(true);
  });
});

describe("EpisodesFocus and stale-season guards", () => {
  const s1: Episode[] = [
    { number: 1, name: "Pilot", runtime_min: 48 },
    { number: 2, name: "Low Tide", runtime_min: 46 },
    { number: 3, name: "Breakwater", runtime_min: 52 },
  ];
  const s2: Episode[] = [{ number: 1, name: "Return", runtime_min: 50 }];
  const show = series({
    seasons: [
      { number: 1, episode_count: 3 },
      { number: 2, episode_count: 1 },
    ],
    resume: { position_s: 120, episode: { season: 1, episode: 2 } },
  });

  it("hides stale season cards while a new season is being fetched and clamps cardIn safely", () => {
    expect(cardIn(-1, 0)).toBe(0);
    expect(cardIn(5, 0)).toBe(0);
    expect(cardIn(5, 3)).toBe(2);
    expect(cardsOf({ season: 1, episodes: s1 }, 2)).toEqual([]);
    expect(cardsOf({ season: 1, episodes: s1 }, 1)).toEqual(s1);
  });

  it("opens on the resume episode, switches seasons without flashing stale episodes, and launches watch", () => {
    const ep = new EpisodesFocus(show);
    expect(ep.seasonNumber).toBe(1);
    expect(ep.episodes).toEqual([]);
    // Down while still loading does not produce -1
    ep.press("down");
    expect(ep.card).toBe(0);

    ep.land(1, s1);
    expect(ep.card).toBe(1); // episode 2 from resume!

    // Left enters season list at chosen season, Down selects season 2, OK triggers season load
    ep.press("left");
    expect(ep.inList).toBe(true);
    expect(ep.line).toBe(0);
    ep.press("down");
    expect(ep.press("ok")).toEqual({ kind: "season", season: 2 });
    // Season 1 cards are immediately hidden while Season 2 fetches!
    expect(ep.episodes).toEqual([]);
    expect(ep.press("ok")).toEqual({ kind: "none" });

    // Stale Season 1 response does not populate Season 2
    ep.land(1, s1);
    expect(ep.episodes).toEqual([]);

    // Season 2 lands and OK opens watch on (2, 1)
    ep.land(2, s2);
    expect(ep.episodes).toEqual(s2);
    expect(ep.press("ok")).toEqual({ kind: "watch", season: 2, episode: 1 });

    // Left twice leaves Episodes back to Title summary
    ep.press("left");
    expect(ep.inList).toBe(true);
    expect(ep.press("left")).toEqual({ kind: "leave" });
  });
});

describe("MoreLikeFocus", () => {
  it("walks a 4-across grid and leaves on Left from column 0 or Back", () => {
    const tiles = [1, 2, 3, 4, 5].map((n) => ({ title: `movie:${n}` as const, name: `T${n}` }));
    const m = new MoreLikeFocus(tiles);
    expect(m.press("left")).toEqual({ kind: "leave" });
    m.press("right");
    expect(m.at).toBe(1);
    m.press("left");
    expect(m.at).toBe(0);
    m.press("down");
    expect(m.at).toBe(4);
    expect(m.press("ok")).toEqual({ kind: "open", title: "movie:5" });
    expect(m.press("back")).toEqual({ kind: "leave" });
  });
});

describe("who is in it and who made it", () => {
  const W = { "title.starring": "Starring: {names}", "title.directed_by": "Directed by: {names}", "title.created_by": "Created by: {names}" };

  it("names a film's cast and directors, a series' creators", () => {
    expect(creditsOf(film({ cast: ["Ana", "Tom"], made_by: ["Jon"] }), W, false)).toEqual([
      "Starring: \u2068Ana, Tom\u2069",
      "Directed by: \u2068Jon\u2069",
    ]);
    expect(creditsOf(series({ made_by: ["Jon"] }), W, false)).toEqual(["Created by: \u2068Jon\u2069"]);
  });

  it("joins with the Arabic comma right to left, and draws nothing without names or words", () => {
    expect(creditsOf(film({ cast: ["A", "B"] }), W, true)).toEqual(["Starring: \u2068A\u060C B\u2069"]);
    expect(creditsOf(film(), W, false)).toEqual([]);
    expect(creditsOf(film({ cast: ["A"] }), {}, false)).toEqual([]);
  });
});

describe("a title partly watched", () => {
  const begun = () => film({ resume: { position_s: 600 } });

  it("has a line that takes it out of Continue Watching", () => {
    expect(linesOf(begun())).toEqual(["play", "list", "remove"]);
  });

  it("is sent away by that line, which goes with it", () => {
    const focus = new TitleFocus(begun(), 2);
    expect(focus.press("ok")).toEqual({ kind: "remove" });
    expect(focus.here).toBe("list");
    expect(linesOf(begun(), null, undefined, focus.removed)).toEqual(["play", "list"]);
  });
});
