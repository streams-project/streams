// A line to type in, its name in it until something is typed and small above it after. A port of
// `parts/Typed.kt` of the Android phone.
import { LengthMetrics } from '@kit.ArkUI';
import { Seen } from '../../ports/Ports';
import { Drawing, Drawn } from './Drawn';
import { SKIP_ALL } from './Heard';
import { QUIET } from './Page';
import { argb, brandFont, CORNER_BUTTON, CORNER_FIELD, INK, JOIN, round } from './Theme';
import { sized } from './Words';
import {
  EYE, EYE_BOX, TYPED_EDGE, TYPED_EDGE_HERE, TYPED_HIGH, TYPED_LIFT_MS, TYPED_RISE, TYPED_SIDE,
  TYPED_SINK, TYPED_SMALLER, TYPED_TYPE,
} from './Sizes';

@ComponentV2
export struct Typed {
  @Require @Param seen: Seen;
  @Require @Param name: string;
  @Param text: string = '';
  @Param kind: InputType = InputType.Normal;
  /** What the system may fill it with. */
  @Param fill: ContentType | undefined = undefined;
  /** Why what was typed was not taken: the edge turns to the warning colour and a reader is told. */
  @Param wrong: string = '';
  @Param last: boolean = false;
  /** The words of the way to see a password, and to hide it. With none this is not a password. */
  @Param show: string = '';
  @Param hide: string = '';
  @Event change: (value: string) => void = () => {};
  @Event submit: () => void = () => {};

  @Local here: boolean = false;
  @Local open: boolean = false;

  private raised(): boolean {
    return this.here || this.text.length > 0;
  }

  private edge(): string {
    if (this.wrong.length > 0) {
      return JOIN;
    }
    return this.here ? INK : argb(INK, 0.35);
  }

  build() {
    Row() {
      Stack({ alignContent: Alignment.Start }) {
        Text(this.name)
          .fontFamily(brandFont(this.seen))
          .fontColor(QUIET)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .fontSize(sized(this.seen, this.raised() ? TYPED_TYPE - TYPED_SMALLER : TYPED_TYPE))
          .translate({ y: this.raised() ? -TYPED_RISE : 0 })
          .animation({ duration: TYPED_LIFT_MS })
          .accessibilityLevel(SKIP_ALL)
        TextInput({ text: this.text })
          .fontFamily(brandFont(this.seen))
          .fontSize(sized(this.seen, TYPED_TYPE))
          .fontColor(INK)
          .caretColor(INK)
          .type(this.show.length > 0 && !this.open ? InputType.Password : this.kind)
          .showPasswordIcon(false)
          .contentType(this.fill)
          .enterKeyType(this.last ? EnterKeyType.Done : EnterKeyType.Next)
          .width('100%')
          .height('100%')
          .padding(0)
          .textAlign(TextAlign.Start)
          .backgroundColor(argb(INK, 0))
          .translate({ y: this.raised() ? TYPED_SINK : 0 })
          .onFocus(() => {
            this.here = true;
          })
          .onBlur(() => {
            this.here = false;
          })
          .onChange((value: string) => this.change(value))
          .onSubmit(() => {
            if (this.last) {
              this.submit();
            }
          })
          .accessibilityText(this.name)
          .accessibilityDescription(this.wrong)
      }
      .layoutWeight(1)
      .height('100%')

      if (this.show.length > 0) {
        Stack() {
          Drawn({ what: this.open ? Drawing.EYE : Drawing.EYE_SHUT, wide: EYE, high: EYE })
        }
        .width(EYE_BOX)
        .height(EYE_BOX)
        .borderRadius(round(CORNER_BUTTON, EYE_BOX))
        .onClick(() => {
          this.open = !this.open;
        })
        .accessibilityGroup(true)
        .accessibilityText(this.open ? this.hide : this.show)
      }
    }
    .width('100%')
    .height(TYPED_HIGH)
    .padding({ start: LengthMetrics.vp(TYPED_SIDE), end: LengthMetrics.vp(this.show.length > 0 ? 0 : TYPED_SIDE) })
    .backgroundColor(argb(INK, 0.08))
    .border({ width: this.here || this.wrong.length > 0 ? TYPED_EDGE_HERE : TYPED_EDGE, color: this.edge() })
    .borderRadius(CORNER_FIELD)
    .alignItems(VerticalAlign.Center)
  }
}
