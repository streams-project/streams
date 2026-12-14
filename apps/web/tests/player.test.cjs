const { deepEqual, equal } = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");

const playerSource = readFileSync(join(__dirname, "../player.js"), "utf8");

function harness(frameCallbacks, Hls) {
  const listeners = new Map();
  const frames = [];
  const cancelled = [];
  const reports = [];
  const video = {
    addEventListener(name, listener) { listeners.set(name, listener); },
    load() {},
    pause() {},
    removeAttribute() {},
    play() { return Promise.resolve(); },
  };
  if (frameCallbacks) {
    video.requestVideoFrameCallback = callback => frames.push(callback);
    video.cancelVideoFrameCallback = id => cancelled.push(id);
  }
  const window = { Hls };
  const document = { createElement: () => video, addEventListener() {} };
  runInNewContext(playerSource, { window, document });
  const player = window.webPlayer;
  player.attach({ appendChild: element => equal(element, video) }, (generation, body) => {
    reports.push([generation, JSON.parse(body).kind]);
  });
  const playing = () => listeners.get("playing")();
  return { player, frames, cancelled, reports, playing };
}

test("the first composed frame is reported once per source", () => {
  const { player, frames, reports, playing } = harness(true);
  player.open("clip.webm", 0, 7);
  playing();
  deepEqual(reports, []);
  equal(frames.length, 1);
  frames[0]();
  frames[0]();
  playing();
  deepEqual(reports, [[7, "first_frame"]]);
});

test("a queued frame from a closed source cannot mark its replacement ready", () => {
  const { player, frames, reports, cancelled } = harness(true);
  player.open("old.webm", 0, 1);
  player.open("next.webm", 0, 2);
  deepEqual(cancelled, [1]);
  frames[0]();
  deepEqual(reports, []);
  frames[1]();
  deepEqual(reports, [[2, "first_frame"]]);

  player.open("third.webm", 0, 3);
  player.close();
  frames[2]();
  deepEqual(reports, [[2, "first_frame"]]);
});

test("an older browser reports playback start through the fallback", () => {
  const { player, reports, playing } = harness(false);
  playing();
  player.open("clip.webm", 0, 9);
  playing();
  playing();
  player.close();
  playing();
  deepEqual(reports, [[9, "first_frame"]]);
});

test("events from a destroyed HLS instance do not reach its replacement", () => {
  const instances = [];
  class Hls {
    static Events = { ERROR: "error", MANIFEST_PARSED: "manifest" };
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
    destroy() { this.fail(); }
    fail() { this.events.error(null, { fatal: true, details: "frag" }); }
  }
  const { player, reports } = harness(true, Hls);
  player.open("old.m3u8", 0, 1);
  player.open("replacement.m3u8", 0, 2);
  instances[0].fail();
  instances[0].events.manifest();
  deepEqual(reports, []);
  instances[1].events.manifest();
  instances[1].fail();
  deepEqual(reports, [[2, "tracks"], [2, "error"]]);
  player.close();
  deepEqual(reports, [[2, "tracks"], [2, "error"]]);
});
