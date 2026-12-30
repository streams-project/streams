// The small pictures of the New & Popular pills: a calendar, a flame and a spark, drawn on a square
// of 100 from the brand's two colours, so a new `brand.json` repaints them. A port of
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/parts/PillArt.kt`. They are the same on
// a page that runs from the right.
import { SKIP_ALL } from './Heard';
import { PILL_ART } from './Sizes';
import { ACCENT, INK, JOIN } from './Theme';

/** A colour by its red, green and blue, each from 0 to 1. */
class Tone {
  readonly red: number;
  readonly green: number;
  readonly blue: number;

  constructor(red: number, green: number, blue: number) {
    this.red = red;
    this.green = green;
    this.blue = blue;
  }
}

function toneOf(colour: string): Tone {
  const at = (from: number): number => Number.parseInt(colour.substring(from, from + 2), 16) / 255;
  return new Tone(at(1), at(3), at(5));
}

function painted(of: Tone): string {
  const part = (value: number): string => Math.round(value * 255).toString();
  return 'rgb(' + part(of.red) + ',' + part(of.green) + ',' + part(of.blue) + ')';
}

/** A colour part of the way from one to another. */
function mix(from: Tone, to: Tone, part: number): Tone {
  return new Tone(
    from.red + (to.red - from.red) * part,
    from.green + (to.green - from.green) * part,
    from.blue + (to.blue - from.blue) * part,
  );
}

/** The hue in turns, the strength and the brightness of a colour. */
function wheel(of: Tone): number[] {
  const most = Math.max(of.red, of.green, of.blue);
  const span = most - Math.min(of.red, of.green, of.blue);
  let hue = 0;
  if (span > 0) {
    if (most === of.red) {
      hue = (of.green - of.blue) / span / 6;
    } else if (most === of.green) {
      hue = ((of.blue - of.red) / span + 2) / 6;
    } else {
      hue = ((of.red - of.green) / span + 4) / 6;
    }
  }
  return [hue - Math.floor(hue), most === 0 ? 0 : span / most, most];
}

/** Part of the way round the colour wheel by its short way, so blue and red pass through violet and pink. */
function turn(from: Tone, to: Tone, part: number): Tone {
  const a = wheel(from);
  const b = wheel(to);
  let way = b[0] - a[0];
  if (way > 0.5) {
    way -= 1;
  } else if (way < -0.5) {
    way += 1;
  }
  const hue = a[0] + way * part;
  const strength = a[1] + (b[1] - a[1]) * part;
  const bright = a[2] + (b[2] - a[2]) * part;
  const at = (hue - Math.floor(hue)) * 6;
  const one = (shift: number): number => {
    const k = (shift + at) % 6;
    return bright - bright * strength * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return new Tone(one(5), one(3), one(1));
}

const BLUE: Tone = toneOf(ACCENT);
const RED: Tone = toneOf(JOIN);
const WHITE: Tone = toneOf(INK);
const WARM: Tone = mix(turn(BLUE, RED, 0.8), RED, 0.25);
const HOT: Tone = mix(RED, WHITE, 0.12);
const PALE: Tone = mix(BLUE, WHITE, 0.55);
const BLUSH: Tone = mix(turn(BLUE, RED, 0.42), WHITE, 0.18);

@ComponentV2
export struct PillPicture {
  /** `calendar`, `flame` or `spark`, as `pillArt` in `NewLines.ts` names them. */
  @Require @Param art: string;

  private pen: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  @Monitor('art')
  again(): void {
    this.paint();
  }

  private paint(): void {
    const pen = this.pen;
    pen.clearRect(0, 0, PILL_ART, PILL_ART);
    pen.save();
    pen.scale(PILL_ART / 100, PILL_ART / 100);
    if (this.art === 'calendar') {
      this.calendar(pen);
    } else if (this.art === 'flame') {
      this.flame(pen);
    } else {
      this.spark(pen);
    }
    pen.restore();
  }

  /** Light from the top left to the foot, the same on every picture so they read as one set. */
  private fall(pen: CanvasRenderingContext2D, colours: Tone[], left: number, top: number, right: number, foot: number): CanvasGradient {
    const light = pen.createLinearGradient(left, top, right * 0.7 + left * 0.3, foot);
    colours.forEach((colour: Tone, at: number) => light.addColorStop(at / (colours.length - 1), painted(colour)));
    return light;
  }

  /** The outline of a box whose corners are round by so much. */
  private box(pen: CanvasRenderingContext2D, left: number, top: number, right: number, foot: number, by: number): void {
    const quarter = Math.PI / 2;
    pen.beginPath();
    pen.arc(right - by, top + by, by, -quarter, 0);
    pen.arc(right - by, foot - by, by, 0, quarter);
    pen.arc(left + by, foot - by, by, quarter, quarter * 2);
    pen.arc(left + by, top + by, by, quarter * 2, quarter * 3);
    pen.closePath();
  }

  private calendar(pen: CanvasRenderingContext2D): void {
    this.box(pen, 14, 20, 86, 88, 11);
    pen.fillStyle = this.fall(pen, [WHITE, PALE], 14, 20, 86, 88);
    pen.fill();
    // Its head: the same outline as far down as 40.
    const quarter = Math.PI / 2;
    pen.beginPath();
    pen.arc(75, 31, 11, -quarter, 0);
    pen.lineTo(86, 40);
    pen.lineTo(14, 40);
    pen.arc(25, 31, 11, quarter * 2, quarter * 3);
    pen.closePath();
    pen.fillStyle = this.fall(pen, [BLUSH, WARM], 14, 20, 86, 40);
    pen.fill();
    pen.fillStyle = painted(mix(BLUE, WHITE, 0.2));
    for (const x of [30, 64]) {
      this.box(pen, x, 11, x + 7, 29, 3.5);
      pen.fill();
    }
    pen.fillStyle = ACCENT;
    pen.beginPath();
    pen.moveTo(42, 50);
    pen.lineTo(42, 78);
    pen.lineTo(65, 64);
    pen.closePath();
    pen.fill();
  }

  private flame(pen: CanvasRenderingContext2D): void {
    pen.fillStyle = this.fall(pen, [HOT, turn(RED, BLUE, 0.2), WARM], 18, 8, 82, 92);
    pen.beginPath();
    pen.moveTo(52, 8);
    pen.bezierCurveTo(56, 28, 82, 36, 82, 60);
    pen.bezierCurveTo(82, 80, 68, 92, 50, 92);
    pen.bezierCurveTo(32, 92, 18, 80, 18, 60);
    pen.bezierCurveTo(18, 48, 24, 40, 32, 34);
    pen.bezierCurveTo(32, 42, 36, 46, 40, 46);
    pen.bezierCurveTo(48, 38, 46, 20, 52, 8);
    pen.closePath();
    pen.fill();
    const light = pen.createLinearGradient(50, 48, 50, 88);
    light.addColorStop(0, INK);
    light.addColorStop(1, painted(mix(WARM, WHITE, 0.45)));
    pen.fillStyle = light;
    pen.beginPath();
    pen.moveTo(52, 48);
    pen.bezierCurveTo(54, 57, 66, 60, 66, 72);
    pen.bezierCurveTo(66, 81, 59, 86, 50, 86);
    pen.bezierCurveTo(41, 86, 34, 81, 34, 72);
    pen.bezierCurveTo(34, 62, 49, 60, 52, 48);
    pen.closePath();
    pen.fill();
  }

  private spark(pen: CanvasRenderingContext2D): void {
    pen.fillStyle = this.fall(pen, [mix(BLUE, WHITE, 0.4), BLUE, WARM], 8, 10, 80, 94);
    pen.beginPath();
    pen.moveTo(44, 10);
    pen.quadraticCurveTo(48, 50, 80, 54);
    pen.quadraticCurveTo(48, 58, 44, 94);
    pen.quadraticCurveTo(40, 58, 8, 54);
    pen.quadraticCurveTo(40, 50, 44, 10);
    pen.closePath();
    pen.fill();
    pen.fillStyle = painted(BLUSH);
    pen.beginPath();
    pen.moveTo(78, 6);
    pen.quadraticCurveTo(79, 23, 94, 24);
    pen.quadraticCurveTo(79, 25, 78, 42);
    pen.quadraticCurveTo(77, 25, 62, 24);
    pen.quadraticCurveTo(77, 23, 78, 6);
    pen.closePath();
    pen.fill();
  }

  build() {
    Canvas(this.pen)
      .width(PILL_ART)
      .height(PILL_ART)
      .onReady(() => this.paint())
      .accessibilityLevel(SKIP_ALL)
  }
}
