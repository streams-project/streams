// The host, run against fake ports, with the contract's own fixtures as the answers.
//
// This is the suite the folder did not have, because until today the folder had no host. What it
// holds down is the four questions a host answers and the screens cannot:
//
//   1. where the server's address comes from, and what a run with none does;
//   2. what fills `Seen`, and - the half that cost the television surface a visible defect - what
//      a screen draws while nothing has filled it yet;
//   3. what happens when the server cannot be reached;
//   4. what this host refuses to do, named rather than silent.
//
// Every answer the fakes hand back is a file from `platform/contract/fixtures/2026-11-05/`, the
// same JSON `platform/contract/tests/fixtures.rs` round-trips through the Rust types, said as
// protobuf by `src/encode.ts` (which `encode.test.ts` holds to the bytes Rust writes). An invented
// answer would prove that this host parses what this suite writes.

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { NoPlayer, VideoBridgePlayer } from "../adapters";
import { ADDRESS, WIRE_VERSION, type Action, type Hello, type Profile, type ProfileLimits } from "../contract";
import { SERVER_KEY, SERVER_PARAMETER } from "../door";
import { ACCESS_TOKEN_KEY, Host, LANGUAGE_PARAMETER, REFRESH_TOKEN_KEY } from "../host";
import { LOST_MS } from "../numbers";
import { encode } from "../encode";
import { episodesOffered } from "../screens/watching";
import type { Answer, Call, Clock, Launch, Network, Seen, Stop, Store } from "../ports";
import { type DescMessage, fromBinary } from "../../wire/runtime/index.js";
import {
  DeviceCodeSchema,
  DeviceTokenAnswerSchema,
  ProfileEnteredSchema,
  ProfileLimitsSchema,
  ProfileListSchema,
  ProfileSettingsSchema,
  SignedInSchema,
} from "../../wire/contract/v1/account_pb";
import { CommandBatchSchema } from "../../wire/contract/v1/command_pb";
import { ErrorBodySchema } from "../../wire/contract/v1/error_pb";
import { HelloSchema, StringsSchema } from "../../wire/contract/v1/hello_pb";
import {
  MarksSchema,
  MoreAttemptsSchema,
  PlayAnswerSchema,
  PlayRequestSchema,
  SubtitleBodySchema,
  SubtitleListSchema,
} from "../../wire/contract/v1/play_pb";
import { NotificationCountSchema } from "../../wire/contract/v1/notification_pb";
import { MoreSchema, NavSchema, ScreenSchema, SeasonSchema, TitleDetailSchema } from "../../wire/contract/v1/screen_pb";

const ROOT = join(__dirname, "..", "..", "..", "..");
const CORPUS = join(ROOT, "platform", "contract", "fixtures", "2026-11-05");

function fixture(name: string): string {
  return readFileSync(join(CORPUS, "valid", name), "utf8");
}

const HOME = fixture("Screen.home.json");
const NAV = fixture("Nav.basic.json");
const HELLO = fixture("Hello.basic.json");
const LIMITS = fixture("ProfileLimits.basic.json");
const MAIN_PROFILE = JSON.parse(fixture("Profile.main.json")) as Profile;
const KIDS_PROFILE = JSON.parse(fixture("Profile.kids.json")) as Profile;
const FILM = fixture("TitleDetail.film.json");
const SERIES = fixture("TitleDetail.series.json");
const ARABIC = fixture("Strings.ar.json");
const ENGLISH = fixture("Strings.en.json");

const OPEN_HELLO: string = (() => {
  const parsed = JSON.parse(HELLO) as Hello;
  return JSON.stringify({
    ...parsed,
    features: { ...parsed.features, accounts_required: false },
  });
})();

/** Which message answers which route. The first entry whose text is in the address wins. */
const ANSWERS: [string, DescMessage][] = [
  ["/v1/hello", HelloSchema],
  ["/v1/nav", NavSchema],
  ["/v1/screens/", ScreenSchema],
  ["/seasons/", SeasonSchema],
  ["/v1/titles/", TitleDetailSchema],
  ["/v1/strings/", StringsSchema],
  ["/v1/auth/password", SignedInSchema],
  ["/v1/auth/code/verify", SignedInSchema],
  ["/v1/auth/refresh", SignedInSchema],
  ["/v1/auth/device/code", DeviceCodeSchema],
  ["/v1/auth/device/token", DeviceTokenAnswerSchema],
  ["/enter", ProfileEnteredSchema],
  ["/limits", ProfileLimitsSchema],
  ["/v1/profiles/me/settings", ProfileSettingsSchema],
  ["/v1/profiles", ProfileListSchema],
  ["/v1/more/", MoreSchema],
  ["/more", MoreAttemptsSchema],
  ["/marks", MarksSchema],
  ["/v1/play", PlayAnswerSchema],
  ["/v1/subtitles?", SubtitleListSchema],
  ["/v1/subtitles/", SubtitleBodySchema],
  ["/v1/notifications/count", NotificationCountSchema],
];

/**
 * An answer's body: the JSON text said as protobuf for the route's message, or for the error
 * message when the server answered no. An empty text is an
 * empty body (an error status has nothing the host reads). A text that is not JSON is sent as the
 * bytes it is: the corrupt answer, which no protobuf reader should take for a page.
 */
function bodyOf(address: string, status: number, text: string): Uint8Array {
  if (text === "") return new Uint8Array(0);
  let json: unknown;
  try {
    json = JSON.parse(text);
  } catch {
    return Uint8Array.from(Array.from(text, (one) => one.charCodeAt(0)));
  }
  if (status >= 400) return encode(ErrorBodySchema, json);
  const route = ANSWERS.find(([part]) => address.indexOf(part) >= 0);
  if (route === undefined) throw new Error(`no message is known for ${address}`);
  return encode(route[1], json);
}

/** One call the host made, and the way to answer it. */
interface Asked {
  call: Call;
  done: (answer: Answer) => void;
}

/** The calls already answered, so `answer` always takes the next one in flight. */
const answered = new Set<Asked>();

class FakeNetwork implements Network {
  readonly asked: Asked[] = [];

  send(call: Call, done: (answer: Answer) => void): void {
    this.asked.push({ call, done });
  }

  /** Answer the first unanswered call whose path ends this way. */
  answer(ending: string, status: number, text: string): boolean {
    for (const one of this.asked) {
      if (one.call.url.endsWith(ending) && !answered.has(one)) {
        answered.add(one);
        one.done({ kind: "reply", status, body: bodyOf(one.call.url, status, text) });
        return true;
      }
    }
    return false;
  }

  /** The server said nothing at all. */
  nothing(ending: string): boolean {
    for (const one of this.asked) {
      if (one.call.url.endsWith(ending) && !answered.has(one)) {
        answered.add(one);
        one.done({ kind: "none", reason: "refused" });
        return true;
      }
    }
    return false;
  }

  paths(): string[] {
    return this.asked.map((one) => one.call.url);
  }
}

class FakeStore implements Store {
  readonly held: Record<string, string> = {};

  get(key: string): string | null {
    return this.held[key] ?? null;
  }

  put(key: string, value: string): void {
    this.held[key] = value;
  }

  delete(key: string): void {
    delete this.held[key];
  }
}

class FakeClock implements Clock {
  waiting: { ms: number; run: () => void; stopped: boolean }[] = [];

  after(ms: number, run: () => void): Stop {
    const one = { ms, run, stopped: false };
    this.waiting.push(one);
    return {
      stop(): void {
        one.stopped = true;
      },
    };
  }

  /** Run every wait that has not been stopped, as time passing would. */
  pass(): void {
    const due = this.waiting;
    this.waiting = [];
    for (const one of due) if (!one.stopped) one.run();
  }
}

/** A clock whose `stop` does nothing, which is a device with no way to cancel a timer. */
class UnstoppableClock implements Clock {
  waiting: { ms: number; run: () => void }[] = [];

  after(ms: number, run: () => void): Stop {
    this.waiting.push({ ms, run });
    return {
      stop(): void {
        // Nothing. That is the point.
      },
    };
  }

  pass(): void {
    const due = this.waiting;
    this.waiting = [];
    for (const one of due) one.run();
  }

  /** Only the oldest wait comes due, which is how a page's wait outlives that page. */
  passOne(): void {
    this.waiting.shift()?.run();
  }
}

class FakeLaunch implements Launch {
  constructor(private given: Record<string, string>) {}

  parameters(): Record<string, string> {
    return this.given;
  }

  set(given: Record<string, string>): void {
    this.given = given;
  }
}

interface Made {
  host: Host;
  network: FakeNetwork;
  store: FakeStore;
  clock: FakeClock;
  launch: FakeLaunch;
  seen: () => Seen;
}

function made(
  given: Record<string, string> = {},
  kept: string | null = null,
  bound = "",
): Made {
  const network = new FakeNetwork();
  const store = new FakeStore();
  const clock = new FakeClock();
  const launch = new FakeLaunch(given);
  if (kept !== null) store.put(SERVER_KEY, kept);
  const host = new Host({ network, store, clock, player: new NoPlayer(), launch }, bound);
  return { host, network, store, clock, launch, seen: () => host.seen() };
}

const LAUNCHED = { [SERVER_PARAMETER]: "https://streams.example" };

/** A started host whose server has answered `/v1/hello` (`accounts_required: false`), `/v1/nav`, and `/v1/screens/home`. */
function running(): Made {
  const all = made(LAUNCHED);
  all.host.start();
  all.network.answer("/v1/hello", 200, OPEN_HELLO);
  all.network.answer("/v1/nav", 200, NAV);
  all.network.answer("/v1/screens/home", 200, HOME);
  return all;
}

/** Starts `all` and resolves `/v1/hello` (`accounts_required: false`) so `home` is being read. */
function startedOpen(all: Made): Made {
  all.host.start();
  all.network.answer("/v1/hello", 200, OPEN_HELLO);
  return all;
}

describe("a run with no address", () => {
  it("has no server, and asks nothing of anybody", () => {
    const all = made();
    all.host.start();
    expect(all.seen().server).toBe("");
    expect(all.network.asked).toHaveLength(0);
  });

  it("draws nothing rather than a screen it has not got", () => {
    // `main.tsx` draws the background alone for this state. The head of `src/door.ts` is why a run
    // with no server draws nothing.
    const all = made();
    all.host.start();
    expect(all.seen().route).toBeNull();
    expect(all.seen().lost).toBe(false);
    expect(all.seen().refused).toBe("");
  });
});

describe("where the server's address comes from", () => {
  it("is the launch parameter, and it is kept for the next run", () => {
    const all = made(LAUNCHED);
    all.host.start();
    expect(all.seen().server).toBe("https://streams.example");
    expect(all.store.get(SERVER_KEY)).toBe("https://streams.example");
  });

  it("is the kept one when this launch carried none", () => {
    const all = made({}, "https://kept.example");
    all.host.start();
    expect(all.seen().server).toBe("https://kept.example");
  });

  it("falls back to the bound build address when neither launch nor kept carried one", () => {
    const all = made({}, null, "https://bound.example/");
    all.host.start();
    expect(all.seen().server).toBe("https://bound.example");
    expect(all.network.paths()).toContain("https://bound.example/v1/hello");
    all.network.answer("/v1/hello", 200, OPEN_HELLO);
    expect(all.network.paths()).toContain("https://bound.example/v1/screens/home");
  });

  it("lets launch and kept addresses outrank the bound build address", () => {
    const keptWins = made({}, "https://kept.example", "https://bound.example");
    keptWins.host.start();
    expect(keptWins.seen().server).toBe("https://kept.example");

    const launchWins = made(LAUNCHED, "https://kept.example", "https://bound.example");
    launchWins.host.start();
    expect(launchWins.seen().server).toBe("https://streams.example");
  });

  it("asks /v1/hello and /v1/strings first, then enters home directly with no Door when accounts are off", () => {
    const all = made(LAUNCHED);
    all.host.start();
    expect(all.seen().route).toEqual({ target: "wait" });
    expect(all.network.paths()).toContain("https://streams.example/v1/strings/en");
    expect(all.network.paths()).toContain("https://streams.example/v1/hello");
    expect(all.network.paths()).not.toContain("https://streams.example/v1/screens/home");

    all.network.answer("/v1/hello", 200, OPEN_HELLO);
    const asked = all.network.paths();
    expect(all.seen().route).toEqual({ target: "home" });
    expect(asked).toContain("https://streams.example/v1/nav");
    expect(asked).toContain("https://streams.example/v1/screens/home");
  });

  it("asks in the language the launch named", () => {
    const all = made({ ...LAUNCHED, [LANGUAGE_PARAMETER]: "ar" });
    all.host.start();
    expect(all.network.paths()).toContain("https://streams.example/v1/strings/ar");
  });

  it("holds wait until /v1/hello answers, opens Door (start) when accounts are on, and skips Door when accounts are off", () => {
    const closed = made(LAUNCHED);
    closed.host.start();
    expect(closed.seen().route).toEqual({ target: "wait" });
    closed.network.answer("/v1/hello", 200, HELLO);
    expect(closed.seen().route).toEqual({ target: "start" });
    expect(closed.network.paths()).not.toContain("https://streams.example/v1/screens/home");

    const open = made(LAUNCHED);
    open.host.start();
    expect(open.seen().route).toEqual({ target: "wait" });
    open.network.answer("/v1/hello", 200, OPEN_HELLO);
    expect(open.seen().route).toEqual({ target: "home" });
  });
});

describe("an address this app will not take", () => {
  it("is refused rather than used, and is said rather than swallowed", () => {
    const all = made({ [SERVER_PARAMETER]: "http://streams.example" });
    all.host.start();
    expect(all.seen().server).toBe("");
    expect(all.seen().refused).toBe("http://streams.example");
    expect(all.network.asked).toHaveLength(0);
  });

  it("but plain http to the viewer's own network is taken, and marked", () => {
    const all = made({ [SERVER_PARAMETER]: "http://192.168.1.4:8080" });
    all.host.start();
    expect(all.seen().server).toBe("http://192.168.1.4:8080");
    expect(all.seen().serverPlain).toBe(true);
  });

  it("does not take the old server's menu after being re-pointed at another one", () => {
    // The menu belongs to a server, not to a page, so it survives every move between pages - and
    // that is exactly why it has to be thrown away when the server changes underneath it. Tabs
    // from the old server lead nowhere on the new one.
    const all = startedOpen(made(LAUNCHED));
    all.launch.set({ [SERVER_PARAMETER]: "https://other.example" });
    startedOpen(all);
    expect(all.seen().nav).toHaveLength(0);
    all.network.answer("https://streams.example/v1/nav", 200, NAV);
    expect(all.seen().nav).toHaveLength(0);
    all.network.answer("https://other.example/v1/nav", 200, NAV);
    expect(all.seen().nav).toHaveLength(2);
  });

  it("and a good address afterwards clears the refusal", () => {
    const all = made({ [SERVER_PARAMETER]: "http://streams.example" });
    all.host.start();
    all.launch.set({ [SERVER_PARAMETER]: "https://streams.example" });
    all.host.retry();
    expect(all.seen().refused).toBe("");
    expect(all.seen().serverPlain).toBe(false);
  });
});

describe("what fills Seen", () => {
  it("is the answer, parsed into the field the page draws from", () => {
    const all = running();
    expect(all.seen().nav).toHaveLength(2);
    expect(all.seen().screen?.name).toBe("home");
    expect(all.seen().screen?.sections).toHaveLength(2);
  });

  it("and nothing while the answer is still coming", () => {
    const all = made(LAUNCHED);
    all.host.start();
    expect(all.seen().screen).toBeNull();
    expect(all.seen().reading).toBe(true);
  });

  it("stops reading once the page it is on has what it needs", () => {
    const all = running();
    expect(all.seen().reading).toBe(false);
  });

  it("asks for the title's own page when a title is opened", () => {
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    expect(all.network.paths()).toContain("https://streams.example/v1/titles/movie/1001");
    all.network.answer("/v1/titles/movie/1001", 200, FILM);
    expect(all.seen().detail).toBeDefined();
    expect(all.seen().detail?.title).toBe("movie:1001");
  });
});

describe("a page draws only the data whose answer was for the state it is on", () => {
  it("so the last page's rows are gone the instant the viewer leaves it", () => {
    // The half of `tv/title/Episodes.kt:153-168` that a late-answer guard alone does not cover:
    // what a viewer actually saw was the previous page's data DURING the read, not after it.
    const all = running();
    expect(all.seen().screen).toBeDefined();
    all.host.go(ADDRESS.MY_LIST);
    expect(all.seen().screen).toBeNull();
    expect(all.seen().reading).toBe(true);
  });

  it("and the last title's details are gone the instant another title is opened", () => {
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    all.network.answer("/v1/titles/movie/1001", 200, FILM);
    expect(all.seen().detail?.title).toBe("movie:1001");
    all.host.go(ADDRESS.TITLE + "tv-1001");
    expect(all.seen().detail).toBeNull();
  });

  it("drops an answer that arrives for a page the viewer has already left", () => {
    // This is `cardsOf(arrived, season)` at the host: the answer is for a state that has moved on,
    // so it is not drawn, however good it is.
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    all.host.go(ADDRESS.TITLE + "tv-1001");
    all.network.answer("/v1/titles/movie/1001", 200, FILM);
    expect(all.seen().detail).toBeNull();
  });

  it("and takes the one that was for the page it is on, however late the other was", () => {
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    all.host.go(ADDRESS.TITLE + "tv-1001");
    all.network.answer("/v1/titles/tv/1001", 200, SERIES);
    all.network.answer("/v1/titles/movie/1001", 200, FILM);
    expect(all.seen().detail?.title).toBe("tv:1001");
  });

  it("does not stop reading because a page it has left finally answered", () => {
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    all.host.go(ADDRESS.TITLE + "tv-1001");
    all.network.answer("/v1/titles/movie/1001", 200, FILM);
    expect(all.seen().reading).toBe(true);
  });
});

describe("when the server cannot be reached", () => {
  it("says so at once when the read fails, which is what a wrong address looks like", () => {
    const all = startedOpen(made(LAUNCHED));
    all.network.nothing("/v1/screens/home");
    expect(all.seen().lost).toBe(true);
  });

  it("says so when the server answers with an error", () => {
    const all = startedOpen(made(LAUNCHED));
    all.network.answer("/v1/screens/home", 500, "");
    expect(all.seen().lost).toBe(true);
  });

  it("says so when the server takes the connection and never answers", () => {
    const all = made(LAUNCHED);
    all.host.start();
    expect(all.seen().lost).toBe(false);
    all.clock.pass();
    expect(all.seen().lost).toBe(true);
  });

  it("waits the television's own wait before it says so", () => {
    const opening = readFileSync(
      join(ROOT, "apps", "android", "surfaces", "tv", "src", "main", "kotlin", "streams", "tv", "app", "Opening.kt"),
      "utf8",
    );
    const found = /val WAIT_AT_MOST = ([0-9.]+)f/.exec(opening);
    expect(found).toBeDefined();
    const seconds = Number(found?.[1] ?? 0);
    expect(seconds).toBeGreaterThan(0);

    const all = made(LAUNCHED);
    all.host.start();
    const waits = all.clock.waiting.map((one) => one.ms);
    expect(waits).toEqual([2 * seconds * 1000]);
    expect(LOST_MS).toBe(2 * seconds * 1000);
  });

  it("does not say so when the answer arrived first", () => {
    const all = running();
    all.clock.pass();
    expect(all.seen().lost).toBe(false);
  });

  it("does not let a wait belonging to a page already left say it", () => {
    const all = startedOpen(made(LAUNCHED));
    all.host.go(ADDRESS.MY_LIST);
    all.network.answer("/v1/screens/my-list", 200, fixture("Screen.my_list.json"));
    all.clock.pass();
    expect(all.seen().lost).toBe(false);
  });

  it("and does not hand one page's patience to the page that followed it", () => {
    const network = new FakeNetwork();
    const clock = new UnstoppableClock();
    const host = new Host({
      network,
      store: new FakeStore(),
      clock,
      player: new NoPlayer(),
      launch: new FakeLaunch(LAUNCHED),
    });
    host.start();
    network.answer("/v1/hello", 200, OPEN_HELLO);
    host.go(ADDRESS.MY_LIST);
    clock.passOne();
    expect(host.seen().reading).toBe(true);
    expect(host.seen().lost).toBe(false);
  });

  it("not even when the page it left has long since answered", () => {
    const network = new FakeNetwork();
    const clock = new UnstoppableClock();
    const host = new Host({
      network,
      store: new FakeStore(),
      clock,
      player: new NoPlayer(),
      launch: new FakeLaunch(LAUNCHED),
    });
    host.start();
    network.answer("/v1/hello", 200, OPEN_HELLO);
    host.go(ADDRESS.MY_LIST);
    network.answer("/v1/screens/my-list", 200, fixture("Screen.my_list.json"));
    clock.pass();
    expect(host.seen().lost).toBe(false);
    expect(host.seen().screen?.name).toBe("my-list");
  });

  it("is not lost any more once it is asked again and answers", () => {
    const all = startedOpen(made(LAUNCHED));
    all.network.nothing("/v1/screens/home");
    expect(all.seen().lost).toBe(true);
    all.host.retry();
    all.network.answer("/v1/hello", 200, OPEN_HELLO);
    all.network.answer("/v1/screens/home", 200, HOME);
    expect(all.seen().lost).toBe(false);
    expect(all.seen().screen?.name).toBe("home");
  });

  it("retries a bound server when lost and recovers once it answers", () => {
    const all = startedOpen(made({}, null, "https://bound.example"));
    all.network.nothing("/v1/screens/home");
    expect(all.seen().lost).toBe(true);
    all.host.retry();
    all.network.answer("/v1/hello", 200, OPEN_HELLO);
    all.network.answer("/v1/screens/home", 200, HOME);
    expect(all.seen().lost).toBe(false);
    expect(all.seen().screen?.name).toBe("home");
  });

  it("treats an answer it cannot read as an answer it has not got", () => {
    const all = startedOpen(made(LAUNCHED));
    all.network.answer("/v1/screens/home", 200, "{not json");
    expect(all.seen().lost).toBe(true);
    expect(all.seen().screen).toBeNull();
  });

  it("answers a screen's own read with a status of nothing when there is no server", () => {
    const all = made();
    all.host.start();
    let got = -1;
    all.host.ask("/v1/nav", (status) => {
      got = status;
    });
    expect(got).toBe(0);
    expect(all.network.asked).toHaveLength(0);
  });
});

describe("a page the server answers no to", () => {
  const TITLE = "/v1/titles/tv/101";
  const refused = (code: string) => JSON.stringify({ build: "b1", code, label: `error.${code}` });

  function atTitle(status: number, body: string): Made {
    const all = running();
    all.host.go("/title/tv-101");
    expect(all.network.answer(TITLE, status, body)).toBe(true);
    return all;
  }

  it("is not found when the title is not there, and says nothing about the connection", () => {
    for (const body of ["", refused("not_found"), refused("no_longer_available")]) {
      const all = atTitle(404, body);
      expect(all.seen().route?.target).toBe("not_found");
      expect(all.seen().lost).toBe(false);
      expect(all.seen().reading).toBe(false);
    }
    expect(atTitle(410, refused("no_longer_available")).seen().route?.target).toBe("not_found");
  });

  it("goes to the profiles when one has to be chosen, and home when this one may not open it", () => {
    expect(atTitle(403, refused("profile_required")).seen().route?.target).toBe("profiles");
    expect(atTitle(403, refused("refused")).seen().route?.target).toBe("home");
  });

  it("is still a lost connection when the server failed", () => {
    const all = atTitle(500, "");
    expect(all.seen().lost).toBe(true);
    expect(all.seen().route?.target).toBe("title");
  });
});

describe("the words of the interface", () => {
  it("arrive by key, with the language and its direction", () => {
    const all = made({ ...LAUNCHED, [LANGUAGE_PARAMETER]: "ar" });
    all.host.start();
    all.network.answer("/v1/strings/ar", 200, ARABIC);
    expect(all.seen().language).toBe("ar");
    expect(all.seen().rtl).toBe(true);
    expect(all.seen().words["common.play"]).toBeDefined();
  });

  it("fall back to English for a language this server has not got", () => {
    const all = made({ ...LAUNCHED, [LANGUAGE_PARAMETER]: "cy" });
    all.host.start();
    all.network.answer("/v1/strings/cy", 404, "");
    expect(all.network.paths()).toContain("https://streams.example/v1/strings/en");
    all.network.answer("/v1/strings/en", 200, ENGLISH);
    expect(all.seen().language).toBe("en");
    expect(all.seen().rtl).toBe(false);
  });

  it("do not fall back for ever when English is the one that failed", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/strings/en", 500, "");
    const asked = all.network.paths().filter((one) => one.indexOf("/v1/strings/") >= 0);
    expect(asked).toHaveLength(1);
  });

  it("are not drawn half way when the answer is not readable", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/strings/en", 200, "{not json");
    expect(all.seen().words).toEqual({});
  });
});

describe("where the viewer has been", () => {
  it("is walked out along by Back", () => {
    const all = running();
    all.host.go(ADDRESS.TITLE + "movie-1001");
    all.host.back();
    expect(all.seen().route).toEqual({ target: "home" });
  });

  it("passes over a page that was swapped in, which is what swap is for", () => {
    const all = running();
    all.host.go(ADDRESS.MY_LIST);
    all.host.swap(ADDRESS.NEW);
    all.host.back();
    expect(all.seen().route).toEqual({ target: "home" });
  });

  it("ends at the home page rather than nowhere", () => {
    const all = running();
    all.host.back();
    expect(all.seen().route).toEqual({ target: "home" });
  });
});

describe("every call the host makes", () => {
  it("asks for protobuf and says which wire version and which kind of client it is", () => {
    const all = running();
    const first = all.network.asked[0];
    expect(first?.call.method).toBe("GET");
    expect(first?.call.headers["accept"]).toBe("application/x-protobuf");
    expect(first?.call.headers["api-version"]).toBe(WIRE_VERSION);
    expect(first?.call.headers["client-class"]).toBe("tv");
    expect(first?.call.body).toBe(null);
    // A read has no body and so no content type: it would say something that is not there.
    expect(first?.call.headers["content-type"]).toBe(undefined);
  });
});

describe("a change the viewer made", () => {
  it("is posted as a CommandOp envelope batch with op_id and age_ms", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "list", in_list: true, title: "movie:1001" } });
    const sent = all.network.asked[all.network.asked.length - 1];
    expect(sent?.call.method).toBe("POST");
    expect(sent?.call.url).toBe("https://streams.example/v1/commands");
    const batch = fromBinary(CommandBatchSchema, sent?.call.body ?? new Uint8Array(0));
    expect(batch.ops).toHaveLength(1);
    const op = batch.ops[0];
    expect(op?.opId).toBe("rk-1-1");
    expect(op?.command?.command.case).toBe("list");
    expect(sent?.call.headers["content-type"]).toBe("application/x-protobuf");
    expect(sent?.call.headers["accept"]).toBe("application/x-protobuf");
    // Without these the server refuses the call. A real server said so on 2026-12-05.
    expect(sent?.call.headers["api-version"]).toBe(WIRE_VERSION);
    expect(sent?.call.headers["client-class"]).toBe("tv");
  });

  it("carries a changed setting to the server as its key and its value", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "setting", key: "subtitle_language", value: "" } });
    const sent = all.network.asked[all.network.asked.length - 1];
    expect(sent?.call.url).toBe("https://streams.example/v1/commands");
    const op = fromBinary(CommandBatchSchema, sent?.call.body ?? new Uint8Array(0)).ops[0];
    expect(op?.command?.command.case).toBe("setting");
    if (op?.command?.command.case === "setting") {
      expect(op.command.command.value.value).toBe("");
      expect(op.command.command.value.key).toBe(4);
    }
  });

  it("retries a failed command delivery with updated age_ms and preserves position metadata", () => {
    const all = running();
    all.host.act({
      action: "command",
      command: {
        command: "position",
        title: "tv:7",
        episode: { season: 1, episode: 2 },
        position_s: 120,
        duration_s: 1800,
        watch_session_id: "ws-roku-1",
        intent: "restart",
        base_version: 3,
      },
    });
    expect(all.network.nothing("/v1/commands")).toBe(true);
    all.clock.pass();
    const retry = all.network.asked[all.network.asked.length - 1];
    const batch = fromBinary(CommandBatchSchema, retry?.call.body ?? new Uint8Array(0));
    expect(batch.ops).toHaveLength(1);
    const op = batch.ops[0];
    expect(op?.opId).toBe("rk-1-1");
    expect(Number(op?.ageMs)).toBe(1000);
    expect(op?.command?.command.case).toBe("position");
    if (op?.command?.command.case === "position") {
      expect(op.command.command.value.positionS).toBe(120);
      expect(op.command.command.value.durationS).toBe(1800);
      expect(op.command.command.value.watchSessionId).toBe("ws-roku-1");
      expect(Number(op.command.command.value.baseVersion)).toBe(3);
    }
  });

  /** Refuse the change now in flight, as often as the host asks. */
  function refuseAll(all: ReturnType<typeof running>, status: number): void {
    for (let i = 0; i < 3; i += 1) {
      if (!(status === 0 ? all.network.nothing("/v1/commands") : all.network.answer("/v1/commands", status, ""))) return;
      all.clock.pass();
    }
  }
  const words = (): Record<string, string> => (JSON.parse(ENGLISH) as { texts: Record<string, string> }).texts;

  it("is said when the server did not take it, with what stood before", () => {
    const said: [number, string][] = [
      [0, "error.no_server"],
      [400, "error.try_again"],
      [429, "error.rate_limited"],
    ];
    for (const [status, key] of said) {
      const all = running();
      expect(all.seen().unsaved).toBe(null);
      all.host.act({ action: "command", command: { command: "list", in_list: true, title: "movie:1001" } });
      expect(all.seen().unsaved).toBe(null);
      refuseAll(all, status);
      expect(all.seen().unsaved).toEqual({
        command: { command: "list", in_list: true, title: "movie:1001" },
        was: false,
        why: words()[key] ?? "",
      });
    }
  });

  it("goes back to the last value the server took, not to the one the page opened with", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "rate", rating: "up", title: "movie:1001" } });
    all.network.answer("/v1/commands", 200, "");
    all.host.act({ action: "command", command: { command: "rate", rating: "down", title: "movie:1001" } });
    refuseAll(all, 400);
    expect(all.seen().unsaved?.was).toBe("up");
  });

  it("puts a reminder back to what the title said", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "remind", on: true, title: "movie:1001" } });
    refuseAll(all, 400);
    expect(all.seen().unsaved?.was).toBe(false);
    all.host.act({ action: "command", command: { command: "remind", on: true, title: "movie:1001" } });
    all.network.answer("/v1/commands", 200, "");
    all.host.act({ action: "command", command: { command: "remind", on: false, title: "movie:1001" } });
    refuseAll(all, 400);
    expect(all.seen().unsaved?.was).toBe(true);
  });

  it("carries the setting the server last took", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "setting", key: "autoplay_next", value: "false" } });
    all.network.answer("/v1/commands", 200, "");
    all.host.act({ action: "command", command: { command: "setting", key: "autoplay_next", value: "true" } });
    refuseAll(all, 400);
    expect(all.seen().unsaved?.was).toBe("false");
  });

  it("is not called refused when the viewer has changed it again since", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "list", in_list: true, title: "movie:1001" } });
    all.host.act({ action: "command", command: { command: "list", in_list: false, title: "movie:1001" } });
    all.network.answer("/v1/commands", 400, "");
    expect(all.seen().unsaved).toBe(null);
    all.network.answer("/v1/commands", 200, "");
    expect(all.seen().unsaved).toBe(null);
  });

  it("is said once: the next change and the next page start clean", () => {
    const all = running();
    all.host.act({ action: "command", command: { command: "clear_history" } });
    refuseAll(all, 400);
    expect(all.seen().unsaved?.command.command).toBe("clear_history");
    all.host.act({ action: "command", command: { command: "list", in_list: true, title: "movie:1001" } });
    expect(all.seen().unsaved).toBe(null);
    refuseAll(all, 400);
    all.host.go(ADDRESS.SETTINGS);
    expect(all.seen().unsaved).toBe(null);
  });

  it("says nothing about the place in a film, which nobody asked to save", () => {
    const all = running();
    all.host.act({
      action: "command",
      command: { command: "position", title: "movie:1001", position_s: 1, duration_s: 9, watch_session_id: "w" },
    });
    refuseAll(all, 0);
    expect(all.seen().unsaved).toBe(null);
  });

  it("names an action this host cannot carry out rather than dropping it", () => {
    const all = running();
    const before = all.network.asked.length;
    all.host.act({ action: "unknown_future_action" } as unknown as Action);
    expect(all.host.refusedActions).toContain("unknown_future_action");
    expect(all.network.asked).toHaveLength(before);
  });
});

describe("auth, single-flight 401 refresh, visitor 401 safety, playback failover, speed, and sidecar subtitles", () => {
  it("completes device-code sign-in, enters a PIN profile, refreshes once on concurrent 401s, and signs out cleanly", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/strings/en", 200, ENGLISH);
    all.network.answer("/v1/hello", 200, HELLO);
    expect(all.seen().route).toEqual({ target: "start" });

    all.host.go(ADDRESS.SIGN_IN);
    expect(all.seen().route).toEqual({ target: "sign_in" });
    all.host.act({ action: "device_sign_in", device_name: "Roku TV" });
    all.network.answer("/v1/auth/device/code", 200, fixture("DeviceCode.basic.json"));
    expect(all.seen().device?.state).toBe("waiting");
    expect(all.seen().device?.user_code).toBeDefined();

    // Advance device poll timer -> pending first, then signed_in
    all.clock.pass();
    all.network.answer("/v1/auth/device/token", 200, fixture("DeviceTokenAnswer.pending.json"));
    all.clock.pass();
    all.network.answer(
      "/v1/auth/device/token",
      200,
      fixture("DeviceTokenAnswer.signed_in.json"),
    );
    expect(all.store.get(ACCESS_TOKEN_KEY)).toBeDefined();

    // Two profiles returned -> lands on Gate (`profiles`)
    all.network.answer(
      "/v1/profiles",
      200,
      JSON.stringify({ profiles: [MAIN_PROFILE, KIDS_PROFILE] }),
    );
    expect(all.seen().route).toEqual({ target: "profiles" });
    expect(all.seen().profiles).toHaveLength(2);

    // Enter MAIN_PROFILE -> navigates to Home
    all.host.act({ action: "enter_profile", profile: MAIN_PROFILE.id });
    all.network.answer(
      `/v1/profiles/${MAIN_PROFILE.id}/enter`,
      200,
      fixture("ProfileEntered.main.json"),
    );
    expect(all.seen().active).toBe(MAIN_PROFILE.id);
    expect(all.seen().route).toEqual({ target: "home" });

    // Single-flight 401 token refresh across two concurrent requests
    let navStatus = 0;
    let homeStatus = 0;
    all.host.ask("/v1/nav", (st) => {
      navStatus = st;
    });
    all.host.ask("/v1/screens/home", (st) => {
      homeStatus = st;
    });
    // Fail every pending `/v1/nav` and `/v1/screens/home` with 401 until refresh triggers
    while (all.network.answer("/v1/nav", 401, "")) {
      // drain initial + our explicit ask
    }
    while (all.network.answer("/v1/screens/home", 401, "")) {
      // drain initial + our explicit ask
    }
    const refreshCalls = all.network.paths().filter((p) => p.endsWith("/v1/auth/refresh"));
    expect(refreshCalls).toHaveLength(1);

    const refreshedSignedIn = {
      ...(JSON.parse(fixture("SignedIn.basic.json")) as Record<string, unknown>),
      access_token: "fresh-access",
      refresh_token: "fresh-refresh",
    };
    all.network.answer("/v1/auth/refresh", 200, JSON.stringify(refreshedSignedIn));
    expect(all.store.get(ACCESS_TOKEN_KEY)).toBe("fresh-access");
    expect(all.store.get(REFRESH_TOKEN_KEY)).toBe("fresh-refresh");

    while (all.network.answer("/v1/nav", 200, NAV)) {
      // answer retried nav calls
    }
    while (all.network.answer("/v1/screens/home", 200, HOME)) {
      // answer retried home calls
    }
    expect(navStatus).toBe(200);
    expect(homeStatus).toBe(200);

    // Sign out posts `/v1/auth/signout`, clears tokens, and returns to Door (`start`)
    all.host.act({ action: "sign_out", everywhere: false });
    expect(all.network.paths()).toContain("https://streams.example/v1/auth/signout");
    expect(all.store.get(ACCESS_TOKEN_KEY)).toBeNull();
    expect(all.seen().active).toBeNull();
    expect(all.seen().route).toEqual({ target: "start" });
  });

  it("drives visitor playback on accounts-off servers, preserves playback rate across failover, cycles sidecar subtitles, and ignores visitor 401 telemetry", () => {
    const network = new FakeNetwork();
    const store = new FakeStore();
    const clock = new FakeClock();
    const player = new VideoBridgePlayer();
    const launch = new FakeLaunch(LAUNCHED);
    const host = new Host({ network, store, clock, player, launch });

    host.start();
    network.answer("/v1/strings/en", 200, ENGLISH);
    network.answer("/v1/hello", 200, OPEN_HELLO);
    expect(host.seen().accountsRequired).toBe(false);
    expect(host.seen().route).toEqual({ target: "home" });

    // Start watching a film as a signed-out visitor
    host.go("/watch/movie/1001");
    expect(host.seen().route).toEqual({ target: "watch", title: "movie:1001" });

    // Answer sidecar subtitle discovery + play session (derived from PlayAnswer.basic.json) with 2 same-host attempts + `more: true`
    network.answer("/v1/subtitles?title=movie%3A1001", 200, fixture("SubtitleList.basic.json"));
    const basePlay = JSON.parse(fixture("PlayAnswer.basic.json")) as Record<string, unknown>;
    const playAnswer = {
      ...basePlay,
      play_id: "play-rk-1",
      start_at_ms: 15_000,
      dropped: 0,
      more: true,
      subtitle_default: "en",
      attempts: [
        {
          id: "att-1",
          url: "https://cdn1.example/master.m3u8",
          kind: "hls",
          group: "g1",
          headers: {},
          verified: true,
        },
        {
          id: "att-2",
          url: "https://cdn1.example/mirror.m3u8",
          kind: "hls",
          group: "g2",
          headers: {},
          verified: true,
        },
      ],
    };
    network.answer("/v1/play", 200, JSON.stringify(playAnswer));
    expect(host.seen().activeAttempt?.id).toBe("att-1");
    expect(host.seen().play?.active_subtitle_file).toBe("f1");

    // Sidecar cues fetched for `f1`
    network.answer("/v1/subtitles/f1", 200, fixture("SubtitleBody.basic.json"));
    expect(host.seen().cues.length).toBeGreaterThan(0);

    // Set playback speed to 1.5x (`150%`)
    host.act({ action: "set_rate", percent: 150 });
    expect(host.seen().play?.rate_percent).toBe(150);

    // Fail `att-1` -> skips `att-2` (same host `cdn1.example`), fetches `/v1/play/play-rk-1/more`, and preserves 150% rate!
    player.report(player.currentGeneration(), { kind: "error", class: "network" });
    // Telemetry `/events` returning 401 for visitor does NOT stop playback or redirect to SignIn (`96fbcb2a`)
    network.answer("/v1/play/play-rk-1/events", 401, "");
    expect(host.seen().route?.target).toBe("watch");

    network.answer(
      "/v1/play/play-rk-1/more",
      200,
      JSON.stringify({
        more: false,
        attempts: [
          {
            id: "att-3",
            url: "https://cdn2.example/master.m3u8",
            kind: "hls",
            group: "g3",
            headers: {},
            verified: true,
          },
        ],
      }),
    );
    expect(host.seen().activeAttempt?.id).toBe("att-3");
    expect(host.seen().play?.rate_percent).toBe(150);
    const tailCmd = player.commands[player.commands.length - 1];
    expect(tailCmd).toEqual({ op: "rate", percent: 150 });

    // Cycle sidecar subtitle file (`f1` -> `f2`)
    host.act({ action: "next_subtitle_file" });
    expect(host.seen().play?.active_subtitle_file).toBe("f2");
    network.answer("/v1/subtitles/f2", 200, fixture("SubtitleBody.basic.json"));
    expect(host.seen().cues.length).toBeGreaterThan(0);

    // Visitor `/v1/commands` returning 401 on accounts-off does NOT stop playback or redirect to SignIn (`96fbcb2a`)
    host.act({
      action: "command",
      command: { command: "list", title: "movie:1001", in_list: true },
    });
    expect(network.answer("/v1/commands", 401, "")).toBe(true);
    expect(host.seen().route?.target).toBe("watch");
    expect(host.seen().play?.attempt).toBe("att-3");
  });
});

describe("Play on a series that names no episode", () => {
  const SERVER = "https://streams.example";
  const PLAY = `${SERVER}/v1/play`;
  const SUBTITLES = `${SERVER}/v1/subtitles?title=tv%3A1001`;
  const CHOSEN = JSON.parse(fixture("PlayAnswer.chosen_episode.json")) as Record<string, unknown>;

  /** An episode as it went over the wire, or null where none was named. */
  type Named = { season: number; episode: number } | null;
  const named = (on: { season?: number; episode?: number } | undefined): Named =>
    on === undefined ? null : { season: on.season ?? -1, episode: on.episode ?? -1 };

  /** A member on Home who pressed Play on the series. */
  function pressed(): Made & { player: VideoBridgePlayer; plays: () => Named[]; saved: () => Named[] } {
    const network = new FakeNetwork();
    const store = new FakeStore();
    store.put(ACCESS_TOKEN_KEY, "a member's");
    const clock = new FakeClock();
    const launch = new FakeLaunch(LAUNCHED);
    const player = new VideoBridgePlayer();
    const host = new Host({ network, store, clock, player, launch });
    host.start();
    network.answer("/v1/hello", 200, OPEN_HELLO);
    host.setProfile([MAIN_PROFILE], MAIN_PROFILE.id);
    host.go("/watch/tv/1001");
    const sent = (url: string) => network.asked.filter((one) => one.call.url === url);
    return {
      host, network, store, clock, launch, player,
      seen: () => host.seen(),
      plays: () => sent(PLAY).map((one) => named(fromBinary(PlayRequestSchema, one.call.body!).episode)),
      saved: () => {
        const out: Named[] = [];
        for (const one of sent(`${SERVER}/v1/commands`)) {
          for (const op of fromBinary(CommandBatchSchema, one.call.body!).ops) {
            const said = op.command?.command;
            if (said?.case === "position") out.push(named(said.value.episode));
          }
        }
        return out;
      },
    };
  }

  function played(at: ReturnType<typeof pressed>, answer: Record<string, unknown>): void {
    expect(at.network.answer("/v1/play", 200, JSON.stringify(answer))).toBe(true);
  }

  /** It plays as far as this and is paused, which saves its place. */
  function watched(at: ReturnType<typeof pressed>, positionMs: number): void {
    at.player.report(at.player.currentGeneration(), { kind: "first_frame" });
    at.player.report(at.player.currentGeneration(), { kind: "position", time_ms: positionMs, duration_ms: 3_000_000 });
    at.host.act({ action: "pause" });
  }

  it("never started: the first episode the answer names is the one shown, saved and given subtitles", () => {
    const at = pressed();
    expect(at.plays()).toEqual([null]);
    // Whose subtitles is not known before the answer.
    expect(at.network.paths().some((path) => path.startsWith(SUBTITLES))).toBe(false);

    played(at, { ...CHOSEN, start_at_ms: 0, episode: { season: 1, episode: 1 }, next_episode: { season: 1, episode: 2 } });
    expect(at.seen().play?.state).toBe("starting");
    expect(at.seen().play?.episode).toEqual({ season: 1, episode: 1 });
    expect(at.seen().play?.next_episode).toEqual({ season: 1, episode: 2 });
    expect(at.network.paths().filter((path) => path.startsWith(SUBTITLES))).toEqual([`${SUBTITLES}&episode=1:1`]);

    watched(at, 90_000);
    expect(at.saved()).toEqual([{ season: 1, episode: 1 }]);
    expect(at.plays()).toEqual([null]);
  });

  it("in progress: it goes on in the episode and at the place of the answer, and the picker opens there", () => {
    const at = pressed();
    at.network.answer("/v1/titles/tv/1001", 200, SERIES);
    played(at, CHOSEN);
    expect(at.seen().play?.episode).toEqual({ season: 1, episode: 9 });
    expect(at.seen().play?.next_episode).toEqual({ season: 2, episode: 1 });
    expect(at.seen().positionMs).toBe(61_000);
    expect(episodesOffered(at.seen().play, at.seen().detail)).toBe(true);

    watched(at, 120_000);
    expect(at.saved()).toEqual([{ season: 1, episode: 9 }]);
    at.player.report(at.player.currentGeneration(), { kind: "ended" });
    expect(at.seen().route).toEqual({ target: "watch", title: "tv:1001", episode: { season: 2, episode: 1 } });
  });

  it("keeps the episode of the answer when no source is ready yet, and when none plays", () => {
    const at = pressed();
    played(at, { ...CHOSEN, attempts: [], more: true });
    expect(at.seen().play?.state).toBe("resolving");
    expect(at.seen().play?.episode).toEqual({ season: 1, episode: 9 });
    at.network.answer("/v1/play/pl1/more", 200, JSON.stringify({ attempts: [], more: false }));
    expect(at.seen().play?.state).toBe("failed");
    expect(at.seen().play?.episode).toEqual({ season: 1, episode: 9 });
  });

  it("an episode asked for by name asks for its subtitles at once, and once", () => {
    const at = pressed();
    at.host.go("/watch/tv/1001/1/2");
    expect(at.network.paths()).toContain(`${SUBTITLES}&episode=1:2`);
    at.network.answer("/v1/play", 200, JSON.stringify(CHOSEN));
    played(at, { ...CHOSEN, episode: { season: 1, episode: 2 } });
    expect(at.network.paths().filter((path) => path.startsWith(SUBTITLES))).toHaveLength(1);
  });

  it("an answer that names no episode plays, but nothing is said or saved of an episode nobody knows", () => {
    const at = pressed();
    const { episode: _, ...unnamed } = CHOSEN;
    played(at, unnamed);
    expect(at.seen().play?.state).toBe("starting");
    expect(at.seen().play?.episode).toBe(undefined);
    expect(at.network.paths().some((path) => path.startsWith(SUBTITLES))).toBe(false);
    watched(at, 90_000);
    // A place in a series that names no episode would hide the real one.
    expect(at.saved()).toEqual([]);
  });

  describe("on an older server, which answers 400", () => {
    function refused(): ReturnType<typeof pressed> {
      const at = pressed();
      // Home asked for the title when Play was pressed: that answer is not the one waited for.
      at.network.answer("/v1/titles/tv/1001", 200, SERIES);
      expect(at.network.answer("/v1/play", 400, "")).toBe(true);
      expect(at.seen().play?.state).toBe("resolving");
      return at;
    }

    it("goes on where the title page says the viewer is", () => {
      const at = refused();
      const held = JSON.parse(SERIES) as Record<string, unknown>;
      const resume = { episode: { season: 1, episode: 2 }, position_s: 60 };
      expect(at.network.answer("/v1/titles/tv/1001", 200, JSON.stringify({ ...held, resume }))).toBe(true);
      expect(at.plays()).toEqual([null, { season: 1, episode: 2 }]);
      expect(at.seen().route).toEqual({ target: "watch", title: "tv:1001", episode: { season: 1, episode: 2 } });
    });

    it("else asks for the first season that is not the specials, and plays its first episode", () => {
      const at = refused();
      const held = JSON.parse(SERIES) as Record<string, unknown>;
      const seasons = [{ number: 0, episode_count: 3 }, { number: 2, episode_count: 5 }];
      at.network.answer("/v1/titles/tv/1001", 200, JSON.stringify({ ...held, seasons }));
      const season = JSON.parse(fixture("Season.basic.json")) as { episodes: Record<string, unknown>[] };
      const episodes = [{ ...season.episodes[0], number: 4 }, { ...season.episodes[0], number: 5 }];
      expect(at.network.answer("/v1/titles/tv/1001/seasons/2", 200, JSON.stringify({ ...season, number: 2, episodes }))).toBe(true);
      expect(at.seen().play?.episode).toEqual({ season: 2, episode: 4 });
      expect(at.seen().play?.state).toBe("resolving");
    });

    it("says it cannot play when the first season cannot be read or is empty, and makes up no episode", () => {
      const season = JSON.parse(fixture("Season.basic.json")) as Record<string, unknown>;
      const empty = JSON.stringify({ ...season, number: 2, episodes: [] });
      const texts = { "error.no_source": "no source", "error.try_again": "try again" };
      const words = JSON.stringify({ lang: "en", dir: "ltr", texts });
      const said = [[503, "", "try again"], [200, "no season", "try again"], [200, empty, "no source"]] as const;
      for (const [status, body, notice] of said) {
        const at = refused();
        expect(at.network.answer("/v1/strings/en", 200, words)).toBe(true);
        const held = JSON.parse(SERIES) as Record<string, unknown>;
        const seasons = [{ number: 2, episode_count: 5 }];
        at.network.answer("/v1/titles/tv/1001", 200, JSON.stringify({ ...held, seasons }));
        expect(at.network.answer("/v1/titles/tv/1001/seasons/2", status, body)).toBe(true);
        expect(at.seen().play?.state).toBe("failed");
        expect(at.seen().notice).toBe(notice);
        expect(at.plays()).toEqual([null]);
      }

      // A series that names no season has none to ask for.
      const none = refused();
      const held = JSON.parse(SERIES) as Record<string, unknown>;
      none.network.answer("/v1/titles/tv/1001", 200, JSON.stringify({ ...held, seasons: [] }));
      expect(none.seen().play?.state).toBe("failed");
      expect(none.plays()).toEqual([null]);
    });

    it("says it cannot play when the title cannot be read either, and never asks round in a circle", () => {
      const at = refused();
      at.network.answer("/v1/titles/tv/1001", 500, "");
      expect(at.seen().play?.state).toBe("failed");

      const again = refused();
      again.host.go("/watch/tv/1001/1/2");
      const before = again.network.asked.length;
      expect(again.network.answer("/v1/play", 400, "")).toBe(true);
      expect(again.seen().play?.state).toBe("failed");
      expect(again.network.asked.length).toBe(before);
    });

    it("starts nothing once the viewer has left", () => {
      const at = refused();
      at.host.go("/");
      at.network.answer("/v1/titles/tv/1001", 200, SERIES);
      expect(at.plays()).toHaveLength(1);
      expect(at.network.paths().some((path) => path.endsWith("/seasons/1"))).toBe(false);
    });
  });
});

describe("the screens are told when the state moves", () => {
  it("at once, and with the state as it is now", () => {
    const all = made(LAUNCHED);
    const saw: string[] = [];
    all.host.watch((seen) => saw.push(seen.server));
    expect(saw).toHaveLength(1);
    all.host.start();
    expect(saw[saw.length - 1]).toBe("https://streams.example");
  });
});

describe("hello, visitor access, and profile tiers", () => {
  it("fills brand, accountsRequired, and {brand} strings from /v1/hello regardless of arrival order", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/strings/en", 200, ENGLISH);
    expect(all.seen().words["home.welcome"]).toBe("Welcome to ");

    all.network.answer("/v1/hello", 200, HELLO);
    expect(all.seen().brand).toBe("Sample Video");
    expect(all.seen().accountsRequired).toBe(true);
    expect(all.seen().tier).toBeNull();
    expect(all.seen().words["home.welcome"]).toBe("Welcome to Sample Video");
  });

  it("applies visitor_tier and enters home when accounts_required is false", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.host.go(ADDRESS.START);
    const parsed = JSON.parse(HELLO) as Hello;
    const openHello: Hello = {
      ...parsed,
      features: { ...parsed.features, accounts_required: false, visitor_tier: "older_kids" },
    };
    all.network.answer("/v1/hello", 200, JSON.stringify(openHello));
    expect(all.seen().accountsRequired).toBe(false);
    expect(all.seen().tier).toBe("older_kids");
    expect(all.seen().route).toEqual({ target: "home" });
  });

  it("resolves active profile limits and clamps kids profiles", () => {
    const all = running();
    const parsedLimits = JSON.parse(LIMITS) as ProfileLimits;
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], KIDS_PROFILE.id, parsedLimits);
    expect(all.seen().tier).toBe("older_kids");
    expect(all.seen().limits?.blocked_titles).toEqual(["Sample Film"]);

    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], MAIN_PROFILE.id);
    expect(all.seen().tier).toBeNull();
    expect(all.network.paths()).toContain("https://streams.example/v1/profiles/p1/limits");
    all.network.answer("/v1/profiles/p1/limits", 200, LIMITS);
    expect(all.seen().tier).toBe("fifteen");
  });

  it("draws the profiles as they are after a change, and nobody is watching once theirs is gone", () => {
    const all = running();
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], KIDS_PROFILE.id);
    all.host.keepProfiles([MAIN_PROFILE, { ...KIDS_PROFILE, name: "Mia" }]);
    expect(all.seen().profiles.map((one) => one.name)).toEqual([MAIN_PROFILE.name, "Mia"]);
    expect(all.seen().active).toBe(KIDS_PROFILE.id);
    all.host.keepProfiles([MAIN_PROFILE]);
    expect(all.seen().active).toBeNull();
    expect(all.seen().profiles.length).toBe(1);
  });

  it("drops stale profile limits after switching profiles or re-pointing the server", () => {
    const all = running();
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], MAIN_PROFILE.id);
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], KIDS_PROFILE.id, JSON.parse(LIMITS) as ProfileLimits);
    all.network.answer("/v1/profiles/p1/limits", 200, JSON.stringify({ age_rating: "18", blocked_titles: [] }));
    expect(all.seen().tier).toBe("older_kids");

    all.launch.set({ [SERVER_PARAMETER]: "https://other.example" });
    all.host.start();
    expect(all.seen().brand).toBe("");
    expect(all.seen().accountsRequired).toBe(true);
    expect(all.seen().tier).toBeNull();
    expect(all.seen().limits).toBeNull();
  });

  it("calls a PIN wrong only when the server says it is", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    const texts = {
      "error.no_server": "no server",
      "error.pin_wrong": "wrong PIN",
      "error.rate_limited": "too many tries",
      "error.try_again": "busy",
    };
    all.network.answer("/v1/strings/en", 200, JSON.stringify({ lang: "en", dir: "ltr", texts }));
    const said: [number, keyof typeof texts][] = [
      [0, "error.no_server"],
      [403, "error.pin_wrong"],
      [429, "error.rate_limited"],
      [500, "error.try_again"],
    ];
    for (const [status, key] of said) {
      all.host.act({ action: "enter_profile", profile: MAIN_PROFILE.id, pin: "0000" });
      all.network.answer(`/v1/profiles/${MAIN_PROFILE.id}/enter`, status, "");
      expect(all.seen().notice).toBe(texts[key]);
    }
  });

  it("loads unread notification count on profile entry, clears it on sign-out, and skips /v1/screens/search", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    all.host.act({ action: "enter_profile", profile: MAIN_PROFILE.id });
    all.network.answer(
      `/v1/profiles/${MAIN_PROFILE.id}/enter`,
      200,
      fixture("ProfileEntered.main.json"),
    );
    expect(all.network.paths()).toContain("https://streams.example/v1/notifications/count");
    all.network.answer("/v1/notifications/count", 200, JSON.stringify({ unread: 4 }));
    expect(all.seen().unreadNotifications).toBe(4);

    // Search uses `/v1/search`, never `/v1/screens/search`
    all.host.go(ADDRESS.SEARCH);
    expect(all.seen().route).toEqual({ target: "screen", screen: "search" });
    expect(all.network.paths()).not.toContain("https://streams.example/v1/screens/search");
    expect(all.seen().reading).toBe(false);

    all.host.act({ action: "sign_out", everywhere: false });
    expect(all.seen().unreadNotifications).toBe(0);
  });

  it("never draws the menu of the profile that was left, however late it comes", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    const enter = (profile: Profile, fixtureName: string): void => {
      all.host.act({ action: "enter_profile", profile: profile.id });
      all.network.answer(`/v1/profiles/${profile.id}/enter`, 200, fixture(fixtureName));
    };
    enter(MAIN_PROFILE, "ProfileEntered.main.json");
    const before = all.network.paths().filter((path) => path.endsWith("/v1/nav")).length;
    enter(KIDS_PROFILE, "ProfileEntered.kids.json");
    // The network answers the oldest first, and these were asked for in the other profile.
    for (let n = 0; n < before; n += 1) all.network.answer("/v1/nav", 200, NAV);
    expect(all.seen().active).toBe(KIDS_PROFILE.id);
    expect(all.seen().nav).toHaveLength(0);
    all.network.answer("/v1/nav", 200, NAV);
    expect(all.seen().nav.length).toBeGreaterThan(0);
  });

  it("drops the menu with the page at the switch, and asks once for the next one", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    const enter = (profile: Profile, fixtureName: string): void => {
      all.host.act({ action: "enter_profile", profile: profile.id });
      all.network.answer(`/v1/profiles/${profile.id}/enter`, 200, fixture(fixtureName));
    };
    const menus = (): number => all.network.paths().filter((path) => path.endsWith("/v1/nav")).length;
    enter(MAIN_PROFILE, "ProfileEntered.main.json");
    while (all.network.answer("/v1/nav", 200, NAV)) { /* each one that waits */ }
    expect(all.seen().nav.length).toBeGreaterThan(0);
    const before = menus();
    enter(KIDS_PROFILE, "ProfileEntered.kids.json");
    expect(all.seen().nav).toHaveLength(0);
    expect(menus() - before).toBe(1);
    // One that is refused leaves no old menu, and the next page asks again.
    all.network.answer("/v1/nav", 500, "");
    expect(all.seen().nav).toHaveLength(0);
    all.host.go(ADDRESS.MY_LIST);
    expect(menus() - before).toBe(2);
    all.network.answer("/v1/nav", 200, NAV);
    expect(all.seen().nav.length).toBeGreaterThan(0);
  });

  it("names the profile a change was made in, also when it goes again with a new token", () => {
    const all = made(LAUNCHED);
    all.store.put(ACCESS_TOKEN_KEY, "old");
    all.store.put(REFRESH_TOKEN_KEY, "refresh");
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], MAIN_PROFILE.id);
    const sent = (): Record<string, string>[] =>
      all.network.asked.filter((one) => one.call.url.endsWith("/v1/commands")).map((one) => one.call.headers);
    all.host.act({ action: "command", command: { command: "list", title: "movie:7", in_list: true } });
    expect(sent()[0]?.["client-profile"]).toBe(MAIN_PROFILE.id);
    // Refused for its token, and the profile is another by the time the new one is here.
    all.network.answer("/v1/commands", 401, "");
    all.host.setProfile([MAIN_PROFILE, KIDS_PROFILE], KIDS_PROFILE.id);
    const renewed = JSON.parse(fixture("SignedIn.basic.json")) as Record<string, unknown>;
    all.network.answer("/v1/auth/refresh", 200, JSON.stringify({ ...renewed, access_token: "new" }));
    expect(sent()).toHaveLength(2);
    expect(sent()[1]?.["client-profile"]).toBe(MAIN_PROFILE.id);
    expect(sent()[1]?.["authorization"]).toBe("Bearer new");
    // The server has the session elsewhere: the change is not tried for who is here now.
    all.network.answer("/v1/commands", 409, "");
    all.clock.pass();
    expect(sent()).toHaveLength(2);
  });

  it("says a change was not taken when the server has the session in another profile", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    all.host.setProfile([MAIN_PROFILE], MAIN_PROFILE.id);
    const command = { command: "list" as const, title: "movie:7" as const, in_list: true };
    all.host.act({ action: "command", command });
    all.network.answer("/v1/commands", 409, "");
    all.clock.pass();
    expect(all.network.paths().filter((path) => path.endsWith("/v1/commands"))).toHaveLength(1);
    expect(all.seen().unsaved?.command).toEqual(command);
  });

  it("loads unread notification count whenever setProfile selects an active profile", () => {
    const all = made(LAUNCHED);
    all.host.start();
    all.network.answer("/v1/hello", 200, HELLO);
    all.host.setProfile([MAIN_PROFILE], MAIN_PROFILE.id);
    expect(all.network.paths()).toContain("https://streams.example/v1/notifications/count");
    all.network.answer("/v1/notifications/count", 200, JSON.stringify({ unread: 3 }));
    expect(all.seen().unreadNotifications).toBe(3);
  });
});
