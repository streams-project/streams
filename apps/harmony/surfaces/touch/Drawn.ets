// The marks and pictures drawn here because the brand has no file for them. Ports of the drawing in
// `parts/Lines.kt`, `parts/Typed.kt`, `parts/Page.kt` and `parts/BellArt.kt` of the Android phone.
//
// None of them turns round with a right to left language, and none has words: the control each one
// stands in says its own.
import { SKIP_ALL } from './Heard';
import { ACCENT, BACK, INK, JOIN } from './Theme';
import { ink, mix, Rgb, rgbOf, turn } from './Mixing';

export enum Drawing {
  PAGE,
  MAST,
  CROSS,
  EYE,
  EYE_SHUT,
  BELL,
}

@ComponentV2
export struct Drawn {
  @Require @Param what: Drawing;
  @Require @Param wide: number;
  @Require @Param high: number;
  /** The colour of its line, one of the brand's, and how much of it shows. */
  @Param colour: string = INK;
  @Param strength: number = 1;
  @Param line: number = 1;

  private pen: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));

  @Monitor('what', 'colour', 'strength', 'high')
  again(): void {
    this.paint();
  }

  private paint(): void {
    const pen = this.pen;
    pen.clearRect(0, 0, this.wide, this.high);
    pen.lineCap = 'round';
    pen.lineJoin = 'round';
    pen.lineWidth = this.line;
    pen.strokeStyle = ink(rgbOf(this.colour), this.strength);
    if (this.what === Drawing.PAGE) {
      this.page(pen);
    } else if (this.what === Drawing.MAST) {
      this.mast(pen);
    } else if (this.what === Drawing.CROSS) {
      this.cross(pen);
    } else if (this.what === Drawing.BELL) {
      this.bell(pen);
    } else {
      this.eye(pen);
    }
  }

  /** A sheet with a folded corner and two lines. `parts/Lines.kt:79-94`. The line stands half inside. */
  private page(pen: CanvasRenderingContext2D): void {
    const in_ = this.line / 2;
    const w = this.wide - this.line;
    const h = this.high - this.line;
    const fold = w * 0.36;
    pen.beginPath();
    pen.moveTo(in_, in_);
    pen.lineTo(in_ + w - fold, in_);
    pen.lineTo(in_ + w, in_ + fold);
    pen.lineTo(in_ + w, in_ + h);
    pen.lineTo(in_, in_ + h);
    pen.closePath();
    for (const at of [0.5, 0.74]) {
      pen.moveTo(in_ + w * 0.26, in_ + h * at);
      pen.lineTo(in_ + w * 0.74, in_ + h * at);
    }
    pen.stroke();
  }

  /** A mast with waves on both sides. `parts/Lines.kt:97-106`. */
  private mast(pen: CanvasRenderingContext2D): void {
    const r = Math.min((this.wide - this.line) / 2, (this.high - this.line) * 0.42);
    const x = this.wide / 2;
    const y = r * 0.9 + this.line / 2;
    const reach = 42 * Math.PI / 180;
    pen.beginPath();
    pen.arc(x, y, r * 0.24, 0, Math.PI * 2);
    pen.stroke();
    for (const far of [0.6, 1]) {
      pen.beginPath();
      pen.arc(x, y, r * far, -reach, reach);
      pen.stroke();
      pen.beginPath();
      pen.arc(x, y, r * far, Math.PI - reach, Math.PI + reach);
      pen.stroke();
    }
    pen.beginPath();
    pen.moveTo(x, y + r * 0.24);
    pen.lineTo(x, this.high - this.line / 2);
    pen.stroke();
  }

  /** `parts/Page.kt:270-281`. */
  private cross(pen: CanvasRenderingContext2D): void {
    const x = this.wide / 2;
    const y = this.high / 2;
    const arm = this.wide * 0.17;
    pen.beginPath();
    pen.moveTo(x - arm, y - arm);
    pen.lineTo(x + arm, y + arm);
    pen.moveTo(x - arm, y + arm);
    pen.lineTo(x + arm, y - arm);
    pen.stroke();
  }

  /** An eye, crossed out while what is typed is hidden. `parts/Typed.kt:149-164`. */
  private eye(pen: CanvasRenderingContext2D): void {
    const s = this.wide / 24;
    pen.lineWidth = 1.8 * s;
    pen.beginPath();
    pen.moveTo(2 * s, 12 * s);
    pen.quadraticCurveTo(12 * s, 0.5 * s, 22 * s, 12 * s);
    pen.quadraticCurveTo(12 * s, 23.5 * s, 2 * s, 12 * s);
    pen.stroke();
    pen.beginPath();
    pen.arc(12 * s, 12 * s, 3.2 * s, 0, Math.PI * 2);
    pen.stroke();
    if (this.what === Drawing.EYE_SHUT) {
      pen.beginPath();
      pen.moveTo(4 * s, 20.5 * s);
      pen.lineTo(20 * s, 3.5 * s);
      pen.stroke();
    }
  }

  /** Light from the top left to the foot of a box. */
  private fall(pen: CanvasRenderingContext2D, colours: Rgb[], left: number, top: number, right: number, foot: number): CanvasGradient {
    const s = this.wide / 100;
    const light = pen.createLinearGradient(left * s, top * s, (right * 0.7 + left * 0.3) * s, foot * s);
    colours.forEach((colour: Rgb, at: number) => light.addColorStop(at / (colours.length - 1), ink(colour)));
    return light;
  }

  /**
   * A bell, for a page with no notices on it: the brand's two colours, their mixes, white and the
   * ground, so a new `brand.json` repaints it. `parts/BellArt.kt:21-95`.
   */
  private bell(pen: CanvasRenderingContext2D): void {
    const s = this.wide / 100;
    const accent = rgbOf(ACCENT);
    const join = rgbOf(JOIN);
    const white = rgbOf(INK);
    const ground = rgbOf(BACK);
    const warm = mix(turn(accent, join, 0.8), join, 0.25);
    const blush = mix(turn(accent, join, 0.42), white, 0.18);
    const dusk = mix(turn(accent, join, 0.7), ground, 0.6);

    const glow = pen.createRadialGradient(50 * s, 48 * s, 0, 50 * s, 48 * s, 56 * s);
    glow.addColorStop(0, ink(warm, 0.42));
    glow.addColorStop(0.5, ink(accent, 0.16));
    glow.addColorStop(1, ink(accent, 0));
    pen.fillStyle = glow;
    pen.beginPath();
    pen.arc(50 * s, 50 * s, 56 * s, 0, Math.PI * 2);
    pen.fill();

    pen.fillStyle = this.fall(pen, [blush, warm, dusk], 40, 72, 60, 90);
    pen.beginPath();
    pen.ellipse(50 * s, 81 * s, 10 * s, 9 * s, 0, 0, Math.PI * 2);
    pen.fill();

    pen.fillStyle = this.fall(pen, [mix(accent, white, 0.28), accent, mix(accent, ground, 0.55)], 15.5, 12, 84.5, 78);
    pen.beginPath();
    pen.moveTo(50 * s, 12 * s);
    pen.bezierCurveTo(66 * s, 13 * s, 75 * s, 24 * s, 75 * s, 40 * s);
    pen.bezierCurveTo(75 * s, 58 * s, 80 * s, 64 * s, 84 * s, 72 * s);
    pen.quadraticCurveTo(86 * s, 78 * s, 80 * s, 78 * s);
    pen.lineTo(20 * s, 78 * s);
    pen.quadraticCurveTo(14 * s, 78 * s, 16 * s, 72 * s);
    pen.bezierCurveTo(20 * s, 64 * s, 25 * s, 58 * s, 25 * s, 40 * s);
    pen.bezierCurveTo(25 * s, 24 * s, 34 * s, 13 * s, 50 * s, 12 * s);
    pen.closePath();
    pen.fill();

    pen.strokeStyle = ink(white, 0.55);
    pen.lineWidth = 4 * s;
    pen.beginPath();
    pen.moveTo(34 * s, 52 * s);
    pen.bezierCurveTo(34 * s, 38 * s, 36 * s, 27 * s, 45 * s, 22 * s);
    pen.stroke();

    this.star(pen, 82 * s, 22 * s, 8 * s, 1);
    this.star(pen, 14 * s, 34 * s, 4.5 * s, 0.8);
  }

  private star(pen: CanvasRenderingContext2D, x: number, y: number, far: number, strength: number): void {
    pen.fillStyle = ink(rgbOf(INK), strength);
    pen.beginPath();
    pen.moveTo(x, y - far);
    pen.quadraticCurveTo(x, y, x + far, y);
    pen.quadraticCurveTo(x, y, x, y + far);
    pen.quadraticCurveTo(x, y, x - far, y);
    pen.quadraticCurveTo(x, y, x, y - far);
    pen.closePath();
    pen.fill();
  }

  build() {
    Canvas(this.pen)
      .width(this.wide)
      .height(this.high)
      .onReady(() => this.paint())
      .accessibilityLevel(SKIP_ALL)
  }
}
