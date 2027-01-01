// Every route this surface reads, and how it names an address.
//
// THE ADDRESSES ARE NOT WRITTEN HERE. `ADDRESS` is generated from `platform/contract/src/address.rs`
// into `platform/contract/generated/types/contract.ts` and re-exported by `src/contract.ts`. A
// screen reads a name from it and never types an address. Note 187 recorded what happens otherwise:
// the television surface had hand typed `"/" + screen` and `"/genre/..."`, they had already stopped
// matching the table, and "those presses went nowhere"
// (`notes/187-tv-navigation-per-page-2026-11-08.md:24-26`).
//
// WHAT IS STILL HAND WRITTEN, AND WHY. Two things in the contract are data in Rust and reach no
// TypeScript file:
//   * the screen-word to address map (`address.rs:65-81`) and `of_screen` (`address.rs:83-104`);
//   * the route table (`api.rs:167-830`), which becomes `generated/openapi.json` but no TypeScript
//     value.
// Both are rebuilt below from generated pieces wherever possible: `SCREENS` maps a screen's word
// onto an `ADDRESS` entry rather than onto a typed out path, so no address string appears twice.
// The route paths have no generated source at all and are the one real transcription here. That
// gap belongs to the emitter, not to this folder: see the report.

import { ADDRESS, WIRE_VERSION, type ScreenName } from "./contract";

/**
 * The headers every request carries, the ones the core sends for every other client
 * (`platform/core/src/net.rs`, `config.rs:170`). Without `api-version` the server answers every
 * route but a few with 400 `error.api_version_required`; this host sent none until 2026-12-05, which
 * a run against a real server showed and the suites could not, because their server was a fake.
 * `client-class` is `tv`: a Roku is a television. The version is the app's own, `major.minor.build`
 * of `roku-config.ts`.
 */
export const CLIENT_HEADERS: Record<string, string> = {
  "api-version": WIRE_VERSION,
  "client-app": "roku",
  "client-version": "1.0.1",
  "client-class": "tv",
  "client-os": "roku",
};

/** The profile a request is meant for (`PROFILE_HEADER`, `platform/contract/src/api.rs`). */
export const PROFILE_HEADER = "client-profile";

/**
 * Where a tab or a screen lives, by the screen's word on the wire. The words are `ScreenName`
 * values, so a word this build does not know fails to compile. Every address is an `ADDRESS`
 * entry. (`platform/contract/src/address.rs:65-81`)
 */
export const SCREENS: Partial<Record<ScreenName, string>> = {
  home: ADDRESS.HOME,
  kids: ADDRESS.KIDS,
  series: ADDRESS.SERIES,
  films: ADDRESS.FILMS,
  new: ADDRESS.NEW,
  games: ADDRESS.GAMES,
  "my-list": ADDRESS.MY_LIST,
  mine: ADDRESS.MINE,
  language: ADDRESS.LANGUAGE,
  search: ADDRESS.SEARCH,
  notifications: ADDRESS.NOTIFICATIONS,
  activity: ADDRESS.ACTIVITY,
  clips: ADDRESS.CLIPS,
  help: ADDRESS.HELP,
  settings: ADDRESS.SETTINGS,
};

/** The address of a screen. A genre page needs its genre. (`address.rs:83-104`) */
export function tabAddress(screen: ScreenName, genre?: string | null): string {
  if (screen === "genre") return ADDRESS.GENRE + (genre ?? "");
  return SCREENS[screen] ?? ADDRESS.HOME;
}

/**
 * A title key in an address: `movie:12` becomes `/title/movie-12`. Film and series ids overlap, so
 * the kind stays in the address. (`address.rs:31-32`)
 */
export function titleAddress(title: string): string {
  return ADDRESS.TITLE + title.replace(":", "-");
}

/** A title key in a path: `movie:12` becomes `movie/12`. (`address.rs:33-34`, `TitlePage.kt:58`) */
export function titlePath(title: string): string {
  return title.replace(":", "/");
}

/** Followed by `/season/episode` for a series, as an episode has no id of its own. (`address.rs:33-34`) */
export function watchAddress(title: string, season?: number, episode?: number): string {
  if (season !== undefined && episode !== undefined) {
    return `${ADDRESS.WATCH}${titlePath(title)}/${season}/${episode}`;
  }
  return ADDRESS.WATCH + titlePath(title);
}

/**
 * The routes this surface reads, each a function so no screen builds a path by hand. Every line
 * names where in `platform/contract/src/api.rs` the route is written, because the generator emits
 * these paths only into `generated/openapi.json` and into no TypeScript value.
 */
export const ROUTE = {
  /** `api.rs:195`. Limits and features, read again at its `ttl_s`. */
  hello: () => "/v1/hello",

  /** `api.rs:202`. Lightweight readiness probe used by Get Help network check. */
  ready: () => "/v1/ready",

  /** `api.rs:209`. The 301 words of the interface in one language. */
  strings: (lang: string) => `/v1/strings/${lang}`,

  /** `api.rs:267`. Available interface/audio/subtitle languages. */
  languages: () => "/v1/languages",

  /** `api.rs:217`. Help Centre topics, popular articles, and policy links. */
  help: () => "/v1/help",

  /** `api.rs:227`. One Help Centre article body. */
  helpArticle: (slug: string) => `/v1/help/articles/${encodeURIComponent(slug)}`,

  /** `api.rs:237`. One server policy document. */
  helpPolicy: (id: string) => `/v1/help/policies/${encodeURIComponent(id)}`,

  /** `api.rs:440,457`. Signed-in account profile (`GET`) and permanent deletion (`DELETE`). */
  account: () => "/v1/account",

  /** `api.rs:345`. Step-up identity confirmation for sensitive account changes. */
  accountConfirm: () => "/v1/auth/confirm",
  reports: () => "/v1/reports",

  /** `api.rs:700`. Paginated notifications feed for the active profile. */
  notifications: (cursor?: string | null) =>
    cursor ? `/v1/notifications?cursor=${encodeURIComponent(cursor)}` : "/v1/notifications",

  /** `api.rs:713`. Unread notification count for the top bar bell. */
  notificationsCount: () => "/v1/notifications/count",

  /** `api.rs:721`. Mark notifications read up to a given id. */
  notificationsRead: () => "/v1/notifications/read",

  /** `api.rs:274`. Trending titles shown on the Door before signing in. */
  publicTrending: () => "/v1/public/trending",

  /** `api.rs:290`. Email and password sign-in. */
  authPassword: () => "/v1/auth/password",

  /** `api.rs:299`. Email verification-code request. */
  authCode: () => "/v1/auth/code",

  /** `api.rs:308`. Email verification-code sign-in. */
  authCodeVerify: () => "/v1/auth/code/verify",

  /** `api.rs:327`. Refresh bearer token from refresh token. */
  authRefresh: () => "/v1/auth/refresh",

  /** `api.rs:336`. Sign out of this device or everywhere. */
  authSignOut: () => "/v1/auth/signout",

  /** `api.rs:372`. Start TV device-code pairing. */
  authDeviceCode: () => "/v1/auth/device/code",

  /** `api.rs:381`. Poll TV device-code approval. */
  authDeviceToken: () => "/v1/auth/device/token",

  /** `api.rs:417,426`. Signed-in devices (`GET`) and sign-out one or all others (`DELETE`). */
  devices: (id?: string | null) =>
    id ? `/v1/devices?id=${encodeURIComponent(id)}` : "/v1/devices",

  /** `api.rs:509`. List profiles on the signed-in account. */
  profiles: () => "/v1/profiles",

  /** `api.rs:516`. Featured gate artwork and lines for the profile chooser. */
  profileGate: () => "/v1/profiles/gate",

  /** `api.rs:523`. Featured title for one profile on the profile chooser. */
  profileFeature: (id: string) => `/v1/profiles/${encodeURIComponent(id)}/feature`,

  /** One profile: changed with `PATCH`, removed with `DELETE`. */
  profile: (id: string) => `/v1/profiles/${encodeURIComponent(id)}`,

  /** The pictures this profile may wear, by theme. */
  profileAvatars: (id: string) => `/v1/profiles/${encodeURIComponent(id)}/avatars`,

  /** The PIN of a profile, set or taken away. */
  profilePin: (id: string) => `/v1/profiles/${encodeURIComponent(id)}/pin`,

  /** `api.rs:565`. Enter a profile (with optional PIN), returning scoped tokens. */
  profileEnter: (id: string) => `/v1/profiles/${encodeURIComponent(id)}/enter`,

  /** `api.rs:600`. Age rating limit and blocked titles for one profile. */
  profileLimits: (id: string) => `/v1/profiles/${id}/limits`,

  /** `api.rs:616`. Saved autoplay, audio/subtitle language, and subtitle style settings. */
  profileSettings: () => "/v1/profiles/me/settings",

  /** `api.rs:624`. The menu for this class and profile: what the top bar draws as tabs. */
  nav: () => "/v1/nav",

  /** `api.rs:633`. A built page of rows. */
  screen: (name: ScreenName) => `/v1/screens/${name}`,

  /**
   * `api.rs:647`. The rows past the first twelve. The server builds up to 50 and hands a screen 12
   * with a cursor to read the rest (`Browse.kt:60-63`).
   */
  more: (cursor: string) => `/v1/more/${cursor}`,

  /** `api.rs:655`. One title's own page. `kind` is `movie` or `tv`. */
  title: (kind: string, id: string) => `/v1/titles/${kind}/${id}`,

  /** `api.rs:662`. One season's episodes. */
  season: (kind: string, id: string, n: number) => `/v1/titles/${kind}/${id}/seasons/${n}`,

  /** `api.rs:670`. Search titles by query text. */
  search: (query: string) => `/v1/search?q=${encodeURIComponent(query)}`,

  /** `api.rs:685`. Type-ahead search suggestions. */
  searchSuggest: (query: string) => `/v1/search/suggest?q=${encodeURIComponent(query)}`,

  /** `api.rs:731`. What the viewer changed. This surface sends changes as an action, not here. */
  commands: () => "/v1/commands",

  /** `api.rs:755`. Start a playback session and rank source attempts. */
  play: () => "/v1/play",

  /** `api.rs:764`. Fetch additional ranked attempts during failover. */
  playMore: (playId: string) => `/v1/play/${encodeURIComponent(playId)}/more`,

  /** `api.rs:782`. Fetch intro/recap/credits/age-card skip marks once duration is known. */
  playMarks: (playId: string) => `/v1/play/${encodeURIComponent(playId)}/marks`,

  /** `api.rs:791`. Report playback telemetry events (`started`, `failed`, `ended`). */
  playEvents: (playId: string) => `/v1/play/${encodeURIComponent(playId)}/events`,

  /** `api.rs:816`. Discover sidecar subtitle files per language for a title or episode. */
  subtitles: (title: string, season?: number, episode?: number) =>
    season !== undefined && episode !== undefined
      ? `/v1/subtitles?title=${encodeURIComponent(title)}&episode=${season}:${episode}`
      : `/v1/subtitles?title=${encodeURIComponent(title)}`,

  /** `api.rs:837`. Fetch decoded cues of one sidecar subtitle file. */
  subtitleFile: (fileId: string) => `/v1/subtitles/${encodeURIComponent(fileId)}`,

  /**
   * `api.rs:847`. One step of the rules for a device that cannot run them itself. Sends
   * `HostedStep`, answers `CoreOut`.
   */
  step: () => "/v1/core/step",
};
