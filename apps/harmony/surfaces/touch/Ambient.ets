// The colour a main page takes from its billboard, and how it answers the page's scroll.
// A direct port of `apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Ambient.kt`
// and `apps/apple/Sources/SurfacesPhone/browse/Ambient.swift`, using identical IEEE-754 arithmetic
// so the same hero picture produces the exact same two ambient colours on all three phone apps.
import { COLOUR_GONE, COLOUR_WHOLE, HEADER_BLACK, HEADER_CLEAR } from './Sizes';

const START_LIGHT: number = 0.011;
const END_LIGHT: number = 0.040;
const MOST_COLOUR: number = 0.45;
const MOST_LIFT: number = 3.0;

export class Rgb {
  readonly r: number;
  readonly g: number;
  readonly b: number;

  constructor(r: number, g: number, b: number) {
    this.r = r;
    this.g = g;
    this.b = b;
  }
}

function roundByte(unit: number): number {
  const whole = Math.floor(unit * 255.0 + 0.5);
  return whole < 0 ? 0 : (whole > 255 ? 255 : whole);
}

function twoHex(value: number): string {
  const held = value < 0 ? 0 : (value > 255 ? 255 : Math.floor(value));
  const text = held.toString(16);
  return text.length < 2 ? '0' + text : text;
}

export function hexOfRgb(rgb: Rgb): string {
  return '#' + twoHex(rgb.r) + twoHex(rgb.g) + twoHex(rgb.b);
}

export function parseHexRgb(hex: string): Rgb {
  const clean = hex.startsWith('#') ? hex.substring(1) : hex;
  if (clean.length !== 6) {
    return new Rgb(0, 0, 0);
  }
  const r = Number.parseInt(clean.substring(0, 2), 16);
  const g = Number.parseInt(clean.substring(2, 4), 16);
  const b = Number.parseInt(clean.substring(4, 6), 16);
  return new Rgb(Number.isNaN(r) ? 0 : r, Number.isNaN(g) ? 0 : g, Number.isNaN(b) ? 0 : b);
}

function srgbToLinear(v: number): number {
  return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
}

function linearToSrgb(v: number): number {
  const l = v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v);
  return l <= 0.0031308 ? l * 12.92 : 1.055 * Math.pow(l, 1.0 / 2.4) - 0.055;
}

/**
 * Deterministic 12-bin chroma-weighted dominant hue extraction over RGBA bytes.
 * Identical to `pickHeroColor` (`Ambient.kt`) and `pickHeroRgb` (`Ambient.swift`).
 */
export function pickHeroRgb(pixels: Uint8Array): Rgb {
  const count = Math.floor(pixels.length / 4);
  if (count <= 0) {
    return new Rgb(0, 0, 0);
  }
  const hues: number[][] = [];
  for (let h = 0; h < 12; h++) {
    hues.push([0.0, 0.0, 0.0, 0.0]);
  }
  let sumR = 0.0;
  let sumG = 0.0;
  let sumB = 0.0;
  for (let i = 0; i < count; i++) {
    const r = pixels[i * 4] / 255.0;
    const g = pixels[i * 4 + 1] / 255.0;
    const b = pixels[i * 4 + 2] / 255.0;
    sumR += r;
    sumG += g;
    sumB += b;
    const most = Math.max(r, g, b);
    const least = Math.min(r, g, b);
    const colour = most - least;
    if (colour <= 0.0) {
      continue;
    }
    let sixth: number;
    if (most === r) {
      sixth = (g - b) / colour;
      if (sixth < 0.0) {
        sixth += 6.0;
      }
    } else if (most === g) {
      sixth = (b - r) / colour + 2.0;
    } else {
      sixth = (r - g) / colour + 4.0;
    }
    let hue = Math.floor(sixth * 2.0) % 12;
    if (hue < 0) {
      hue = 0;
    } else if (hue > 11) {
      hue = 11;
    }
    hues[hue][0] += colour;
    hues[hue][1] += r * colour;
    hues[hue][2] += g * colour;
    hues[hue][3] += b * colour;
  }
  let best = hues[0];
  for (let h = 1; h < 12; h++) {
    if (hues[h][0] > best[0]) {
      best = hues[h];
    }
  }
  if (best[0] / count < 0.01) {
    return new Rgb(roundByte(sumR / count), roundByte(sumG / count), roundByte(sumB / count));
  }
  return new Rgb(roundByte(best[1] / best[0]), roundByte(best[2] / best[0]), roundByte(best[3] / best[0]));
}

/** Holds `rgb` to `light` relative luminance and quiet chroma (`<= 0.45`). */
export function ambientRgb(rgb: Rgb, light: number): Rgb {
  const r = rgb.r / 255.0;
  const g = rgb.g / 255.0;
  const b = rgb.b / 255.0;
  const most = Math.max(r, g, b);
  const least = Math.min(r, g, b);
  if (most <= 0.0) {
    return new Rgb(0, 0, 0);
  }
  const strength = (most - least) / most;
  const keep = strength > MOST_COLOUR ? MOST_COLOUR / strength : 1.0;
  const lr = srgbToLinear(most - (most - r) * keep);
  const lg = srgbToLinear(most - (most - g) * keep);
  const lb = srgbToLinear(most - (most - b) * keep);
  const lum = 0.2126 * lr + 0.7152 * lg + 0.0722 * lb;
  if (lum <= 0.0) {
    return new Rgb(0, 0, 0);
  }
  const by = Math.min(light / lum, MOST_LIFT);
  return new Rgb(
    roundByte(linearToSrgb(lr * by)),
    roundByte(linearToSrgb(lg * by)),
    roundByte(linearToSrgb(lb * by)),
  );
}

/** The start and end ambient hex colours for a hero picture. */
export function ambientSides(rgb: Rgb): [string, string] {
  return [hexOfRgb(ambientRgb(rgb, START_LIGHT)), hexOfRgb(ambientRgb(rgb, END_LIGHT))];
}

/** How much of the page's ambient colour has faded out on scroll (0..1 across 120..520 vp). */
export function colourGone(scrollY: number): number {
  const share = (scrollY - COLOUR_WHOLE) / (COLOUR_GONE - COLOUR_WHOLE);
  return share < 0 ? 0 : (share > 1 ? 1 : share);
}

/** How solid the pinned header's black plate is on scroll (0..1 across 52..200 vp). */
export function headerAlpha(scrollY: number): number {
  const share = (scrollY - HEADER_CLEAR) / (HEADER_BLACK - HEADER_CLEAR);
  return share < 0 ? 0 : (share > 1 ? 1 : share);
}
