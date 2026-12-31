// A title's own page: which lines its menu has, what each key does, and what pressing a line means.
//
// A port of `apps/android/surfaces/tv/src/main/kotlin/streams/tv/title/TitlePage.kt:52-171` and the
// three reactions of `title/Reactions.kt:19-39`. Apart from the drawing, so it can be checked
// without a screen: `src/tests/title.test.ts`.
//
// Note 187's rules for this page (`notes/187-tv-navigation-per-page-2026-11-08.md:35`): Left on the
// menu goes back, the line opened is kept when coming back, and Down at the last line stays.

import type { Episode, Rating, SeasonSummary, Tile, TitleDetail, TitleKey } from "./contract";
import { POSTERS_ACROSS, gridMove } from "./focus";
import type { Word } from "./keys";
import type { Unsaved } from "./ports";
import { eligible, type Tier } from "./tier";
import { KEY, fill, number as formatNumber, say } from "./words";

/** The two places the remote can be on a title's page. (`TitlePage.kt:52`) */
export type Part = "reactions" | "menu";

/** The lines the menu can have, in the order they are drawn. (`TitlePage.kt:54`) */
export type Line = "play" | "episodes" | "more" | "list" | "remove" | "remind";

/**
 * The three ways to rate a title, in the order the row draws them. The words are keys: three faces
 * and no words at all is the clearest case on this surface of a control a person cannot hear.
 * (`Reactions.kt:22-26,34-39`)
 */
export const FACES: { rating: Rating; word: string }[] = [
  { rating: "down", word: "player.down" },
  { rating: "up", word: "player.up" },
  { rating: "love", word: "player.love" },
];

export const REACTION_COUNT = FACES.length;

/** What a line will do, for the caller to carry out. */
export type Deed =
  | { kind: "play" }
  | { kind: "episodes" }
  | { kind: "more" }
  | { kind: "list" }
  | { kind: "remove" }
  | { kind: "remind" }
  | { kind: "rate"; rating: Rating | null }
  | { kind: "back" }
  | { kind: "nothing" };

/** A series, by its key. (`TitlePage.kt:56`) */
export function isSeries(data: TitleDetail): boolean {
  return data.title.startsWith("tv:");
}

/** True for a title that has not arrived: the only kind there is something to be reminded of. */
export function coming(data: TitleDetail): boolean {
  return data.available_from !== undefined && data.name !== "";
}

/**
 * The lines this title's menu has. A film has no episodes; a title with nothing like it has no
 * grid; a title outside the viewer's tier or on the blocked list has no playable menu.
 * (`TitlePage.kt:101-106`)
 */
export function linesOf(
  data: TitleDetail,
  tier: Tier | null = null,
  blockedTitles?: readonly string[],
  removed = false,
): Line[] {
  if (!eligible(tier, data, blockedTitles)) return [];
  const lines: Line[] = ["play"];
  if (data.seasons !== undefined && data.seasons.length > 0) lines.push("episodes");
  if (data.more_like_this !== undefined && data.more_like_this.length > 0) lines.push("more");
  lines.push("list");
  if (data.resume !== undefined && !removed) lines.push("remove");
  // Only a title still to come has a day, and it is the last line so none of the others moves.
  if (coming(data)) lines.push("remind");
  return lines;
}

/**
 * The first line of the page says what pressing it will do: play, resume, or carry on with an
 * episode by its number. (`TitlePage.kt:72-83`)
 */
export function playWord(data: TitleDetail, words: Record<string, string>): string {
  const resume = data.resume;
  const episode = resume?.episode;
  let word: string;
  if (!isSeries(data) && resume !== undefined) word = say(words, KEY.titleResume);
  else if (!isSeries(data)) word = say(words, KEY.play);
  else if (episode !== undefined && (resume?.position_s ?? 0) > 0) word = say(words, KEY.titleContinueEpisode);
  else word = say(words, KEY.titlePlayEpisode);
  const digits = say(words, KEY.digits);
  return fill(word, "n", formatNumber(episode?.episode ?? 1, digits));
}

/** What each line of the menu is called, and whether the list line shows as saved. (`TitlePage.kt:173-186`) */
export function lineWord(
  line: Line,
  data: TitleDetail,
  saved: boolean,
  words: Record<string, string>,
  reminded = false,
): string {
  switch (line) {
    case "play":
      return playWord(data, words);
    case "episodes":
      return say(words, KEY.titleEpisodesMore);
    case "more":
      return say(words, KEY.titleMoreLike);
    case "list":
      return say(words, saved ? KEY.listAdded : KEY.listAdd);
    case "remove":
      return say(words, KEY.rowContinueRemove);
    case "remind":
      return say(words, reminded ? KEY.remindSet : KEY.remindMe);
    default:
      return "";
  }
}

/** Where the remote is on a title's page, and what each key does there. */
export class TitleFocus {
  part: Part = "menu";
  /** Which line of the menu. Kept by the page so coming back lands on it. (`TitlePage.kt:90`) */
  line: number;
  /** Which of the three reactions. The middle one is where the row opens. (`TitlePage.kt:109`) */
  reaction = 1;
  /** True once the viewer has saved the title. (`TitlePage.kt:111`) */
  saved: boolean;
  rating: Rating | null;
  /** True once the viewer has asked to be told when the title arrives. */
  reminded: boolean;

  /** True when the title's certificate and name are allowed under the active tier. */
  readonly allowed: boolean;

  /** Taken out of Continue Watching here, before the server's next answer says so. */
  removed = false;

  private lines: Line[];

  constructor(
    data: TitleDetail,
    line = 0,
    tier: Tier | null = null,
    blockedTitles?: readonly string[],
  ) {
    this.allowed = eligible(tier, data, blockedTitles);
    this.lines = linesOf(data, tier, blockedTitles);
    this.line = this.lines.length === 0 ? 0 : Math.min(line, this.lines.length - 1);
    this.saved = data.in_list === true;
    this.rating = data.rating ?? null;
    this.reminded = data.reminder_set === true;
  }

  get here(): Line | null {
    return this.lines[this.line] ?? null;
  }

  /**
   * A key press. The answer is what to do: `nothing` when the press only moved the focus, and
   * `back` when the page should leave. Every branch is `TitlePage.kt:143-171`.
   */
  press(word: Word): Deed {
    if (!this.allowed) {
      if (word === "left" || word === "back") return { kind: "back" };
      return { kind: "nothing" };
    }
    switch (word) {
      case "up":
        if (this.part === "menu" && this.line > 0) this.line -= 1;
        else if (this.part === "menu") this.part = "reactions";
        return { kind: "nothing" };
      case "down":
        if (this.part === "reactions") this.part = "menu";
        else if (this.line < this.lines.length - 1) this.line += 1;
        return { kind: "nothing" };
      // The menu sits at the left edge: Left from it goes back, as Back does. (`TitlePage.kt:154`)
      case "left":
        if (this.part === "reactions" && this.reaction > 0) this.reaction -= 1;
        else if (this.part === "menu") return { kind: "back" };
        return { kind: "nothing" };
      case "right":
        if (this.part === "reactions" && this.reaction < REACTION_COUNT - 1) this.reaction += 1;
        return { kind: "nothing" };
      case "ok":
        if (this.part === "reactions") return { kind: "rate", rating: this.rate() };
        if (this.here === "play") return { kind: "play" };
        if (this.here === "episodes") return { kind: "episodes" };
        if (this.here === "remind") return { kind: "remind" };
        if (this.here === "list") {
          this.saved = !this.saved;
          return { kind: "list" };
        }
        if (this.here === "remove") {
          this.removed = true;
          this.lines = this.lines.filter((line) => line !== "remove");
          this.line = Math.min(this.line, this.lines.length - 1);
          return { kind: "remove" };
        }
        return { kind: "more" };
      // From the ratings Back returns to the menu first, then leaves the title. (`TitlePage.kt:167-168`)
      case "back":
        if (this.part === "reactions") {
          this.part = "menu";
          return { kind: "nothing" };
        }
        return { kind: "back" };
      default:
        return { kind: "nothing" };
    }
  }

  /** A change to this title that the server did not take goes back to what stood before it. */
  putBack(lost: Unsaved, title: TitleKey): boolean {
    if (lost.command.command === "list" && lost.command.title === title) this.saved = lost.was === true;
    else if (lost.command.command === "rate" && lost.command.title === title) this.rating = lost.was as Rating | null;
    else if (lost.command.command === "remind" && lost.command.title === title) this.reminded = lost.was === true;
    else return false;
    return true;
  }

  /** Pressing a reaction that is already chosen takes it back. (`TitlePage.kt:132-136`) */
  private rate(): Rating | null {
    const asked = FACES[this.reaction]?.rating ?? null;
    this.rating = this.rating === asked ? null : asked;
    return this.rating;
  }
}

/** The reminder's question: turn it (0) or leave (1). It opens on the line that leaves. (`reminder/Ask.java`) */
export class ReminderAsk {
  at: 0 | 1 = 1;

  press(word: Word): "turn" | "leave" | null {
    if (word === "up") this.at = 0;
    else if (word === "down") this.at = 1;
    else if (word === "left" || word === "back") return "leave";
    else if (word === "ok") return this.at === 0 ? "turn" : "leave";
    return null;
  }
}

/** Where the reminder's page puts its poster and its two lines. (`reminder/ReminderView.java`) */
export const REMINDER = { top: 203, posterWide: 311, posterHigh: 504, gap: 25, lineWide: 395 } as const;

// --------------------------------------------------------------------------- Episodes & More Like

/** Measured 1920x1080 Episodes screen geometry (`05-episodes-screen-1920x1080.jpg`, `android-tv.md`). */
export const EPISODES_LAYOUT = {
  leftWide: 640,
  logoWide: 480,
  logoHigh: 130,
  headY: 70,
  seasonY: 346,
  seasonWide: 546,
  seasonHigh: 62,
  seasonGap: 6,
  stillX: 775,
  stillY: 138,
  stillWide: 459,
  stillHigh: 261,
  cardStep: 284,
  wordsX: 1268,
  wordsWide: 580,
  near: 4,
} as const;

export interface ArrivedSeason {
  readonly season: number;
  readonly episodes: readonly Episode[];
}

export const NOTHING_ARRIVED: ArrivedSeason = { season: 0, episodes: [] };

/**
 * Returns the cards only when the arrived payload matches the currently chosen season; returns
 * empty while a new season is being fetched so previous-season episodes never flash under the new
 * season's highlight (`Episodes.kt:153-168`).
 */
export function cardsOf(arrived: ArrivedSeason, season: number): readonly Episode[] {
  return arrived.season === season ? arrived.episodes : [];
}

/** Clamps a card index safely into `[0, max(0, count - 1)]` (`Episodes.kt:177`). */
export function cardIn(card: number, count: number): number {
  return Math.max(0, Math.min(card, Math.max(0, count - 1)));
}

export type EpisodesDid =
  | { kind: "none" }
  | { kind: "moved" }
  | { kind: "season"; season: number }
  | { kind: "watch"; season: number; episode: number }
  | { kind: "leave" };

/** Pure navigation and season-loading state machine for Episodes (`Episodes.kt:181-286`). */
export class EpisodesFocus {
  readonly seasons: readonly SeasonSummary[];
  chosen: number;
  inList = false;
  line: number;
  card = 0;
  arrived: ArrivedSeason = NOTHING_ARRIVED;
  private placed: boolean;
  private readonly resumeSeason: number | null;
  private readonly resumeEpisode: number | null;

  /** `playing` is the episode on screen when the page lies over the player: it opens there. */
  constructor(data: TitleDetail, playing?: { season: number; episode: number }) {
    this.seasons = data.seasons ?? [];
    const on = playing ?? data.resume?.episode;
    this.resumeSeason = on?.season ?? null;
    this.resumeEpisode = on?.episode ?? null;
    const found =
      this.resumeSeason !== null
        ? this.seasons.findIndex((s) => s.number === this.resumeSeason)
        : -1;
    this.chosen = found >= 0 ? found : 0;
    this.line = this.chosen;
    this.placed = on === undefined;
  }

  get seasonNumber(): number {
    return this.seasons[this.chosen]?.number ?? 1;
  }

  get episodes(): readonly Episode[] {
    return cardsOf(this.arrived, this.seasonNumber);
  }

  /** Lands fetched season episodes and places focus on the resume episode once if applicable. */
  land(season: number, episodes: readonly Episode[]): void {
    this.arrived = { season, episodes };
    if (season !== this.seasonNumber) return;
    if (!this.placed && episodes.length > 0 && this.resumeSeason === season && this.resumeEpisode !== null) {
      const idx = episodes.findIndex((ep) => ep.number === this.resumeEpisode);
      this.card = idx >= 0 ? idx : 0;
      this.placed = true;
    } else {
      this.card = cardIn(this.card, episodes.length);
      if (episodes.length > 0) this.placed = true;
    }
  }

  press(word: Word): EpisodesDid {
    switch (word) {
      case "up":
        if (this.inList) {
          this.line = Math.max(0, this.line - 1);
        } else {
          this.card = Math.max(0, this.card - 1);
        }
        return { kind: "moved" };
      case "down":
        if (this.inList) {
          this.line = Math.min(Math.max(0, this.seasons.length - 1), this.line + 1);
        } else {
          this.card = cardIn(this.card + 1, this.episodes.length);
        }
        return { kind: "moved" };
      case "left":
        if (this.inList) return { kind: "leave" };
        this.inList = true;
        this.line = this.chosen;
        return { kind: "moved" };
      case "right":
        this.inList = false;
        return { kind: "moved" };
      case "ok":
        if (this.inList) {
          const nextSeason = this.seasons[this.line]?.number ?? 1;
          const changed = this.chosen !== this.line;
          this.chosen = this.line;
          this.card = 0;
          this.inList = false;
          return changed ? { kind: "season", season: nextSeason } : { kind: "moved" };
        }
        {
          const ep = this.episodes[this.card];
          if (ep !== undefined) {
            return { kind: "watch", season: this.arrived.season, episode: ep.number };
          }
          return { kind: "none" };
        }
      case "back":
        return { kind: "leave" };
      default:
        return { kind: "none" };
    }
  }
}

export type MoreLikeDid =
  | { kind: "none" }
  | { kind: "moved" }
  | { kind: "open"; title: TitleKey }
  | { kind: "leave" };

/** Pure 4-across grid state machine for More Like This (`MoreLike.kt:35-65`). */
export class MoreLikeFocus {
  at = 0;

  constructor(private readonly tiles: readonly Tile[]) {}

  press(word: Word): MoreLikeDid {
    switch (word) {
      case "ok": {
        const chosen = this.tiles[this.at];
        return chosen !== undefined ? { kind: "open", title: chosen.title } : { kind: "none" };
      }
      case "back":
        return { kind: "leave" };
      case "left":
        if (this.tiles.length === 0 || this.at % POSTERS_ACROSS === 0) return { kind: "leave" };
        this.at = gridMove(this.at, word, this.tiles.length - 1);
        return { kind: "moved" };
      default: {
        if (this.tiles.length === 0) return { kind: "none" };
        const next = gridMove(this.at, word, this.tiles.length - 1);
        if (next !== this.at) {
          this.at = next;
          return { kind: "moved" };
        }
        return { kind: "none" };
      }
    }
  }
}

/**
 * Who is in a title and who made it, as lines under its story: `title.starring`, then
 * `title.created_by` for a series or `title.directed_by` for a film. An empty list, or a run without
 * the words, draws no line. Names are joined with a comma, the Arabic comma right to left.
 * (`kotlin/streams/tv/parts/Credits.kt`)
 */
export function creditsOf(data: TitleDetail, words: Record<string, string>, rtl: boolean): string[] {
  const comma = rtl ? "\u060C " : ", ";
  const out: string[] = [];
  const line = (key: string, names: readonly string[] | undefined): void => {
    const said = words[key] ?? "";
    const shown = (names ?? []).map((n) => n.trim()).filter((n) => n !== "");
    if (said !== "" && shown.length > 0) out.push(fill(said, "names", shown.join(comma)));
  };
  line("title.starring", data.cast);
  line(isSeries(data) ? "title.created_by" : "title.directed_by", data.made_by);
  return out;
}
