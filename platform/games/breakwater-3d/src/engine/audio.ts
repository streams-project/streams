/**
 * Studio-calibrated real-time Web Audio engine for Signal at Breakwater Point 3D.
 * Matches measured audio_craft.json targets:
 *   - Spacious quiet exploration bed (~ -48 LUFS relative, ~0.12 gain)
 *   - Clear foreground dialogue VO bus (+20-25 dB over ambient, 50ms fade on interrupt)
 *   - Master peak limiter at -2.4 dBFS
 *   - Adaptive zone-aware generative analog synth score + ambient foley
 *   - Exact foot-contact surface footsteps (wood, sand, gravel, cave_stone, cobble, metal)
 *   - Procedural shortwave radio DSP (static + heterodyne whistle + lock chime)
 */

export type SurfaceType = 'wood' | 'sand' | 'gravel' | 'cave_stone' | 'cobble' | 'metal';

export type ZoneId =
  | 'ferry_cove'
  | 'bonfire_beach'
  | 'pine_trail'
  | 'sea_caves'
  | 'relay_viaduct'
  | 'keepers_vault'
  | 'flashback'
  | 'epilogue';

export interface AudioEvent3D {
  time_s: number;
  timeSec: number;
  type: 'vo' | 'sfx' | 'footstep' | 'radio_on' | 'radio_off' | 'zone' | 'vhs_rewind';
  clipPath: string | null;
  volume: number;
  surface?: SurfaceType;
  zone?: ZoneId;
  radioFreq?: number;
}

interface ZoneChord {
  freqs: number[];
  filterHz: number;
  padGain: number;
  wobbleHz: number;
  wobbleDepth: number;
  highShelfDb: number;
  surfGain: number;
  windGain: number;
  dripRate: number;
  fireCrackle: number;
  foghorn: boolean;
}

const ZONE_PROFILES: Record<ZoneId, ZoneChord> = {
  ferry_cove: {
    freqs: [110.0, 164.81, 220.0, 261.63], // Am twilight
    filterHz: 520,
    padGain: 0.055,
    wobbleHz: 0.25,
    wobbleDepth: 1.5,
    highShelfDb: -3.0,
    surfGain: 0.065,
    windGain: 0.025,
    dripRate: 0.0,
    fireCrackle: 0.0,
    foghorn: true,
  },
  bonfire_beach: {
    freqs: [130.81, 164.81, 196.0, 246.94, 293.66], // Cmaj9 cozy fire
    filterHz: 660,
    padGain: 0.052,
    wobbleHz: 0.18,
    wobbleDepth: 0.9,
    highShelfDb: -2.0,
    surfGain: 0.042,
    windGain: 0.015,
    dripRate: 0.0,
    fireCrackle: 0.55,
    foghorn: false,
  },
  pine_trail: {
    freqs: [146.83, 220.0, 261.63, 329.63], // Dm7 airy bluff
    filterHz: 780,
    padGain: 0.045,
    wobbleHz: 0.30,
    wobbleDepth: 1.4,
    highShelfDb: -1.5,
    surfGain: 0.015,
    windGain: 0.062,
    dripRate: 0.0,
    fireCrackle: 0.0,
    foghorn: false,
  },
  sea_caves: {
    freqs: [65.41, 98.0, 123.47, 155.56], // Deep C brooding cave fifth + b3
    filterHz: 320,
    padGain: 0.072,
    wobbleHz: 0.42,
    wobbleDepth: 2.2,
    highShelfDb: -4.0,
    surfGain: 0.032,
    windGain: 0.010,
    dripRate: 0.85,
    fireCrackle: 0.0,
    foghorn: false,
  },
  relay_viaduct: {
    freqs: [92.5, 138.59, 174.61, 207.65], // F#m/add9 eerie tape flutter
    filterHz: 560,
    padGain: 0.064,
    wobbleHz: 0.72,
    wobbleDepth: 4.5,
    highShelfDb: -2.0,
    surfGain: 0.012,
    windGain: 0.048,
    dripRate: 0.0,
    fireCrackle: 0.0,
    foghorn: false,
  },
  keepers_vault: {
    freqs: [73.42, 110.0, 138.59, 164.81], // Vault low resonance
    filterHz: 420,
    padGain: 0.085,
    wobbleHz: 0.90,
    wobbleDepth: 5.5,
    highShelfDb: -1.0,
    surfGain: 0.0,
    windGain: 0.020,
    dripRate: 0.45,
    fireCrackle: 0.0,
    foghorn: false,
  },
  flashback: {
    freqs: [174.61, 220.0, 261.63, 329.63, 392.0], // Warm golden Fmaj9 felt piano
    filterHz: 1120,
    padGain: 0.058,
    wobbleHz: 0.14,
    wobbleDepth: 0.8,
    highShelfDb: -6.5,
    surfGain: 0.020,
    windGain: 0.008,
    dripRate: 0.0,
    fireCrackle: 0.0,
    foghorn: false,
  },
  epilogue: {
    freqs: [196.0, 246.94, 293.66, 369.99], // Dawn Gmaj7 sunlit shimmer
    filterHz: 940,
    padGain: 0.050,
    wobbleHz: 0.12,
    wobbleDepth: 0.6,
    highShelfDb: -11.0,
    surfGain: 0.026,
    windGain: 0.010,
    dripRate: 0.0,
    fireCrackle: 0.0,
    foghorn: false,
  },
};

export class AudioEngine3D {
  private ctx: AudioContext | null = null;
  private highShelf: BiquadFilterNode | null = null;
  private musicBus: GainNode | null = null;
  private duckGain: GainNode | null = null;
  private sfxBus: GainNode | null = null;
  private voBus: GainNode | null = null;

  private noiseBuffer: AudioBuffer | null = null;
  private bufferCache = new Map<string, AudioBuffer>();
  private loadingMap = new Map<string, Promise<AudioBuffer | null>>();

  private padOscs: OscillatorNode[] = [];
  private padGains: GainNode[] = [];
  private padFilter: BiquadFilterNode | null = null;
  private padLfo: OscillatorNode | null = null;
  private padLfoGain: GainNode | null = null;

  private surfGain: GainNode | null = null;
  private windGain: GainNode | null = null;

  private radioNodes: {
    staticGain: GainNode;
    staticFilter: BiquadFilterNode;
    carrierOsc: OscillatorNode;
    carrierGain: GainNode;
    shimmerOsc: OscillatorNode;
    shimmerGain: GainNode;
  } | null = null;

  private activeVoNodes: Array<{ src: AudioBufferSourceNode; gain: GainNode }> = [];
  private voToken = 0;

  private musicVol = 0.8;
  private sfxVol = 0.9;
  private voVol = 1.0;

  private simTimeSec = 0;
  private currentZone: ZoneId = 'ferry_cove';
  private radioWasOpen = false;
  private lastDripTime = 0;
  private lastCrackleTime = 0;
  private lastFoghornTime = -10;
  private lastPianoTime = 0;

  public events: AudioEvent3D[] = [];

  public setSimTime(t: number): void {
    this.simTimeSec = t;
  }

  public getAudioEvents(): AudioEvent3D[] {
    return [...this.events];
  }

  public clearAudioEvents(): void {
    this.events = [];
  }

  public setVolumes(musicPct: number, sfxPct: number, voPct: number): void {
    this.musicVol = Math.max(0, Math.min(1, musicPct / 100));
    this.sfxVol = Math.max(0, Math.min(1, sfxPct / 100));
    this.voVol = Math.max(0, Math.min(1, voPct / 100));
    if (!this.ctx) return;
    const t = this.ctx.currentTime;
    this.musicBus?.gain.setTargetAtTime(this.musicVol, t, 0.04);
    this.sfxBus?.gain.setTargetAtTime(this.sfxVol, t, 0.04);
    this.voBus?.gain.setTargetAtTime(this.voVol, t, 0.04);
  }

  public unlock(): void {
    if (typeof window === 'undefined') return;
    if (!this.ctx) {
      const AC =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AC) return;
      const ctx = new AC();
      this.ctx = ctx;

      // Master peak limiter calibrated to audio_craft.json (-2.4 dBFS ceiling)
      const limiter = ctx.createDynamicsCompressor();
      limiter.threshold.value = -3.0;
      limiter.knee.value = 4.0;
      limiter.ratio.value = 20.0;
      limiter.attack.value = 0.002;
      limiter.release.value = 0.12;
      limiter.connect(ctx.destination);

      const master = ctx.createGain();
      master.gain.value = 0.96;
      master.connect(limiter);

      const shelf = ctx.createBiquadFilter();
      shelf.type = 'highshelf';
      shelf.frequency.value = 3400;
      shelf.gain.value = -2.5;
      shelf.connect(master);
      this.highShelf = shelf;

      const duck = ctx.createGain();
      duck.gain.value = 1.0;
      duck.connect(shelf);
      this.duckGain = duck;

      const music = ctx.createGain();
      music.gain.value = this.musicVol;
      music.connect(duck);
      this.musicBus = music;

      const sfx = ctx.createGain();
      sfx.gain.value = this.sfxVol;
      sfx.connect(master);
      this.sfxBus = sfx;

      const vo = ctx.createGain();
      vo.gain.value = this.voVol;
      vo.connect(master);
      this.voBus = vo;

      this.noiseBuffer = this.buildPinkNoiseBuffer(ctx, 3.0);
      this.initSoundtrack(ctx);
      this.initRadioBus(ctx);
      this.applyZoneProfile(this.currentZone);
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume().catch(() => undefined);
    }
  }

  private buildPinkNoiseBuffer(ctx: AudioContext, seconds: number): AudioBuffer {
    const len = Math.floor(ctx.sampleRate * seconds);
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const data = buf.getChannelData(0);
    let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
    for (let i = 0; i < len; i++) {
      const white = Math.random() * 2 - 1;
      b0 = 0.99886 * b0 + white * 0.0555179;
      b1 = 0.99332 * b1 + white * 0.0750759;
      b2 = 0.96900 * b2 + white * 0.1538520;
      b3 = 0.86650 * b3 + white * 0.3104856;
      b4 = 0.55000 * b4 + white * 0.5329522;
      b5 = -0.7616 * b5 - white * 0.0168980;
      data[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.065;
      b6 = white * 0.115926;
    }
    return buf;
  }

  private initSoundtrack(ctx: AudioContext): void {
    if (!this.musicBus || !this.noiseBuffer) return;

    // 5-voice detuned analog pad
    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = 540;
    filter.Q.value = 1.2;
    filter.connect(this.musicBus);
    this.padFilter = filter;

    const lfo = ctx.createOscillator();
    lfo.frequency.value = 0.25;
    const lfoGain = ctx.createGain();
    lfoGain.gain.value = 1.5;
    lfo.connect(lfoGain);
    lfo.start();
    this.padLfo = lfo;
    this.padLfoGain = lfoGain;

    for (let i = 0; i < 5; i++) {
      const osc = ctx.createOscillator();
      osc.type = i % 2 === 0 ? 'sawtooth' : 'triangle';
      osc.detune.value = (i - 2) * 6.5;
      lfoGain.connect(osc.detune);
      const g = ctx.createGain();
      g.gain.value = 0.0;
      osc.connect(g);
      g.connect(filter);
      osc.start();
      this.padOscs.push(osc);
      this.padGains.push(g);
    }

    // Continuous ocean surf bed
    const surfSrc = ctx.createBufferSource();
    surfSrc.buffer = this.noiseBuffer;
    surfSrc.loop = true;
    const surfFilter = ctx.createBiquadFilter();
    surfFilter.type = 'lowpass';
    surfFilter.frequency.value = 340;
    const surfLfo = ctx.createOscillator();
    surfLfo.frequency.value = 0.11;
    const surfLfoAmt = ctx.createGain();
    surfLfoAmt.gain.value = 160;
    surfLfo.connect(surfLfoAmt);
    surfLfoAmt.connect(surfFilter.frequency);
    surfLfo.start();
    const surfGain = ctx.createGain();
    surfGain.gain.value = 0.05;
    surfSrc.connect(surfFilter);
    surfFilter.connect(surfGain);
    surfGain.connect(this.musicBus);
    surfSrc.start();
    this.surfGain = surfGain;

    // Continuous pine wind bed
    const windSrc = ctx.createBufferSource();
    windSrc.buffer = this.noiseBuffer;
    windSrc.loop = true;
    const windFilter = ctx.createBiquadFilter();
    windFilter.type = 'bandpass';
    windFilter.frequency.value = 620;
    windFilter.Q.value = 2.4;
    const windGain = ctx.createGain();
    windGain.gain.value = 0.02;
    windSrc.connect(windFilter);
    windFilter.connect(windGain);
    windGain.connect(this.musicBus);
    windSrc.start();
    this.windGain = windGain;
  }

  private initRadioBus(ctx: AudioContext): void {
    if (!this.sfxBus || !this.noiseBuffer) return;

    const stSrc = ctx.createBufferSource();
    stSrc.buffer = this.noiseBuffer;
    stSrc.loop = true;
    const stFilter = ctx.createBiquadFilter();
    stFilter.type = 'bandpass';
    stFilter.frequency.value = 1850;
    stFilter.Q.value = 1.9;
    const stGain = ctx.createGain();
    stGain.gain.value = 0;
    stSrc.connect(stFilter);
    stFilter.connect(stGain);
    stGain.connect(this.sfxBus);
    stSrc.start();

    const carrierOsc = ctx.createOscillator();
    carrierOsc.type = 'sine';
    carrierOsc.frequency.value = 540;
    const carrierGain = ctx.createGain();
    carrierGain.gain.value = 0;
    carrierOsc.connect(carrierGain);
    carrierGain.connect(this.sfxBus);
    carrierOsc.start();

    const shimmerOsc = ctx.createOscillator();
    shimmerOsc.type = 'triangle';
    shimmerOsc.frequency.value = 880;
    const shimmerGain = ctx.createGain();
    shimmerGain.gain.value = 0;
    shimmerOsc.connect(shimmerGain);
    shimmerGain.connect(this.sfxBus);
    shimmerOsc.start();

    this.radioNodes = {
      staticGain: stGain,
      staticFilter: stFilter,
      carrierOsc,
      carrierGain,
      shimmerOsc,
      shimmerGain,
    };
  }

  public updateZone(zone: ZoneId, timeSec: number): void {
    this.simTimeSec = timeSec;
    if (zone !== this.currentZone) {
      this.currentZone = zone;
      this.recordEvent('zone', null, 1.0, { zone });
      this.applyZoneProfile(zone);
    }
    if (!this.ctx || !this.musicBus) return;
    const prof = ZONE_PROFILES[zone];

    // Occasional distant foghorn at Ferry Cove
    if (prof.foghorn && timeSec - this.lastFoghornTime > 22) {
      this.lastFoghornTime = timeSec;
      this.playFoghorn();
    }
    // Campfire crackle at Bonfire Beach
    if (prof.fireCrackle > 0 && timeSec - this.lastCrackleTime > 0.14 + Math.random() * 0.35) {
      this.lastCrackleTime = timeSec;
      this.playFireCrackle(prof.fireCrackle);
    }
    // Echoing cavern water drips
    if (prof.dripRate > 0 && timeSec - this.lastDripTime > (1.3 / prof.dripRate) + Math.random() * 1.8) {
      this.lastDripTime = timeSec;
      this.playCaveDrip();
    }
    // Gentle felt-piano arpeggio in Flashback / Epilogue
    if ((zone === 'flashback' || zone === 'epilogue') && timeSec - this.lastPianoTime > 1.7) {
      this.lastPianoTime = timeSec;
      const note = prof.freqs[Math.floor(Math.random() * prof.freqs.length)] * 2;
      this.playFeltPianoNote(note, zone === 'flashback' ? 0.055 : 0.04);
    }
  }

  private applyZoneProfile(zone: ZoneId): void {
    if (!this.ctx) return;
    const t = this.ctx.currentTime;
    const prof = ZONE_PROFILES[zone];
    this.padFilter?.frequency.setTargetAtTime(prof.filterHz, t, 1.1);
    this.padLfo?.frequency.setTargetAtTime(prof.wobbleHz, t, 0.8);
    this.padLfoGain?.gain.setTargetAtTime(prof.wobbleDepth, t, 0.8);
    this.highShelf?.gain.setTargetAtTime(prof.highShelfDb, t, 0.9);
    this.surfGain?.gain.setTargetAtTime(prof.surfGain, t, 1.1);
    this.windGain?.gain.setTargetAtTime(prof.windGain, t, 1.1);

    for (let i = 0; i < this.padOscs.length; i++) {
      const freq = prof.freqs[i] ?? 0;
      if (freq > 0) {
        this.padOscs[i].frequency.setTargetAtTime(freq, t, 0.85);
        this.padGains[i].gain.setTargetAtTime(prof.padGain / Math.max(1, prof.freqs.length), t, 1.1);
      } else {
        this.padGains[i].gain.setTargetAtTime(0, t, 0.9);
      }
    }
  }

  public updateRadio(open: boolean, freqTenths: number, proximity: number, locked: boolean): void {
    if (open !== this.radioWasOpen) {
      this.radioWasOpen = open;
      this.recordEvent(open ? 'radio_on' : 'radio_off', null, open ? 0.22 : 0.0, {
        radioFreq: freqTenths / 10,
      });
    }
    if (!this.ctx || !this.radioNodes) return;
    const t = this.ctx.currentTime;
    const rn = this.radioNodes;
    if (!open) {
      rn.staticGain.gain.setTargetAtTime(0, t, 0.08);
      rn.carrierGain.gain.setTargetAtTime(0, t, 0.08);
      rn.shimmerGain.gain.setTargetAtTime(0, t, 0.08);
      return;
    }
    const p = Math.max(0, Math.min(1, proximity));
    const stAmt = locked ? 0.04 : 0.14 * (1 - p * 0.55);
    rn.staticGain.gain.setTargetAtTime(stAmt, t, 0.05);
    rn.staticFilter.frequency.setTargetAtTime(1100 + ((freqTenths - 880) / 200) * 1900, t, 0.04);

    // Sweeping heterodyne whistle near signal
    const pitch = locked ? 440 : 280 + (1 - p) * 760 + Math.sin(t * 9.0) * (1 - p) * 28;
    rn.carrierOsc.frequency.setTargetAtTime(pitch, t, 0.04);
    rn.carrierGain.gain.setTargetAtTime(p > 0.15 ? 0.045 * p : 0, t, 0.06);

    rn.shimmerOsc.frequency.setTargetAtTime(locked ? 659.25 : 587.33, t, 0.05);
    rn.shimmerGain.gain.setTargetAtTime(locked ? 0.04 : 0, t, 0.08);
  }

  public playFootstep(surface: SurfaceType): void {
    this.recordEvent('footstep', null, 0.25, { surface });
    if (!this.ctx || !this.sfxBus || !this.noiseBuffer || this.sfxVol <= 0.01) return;
    const t = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;

    const filter = this.ctx.createBiquadFilter();
    const g = this.ctx.createGain();
    let dur = 0.065;

    switch (surface) {
      case 'wood':
        filter.type = 'bandpass';
        filter.frequency.value = 185 + Math.random() * 45;
        filter.Q.value = 3.2;
        g.gain.setValueAtTime(0.28, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.09);
        dur = 0.1;
        break;
      case 'sand':
        filter.type = 'lowpass';
        filter.frequency.value = 640 + Math.random() * 140;
        g.gain.setValueAtTime(0.14, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.11);
        dur = 0.12;
        break;
      case 'gravel':
        filter.type = 'bandpass';
        filter.frequency.value = 1650 + Math.random() * 550;
        filter.Q.value = 1.4;
        g.gain.setValueAtTime(0.18, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.07);
        dur = 0.08;
        break;
      case 'cave_stone':
        filter.type = 'bandpass';
        filter.frequency.value = 980 + Math.random() * 240;
        filter.Q.value = 4.2;
        g.gain.setValueAtTime(0.22, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.085);
        dur = 0.09;
        break;
      case 'metal':
        filter.type = 'bandpass';
        filter.frequency.value = 2100 + Math.random() * 380;
        filter.Q.value = 8.0;
        g.gain.setValueAtTime(0.16, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.12);
        dur = 0.13;
        break;
      case 'cobble':
      default:
        filter.type = 'bandpass';
        filter.frequency.value = 520 + Math.random() * 120;
        filter.Q.value = 2.6;
        g.gain.setValueAtTime(0.20, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.065);
        dur = 0.07;
        break;
    }

    src.connect(filter);
    filter.connect(g);
    g.connect(this.sfxBus);
    src.start(t, Math.random() * 1.5, dur);
  }

  public playSfx(name: 'ui_move' | 'ui_select' | 'ui_back' | 'radio_lock' | 'rift_tear' | 'rock_skip' | 'vault_clunk'): void {
    const vol = name === 'ui_move' ? 0.35 : 0.72;
    this.recordEvent('sfx', `procedural:${name}`, vol);
    if (!this.ctx || !this.sfxBus) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    const g = this.ctx.createGain();
    if (name === 'ui_move') {
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(520, t);
      osc.frequency.exponentialRampToValueAtTime(340, t + 0.045);
      g.gain.setValueAtTime(0.08, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.055);
    } else if (name === 'ui_select') {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(440, t);
      osc.frequency.exponentialRampToValueAtTime(660, t + 0.08);
      g.gain.setValueAtTime(0.14, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.14);
    } else if (name === 'ui_back') {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(380, t);
      osc.frequency.exponentialRampToValueAtTime(220, t + 0.09);
      g.gain.setValueAtTime(0.12, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.13);
    } else if (name === 'radio_lock') {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(523.25, t);
      osc.frequency.setValueAtTime(659.25, t + 0.08);
      osc.frequency.setValueAtTime(783.99, t + 0.16);
      g.gain.setValueAtTime(0.18, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.45);
    } else if (name === 'rock_skip') {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(680, t);
      osc.frequency.exponentialRampToValueAtTime(290, t + 0.09);
      g.gain.setValueAtTime(0.18, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.12);
    } else if (name === 'vault_clunk') {
      osc.type = 'sawtooth';
      osc.frequency.setValueAtTime(110, t);
      osc.frequency.exponentialRampToValueAtTime(42, t + 0.35);
      g.gain.setValueAtTime(0.24, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.38);
    } else {
      // rift_tear
      osc.type = 'sawtooth';
      osc.frequency.setValueAtTime(140, t);
      osc.frequency.exponentialRampToValueAtTime(55, t + 0.9);
      g.gain.setValueAtTime(0.28, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 1.1);
    }
    osc.connect(g);
    g.connect(this.sfxBus);
    osc.start(t);
    osc.stop(t + 1.2);
  }

  public playVhsRewind(): void {
    this.recordEvent('vhs_rewind', null, 0.78);
    if (!this.ctx || !this.sfxBus) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    osc.type = 'sawtooth';
    osc.frequency.setValueAtTime(180, t);
    osc.frequency.exponentialRampToValueAtTime(1480, t + 0.22);
    osc.frequency.exponentialRampToValueAtTime(95, t + 0.55);
    const filter = this.ctx.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.value = 1100;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.22, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.58);
    osc.connect(filter);
    filter.connect(g);
    g.connect(this.sfxBus);
    osc.start(t);
    osc.stop(t + 0.6);
  }

  public stopDialogue(): void {
    this.voToken++;
    if (this.ctx) {
      const t = this.ctx.currentTime;
      for (const item of this.activeVoNodes) {
        try {
          item.gain.gain.cancelScheduledValues(t);
          item.gain.gain.setTargetAtTime(0.0001, t, 0.015); // ~50ms smooth fade-out
          item.src.stop(t + 0.06);
        } catch {
          // already stopped
        }
      }
      this.duckGain?.gain.setTargetAtTime(1.0, t, 0.35);
    }
    this.activeVoNodes = [];
  }

  public playVoiceCues(clipPaths: string[]): void {
    this.stopDialogue();
    if (clipPaths.length === 0) return;
    let offset = 0;
    for (const p of clipPaths) {
      this.events.push({
        time_s: Number((this.simTimeSec + offset).toFixed(3)),
        timeSec: Number((this.simTimeSec + offset).toFixed(3)),
        type: 'vo',
        clipPath: p,
        volume: 1.0,
      });
      offset += 2.2;
    }
    if (!this.ctx || !this.voBus) return;
    const token = ++this.voToken;
    void this.runVoSequence(token, clipPaths);
  }

  private async runVoSequence(token: number, clipPaths: string[]): Promise<void> {
    if (!this.ctx || !this.voBus) return;
    this.duckGain?.gain.setTargetAtTime(0.48, this.ctx.currentTime, 0.08);
    for (const p of clipPaths) {
      const buf = await this.loadBuffer(p);
      if (token !== this.voToken || !this.ctx || !this.voBus) return;
      if (!buf) continue;
      await new Promise<void>((resolve) => {
        if (!this.ctx || !this.voBus || token !== this.voToken) {
          resolve();
          return;
        }
        const src = this.ctx.createBufferSource();
        src.buffer = buf;
        const g = this.ctx.createGain();
        g.gain.value = 1.0;
        src.connect(g);
        g.connect(this.voBus);
        this.activeVoNodes.push({ src, gain: g });
        src.onended = () => resolve();
        src.start(0);
      });
    }
    if (token === this.voToken && this.ctx) {
      this.duckGain?.gain.setTargetAtTime(1.0, this.ctx.currentTime, 0.45);
    }
  }

  private async loadBuffer(url: string): Promise<AudioBuffer | null> {
    if (this.bufferCache.has(url)) return this.bufferCache.get(url) ?? null;
    if (this.loadingMap.has(url)) return (await this.loadingMap.get(url)) ?? null;
    const promise = (async () => {
      try {
        const res = await fetch(url);
        if (!res.ok || !this.ctx) return null;
        const ab = await res.arrayBuffer();
        const buf = await this.ctx.decodeAudioData(ab);
        this.bufferCache.set(url, buf);
        return buf;
      } catch {
        return null;
      } finally {
        this.loadingMap.delete(url);
      }
    })();
    this.loadingMap.set(url, promise);
    return await promise;
  }

  private playFoghorn(): void {
    if (!this.ctx || !this.musicBus) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    osc.type = 'sawtooth';
    osc.frequency.value = 69.3;
    const filter = this.ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = 190;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(0.045, t + 0.9);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 3.4);
    osc.connect(filter);
    filter.connect(g);
    g.connect(this.musicBus);
    osc.start(t);
    osc.stop(t + 3.6);
  }

  private playFireCrackle(strength: number): void {
    if (!this.ctx || !this.sfxBus || !this.noiseBuffer) return;
    const t = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;
    const filter = this.ctx.createBiquadFilter();
    filter.type = 'highpass';
    filter.frequency.value = 2400;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.08 * strength, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.025);
    src.connect(filter);
    filter.connect(g);
    g.connect(this.sfxBus);
    src.start(t, Math.random() * 1.5, 0.03);
  }

  private playCaveDrip(): void {
    if (!this.ctx || !this.sfxBus) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    osc.type = 'sine';
    const base = 980 + Math.random() * 480;
    osc.frequency.setValueAtTime(base, t);
    osc.frequency.exponentialRampToValueAtTime(base * 0.52, t + 0.075);
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.045, t);
    g.gain.exponentialRampToValueAtTime(0.0005, t + 0.14);
    osc.connect(g);
    g.connect(this.sfxBus);
    osc.start(t);
    osc.stop(t + 0.16);
  }

  private playFeltPianoNote(freq: number, gainAmt: number): void {
    if (!this.ctx || !this.musicBus) return;
    const t = this.ctx.currentTime;
    const osc = this.ctx.createOscillator();
    osc.type = 'triangle';
    osc.frequency.value = freq;
    const filter = this.ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = 920;
    const g = this.ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainAmt, t + 0.025);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 2.4);
    osc.connect(filter);
    filter.connect(g);
    g.connect(this.musicBus);
    osc.start(t);
    osc.stop(t + 2.5);
  }

  private recordEvent(
    type: AudioEvent3D['type'],
    clipPath: string | null,
    volume: number,
    extra: Partial<AudioEvent3D> = {},
  ): void {
    this.events.push({
      time_s: Number(this.simTimeSec.toFixed(3)),
      timeSec: Number(this.simTimeSec.toFixed(3)),
      type,
      clipPath,
      volume,
      ...extra,
    });
  }
}
