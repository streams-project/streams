// Colours mixed from the brand's own, for the pictures this family draws itself. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/parts/Mixing.kt`.

/** A colour by its red, green and blue, each from 0 to 1. */
export class Rgb {
  readonly red: number;
  readonly green: number;
  readonly blue: number;

  constructor(red: number, green: number, blue: number) {
    this.red = red;
    this.green = green;
    this.blue = blue;
  }
}

/** One of the brand's colours, which `Theme.ets` writes as `#rrggbb`. */
export function rgbOf(colour: string): Rgb {
  const at = (from: number): number => Number.parseInt(colour.substring(from, from + 2), 16) / 255;
  return new Rgb(at(1), at(3), at(5));
}

/** As a canvas takes it. */
export function ink(of: Rgb, alpha: number = 1): string {
  const part = (value: number): string => Math.round(Math.max(0, Math.min(1, value)) * 255).toString();
  return 'rgba(' + part(of.red) + ',' + part(of.green) + ',' + part(of.blue) + ',' + alpha.toString() + ')';
}

/** Part of the way from one to another, by their red, green and blue. */
export function mix(from: Rgb, to: Rgb, part: number): Rgb {
  return new Rgb(
    from.red + (to.red - from.red) * part,
    from.green + (to.green - from.green) * part,
    from.blue + (to.blue - from.blue) * part,
  );
}

/** The hue in turns, the strength and the brightness of a colour. */
function wheel(of: Rgb): number[] {
  const most = Math.max(of.red, of.green, of.blue);
  const span = most - Math.min(of.red, of.green, of.blue);
  let hue = 0;
  if (span === 0) {
    hue = 0;
  } else if (most === of.red) {
    hue = (of.green - of.blue) / span / 6;
  } else if (most === of.green) {
    hue = ((of.blue - of.red) / span + 2) / 6;
  } else {
    hue = ((of.red - of.green) / span + 4) / 6;
  }
  return [hue - Math.floor(hue), most === 0 ? 0 : span / most, most];
}

function fromWheel(hue: number, strength: number, bright: number): Rgb {
  const at = (hue - Math.floor(hue)) * 6;
  const one = (shift: number): number => {
    const k = (shift + at) % 6;
    return bright - bright * strength * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return new Rgb(one(5), one(3), one(1));
}

/**
 * Part of the way round the colour wheel by its short way. Blue and red mixed straight are a dull
 * mauve; this way they pass through violet and pink.
 */
export function turn(from: Rgb, to: Rgb, part: number): Rgb {
  const a = wheel(from);
  const b = wheel(to);
  let way = b[0] - a[0];
  if (way > 0.5) {
    way -= 1;
  } else if (way < -0.5) {
    way += 1;
  }
  return fromWheel(a[0] + way * part, a[1] + (b[1] - a[1]) * part, a[2] + (b[2] - a[2]) * part);
}
