import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, Profile } from '../../contract/contract';
import { enterProfileAction, signOutAction } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { SKIP_ALL } from './Heard';
import { ICON_LOCKED, ICON_ONWARD, ICON_PENCIL, ICON_PLUS } from './Icons';
import { AddProfileScreen, EditProfileScreen } from './ProfileEdit';
import {
  BADGE_INSET, BAR_BOX, BAR_ICON, CARD_PAD, FACE_BOX, FACE_LETTER_TYPE, FACE_LOCK, FACE_LOCK_GAP,
  FACE_NAME_TYPE, GATE_PENCIL, GRID_TITLE_TYPE, HAIRLINE, KIDS_BADGE_CORNER, KIDS_BADGE_PAD_SIDE,
  KIDS_BADGE_PAD_TOP, KIDS_BADGE_TYPE, NOTICE_DATE_GAP, NOTICE_DATE_TYPE, NOTICE_NAME_TYPE,
  PROFILES_MAX, ROW_GAP, ROW_NAME_TYPE, TITLE_CLOSE_GLYPH_TYPE, TITLE_TAB_LINE, WIDE_BUTTON_GAP,
  WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';
import {
  ACCENT, argb, BLACK, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, INK, JOIN, MUTED, PLATE, RAISED,
  round,
} from './Theme';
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
          .borderRadius(round(CORNER_BUTTON, BAR_BOX))
          .fontColor(INK)
          .onClick(this.cancel)
        Button(word(this.seen, 'common.done'))
          .layoutWeight(1)
          .height(BAR_BOX)
          .backgroundColor(ACCENT)
          .borderRadius(round(CORNER_BUTTON, BAR_BOX))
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
  @Local editing: Profile | null = null;
  @Local adding: boolean = false;
  @Local managing: boolean = false;
  @Local confirmSignOut: boolean = false;

  private activeProfile(): Profile | null {
    for (const person of this.seen.profiles) {
      if (person.id === this.seen.active) {
        return person;
      }
    }
    return this.seen.profiles.length > 0 ? this.seen.profiles[0] : null;
  }

  private otherProfiles(): Profile[] {
    const active = this.activeProfile();
    const out: Profile[] = [];
    for (const person of this.seen.profiles) {
      if (active === null || person.id !== active.id) {
        out.push(person);
      }
    }
    return out;
  }

  private isKids(): boolean {
    return this.activeProfile()?.kids === true;
  }

  private signedIn(): boolean {
    return this.seen.profiles.length > 0;
  }

  private choose(person: Profile): void {
    if (this.managing) {
      this.editing = person;
      return;
    }
    if (person.id === this.seen.active) {
      this.close();
    } else if (person.has_pin) {
      this.locked = person;
    } else {
      this.close();
      this.shell.speak(person.language ?? null);
      this.shell.act(enterProfileAction(person.id));
    }
  }

  private open(address: string): void {
    this.close();
    this.shell.go(address);
  }

  @Monitor('seen')
  stepped(): void {
    if (this.locked !== null && this.seen.active === this.locked.id) {
      this.close();
    }
  }

  build() {
    if (this.editing !== null) {
      EditProfileScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        start: this.editing,
        leave: () => { this.editing = null; },
      })
    } else if (this.adding) {
      AddProfileScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        leave: () => { this.adding = false; },
      })
    } else {
      Scroll() {
        Column({ space: WIDE_BUTTON_GAP }) {
          // Drag handle pill matching the Android phone profile sheet.
          Row() {
            Stack()
              .width(BAR_BOX)
              .height(TITLE_TAB_LINE)
              .backgroundColor(argb(INK, 0.25))
              .borderRadius(round(CORNER_BUTTON, TITLE_TAB_LINE))
          }
          .width('100%')
          .justifyContent(FlexAlign.Center)
          .accessibilityLevel(SKIP_ALL)

          if (this.locked !== null) {
            ProfilePin({
              shell: this.shell,
              seen: this.seen,
              person: this.locked,
              cancel: () => { this.locked = null; },
            })
          } else {
            // Sheet title + circular close button
            Row() {
              Text(this.activeProfile()?.name ?? word(this.seen, 'menu.switch'))
                .fontSize(GRID_TITLE_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .maxLines(1)
                .textOverflow({ overflow: TextOverflow.Ellipsis })
                .layoutWeight(1)

              Stack() {
                Text('×')
                  .fontSize(TITLE_CLOSE_GLYPH_TYPE)
                  .fontColor(INK)
                  .accessibilityLevel(SKIP_ALL)
              }
              .width(BAR_BOX)
              .height(BAR_BOX)
              .backgroundColor(RAISED)
              .borderRadius(round(CORNER_BUTTON, BAR_BOX))
              .onClick(() => this.close())
              .focusable(true)
              .accessibilityGroup(true)
              .accessibilityText(word(this.seen, 'say.close'))
            }
            .width('100%')
            .alignItems(VerticalAlign.Center)

            // Active profile hero card with edit pencil (hidden on Kids profiles)
            if (this.activeProfile() !== null) {
              this.activeCard(this.activeProfile()!)
            }

            // Other profiles horizontal quick-switch row
            if (this.otherProfiles().length > 0 || (this.managing && this.seen.profiles.length < PROFILES_MAX)) {
              List({ space: WIDE_BUTTON_GAP }) {
                ForEach(this.otherProfiles(), (person: Profile) => {
                  ListItem() {
                    this.otherTile(person)
                  }
                }, (person: Profile) => person.id)
                if (this.managing && !this.isKids() && this.seen.profiles.length < PROFILES_MAX) {
                  ListItem() {
                    this.addTile()
                  }
                }
              }
              .listDirection(Axis.Horizontal)
              .scrollBar(BarState.Off)
              .width('100%')
              .height(FACE_BOX + BAR_BOX)
            }

            // Manage / Switch profiles pill (inline manage toggle for adult profiles, matching Android)
            if (this.signedIn()) {
              Row() {
                Row() {
                  Text(this.isKids()
                    ? word(this.seen, 'menu.switch')
                    : (this.managing ? word(this.seen, 'common.done') : word(this.seen, 'profiles.manage')))
                    .fontSize(WIDE_BUTTON_TYPE)
                    .fontWeight(FontWeight.Bold)
                    .fontColor(BLACK)
                }
                .height(WIDE_BUTTON_HIGH)
                .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
                .backgroundColor(INK)
                .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                .justifyContent(FlexAlign.Center)
                .alignItems(VerticalAlign.Center)
                .onClick(() => {
                  if (this.isKids()) {
                    this.open(ADDRESS.PROFILES);
                  } else {
                    this.managing = !this.managing;
                  }
                })
                .focusable(true)
                .accessibilityGroup(true)
              }
              .width('100%')
              .justifyContent(FlexAlign.Center)
            }

            // Action rows matching Android profile sheet order: Settings, Help, Sign Out
            Column({ space: ROW_GAP }) {
              if (this.signedIn() && !this.isKids()) {
                this.sheetRow(word(this.seen, 'menu.settings'), false, () => this.open(ADDRESS.SETTINGS))
              }
              this.sheetRow(word(this.seen, 'menu.help'), false, () => this.open(ADDRESS.HELP))

              if (this.confirmSignOut) {
                Column({ space: NOTICE_DATE_GAP }) {
                  Text(fill(word(this.seen, 'help.sign_out.hint'), 'brand', this.seen.brand))
                    .fontSize(NOTICE_NAME_TYPE)
                    .fontColor(INK)
                    .width('100%')
                  Row({ space: ROW_GAP }) {
                    Row() {
                      Text(word(this.seen, 'common.cancel'))
                        .fontSize(WIDE_BUTTON_TYPE)
                        .fontColor(INK)
                    }
                    .layoutWeight(1)
                    .height(WIDE_BUTTON_HIGH)
                    .justifyContent(FlexAlign.Center)
                    .alignItems(VerticalAlign.Center)
                    .backgroundColor(RAISED)
                    .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                    .onClick(() => { this.confirmSignOut = false; })

                    Row() {
                      Text(word(this.seen, 'menu.sign_out'))
                        .fontSize(WIDE_BUTTON_TYPE)
                        .fontWeight(FontWeight.Bold)
                        .fontColor(INK)
                    }
                    .layoutWeight(1)
                    .height(WIDE_BUTTON_HIGH)
                    .justifyContent(FlexAlign.Center)
                    .alignItems(VerticalAlign.Center)
                    .backgroundColor(JOIN)
                    .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                    .onClick(() => {
                      this.confirmSignOut = false;
                      this.close();
                      this.shell.act(signOutAction(false));
                    })
                  }
                  .width('100%')
                }
                .width('100%')
                .padding(CARD_PAD)
                .backgroundColor(RAISED)
                .borderRadius(CORNER_CARD)
              } else if (this.signedIn()) {
                this.sheetRow(word(this.seen, 'menu.sign_out'), true, () => { this.confirmSignOut = true; })
              } else {
                this.sheetRow(word(this.seen, 'door.sign_in'), false, () => this.open(ADDRESS.SIGN_IN))
              }
            }
            .width('100%')
          }
        }
        .width('100%')
        .padding(CARD_PAD)
        .alignItems(HorizontalAlign.Start)
      }
      .width('100%')
      .height('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
      .backgroundColor(PLATE)
    }
  }

  @Builder
  activeCard(person: Profile) {
    Row({ space: ROW_GAP }) {
      Face({
        person: person,
        server: this.seen.server,
        pictures: this.pictures,
        box: FACE_BOX,
        letterType: FACE_LETTER_TYPE,
      })

      Column({ space: NOTICE_DATE_GAP }) {
        Text(person.name)
          .fontSize(ROW_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
        if (person.kids) {
          Text(word(this.seen, 'profile.badge.kids'))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(MUTED)
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)

      if (!this.isKids()) {
        Stack() {
          Image(ICON_PENCIL)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .backgroundColor(PLATE)
        .borderRadius(round(CORNER_BUTTON, BAR_BOX))
        .onClick(() => { this.editing = person; })
        .focusable(true)
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'profile.edit'))
      }
    }
    .width('100%')
    .padding(CARD_PAD)
    .backgroundColor(RAISED)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  otherTile(person: Profile) {
    Column({ space: FACE_LOCK_GAP }) {
      Stack({ alignContent: Alignment.BottomEnd }) {
        Face({
          person: person,
          server: this.seen.server,
          pictures: this.pictures,
          box: FACE_BOX,
          letterType: FACE_LETTER_TYPE,
        })
        if (!this.managing && person.kids) {
          Text(word(this.seen, 'profile.badge.kids'))
            .fontSize(KIDS_BADGE_TYPE)
            .fontWeight(FontWeight.Bolder)
            .fontColor(INK)
            .backgroundColor(JOIN)
            .borderRadius(KIDS_BADGE_CORNER)
            .padding({
              start: LengthMetrics.vp(KIDS_BADGE_PAD_SIDE),
              end: LengthMetrics.vp(KIDS_BADGE_PAD_SIDE),
              top: LengthMetrics.vp(KIDS_BADGE_PAD_TOP),
              bottom: LengthMetrics.vp(KIDS_BADGE_PAD_TOP),
            })
            .margin({ bottom: LengthMetrics.vp(BADGE_INSET), end: LengthMetrics.vp(BADGE_INSET) })
            .accessibilityLevel(SKIP_ALL)
        }
        if (this.managing) {
          Stack() {
            Image(ICON_PENCIL)
              .width(GATE_PENCIL)
              .height(GATE_PENCIL)
              .fillColor(INK)
              .accessibilityLevel(SKIP_ALL)
          }
          .width('100%')
          .height('100%')
          .backgroundColor(argb(BLACK, 0.5))
          .accessibilityLevel(SKIP_ALL)
        }
      }
      .width(FACE_BOX)
      .height(FACE_BOX)
      .borderRadius(CORNER_CARD)
      .clip(true)

      Text(person.name)
        .fontSize(FACE_NAME_TYPE)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Center)
        .width(FACE_BOX)

      if (!this.managing && person.has_pin) {
        Image(ICON_LOCKED)
          .width(FACE_LOCK)
          .height(FACE_LOCK)
          .fillColor(MUTED)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width(FACE_BOX)
    .alignItems(HorizontalAlign.Center)
    .onClick(() => this.choose(person))
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(person.has_pin ? fill(word(this.seen, 'say.profile_locked'), 'name', person.name) : person.name)
  }

  @Builder
  addTile() {
    Column({ space: FACE_LOCK_GAP }) {
      Stack() {
        Image(ICON_PLUS)
          .width(BAR_ICON)
          .height(BAR_ICON)
          .fillColor(INK)
          .accessibilityLevel(SKIP_ALL)
      }
      .width(FACE_BOX)
      .height(FACE_BOX)
      .backgroundColor(RAISED)
      .border({ width: HAIRLINE, color: argb(INK, 0.16) })
      .borderRadius(CORNER_CARD)

      Text(word(this.seen, 'profile.add'))
        .fontSize(FACE_NAME_TYPE)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Center)
        .width(FACE_BOX)
    }
    .width(FACE_BOX)
    .alignItems(HorizontalAlign.Center)
    .onClick(() => { this.adding = true; })
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, 'profile.add'))
  }

  @Builder
  sheetRow(label: string, warn: boolean, run: () => void) {
    Row() {
      Text(label)
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(FontWeight.Medium)
        .fontColor(warn ? JOIN : INK)
        .layoutWeight(1)
      Image(ICON_ONWARD)
        .width(BAR_ICON)
        .height(BAR_ICON)
        .fillColor(MUTED)
        .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
        .accessibilityLevel(SKIP_ALL)
    }
    .width('100%')
    .constraintSize({ minHeight: BAR_BOX })
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    .backgroundColor(RAISED)
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
  }
}
