import type { ActId, LocationId, ScreenMode } from '../types.js';
import type { SurfaceKind } from './assets_manifest.js';

interface SynthTheme {
  notesHz: number[];
  cutoffHz: number;
  detuneCents: number;
  wave: OscillatorType;
  subGain: number;
}

const THEMES: Record<LocationId, SynthTheme> = {
  ferry_cove: { notesHz: [110.0, 164.81, 246.94, 261.63], cutoffHz: 620, detuneCents: 9, wave: 'sawtooth', subGain: 0.14 },
  sea_caves: { notesHz: [46.25, 92.5, 138.59, 220.0], cutoffHz: 420, detuneCents: 14, wave: 'triangle', subGain: 0.24 },
  foghorn_plaza: { notesHz: [73.42, 146.83, 220.0, 329.63], cutoffHz: 710, detuneCents: 8, wave: 'sawtooth', subGain: 0.16 },
  relay_viaduct: { notesHz: [82.41, 164.81, 246.94, 369.99], cutoffHz: 560, detuneCents: 11, wave: 'triangle', subGain: 0.18 },
  pine_ridge: { notesHz: [98.0, 146.83, 220.0, 293.66], cutoffHz: 590, detuneCents: 10, wave: 'sawtooth', subGain: 0.15 },
  signal_tower: { notesHz: [65.41, 130.81, 196.0, 311.13], cutoffHz: 840, detuneCents: 16, wave: 'sawtooth', subGain: 0.20 },
  breakwater_bunker: { notesHz: [61.74, 123.47, 185.0, 293.66], cutoffHz: 480, detuneCents: 12, wave: 'triangle', subGain: 0.22 },
  keepers_vault: { notesHz: [55.0, 110.0, 220.0, 415.3], cutoffHz: 940, detuneCents: 15, wave: 'sine', subGain: 0.24 },
};

// Warm golden felt-piano major-7th arpeggio notes (Fmaj7 -> Cmaj7) for Callum Flashback
const FLASHBACK_NOTES_HZ = [174.61, 220.0, 261.63, 329.63];

/**
 * Adaptive real-time generative Web Audio synth score calibrated to `audio_craft.json` studio LUFS/LRA:
 * - quiet_exploration (-48.4 LUFS, spacious ambient pad)
 * - dialogue_walk_and_talk (0.48x ducking for +20..25 dB clear VO)
 * - radio_tuning / rift_climax / memory_flashback (felt piano LRA ~3.9 LU) / epilogue (soft high shelf)
 * + surface-specific footsteps, rock-skip plinks, tape-scrub warble, vault clunk, and VHS whip rewind.
 */
export class SoundtrackEngine {
  private started = false;
  private currentLoc: LocationId = 'foghorn_plaza';
  private padFilter: BiquadFilterNode | null = null;
  private epilogueShelf: BiquadFilterNode | null = null;
  private padMaster: GainNode | null = null;
  private oscA: OscillatorNode[] = [];
  private oscB: OscillatorNode[] = [];

  public start(ctx: AudioContext, musicBus: GainNode, loc: LocationId): void {
    if (this.started) {
      return;
    }
    this.started = true;
    this.currentLoc = loc;

    const theme = THEMES[loc];
    const master = ctx.createGain();
    master.gain.value = 0.085;
    master.connect(musicBus);
    this.padMaster = master;

    const shelf = ctx.createBiquadFilter();
    shelf.type = 'highshelf';
    shelf.frequency.value = 3500;
    shelf.gain.value = 0;
    shelf.connect(master);
    this.epilogueShelf = shelf;

    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.value = theme.cutoffHz;
    filter.Q.value = 1.4;
    filter.connect(shelf);
    this.padFilter = filter;

    // Gentle lo-fi analog tape flutter LFO
    const flutterLfo = ctx.createOscillator();
    flutterLfo.type = 'sine';
    flutterLfo.frequency.value = 0.38;
    const flutterDepth = ctx.createGain();
    flutterDepth.gain.value = 3.2;
    flutterLfo.connect(flutterDepth);
    flutterLfo.start();

    theme.notesHz.forEach((hz, idx) => {
      const voiceGain = ctx.createGain();
      voiceGain.gain.value = idx === 0 ? theme.subGain : 0.085;
      voiceGain.connect(filter);

      const o1 = ctx.createOscillator();
      o1.type = idx === 0 ? 'triangle' : theme.wave;
      o1.frequency.value = hz;
      o1.detune.value = -theme.detuneCents;
      flutterDepth.connect(o1.detune);
      o1.connect(voiceGain);
      o1.start();

      const o2 = ctx.createOscillator();
      o2.type = idx === 0 ? 'sine' : theme.wave;
      o2.frequency.value = hz;
      o2.detune.value = theme.detuneCents;
      flutterDepth.connect(o2.detune);
      o2.connect(voiceGain);
      o2.start();

      this.oscA.push(o1);
      this.oscB.push(o2);
    });
  }

  public update(
    ctx: AudioContext | null,
    loc: LocationId,
    act: ActId,
    mode: ScreenMode,
    radioOpen: boolean,
    radioIntensity: number,
  ): void {
    if (!ctx || !this.started || !this.padFilter || !this.padMaster || !this.epilogueShelf) {
      return;
    }
    const t = ctx.currentTime;
    const isFlashback = act === 'flashback';
    const isEpilogue = mode === 'epilogue' || mode === 'loop_twist';
    const isClimax = loc === 'keepers_vault' || (loc === 'sea_caves' && radioIntensity > 0.6);

    if (loc !== this.currentLoc || isFlashback) {
      this.currentLoc = loc;
      const targetNotes = isFlashback ? FLASHBACK_NOTES_HZ : THEMES[loc].notesHz;
      targetNotes.forEach((hz, idx) => {
        if (this.oscA[idx]) this.oscA[idx].frequency.setTargetAtTime(hz, t, 0.75);
        if (this.oscB[idx]) this.oscB[idx].frequency.setTargetAtTime(hz, t, 0.75);
      });
    }

    const theme = THEMES[this.currentLoc];
    const cutoff = isFlashback
      ? 780
      : isClimax
        ? 1150
        : theme.cutoffHz + (radioOpen ? 240 * radioIntensity : 0);
    const masterGain = isFlashback ? 0.14 : isClimax ? 0.16 : isEpilogue ? 0.11 : radioOpen ? 0.065 : 0.085;
    const shelfDb = isEpilogue || isFlashback ? -11.0 : isClimax ? 2.5 : -2.0;

    this.padFilter.frequency.setTargetAtTime(cutoff, t, 0.35);
    this.padMaster.gain.setTargetAtTime(masterGain, t, 0.25);
    this.epilogueShelf.gain.setTargetAtTime(shelfDb, t, 0.4);
  }

  public playSurfaceFootstep(ctx: AudioContext, sfxBus: GainNode, surface: SurfaceKind): void {
    const t = ctx.currentTime;
    const gain = ctx.createGain();
    gain.connect(sfxBus);

    const dur = surface === 'wet_stone' ? 0.09 : surface === 'gravel' ? 0.08 : 0.055;
    const len = Math.floor(ctx.sampleRate * dur);
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const ch = buf.getChannelData(0);
    for (let i = 0; i < len; i++) {
      const env = Math.pow(1 - i / len, surface === 'gravel' ? 1.4 : 2.3);
      const grit = surface === 'gravel' && i % 97 < 24 ? 1.5 : 1.0;
      ch[i] = (Math.random() * 2 - 1) * env * grit * 0.32;
    }
    const noise = ctx.createBufferSource();
    noise.buffer = buf;

    const filter = ctx.createBiquadFilter();
    filter.type = 'bandpass';
    switch (surface) {
      case 'wood':
        filter.frequency.value = 260 + Math.random() * 70;
        filter.Q.value = 2.0;
        gain.gain.value = 0.16;
        this.addLowBody(ctx, gain, 138, 0.045);
        break;
      case 'wet_stone':
        filter.frequency.value = 1850 + Math.random() * 420;
        filter.Q.value = 2.4;
        gain.gain.value = 0.14;
        this.addLowBody(ctx, gain, 220, 0.03);
        break;
      case 'cobble':
        filter.frequency.value = 680 + Math.random() * 140;
        filter.Q.value = 1.9;
        gain.gain.value = 0.15;
        break;
      case 'gravel':
        filter.frequency.value = 1550 + Math.random() * 350;
        filter.Q.value = 1.2;
        gain.gain.value = 0.15;
        break;
      case 'metal':
        filter.frequency.value = 980 + Math.random() * 180;
        filter.Q.value = 3.2;
        gain.gain.value = 0.14;
        this.addLowBody(ctx, gain, 415, 0.055);
        break;
    }

    noise.connect(filter);
    filter.connect(gain);
    noise.start(t);
  }

  public playTapeWarble(ctx: AudioContext, sfxBus: GainNode, scrubSpeed: number, phaseMatch: number): void {
    const t = ctx.currentTime;
    const osc = ctx.createOscillator();
    const og = ctx.createGain();
    osc.type = 'triangle';
    const baseHz = 210 + phaseMatch * 240 + Math.abs(scrubSpeed) * 95;
    osc.frequency.setValueAtTime(baseHz, t);
    osc.frequency.linearRampToValueAtTime(baseHz * (scrubSpeed >= 0 ? 1.12 : 0.88), t + 0.09);
    og.gain.setValueAtTime(0.08, t);
    og.gain.exponentialRampToValueAtTime(0.001, t + 0.11);
    osc.connect(og);
    og.connect(sfxBus);
    osc.start(t);
    osc.stop(t + 0.12);
  }

  public playRockPlink(ctx: AudioContext, sfxBus: GainNode, bounceIdx: number): void {
    const t = ctx.currentTime;
    const osc = ctx.createOscillator();
    const og = ctx.createGain();
    osc.type = 'sine';
    const hz = 580 + bounceIdx * 115;
    osc.frequency.setValueAtTime(hz, t);
    osc.frequency.exponentialRampToValueAtTime(hz * 1.42, t + 0.06);
    og.gain.setValueAtTime(0.16, t);
    og.gain.exponentialRampToValueAtTime(0.001, t + 0.12);
    osc.connect(og);
    og.connect(sfxBus);
    osc.start(t);
    osc.stop(t + 0.13);
  }

  public playVhsRewind(ctx: AudioContext, sfxBus: GainNode): void {
    const t = ctx.currentTime;
    const dur = 0.42;
    const len = Math.floor(ctx.sampleRate * dur);
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const ch = buf.getChannelData(0);
    for (let i = 0; i < len; i++) {
      const env = Math.sin((i / len) * Math.PI);
      ch[i] = (Math.random() * 2 - 1) * env * 0.35;
    }
    const noise = ctx.createBufferSource();
    noise.buffer = buf;
    const bp = ctx.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.setValueAtTime(2400, t);
    bp.frequency.exponentialRampToValueAtTime(340, t + dur);
    bp.Q.value = 1.8;
    const g = ctx.createGain();
    g.gain.value = 0.42;
    noise.connect(bp);
    bp.connect(g);
    g.connect(sfxBus);
    noise.start(t);
  }

  public playVaultClunk(ctx: AudioContext, sfxBus: GainNode): void {
    const t = ctx.currentTime;
    this.addLowBody(ctx, sfxBus, 92, 0.24);
    const osc = ctx.createOscillator();
    const og = ctx.createGain();
    osc.type = 'triangle';
    osc.frequency.setValueAtTime(523.25, t + 0.06);
    og.gain.setValueAtTime(0.16, t + 0.06);
    og.gain.exponentialRampToValueAtTime(0.001, t + 0.55);
    osc.connect(og);
    og.connect(sfxBus);
    osc.start(t + 0.06);
    osc.stop(t + 0.58);
  }

  private addLowBody(ctx: AudioContext, dst: GainNode, hz: number, dur: number): void {
    const t = ctx.currentTime;
    const osc = ctx.createOscillator();
    const og = ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(hz, t);
    osc.frequency.exponentialRampToValueAtTime(Math.max(45, hz * 0.45), t + dur);
    og.gain.setValueAtTime(0.22, t);
    og.gain.exponentialRampToValueAtTime(0.001, t + dur);
    osc.connect(og);
    og.connect(dst);
    osc.start(t);
    osc.stop(t + dur + 0.01);
  }
}
