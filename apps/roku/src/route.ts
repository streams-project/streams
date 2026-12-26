// What an address opens, for a family that cannot run the core.
//
// A MIRROR of `platform/core/src/routes.rs`, held to the fixture corpus and to the Rust source in
// `src/tests/route.test.ts`:
//   * `place` and `member_target` (`targetOf`) map every address into its contract `RouteTarget`;
//   * `safeNext` validates post-sign-in return addresses (`routes.rs:230-241`);
//   * `decideRoute` mirrors `routes::decide` (`routes.rs:248-300`), including `Hello.moved`
//     redirects, holding `Target::Wait` while `/v1/hello` is in flight on `/`, skipping Door
//     straight to `home`/`kids_home` when `accounts_required === false` (`96fbcb2a`), and opening
//     `start` (Door) only when `!member && accounts_required === true`.

import type { EpisodeRef, MovedAddress, RouteTarget, ScreenName, Target, TitleKey } from "./contract";

/** A path and its query, with the fragment, the trailing slash and the empty path handled. (`routes.rs:69-75`) */
export function split(address: string): { path: string; query: string } {
  const noFragment = address.split("#")[0] ?? "";
  const cut = noFragment.indexOf("?");
  const path = cut < 0 ? noFragment : noFragment.slice(0, cut);
  const query = cut < 0 ? "" : noFragment.slice(cut + 1);
  const trimmed = path.replace(/\/+$/, "");
  return { path: trimmed === "" ? "/" : trimmed, query };
}

/** The first value of any of these names in a query. (`routes.rs:77-83`) */
export function queryValue(query: string, names: string[]): string | null {
  for (const pair of query.split("&")) {
    const cut = pair.indexOf("=");
    if (cut < 0) continue;
    if (names.indexOf(pair.slice(0, cut)) >= 0) return pair.slice(cut + 1);
  }
  return null;
}

/**
 * Percent decoding, and nothing when the text is not valid. (`routes.rs:91-106`)
 *
 * `decodeURIComponent` throws on a broken escape and on bytes that are not UTF-8, which is the
 * same answer the Rust gives by handing back `None`: a malformed address decides nothing.
 */
export function decode(text: string): string | null {
  try {
    return decodeURIComponent(text);
  } catch {
    return null;
  }
}

/**
 * A title key, `kind:id`. The contract's own `TitleKey` is `movie:1001` or `tv:1001`
 * (`fixtures/2026-11-05/valid/TitleKey.film.json`), and a key with no kind or no id is not one.
 * (`routes.rs:108-110`, `TitleKey::parse`)
 */
export function titleKey(kind: string, id: string): TitleKey | null {
  if (kind === "" || id === "") return null;
  if (!/^[a-z]+$/.test(kind)) return null;
  if (!/^[A-Za-z0-9_-]+$/.test(id)) return null;
  return `${kind}:${id}` as TitleKey;
}

/** A title from its address form, `tv-1399`. (`routes.rs:174-178`) */
export function titleOf(slug: string): TitleKey | null {
  const cut = slug.indexOf("-");
  if (cut < 0) return null;
  return titleKey(slug.slice(0, cut), slug.slice(cut + 1));
}

/** The screens that live at a one-word address. (`routes.rs:112-124`) */
const ONE_WORD: Record<string, ScreenName> = {
  mine: "mine",
  search: "search",
  notifications: "notifications",
  games: "games",
  clips: "clips",
  help: "help",
  settings: "settings",
};

/** Season and episode of a watch address, both required. (`routes.rs:126-130`) */
export function episodeOf(query: string): EpisodeRef | null {
  const said = queryValue(query, ["season", "s"]);
  const toldEpisode = queryValue(query, ["episode", "e"]);
  if (said === null || toldEpisode === null) return null;
  return whole(said, toldEpisode);
}

/**
 * A season and episode pair from two pieces of text, or nothing when either is not a whole number.
 *
 * The emptiness check is not decoration: `Number("")` is 0 and `Number(" 2 ")` is 2, where the
 * Rust `"".parse::<u32>()` and `" 2 ".parse::<u32>()` both fail. Without it `?season=&episode=`
 * would open episode 0 of season 0, which is an episode no series has.
 */
function whole(first: string, second: string): EpisodeRef | null {
  if (!/^[0-9]+$/.test(first) || !/^[0-9]+$/.test(second)) return null;
  return { season: Number(first), episode: Number(second) };
}

/** A title waiting in the address goes along. A bare id has no kind and is left behind. (`routes.rs:184-188`) */
function pendingTitle(query: string): TitleKey | null {
  const held = queryValue(query, ["title"]);
  if (held === null) return null;
  const plain = decode(held);
  if (plain === null) return null;
  const cut = plain.indexOf(":");
  if (cut < 0) return null;
  return titleKey(plain.slice(0, cut), plain.slice(cut + 1));
}

/** A target with nothing else set. (`routes.rs:56-66`) */
export function target(name: Target): RouteTarget {
  return { target: name };
}

/**
 * What an address opens for a member. `not_found` for an address the table has no row for, which
 * is what `routes.rs:258` answers and what a screen draws nothing for.
 *
 * The order inside is the Rust's own: details asked for over any page win, then the path table.
 */
export function targetOf(address: string): RouteTarget {
  const { path, query } = split(address);
  // Details asked for over any page. A device has no page behind them, so the title opens.
  // (`routes.rs:134-137`, and `address.rs:34` for the query's name)
  const over = queryValue(query, ["jbv"]);
  if (over !== null) {
    const held = titleOf(over);
    return held === null ? target("not_found") : { target: "title", title: held };
  }
  const parts = path.replace(/^\/+/, "").split("/");
  const onScreen = (name: ScreenName, genre?: string): RouteTarget => {
    const route: RouteTarget = { target: "screen", screen: name };
    if (genre !== undefined) route.genre = genre;
    const waiting = pendingTitle(query);
    if (waiting !== null) route.title = waiting;
    return route;
  };
  const one = parts[0] ?? "";
  if (parts.length === 1) {
    if (one === "") return target("start");
    if (one === "login") return target("sign_in");
    if (one === "profiles") return target("profiles");
    if (one === "browse") {
      const route: RouteTarget = { target: "home" };
      const waiting = pendingTitle(query);
      if (waiting !== null) route.title = waiting;
      return route;
    }
    if (one === "kids") {
      const route: RouteTarget = { target: "kids_home" };
      const waiting = pendingTitle(query);
      if (waiting !== null) route.title = waiting;
      return route;
    }
    if (one === "activate" || one === "tv2") {
      const code = queryValue(query, ["code"]);
      const plain = code === null ? null : decode(code);
      return plain === null ? target("activate") : { target: "activate", code: plain };
    }
    if (one === "latest") return onScreen("new");
    // Read as a value and not as a presence. `ONE_WORD` is a plain object, so `/constructor`,
    // `/toString` and `/valueOf` all find a function off its prototype, and an `=== undefined`
    // test would hand that function on as the name of a screen. The Rust cannot have this
    // defect - `screen_named` is a `match` on bytes - and neither `strict` nor
    // `noUncheckedIndexedAccess` can see it, because the type says `ScreenName | undefined` and
    // is right about every value anybody wrote.
    const named = ONE_WORD[one];
    return typeof named === "string" ? onScreen(named) : target("not_found");
  }
  if (parts.length === 2 && one === "browse") {
    const second = parts[1] ?? "";
    if (second === "coming-soon") return onScreen("new");
    if (second === "my-list") return onScreen("my-list");
    if (second === "original-audio") return onScreen("language");
    return target("not_found");
  }
  if (parts.length === 2 && one === "settings" && parts[1] === "viewed") return onScreen("activity");
  if (parts.length === 2 && one === "title") {
    const held = titleOf(parts[1] ?? "");
    return held === null ? target("not_found") : { target: "title", title: held };
  }
  if (parts.length === 3 && one === "browse" && parts[1] === "genre") {
    const id = parts[2] ?? "";
    if (id === "") return target("not_found");
    if (id === "83") return onScreen("series");
    if (id === "34399") return onScreen("films");
    return onScreen("genre", id);
  }
  if (one === "watch" && (parts.length === 3 || parts.length === 5)) {
    const held = titleKey(parts[1] ?? "", parts[2] ?? "");
    if (held === null) return target("not_found");
    const route: RouteTarget = { target: "watch", title: held };
    if (parts.length === 5) {
      const pair = whole(parts[3] ?? "", parts[4] ?? "");
      if (pair === null) return target("not_found");
      route.episode = pair;
    } else {
      const pair = episodeOf(query);
      if (pair !== null) route.episode = pair;
    }
    return route;
  }
  return target("not_found");
}

/** Viewer context for `decideRoute`, mirroring `routes::Who` (`platform/core/src/routes.rs:21-28`). */
export interface Who {
  member: boolean;
  /** `null` while `/v1/hello` has not yet answered. */
  accountsRequired: boolean | null;
  moved?: readonly MovedAddress[] | undefined;
  /** `"kids_home"` for a kids profile, `"home"` otherwise, or `"profiles"` when signed in without an active profile. */
  home?: Target | undefined;
}

function isVisitorOpen(route: RouteTarget): boolean {
  return (
    route.target === "start" ||
    route.target === "sign_in" ||
    route.target === "title" ||
    (route.target === "screen" && route.screen === "help")
  );
}

function needsAccount(route: RouteTarget): boolean {
  return route.target === "activate";
}

function movedPath(path: string, moved: readonly MovedAddress[] | undefined): string | null {
  if (moved === undefined || moved.length === 0) return null;
  for (const row of moved) {
    const from = split(row.from).path;
    if (from === path) return row.to;
  }
  return null;
}

/**
 * `next` must be one local address that only a member opens, or `null`. (`routes.rs:230-241`)
 */
export function safeNext(next: string): string | null {
  if (
    !next.startsWith("/") ||
    next.startsWith("//") ||
    next.indexOf("\\") >= 0 ||
    /[\x00-\x1f\x7f\s]/.test(next)
  ) {
    return null;
  }
  const resolved = targetOf(next);
  if (resolved.target === "not_found" || isVisitorOpen(resolved)) return null;
  return next;
}

function nextOf(query: string): string | null {
  const raw = queryValue(query, ["next"]);
  if (raw === null) return null;
  const decoded = decode(raw);
  return decoded === null ? null : safeNext(decoded);
}

/**
 * Decide what an address opens for `who`, mirroring `routes::decide` (`routes.rs:248-300`).
 *
 * When `accountsRequired === false`, `/` routes directly to `home` (never `start` / Door).
 * While `accountsRequired === null` and `!member`, `/` holds `wait` until `/v1/hello` resolves.
 */
export function decideRoute(address: string, who: Who, followNext = true): RouteTarget {
  const first = split(address);
  const redirected = movedPath(first.path, who.moved);
  const afterMove = redirected !== null ? split(redirected) : { path: first.path, query: "" };
  const path = afterMove.path;
  const query = afterMove.query !== "" ? afterMove.query : first.query;
  const full = query === "" ? path : `${path}?${query}`;

  const found = targetOf(full);
  if (found.target === "not_found") return found;

  const homeTarget: Target = who.home ?? "home";

  if (found.target === "start") {
    if (who.member || who.accountsRequired === false) return target(homeTarget);
    if (who.accountsRequired === null) return target("wait");
    return target("start");
  }

  if (found.target === "sign_in") {
    const next = nextOf(query);
    if (who.member) {
      if (next !== null && followNext) return decideRoute(next, who, false);
      return target(homeTarget);
    }
    return next === null ? target("sign_in") : { target: "sign_in", next };
  }

  if (isVisitorOpen(found)) return found;
  if (who.member) return found;
  if (who.accountsRequired === false && !needsAccount(found)) return found;
  if (who.accountsRequired === null) return target("wait");

  const next = safeNext(full);
  return next === null ? target("sign_in") : { target: "sign_in", next };
}
