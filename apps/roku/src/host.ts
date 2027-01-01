// The host: the one thing in this folder that is not a screen and not a rule.
//
// Holds `Seen`, drives Core-aligned routing (`src/route.ts`), bearer session + single-flight 401
// token refresh, device-code / password / email-code sign-in, profile gate entry, command batching,
// and playback session failover, speed control, skip marks, and sidecar subtitles (`src/playback.ts`).
//
// Nothing here is a Roku API. Every outside dependency is a port in `src/ports.ts`.

import { CLIENT_HEADERS, PROFILE_HEADER, ROUTE, watchAddress } from "./api";
import type {
  Action,
  Attempt,
  Command,
  CommandOp,
  DriverEvent,
  EpisodeRef,
  Features,
  Hello,
  MovedAddress,
  PlayView,
  Profile,
  Season,
  TitleDetail,
  Rating,
  ProfileLimits,
  ScreenName,
  SignedIn,
  Strings,
  SubtitleList,
  Target,
  TimeWindow,
  TitleKey,
} from "./contract";
import { ADDRESS } from "./contract";
import {
  decodeCommandAnswer,
  decodeDeviceCode,
  decodeDeviceTokenAnswer,
  decodeErrorBody,
  decodeHello,
  decodeLimits,
  decodeMarks,
  decodeMoreAttempts,
  decodeNav,
  decodeNotificationCount,
  decodePlayAnswer,
  decodeProfileEntered,
  decodeProfileList,
  decodeProfileSettings,
  decodeScreen,
  decodeSeason,
  decodeSignedIn,
  decodeStrings,
  decodeSubtitleBody,
  decodeSubtitleList,
  decodeTitle,
} from "./decode";
import {
  encodeCodeSend,
  encodeCodeSignIn,
  encodeDeviceCodeRequest,
  encodeDeviceTokenRequest,
  encodeMarksRequest,
  encodeOps,
  encodePasswordSignIn,
  encodePlayEvents,
  encodePlayRequest,
  encodeProfileEnter,
  encodeRefreshRequest,
  encodeSignOut,
} from "./encode";
import { SERVER_KEY, accountsRequiredOf, encryptionOf, serverFrom, tidy } from "./door";
import { ASK_MS, LOST_MS } from "./numbers";
import {
  HEARTBEAT_MS,
  WatchSession,
  clampRatePercent,
  firstTracks,
  firstUsableAttemptIndex,
  hostOf as streamHostOf,
  isLiveStream,
  isSidecarFileId,
  nextAttemptIndex,
  nextSidecarFile,
  pickMarksFile,
  pickSidecarFile,
  shouldPromptStillWatching,
  toCommandOp,
} from "./playback";
import type { Clock, Launch, Network, Player, Reply, Seen, Shell, Stop, Store } from "./ports";
import { NOTHING_SEEN, WIRE_TYPE } from "./ports";
import { decideRoute, safeNext, type Who } from "./route";
import { tierOfViewer, type Tier } from "./tier";
import { KEY, refusalKey } from "./words";

/** The language this app asks for when nothing else has said one. (`core/Host.kt:89`) */
export const DEFAULT_LANGUAGE = "en";

/** The launch parameter that names the language, for a device set up in one. */
export const LANGUAGE_PARAMETER = "lang";

/** Persistent session keys in the device `Store`. */
export const ACCESS_TOKEN_KEY = "auth:access_token";
export const REFRESH_TOKEN_KEY = "auth:refresh_token";
export const ACTIVE_PROFILE_KEY = "auth:active_profile";
export const SESSION_SERVER_KEY = "auth:server";

/** What a Roku has to give this host. Each is a port, and each is named in `src/ports.ts`. */
export interface Fittings {
  network: Network;
  store: Store;
  clock: Clock;
  player: Player;
  launch: Launch;
}

const NOTHING = new Uint8Array(0);

/** A change on its way to the server. */
interface Waiting {
  op: CommandOp;
  command: Command;
  ageMs: number;
  attempts: number;
  /** The profile it was made in. */
  profile: string | null;
}

/** What two changes must share for the later one to stand in place of the earlier. */
function sameThing(command: Command): string {
  if (command.command === "setting") return `setting ${command.key}`;
  return "title" in command ? `${command.command} ${command.title}` : command.command;
}

function isPublicAuthFreePath(path: string): boolean {
  return (
    path === "/v1/hello" ||
    path.startsWith("/v1/strings/") ||
    path.startsWith("/v1/public/") ||
    path === "/v1/auth/password" ||
    path === "/v1/auth/code" ||
    path === "/v1/auth/code/verify" ||
    path === "/v1/auth/refresh" ||
    path === "/v1/auth/device/code" ||
    path === "/v1/auth/device/token"
  );
}

export class Host implements Shell {
  private state: Seen = NOTHING_SEEN;
  private readonly watchers: ((seen: Seen) => void)[] = [];

  /**
   * Starts at `ADDRESS.START` (`/`), matching `Host.kt` and `platform/core/src/routes.rs`:
   * holds `wait` while `/v1/hello` is in flight, routes directly to `home` when
   * `accounts_required === false` (zero Door journey), and opens `start` (Door) only when
   * `accounts_required === true` and signed out.
   */
  private here: string = ADDRESS.START;
  private readonly trail: string[] = [];
  private pendingNext: string | null = null;

  private generation = 0;
  private connection = 0;
  private reading = 0;
  private waiting: Stop | null = null;

  /** Server `/v1/hello` metadata. */
  private helloKnown = false;
  private brand = "";
  private features: Features | null = null;
  private movedTable: MovedAddress[] = [];
  private rawStrings: Strings | null = null;

  /** Bearer session & single-flight 401 refresh state. */
  private accessToken: string | null = null;
  private refreshToken: string | null = null;
  private profileHome: Target = "home";
  private profileAudioDefault: string | null = null;
  private profileSubtitleDefault: string | null = null;
  private refreshing = false;
  private refreshWaiters: ((refreshed: boolean) => void)[] = [];

  /** Device-code sign-in polling state. */
  private devicePollTimer: Stop | null = null;
  private devicePollEpoch = 0;
  private activeDeviceCode: string | null = null;

  /** Active playback session state, stopped on profile/server switch. */
  private readonly playback = new WatchSession();
  private playerOpen = false;
  private playEpoch = 0;
  private driverGeneration = 0;
  private playId: string | null = null;
  private playAttempts: Attempt[] = [];
  private attemptIndex = -1;
  private playMoreAvailable = false;
  private playMoreInFlight = false;
  private playStartAtMs = 0;
  private playAutoplayNext = true;
  private autoStartedRun = 0;
  private playAudioDefault: string | null = null;
  private playSubtitleDefault: string | null = null;
  private tracksConfiguredForGen = -1;
  private marksRequestedForPlayId: string | null = null;
  private ageCardWindow: TimeWindow | null = null;
  private serverMarks: TimeWindow[] = [];
  private playbackRatePercent = 100;
  private subtitleCueEpoch = 0;
  private heartbeatTimer: Stop | null = null;

  /** Lightweight in-flight command queue & retry state, invalidated on profile/server switch. */
  private commandEpoch = 0;
  private opSeq = 0;
  private pendingCommands: Waiting[] = [];
  /** The menu on its way, and whose it is. */
  private menuAsked: { mine: number; active: string | null } | null = null;
  private commandInFlight = false;
  private commandRetryTimer: Stop | null = null;
  /** What the server last took for a title's place in the list, its rating or a setting, by [sameThing]. */
  private readonly agreed = new Map<string, boolean | Rating | string | null>();

  constructor(
    private readonly fittings: Fittings,
    private readonly boundServer: string = "",
  ) {
    this.fittings.player.listen((event, gen) => {
      if (typeof event === "string") return;
      this.onPlayerEvent(event, gen ?? this.driverGeneration);
    });
  }

  seen(): Seen {
    return this.state;
  }

  after(ms: number, run: () => void): Stop {
    return this.fittings.clock.after(ms, run);
  }

  watch(told: (seen: Seen) => void): void {
    this.watchers.push(told);
    told(this.state);
  }

  private change(made: Partial<Seen>): void {
    this.state = { ...this.state, ...made };
    for (const told of this.watchers) told(this.state);
  }

  private sayNotice(text: string | null): void {
    this.change({
      notice: text,
      notices: this.state.notices + 1,
    });
  }

  private isMember(): boolean {
    return (this.accessToken !== null && this.accessToken.length > 0) || this.state.active !== null;
  }

  private currentWho(): Who {
    const member = this.isMember();
    const hasProfile = this.state.active !== null;
    const homeTarget: Target = member && !hasProfile ? "profiles" : this.profileHome;
    return {
      member,
      accountsRequired: this.helloKnown ? this.state.accountsRequired : null,
      moved: this.movedTable,
      home: homeTarget,
    };
  }

  // ---- starting ----------------------------------------------------------

  start(): void {
    const given = serverFrom(
      this.fittings.launch.parameters(),
      this.fittings.store.get(SERVER_KEY),
      this.boundServer,
    );
    if (given.from === "none") return;
    this.open(given.server);
  }

  retry(): void {
    if (this.state.server !== "") {
      this.open(this.state.server);
    } else {
      this.start();
    }
  }

  private open(server: string): void {
    const address = tidy(server);
    const plain = encryptionOf(address);
    if (plain === null) {
      this.change({ refused: address, server: "", lost: false, reading: false });
      return;
    }
    const previousServer = this.fittings.store.get(SESSION_SERVER_KEY);
    if (previousServer !== null && previousServer !== address) {
      this.clearStoredAuth();
    }

    this.connection += 1;
    this.helloKnown = false;
    this.brand = "";
    this.features = null;
    this.movedTable = [];
    this.rawStrings = null;
    this.stopDevicePolling();
    this.stopPlayback();
    this.resetCommandQueue();

    this.accessToken = this.fittings.store.get(ACCESS_TOKEN_KEY);
    this.refreshToken = this.fittings.store.get(REFRESH_TOKEN_KEY);
    const storedProfile = this.fittings.store.get(ACTIVE_PROFILE_KEY);

    this.change({
      server: address,
      serverPlain: plain,
      refused: "",
      nav: [],
      brand: "",
      accountsRequired: true,
      tier: null,
      limits: null,
      active: this.accessToken !== null ? storedProfile : null,
      profiles: this.accessToken !== null ? this.state.profiles : [],
      device: null,
      notice: null,
    });
    this.fittings.store.put(SERVER_KEY, address);
    this.fittings.store.put(SESSION_SERVER_KEY, address);

    this.speak(this.fittings.launch.parameters()[LANGUAGE_PARAMETER] ?? null);
    this.ofServer(ROUTE.hello(), (body) => {
      this.applyHello(decodeHello(body));
    });
    if (this.isMember()) {
      this.loadNav();
      if (this.state.active === null) {
        this.loadProfiles();
      } else {
        this.loadProfileSettings();
        this.loadUnreadCount();
      }
    }
    this.arrive(this.here);
  }

  /** Once for the profile in use: the entry and its first page both want it. */
  private loadNav(): void {
    const mine = this.connection;
    const active = this.state.active;
    if (this.menuAsked !== null && this.menuAsked.mine === mine && this.menuAsked.active === active) return;
    const asked = { mine, active };
    this.menuAsked = asked;
    this.ask(ROUTE.nav(), (status, body) => {
      if (this.menuAsked === asked) this.menuAsked = null;
      // A menu asked for in another profile is not for who is here now.
      if (mine !== this.connection || this.state.active !== active) return;
      if (status < 200 || status > 299) return;
      try {
        this.change({ nav: decodeNav(body).items });
      } catch {
        // Left alone.
      }
    });
  }

  private loadProfiles(): void {
    const mine = this.connection;
    this.ask(ROUTE.profiles(), (status, body) => {
      if (mine !== this.connection || status < 200 || status > 299) return;
      try {
        const list = decodeProfileList(body).profiles;
        this.change({ profiles: list });
        if (list.length === 1 && list[0] !== undefined && !list[0].has_pin && this.state.active === null) {
          this.enterProfile(list[0].id);
        }
      } catch {
        // Ignore malformed profile list.
      }
    });
  }

  private loadProfileSettings(): void {
    const mine = this.connection;
    const active = this.state.active;
    if (active === null) return;
    this.ask(ROUTE.profileSettings(), (status, body) => {
      if (mine !== this.connection || this.state.active !== active) return;
      if (status < 200 || status > 299) return;
      try {
        const settings = decodeProfileSettings(body);
        this.profileAudioDefault = settings.audio_language ?? null;
        this.profileSubtitleDefault = settings.subtitle_language ?? null;
      } catch {
        // Ignore malformed profile settings.
      }
    });
  }

  private loadUnreadCount(): void {
    const mine = this.connection;
    const active = this.state.active;
    if (active === null || !this.isMember()) return;
    this.ask(ROUTE.notificationsCount(), (status, body) => {
      if (mine !== this.connection || this.state.active !== active) return;
      if (status < 200 || status > 299) return;
      try {
        this.change({ unreadNotifications: decodeNotificationCount(body).unread });
      } catch {
        // Ignore malformed unread count.
      }
    });
  }

  // ---- moving ------------------------------------------------------------

  go(address: string): void {
    this.trail.push(this.here);
    this.arrive(address);
  }

  swap(address: string): void {
    this.arrive(address);
  }

  back(): void {
    const fallback =
      this.isMember() || !this.state.accountsRequired ? ADDRESS.HOME : ADDRESS.START;
    this.arrive(this.trail.pop() ?? fallback);
  }

  private arrive(address: string): void {
    const previousTarget = this.state.route?.target ?? null;
    this.here = address;
    this.generation += 1;
    this.reading = 0;
    this.waiting?.stop();
    this.waiting = null;

    const decided = decideRoute(address, this.currentWho());
    if (decided.next !== undefined) {
      this.pendingNext = decided.next;
    }
    if (previousTarget === "watch" && decided.target !== "watch") {
      this.stopPlayback();
    }
    if (previousTarget === "sign_in" && decided.target !== "sign_in") {
      this.stopDevicePolling();
    }

    const keepDetail =
      (decided.target === "title" || decided.target === "watch") &&
      decided.title !== undefined &&
      this.state.detail?.title === decided.title
        ? this.state.detail
        : null;

    this.change({
      route: decided,
      screen: null,
      detail: keepDetail,
      reading: false,
      lost: false,
      notice: decided.target === "sign_in" || decided.target === "profiles" ? this.state.notice : null,
      unsaved: null,
    });
    this.read();
  }

  /** A title as the server has it now, which is what a refused change goes back to. */
  private arrived(detail: TitleDetail): void {
    this.agreed.delete(`list ${detail.title}`);
    this.agreed.delete(`rate ${detail.title}`);
    this.agreed.delete(`remind ${detail.title}`);
    this.change({ detail });
  }

  private ofServer(path: string, took: (body: Uint8Array) => void): void {
    const mine = this.connection;
    this.ask(path, (status, body) => {
      if (mine !== this.connection) return;
      if (status < 200 || status > 299) return;
      try {
        took(body);
      } catch {
        // Left alone.
      }
    });
  }

  private read(): void {
    const route = this.state.route;
    if (route === null || this.state.server === "") return;
    if (route.target === "wait") {
      this.change({ reading: true });
      this.wait();
      return;
    }
    if (route.target === "home") return this.page("home");
    if (route.target === "kids_home") return this.page("kids");
    if (route.target === "screen" && route.screen !== undefined) {
      // Dedicated surfaces request their own payloads. A parallel /screens request can
      // otherwise replace the surface with a page error even when its actual read succeeds.
      if (["help", "notifications", "settings", "search"].includes(route.screen)) return;
      return this.page(route.screen);
    }
    if (route.target === "profiles") {
      if (this.isMember() && this.state.profiles.length === 0) {
        this.loadProfiles();
      }
      return;
    }
    if (route.target === "title" && route.title !== undefined) {
      const [kind, id] = route.title.split(":");
      if (kind === undefined || id === undefined) return;
      return this.fill(ROUTE.title(kind, id), (body) => {
        this.arrived(decodeTitle(body));
      });
    }
    if (route.target === "watch" && route.title !== undefined) {
      this.autoStartedRun = 0;
      this.startWatch(route.title, route.episode);
    }
  }

  private page(name: ScreenName): void {
    if (this.state.nav.length === 0 && (this.isMember() || !this.state.accountsRequired)) {
      this.loadNav();
    }
    this.fill(ROUTE.screen(name), (body) => {
      this.change({ screen: decodeScreen(body) });
    });
  }

  // ---- reading -----------------------------------------------------------

  private fill(path: string, took: (body: Uint8Array) => void): void {
    const mine = this.generation;
    this.reading += 1;
    this.change({ reading: true });
    this.wait();
    this.ask(path, (status, body) => {
      if (mine !== this.generation) return;
      this.reading -= 1;
      if (status === 401 && this.state.accountsRequired && !this.isMember()) {
        this.waiting?.stop();
        this.waiting = null;
        this.change({ reading: false, lost: false });
        const next = safeNext(this.here);
        this.swap(next !== null ? `${ADDRESS.SIGN_IN}?next=${encodeURIComponent(next)}` : ADDRESS.START);
        return;
      }
      const elsewhere = this.elsewhereFor(status, body);
      if (elsewhere !== null) {
        this.waiting?.stop();
        this.waiting = null;
        this.change({ reading: this.reading > 0, lost: false });
        if (elsewhere === "not_found") this.change({ route: { target: "not_found" } });
        else this.swap(elsewhere);
        return;
      }
      if (status < 200 || status > 299) {
        this.change({ reading: this.reading > 0, lost: true });
        return;
      }
      try {
        took(body);
      } catch {
        this.change({ reading: this.reading > 0, lost: true });
        return;
      }
      this.waiting?.stop();
      this.waiting = null;
      this.change({ reading: this.reading > 0, lost: false });
    });
  }

  /**
   * Where a page the server answered no to goes instead of saying the connection is lost: one that
   * is not there to Page Not Found, one that needs a profile to the profiles, one this profile may
   * not open to its home. (`platform/core/src/lib.rs`, `refused`)
   */
  private elsewhereFor(status: number, body: Uint8Array): string | null {
    if (status < 400 || status > 499) return null;
    let code = "";
    try {
      if (body.length > 0) code = decodeErrorBody(body).code;
    } catch {
      // The status still says enough.
    }
    if (code === "profile_required") return ADDRESS.PROFILES;
    const home = this.profileHome === "kids_home" ? ADDRESS.KIDS : ADDRESS.HOME;
    if (code === "refused" && this.here !== home) return home;
    if (status === 404 || code === "not_found" || code === "no_longer_available") return "not_found";
    return null;
  }

  private wait(): void {
    if (this.waiting !== null) return;
    const mine = this.generation;
    this.waiting = this.fittings.clock.after(LOST_MS, () => {
      if (mine !== this.generation) return;
      this.waiting = null;
      if (this.reading > 0 || this.state.route?.target === "wait") {
        this.change({ reading: false, lost: true });
      }
    });
  }

  ask(path: string, reply: Reply): void {
    this.call("GET", path, null, reply);
  }

  send(method: string, path: string, body: Uint8Array, reply: Reply): void {
    this.call(method, path, body, reply);
  }

  private call(
    method: string,
    path: string,
    body: Uint8Array | null,
    reply: Reply,
    profile: string | null = null,
    retriedAfterRefresh = false,
  ): void {
    if (this.state.server === "") {
      reply(0, NOTHING);
      return;
    }
    const headers: Record<string, string> =
      body === null
        ? { ...CLIENT_HEADERS, accept: WIRE_TYPE }
        : { ...CLIENT_HEADERS, accept: WIRE_TYPE, "content-type": WIRE_TYPE };

    const attachAuth = this.accessToken !== null && !isPublicAuthFreePath(path);
    if (attachAuth && this.accessToken !== null) {
      headers["authorization"] = `Bearer ${this.accessToken}`;
    }
    if (profile !== null) headers[PROFILE_HEADER] = profile;

    const conn = this.connection;
    this.fittings.network.send(
      {
        method,
        url: this.state.server + path,
        headers,
        body,
        deadlineMs: ASK_MS,
      },
      (answer) => {
        if (answer.kind === "none") {
          reply(0, NOTHING);
          return;
        }
        if (
          conn === this.connection &&
          answer.status === 401 &&
          attachAuth &&
          !retriedAfterRefresh &&
          this.refreshToken !== null
        ) {
          this.refreshAccessToken((ok) => {
            if (conn !== this.connection) return;
            if (ok) {
              this.call(method, path, body, reply, profile, true);
            } else {
              reply(401, answer.body);
            }
          });
          return;
        }
        reply(answer.status, answer.body);
      },
    );
  }

  private refreshAccessToken(done: (ok: boolean) => void): void {
    this.refreshWaiters.push(done);
    if (this.refreshing) return;
    if (this.refreshToken === null || this.state.server === "") {
      const waiters = this.refreshWaiters;
      this.refreshWaiters = [];
      for (const w of waiters) w(false);
      return;
    }
    this.refreshing = true;
    const conn = this.connection;
    const payload = encodeRefreshRequest({ refresh_token: this.refreshToken });
    this.fittings.network.send(
      {
        method: "POST",
        url: this.state.server + ROUTE.authRefresh(),
        headers: { ...CLIENT_HEADERS, accept: WIRE_TYPE, "content-type": WIRE_TYPE },
        body: payload,
        deadlineMs: ASK_MS,
      },
      (answer) => {
        if (conn !== this.connection) return;
        this.refreshing = false;
        let ok = false;
        if (answer.kind === "reply" && answer.status >= 200 && answer.status <= 299) {
          try {
            const tokens = decodeSignedIn(answer.body);
            this.storeTokens(tokens.access_token, tokens.refresh_token);
            ok = true;
          } catch {
            ok = false;
          }
        } else if (answer.kind === "reply" && (answer.status === 401 || answer.status === 403)) {
          this.expireSession();
        }
        const waiters = this.refreshWaiters;
        this.refreshWaiters = [];
        for (const w of waiters) w(ok);
      },
    );
  }

  private storeTokens(access: string, refresh: string): void {
    this.accessToken = access;
    this.refreshToken = refresh;
    this.fittings.store.put(ACCESS_TOKEN_KEY, access);
    this.fittings.store.put(REFRESH_TOKEN_KEY, refresh);
  }

  private clearStoredAuth(): void {
    this.accessToken = null;
    this.refreshToken = null;
    this.profileHome = "home";
    this.profileAudioDefault = null;
    this.profileSubtitleDefault = null;
    this.fittings.store.delete(ACCESS_TOKEN_KEY);
    this.fittings.store.delete(REFRESH_TOKEN_KEY);
    this.fittings.store.delete(ACTIVE_PROFILE_KEY);
  }

  private expireSession(): void {
    const wasMember = this.isMember();
    this.clearStoredAuth();
    this.resetCommandQueue();
    if (this.state.accountsRequired) {
      this.stopPlayback();
    }
    this.change({
      active: null,
      profiles: [],
      limits: null,
      tier: this.currentTier(null),
    });
    if (wasMember && this.state.accountsRequired) {
      this.sayNotice(this.state.words["problem-signed-out"] ?? null);
      this.arrive(this.here);
    }
  }

  // ---- words & hello -----------------------------------------------------

  speak(language: string | null): void {
    this.readWords(language ?? DEFAULT_LANGUAGE);
  }

  private readWords(language: string): void {
    const mine = this.connection;
    this.ask(ROUTE.strings(language), (status, body) => {
      if (mine !== this.connection) return;
      if ((status < 200 || status > 299) && language !== DEFAULT_LANGUAGE) {
        this.readWords(DEFAULT_LANGUAGE);
        return;
      }
      if (status < 200 || status > 299) return;
      let read: Strings;
      try {
        read = decodeStrings(body);
      } catch {
        return;
      }
      this.rawStrings = read;
      this.change({
        words: this.filledWords(read.texts),
        language: read.lang,
        rtl: read.dir === "rtl",
      });
    });
  }

  private filledWords(texts: Record<string, string>): Record<string, string> {
    const words: Record<string, string> = {};
    for (const key of Object.keys(texts)) {
      words[key] = (texts[key] ?? "").replace("{brand}", this.brand);
    }
    return words;
  }

  private currentTier(limits: ProfileLimits | null = this.state.limits): Tier | null {
    const active = this.state.active;
    const profile =
      active === null ? null : (this.state.profiles.find((one) => one.id === active) ?? null);
    return tierOfViewer(profile, limits, this.features);
  }

  private applyHello(hello: Hello): void {
    const wasWaiting = !this.helloKnown && this.state.route?.target === "wait";
    this.helloKnown = true;
    this.brand = hello.brand.name;
    this.features = hello.features;
    this.movedTable = hello.moved ?? [];
    const accountsRequired = accountsRequiredOf(hello);
    const tier = this.currentTier();
    const patch: Partial<Seen> = {
      brand: this.brand,
      accountsRequired,
      tier,
    };
    if (this.rawStrings !== null) {
      patch.words = this.filledWords(this.rawStrings.texts);
    }
    this.change(patch);
    if (!accountsRequired && this.state.nav.length === 0) {
      this.loadNav();
    }
    if (wasWaiting || (this.here === ADDRESS.START && !accountsRequired && this.state.route?.target !== "home")) {
      this.arrive(this.here);
    }
  }

  // ---- profiles & auth ---------------------------------------------------

  setProfile(profiles: Profile[], active: string | null, limits: ProfileLimits | null = null): void {
    const switchingProfile = this.state.active !== active;
    if (switchingProfile) {
      this.stopPlayback();
      this.resetCommandQueue();
      this.generation += 1;
      this.reading = 0;
      this.waiting?.stop();
      this.waiting = null;
    }
    const selected =
      active === null ? null : (profiles.find((one) => one.id === active) ?? null);
    if (selected !== null) {
      this.profileHome = selected.kids ? "kids_home" : "home";
      this.fittings.store.put(ACTIVE_PROFILE_KEY, selected.id);
      if (selected.language !== undefined && selected.language !== "" && selected.language !== this.state.language) {
        this.speak(selected.language);
      }
    } else {
      this.fittings.store.delete(ACTIVE_PROFILE_KEY);
    }
    const tier = tierOfViewer(selected, limits, this.features);
    const patch: Partial<Seen> = { profiles, active, limits, tier };
    if (switchingProfile) {
      patch.screen = null;
      patch.nav = [];
      patch.detail = null;
      patch.audio = [];
      patch.text = [];
      patch.reading = false;
      patch.lost = false;
      patch.unreadNotifications = 0;
    }
    this.change(patch);
    if (selected !== null && limits === null) {
      const mine = this.connection;
      this.ofServer(ROUTE.profileLimits(selected.id), (body) => {
        if (mine !== this.connection || this.state.active !== selected.id) return;
        const loaded = decodeLimits(body);
        this.change({
          limits: loaded,
          tier: tierOfViewer(selected, loaded, this.features),
        });
      });
    }
    if (switchingProfile && selected !== null && this.isMember()) {
      this.loadUnreadCount();
    }
  }

  keepProfiles(profiles: Profile[]): void {
    const active = this.state.active;
    if (active !== null && !profiles.some((one) => one.id === active)) {
      this.setProfile(profiles, null);
      return;
    }
    this.change({ profiles });
    this.change({ tier: this.currentTier() });
  }

  private errorWordFor(body: Uint8Array, fallbackKey: string): string {
    try {
      const parsed = body.length > 0 ? decodeErrorBody(body) : null;
      if (parsed !== null) {
        if (parsed.label.length > 0 && this.state.words[parsed.label] !== undefined) {
          return this.state.words[parsed.label] ?? "";
        }
        const key = `error.${parsed.code}`;
        if (this.state.words[key] !== undefined) return this.state.words[key] ?? "";
      }
    } catch {
      // Fallback to localized key below.
    }
    return this.state.words[fallbackKey] ?? "";
  }

  private completeSignIn(signedIn: SignedIn): void {
    this.stopDevicePolling();
    this.storeTokens(signedIn.access_token, signedIn.refresh_token);
    this.sayNotice(null);
    const conn = this.connection;
    this.ask(ROUTE.profiles(), (status, body) => {
      if (conn !== this.connection) return;
      if (status < 200 || status > 299) {
        this.swap(ADDRESS.PROFILES);
        return;
      }
      try {
        const profiles = decodeProfileList(body).profiles;
        this.change({ profiles });
        if (profiles.length === 1 && profiles[0] !== undefined && !profiles[0].has_pin) {
          this.enterProfile(profiles[0].id);
        } else {
          this.swap(ADDRESS.PROFILES);
        }
      } catch {
        this.swap(ADDRESS.PROFILES);
      }
    });
  }

  private enterProfile(profileId: string, pin?: string): void {
    const conn = this.connection;
    const req = pin !== undefined && pin !== "" ? { pin } : {};
    this.send("POST", ROUTE.profileEnter(profileId), encodeProfileEnter(req), (status, body) => {
      if (conn !== this.connection) return;
      if (status < 200 || status > 299) {
        this.sayNotice(this.errorWordFor(body, refusalKey(status, KEY.errorPinWrong)));
        return;
      }
      try {
        const entered = decodeProfileEntered(body);
        const merged = this.state.profiles.some((p) => p.id === entered.profile.id)
          ? this.state.profiles.map((p) => (p.id === entered.profile.id ? entered.profile : p))
          : [...this.state.profiles, entered.profile];
        this.profileHome = entered.home === "kids" || entered.profile.kids ? "kids_home" : "home";
        this.setProfile(merged, entered.profile.id);
        this.loadNav();
        this.loadProfileSettings();
        const destination =
          this.pendingNext ?? (this.profileHome === "kids_home" ? ADDRESS.KIDS : ADDRESS.HOME);
        this.pendingNext = null;
        this.trail.length = 0;
        this.swap(destination);
      } catch {
        this.sayNotice(this.state.words["problem-failed"] ?? null);
      }
    });
  }

  private startDeviceSignIn(deviceName: string): void {
    const current = this.state.device?.state;
    if (current === "waiting" && this.activeDeviceCode !== null) return;
    this.stopDevicePolling();
    const epoch = this.devicePollEpoch;
    const conn = this.connection;
    this.change({ device: { state: "waiting" } });
    this.send(
      "POST",
      ROUTE.authDeviceCode(),
      encodeDeviceCodeRequest({ device_name: deviceName }),
      (status, body) => {
        if (conn !== this.connection || epoch !== this.devicePollEpoch) return;
        if (status === 404 || status === 501 || status === 403) {
          this.change({ device: { state: "off" } });
          return;
        }
        if (status < 200 || status > 299) {
          this.change({ device: { state: "expired" } });
          return;
        }
        try {
          const code = decodeDeviceCode(body);
          this.activeDeviceCode = code.device_code;
          this.change({
            device: {
              state: "waiting",
              user_code: code.user_code,
              verification_uri: code.verification_uri,
              verification_uri_complete: code.verification_uri_complete,
              expires_in: code.expires_in,
            },
          });
          const intervalMs = Math.max(1, code.interval) * 1000;
          this.scheduleDevicePoll(epoch, intervalMs);
        } catch {
          this.change({ device: { state: "off" } });
        }
      },
    );
  }

  private scheduleDevicePoll(epoch: number, intervalMs: number): void {
    const conn = this.connection;
    this.devicePollTimer?.stop();
    this.devicePollTimer = this.fittings.clock.after(intervalMs, () => {
      if (conn !== this.connection || epoch !== this.devicePollEpoch || this.activeDeviceCode === null) {
        return;
      }
      this.send(
        "POST",
        ROUTE.authDeviceToken(),
        encodeDeviceTokenRequest({ device_code: this.activeDeviceCode }),
        (status, body) => {
          if (conn !== this.connection || epoch !== this.devicePollEpoch) return;
          if (status < 200 || status > 299) {
            this.activeDeviceCode = null;
            this.change({ device: { state: "expired" } });
            return;
          }
          try {
            const ans = decodeDeviceTokenAnswer(body);
            if (ans.signed_in !== undefined) {
              this.completeSignIn(ans.signed_in);
              return;
            }
            if (ans.poll === "access_denied") {
              this.activeDeviceCode = null;
              this.change({ device: { state: "denied" } });
              return;
            }
            if (ans.poll === "expired_token") {
              this.activeDeviceCode = null;
              this.change({ device: { state: "expired" } });
              return;
            }
            const nextWait = ans.poll === "slow_down" ? intervalMs + 5000 : intervalMs;
            this.scheduleDevicePoll(epoch, nextWait);
          } catch {
            this.scheduleDevicePoll(epoch, intervalMs);
          }
        },
      );
    });
  }

  private stopDevicePolling(): void {
    this.devicePollEpoch += 1;
    this.devicePollTimer?.stop();
    this.devicePollTimer = null;
    this.activeDeviceCode = null;
    if (this.state.device !== null) {
      this.change({ device: null });
    }
  }

  // ---- playback, failover, rate & sidecar subtitles ----------------------

  beginPlayback(
    title: Extract<Command, { command: "position" }>["title"],
    episode?: Extract<Command, { command: "position" }>["episode"],
    playId?: string,
  ): string {
    this.playerOpen = true;
    return this.playback.start(title, episode, playId);
  }

  stopPlayback(): void {
    this.playEpoch += 1;
    this.subtitleCueEpoch += 1;
    this.heartbeatTimer?.stop();
    this.heartbeatTimer = null;
    this.playId = null;
    this.playAttempts = [];
    this.attemptIndex = -1;
    this.playMoreAvailable = false;
    this.playMoreInFlight = false;
    this.ageCardWindow = null;
    this.serverMarks = [];
    this.marksRequestedForPlayId = null;
    if (this.playerOpen || this.playback.isActive()) {
      this.playerOpen = false;
      this.playback.stop();
      this.fittings.player.command({ op: "close" });
    }
    if (this.state.play !== null || this.state.activeAttempt !== null || this.state.cues.length > 0) {
      this.change({
        play: null,
        activeAttempt: null,
        cues: [],
        audio: [],
        text: [],
        positionMs: 0,
        lengthMs: 0,
      });
    }
  }

  private buildPlayView(overrides: Partial<PlayView> & Pick<PlayView, "state" | "title">): PlayView {
    const base = this.state.play;
    const view: PlayView = {
      title: overrides.title,
      state: overrides.state,
    };
    const ep = overrides.episode ?? base?.episode;
    if (ep !== undefined) view.episode = ep;
    const nextEp = "next_episode" in overrides ? overrides.next_episode : base?.next_episode;
    if (nextEp !== undefined) view.next_episode = nextEp;
    const att = "attempt" in overrides ? overrides.attempt : base?.attempt;
    if (att !== undefined) view.attempt = att;
    const still = "still_asking" in overrides ? overrides.still_asking : base?.still_asking;
    if (still === true) view.still_asking = true;
    if (this.playbackRatePercent !== 100) {
      view.rate_percent = this.playbackRatePercent;
    }
    const subs = "subtitles" in overrides ? overrides.subtitles : base?.subtitles;
    if (subs !== undefined) view.subtitles = subs;
    const activeSub =
      "active_subtitle_file" in overrides
        ? overrides.active_subtitle_file
        : base?.active_subtitle_file;
    if (activeSub !== undefined && activeSub !== "") {
      view.active_subtitle_file = activeSub;
    }
    const windows = this.combinedWindows();
    if (windows.length > 0) {
      view.windows = windows;
    }
    return view;
  }

  private combinedWindows(): TimeWindow[] {
    const out: TimeWindow[] = [];
    if (this.ageCardWindow !== null) out.push(this.ageCardWindow);
    for (const w of this.serverMarks) out.push(w);
    return out;
  }

  private startWatch(title: TitleKey, episode?: EpisodeRef): void {
    this.stopPlayback();
    const epoch = ++this.playEpoch;
    const conn = this.connection;
    this.beginPlayback(title, episode);

    const initialView: PlayView = { title, state: "resolving" };
    if (episode !== undefined) initialView.episode = episode;
    if (this.playbackRatePercent !== 100) initialView.rate_percent = this.playbackRatePercent;

    this.change({
      play: initialView,
      activeAttempt: null,
      cues: [],
      audio: [],
      text: [],
      positionMs: 0,
      lengthMs: 0,
      notice: null,
    });

    if (this.state.detail?.title !== title) {
      const [kind, id] = title.split(":");
      if (kind !== undefined && id !== undefined) {
        this.ask(ROUTE.title(kind, id), (status, body) => {
          if (conn !== this.connection || epoch !== this.playEpoch) return;
          if (status >= 200 && status <= 299) {
            try {
              this.arrived(decodeTitle(body));
            } catch {
              // Ignore detail error while watching.
            }
          }
        });
      }
    }

    // The server picks the episode of a series asked for without one: its subtitles wait for the answer.
    const unnamed = episode === undefined && title.startsWith("tv:");
    if (!unnamed) this.askSubtitles(epoch, title, episode);

    const playReq = episode !== undefined ? { title, episode } : { title };
    this.send("POST", ROUTE.play(), encodePlayRequest(playReq), (status, body) => {
      if (conn !== this.connection || epoch !== this.playEpoch) return;
      if (status === 401 && this.state.accountsRequired && !this.isMember()) {
        this.stopPlayback();
        const next = safeNext(this.here);
        this.swap(next !== null ? `${ADDRESS.SIGN_IN}?next=${encodeURIComponent(next)}` : ADDRESS.SIGN_IN);
        return;
      }
      if (status === 400 && unnamed) {
        this.playFoundEpisode(epoch, title, this.errorWordFor(body, KEY.errorNoSource));
        return;
      }
      if (status < 200 || status > 299) {
        this.failWatch(title, episode, this.errorWordFor(body, KEY.errorNoSource));
        return;
      }
      try {
        const ans = decodePlayAnswer(body);
        const plays = ans.episode ?? episode;
        this.playback.bindEpisode(plays);
        this.playId = ans.play_id;
        this.playback.bindPlayId(ans.play_id);
        this.playAttempts = ans.attempts.slice();
        this.playMoreAvailable = ans.more;
        this.playStartAtMs = ans.start_at_ms;
        this.playAutoplayNext = ans.autoplay_next ?? true;
        this.playAudioDefault = ans.audio_default ?? this.profileAudioDefault;
        this.playSubtitleDefault = ans.subtitle_default ?? this.profileSubtitleDefault;
        this.ageCardWindow =
          ans.age_card !== undefined
            ? {
                kind: "age_card",
                start_ms: 0,
                end_ms: 6000,
                text: [ans.age_card.label, ...(ans.age_card.reasons ?? [])].join(" · "),
              }
            : null;

        const firstIdx = firstUsableAttemptIndex(this.playAttempts, Date.now());
        if (firstIdx === null && !this.playMoreAvailable) {
          this.failWatch(title, plays, this.state.words[KEY.errorNoSource] ?? null);
          return;
        }
        this.change({
          play: this.buildPlayView({
            title,
            state: "resolving",
            ...(plays !== undefined ? { episode: plays } : {}),
            ...(ans.next_episode !== undefined ? { next_episode: ans.next_episode } : {}),
          }),
        });
        if (unnamed && plays !== undefined) this.askSubtitles(epoch, title, plays);
        if (firstIdx === null) this.fetchMoreAttempts(epoch, -1);
        else this.openAttempt(epoch, firstIdx, "starting");
      } catch {
        this.failWatch(title, episode, this.state.words[KEY.errorNoSource] ?? null);
      }
    });
  }

  private askSubtitles(epoch: number, title: TitleKey, episode: EpisodeRef | undefined): void {
    const conn = this.connection;
    this.ask(ROUTE.subtitles(title, episode?.season, episode?.episode), (status, body) => {
      if (conn !== this.connection || epoch !== this.playEpoch) return;
      if (status < 200 || status > 299) return;
      try {
        this.applyDiscoveredSubtitles(epoch, decodeSubtitleList(body));
      } catch {
        // Sidecar discovery is best-effort.
      }
    });
  }

  /**
   * An older server answers 400 to a series without an episode. Then the episode is found as the
   * title pages find it: where the viewer is in it now, else the first of the first season. The
   * address that follows names it, so this cannot come round again.
   */
  private playFoundEpisode(epoch: number, title: TitleKey, notice: string): void {
    const [kind, id] = title.split(":");
    if (kind === undefined || id === undefined) return;
    const conn = this.connection;
    const here = (): boolean => conn === this.connection && epoch === this.playEpoch;
    this.ask(ROUTE.title(kind, id), (status, body) => {
      if (!here()) return;
      let detail: TitleDetail | null = null;
      try {
        if (status >= 200 && status <= 299) detail = decodeTitle(body);
      } catch {
        // Said below.
      }
      if (detail === null) {
        this.failWatch(title, undefined, notice);
        return;
      }
      const on = detail.resume?.episode;
      if (on !== undefined) {
        this.swap(watchAddress(title, on.season, on.episode));
        return;
      }
      const nothing = this.state.words[KEY.errorNoSource] ?? null;
      // Season 0 holds the specials.
      const season = detail.seasons?.find((one) => one.number > 0)?.number;
      if (season === undefined) {
        this.failWatch(title, undefined, nothing);
        return;
      }
      this.ask(ROUTE.season(kind, id, season), (answered, held) => {
        if (!here()) return;
        let episodes: NonNullable<Season["episodes"]> | null = null;
        try {
          if (answered >= 200 && answered <= 299) episodes = decodeSeason(held).episodes ?? [];
        } catch {
          // Said below.
        }
        const first = episodes?.[0]?.number;
        // A number made up here could play, and be kept as, another episode than the first.
        if (first !== undefined) this.swap(watchAddress(title, season, first));
        else if (episodes !== null) this.failWatch(title, undefined, nothing);
        else this.failWatch(title, undefined, this.errorWordFor(held, refusalKey(answered, KEY.errorNoSource)));
      });
    });
  }

  private openAttempt(epoch: number, index: number, playState: "starting" | "switching"): void {
    const attempt = this.playAttempts[index];
    const currentPlay = this.state.play;
    if (epoch !== this.playEpoch || attempt === undefined || currentPlay === null) return;
    this.attemptIndex = index;
    this.driverGeneration += 1;
    this.tracksConfiguredForGen = -1;
    const gen = this.driverGeneration;
    const resumeAt = Math.max(this.state.positionMs, this.playStartAtMs);
    const nextEp = currentPlay.next_episode;

    this.change({
      activeAttempt: attempt,
      positionMs: resumeAt,
      play: this.buildPlayView({
        title: currentPlay.title,
        state: playState,
        attempt: attempt.id,
        ...(currentPlay.episode !== undefined ? { episode: currentPlay.episode } : {}),
        ...(nextEp !== undefined ? { next_episode: nextEp } : {}),
      }),
    });

    this.playerOpen = true;
    this.fittings.player.command({
      op: "open",
      generation: gen,
      url: attempt.url,
      headers: attempt.headers,
      start_at_ms: resumeAt,
    });
    if (this.playbackRatePercent !== 100) {
      this.fittings.player.command({ op: "rate", percent: this.playbackRatePercent });
    }
    this.maybeAutoSelectSidecar(epoch);
  }

  private failWatch(title: TitleKey, episode: EpisodeRef | undefined, notice: string | null): void {
    this.heartbeatTimer?.stop();
    this.heartbeatTimer = null;
    this.fittings.player.command({ op: "close" });
    this.playerOpen = false;
    this.change({
      activeAttempt: null,
      play: this.buildPlayView({
        title,
        state: "failed",
        ...(episode !== undefined ? { episode } : {}),
      }),
      notice,
      notices: this.state.notices + 1,
    });
  }

  private applyDiscoveredSubtitles(epoch: number, list: SubtitleList): void {
    if (epoch !== this.playEpoch || this.state.play === null) return;
    this.change({
      play: this.buildPlayView({
        title: this.state.play.title,
        state: this.state.play.state,
        subtitles: list,
      }),
    });
    this.maybeAutoSelectSidecar(epoch);
  }

  private maybeAutoSelectSidecar(epoch: number): void {
    if (epoch !== this.playEpoch || this.state.play === null) return;
    const play = this.state.play;
    if (play.active_subtitle_file !== undefined && play.active_subtitle_file !== "") return;
    if (this.state.text.some((t) => t.selected === true)) return;
    const wanted = this.playSubtitleDefault ?? this.profileSubtitleDefault;
    const sidecarId = pickSidecarFile(play.subtitles, wanted);
    if (sidecarId !== null) {
      this.activateSidecarFile(sidecarId);
    }
  }

  private activateSidecarFile(fileId: string): void {
    if (this.state.play === null) return;
    const clearedText = this.state.text.map((t) => ({ ...t, selected: false }));
    this.fittings.player.command({ op: "select_text" });
    this.change({
      text: clearedText,
      cues: [],
      play: this.buildPlayView({
        title: this.state.play.title,
        state: this.state.play.state,
        active_subtitle_file: fileId,
      }),
    });
    const cueEpoch = ++this.subtitleCueEpoch;
    const conn = this.connection;
    const playEp = this.playEpoch;
    this.ask(ROUTE.subtitleFile(fileId), (status, body) => {
      if (conn !== this.connection || playEp !== this.playEpoch || cueEpoch !== this.subtitleCueEpoch) {
        return;
      }
      if (status < 200 || status > 299) return;
      try {
        const parsed = decodeSubtitleBody(body);
        this.change({ cues: parsed.cues });
      } catch {
        // Leave cues empty on malformed body.
      }
    });
  }

  private maybeRequestMarks(): void {
    if (
      this.playId === null ||
      this.marksRequestedForPlayId === this.playId ||
      this.state.lengthMs <= 0 ||
      this.state.activeAttempt === null
    ) {
      return;
    }
    this.marksRequestedForPlayId = this.playId;
    const pid = this.playId;
    const epoch = this.playEpoch;
    const conn = this.connection;
    const file = pickMarksFile(
      this.state.play?.subtitles,
      this.state.play?.active_subtitle_file,
      this.playSubtitleDefault ?? this.profileSubtitleDefault,
    );
    const req = {
      attempt: this.state.activeAttempt.id,
      duration_ms: this.state.lengthMs,
      delay_ms: 0,
      ...(file !== undefined ? { file } : {}),
    };
    this.send("POST", ROUTE.playMarks(pid), encodeMarksRequest(req), (status, body) => {
      if (conn !== this.connection || epoch !== this.playEpoch || this.state.play === null) return;
      if (status < 200 || status > 299) return;
      try {
        this.serverMarks = decodeMarks(body).windows;
        this.change({
          play: this.buildPlayView({
            title: this.state.play.title,
            state: this.state.play.state,
          }),
        });
      } catch {
        // Marks are optional enrichment.
      }
    });
  }

  private postPlayEvent(
    name: "first_frame" | "rebuffer" | "failure" | "ended",
    extra?: { failure?: "network" | "decode" | "drm" | "unsupported" | "unknown"; firstFrameMs?: number },
  ): void {
    if (this.playId === null) return;
    const attempt = this.state.activeAttempt;
    const ev: {
      name: string;
      at_ms: number;
      attempt?: string;
      host?: string;
      failure?: string;
      first_frame_ms?: number;
      rung?: "local";
    } = {
      name,
      at_ms: Math.max(0, Math.round(this.state.positionMs)),
      rung: "local",
    };
    if (attempt !== undefined && attempt !== null) {
      ev.attempt = attempt.id;
      const h = streamHostOf(attempt.url);
      if (h !== "") ev.host = h;
    }
    if (extra?.failure !== undefined) ev.failure = extra.failure;
    if (extra?.firstFrameMs !== undefined) ev.first_frame_ms = extra.firstFrameMs;
    this.send("POST", ROUTE.playEvents(this.playId), encodePlayEvents({ events: [ev] }), () => {
      // Fire-and-forget telemetry; visitor 401 or offline never affects playback.
    });
  }

  private scheduleHeartbeat(): void {
    this.heartbeatTimer?.stop();
    const epoch = this.playEpoch;
    const conn = this.connection;
    this.heartbeatTimer = this.fittings.clock.after(HEARTBEAT_MS, () => {
      if (conn !== this.connection || epoch !== this.playEpoch) return;
      this.heartbeatTimer = null;
      if (this.state.play?.state === "playing") {
        this.flushProgressSave();
        this.scheduleHeartbeat();
      }
    });
  }

  private flushProgressSave(): void {
    if (!this.isMember()) return;
    const cmd = this.playback.progress(this.state.positionMs, this.state.lengthMs);
    if (cmd !== null) {
      this.act({ action: "command", command: cmd });
    }
  }

  private fetchMoreAttempts(epoch: number, failedIndex: number): void {
    if (this.playId === null || this.playMoreInFlight) return;
    this.playMoreInFlight = true;
    const conn = this.connection;
    this.send("POST", ROUTE.playMore(this.playId), NOTHING, (status, body) => {
      if (conn !== this.connection || epoch !== this.playEpoch) return;
      this.playMoreInFlight = false;
      const play = this.state.play;
      if (play === null) return;
      if (status >= 200 && status <= 299) {
        try {
          const more = decodeMoreAttempts(body);
          this.playAttempts = [...this.playAttempts, ...more.attempts];
          this.playMoreAvailable = more.more;
          const nextIdx =
            failedIndex < 0
              ? firstUsableAttemptIndex(this.playAttempts, Date.now())
              : nextAttemptIndex(this.playAttempts, failedIndex, Date.now());
          if (nextIdx !== null) {
            this.openAttempt(epoch, nextIdx, failedIndex < 0 ? "starting" : "switching");
            return;
          }
        } catch {
          // Fall through to failWatch.
        }
      }
      this.failWatch(play.title, play.episode, this.state.words[KEY.errorNoSource] ?? null);
    });
  }

  private onPlayerEvent(event: DriverEvent, generation: number): void {
    if (generation !== this.driverGeneration || this.state.play === null) return;
    const play = this.state.play;
    const epoch = this.playEpoch;

    switch (event.kind) {
      case "first_frame": {
        this.playback.markStarted();
        this.change({
          play: this.buildPlayView({ title: play.title, state: "playing" }),
        });
        this.postPlayEvent("first_frame", { firstFrameMs: Math.max(0, this.state.positionMs) });
        this.scheduleHeartbeat();
        break;
      }
      case "position": {
        const nextLen =
          event.duration_ms ?? this.state.lengthMs;
        this.playback.setDurationMs(nextLen);
        const nextState =
          play.state === "starting" || play.state === "switching" || play.state === "stalled"
            ? "playing"
            : play.state;
        if (nextState === "playing" && play.state !== "playing") {
          this.playback.markStarted();
          this.scheduleHeartbeat();
        }
        this.change({
          positionMs: event.time_ms,
          lengthMs: nextLen,
          ...(nextState !== play.state
            ? { play: this.buildPlayView({ title: play.title, state: nextState }) }
            : {}),
        });
        this.maybeRequestMarks();
        break;
      }
      case "tracks": {
        let nextAudio = event.audio.slice();
        let nextText = event.text.slice();
        if (this.tracksConfiguredForGen !== generation) {
          this.tracksConfiguredForGen = generation;
          const hasActiveSidecar =
            play.active_subtitle_file !== undefined && play.active_subtitle_file !== "";
          const cmds = firstTracks(
            this.playAudioDefault ?? this.profileAudioDefault,
            hasActiveSidecar ? null : (this.playSubtitleDefault ?? this.profileSubtitleDefault),
            nextAudio,
            nextText,
          );
          for (const cmd of cmds) {
            if (cmd.op === "select_audio") {
              nextAudio = nextAudio.map((a) => ({ ...a, selected: a.id === cmd.track }));
            } else if (cmd.op === "select_text") {
              nextText = nextText.map((t) => ({ ...t, selected: t.id === cmd.track }));
            }
            this.fittings.player.command(cmd);
          }
          if (!nextText.some((t) => t.selected === true)) {
            this.maybeAutoSelectSidecar(epoch);
          }
        }
        this.change({ audio: nextAudio, text: nextText });
        break;
      }
      case "stalled": {
        if (play.state === "playing") {
          this.change({
            play: this.buildPlayView({ title: play.title, state: "stalled" }),
          });
          this.postPlayEvent("rebuffer");
        }
        break;
      }
      case "ended": {
        this.flushProgressSave();
        this.postPlayEvent("ended");
        if (this.state.lengthMs > 0 && play.next_episode !== undefined && this.playAutoplayNext) {
          if (shouldPromptStillWatching(this.autoStartedRun)) {
            this.change({
              play: this.buildPlayView({
                title: play.title,
                state: "ended",
                still_asking: true,
              }),
            });
          } else {
            const nextRun = this.autoStartedRun + 1;
            this.swap(watchAddress(play.title, play.next_episode.season, play.next_episode.episode));
            this.autoStartedRun = nextRun;
          }
        } else {
          this.change({
            play: this.buildPlayView({ title: play.title, state: "ended" }),
          });
        }
        break;
      }
      case "error": {
        const errClass: "network" | "decode" | "drm" | "unsupported" | "unknown" =
          event.class === "network"
            ? "network"
            : event.class === "decode"
              ? "decode"
              : event.class === "drm" || event.class === "key"
                ? "drm"
                : event.class === "unsupported" || event.class === "format"
                  ? "unsupported"
                  : "unknown";
        this.postPlayEvent("failure", { failure: errClass });
        const nextIdx = nextAttemptIndex(this.playAttempts, this.attemptIndex, Date.now());
        if (nextIdx !== null) {
          this.openAttempt(epoch, nextIdx, "switching");
          return;
        }
        if (this.playMoreAvailable) {
          this.fetchMoreAttempts(epoch, this.attemptIndex);
          return;
        }
        this.failWatch(play.title, play.episode, this.state.words[KEY.errorNoSource] ?? null);
        break;
      }
      default:
        break;
    }
  }

  // ---- commands & actions ------------------------------------------------

  private resetCommandQueue(): void {
    this.commandEpoch += 1;
    this.pendingCommands = [];
    this.commandInFlight = false;
    this.commandRetryTimer?.stop();
    this.commandRetryTimer = null;
    this.agreed.clear();
  }

  /** What the screens go back to when a change is refused. */
  private before(command: Command): boolean | Rating | string | null {
    if (command.command === "setting") return this.agreed.get(sameThing(command)) ?? null;
    if (command.command !== "list" && command.command !== "rate" && command.command !== "remind") return null;
    const known = this.agreed.get(sameThing(command));
    if (known !== undefined) return known;
    const detail = this.state.detail?.title === command.title ? this.state.detail : null;
    if (command.command === "remind") return detail?.reminder_set === true;
    return command.command === "list" ? detail?.in_list === true : (detail?.rating ?? null);
  }

  private agree(command: Command): void {
    if (command.command === "setting") this.agreed.set(sameThing(command), command.value);
    if (command.command === "list") this.agreed.set(sameThing(command), command.in_list);
    if (command.command === "remind") this.agreed.set(sameThing(command), command.on);
    if (command.command === "rate") this.agreed.set(sameThing(command), command.rating ?? null);
  }

  /** Say that a change was not taken, unless the viewer has changed the same thing again since. */
  private sayUnsaved(command: Command, status: number, body: Uint8Array): void {
    if (command.command === "position") return;
    if (this.pendingCommands.some((later) => sameThing(later.command) === sameThing(command))) return;
    if (command.command === "setting") this.loadProfileSettings();
    const why = this.errorWordFor(body, refusalKey(status, KEY.errorTryAgain));
    this.change({ unsaved: { command, was: this.before(command), why } });
  }

  readonly refusedActions: string[] = [];

  private refuse(name: string): void {
    if (this.refusedActions.indexOf(name) < 0) this.refusedActions.push(name);
  }

  act(action: Action): void {
    switch (action.action) {
      case "command": {
        this.opSeq += 1;
        const opId = `rk-${this.connection}-${this.opSeq}`;
        let cmd = action.command;
        if (cmd.command === "position" && cmd.watch_session_id === undefined) {
          const ws = this.playback.currentId();
          if (ws !== null) {
            cmd = { ...cmd, watch_session_id: ws };
          }
        }
        // The next film starts in the languages just chosen, and not in the ones read at the start.
        if (cmd.command === "setting" && cmd.key === "audio_language") this.profileAudioDefault = cmd.value;
        if (cmd.command === "setting" && cmd.key === "subtitle_language") this.profileSubtitleDefault = cmd.value;
        const op = toCommandOp(opId, cmd, 0);
        this.pendingCommands.push({ op, command: cmd, ageMs: 0, attempts: 0, profile: this.state.active });
        if (cmd.command !== "position" && this.state.unsaved !== null) this.change({ unsaved: null });
        this.flushCommands();
        return;
      }
      case "sign_in": {
        const conn = this.connection;
        this.send(
          "POST",
          ROUTE.authPassword(),
          encodePasswordSignIn({ email: action.email, password: action.password }),
          (status, body) => {
            if (conn !== this.connection) return;
            if (status < 200 || status > 299) {
              this.sayNotice(this.errorWordFor(body, KEY.errorSignIn));
              return;
            }
            try {
              this.completeSignIn(decodeSignedIn(body));
            } catch {
              this.sayNotice(this.state.words[KEY.errorSignIn] ?? null);
            }
          },
        );
        return;
      }
      case "send_code": {
        const conn = this.connection;
        this.send("POST", ROUTE.authCode(), encodeCodeSend({ email: action.email }), (status, body) => {
          if (conn !== this.connection) return;
          if (status < 200 || status > 299) {
            this.sayNotice(this.errorWordFor(body, "error.email"));
            return;
          }
          this.sayNotice(null);
        });
        return;
      }
      case "sign_in_code": {
        const conn = this.connection;
        this.send(
          "POST",
          ROUTE.authCodeVerify(),
          encodeCodeSignIn({ email: action.email, code: action.code }),
          (status, body) => {
            if (conn !== this.connection) return;
            if (status < 200 || status > 299) {
              this.sayNotice(this.errorWordFor(body, KEY.errorCode));
              return;
            }
            try {
              this.completeSignIn(decodeSignedIn(body));
            } catch {
              this.sayNotice(this.state.words[KEY.errorCode] ?? null);
            }
          },
        );
        return;
      }
      case "device_sign_in":
        this.startDeviceSignIn(action.device_name);
        return;
      case "device_sign_in_stop":
        this.stopDevicePolling();
        return;
      case "enter_profile":
        this.enterProfile(action.profile, action.pin);
        return;
      case "sign_out": {
        const conn = this.connection;
        this.stopDevicePolling();
        this.stopPlayback();
        this.resetCommandQueue();
        if (this.isMember()) {
          this.send(
            "POST",
            ROUTE.authSignOut(),
            encodeSignOut({ everywhere: action.everywhere }),
            () => {
              if (conn !== this.connection) return;
            },
          );
        }
        this.clearStoredAuth();
        this.trail.length = 0;
        this.change({
          active: null,
          profiles: [],
          nav: [],
          limits: null,
          tier: this.currentTier(null),
          notice: null,
          unreadNotifications: 0,
        });
        this.swap(ADDRESS.START);
        return;
      }
      case "play":
        this.autoStartedRun = 0;
        if (this.state.route?.target !== "watch") {
          const dest =
            action.episode !== undefined
              ? watchAddress(action.title, action.episode.season, action.episode.episode)
              : watchAddress(action.title);
          this.go(dest);
        } else {
          this.startWatch(action.title, action.episode);
        }
        return;
      case "pause":
        if (this.state.play !== null && this.state.play.state !== "failed") {
          this.fittings.player.command({ op: "pause" });
          this.flushProgressSave();
          this.change({
            play: this.buildPlayView({ title: this.state.play.title, state: "paused" }),
          });
        }
        return;
      case "unpause":
        if (this.state.play !== null && this.state.play.state !== "failed") {
          this.fittings.player.command({ op: "play" });
          this.change({
            play: this.buildPlayView({
              title: this.state.play.title,
              state: "playing",
              still_asking: false,
            }),
          });
          this.scheduleHeartbeat();
        }
        return;
      case "seek": {
        if (this.state.play !== null && this.state.play.state !== "failed" && this.state.lengthMs > 0) {
          const clamped = Math.min(Math.max(0, action.to_ms), this.state.lengthMs);
          this.change({ positionMs: clamped });
          this.fittings.player.command({ op: "seek", to_ms: clamped });
          if (this.isMember()) {
            const posCmd = this.playback.seek(clamped);
            if (posCmd !== null) this.act({ action: "command", command: posCmd });
          }
        }
        return;
      }
      case "set_rate": {
        if (isLiveStream(this.state.play, this.state.lengthMs)) {
          return;
        }
        const clamped = clampRatePercent(action.percent);
        this.playbackRatePercent = clamped;
        this.fittings.player.command({ op: "rate", percent: clamped });
        if (this.state.play !== null) {
          this.change({
            play: this.buildPlayView({
              title: this.state.play.title,
              state: this.state.play.state,
            }),
          });
        }
        return;
      }
      case "select_audio": {
        const nextAudio = this.state.audio.map((a) => ({ ...a, selected: a.id === action.track }));
        this.change({ audio: nextAudio });
        this.fittings.player.command({ op: "select_audio", track: action.track });
        return;
      }
      case "select_text": {
        const play = this.state.play;
        const trackId = action.track;
        if (trackId === undefined || trackId === "") {
          this.subtitleCueEpoch += 1;
          const nextText = this.state.text.map((t) => ({ ...t, selected: false }));
          this.fittings.player.command({ op: "select_text" });
          this.change({
            text: nextText,
            cues: [],
            ...(play !== null
              ? {
                  play: this.buildPlayView({
                    title: play.title,
                    state: play.state,
                    active_subtitle_file: "",
                  }),
                }
              : {}),
          });
          return;
        }
        if (play !== null && isSidecarFileId(play.subtitles, trackId)) {
          this.activateSidecarFile(trackId);
          return;
        }
        this.subtitleCueEpoch += 1;
        const nextText = this.state.text.map((t) => ({ ...t, selected: t.id === trackId }));
        this.fittings.player.command({ op: "select_text", track: trackId });
        this.change({
          text: nextText,
          cues: [],
          ...(play !== null
            ? {
                play: this.buildPlayView({
                  title: play.title,
                  state: play.state,
                  active_subtitle_file: "",
                }),
              }
            : {}),
        });
        return;
      }
      case "next_subtitle_file": {
        const play = this.state.play;
        if (play !== null) {
          const nextId = nextSidecarFile(play.subtitles, play.active_subtitle_file);
          if (nextId !== null) this.activateSidecarFile(nextId);
        }
        return;
      }
      case "stop":
        this.flushProgressSave();
        this.stopPlayback();
        return;
      case "request": {
        const payload =
          action.body !== undefined
            ? Uint8Array.from(Array.from(action.body, (c) => c.charCodeAt(0)))
            : null;
        this.call(action.method, action.path, payload, () => {});
        return;
      }
      default:
        this.refuse((action as { action: string }).action);
    }
  }

  private flushCommands(): void {
    if (this.commandInFlight || this.pendingCommands.length === 0) return;
    if (this.state.server === "") {
      this.pendingCommands = [];
      return;
    }
    // One batch is one profile's, and says whose: the server refuses it if the session has moved on.
    const profile = this.pendingCommands[0]?.profile ?? null;
    const batchEntries = this.pendingCommands.filter((entry) => entry.profile === profile);
    const ops: CommandOp[] = batchEntries.map((entry) => ({
      ...entry.op,
      age_ms: entry.ageMs,
    }));
    const sentIds = new Set(ops.map((op) => op.op_id));
    const epoch = this.commandEpoch;
    const conn = this.connection;
    this.commandInFlight = true;
    const payload = encodeOps(ops as unknown as Record<string, unknown>[]);
    this.call("POST", ROUTE.commands(), payload, (status, body) => {
      if (epoch !== this.commandEpoch || conn !== this.connection) return;
      this.commandInFlight = false;
      if (status >= 200 && status <= 299) {
        const settled = new Set<string>();
        const rejected = new Set<string>();
        try {
          const parsed = body.length > 0 ? decodeCommandAnswer(body) : null;
          if (parsed !== null && Array.isArray(parsed.answers)) {
            for (const answer of parsed.answers) {
              if (
                answer.outcome === "applied" ||
                answer.outcome === "superseded" ||
                answer.outcome === "rejected"
              ) {
                settled.add(answer.op_id);
                if (answer.outcome === "rejected") rejected.add(answer.op_id);
              }
            }
          } else {
            for (const id of sentIds) settled.add(id);
          }
        } catch {
          for (const id of sentIds) settled.add(id);
        }
        const done = this.pendingCommands.filter((entry) => settled.has(entry.op.op_id));
        this.pendingCommands = this.pendingCommands.filter((entry) => !settled.has(entry.op.op_id));
        for (const entry of done) {
          if (rejected.has(entry.op.op_id)) this.sayUnsaved(entry.command, status, NOTHING);
          else this.agree(entry.command);
        }
        if (this.pendingCommands.length > 0) this.flushCommands();
        return;
      }
      const retryable = status === 0 || status === 429 || status >= 500;
      if (!retryable) {
        this.pendingCommands = this.pendingCommands.filter((entry) => !sentIds.has(entry.op.op_id));
        for (const entry of batchEntries) this.sayUnsaved(entry.command, status, body);
        if (this.pendingCommands.length > 0) this.flushCommands();
        return;
      }
      const delayMs = 1_000;
      const keep: Waiting[] = [];
      const given: Command[] = [];
      for (const entry of this.pendingCommands) {
        if (!sentIds.has(entry.op.op_id)) {
          keep.push(entry);
          continue;
        }
        const nextAttempts = entry.attempts + 1;
        if (nextAttempts < 3) {
          keep.push({
            op: entry.op,
            command: entry.command,
            ageMs: entry.ageMs + delayMs,
            attempts: nextAttempts,
            profile: entry.profile,
          });
        } else {
          given.push(entry.command);
        }
      }
      this.pendingCommands = keep;
      for (const command of given) this.sayUnsaved(command, status, body);
      if (this.pendingCommands.length > 0 && this.commandRetryTimer === null) {
        this.commandRetryTimer = this.fittings.clock.after(delayMs, () => {
          if (epoch !== this.commandEpoch || conn !== this.connection) return;
          this.commandRetryTimer = null;
          this.flushCommands();
        });
      }
    }, profile);
  }
}
