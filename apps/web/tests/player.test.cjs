const { deepEqual, equal } = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const playerSource = readFileSync(join(__dirname, "../player.js"), "utf8");

function harness(frameCallbacks, Hls, options = {}) {
  const listeners = new Map();
  const gestures = new Map();
  const frames = [];
  const cancelled = [];
  const reports = [];
  const injected = [];
  const video = {
    readyState: options.readyState ?? 0,
    currentTime: 0,
    duration: options.duration ?? NaN,
    volume: 1,
    playbackRate: 1,
    muted: false,
    audioTracks: options.audioTracks,
    textTracks: options.textTracks,
    canPlayType: options.canPlayType || (() => "maybe"),
    addEventListener(name, listener) { listeners.set(name, listener); },
    load() { options.onLoad?.(); },
    pause() {},
    removeAttribute() {},
    play() { return Promise.resolve(); },
  };
  if (frameCallbacks) {
    video.requestVideoFrameCallback = callback => frames.push(callback);
    video.cancelVideoFrameCallback = id => cancelled.push(id);
  }
  const window = {
    Hls,
    MediaSource: options.mediaSource === false ? undefined : function MediaSource() {},
    requestAnimationFrame: options.requestAnimationFrame,
    requestIdleCallback: options.requestIdleCallback,
  };
  const head = {
    appendChild(node) {
      injected.push(node);
      if (options.onInject) options.onInject(node, window);
    },
  };
  const document = {
    head,
    querySelectorAll: options.querySelectorAll,
    createElement(tag) {
      if (tag === "video") return video;
      return { tag, src: "", async: false, fetchPriority: "", onload: null, onerror: null };
    },
    addEventListener(name, listener) { gestures.set(name, listener); },
  };
  runInNewContext(playerSource, { window, document, Promise, setTimeout, clearTimeout });
  const player = window.webPlayer;
  player.attach({ appendChild: element => equal(element, video) }, (generation, body) => {
    reports.push([generation, JSON.parse(body)]);
  });
  const emit = name => {
    const fn = listeners.get(name);
    if (fn) fn();
  };
  const playing = () => emit("playing");
  const kinds = () => reports.map(([generation, event]) => [generation, event.kind]);
  const gesture = name => gestures.get(name)();
  return { player, video, frames, cancelled, reports, kinds, injected, emit, playing, gesture };
}

test("the first keyboard or pointer gesture does not reload an open source", () => {
  for (const event of ["keydown", "pointerdown"]) {
    let loads = 0;
    const { player, playing, gesture } = harness(false, undefined, { onLoad: () => loads++ });
    player.open("clip.mp4", 0, 1);
    playing();
    const before = loads;
    gesture(event);
    equal(loads, before, event);
  }
});

test("the first composed frame is reported once per source", () => {
  const { player, frames, kinds, playing } = harness(true);
  player.open("clip.webm", 0, 7);
  playing();
  deepEqual(kinds(), []);
  equal(frames.length, 1);
  frames[0]();
  frames[0]();
  playing();
  deepEqual(kinds(), [[7, "first_frame"]]);
});

test("a queued frame from a closed source cannot mark its replacement ready", () => {
  const { player, frames, kinds, cancelled } = harness(true);
  player.open("old.webm", 0, 1);
  player.open("next.webm", 0, 2);
  deepEqual(cancelled, [1]);
  frames[0]();
  deepEqual(kinds(), []);
  frames[1]();
  deepEqual(kinds(), [[2, "first_frame"]]);

  player.open("third.webm", 0, 3);
  player.close();
  frames[2]();
  deepEqual(kinds(), [[2, "first_frame"]]);
});

test("an older browser reports playback start through the fallback", () => {
  const { player, kinds, playing } = harness(false);
  playing();
  player.open("clip.webm", 0, 9);
  playing();
  playing();
  player.close();
  playing();
  deepEqual(kinds(), [[9, "first_frame"]]);
});

test("events from a destroyed HLS instance do not reach its replacement", () => {
  const instances = [];
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
    static ErrorTypes = { NETWORK_ERROR: "networkError", MEDIA_ERROR: "mediaError" };
    static isSupported() { return true; }

    constructor() {
      this.events = {};
      this.audioTracks = [];
      this.subtitleTracks = [];
      instances.push(this);
    }

    on(event, callback) { this.events[event] = callback; }
    loadSource() {}
    attachMedia() {}
    startLoad() {}
    recoverMediaError() {}
    destroy() { this.fail(); }
    fail() { this.events.error(null, { fatal: true, details: "frag" }); }
  }
  const { player, kinds } = harness(true, Hls);
  player.open("old.m3u8", 0, 1);
  player.open("replacement.m3u8", 0, 2);
  instances[0].fail();
  instances[0].events.manifest();
  deepEqual(kinds(), []);
  instances[1].events.manifest();
  instances[1].fail();
  deepEqual(kinds(), [[2, "tracks"], [2, "error"]]);
  player.close();
  deepEqual(kinds(), [[2, "tracks"], [2, "error"]]);
});

test("resume seek waits for loadedmetadata on direct playback and cancels on close", () => {
  const { player, video, emit } = harness(true, undefined, { readyState: 0, duration: 120 });
  player.open("clip.mp4", 45000, 3);
  equal(video.currentTime, 0);
  emit("loadedmetadata");
  equal(video.currentTime, 45);

  video.currentTime = 0;
  player.open("other.mp4", 60000, 4);
  player.close();
  emit("loadedmetadata");
  equal(video.currentTime, 0);
});

test("native HLS exposes and switches audio and subtitle tracks when hls.js is absent", () => {
  const audioTracks = [
    { id: "a0", language: "en", label: "English", enabled: true },
    { id: "a1", language: "es", label: "Spanish", enabled: false },
  ];
  const textTracks = [
    { kind: "metadata", language: "xx", label: "Skip", mode: "hidden" },
    { kind: "subtitles", language: "en", label: "English CC", mode: "disabled" },
    { kind: "captions", language: "fr", label: "French", mode: "disabled" },
  ];
  const { player, reports, emit } = harness(true, undefined, {
    mediaSource: false,
    audioTracks,
    textTracks,
  });
  player.open("native.m3u8", 0, 5);
  return Promise.resolve().then(() => {
    emit("loadedmetadata");
    const trackEvent = reports.find(([, event]) => event.kind === "tracks");
    deepEqual(trackEvent[1], {
      kind: "tracks",
      audio: [
        { id: "0", lang: "en", label: "English", selected: true },
        { id: "1", lang: "es", label: "Spanish", selected: false },
      ],
      text: [
        { id: "1", lang: "en", label: "English CC", selected: false },
        { id: "2", lang: "fr", label: "French", selected: false },
      ],
    });
    player.audio("1");
    equal(audioTracks[0].enabled, false);
    equal(audioTracks[1].enabled, true);
    player.text("2");
    equal(textTracks[1].mode, "disabled");
    equal(textTracks[2].mode, "showing");
    const latestTracks = [...reports].reverse().find(([, event]) => event.kind === "tracks");
    equal(latestTracks[1].audio[1].selected, true);
    equal(latestTracks[1].text[1].selected, true);
    player.text(null);
    equal(textTracks[2].mode, "disabled");
    const clearedTracks = [...reports].reverse().find(([, event]) => event.kind === "tracks");
    equal(clearedTracks[1].text[1].selected, false);
  });
});

test("HLS recovers from network and media errors up to two times each before failing", () => {
  const instances = [];
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
    static ErrorTypes = { NETWORK_ERROR: "networkError", MEDIA_ERROR: "mediaError" };
    static isSupported() { return true; }

    constructor() {
      this.events = {};
      this.audioTracks = [];
      this.subtitleTracks = [];
      this.networkRetries = 0;
      this.mediaRetries = 0;
      instances.push(this);
    }

    on(event, callback) { this.events[event] = callback; }
    loadSource() {}
    attachMedia() {}
    startLoad() { this.networkRetries += 1; }
    recoverMediaError() { this.mediaRetries += 1; }
    destroy() {}
  }
  const { player, kinds } = harness(true, Hls);
  player.open("stream.m3u8", 0, 8);
  const inst = instances[0];
  inst.events.error(null, { fatal: true, type: "networkError", details: "fragLoadError" });
  inst.events.error(null, { fatal: true, type: "networkError", details: "fragLoadError" });
  equal(inst.networkRetries, 2);
  deepEqual(kinds(), []);
  inst.events.error(null, { fatal: true, type: "networkError", details: "fragLoadError" });
  deepEqual(kinds(), [[8, "error"]]);

  inst.events.error(null, { fatal: true, type: "mediaError", details: "bufferAppendError" });
  inst.events.error(null, { fatal: true, type: "mediaError", details: "bufferAppendError" });
  equal(inst.mediaRetries, 2);
  deepEqual(kinds(), [[8, "error"]]);
  inst.events.error(null, { fatal: true, type: "mediaError", details: "bufferAppendError" });
  deepEqual(kinds(), [[8, "error"], [8, "error"]]);
});

test("lazy-loads hls.light.min.js and drops stale open after close", async () => {
  const instances = [];
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
    static ErrorTypes = { NETWORK_ERROR: "networkError", MEDIA_ERROR: "mediaError" };
    static isSupported() { return true; }
    constructor() {
      this.audioTracks = [];
      this.subtitleTracks = [];
      instances.push(this);
    }
    on() {}
    loadSource() {}
    attachMedia() {}
    destroy() {}
  }
  const { player, injected } = harness(true, undefined, {
    onInject(node, win) {
      win.Hls = Hls;
      node.onload();
    },
  });
  player.open("lazy.m3u8", 0, 10);
  player.close();
  await Promise.resolve();
  equal(injected.length, 1);
  equal(injected[0].src, "/hls.light.min.js");
  equal(instances.length, 0);

  player.open("lazy2.m3u8", 0, 11);
  await Promise.resolve();
  equal(injected.length, 1);
  equal(instances.length, 1);
});

test("live streams with non-finite duration omit duration_ms", () => {
  const { player, video, reports, emit } = harness(true, undefined, { duration: Infinity });
  player.open("live.webm", 0, 12);
  video.currentTime = 12.4;
  emit("timeupdate");
  const pos = reports.find(([, event]) => event.kind === "position");
  equal(pos[1].time_ms, 12400);
  equal("duration_ms" in pos[1], false);
});

test("detach silences subsequent callbacks", () => {
  const { player, kinds, playing } = harness(false);
  player.open("clip.webm", 0, 13);
  player.detach();
  playing();
  deepEqual(kinds(), []);
});

test("paused seek emits immediate position and 250ms buckets keep subtitles in sync", () => {
  const { player, video, reports, emit } = harness(true, undefined, { readyState: 2, duration: 120 });
  player.open("clip.mp4", 0, 14);
  video.currentTime = 0.1;
  emit("timeupdate");
  video.currentTime = 0.35;
  emit("timeupdate");
  // Seeking while paused triggers 'seeked' without continuous 'timeupdate'.
  player.pause();
  player.seek(2400);
  emit("seeked");
  const times = reports
    .filter(([, event]) => event.kind === "position")
    .map(([, event]) => event.time_ms);
  deepEqual(times, [100, 350, 2400]);
});

test("playback rate persists across source replacement and HLS attach", () => {
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
    static ErrorTypes = { NETWORK_ERROR: "networkError", MEDIA_ERROR: "mediaError" };
    static isSupported() { return true; }
    constructor() {
      this.audioTracks = [];
      this.subtitleTracks = [];
      this.audioTrack = 0;
      this.subtitleTrack = -1;
    }
    on() {}
    loadSource() {}
    attachMedia(el) {
      // Simulate browser resetting playbackRate to defaultPlaybackRate on media attach.
      el.playbackRate = el.defaultPlaybackRate ?? 1;
    }
    destroy() {}
  }
  const { player, video } = harness(true, Hls);
  player.open("first.mp4", 0, 15);
  player.rate(150);
  equal(video.playbackRate, 1.5);
  // Simulate video.load() in close() resetting playbackRate unless re-applied.
  video.load = () => { video.playbackRate = 1; };
  player.open("second.m3u8", 0, 16);
  equal(video.playbackRate, 1.5);
  equal(video.defaultPlaybackRate, 1.5);
});

test("preload warms hls.light.min.js once with low priority and shares promise with open", async () => {
  let injectNode = null;
  const instances = [];
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
    static ErrorTypes = { NETWORK_ERROR: "networkError", MEDIA_ERROR: "mediaError" };
    static isSupported() { return true; }
    constructor() {
      this.audioTracks = [];
      this.subtitleTracks = [];
      instances.push(this);
    }
    on() {}
    loadSource() {}
    attachMedia() {}
    destroy() {}
  }
  const { player, injected } = harness(true, undefined, {
    onInject(node, win) {
      injectNode = { node, win };
    },
  });
  player.preload();
  player.preload();
  equal(injected.length, 1);
  equal(injected[0].src, "/hls.light.min.js");
  equal(injected[0].async, true);
  equal(injected[0].fetchPriority, "low");

  // Pressing Play while preload is in flight reuses the same script request.
  player.open("ready.m3u8", 0, 17);
  equal(injected.length, 1);
  injectNode.win.Hls = Hls;
  injectNode.node.onload();
  await Promise.resolve();
  equal(instances.length, 1);

  // Without MediaSource (native HLS), preload injects nothing.
  const noMse = harness(true, undefined, { mediaSource: false });
  noMse.player.preload();
  equal(noMse.injected.length, 0);
});

test("preloadAfterPaint waits for pending eager artwork before injecting hls.light.min.js", () => {
  const rafQueue = [];
  const idleQueue = [];
  const listeners = new Map();
  const pendingImg = {
    complete: false,
    addEventListener(type, fn) { listeners.set(type, fn); },
  };
  const { player, injected } = harness(true, undefined, {
    requestAnimationFrame: fn => rafQueue.push(fn),
    requestIdleCallback: fn => idleQueue.push(fn),
    querySelectorAll: () => [pendingImg],
  });
  player.preloadAfterPaint();
  // First animation frame inspects eager artwork and waits until it finishes.
  rafQueue.shift()();
  equal(injected.length, 0);
  equal(idleQueue.length, 0);

  // Once the eager image finishes loading, the next frame + idle slice injects the HLS script.
  pendingImg.complete = true;
  listeners.get("load")();
  equal(injected.length, 0);
  rafQueue.shift()();
  equal(injected.length, 0);
  idleQueue.shift()();
  equal(injected.length, 1);
  equal(injected[0].src, "/hls.light.min.js");
  equal(injected[0].fetchPriority, "low");
});
