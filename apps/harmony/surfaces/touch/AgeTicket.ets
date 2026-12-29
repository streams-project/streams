// A title's age mark, drawn as a cinema ticket. A port of
// `apps/android/surfaces/shared/src/main/kotlin/streams/shared/AgeTicket.kt` and its `AgeInk.kt`.
//
// The eight colours are the mark's own and not the brand's: a green ticket means the same thing in
// every app this is built into, so none of them is in `brand.json`. The server picks the tone; only a
// tone newer than this build falls to grey, which is what "not rated" wears.
import { PathShape } from '@kit.ArkUI';
import { AgeMark } from '../../contract/contract';
import { TICKET_BESIDE, TICKET_CORNER, TICKET_HIGH, TICKET_LEAST, TICKET_NOTCH } from './Sizes';
import {
  INK, TICKET_BLUE, TICKET_DARK_RED, TICKET_GREEN, TICKET_GREY, TICKET_INK, TICKET_ORANGE, TICKET_PINK, TICKET_RED,
  TICKET_YELLOW,
} from './Theme';

/** `AgeInk.kt:13-27`. */
export function ticketFill(tone: string): string {
  switch (tone) {
    case 'green': return TICKET_GREEN;
    case 'yellow': return TICKET_YELLOW;
    case 'orange': return TICKET_ORANGE;
    case 'pink': return TICKET_PINK;
    case 'red': return TICKET_RED;
    case 'dark_red': return TICKET_DARK_RED;
    case 'blue': return TICKET_BLUE;
    default: return TICKET_GREY;
  }
}

export function ticketInk(tone: string): string {
  return tone === 'green' || tone === 'yellow' || tone === 'orange' || tone === 'pink' ? TICKET_INK : INK;
}

@ComponentV2
export struct AgeTicket {
  @Require @Param mark: AgeMark;
  /** The label's type size. Every other measurement is a share of it. */
  @Require @Param em: number;

  private wide(): number {
    const label = this.getUIContext().getMeasureUtils().measureTextSize({
      textContent: this.mark.label, fontSize: this.em, fontWeight: FontWeight.Bolder,
    });
    const word = this.getUIContext().px2vp(Number(label.width));
    return Math.max(this.em * TICKET_LEAST, word + this.em * TICKET_BESIDE * 2);
  }

  /** A crisp rectangle with a half round notch out of each short side, in real pixels. */
  private edgePath(): string {
    const px = (vp: number): number => this.getUIContext().vp2px(vp);
    const w = px(this.wide());
    const h = px(this.em * TICKET_HIGH);
    const c = px(TICKET_CORNER);
    const n = px(this.em * TICKET_NOTCH);
    const mid = h / 2;
    return `M${c} 0 L${w - c} 0 A${c} ${c} 0 0 1 ${w} ${c} L${w} ${mid - n} A${n} ${n} 0 0 0 ${w} ${mid + n} ` +
      `L${w} ${h - c} A${c} ${c} 0 0 1 ${w - c} ${h} L${c} ${h} A${c} ${c} 0 0 1 0 ${h - c} ` +
      `L0 ${mid + n} A${n} ${n} 0 0 0 0 ${mid - n} L0 ${c} A${c} ${c} 0 0 1 ${c} 0 Z`;
  }

  build() {
    Stack() {
      Text(this.mark.label)
        .fontSize(this.em)
        .fontWeight(FontWeight.Bolder)
        .fontColor(ticketInk(this.mark.tone))
        .maxLines(1)
        // A label is a certificate and not a sentence: `12+` keeps its sign on the right.
        .direction(Direction.Ltr)
    }
    .width(this.wide())
    .height(this.em * TICKET_HIGH)
    .backgroundColor(ticketFill(this.mark.tone))
    .clipShape(new PathShape({ commands: this.edgePath() }))
  }
}
