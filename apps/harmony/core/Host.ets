// Steps the core and performs what it asks, through the ports. It holds no rules and no screens.
//
// A line by line port of apps/android/core/src/main/kotlin/streams/core/Host.kt, which is the
// written and shipped version of this host. When that file changes, this one is diffed against it;
// nothing here is a second opinion about what a host does.
//
// Two things the Android host takes from its platform are handed in here instead, because the
// HarmonyOS call for each is unverified: monotonic time and a random seed. See [Machine] and
// OPEN QUESTION Q3.
//
// NOT COMPILED, NOT RUN, NOT TESTED. No HarmonyOS SDK or device was available.
//
// OPEN QUESTION Q2 is answered below, and the shape of this file did change because of it: every
// contract literal this host used to write, and every typed read of a body, now goes through
// `../contract/effects.ts` and `../contract/read.ts`, which are TypeScript and may say things ArkTS
// cannot.
import { ABI_VERSION } from '../contract/contract';
import {
  Action,
  CoreOut,
  DeviceClass,
  DriverEvent,
  Effect,
  Event,
  Form,
  Nav,
  NotificationCount,
  Profile,
  Screen,
  Strings,
  TitleDetail,
  TransferState,
} from '../contract/contract';
import { abi, close, open, step } from './NativeCore';
import { Answer, AnswerDecoder, Call, Downloads, Network, Pictures, Player, Reel, Secrets, Seen, Sharing, Shell, Store } from '../ports/Ports';
// The seam. Everything ArkTS refuses about the generated contract lives there, in TypeScript.
import {
  EffectHttp, EffectSecret, EffectStore, EffectTransfer,
  actionEvent, activityEvent, addressEvent, asHttp, asPlayer, asSecret, asStore, asTransfer, asView,
  coreConfigBytes, coreInBytes, driverEvent, httpDoneEvent, httpFailedEvent, networkEvent,
  pauseAction, readCoreOut, requestAction, secretDoneEvent, stopAction, storeDoneEvent, transferEvent,
  unsupportedEvent, visibilityEvent,
} from '../contract/effects';
import {
  readNav, readNotificationCount, readScreen, readStrings, readTitle,
} from '../contract/read';

const DEFAULT_LANGUAGE = 'en';
const WAKE_CAP_MS = 60000;
const TOUCH_EVERY_MS = 10000;
const LOCAL_PLAYBACK_CHECK_MS = 30000;
const ROUNDS = 64;

// OPEN QUESTION Q2 IS ANSWERED, AND THE ANSWER IS BETTER THAN THE QUESTION EXPECTED.
//
// The question was whether the generated contract types pass the ArkTS linter. Three of the four
// constructs it asked about are hard compile errors in ArkTS -- `(string & {})` is
// `arkts-no-intersection-types` (10605019), an anonymous object type in a union is
// `arkts-no-obj-literals-as-types` (10605040), `Extract<...>` is `arkts-no-utility-types` (10605138),
// and all three are severity `error`, which the cookbook defines as "the program will fail to
// compile". Counted in the generated file on 2026-11-12: forty intersections, eighty anonymous union
// members, three template literal types and one `as const`.
//
// And none of it has to change, because the rules are scoped by FILE EXTENSION. `arkts-no-ts-deps`
// (10605147) states the direction outright -- "An .ets file can import source code of an
// .ets/.ts/.js file, but a .ts/.js file cannot import source code of an .ets file" -- and the
// migration background page scopes the check itself: "the SDK adds the ArkTS syntax validation **for
// .ets files** to the compilation process".
//
// So the generated contract stays TypeScript, and everything it does that ArkTS refuses stays on
// that side of the seam. `../contract/effects.ts` is that seam: it narrows the unions with `Extract`
// where `Extract` is legal, and hands this file ordinary named types. What used to be here -- three
// `Extract` aliases and three casts between unrelated nominal types, which ArkTS would have refused
// for having no structural typing (`arkts-no-structural-typing`, 10605030) -- is gone, and no change
// to `platform/contract/gen` is needed for this family.
//
// The price is stated in the reference and is paid knowingly: "when data and objects of TS/JS are
// used as those of ArkTS, the static type check of ArkTS may be bypassed, causing unexpected
// behavior or extra overhead". Which is why the seam names every shape it exports rather than
// widening anything, and why this host reads only tagged members of tagged unions.

/**
 * The device facts the host needs that are not ports. The app wiring supplies all three.
 *
 * They stay behind this interface rather than being read here, so that this file names no HarmonyOS
 * module at all and reads the same as `Host.kt`. What each one is on HarmonyOS was open on
 * 2026-11-11 and is now read off the reference, so the wiring has no searching to do:
 *
 *   monoMs     `systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, false)` from
 *              `@kit.BasicServicesKit`, API 10, no permission. STARTUP is "milliseconds elapsed
 *              since system startup, INCLUDING the deep sleep time", which is what Android's
 *              `SystemClock.elapsedRealtime()` counts. `TimeType.ACTIVE` excludes sleep and is
 *              Android's `uptimeMillis()`, so it is the wrong one of the two.
 *   seedHex    `cryptoFramework.createRandom().generateRandomSync(16)` from
 *              `@kit.CryptoArchitectureKit`, API 10, returning a `DataBlob` whose `data` is a
 *              `Uint8Array`; the wiring writes those 16 bytes as 32 hex digits.
 *   language   `i18n.System.getSystemLanguage()` from `@kit.LocalizationKit`, API 9, no
 *              permission. It answers with a script subtag ("zh-Hans"), not a bare language.
 */
export interface Machine {
  /** Monotonic milliseconds. Restarts at boot. */
  monoMs(): number;
  /** At least 32 hex digits from a cryptographic source. */
  seedHex(): string;
  /**
   * The language the device is set to, or null when the wiring cannot read one.
   *
   * The Android host speaks this before any profile when the server has it. It was handed in here
   * rather than read here for the same reason as the other two, and the host falls back to English
   * when it is null, which is what this file did unconditionally while the call was unknown.
   */
  language(): string | null;
  /** Version label read from the package manifest, if available to the platform wiring. */
  appVersion?(): string;
  /** Operating system version string reported by the platform wiring. */
  softwareVersion?(): string;
  /** Device model name reported by the platform wiring. */
  deviceModel?(): string;
}

/** This address with every trailing slash taken off. */
function trimmedEnd(address: string): string {
  // Not `.replace(/\/+$/, '')`: ArkTS refuses regular expression literals (`arkts-no-regexp-literals`).
  let end = address.length;
  while (end > 0 && address.charAt(end - 1) === '/') {
    end--;
  }
  return address.substring(0, end);
}

interface BackHandlerEntry {
  owner: string;
  fn: () => boolean;
}

interface OfflineBook {
  lang: string;
  words: Record<string, string>;
}

export class Host implements Shell {
  readonly seen: Seen = new Seen();
  private readonly watchers: ((seen: Seen) => void)[] = [];
  private handle: number = 0;
  private base: string = '';
  private matched: string | null = null;
  private queue: Event[] = [];
  private asks: number = 0;
  private readonly waiting: Map<string, (status: number, body: ArrayBuffer) => void> = new Map();
  private readonly retrying: Set<string> = new Set();
  private readonly trail: string[] = [];
  private here: string = '/';
  private wake: number = 0;
  private localCheck: number = 0;
  private localGen: number = 0;
  private openKey: string | null = null;
  private localError: (() => void) | null = null;
  private lastTouch: number = 0;
  private stepping: boolean = false;
  private screenDecodeSeq: number = 0;
  private navDecodeSeq: number = 0;
  private titleDecodeSeq: number = 0;
  private notifDecodeSeq: number = 0;
  private wordsDecodeSeq: number = 0;

  private readonly network: Network;
  private readonly secrets: Secrets;
  private readonly store: Store;
  readonly player: Player;
  readonly reel: Reel;
  // Carried, never called from here. The host performs no drawing and reads no picture; it holds
  // this only so that a screen reaches it through the one object it already has, which is what
  // `Host.kt` does with its own `pictures`. There is no default: a family that forgets to plug an
  // adapter in fails to compile, which is where that mistake belongs.
  readonly pictures: Pictures;
  // Carried for the screens in the same way.
  readonly sharing: Sharing;
  readonly downloads?: Downloads;
  private readonly decoder?: AnswerDecoder;
  /** Scoped Back stack from oldest presenter to newest overlay. */
  private backStack: BackHandlerEntry[] = [];
  readonly holdBack = (used: (() => boolean) | null, owner: string = 'default'): void => {
    this.backStack = this.backStack.filter((entry: BackHandlerEntry) => entry.owner !== owner);
    if (used !== null) {
      this.backStack.push({ owner, fn: used });
    }
  };
  private readonly offlineWordsByLanguage: Record<string, Record<string, string>>;
  private readonly machine: Machine;
  private readonly deviceClass: DeviceClass;
  private readonly form: Form;
  private readonly version: string;
  private readonly server: string;

  constructor(
    network: Network,
    secrets: Secrets,
    store: Store,
    player: Player,
    reel: Reel,
    pictures: Pictures,
    sharing: Sharing,
    machine: Machine,
    deviceClass: DeviceClass,
    form: Form,
    version: string,
    server: string,
    downloads?: Downloads,
    offlineWordsByLanguage?: Record<string, Record<string, string>>,
    decoder?: AnswerDecoder,
  ) {
    this.network = network;
    this.secrets = secrets;
    this.store = store;
    this.player = player;
    this.reel = reel;
    this.pictures = pictures;
    this.sharing = sharing;
    this.downloads = downloads;
    this.offlineWordsByLanguage = offlineWordsByLanguage ?? {};
    this.decoder = decoder;
    this.machine = machine;
    this.deviceClass = deviceClass;
    this.form = form;
    this.version = version;
    this.server = server;
    const bundleVersion = this.machine.appVersion !== undefined ? this.machine.appVersion() : '';
    this.seen.appVersion = bundleVersion.length > 0 ? bundleVersion : version;
    this.seen.softwareVersion = this.machine.softwareVersion !== undefined ? this.machine.softwareVersion() : '';
    this.seen.deviceModel = this.machine.deviceModel !== undefined ? this.machine.deviceModel() : '';
    const cold = this.pickOfflineEntry(this.machine.language() ?? DEFAULT_LANGUAGE);
    this.seen.offlineLanguage = cold.lang;
    this.seen.offlineWords = cold.words;
    this.seen.rtl = cold.words['language.dir'] === 'rtl'
      || cold.lang === 'ar' || cold.lang === 'fa' || cold.lang === 'he' || cold.lang === 'iw';
    this.network.watch((online: boolean) => {
      this.seen.offline = !online;
      this.changed();
      this.step([networkEvent(online)]);
    });
    this.player.listen((generation: number, event: DriverEvent) => {
      // The four driver sourced fields of [Seen], written where Host.kt's init block writes them: a
      // position event carries the scrubber, a tracks event carries the sound and subtitle pickers.
      // Nothing else in this host writes them, so without these two branches a player screen reads 0,
      // 0, [] and [] for the life of the app.
      if (event.kind === 'position') {
        this.seen.positionMs = event.time_ms;
        // Absent means not known, and Host.kt keeps the length it already had rather than clearing it.
        if (event.duration_ms !== undefined) {
          this.seen.lengthMs = event.duration_ms;
        }
        this.changed();
      } else if (event.kind === 'tracks') {
        this.seen.audio = event.audio;
        this.seen.text = event.text;
        this.changed();
      }
      this.step([driverEvent(generation, event)]);
    });
    this.base = trimmedEnd(this.server.trim());
    this.seen.server = this.base;
    if (this.base.length > 0) {
      this.start();
    }
  }

  watch(changed: (seen: Seen) => void): void {
    this.watchers.push(changed);
  }

  /**
   * Every watcher, each handed a fresh [Seen].
   *
   * The copy is the whole of how a screen redraws, and leaving it out was a bug this file carried
   * from the day it was written. `Host.kt` holds `MutableStateFlow<Seen>` and writes
   * `_seen.value = _seen.value.copy(...)`, so a collector is handed a new object per change; this
   * file wrote fields into one `Seen` and handed the same object out. Under Compose that would
   * still redraw, because a `StateFlow` emission is the signal and the object's identity is not;
   * under ArkUI a `@Local` field notices that the variable was ASSIGNED and nothing else, so every
   * screen would have held an object it had no reason to draw again and the app would have looked
   * frozen from the first step. Nothing about that is visible without a device, and nothing about
   * it needed one.
   */
  private changed(): void {
    if (this.watchers.length === 0) {
      return;
    }
    const sent = this.seen.copy();
    for (const watcher of this.watchers) {
      watcher(sent);
    }
  }

  /** A notice is said once. Every write of words moves the count a screen reads itself by. */
  private say(notice: string | null): void {
    this.seen.notice = notice;
    // Every write, including one that resolves to no words, the same as Host.kt's EffectView branch.
    // A screen waits on this count moving, so skipping the null case leaves it waiting forever.
    this.seen.notices += 1;
    this.changed();
  }

  retry(): void {
    this.stop();
    this.screenDecodeSeq += 1;
    this.navDecodeSeq += 1;
    this.titleDecodeSeq += 1;
    this.notifDecodeSeq += 1;
    this.wordsDecodeSeq += 1;
    if (this.wake !== 0) {
      clearTimeout(this.wake);
      this.wake = 0;
    }
    this.queue = [];
    this.stepping = false;
    const pending: ((status: number, body: ArrayBuffer) => void)[] = [];
    this.waiting.forEach((reply: (status: number, body: ArrayBuffer) => void) => {
      pending.push(reply);
    });
    this.waiting.clear();
    this.retrying.clear();
    for (const reply of pending) {
      reply(0, new ArrayBuffer(0));
    }
    this.seen.notice = null;
    this.seen.offline = false;
    this.changed();
    if (this.base.length > 0) {
      this.start();
    }
  }

  private start(): void {
    if (abi() !== ABI_VERSION) {
      throw new Error('this core has another ABI');
    }
    const config: ArrayBuffer = coreConfigBytes(
      'harmony',
      this.deviceClass,
      this.form,
      'harmony',
      this.machine.seedHex(),
      this.version,
      this.downloads !== undefined,
    );
    this.handle = open(config);
    if (this.handle === 0) {
      throw new Error('the core did not open');
    }
    this.step([addressEvent('/')]);
    if (this.downloads !== undefined) {
      this.downloads.listen((key: string, state: TransferState, bytes?: number) => {
        this.step([transferEvent(key, state, bytes)]);
      });
    }
  }

  stop(): void {
    this.closeLocalPlayback();
    this.downloads?.quiet();
    if (this.handle !== 0) {
      close(this.handle);
      this.handle = 0;
    }
  }

  go(address: string): void {
    this.trail.push(this.here);
    this.here = address;
    this.step([addressEvent(address)]);
  }

  swap(address: string): void {
    this.here = address;
    this.step([addressEvent(address)]);
  }

  back(): void {
    this.here = this.trail.pop() ?? '/';
    this.step([addressEvent(this.here)]);
  }

  /** Used by the native page Back action. A root page leaves Back to the system. */
  systemBack(): boolean {
    for (let i = this.backStack.length - 1; i >= 0; i--) {
      if (this.backStack[i].fn()) {
        return true;
      }
    }
    // While who is watching is asked there is no page of this app to go back to.
    if (this.seen.asksWho()) {
      return false;
    }
    if (this.seen.route?.target === 'watch') {
      this.act(stopAction());
    } else if (this.trail.length === 0) {
      return false;
    }
    this.back();
    return true;
  }

  /** The app left the screen or came back. Nobody can see a film off screen, so it pauses. */
  shown(visible: boolean): void {
    this.reel.hold(!visible);
    const events: Event[] = [];
    if (!visible) {
      events.push(actionEvent(pauseAction()));
    }
    events.push(visibilityEvent(visible));
    this.step(events);
  }

  /** A touch. The core only needs to hear this now and then. */
  touched(): void {
    const now = this.machine.monoMs();
    if (now - this.lastTouch < TOUCH_EVERY_MS) {
      return;
    }
    this.lastTouch = now;
    this.step([activityEvent()]);
  }

  act(action: Action): void {
    this.step([actionEvent(action)]);
  }

  ask(path: string, reply: (status: number, body: ArrayBuffer) => void): void {
    const id = this.awaited(reply);
    this.step([actionEvent(requestAction('GET', path), id)]);
  }

  send(method: string, path: string, body: ArrayBuffer, reply: (status: number, body: ArrayBuffer) => void): void {
    const id = this.awaited(reply);
    this.step([actionEvent(requestAction(method, path, body), id)]);
  }

  /** Names the answer a screen is waiting for. The http effect the core makes carries this id. */
  private awaited(reply: (status: number, body: ArrayBuffer) => void): string {
    this.asks += 1;
    const id = `ask-${this.asks}`;
    this.waiting.set(id, reply);
    return id;
  }

  keep(profile: Profile): void {
    this.seen.profiles = this.seen.profiles.map((held: Profile) => (held.id === profile.id ? profile : held));
    this.changed();
  }

  keepAll(profiles: Profile[]): void {
    this.seen.profiles = profiles;
    this.changed();
  }

  speak(language: string | null): void {
    this.readWords(language ?? DEFAULT_LANGUAGE, this.seen.brand);
  }

  refreshNotifications(): void {
    if (this.seen.active === null) {
      return;
    }
    const profile = this.seen.active;
    const owner = this.handle;
    const seq = ++this.notifDecodeSeq;
    this.ask('/v1/notifications/count', (status: number, body: ArrayBuffer) => {
      if (this.handle !== owner || this.seen.active !== profile || status < 200 || status > 299) {
        return;
      }
      if (this.decoder === undefined) {
        const count = readNotificationCount(body);
        if (count !== null && seq === this.notifDecodeSeq) {
          this.seen.unreadNotifications = count.unread;
          this.changed();
        }
        return;
      }
      this.decoder.notificationCount(body).then(
        (count: NotificationCount | null) => {
          if (count !== null && seq === this.notifDecodeSeq && this.handle === owner && this.seen.active === profile) {
            this.seen.unreadNotifications = count.unread;
            this.changed();
          }
        },
        () => {},
      );
    });
  }

  openDownload(key: string, onError: () => void): void {
    const port = this.downloads;
    const items = this.seen.downloads?.items ?? [];
    const mine = items.some((item) => item.key === key);
    if (port === undefined || !mine) {
      onError();
      return;
    }
    const gen = ++this.localGen;
    const active = this.seen.active;
    port.ready(key).then(
      (path: string | null) => {
        if (gen !== this.localGen) {
          return;
        }
        if (path === null || path.length === 0 || this.seen.active !== active) {
          onError();
          return;
        }
        if (this.localCheck !== 0) {
          clearTimeout(this.localCheck);
          this.localCheck = 0;
        }
        this.step([actionEvent(pauseAction())]);
        this.openKey = key;
        this.localError = onError;
        this.seen.localPlayback = path;
        this.changed();
        this.scheduleLocalCheck(key, path);
      },
      () => {
        if (gen === this.localGen) {
          onError();
        }
      },
    );
  }

  closeLocalPlayback(): void {
    this.localGen += 1;
    if (this.localCheck !== 0) {
      clearTimeout(this.localCheck);
      this.localCheck = 0;
    }
    this.openKey = null;
    this.localError = null;
    if (this.seen.localPlayback !== null) {
      this.seen.localPlayback = null;
      this.changed();
    }
  }

  onLocalPlaybackError(): void {
    const callback = this.localError;
    this.closeLocalPlayback();
    if (callback !== null) {
      callback();
    }
  }

  private scheduleLocalCheck(key: string, path: string): void {
    const port = this.downloads;
    if (port === undefined) {
      return;
    }
    this.localCheck = setTimeout(() => {
      this.localCheck = 0;
      if (this.seen.localPlayback !== path || this.openKey !== key) {
        return;
      }
      port.ready(key).then(
        (ready: string | null) => {
          if (this.seen.localPlayback !== path || this.openKey !== key) {
            return;
          }
          if (ready !== path) {
            this.closeLocalPlayback();
          } else {
            this.scheduleLocalCheck(key, path);
          }
        },
        () => {
          if (this.seen.localPlayback === path && this.openKey === key) {
            this.closeLocalPlayback();
          }
        },
      );
    }, LOCAL_PLAYBACK_CHECK_MS);
  }

  private pickOfflineEntry(language: string): OfflineBook {
    const exact = this.offlineWordsByLanguage[language];
    if (exact !== undefined) {
      return { lang: language, words: exact };
    }
    const base = language.split('-')[0];
    const short = this.offlineWordsByLanguage[base];
    if (short !== undefined) {
      return { lang: base, words: short };
    }
    return { lang: DEFAULT_LANGUAGE, words: this.offlineWordsByLanguage[DEFAULT_LANGUAGE] ?? {} };
  }

  /**
   * One step, then every step the effects ask for, up to [ROUNDS]. Everything here runs on one
   * thread, because a core handle is used from one thread at a time.
   */
  private step(events: Event[]): void {
    if (this.handle === 0) {
      return;
    }
    for (const event of events) {
      this.queue.push(event);
    }
    // One step at a time. The Android host gets this from posting every call to its own thread; here
    // a port can answer inside the step that asked, so a step already running takes the new events
    // on its next round instead of starting a second one.
    if (this.stepping) {
      return;
    }
    this.stepping = true;
    let rounds = 0;
    try {
      do {
        const batch = this.queue;
        this.queue = [];
        const input: ArrayBuffer = coreInBytes(batch, this.machine.monoMs(), Date.now());
        const out = readCoreOut(step(this.handle, input));
        if (out === null) {
          // The core answered something that did not decode. There is nothing to perform and nothing
          // to say, and going round again would ask the same question of the same handle.
          break;
        }
        this.apply(out);
        rounds += 1;
      } while (this.queue.length > 0 && rounds < ROUNDS);
    } finally {
      // A refused step throws. Without this the flag would stay up and the host would never step
      // again, which looks to a viewer like an app that stopped rather than one that said so.
      this.stepping = false;
    }
  }

  private apply(out: CoreOut): void {
    const view = out.view;
    if (view !== undefined) {
      const hello = view.hello;
      // Before any profile, the Android host speaks the device's language when the server has it.
      // The call that gives it is `i18n.System.getSystemLanguage()`, which the app wiring reads and
      // hands over as [Machine.language] -- this file names no HarmonyOS module. A null falls back
      // to English, and `readWords` falls back again if the server does not have the language, so a
      // screen always has words. (This was the readable half of OPEN QUESTION Q3.)
      if (hello !== undefined && Object.keys(this.seen.words).length === 0) {
        this.readWords(this.machine.language() ?? DEFAULT_LANGUAGE, hello.brand.name);
      }
      const wasActive = this.seen.active;
      if (view.session?.state === 'signed_out' && this.retrying.size > 0) {
        const expired: string[] = [];
        this.retrying.forEach((id: string) => {
          expired.push(id);
        });
        this.retrying.clear();
        for (const id of expired) {
          const pending = this.waiting.get(id);
          this.waiting.delete(id);
          pending?.(401, new ArrayBuffer(0));
        }
      }
      this.seen.route = view.route ?? this.seen.route;
      this.seen.device = view.device_sign_in ?? this.seen.device;
      this.seen.profiles = view.profiles?.profiles ?? this.seen.profiles;
      this.seen.play = view.play ?? this.seen.play;
      this.seen.account = view.account ?? this.seen.account;
      this.seen.limits = view.hello?.limits ?? this.seen.limits;
      this.seen.brand = view.hello?.brand.name ?? this.seen.brand;
      this.seen.accountsRequired = view.hello?.features?.accounts_required ?? this.seen.accountsRequired;
      if (view.downloads !== undefined) {
        this.seen.downloads = view.downloads;
      }
      if (view.gate !== undefined) {
        this.seen.gateAsks = view.gate.ask;
        // A kept film lies over every page, so it would lie over the picker too.
        if (view.gate.ask) {
          this.closeLocalPlayback();
        }
      }
      if (view.session !== undefined) {
        this.seen.active = view.session.profile ?? null;
        if (view.session.state === 'signed_out') {
          this.seen.profiles = [];
          this.seen.gateAsks = false;
          this.seen.downloads = null;
          this.closeLocalPlayback();
        }
        if (view.session.state === 'signed_out' || this.seen.active !== wasActive) {
          this.seen.screen = null;
          this.seen.nav = [];
          this.seen.detail = null;
          this.seen.unreadNotifications = 0;
        }
      }
      this.changed();
      this.matchLanguage();
      if (this.seen.active !== null && this.seen.active !== wasActive) {
        this.refreshNotifications();
      }
    }
    if (this.wake !== 0) {
      clearTimeout(this.wake);
      this.wake = 0;
    }
    const at = out.next_wake_ms;
    if (at !== undefined) {
      const after = Math.min(Math.max(at - this.machine.monoMs(), 0), WAKE_CAP_MS);
      this.wake = setTimeout(() => this.step([]), after);
    }
    for (const effect of out.effects) {
      this.perform(effect);
    }
  }

  /** A profile kept from an earlier run speaks its own language from the start. */
  private matchLanguage(): void {
    const active = this.seen.active;
    const profile = this.seen.profiles.find((held: Profile) => held.id === active);
    const wanted = profile?.language;
    if (wanted === undefined) {
      return;
    }
    if (wanted !== this.seen.language && wanted !== this.matched) {
      this.matched = wanted;
      this.readWords(wanted, this.seen.brand);
    }
  }

  /** The words of the interface, with the brand's name in them. */
  private readWords(language: string, brand: string): void {
    const seq = ++this.wordsDecodeSeq;
    const owner = this.handle;
    this.ask(`/v1/strings/${language}`, (status: number, body: ArrayBuffer) => {
      if (seq !== this.wordsDecodeSeq || this.handle !== owner) {
        return;
      }
      const good = status >= 200 && status <= 299;
      // A language this server does not have falls back to English, so a screen always has words.
      if (!good && language !== DEFAULT_LANGUAGE) {
        this.readWords(DEFAULT_LANGUAGE, brand);
        return;
      }
      if (good) {
        if (this.decoder === undefined) {
          this.applyDecodedStrings(readStrings(body), brand, seq, owner, false);
          return;
        }
        this.decoder.strings(body, brand).then(
          (read: Strings | null) => {
            this.applyDecodedStrings(read, brand, seq, owner, true);
          },
          () => {},
        );
      }
    });
  }

  private applyDecodedStrings(
    read: Strings | null,
    brand: string,
    seq: number,
    owner: number,
    alreadyBranded: boolean,
  ): void {
    if (read === null || seq !== this.wordsDecodeSeq || this.handle !== owner) {
      return;
    }
    let words: Record<string, string>;
    if (alreadyBranded) {
      words = read.texts;
    } else {
      words = {};
      for (const key of Object.keys(read.texts)) {
        // One place each, so `replace` taking the first occurrence alone is the whole of it.
        words[key] = read.texts[key].replace('{brand}', brand);
      }
    }
    const cold = this.pickOfflineEntry(read.lang);
    this.seen.words = words;
    this.seen.offlineLanguage = cold.lang;
    this.seen.offlineWords = cold.words;
    this.seen.language = read.lang;
    this.seen.rtl = read.dir === 'rtl';
    this.changed();
  }

  private perform(effect: Effect): void {
    switch (effect.kind) {
      // Narrowed on the TypeScript side of the seam, so nothing here casts.
      case 'http':
        this.http(asHttp(effect));
        break;
      case 'secret':
        this.queue.push(this.secret(asSecret(effect)));
        break;
      case 'store':
        this.queue.push(this.kept(asStore(effect)));
        break;
      case 'player':
        this.player.command(asPlayer(effect).command);
        break;
      case 'view': {
        const notice = asView(effect).notice;
        if (notice !== undefined) {
          this.say(notice.text.length > 0 ? notice.text : (this.seen.words[notice.label] ?? null));
        }
        break;
      }
      case 'transfer':
        this.transfer(asTransfer(effect));
        break;
      case 'open':
      case 'log':
        break;
      default:
        this.queue.push(unsupportedEvent(effect.id));
    }
  }

  private transfer(effect: EffectTransfer): void {
    const port = this.downloads;
    if (port === undefined) {
      this.queue.push(unsupportedEvent(effect.id));
      return;
    }
    if (effect.op === 'start' && effect.file !== undefined) {
      port.start(effect.key, effect.file);
    } else if (effect.op === 'pause') {
      port.pause(effect.key);
    } else if (effect.op === 'remove') {
      if (this.openKey === effect.key) {
        this.closeLocalPlayback();
      }
      port.remove(effect.key);
    } else {
      this.queue.push(unsupportedEvent(effect.id));
    }
  }

  private kept(effect: EffectStore): Event {
    const key = effect.key ?? '';
    switch (effect.op) {
      case 'get':
        return storeDoneEvent(effect.id, this.store.get(key) ?? undefined);
      case 'put':
        this.store.put(key, effect.value ?? new ArrayBuffer(0));
        return storeDoneEvent(effect.id);
      case 'delete':
        this.store.delete(key);
        return storeDoneEvent(effect.id);
      case 'list':
        return storeDoneEvent(effect.id, undefined, this.store.keys(key));
      default:
        return unsupportedEvent(effect.id);
    }
  }

  private secret(effect: EffectSecret): Event {
    const name = `core:${effect.name}`;
    if (effect.op === 'get') {
      return secretDoneEvent(effect.id, this.secrets.get(name) ?? undefined);
    }
    if (effect.op === 'put') {
      // A refused write is not a write. Saying it was done would sign the viewer out at the next
      // launch with no signal, where the core keeps the tokens in memory instead.
      if (this.secrets.put(name, effect.value ?? new ArrayBuffer(0))) {
        return secretDoneEvent(effect.id);
      }
      return unsupportedEvent(effect.id);
    }
    this.secrets.drop(name);
    return secretDoneEvent(effect.id);
  }

  private http(effect: EffectHttp): void {
    const owner = this.handle;
    const profile = this.seen.active;
    const route = this.seen.route;
    const call: Call = {
      method: effect.method,
      url: this.base + effect.path,
      headers: effect.headers ?? {},
      body: effect.body,
      deadlineMs: effect.deadline_ms,
    };
    this.network.send(call, (answer: Answer) => {
      if (this.handle !== owner) {
        return;
      }
      if (answer.kind === 'no_reply') {
        if (effect.path === '/v1/hello') {
          this.seen.offline = true;
          this.changed();
        }
        this.retrying.delete(effect.id);
        const reply = this.waiting.get(effect.id);
        this.waiting.delete(effect.id);
        reply?.(0, new ArrayBuffer(0));
        this.step([httpFailedEvent(effect.id, answer.reason)]);
        return;
      }
      const good = answer.status >= 200 && answer.status <= 299;
      if (effect.path === '/v1/hello' && (good || answer.status >= 500)) {
        this.seen.offline = !good;
        this.changed();
      }
      const toScreen = effect.to === 'screen' && good;
      if (toScreen && !this.waiting.has(effect.id) && this.seen.active === profile) {
        const page = effect.path.startsWith('/v1/screens/');
        if (!page || this.seen.route === route) {
          this.read(effect.path, answer.body);
        }
      }
      let carriedToken = false;
      if (effect.headers !== undefined) {
        for (const key of Object.keys(effect.headers)) {
          if (key.toLowerCase() === 'authorization') {
            carriedToken = true;
            break;
          }
        }
      }
      if (answer.status === 401 && carriedToken && !this.retrying.has(effect.id)) {
        // Core answers a 401 on a token-carrying request by refreshing and re-emitting the same
        // effect id; keep waiting until the retry completes or session transitions to signed_out.
        this.retrying.add(effect.id);
      } else {
        this.retrying.delete(effect.id);
        const reply = this.waiting.get(effect.id);
        this.waiting.delete(effect.id);
        reply?.(answer.status, answer.body);
      }
      let headers: Record<string, string> | undefined = undefined;
      if (answer.etag !== undefined) {
        headers = {};
        headers['etag'] = answer.etag;
      }
      this.step([
        httpDoneEvent(
          effect.id,
          answer.status,
          !toScreen && answer.body.byteLength > 0 ? answer.body : undefined,
          headers,
        ),
      ]);
    });
  }

  /** A body the core sent to the screen. The host keeps it; it reads nothing out of it. */
  private read(path: string, body: ArrayBuffer): void {
    const owner = this.handle;
    const profile = this.seen.active;
    const route = this.seen.route;
    if (this.decoder === undefined) {
      if (path.startsWith('/v1/nav')) {
        const read = readNav(body);
        if (read !== null) {
          this.seen.nav = read.items;
        }
      } else if (path.startsWith('/v1/screens/')) {
        const read = readScreen(body);
        if (read !== null) {
          this.seen.screen = read;
        }
      } else if (path.startsWith('/v1/notifications/count')) {
        const read = readNotificationCount(body);
        if (read !== null) {
          this.seen.unreadNotifications = read.unread;
        }
      } else if (path.includes('/titles/') && !path.includes('/seasons/')) {
        const read = readTitle(body);
        if (read !== null) {
          this.seen.detail = read;
        }
      }
      this.changed();
      return;
    }

    if (path.startsWith('/v1/nav')) {
      const seq = ++this.navDecodeSeq;
      this.decoder.nav(body).then(
        (read: Nav | null) => {
          if (read !== null && seq === this.navDecodeSeq && this.handle === owner && this.seen.active === profile) {
            this.seen.nav = read.items;
            this.changed();
          }
        },
        () => {},
      );
    } else if (path.startsWith('/v1/screens/')) {
      const seq = ++this.screenDecodeSeq;
      this.decoder.screen(body).then(
        (read: Screen | null) => {
          if (
            read !== null
            && seq === this.screenDecodeSeq
            && this.handle === owner
            && this.seen.active === profile
            && this.seen.route === route
          ) {
            this.seen.screen = read;
            this.changed();
          }
        },
        () => {},
      );
    } else if (path.startsWith('/v1/notifications/count')) {
      const seq = ++this.notifDecodeSeq;
      this.decoder.notificationCount(body).then(
        (read: NotificationCount | null) => {
          if (read !== null && seq === this.notifDecodeSeq && this.handle === owner && this.seen.active === profile) {
            this.seen.unreadNotifications = read.unread;
            this.changed();
          }
        },
        () => {},
      );
    } else if (path.includes('/titles/') && !path.includes('/seasons/')) {
      const seq = ++this.titleDecodeSeq;
      this.decoder.title(body).then(
        (read: TitleDetail | null) => {
          if (
            read !== null
            && seq === this.titleDecodeSeq
            && this.handle === owner
            && this.seen.active === profile
            && this.seen.route === route
          ) {
            this.seen.detail = read;
            this.changed();
          }
        },
        () => {},
      );
    }
  }
}
