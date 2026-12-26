// The host: the one thing in this folder that is not a screen and not a rule.
//
// It holds the state every screen draws from, it performs what a screen asks for through the
// ports, and it decides nothing about what anything looks like. The twin to read beside it is
// `apps/android/core/src/main/kotlin/streams/core/Host.kt`, which is the same object for Android,
// and `apps/apple/Sources/CoreHost/Host.swift`, which is the same object for Apple.
//
// **Where this one differs from both, and it is the whole architectural question of this folder.**
// Those two step the shared Rust core: an event goes in, a `CoreOut` of effects comes out, and the
// host is a hundred lines of "perform this effect through that port". A Roku runs neither native
// code nor WebAssembly (README section 2), so there is no core here to step. The two ways out were
// `POST /v1/core/step`, which would step it on the server and which
// `server/crates/server-api/tests/routes.rs:13` still lists as unbuilt, and writing the rules
// again in this language. The owner chose the second on 2026-11-12 for the drawing half (README
// section 7). This file is the rest of that choice, and it is kept as small as it can be:
//
//   * what an address opens is `src/route.ts`, a named mirror held to the Rust;
//   * where the server comes from is `src/door.ts`;
//   * what this host does **not** do is as load-bearing as what it does, and is listed at the foot
//     of this file rather than silently missing.
//
// Nothing here is a Roku API. Every outside thing is a port, and `src/adapters.ts` is where a
// Roku is finally named.

import { CLIENT_HEADERS, ROUTE } from "./api";
import type {
  Action,
  Command,
  CommandOp,
  Features,
  Hello,
  Profile,
  ProfileLimits,
  ScreenName,
  Strings,
} from "./contract";
import { ADDRESS } from "./contract";
import { decodeCommandAnswer, decodeHello, decodeLimits, decodeNav, decodeScreen, decodeStrings, decodeTitle } from "./decode";
import { encodeOps } from "./encode";
import { SERVER_KEY, accountsRequiredOf, encryptionOf, serverFrom, tidy, visitorLanding } from "./door";
import { ASK_MS, LOST_MS } from "./numbers";
import { WatchSession, toCommandOp } from "./playback";
import type { Clock, Launch, Network, Player, Reply, Seen, Shell, Stop, Store } from "./ports";
import { NOTHING_SEEN, WIRE_TYPE } from "./ports";
import { targetOf } from "./route";
import { tierOfViewer, type Tier } from "./tier";

/** The language this app asks for when nothing else has said one. (`core/Host.kt:89`) */
export const DEFAULT_LANGUAGE = "en";

/** The launch parameter that names the language, for a device set up in one. This surface's own. */
export const LANGUAGE_PARAMETER = "lang";

/** What a Roku has to give this host. Each is a port, and each is named in `src/ports.ts`. */
export interface Fittings {
  network: Network;
  store: Store;
  clock: Clock;
  /**
   * No default, for the reason Android's `pictures` has none (`ports/Ports.kt:218-225`): a
   * defaulted port is a seam that rots, because a surface compiles against it and gets refusals at
   * run time instead of a build error where the mistake was made.
   */
  player: Player;
  launch: Launch;
}

/**
 * The state of one run, and the only thing the screens see.
 *
 * Everything is on one thread: a Roku's TypeScript cannot start one
 * (Dev Summit 2026 Q&A, Q16, read 2026-11-12 and recorded in the README), which removes the whole
 * class of problem `core/Host.kt` solves with a `HandlerThread` and makes this host simpler than
 * either of its twins rather than harder.
 */
/** The body of a call that got no answer. */
const NOTHING = new Uint8Array(0);

export class Host implements Shell {
  private state: Seen = NOTHING_SEEN;
  private readonly watchers: ((seen: Seen) => void)[] = [];

  /**
   * Where the viewer is, and the trail Back walks out along. (`core/Host.kt:144-145`)
   *
   * It starts at the home page and not at `ADDRESS.START`, which is where both other families
   * start. `/` is the core's way of asking "who is this": `routes.rs:247` sends a member to the
   * home the server named for them and everybody else to the door. This host cannot ask, because
   * neither the door nor the profile gate is written here, so it starts where a member would have
   * been sent and a server that will not answer for this viewer says so in a status.
   */
  private here: string = ADDRESS.HOME;
  private readonly trail: string[] = [];

  /**
   * Which state the app is in now, counted up on every move.
   *
   * This is the whole of the arrival rule and it is the reason this number exists rather than a
   * boolean. `tv/title/Episodes.kt:153-168` states it for one page: a season being read draws
   * nothing, and the cards in hand are drawn only when the answer that brought them was for the
   * season the page is on. Before that fix a television drew the previous season's names, stills
   * and descriptions under a column already marking the new season as chosen, for as long as the
   * read took. The same defect at this level is a page of rows drawing the last page's rows while
   * the new one is being read, so here the rule is at the host and not in one screen: every read
   * carries the number the app was on when it started, and an answer whose number has moved on is
   * **dropped**, not drawn.
   */
  private generation = 0;

  /**
   * Which server this is, counted up on every `open`.
   *
   * The same rule as `generation` at the other scope. The menu and the words belong to a server
   * and not to a page, so they are not thrown away when the viewer moves between pages, and they
   * ARE thrown away when the server changes under them. An app that took the old server's menu
   * after being re-pointed would draw tabs that lead nowhere.
   */
  private connection = 0;

  /** How many reads for the state the app is on now have not answered. */
  private reading = 0;

  /** The wait that ends in saying so, and the one in flight. */
  private waiting: Stop | null = null;

  /** Active playback session state, stopped on profile switch (`EnterProfile`). */
  private readonly playback = new WatchSession();
  private playerOpen = false;

  /** Lightweight in-flight command queue & retry state, invalidated on profile/server switch. */
  private commandEpoch = 0;
  private opSeq = 0;
  private pendingCommands: { op: CommandOp; ageMs: number; attempts: number }[] = [];
  private commandInFlight = false;
  private commandRetryTimer: Stop | null = null;
  private lastCommandError: string | null = null;

  constructor(
    private readonly fittings: Fittings,
    private readonly boundServer: string = "",
  ) {}

  // ---- what a screen sees ------------------------------------------------

  seen(): Seen {
    return this.state;
  }

  /** Told whenever `seen()` changes. The Roku half of Android's `StateFlow`. */
  watch(told: (seen: Seen) => void): void {
    this.watchers.push(told);
    told(this.state);
  }

  private change(made: Partial<Seen>): void {
    this.state = { ...this.state, ...made };
    for (const told of this.watchers) told(this.state);
  }

  // ---- starting ----------------------------------------------------------

  /**
   * One run of the app, from nothing to a drawn screen.
   *
   * A run with no address anywhere ends here with `server` empty, which is the state `main.tsx`
   * draws nothing for. See the head of `src/door.ts` for how launch, kept and bound addresses are
   * resolved.
   */
  start(): void {
    const given = serverFrom(
      this.fittings.launch.parameters(),
      this.fittings.store.get(SERVER_KEY),
      this.boundServer,
    );
    if (given.from === "none") return;
    this.open(given.server);
  }

  /** Ask the host to try the current server address again. */
  retry(): void {
    if (this.state.server !== "") {
      this.open(this.state.server);
    } else {
      this.start();
    }
  }

  /**
   * The one gate every server address passes, launched, kept or bound. A refused address is said,
   * not swallowed: `refused` carries it, and it is the viewer's own data, so a screen can show it
   * with no words at all.
   */
  private open(server: string): void {
    const address = tidy(server);
    const plain = encryptionOf(address);
    if (plain === null) {
      this.change({ refused: address, server: "", lost: false, reading: false });
      return;
    }
    this.connection += 1;
    this.brand = "";
    this.features = null;
    this.rawStrings = null;
    this.stopPlayback();
    this.resetCommandQueue();
    this.change({
      server: address,
      serverPlain: plain,
      refused: "",
      nav: [],
      brand: "",
      accountsRequired: true,
      tier: null,
      limits: null,
    });
    this.fittings.store.put(SERVER_KEY, address);
    this.speak(this.fittings.launch.parameters()[LANGUAGE_PARAMETER] ?? null);
    this.ofServer(ROUTE.hello(), (body) => {
      this.applyHello(decodeHello(body));
    });
    this.ofServer(ROUTE.nav(), (body) => {
      this.change({ nav: decodeNav(body).items });
    });
    // `arrive` and not `go`: opening a server is not a move the viewer made, and a trail entry
    // here would make Back walk out to the page it is already on.
    this.arrive(this.here);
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
    this.arrive(this.trail.pop() ?? ADDRESS.HOME);
  }

  /**
   * Land on an address: what it opens, with nothing of the last page still on the screen.
   *
   * The clearing is the half of the television's fix that is easy to leave out. Dropping a late
   * answer stops the app drawing the wrong page's data **after** the move; clearing here stops it
   * drawing the wrong page's data **during** the read, which is the part a viewer actually saw.
   */
  private arrive(address: string): void {
    this.here = address;
    this.generation += 1;
    this.reading = 0;
    this.waiting?.stop();
    this.waiting = null;
    this.change({ route: targetOf(address), screen: null, detail: null, reading: false, lost: false });
    this.read();
  }

  /**
   * A read whose answer belongs to the server rather than to a page: it outlives every move
   * between pages and is dropped only when the server changes. A failure here does not say the
   * app is lost - a menu that did not arrive is a bar with no tabs, not a page with no content.
   */
  private ofServer(path: string, took: (body: Uint8Array) => void): void {
    const mine = this.connection;
    this.ask(path, (status, body) => {
      if (mine !== this.connection) return;
      if (status < 200 || status > 299) return;
      try {
        took(body);
      } catch {
        // Left alone: an answer this app cannot read is one it has not got.
      }
    });
  }

  /** What the page the app is now on needs from the server. */
  private read(): void {
    const route = this.state.route;
    if (route === null || this.state.server === "") return;
    if (route.target === "home") return this.page("home");
    if (route.target === "kids_home") return this.page("kids");
    if (route.target === "screen" && route.screen !== undefined) return this.page(route.screen);
    if (route.target === "title" && route.title !== undefined) {
      const [kind, id] = route.title.split(":");
      if (kind === undefined || id === undefined) return;
      return this.fill(ROUTE.title(kind, id), (body) => {
        this.change({ detail: decodeTitle(body) });
      });
    }
  }

  private page(name: ScreenName): void {
    this.fill(ROUTE.screen(name), (body) => {
      this.change({ screen: decodeScreen(body) });
    });
  }

  // ---- reading -----------------------------------------------------------

  /**
   * A read whose answer fills `Seen`, and which is dropped when it answers for a page the app has
   * already left. `took` is called only for an answer that is still this page's.
   */
  private fill(path: string, took: (body: Uint8Array) => void): void {
    const mine = this.generation;
    this.reading += 1;
    this.change({ reading: true });
    this.wait();
    this.ask(path, (status, body) => {
      if (mine !== this.generation) return;
      this.reading -= 1;
      if (status < 200 || status > 299) {
        this.change({ reading: this.reading > 0, lost: true });
        return;
      }
      try {
        took(body);
      } catch {
        // An answer this app cannot read is an answer it has not got. It is not drawn as half a
        // page: `decode` throwing here means the server sent something no version of this
        // contract describes (a required field missing, a bound broken), and the page stays empty
        // rather than part filled.
        this.change({ reading: this.reading > 0, lost: true });
        return;
      }
      this.waiting?.stop();
      this.waiting = null;
      this.change({ reading: this.reading > 0, lost: false });
    });
  }

  /**
   * Start the wait that ends in saying so, once per page.
   *
   * This exists because a server that accepts a connection and then says nothing is the one
   * failure a read cannot report: `fill` already says lost the moment a read fails, which covers a
   * refused connection, a wrong address and an error from the server.
   */
  private wait(): void {
    if (this.waiting !== null) return;
    const mine = this.generation;
    this.waiting = this.fittings.clock.after(LOST_MS, () => {
      if (mine !== this.generation) return;
      this.waiting = null;
      if (this.reading > 0) this.change({ lost: true });
    });
  }

  ask(path: string, reply: Reply): void {
    this.call("GET", path, null, reply);
  }

  send(method: string, path: string, body: Uint8Array, reply: Reply): void {
    this.call(method, path, body, reply);
  }

  private call(method: string, path: string, body: Uint8Array | null, reply: Reply): void {
    if (this.state.server === "") {
      reply(0, NOTHING);
      return;
    }
    this.fittings.network.send(
      {
        method,
        url: this.state.server + path,
        headers:
          body === null
            ? { ...CLIENT_HEADERS, accept: WIRE_TYPE }
            : { ...CLIENT_HEADERS, accept: WIRE_TYPE, "content-type": WIRE_TYPE },
        body,
        deadlineMs: ASK_MS,
      },
      (answer) => {
        if (answer.kind === "none") reply(0, NOTHING);
        else reply(answer.status, answer.body);
      },
    );
  }

  // ---- words -------------------------------------------------------------

  /**
   * The words of the interface. A language this server has not got falls back to English, so a
   * screen always has words, and the brand's name is filled in where a word asks for it.
   * (`core/Host.kt:311-330`)
   */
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

  /**
   * The brand's name and server features from `/v1/hello`.
   *
   * Starts empty (`""`) and with `accountsRequired: true` until `/v1/hello` answers; once it
   * arrives, `{brand}` placeholders are filled, `accountsRequired` is updated, and `tier` resolves
   * from the active profile's limits or `hello.features.visitor_tier`.
   */
  private brand = "";
  private features: Features | null = null;
  private rawStrings: Strings | null = null;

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
    this.brand = hello.brand.name;
    this.features = hello.features;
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
    if (this.here === ADDRESS.START && !accountsRequired) {
      this.swap(visitorLanding(accountsRequired));
    }
  }

  /**
   * Set the active profile (`EnterProfile` gate): stops active playback, clears prior profile
   * state and pending commands from the previous profile, and resolves the new profile's age tier
   * from `limits` (or loads `/v1/profiles/{id}/limits`).
   */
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
    const tier = tierOfViewer(selected, limits, this.features);
    const patch: Partial<Seen> = { profiles, active, limits, tier };
    if (switchingProfile) {
      patch.screen = null;
      patch.detail = null;
      patch.audio = [];
      patch.text = [];
      patch.reading = false;
      patch.lost = false;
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
  }

  /** Starts tracking an active playback session so `EnterProfile` and `Command::Position` know it. */
  beginPlayback(
    title: Extract<Command, { command: "position" }>["title"],
    episode?: Extract<Command, { command: "position" }>["episode"],
    playId?: string,
  ): string {
    this.playerOpen = true;
    return this.playback.start(title, episode, playId);
  }

  /** Stops any active playback session and closes the player driver. */
  stopPlayback(): void {
    if (this.playerOpen || this.playback.isActive()) {
      this.playerOpen = false;
      this.playback.stop();
      this.fittings.player.command({ op: "close" });
    }
  }

  private resetCommandQueue(): void {
    this.commandEpoch += 1;
    this.pendingCommands = [];
    this.commandInFlight = false;
    this.commandRetryTimer?.stop();
    this.commandRetryTimer = null;
    this.lastCommandError = null;
  }

  commandError(): string | null {
    return this.lastCommandError;
  }

  // ---- what the viewer changed -------------------------------------------

  /**
   * A change the viewer made.
   *
   * Wraps commands into `CommandOp` envelopes (`op_id`, `age_ms`, plus `watch_session_id` /
   * `intent` / `base_version` when present on `position` commands) and posts `CommandBatch` to
   * `POST /v1/commands` with lightweight in-flight retry for transient network / 429 / 5xx errors.
   * Non-command actions are refused in the open rather than dropped silently.
   */
  act(action: Action): void {
    if (action.action !== "command") {
      this.refuse(action.action);
      return;
    }
    this.opSeq += 1;
    const opId = `rk-${this.connection}-${this.opSeq}`;
    let cmd = action.command;
    if (cmd.command === "position" && cmd.watch_session_id === undefined) {
      const ws = this.playback.currentId();
      if (ws !== null) {
        cmd = { ...cmd, watch_session_id: ws };
      }
    }
    const op = toCommandOp(opId, cmd, 0);
    this.pendingCommands.push({ op, ageMs: 0, attempts: 0 });
    this.flushCommands();
  }

  private flushCommands(): void {
    if (this.commandInFlight || this.pendingCommands.length === 0) return;
    if (this.state.server === "") {
      this.lastCommandError = "no server configured";
      this.pendingCommands = [];
      return;
    }
    const batchEntries = this.pendingCommands.slice();
    const ops: CommandOp[] = batchEntries.map((entry) => ({
      ...entry.op,
      age_ms: entry.ageMs,
    }));
    const sentIds = new Set(ops.map((op) => op.op_id));
    const epoch = this.commandEpoch;
    const conn = this.connection;
    this.commandInFlight = true;
    this.send("POST", ROUTE.commands(), encodeOps(ops as unknown as Record<string, unknown>[]), (status, body) => {
      if (epoch !== this.commandEpoch || conn !== this.connection) return;
      this.commandInFlight = false;
      if (status >= 200 && status <= 299) {
        this.lastCommandError = null;
        const settled = new Set<string>();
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
              }
            }
          } else {
            for (const id of sentIds) settled.add(id);
          }
        } catch {
          for (const id of sentIds) settled.add(id);
        }
        this.pendingCommands = this.pendingCommands.filter((entry) => !settled.has(entry.op.op_id));
        if (this.pendingCommands.length > 0) this.flushCommands();
        return;
      }
      const retryable = status === 0 || status === 429 || status >= 500;
      if (!retryable) {
        this.lastCommandError = `command rejected (${status})`;
        this.pendingCommands = this.pendingCommands.filter((entry) => !sentIds.has(entry.op.op_id));
        if (this.pendingCommands.length > 0) this.flushCommands();
        return;
      }
      const delayMs = 1_000;
      const keep: { op: CommandOp; ageMs: number; attempts: number }[] = [];
      for (const entry of this.pendingCommands) {
        if (!sentIds.has(entry.op.op_id)) {
          keep.push(entry);
          continue;
        }
        const nextAttempts = entry.attempts + 1;
        if (nextAttempts < 3) {
          keep.push({
            op: entry.op,
            ageMs: entry.ageMs + delayMs,
            attempts: nextAttempts,
          });
        } else {
          this.lastCommandError = `command failed after ${nextAttempts} attempts (${status})`;
        }
      }
      this.pendingCommands = keep;
      if (this.pendingCommands.length > 0 && this.commandRetryTimer === null) {
        this.commandRetryTimer = this.fittings.clock.after(delayMs, () => {
          if (epoch !== this.commandEpoch || conn !== this.connection) return;
          this.commandRetryTimer = null;
          this.flushCommands();
        });
      }
    });
  }

  /**
   * An action this host cannot carry out. It is collected rather than performed, so the day a
   * screen asks for one the answer is a name and not silence.
   */
  readonly refusedActions: string[] = [];

  private refuse(name: string): void {
    if (this.refusedActions.indexOf(name) < 0) this.refusedActions.push(name);
  }
}

// WHAT THIS HOST DOES NOT DO, so nothing reads it as a core.
//
//   * **Sessions.** Signing in, the refresh of a token, the profile gate and the PIN. Every one of
//     them is in the Rust core and none of the screens that drive them is written here. A viewer
//     reaches this app already signed in or not at all.
//   * **The offline layer.** The queue of waiting commands, and kept pages. See `act` above and
//     the `Store` port for the 32 KB that decides it.
//   * **Playing.** `Player` is a port with a refusing adapter behind it. The Video node's field
//     list was not read and there is no answer yet on HLS or DRM.
//   * **`Hello` moved-address table.** `brand.name`, `accounts_required`, and `visitor_tier` are
//     read from `GET /v1/hello`, while `src/route.ts` still mirrors no moved-address table.
//   * **Stepping anything.** `POST /v1/core/step` is in `src/api.ts` as `ROUTE.step` and is called
//     from nowhere, because it does not answer yet.
