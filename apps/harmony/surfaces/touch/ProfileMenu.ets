import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, Profile } from '../../contract/contract';
import { enterProfileAction, signOutAction } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { SKIP_ALL } from './Heard';
import { ICON_LOCKED } from './Icons';
import { BAR_BOX, BAR_FACE, BAR_ICON, CARD_PAD, GRID_TITLE_TYPE, ROW_GAP, ROW_NAME_TYPE } from './Sizes';
import { ACCENT, CORNER_CARD, CORNER_FIELD, INK, JOIN, MUTED, PLATE, RAISED } from './Theme';
import { fill, word } from './Words';

@ComponentV2
export struct ProfilePin {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param person: Profile;
  @Event cancel: () => void = () => {};

  @Local pin: string = '';
  @Local feedback: string = '';
  @Local submittedAt: number = -1;

  @Monitor('seen')
  stepped(): void {
    if (this.submittedAt >= 0 && this.seen.notices > this.submittedAt) {
      this.submittedAt = -1;
      this.feedback = this.seen.notice ?? '';
    }
  }

  private submit(): void {
    if (this.pin.length === 0 || this.submittedAt >= 0) {
      return;
    }
    const pin = this.pin;
    this.pin = '';
    this.feedback = '';
    this.submittedAt = this.seen.notices;
    this.shell.act(enterProfileAction(this.person.id, pin));
  }

  build() {
    Column({ space: ROW_GAP }) {
      Text(this.person.name)
        .fontSize(GRID_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Text(word(this.seen, 'profile.pin.enter'))
        .fontColor(MUTED)
        .width('100%')
      TextInput({ text: this.pin, placeholder: word(this.seen, 'profile.pin.enter') })
        .type(InputType.NUMBER_PASSWORD)
        .defaultFocus(true)
        .height(BAR_BOX)
        .backgroundColor(RAISED)
        .borderRadius(CORNER_FIELD)
        .fontColor(INK)
        .enabled(this.submittedAt < 0)
        .onChange((value: string) => { this.pin = value; })
        .onSubmit(() => this.submit())
        .accessibilityText(word(this.seen, 'profile.pin.enter'))
      if (this.feedback.length > 0) {
        Text(this.feedback)
          .fontColor(JOIN)
          .width('100%')
      }
      Row({ space: ROW_GAP }) {
        Button(word(this.seen, 'common.cancel'))
          .layoutWeight(1)
          .height(BAR_BOX)
          .backgroundColor(RAISED)
          .fontColor(INK)
          .onClick(this.cancel)
        Button(word(this.seen, 'common.done'))
          .layoutWeight(1)
          .height(BAR_BOX)
          .backgroundColor(ACCENT)
          .fontColor(INK)
          .enabled(this.pin.length > 0 && this.submittedAt < 0)
          .onClick(() => this.submit())
      }
      .width('100%')
    }
    .width('100%')
    .padding(CARD_PAD)
  }
}

@ComponentV2
export struct ProfileMenu {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Event close: () => void = () => {};

  @Local locked: Profile | null = null;
  @Local confirmSignOut: boolean = false;

  private choose(person: Profile): void {
    if (person.id === this.seen.active) {
      this.close();
    } else if (person.has_pin) {
      this.locked = person;
    } else {
      this.close();
      this.shell.act(enterProfileAction(person.id));
    }
  }

  private open(address: string): void {
    this.close();
    this.shell.go(address);
  }

  private profiles(): Profile[] {
    const active = this.seen.profiles.find((person: Profile) => person.id === this.seen.active);
    const others = this.seen.profiles.filter((person: Profile) => person.id !== this.seen.active);
    return active === undefined ? others : [active, ...others];
  }

  @Monitor('seen')
  stepped(): void {
    if (this.locked !== null && this.seen.active === this.locked.id) {
      this.close();
    }
  }

  build() {
    Scroll() {
      Column({ space: ROW_GAP }) {
        if (this.locked !== null) {
          ProfilePin({ shell: this.shell, seen: this.seen, person: this.locked, cancel: () => { this.locked = null; } })
        } else {
          Text(word(this.seen, 'menu.switch'))
            .fontSize(GRID_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .width('100%')
          ForEach(this.profiles(), (person: Profile) => {
            this.profile(person)
          }, (person: Profile) => person.id)
          if (this.seen.profiles.some((person: Profile) => person.id === this.seen.active && !person.kids)) {
            this.action(word(this.seen, 'menu.settings'), () => this.open(ADDRESS.SETTINGS))
          }
          this.action(word(this.seen, 'menu.help'), () => this.open(ADDRESS.HELP))
          if (this.confirmSignOut) {
            Text(word(this.seen, 'help.sign_out.hint'))
              .fontColor(MUTED)
              .width('100%')
            this.action(word(this.seen, 'common.cancel'), () => { this.confirmSignOut = false; })
            this.action(word(this.seen, 'common.done'), () => {
              this.close();
              this.shell.act(signOutAction(false));
            })
          } else if (this.seen.active !== null) {
            this.action(word(this.seen, 'menu.sign_out'), () => { this.confirmSignOut = true; })
          }
        }
      }
      .width('100%')
      .padding(CARD_PAD)
    }
    .width('100%')
    .backgroundColor(PLATE)
  }

  @Builder
  profile(person: Profile) {
    Row({ space: ROW_GAP }) {
      Face({ person: person, server: this.seen.server, pictures: this.pictures, box: BAR_FACE,
        corner: CORNER_FIELD, letterType: ROW_NAME_TYPE })
      Text(person.name)
        .fontSize(ROW_NAME_TYPE)
        .fontColor(INK)
        .maxLines(2)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .layoutWeight(1)
      if (person.has_pin) {
        Image(ICON_LOCKED)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(MUTED)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: BAR_BOX })
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    .backgroundColor(RAISED)
    .borderRadius(CORNER_CARD)
    .onClick(() => this.choose(person))
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(person.has_pin ? fill(word(this.seen, 'say.profile_locked'), 'name', person.name) : person.name)
  }

  @Builder
  action(label: string, run: () => void) {
    Button(label)
      .width('100%')
      .constraintSize({ minHeight: BAR_BOX })
      .type(ButtonType.Normal)
      .borderRadius(CORNER_CARD)
      .backgroundColor(RAISED)
      .fontColor(INK)
      .onClick(run)
  }
}
