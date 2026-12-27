// Cross-platform parity tests against `platform/contract/fixtures/2026-11-05/parity/progress_sync_and_resume.json`
// plus Roku playback/host rules (`CommandOp`, `EnterProfile`, expiry-skipping, `firstTracks`).

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { NoPlayer, VideoBridgePlayer } from "../adapters";
import { ADDRESS, type Attempt, type CommandOp, type Profile, type ProfileLimits, type Track } from "../contract";
import { SERVER_PARAMETER } from "../door";
import { Host } from "../host";
import {
  CONTINUE_MIN_S,
  HEARTBEAT_MS,
  NEAR_END_MIN_DURATION_S,
  NEAR_END_TAIL_S,
  PLAYBACK_STATE_OWNERSHIP,
  PLAYBACK_RATES,
  PositionQueue,
  STILL_AFTER,
  WORTH_SAVING_MS,
  WatchSession,
  activeAgeCard,
  activeCueAt,
  activeRatePercent,
  activeSkipWindow,
  canCycleSubtitleFile,
  canSeekStream,
  clampRatePercent,
  firstTracks,
  firstUsableAttemptIndex,
  formatClock,
  formatRate,
  isCompleted,
  isLiveStream,
  mergedSubtitleLines,
  nextAttemptIndex,
  nextSidecarFile,
  pickMarksFile,
  pickSidecarFile,
  shouldPromptStillWatching,
  shouldSavePosition,
  sidecarTracksOf,
  skipWindowTargetMs,
  startAtMs,
  toCommandOp,
} from "../playback";
import { fromBinary } from "../../wire/runtime/index.js";
import { CommandBatchSchema } from "../../wire/contract/v1/command_pb";
import { HelloSchema, StringsSchema } from "../../wire/contract/v1/hello_pb";
import { PlayAnswerSchema } from "../../wire/contract/v1/play_pb";
import { NavSchema, ScreenSchema } from "../../wire/contract/v1/screen_pb";
import { encode } from "../encode";
import type { Answer, Call, Clock, Launch, Network, Stop, Store } from "../ports";

const ROOT = join(__dirname, "..", "..", "..", "..");
const CORPUS = join(ROOT, "platform", "contract", "fixtures", "2026-11-05");
const PARITY_PATH = join(CORPUS, "parity", "progress_sync_and_resume.json");

interface ParityFixture {
  constants: {
    heartbeat_ms: number;
    worth_saving_ms: number;
    near_end_tail_s: number;
    near_end_min_duration_s: number;
    continue_min_s: number;
    completed_percent: number;
  };
  resume_cases: {
    name: string;
    position_s: number;
    duration_s: number;
    expect_start_at_ms: number;
    expect_completed: boolean;
  }[];
  queue_cases: {
    name: string;
    scope: string;
    boot_initial: string;
    boot_after_reboot: string;
    ops: {
      op_id: string;
      mono_ms: number;
      command: Extract<CommandOp, { command: "position" }>;
    }[];
    expect_batch_len: number;
    expect_op?: {
      op_id: string;
      age_ms_after_reboot: number | null;
      position_s: number;
      watch_session_id: string;
      intent: string;
      base_version: number;
    };
  }[];
}

const PARITY = JSON.parse(readFileSync(PARITY_PATH, "utf8")) as ParityFixture;
const MAIN_PROFILE = JSON.parse(readFileSync(join(CORPUS, "valid", "Profile.main.json"), "utf8")) as Profile;
const KIDS_PROFILE = JSON.parse(readFileSync(join(CORPUS, "valid", "Profile.kids.json"), "utf8")) as Profile;
const LIMITS = JSON.parse(readFileSync(join(CORPUS, "valid", "ProfileLimits.basic.json"), "utf8")) as ProfileLimits;
const HOME = encode(ScreenSchema, JSON.parse(readFileSync(join(CORPUS, "valid", "Screen.home.json"), "utf8")));
const HELLO = encode(HelloSchema, JSON.parse(readFileSync(join(CORPUS, "valid", "Hello.basic.json"), "utf8")));
const NAV = encode(NavSchema, JSON.parse(readFileSync(join(CORPUS, "valid", "Nav.basic.json"), "utf8")));
const ENGLISH = encode(StringsSchema, JSON.parse(readFileSync(join(CORPUS, "valid", "Strings.en.json"), "utf8")));

class FakeNetwork implements Network {
  readonly asked: { call: Call; done: (answer: Answer) => void }[] = [];
  private readonly handled = new Set<number>();

  send(call: Call, done: (answer: Answer) => void): void {
    this.asked.push({ call, done });
  }

  answer(ending: string, status: number, body: Uint8Array): boolean {
    for (let i = 0; i < this.asked.length; i += 1) {
      const one = this.asked[i];
      if (one !== undefined && one.call.url.endsWith(ending) && !this.handled.has(i)) {
        this.handled.add(i);
        one.done({ kind: "reply", status, body });
        return true;
      }
    }
    return false;
  }
}

class FakeStore implements Store {
  private readonly held: Record<string, string> = {};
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
  after(_ms: number, _run: () => void): Stop {
    return { stop(): void {} };
  }
}

class FakeLaunch implements Launch {
  constructor(private readonly params: Record<string, string>) {}
  parameters(): Record<string, string> {
    return this.params;
  }
}

function makeHost(): { host: Host; network: FakeNetwork; player: NoPlayer } {
  const network = new FakeNetwork();
  const player = new NoPlayer();
  const host = new Host({
    network,
    store: new FakeStore(),
    clock: new FakeClock(),
    player,
    launch: new FakeLaunch({ [SERVER_PARAMETER]: "https://streams.example" }),
  });
  host.start();
  return { host, network, player };
}

describe("shared progress_sync_and_resume parity fixture", () => {
  it("matches every playback constant declared in the contract fixture", () => {
    expect(HEARTBEAT_MS).toBe(PARITY.constants.heartbeat_ms);
    expect(WORTH_SAVING_MS).toBe(PARITY.constants.worth_saving_ms);
    expect(NEAR_END_TAIL_S).toBe(PARITY.constants.near_end_tail_s);
    expect(NEAR_END_MIN_DURATION_S).toBe(PARITY.constants.near_end_min_duration_s);
    expect(CONTINUE_MIN_S).toBe(PARITY.constants.continue_min_s);
    expect(STILL_AFTER).toBe(3);
  });

  it("matches all resume_cases identically to Rust contract + server-library", () => {
    for (const c of PARITY.resume_cases) {
      expect(startAtMs(c.position_s, c.duration_s)).toBe(c.expect_start_at_ms);
      expect(isCompleted(c.position_s, c.duration_s)).toBe(c.expect_completed);
    }
  });

  it("matches all queue_cases for session-keyed coalescing, restart preservation, and reboot age_ms", () => {
    for (const c of PARITY.queue_cases) {
      const queue = new PositionQueue();
      for (const item of c.ops) {
        const op = toCommandOp(item.op_id, item.command, 0);
        queue.enqueue(op, c.scope, c.boot_initial, item.mono_ms);
      }
      const batch = queue.batch(c.scope, c.boot_after_reboot, 90_000);
      expect(batch).toHaveLength(c.expect_batch_len);
      if (c.expect_op !== undefined) {
        const first = batch[0];
        expect(first).toBeDefined();
        if (first !== undefined && first.command === "position") {
          expect(first.op_id).toBe(c.expect_op.op_id);
          expect(first.age_ms ?? null).toBe(c.expect_op.age_ms_after_reboot);
          expect(first.position_s).toBe(c.expect_op.position_s);
          expect(first.watch_session_id).toBe(c.expect_op.watch_session_id);
          expect(first.intent).toBe(c.expect_op.intent);
          expect(first.base_version).toBe(c.expect_op.base_version);
        }
      }
    }
  });

  it("distinguishes profile-owned watch state from device-owned local downloads", () => {
    expect(PLAYBACK_STATE_OWNERSHIP.profileOwned).toContain("watch_session_id");
    expect(PLAYBACK_STATE_OWNERSHIP.profileOwned).toContain("watch_position");
    expect(PLAYBACK_STATE_OWNERSHIP.deviceOwned).toContain("local_downloads");
    expect(PLAYBACK_STATE_OWNERSHIP.rokuLocalDownloadsSupported).toBe(false);
  });
});

describe("Roku watch session lifecycle, CommandOp envelope, and EnterProfile gate", () => {
  it("mints watch_session_id on play/restart and keeps restart intent while advancing", () => {
    const ws = new WatchSession();
    const s1 = ws.start("tv:7", { season: 1, episode: 1 }, "play-abc");
    expect(s1).toBe("play-abc-1");
    ws.markStarted();
    ws.setDurationMs(1_800_000);

    // Threshold check: <= 5s not saved unless restart
    expect(shouldSavePosition(4_000, "progress")).toBe(false);
    expect(shouldSavePosition(0, "restart")).toBe(true);
    expect(ws.progress(4_000, 1_800_000)).toBeNull();

    // Restart at 0 mints a new session with restart intent
    const restarted = ws.restart(3);
    expect(restarted).toEqual({
      command: "position",
      title: "tv:7",
      episode: { season: 1, episode: 1 },
      position_s: 0,
      duration_s: 1800,
      watch_session_id: "play-abc-2",
      intent: "restart",
      base_version: 3,
    });

    // Advancing within restarted session preserves intent: "restart"
    const advanced = ws.progress(180_000, 1_800_000, 3);
    expect(advanced?.intent).toBe("restart");
    expect(advanced?.watch_session_id).toBe("play-abc-2");
    expect(advanced?.position_s).toBe(180);

    // Autoplay still-watching threshold after 3 episodes
    expect(shouldPromptStillWatching(0)).toBe(false);
    expect(shouldPromptStillWatching(1)).toBe(false);
    expect(shouldPromptStillWatching(2)).toBe(true);
  });

  it("enriches Command::Position with active watch_session_id and resets playback/state on EnterProfile", () => {
    const { host, network, player } = makeHost();
    host.setProfile([MAIN_PROFILE, KIDS_PROFILE], MAIN_PROFILE.id, LIMITS);
    host.swap(ADDRESS.HOME);
    network.answer("/v1/strings/en", 200, ENGLISH);
    network.answer("/v1/hello", 200, HELLO);
    network.answer("/v1/nav", 200, NAV);
    // Answer the pre-switch home request (dropped by generation) and then the post-switch one
    network.answer("/v1/screens/home", 200, HOME);
    network.answer("/v1/screens/home", 200, HOME);
    expect(host.seen().screen).not.toBeNull();

    const wsId = host.beginPlayback("movie:1001", undefined, "play-1");
    host.act({
      action: "command",
      command: {
        command: "position",
        title: "movie:1001",
        position_s: 120,
        duration_s: 3600,
        intent: "progress",
        base_version: 1,
      },
    });
    const sent = network.asked[network.asked.length - 1];
    expect(sent?.call.body instanceof Uint8Array).toBe(true);
    const batch = fromBinary(CommandBatchSchema, sent?.call.body ?? new Uint8Array());
    expect(batch.ops).toHaveLength(1);
    const op = batch.ops[0];
    expect(op?.opId).toBe("rk-1-1");
    expect(Number(op?.ageMs)).toBe(0);
    expect(op?.command?.command.case).toBe("position");
    if (op?.command?.command.case === "position") {
      expect(op.command.command.value.title?.kind).toBe(1);
      expect(op.command.command.value.title?.id).toBe("1001");
      expect(op.command.command.value.positionS).toBe(120);
      expect(op.command.command.value.durationS).toBe(3600);
      expect(op.command.command.value.watchSessionId).toBe(wsId);
      expect(Number(op.command.command.value.baseVersion)).toBe(1);
    }

    // Switch profile -> EnterProfile gate stops active playback and clears prior profile state
    host.setProfile([MAIN_PROFILE, KIDS_PROFILE], KIDS_PROFILE.id, LIMITS);
    expect(player.asked).toContain("close");
    expect(host.seen().active).toBe(KIDS_PROFILE.id);
    expect(host.seen().screen).toBeNull();
    expect(host.seen().detail).toBeNull();
    expect(host.seen().audio).toHaveLength(0);
    expect(host.seen().text).toHaveLength(0);
  });

  it("skips expired attempts (expires_at_ms), same host, and same non-embed group", () => {
    const attempts: Attempt[] = [
      {
        id: "a1",
        url: "https://cdn1.example/a.m3u8",
        kind: "hls",
        group: "g1",
        headers: {},
        verified: true,
        expires_at_ms: 2_000,
      },
      {
        id: "a2",
        url: "https://cdn2.example/b.m3u8",
        kind: "hls",
        group: "g1",
        headers: {},
        verified: true,
        expires_at_ms: 5_000,
      },
      {
        id: "a3",
        url: "https://cdn3.example/c.m3u8",
        kind: "hls",
        group: "g2",
        headers: {},
        verified: true,
        expires_at_ms: 1_500,
      },
      {
        id: "a4",
        url: "https://cdn4.example/d.m3u8",
        kind: "hls",
        group: "g3",
        headers: {},
        verified: true,
        expires_at_ms: 9_000,
      },
    ];
    expect(firstUsableAttemptIndex(attempts, 2_500)).toBe(1);
    // At wallMs=2500, failing a1 skips a2 (same group g1) and a3 (expired at 1500), landing on a4
    expect(nextAttemptIndex(attempts, 0, 2_500)).toBe(3);
  });

  it("selects firstTracks using exact match then main_language fallback and disables subtitles when unset", () => {
    const audio: Track[] = [
      { id: "a-en", lang: "en-US", selected: true },
      { id: "a-es", lang: "es-419", selected: false },
    ];
    const text: Track[] = [
      { id: "t-en", lang: "en", selected: true },
      { id: "t-pt", lang: "pt-BR", selected: false },
    ];
    expect(firstTracks("es", "pt", audio, text)).toEqual([
      { op: "select_audio", track: "a-es" },
      { op: "select_text", track: "t-pt" },
    ]);
    // With no subtitle language saved, turn off currently selected subtitle track
    expect(firstTracks("en", null, audio, text)).toEqual([{ op: "select_text" }]);
  });

  it("handles playback rates, sidecar subtitle selection/cycling/deduping, cues, and skip windows", () => {
    expect(PLAYBACK_RATES).toEqual([50, 75, 100, 125, 150, 200]);
    expect(clampRatePercent(10)).toBe(25);
    expect(clampRatePercent(900)).toBe(400);
    expect(clampRatePercent(150)).toBe(150);
    expect(activeRatePercent(null)).toBe(100);
    expect(activeRatePercent({ title: "movie:1", state: "playing", rate_percent: 125 })).toBe(125);
    expect(formatRate(100)).toBe("1.0x");
    expect(formatRate(125)).toBe("1.25x");
    expect(formatRate(150)).toBe("1.5x");
    expect(formatClock(65_000)).toBe("1:05");
    expect(formatClock(3_665_000)).toBe("1:01:05");

    const subList = JSON.parse(
      readFileSync(join(CORPUS, "valid", "SubtitleList.basic.json"), "utf8"),
    );
    const subBody = JSON.parse(
      readFileSync(join(CORPUS, "valid", "SubtitleBody.basic.json"), "utf8"),
    );

    const firstEn = pickSidecarFile(subList, "en-US");
    expect(firstEn).toBe("f1");
    expect(nextSidecarFile(subList, "f1")).toBe("f2");
    expect(nextSidecarFile(subList, "f2")).toBe("f1");
    expect(pickMarksFile(subList, undefined, "en")).toBe("f1");

    const playWithSidecar = {
      title: "movie:1001" as const,
      state: "playing" as const,
      subtitles: subList,
      active_subtitle_file: "f1",
    };
    expect(canCycleSubtitleFile(playWithSidecar)).toBe(true);

    const sideTracks = sidecarTracksOf(playWithSidecar);
    const merged = mergedSubtitleLines(
      [
        { id: "emb-en", lang: "en", label: "English (Embedded)", selected: true },
        { id: "emb-fr", lang: "fr", label: "French", selected: false },
      ],
      sideTracks,
    );
    // Active English sidecar suppresses duplicate embedded English and clears embedded selection
    expect(merged.map((t) => t.id)).toEqual(["emb-fr", "f1"]);
    expect(merged.find((t) => t.id === "f1")?.selected).toBe(true);
    expect(merged.find((t) => t.id === "emb-fr")?.selected).toBe(false);

    expect(activeCueAt(subBody.cues, 1_500)).toContain("An invented line.");
    expect(activeCueAt(subBody.cues, 0)).toBe("");

    const playWithWindows = {
      title: "tv:1001" as const,
      state: "playing" as const,
      next_episode: { season: 1, episode: 2 },
      windows: [
        { kind: "age_card" as const, start_ms: 0, end_ms: 5_000, text: "15 · Violence" },
        { kind: "intro" as const, start_ms: 10_000, end_ms: 40_000, seek_to_ms: 42_000 },
        { kind: "credits" as const, start_ms: 100_000, end_ms: 120_000 },
      ],
    };
    expect(activeAgeCard(playWithWindows, 2_000)).toBe("15 · Violence");
    expect(activeAgeCard(playWithWindows, 8_000)).toBe("");
    const intro = activeSkipWindow(playWithWindows, 15_000);
    expect(intro?.kind).toBe("intro");
    if (intro !== null) expect(skipWindowTargetMs(intro)).toBe(42_000);
    expect(activeSkipWindow(playWithWindows, 110_000)?.kind).toBe("credits");

    // Live-stream guard (duration_ms == 0): suppress intro/recap skip pills and flag live state.
    expect(isLiveStream(playWithWindows, 0)).toBe(true);
    expect(isLiveStream({ ...playWithWindows, state: "paused" }, 0)).toBe(true);
    expect(isLiveStream({ ...playWithWindows, state: "resolving" }, 0)).toBe(false);
    expect(isLiveStream(playWithWindows, 120_000)).toBe(false);
    expect(canSeekStream(0)).toBe(false);
    expect(canSeekStream(120_000)).toBe(true);
    expect(activeSkipWindow(playWithWindows, 15_000, 0)).toBeNull();
    expect(activeSkipWindow(playWithWindows, 110_000, 0)).toBeNull();
    expect(activeSkipWindow(playWithWindows, 15_000, 120_000)?.kind).toBe("intro");
    expect(activeSkipWindow(playWithWindows, 110_000, 120_000)?.kind).toBe("credits");
  });

  it("Host suppresses seek and rate commands when lengthMs == 0 (live stream) and allows them on VOD", () => {
    const network = new FakeNetwork();
    const player = new VideoBridgePlayer();
    const host = new Host({
      network,
      store: new FakeStore(),
      clock: new FakeClock(),
      player,
      launch: new FakeLaunch({ [SERVER_PARAMETER]: "https://live.example" }),
    });
    host.start();
    host.setProfile([MAIN_PROFILE], MAIN_PROFILE.id, LIMITS);
    host.act({ action: "play", title: "movie:1001" });
    const playAnswer = JSON.parse(readFileSync(join(CORPUS, "valid", "PlayAnswer.basic.json"), "utf8"));
    network.answer("/v1/play", 200, encode(PlayAnswerSchema, playAnswer));
    const gen = player.currentGeneration();
    expect(gen).toBeGreaterThan(0);

    // Driver reports live stream playback (first_frame + position with duration_ms: 0)
    player.report(gen, { kind: "first_frame" });
    player.report(gen, { kind: "position", time_ms: 15_000, duration_ms: 0 });
    expect(host.seen().lengthMs).toBe(0);
    expect(isLiveStream(host.seen().play, host.seen().lengthMs)).toBe(true);
    host.act({ action: "seek", to_ms: 25_000 });
    host.act({ action: "set_rate", percent: 150 });
    expect(player.commands.filter((c) => c.op === "seek")).toHaveLength(0);
    expect(player.commands.filter((c) => c.op === "rate")).toHaveLength(0);
    expect(host.seen().positionMs).toBe(15_000);

    // Once a positive VOD duration is reported, seek and rate succeed
    player.report(gen, { kind: "position", time_ms: 15_000, duration_ms: 600_000 });
    expect(isLiveStream(host.seen().play, host.seen().lengthMs)).toBe(false);
    host.act({ action: "seek", to_ms: 25_000 });
    host.act({ action: "set_rate", percent: 150 });
    expect(player.commands.filter((c) => c.op === "seek")).toEqual([{ op: "seek", to_ms: 25_000 }]);
    expect(player.commands.filter((c) => c.op === "rate")).toEqual([{ op: "rate", percent: 150 }]);
    expect(host.seen().positionMs).toBe(25_000);

    // An absent duration keeps the last sample. Explicit zero must revoke VOD controls.
    player.report(gen, { kind: "position", time_ms: 26_000 });
    expect(host.seen().lengthMs).toBe(600_000);
    player.report(gen, { kind: "position", time_ms: 27_000, duration_ms: 0 });
    player.report(gen, { kind: "stalled" });
    expect(isLiveStream(host.seen().play, host.seen().lengthMs)).toBe(true);
    host.act({ action: "seek", to_ms: 0 });
    host.act({ action: "set_rate", percent: 200 });
    expect(player.commands.filter((c) => c.op === "seek" || c.op === "rate")).toHaveLength(2);
    player.report(gen, { kind: "ended" });
    expect(host.seen().play?.state).toBe("ended");
  });
});
