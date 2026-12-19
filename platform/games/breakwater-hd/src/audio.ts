import { ANOMALIES } from './data/story.js';
import { LOCATION_SURFACE } from './engine/assets_manifest.js';
import { SoundtrackEngine } from './engine/soundtrack.js';
import type { ActId, AudioLineCue, LocationId, ScreenMode } from './types.js';

export interface AudioEventLogEntry {
  time_s: number;
  timeSec: number;
  type: 'vo' | 'sfx' | 'radio_on' | 'radio_off' | 'ambient';
  clipPath: string | null;
  volume: number;
  radioFreq?: number;
}

export class AudioEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private limiter: DynamicsCompressorNode | null = null;
  private musicGain: GainNode | null = null;
  private sfxGain: GainNode | null = null;
  private voGain: GainNode | null = null;
  private duckGain: GainNode | null = null;

  private bufferCache = new Map<string, AudioBuffer>();
  private loadingPaths = new Map<string, Promise<AudioBuffer | null>>();

  private ambientStarted = false;
  private ambientSource: AudioBufferSourceNode | null = null;

  private activeVoSources: AudioBufferSourceNode[] = [];
  private voPlaybackToken = 0;

  private radioNodes: {
    staticSrc: AudioBufferSourceNode | null;
    staticGain: GainNode;
    carrierOsc: OscillatorNode;
    carrierGain: GainNode;
    lfoOsc: OscillatorNode;
    lfoGain: GainNode;
  } | null = null;

  private musicVol = 0.8;
  private sfxVol = 0.9;
  private voVol = 1.0;
  private simTimeSec = 0;
  private soundtrack = new SoundtrackEngine();
  private currentLoc: LocationId = 'foghorn_plaza';

  public events: AudioEventLogEntry[] = [];

  public setSimTime(timeSec: number): void {
    this.simTimeSec = timeSec;
  }

  public clearEvents(): void {
    this.events = [];
  }

  public recordRadioToggle(open: boolean, freqTenths: number): void {
    this.recordEvent(open ? 'radio_on' : 'radio_off', null, 0.22, freqTenths / 10);
  }

  public unlock(): void {
    if (typeof window === 'undefined') {
      return;
    }
    if (!this.ctx) {
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) {
        return;
      }
      this.ctx = new AudioCtx();
      // Studio Master Limiter (-3.0 dBFS threshold so peak never exceeds -2.4 dBFS)
      this.limiter = this.ctx.createDynamicsCompressor();
      this.limiter.threshold.value = -3.0;
      this.limiter.knee.value = 6.0;
      this.limiter.ratio.value = 12.0;
      this.limiter.attack.value = 0.003;
      this.limiter.release.value = 0.15;
      this.limiter.connect(this.ctx.destination);

      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = 1.0;
      this.masterGain.connect(this.limiter);

      this.duckGain = this.ctx.createGain();
      this.duckGain.gain.value = 1.0;
      this.duckGain.connect(this.masterGain);

      this.musicGain = this.ctx.createGain();
      this.musicGain.gain.value = this.musicVol;
      this.musicGain.connect(this.duckGain);

      this.sfxGain = this.ctx.createGain();
      this.sfxGain.gain.value = this.sfxVol;
      this.sfxGain.connect(this.masterGain);

      this.voGain = this.ctx.createGain();
      this.voGain.gain.value = this.voVol;
      this.voGain.connect(this.masterGain);
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }
    if (!this.ambientStarted) {
      this.ambientStarted = true;
      void this.startAmbientLoop();
      if (this.ctx && this.musicGain) {
        this.soundtrack.start(this.ctx, this.musicGain, this.currentLoc);
      }
    }
  }

  public setVolumes(musicPct: number, sfxPct: number, voPct: number): void {
    this.musicVol = Math.max(0, Math.min(1, musicPct / 100));
    this.sfxVol = Math.max(0, Math.min(1, sfxPct / 100));
    this.voVol = Math.max(0, Math.min(1, voPct / 100));
    if (this.ctx) {
      const t = this.ctx.currentTime;
      this.musicGain?.gain.setTargetAtTime(this.musicVol, t, 0.04);
      this.sfxGain?.gain.setTargetAtTime(this.sfxVol, t, 0.04);
      this.voGain?.gain.setTargetAtTime(this.voVol, t, 0.04);
    }
  }

  private async loadBuffer(relPath: string): Promise<AudioBuffer | null> {
    const cached = this.bufferCache.get(relPath);
    if (cached) {
      return cached;
    }
    const existing = this.loadingPaths.get(relPath);
    if (existing) {
      return existing;
    }
    if (!this.ctx) {
      return null;
    }
    const ctx = this.ctx;
    const p = (async () => {
      try {
        const res = await fetch(`./assets/audio/${relPath}`);
        if (!res.ok) {
          return null;
        }
        const arr = await res.arrayBuffer();
        const decoded = await ctx.decodeAudioData(arr);
        this.bufferCache.set(relPath, decoded);
        return decoded;
      } catch {
        return null;
      } finally {
        this.loadingPaths.delete(relPath);
      }
    })();
    this.loadingPaths.set(relPath, p);
    return p;
  }

  private async startAmbientLoop(): Promise<void> {
    const buf = await this.loadBuffer('sfx/ambient_island_loop.mp3');
    if (!buf || !this.ctx || !this.musicGain) {
      return;
    }
    if (this.ambientSource) {
      try {
        this.ambientSource.stop();
      } catch {
        // already stopped
      }
    }
    const src = this.ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;
    const bedGain = this.ctx.createGain();
    bedGain.gain.value = 0.13; // -48.4 LUFS spacious ambient headroom (+20-25 dB below VO)
    src.connect(bedGain);
    bedGain.connect(this.musicGain);
    src.start(0);
    this.ambientSource = src;
    this.recordEvent('ambient', 'assets/audio/sfx/ambient_island_loop.mp3', 0.18);
  }

  public playSfx(name: 'ui_move' | 'ui_select' | 'ui_back' | 'radio_lock' | 'rift_tear'): void {
    const vol = name === 'ui_move' ? 0.45 : 0.78;
    this.recordEvent('sfx', `assets/audio/sfx/${name}.mp3`, vol);
    this.unlock();
    void this.playSfxInternal(name);
  }

  private async playSfxInternal(name: string): Promise<void> {
    const buf = await this.loadBuffer(`sfx/${name}.mp3`);
    if (!buf || !this.ctx || !this.sfxGain) {
      return;
    }
    const src = this.ctx.createBufferSource();
    src.buffer = buf;
    const gain = this.ctx.createGain();
    gain.gain.value = name === 'ui_move' ? 0.45 : 0.78;
    src.connect(gain);
    gain.connect(this.sfxGain);
    src.start(0);
  }

  public playFootstep(location: LocationId = 'foghorn_plaza'): void {
    if (!this.ctx || !this.sfxGain || this.sfxVol <= 0.01) {
      return;
    }
    this.soundtrack.playSurfaceFootstep(this.ctx, this.sfxGain, LOCATION_SURFACE[location]);
  }

  public playTapeWarble(scrubSpeed: number, phaseMatch: number): void {
    if (!this.ctx || !this.sfxGain || this.sfxVol <= 0.01) return;
    this.soundtrack.playTapeWarble(this.ctx, this.sfxGain, scrubSpeed, phaseMatch);
  }

  public playRockPlink(bounceIdx: number): void {
    this.recordEvent('sfx', 'assets/audio/sfx/ui_move.mp3', 0.35);
    if (!this.ctx || !this.sfxGain || this.sfxVol <= 0.01) return;
    this.soundtrack.playRockPlink(this.ctx, this.sfxGain, bounceIdx);
  }

  public playVhsRewind(): void {
    this.recordEvent('sfx', 'assets/audio/sfx/rift_tear.mp3', 0.55);
    if (!this.ctx || !this.sfxGain || this.sfxVol <= 0.01) return;
    this.soundtrack.playVhsRewind(this.ctx, this.sfxGain);
  }

  public playVaultClunk(): void {
    this.recordEvent('sfx', 'assets/audio/sfx/radio_lock.mp3', 0.72);
    if (!this.ctx || !this.sfxGain || this.sfxVol <= 0.01) return;
    this.soundtrack.playVaultClunk(this.ctx, this.sfxGain);
  }

  public stopDialogue(): void {
    this.voPlaybackToken++;
    const ctx = this.ctx;
    for (const src of this.activeVoSources) {
      try {
        if (ctx) {
          src.stop(ctx.currentTime + 0.05);
        } else {
          src.stop();
        }
      } catch {
        // already stopped
      }
    }
    this.activeVoSources = [];
    if (this.ctx && this.duckGain) {
      this.duckGain.gain.setTargetAtTime(1.0, this.ctx.currentTime, 0.35);
    }
  }

  public playNodeDialogue(nodeId: number, cues: AudioLineCue[]): void {
    this.stopDialogue();
    if (cues.length === 0) {
      return;
    }
    cues.forEach((c, idx) => {
      const offsetSec = idx === 0 ? 0 : 2.6;
      this.events.push({
        time_s: Number((this.simTimeSec + offsetSec).toFixed(3)),
        timeSec: Number((this.simTimeSec + offsetSec).toFixed(3)),
        type: 'vo',
        clipPath: `assets/audio/lines/${nodeId}_${c.lineIdx}.mp3`,
        volume: 1.0,
      });
    });
    if (!this.ctx || !this.voGain) {
      return;
    }
    const token = ++this.voPlaybackToken;
    void this.playSequence(token, nodeId, cues);
  }

  private async playSequence(token: number, nodeId: number, cues: AudioLineCue[]): Promise<void> {
    if (!this.ctx || !this.voGain) {
      return;
    }
    if (this.duckGain) {
      // Studio ducking: 0.48x during dialogue VO (attack 0.10s)
      this.duckGain.gain.setTargetAtTime(0.48, this.ctx.currentTime, 0.08);
    }

    let cursorTime = this.ctx.currentTime + 0.02;
    for (const cue of cues) {
      const buf = await this.loadBuffer(`lines/${nodeId}_${cue.lineIdx}.mp3`);
      if (token !== this.voPlaybackToken || !this.ctx || !this.voGain) {
        return;
      }
      if (!buf) {
        continue;
      }
      const startAt = Math.max(cursorTime, this.ctx.currentTime + 0.01);
      const src = this.ctx.createBufferSource();
      src.buffer = buf;

      if (cue.radioFilter) {
        const bp = this.ctx.createBiquadFilter();
        bp.type = 'bandpass';
        bp.frequency.value = 1450;
        bp.Q.value = 1.8;
        src.connect(bp);
        bp.connect(this.voGain);
      } else {
        src.connect(this.voGain);
      }

      src.start(startAt);
      this.activeVoSources.push(src);
      // Match 90.2% rapid conversational cadence (<= 0.08s inter-line gap)
      cursorTime = startAt + buf.duration + 0.08;
    }

    const releaseDelayMs = Math.max(100, (cursorTime - this.ctx.currentTime) * 1000);
    window.setTimeout(() => {
      if (token === this.voPlaybackToken && this.ctx && this.duckGain) {
        this.duckGain.gain.setTargetAtTime(1.0, this.ctx.currentTime, 0.3);
      }
    }, releaseDelayMs);
  }

  public updateRadioSynth(
    active: boolean,
    location: LocationId,
    freqTenths: number,
    loopCount: number,
    act: ActId = 'prologue',
    mode: ScreenMode = 'playing',
  ): void {
    this.currentLoc = location;
    let minDist = 999;
    for (const a of ANOMALIES) {
      if (a.location === location && (!a.ngPlusOnly || loopCount >= 1)) {
        minDist = Math.min(minDist, Math.abs(a.freqTenths - freqTenths));
      }
    }
    const prox = minDist <= 18 ? Math.max(0, 1 - minDist / 18) : 0;
    this.soundtrack.update(this.ctx, location, act, mode, active, prox);

    if (!this.ctx || !this.sfxGain) {
      return;
    }
    if (!active) {
      if (this.radioNodes) {
        const t = this.ctx.currentTime;
        this.radioNodes.staticGain.gain.setTargetAtTime(0, t, 0.05);
        this.radioNodes.carrierGain.gain.setTargetAtTime(0, t, 0.05);
      }
      return;
    }

    if (!this.radioNodes) {
      const staticGain = this.ctx.createGain();
      staticGain.gain.value = 0;
      staticGain.connect(this.sfxGain);

      const carrierOsc = this.ctx.createOscillator();
      carrierOsc.type = 'sine';
      carrierOsc.frequency.value = 420;

      const lfoOsc = this.ctx.createOscillator();
      lfoOsc.type = 'triangle';
      lfoOsc.frequency.value = 4.2;
      const lfoGain = this.ctx.createGain();
      lfoGain.gain.value = 18;
      lfoOsc.connect(lfoGain);
      lfoGain.connect(carrierOsc.frequency);

      const carrierGain = this.ctx.createGain();
      carrierGain.gain.value = 0;
      carrierOsc.connect(carrierGain);
      carrierGain.connect(this.sfxGain);

      carrierOsc.start();
      lfoOsc.start();

      this.radioNodes = {
        staticSrc: null,
        staticGain,
        carrierOsc,
        carrierGain,
        lfoOsc,
        lfoGain,
      };
      void this.attachRadioStaticBuffer();
    }

    const t = this.ctx.currentTime;
    const locked = minDist <= 2;
    const near = minDist <= 14;
    const staticAmt = locked ? 0.06 : near ? 0.14 : 0.24;
    const carrierAmt = locked ? 0.09 : near ? 0.045 * (1 - minDist / 16) : 0.0;
    const beatHz = locked ? 392 : 280 + minDist * 34;

    this.radioNodes.staticGain.gain.setTargetAtTime(staticAmt, t, 0.05);
    this.radioNodes.carrierGain.gain.setTargetAtTime(carrierAmt, t, 0.05);
    this.radioNodes.carrierOsc.frequency.setTargetAtTime(beatHz, t, 0.04);
    this.radioNodes.lfoOsc.frequency.setTargetAtTime(locked ? 2.5 : 8.5, t, 0.05);
  }

  private async attachRadioStaticBuffer(): Promise<void> {
    const buf = await this.loadBuffer('sfx/radio_static_loop.mp3');
    if (!buf || !this.ctx || !this.radioNodes || this.radioNodes.staticSrc) {
      return;
    }
    const src = this.ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;
    src.connect(this.radioNodes.staticGain);
    src.start(0);
    this.radioNodes.staticSrc = src;
  }

  private recordEvent(
    type: AudioEventLogEntry['type'],
    clipPath: string | null,
    volume: number,
    radioFreq?: number,
  ): void {
    const t = Number(this.simTimeSec.toFixed(3));
    this.events.push({ time_s: t, timeSec: t, type, clipPath, volume, radioFreq });
    if (this.events.length > 400) {
      this.events.shift();
    }
  }
}
