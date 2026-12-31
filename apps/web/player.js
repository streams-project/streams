// The one place that touches the video element and hls.js. It reports facts and decides nothing:
// the core picks every next step. The Rust host calls these functions by name.
(function () {
  "use strict";
  const MAX_RECOVERIES = 2;
  let hls = null;
  let hlsPromise = null;
  let preloadScheduled = false;
  // One element for the life of the page. Browsers let a video start by itself only once a press
  // has touched it, and a play starts after a network answer, so a new element would stay paused.
  const video = document.createElement("video");
  video.playsInline = true;
  let generation = 0;
  let report = function () {};
  let firstFrame = false;
  let frameRequest = null;
  let loaded = false;
  let pendingSeek = null;
  let networkRecoveries = 0;
  let mediaRecoveries = 0;
  // A playing event can precede the first frame submitted for composition.
  const observesFrames = typeof video.requestVideoFrameCallback === "function";
  // True from an open or a play until the film moves, so a start the browser dropped is tried
  // again as soon as there is something to show.
  let wanted = false;
  let lastBucket = -1;
  let desiredRate = 1;

  function applyRate() {
    video.defaultPlaybackRate = desiredRate;
    video.playbackRate = desiredRate;
  }

  function say(event) {
    report(generation, JSON.stringify(event));
  }

  function classOf(detail) {
    const text = String(detail || "");
    if (text.indexOf("manifest") >= 0 || text.indexOf("level") >= 0) return "manifest";
    if (text.indexOf("frag") >= 0) return "segment";
    if (text.indexOf("key") >= 0) return "key";
    return "network";
  }

  function isSubtitleTrack(track) {
    return track && (track.kind === "subtitles" || track.kind === "captions");
  }

  function nativeAudioTracks() {
    const list = video.audioTracks;
    if (!list || !list.length) return [];
    const out = [];
    for (let i = 0; i < list.length; i += 1) {
      const track = list[i];
      out.push({
        id: String(i),
        lang: track.language || undefined,
        label: track.label || undefined,
        selected: Boolean(track.enabled),
      });
    }
    return out;
  }

  function nativeTextTracks() {
    const list = video.textTracks;
    if (!list || !list.length) return [];
    const out = [];
    for (let i = 0; i < list.length; i += 1) {
      const track = list[i];
      if (!isSubtitleTrack(track)) continue;
      out.push({
        id: String(i),
        lang: track.language || undefined,
        label: track.label || undefined,
        selected: track.mode === "showing",
      });
    }
    return out;
  }

  function tracks() {
    const audio = hls
      ? hls.audioTracks.map(function (track, index) {
          return {
            id: String(index),
            lang: track.lang || undefined,
            label: track.name || undefined,
            selected: hls.audioTrack === index,
          };
        })
      : nativeAudioTracks();
    const text = hls
      ? hls.subtitleTracks.map(function (track, index) {
          return {
            id: String(index),
            lang: track.lang || undefined,
            label: track.name || undefined,
            selected: hls.subtitleTrack === index,
          };
        })
      : nativeTextTracks();
    say({ kind: "tracks", audio: audio, text: text });
  }

  function emitPosition(force) {
    if (!loaded) return;
    const current = Number.isFinite(video.currentTime) ? Math.max(0, video.currentTime) : 0;
    const bucket = Math.floor(current * 4);
    if (!force && bucket === lastBucket) return;
    lastBucket = bucket;
    const position = { kind: "position", time_ms: Math.floor(current * 1000) };
    if (Number.isFinite(video.duration) && video.duration > 0) {
      position.duration_ms = Math.floor(video.duration * 1000);
    }
    if (video.videoWidth) position.video_width = video.videoWidth;
    say(position);
  }

  function applySeek(seconds) {
    if (!Number.isFinite(seconds)) return;
    let target = Math.max(0, seconds);
    if (Number.isFinite(video.duration) && video.duration > 0) {
      target = Math.min(target, video.duration);
    }
    video.currentTime = target;
  }

  function reportFirstFrame() {
    if (firstFrame || !loaded) return;
    firstFrame = true;
    say({ kind: "first_frame" });
  }

  function observeFirstFrame() {
    if (!observesFrames) return;
    const request = {};
    frameRequest = request;
    request.id = video.requestVideoFrameCallback(function () {
      if (frameRequest !== request) return;
      frameRequest = null;
      reportFirstFrame();
    });
  }

  function canUseMse() {
    return Boolean(window.MediaSource || window.ManagedMediaSource);
  }

  function loadHls(lowPriority) {
    if (window.Hls) return Promise.resolve(window.Hls);
    if (!canUseMse()) return Promise.resolve(null);
    if (hlsPromise) return hlsPromise;
    hlsPromise = new Promise(function (resolve) {
      const head = document.head || document.documentElement;
      if (!head || typeof document.createElement !== "function") {
        resolve(null);
        return;
      }
      const script = document.createElement("script");
      script.src = "/hls.light.min.js";
      script.async = true;
      if (lowPriority) script.fetchPriority = "low";
      script.onload = function () { resolve(window.Hls || null); };
      script.onerror = function () {
        hlsPromise = null;
        resolve(null);
      };
      head.appendChild(script);
    });
    return hlsPromise;
  }

  // Defer background HLS preload until the first screen's eager artwork has painted so it never
  // competes with Home's first drawing on slow links.
  function preloadAfterPaint() {
    if (preloadScheduled || window.Hls || hlsPromise || !canUseMse()) return;
    preloadScheduled = true;
    const onFrame = typeof window.requestAnimationFrame === "function"
      ? window.requestAnimationFrame.bind(window)
      : function (fn) { setTimeout(fn, 0); };
    const onIdle = typeof window.requestIdleCallback === "function"
      ? function (fn) { window.requestIdleCallback(fn, { timeout: 1500 }); }
      : function (fn) { setTimeout(fn, 0); };

    function kick() {
      onFrame(function () {
        onIdle(function () {
          loadHls(true);
        });
      });
    }

    onFrame(function () {
      if (window.Hls || hlsPromise) return;
      const list = typeof document.querySelectorAll === "function"
        ? document.querySelectorAll('.hero-img, .row img[loading="eager"]')
        : [];
      const pending = [];
      for (let i = 0; i < list.length; i += 1) {
        if (!list[i].complete) pending.push(list[i]);
      }
      if (pending.length === 0) {
        kick();
        return;
      }
      let remaining = pending.length;
      let fired = false;
      function done() {
        if (fired) return;
        fired = true;
        clearTimeout(cap);
        kick();
      }
      const cap = setTimeout(done, 8000);
      function one() {
        remaining -= 1;
        if (remaining <= 0) done();
      }
      for (let i = 0; i < pending.length; i += 1) {
        pending[i].addEventListener("load", one, { once: true });
        pending[i].addEventListener("error", one, { once: true });
      }
    });
  }

  function attachNativeTrackListeners(list) {
    if (!list || typeof list.addEventListener !== "function") return;
    const changed = function () {
      if (loaded && !hls) tracks();
    };
    list.addEventListener("addtrack", changed);
    list.addEventListener("removetrack", changed);
    list.addEventListener("change", changed);
  }

  function listen(element) {
    element.addEventListener("loadedmetadata", function () {
      if (!loaded) return;
      applyRate();
      if (pendingSeek !== null) {
        const target = pendingSeek;
        pendingSeek = null;
        applySeek(target);
      }
      if (!hls) tracks();
      emitPosition(true);
    });
    element.addEventListener("seeked", function () {
      emitPosition(true);
    });
    element.addEventListener("durationchange", function () {
      emitPosition(true);
    });
    element.addEventListener("canplay", function () {
      if (wanted && element.paused) start();
    });
    element.addEventListener("playing", function () {
      wanted = false;
      // Older browsers only provide a playback event.
      if (!observesFrames) reportFirstFrame();
    });
    element.addEventListener("waiting", function () { say({ kind: "stalled" }); });
    element.addEventListener("ended", function () { say({ kind: "ended" }); });
    element.addEventListener("timeupdate", function () { emitPosition(false); });
    element.addEventListener("error", function () {
      if (!loaded) return;
      const code = element.error ? element.error.code : 0;
      say({ kind: "error", class: code === 3 ? "decode" : code === 4 ? "format" : "network" });
    });
    attachNativeTrackListeners(element.audioTracks);
    attachNativeTrackListeners(element.textTracks);
  }

  function close() {
    loaded = false;
    wanted = false;
    pendingSeek = null;
    networkRecoveries = 0;
    mediaRecoveries = 0;
    const request = frameRequest;
    frameRequest = null;
    if (request && typeof video.cancelVideoFrameCallback === "function") {
      video.cancelVideoFrameCallback(request.id);
    }
    const closing = hls;
    hls = null;
    if (closing) closing.destroy();
    video.pause();
    video.removeAttribute("src");
    video.load();
  }

  function unlock() {
    // Loading an open source resets its position and can discard the first seek.
    if (!loaded) video.load();
    else if (wanted && video.paused) start();
  }
  document.addEventListener("pointerdown", unlock, { once: true, capture: true });
  document.addEventListener("keydown", unlock, { once: true, capture: true });

  // Sound needs a press. Without one the film still starts, muted, and the page offers sound.
  function start() {
    wanted = true;
    const asked = video.play();
    if (!asked) return;
    asked.catch(function (why) {
      if (why && why.name === "NotAllowedError" && !video.muted) {
        video.muted = true;
        video.play().catch(function () {});
      }
    });
  }

  function openDirect(url, from) {
    video.src = url;
    applyRate();
    if (from > 0) {
      if (video.readyState >= 1) applySeek(from);
      else pendingSeek = from;
    }
    observeFirstFrame();
    start();
  }

  function attachHls(Hls, url, from) {
    const instance = new Hls({ startPosition: from > 0 ? from : -1, maxBufferLength: 30 });
    hls = instance;
    instance.on(Hls.Events.MANIFEST_PARSED, function () {
      if (hls === instance) tracks();
    });
    instance.on(Hls.Events.ERROR, function (_, data) {
      if (hls !== instance || !data || !data.fatal) return;
      const types = Hls.ErrorTypes || {};
      if (types.NETWORK_ERROR && data.type === types.NETWORK_ERROR && networkRecoveries < MAX_RECOVERIES) {
        networkRecoveries += 1;
        instance.startLoad();
        return;
      }
      if (types.MEDIA_ERROR && data.type === types.MEDIA_ERROR && mediaRecoveries < MAX_RECOVERIES) {
        mediaRecoveries += 1;
        instance.recoverMediaError();
        return;
      }
      say({ kind: "error", class: classOf(data.details) });
    });
    instance.loadSource(url);
    instance.attachMedia(video);
    applyRate();
    observeFirstFrame();
    start();
  }

  listen(video);

  window.webPlayer = {
    attach: function (stage, callback) {
      stage.appendChild(video);
      report = callback;
    },
    detach: function () {
      report = function () {};
    },
    preload: function () { return loadHls(true); },
    preloadAfterPaint: preloadAfterPaint,
    muted: function () { return Boolean(video.muted); },
    setMuted: function (flag) { video.muted = Boolean(flag); },
    unmute: function () { video.muted = false; },
    getVolume: function () { return Math.round((Number.isFinite(video.volume) ? video.volume : 1) * 100); },
    getRate: function () { return Math.round((Number.isFinite(video.playbackRate) ? video.playbackRate : 1) * 100); },
    open: function (url, startMs, stamp) {
      close();
      generation = stamp;
      firstFrame = false;
      loaded = true;
      lastBucket = -1;
      networkRecoveries = 0;
      mediaRecoveries = 0;
      applyRate();
      const from = Number.isFinite(startMs) && startMs > 0 ? startMs / 1000 : 0;
      const streamed = url.split("?")[0].endsWith(".m3u8") || url.indexOf("m3u8") >= 0;
      if (streamed) {
        if (window.Hls) {
          if (window.Hls.isSupported()) {
            attachHls(window.Hls, url, from);
          } else {
            openDirect(url, from);
          }
          return;
        }
        loadHls().then(function (Hls) {
          if (generation !== stamp || !loaded) return;
          if (Hls && Hls.isSupported()) {
            attachHls(Hls, url, from);
          } else if (typeof video.canPlayType !== "function" || video.canPlayType("application/vnd.apple.mpegurl")) {
            openDirect(url, from);
          } else {
            say({ kind: "error", class: "network" });
          }
        });
      } else {
        openDirect(url, from);
      }
    },
    play: start,
    pause: function () {
      wanted = false;
      video.pause();
    },
    seek: function (ms) { applySeek(ms / 1000); },
    rate: function (percent) {
      const value = Number(percent) / 100;
      if (Number.isFinite(value)) {
        desiredRate = Math.max(0.25, Math.min(4, value));
        applyRate();
      }
    },
    volume: function (percent) {
      const value = Number(percent) / 100;
      if (Number.isFinite(value)) video.volume = Math.max(0, Math.min(1, value));
    },
    audio: function (track) {
      if (hls) {
        hls.audioTrack = Number(track);
        tracks();
        return;
      }
      const list = video.audioTracks;
      if (!list || !list.length) return;
      const wantedTrack = String(track);
      for (let i = 0; i < list.length; i += 1) {
        list[i].enabled = String(i) === wantedTrack || String(list[i].id) === wantedTrack;
      }
      tracks();
    },
    text: function (track) {
      if (hls) {
        hls.subtitleTrack = track === null ? -1 : Number(track);
        tracks();
        return;
      }
      const list = video.textTracks;
      if (!list || !list.length) return;
      const wantedTrack = track === null ? null : String(track);
      for (let i = 0; i < list.length; i += 1) {
        if (!isSubtitleTrack(list[i])) continue;
        list[i].mode = wantedTrack !== null && String(i) === wantedTrack ? "showing" : "disabled";
      }
      tracks();
    },
    cueStyle: function (size, color, background) {
      const sizeWord = String(size || "").toLowerCase();
      const fontSize = (sizeWord === "0" || sizeWord === "small")
        ? "80%"
        : (sizeWord === "2" || sizeWord === "large")
          ? "130%"
          : "100%";
      const colorWord = String(color || "").toLowerCase();
      const ink = (colorWord === "#ffff00" || colorWord === "yellow") ? "#ffff00" : "#ffffff";
      const bgWord = String(background || "").toLowerCase();
      const bg = (bgWord === "black" || bgWord === "#000000" || bgWord === "#000")
        ? "rgb(0 0 0 / 90%)"
        : "transparent";
      video.style.setProperty("--cue-size", fontSize);
      video.style.setProperty("--cue-color", ink);
      video.style.setProperty("--cue-bg", bg);
    },
    close: close,
    fullscreen: function () {
      const page = document.documentElement;
      if (document.fullscreenElement) document.exitFullscreen();
      else if (page.requestFullscreen) page.requestFullscreen();
    },
  };
})();
