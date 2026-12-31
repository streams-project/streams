// Profile sheet (`161809`) opened from the active face at the head of the personal page:
// centered active hero card with pencil, horizontal strip of other profiles, Manage Profiles pill,
// and four stacked action rows (App Settings, Account, Get Help, Sign Out).
import { LengthMetrics } from '@kit.ArkUI';
import { ADDRESS, Profile } from '../../contract/contract';
import { enterProfileAction, signOutAction } from '../../contract/effects';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { SKIP_ALL } from './Heard';
import {
  ICON_GEAR, ICON_LEAVE, ICON_LOCKED, ICON_PENCIL, ICON_PERSON, ICON_PLUS,
  ICON_QUESTION,
} from './Icons';
import { CloseCross, LineArrow } from './Parts';
import { AddProfileScreen, EditProfileScreen } from './ProfileEdit';
import { SETTINGS_PAGE_ACCOUNT, SettingsScreen } from './Settings';
import {
  BADGE_INSET, BAR_BOX, BAR_ICON, CARD_PAD, CLOSE_BOX, FACE_LOCK, FACE_LOCK_GAP,
  GATE_PENCIL, GRID_TITLE_TYPE, HAIRLINE, KIDS_BADGE_CORNER, KIDS_BADGE_PAD_SIDE,
  KIDS_BADGE_PAD_TOP, KIDS_BADGE_TYPE, NOTICE_DATE_GAP, NOTICE_DATE_TYPE, NOTICE_NAME_TYPE,
  PROFILES_MAX, ROW_GAP, SHEET_BAR_EDGE, SHEET_BAR_HIGH,
  SHEET_HANDLE_HIGH, SHEET_HANDLE_TOP, SHEET_HANDLE_WIDE, SHEET_HERO_FACE, SHEET_HERO_GAP,
  SHEET_HERO_LETTER_TYPE, SHEET_HERO_NAME_TYPE, SHEET_MANAGE_HIGH, SHEET_MANAGE_PAD,
  SHEET_MANAGE_V_PAD, SHEET_OTHERS_TOP, SHEET_OTHER_COLUMN, SHEET_OTHER_FACE, SHEET_OTHER_GAP,
  SHEET_OTHER_NAME_TYPE, SHEET_ROW_HIGH, SHEET_ROW_ICON_GAP, SHEET_ROW_PAD, SHEET_ROW_TYPE,
  WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, CORNER_PANEL,
  INK, JOIN, MUTED, RAISED, round, SHEET_FILL,
} from './Theme';
import { fill, lead, word } from './Words';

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
      // The notice's own words: a locked profile and a lost connection are not a wrong PIN.
      const said = this.seen.notice ?? '';
      this.feedback = said.length > 0 ? said : word(this.seen, 'error.pin_wrong');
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
        .textAlign(lead(this.seen, this.person.name))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(GRID_TITLE_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .width('100%')
      Text(word(this.seen, 'profile.pin.enter'))
        .textAlign(lead(this.seen, word(this.seen, 'profile.pin.enter')))
        .fontFamily(brandFont(this.seen, 400))
        .fontColor(MUTED)
        .width('100%')
      TextInput({ text: this.pin, placeholder: word(this.seen, 'profile.pin.enter') })
        .fontFamily(brandFont(this.seen))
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
          .textAlign(lead(this.seen, this.feedback))
          .fontFamily(brandFont(this.seen, 400))
          .fontColor(JOIN)
          .width('100%')
      }
      Row({ space: ROW_GAP }) {
        Button(word(this.seen, 'common.cancel'))
          .fontFamily(brandFont(this.seen))
          .layoutWeight(1)
          .height(BAR_BOX)
          .backgroundColor(RAISED)
          .borderRadius(round(CORNER_BUTTON, BAR_BOX))
          .fontColor(INK)
          .onClick(this.cancel)
        Button(word(this.seen, 'common.done'))
          .fontFamily(brandFont(this.seen))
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
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Event close: () => void = () => {};

  @Local locked: Profile | null = null;
  @Local editing: Profile | null = null;
  @Local adding: boolean = false;
  @Local accountOpen: boolean = false;
  @Local managing: boolean = false;
  @Local confirmSignOut: boolean = false;

  aboutToAppear(): void {
    this.shell.holdBack?.(() => this.handleBack(), 'profile-menu');
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null, 'profile-menu');
  }

  private handleBack(): boolean {
    if (this.locked !== null) {
      this.locked = null;
      return true;
    }
    if (this.confirmSignOut) {
      this.confirmSignOut = false;
      return true;
    }
    if (this.managing) {
      this.managing = false;
      return true;
    }
    return false;
  }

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
    if (this.accountOpen) {
      SettingsScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        initialPage: SETTINGS_PAGE_ACCOUNT,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
        onClose: () => { this.accountOpen = false; },
      })
    } else if (this.editing !== null) {
      EditProfileScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        start: this.editing,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
        leave: () => { this.editing = null; },
      })
    } else if (this.adding) {
      AddProfileScreen({
        shell: this.shell,
        seen: this.seen,
        pictures: this.pictures,
        topInset: this.topInset,
        bottomInset: this.bottomInset,
        leave: () => { this.adding = false; },
      })
    } else {
      Scroll() {
        Column() {
          // Drag handle pill (capture 161809).
          Row() {
            Stack()
              .width(SHEET_HANDLE_WIDE)
              .height(SHEET_HANDLE_HIGH)
              .backgroundColor(argb(INK, 0.35))
              .borderRadius(round(CORNER_BUTTON, SHEET_HANDLE_HIGH))
          }
          .width('100%')
          .padding({ top: LengthMetrics.vp(SHEET_HANDLE_TOP) })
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
            // Centered title + circular close X (capture 161809).
            Stack({ alignContent: Alignment.Center }) {
              Text(word(this.seen, 'profile.settings'))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(GRID_TITLE_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .maxLines(1)
                .textOverflow({ overflow: TextOverflow.Ellipsis })

              Row() {
                Blank()
                Stack() {
                  CloseCross()
                }
                .width(BAR_BOX)
                .height(BAR_BOX)
                .onClick(() => this.close())
                .focusable(true)
                .accessibilityGroup(true)
                .accessibilityText(word(this.seen, 'say.close'))
              }
              .width('100%')
              .alignItems(VerticalAlign.Center)
            }
            .width('100%')
            .height(SHEET_BAR_HIGH)
            .padding({ start: LengthMetrics.vp(SHEET_BAR_EDGE), end: LengthMetrics.vp(SHEET_BAR_EDGE) })

            // Active profile centered hero card with edit pencil (capture 161809).
            if (this.activeProfile() !== null) {
              this.activeCard(this.activeProfile()!)
            }

            // Other profiles horizontal quick-switch strip (capture 161809: 64 vp faces).
            if (this.otherProfiles().length > 0 || (this.managing && this.seen.profiles.length < PROFILES_MAX)) {
              Row({ space: CARD_PAD }) {
                ForEach(this.otherProfiles(), (person: Profile) => {
                  this.otherTile(person)
                }, (person: Profile) => person.id)
                if (this.managing && !this.isKids() && this.seen.profiles.length < PROFILES_MAX) {
                  this.addTile()
                }
              }
              .width('100%')
              .padding({
                top: LengthMetrics.vp(SHEET_OTHERS_TOP),
                start: LengthMetrics.vp(CARD_PAD),
                end: LengthMetrics.vp(CARD_PAD),
              })
              .justifyContent(FlexAlign.Center)
              .alignItems(VerticalAlign.Top)
            }

            // Centered Manage Profiles / Done pill (capture 161809).
            if (this.signedIn() && !this.isKids()) {
              Row() {
                Row() {
                  Text(this.managing ? word(this.seen, 'common.done') : word(this.seen, 'profiles.manage'))
                    .fontFamily(brandFont(this.seen, 700))
                    .fontSize(WIDE_BUTTON_TYPE)
                    .fontWeight(FontWeight.Bold)
                    .fontColor(this.managing ? BACK : INK)
                }
                .constraintSize({ minHeight: SHEET_MANAGE_HIGH })
                .padding({ start: LengthMetrics.vp(SHEET_MANAGE_PAD), end: LengthMetrics.vp(SHEET_MANAGE_PAD) })
                .backgroundColor(this.managing ? INK : argb(INK, 0.08))
                .borderRadius(round(CORNER_BUTTON, SHEET_MANAGE_HIGH))
                .justifyContent(FlexAlign.Center)
                .alignItems(VerticalAlign.Center)
                .onClick(() => { this.managing = !this.managing; })
                .focusable(true)
                .accessibilityGroup(true)
              }
              .width('100%')
              .padding({
                top: LengthMetrics.vp(SHEET_MANAGE_V_PAD),
                bottom: LengthMetrics.vp(SHEET_MANAGE_V_PAD),
              })
              .justifyContent(FlexAlign.Center)
            } else if (this.signedIn()) {
              Column() {
                this.sheetRow(ICON_PERSON, word(this.seen, 'menu.switch'), () => this.open(ADDRESS.PROFILES))
              }
              .width('100%')
              .padding({
                top: LengthMetrics.vp(CARD_PAD),
                bottom: LengthMetrics.vp(CARD_PAD),
                start: LengthMetrics.vp(CARD_PAD),
                end: LengthMetrics.vp(CARD_PAD),
              })
            }

            // Four action rows matching capture 161809: Settings, Account, Help, Sign Out.
            Column({ space: ROW_GAP }) {
              if (this.signedIn() && !this.isKids()) {
                this.sheetRow(ICON_GEAR, word(this.seen, 'settings.title'), () => this.open(ADDRESS.SETTINGS))
                this.sheetRow(ICON_PERSON, word(this.seen, 'settings.account'), () => { this.accountOpen = true; })
              }
              this.sheetRow(ICON_QUESTION, word(this.seen, 'help.title'), () => this.open(ADDRESS.HELP))

              if (this.confirmSignOut) {
                Column({ space: NOTICE_DATE_GAP }) {
                  Text(word(this.seen, 'menu.sign_out.ask_here'))
                    .textAlign(lead(this.seen, word(this.seen, 'menu.sign_out.ask_here')))
                    .fontFamily(brandFont(this.seen, 600))
                    .fontSize(NOTICE_NAME_TYPE)
                    .fontColor(INK)
                    .width('100%')
                  Row({ space: ROW_GAP }) {
                    Row() {
                      Text(word(this.seen, 'common.cancel'))
                        .fontFamily(brandFont(this.seen, 600))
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
                        .fontFamily(brandFont(this.seen, 700))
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
                .backgroundColor(argb(INK, 0.05))
                .borderRadius(CORNER_CARD)
              } else if (this.signedIn()) {
                this.sheetRow(ICON_LEAVE, word(this.seen, 'menu.sign_out'), () => { this.confirmSignOut = true; }, true)
              } else {
                this.sheetRow(ICON_PERSON, word(this.seen, 'door.sign_in'), () => this.open(ADDRESS.SIGN_IN))
              }
            }
            .width('100%')
            .padding({
              start: LengthMetrics.vp(CARD_PAD),
              end: LengthMetrics.vp(CARD_PAD),
              bottom: LengthMetrics.vp(SHEET_OTHERS_TOP + this.bottomInset),
            })
          }
        }
        .width('100%')
        .alignItems(HorizontalAlign.Center)
      }
      .width('100%')
      .height('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
      .padding({ top: LengthMetrics.vp(this.topInset) })
      .backgroundColor(SHEET_FILL)
    }
  }

  @Builder
  activeCard(person: Profile) {
    Column() {
      Stack({ alignContent: Alignment.Center }) {
        Column({ space: SHEET_HERO_GAP }) {
          Face({
            seen: this.seen,
            person: person,
            server: this.seen.server,
            pictures: this.pictures,
            box: SHEET_HERO_FACE,
            letterType: SHEET_HERO_LETTER_TYPE,
          })
          Text(person.name)
            .fontFamily(brandFont(this.seen, 700))
            .fontSize(SHEET_HERO_NAME_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
          if (person.kids) {
            Text(word(this.seen, 'profile.badge.kids'))
              .fontFamily(brandFont(this.seen, 600))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
          }
        }
        .alignItems(HorizontalAlign.Center)

        if (!this.isKids()) {
          Row() {
            Blank()
            Stack() {
              Image(ICON_PENCIL)
                .width(BAR_ICON)
                .height(BAR_ICON)
                .fillColor(INK)
                .accessibilityLevel(SKIP_ALL)
            }
            .width(CLOSE_BOX)
            .height(CLOSE_BOX)
            .onClick(() => { this.editing = person; })
            .focusable(true)
            .accessibilityGroup(true)
            .accessibilityText(word(this.seen, 'profile.edit'))
          }
          .width('100%')
          .padding({ end: LengthMetrics.vp(ROW_GAP), bottom: LengthMetrics.vp(SHEET_OTHERS_TOP) })
        }
      }
      .width('100%')
      .padding({ top: LengthMetrics.vp(CARD_PAD), bottom: LengthMetrics.vp(CARD_PAD) })
      .backgroundColor(argb(INK, 0.05))
      .borderRadius(CORNER_PANEL)
    }
    .width('100%')
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
  }

  @Builder
  otherTile(person: Profile) {
    Column({ space: SHEET_OTHER_GAP }) {
      Stack({ alignContent: Alignment.BottomEnd }) {
        Face({
          seen: this.seen,
          person: person,
          server: this.seen.server,
          pictures: this.pictures,
          box: SHEET_OTHER_FACE,
          letterType: GRID_TITLE_TYPE,
        })
        if (!this.managing && person.kids) {
          Text(word(this.seen, 'profile.badge.kids'))
            .fontFamily(brandFont(this.seen, 800))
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
          .backgroundColor(argb(BLACK, 0.6))
          .accessibilityLevel(SKIP_ALL)
        }
      }
      .width(SHEET_OTHER_FACE)
      .height(SHEET_OTHER_FACE)
      .borderRadius(CORNER_CARD)
      .clip(true)

      Text(person.name)
        .fontFamily(brandFont(this.seen, 600))
        .fontSize(SHEET_OTHER_NAME_TYPE)
        .fontWeight(FontWeight.Medium)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Center)
        .width(SHEET_OTHER_COLUMN)

      if (!this.managing && person.has_pin) {
        Image(ICON_LOCKED)
          .width(FACE_LOCK)
          .height(FACE_LOCK)
          .fillColor(MUTED)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width(SHEET_OTHER_COLUMN)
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
      .width(SHEET_OTHER_FACE)
      .height(SHEET_OTHER_FACE)
      .backgroundColor(argb(INK, 0.08))
      .border({ width: HAIRLINE, color: argb(INK, 0.16) })
      .borderRadius(CORNER_CARD)

      Text(word(this.seen, 'profile.add'))
        .fontFamily(brandFont(this.seen, 600))
        .fontSize(SHEET_OTHER_NAME_TYPE)
        .fontColor(INK)
        .maxLines(2)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Center)
        .width(SHEET_OTHER_COLUMN)
    }
    .width(SHEET_OTHER_COLUMN)
    .alignItems(HorizontalAlign.Center)
    .onClick(() => { this.adding = true; })
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(word(this.seen, 'profile.add'))
  }

  @Builder
  sheetRow(icon: Resource, label: string, run: () => void, mirror: boolean = false) {
    Row({ space: SHEET_ROW_ICON_GAP }) {
      Image(icon)
        .width(BAR_ICON)
        .height(BAR_ICON)
        .fillColor(INK)
        .scale(this.seen.rtl && mirror ? { x: -1 } : { x: 1 })
        .accessibilityLevel(SKIP_ALL)
      Text(label)
        .textAlign(lead(this.seen, label))
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(SHEET_ROW_TYPE)
        .fontWeight(FontWeight.Bold)
        .fontColor(INK)
        .maxLines(1)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .layoutWeight(1)
      LineArrow({ seen: this.seen })
    }
    .width('100%')
    .constraintSize({ minHeight: SHEET_ROW_HIGH })
    .padding({ start: LengthMetrics.vp(SHEET_ROW_PAD), end: LengthMetrics.vp(SHEET_ROW_PAD) })
    .backgroundColor(argb(INK, 0.05))
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
  }
}
