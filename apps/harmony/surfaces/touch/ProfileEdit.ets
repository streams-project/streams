// Add Profile and Edit Profile screens for touch devices, ported from
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/profiles/{AddProfile,EditProfile}.kt`
// and matching the Android phone profile edit hierarchy.
import { LengthMetrics } from '@kit.ArkUI';
import { AvatarPicture, AvatarSet, Language, Profile } from '../../contract/contract';
import {
  encodeConfirm, encodePinSet, encodeProfileCreate, encodeProfileUpdate, good, readAvatarSets,
  readHello, readLanguageList, readProfile, readProfileList,
} from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { Face } from './Face';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import { ICON_BACK, ICON_CARET_DOWN, ICON_CHECK, ICON_LOCKED, ICON_ONWARD, ICON_PENCIL } from './Icons';
import { Art } from './Pictures';
import { fill, word } from './Words';
import {
  ACCENT, argb, BACK, BLACK, CORNER_BUTTON, CORNER_CARD, CORNER_FIELD, CORNER_PANEL, INK, JOIN,
  MUTED, PLATE, RAISED, round,
} from './Theme';
import {
  BADGE_INSET, BAR_BOX, BAR_ICON, CARD_PAD, CHIP_CARET, CHIP_PAD, FACE_BOX, FACE_LETTER_TYPE,
  FACE_NAME_TYPE, HAIRLINE, NOTICE_BAR, NOTICE_BAR_EDGE, NOTICE_DATE_GAP, NOTICE_DATE_TYPE,
  NOTICE_LIST_PAD, NOTICE_NAME_TYPE, NOTICE_PAD_HIGH, NOTICE_PAD_SIDE, NOTICE_TITLE_TYPE, ROW_GAP,
  ROW_NAME_TYPE, TILE_GAP, TITLE_ACTION_ICON, TITLE_FACTS_TYPE, WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH,
  WIDE_BUTTON_TYPE,
} from './Sizes';

const DEFAULT_NAME_MAX: number = 32;
const DEFAULT_PIN_DIGITS: number = 4;

function previewOf(person: Profile, name: string, kids: boolean, avatar: string): Profile {
  return {
    id: person.id,
    name: name,
    kids: kids,
    main: person.main,
    has_pin: person.has_pin,
    language: person.language,
    avatar: avatar.length > 0 ? avatar : person.avatar,
  };
}

@ComponentV2
export struct AddProfileScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Event leave: () => void = () => {};

  @Local name: string = '';
  @Local kids: boolean = false;
  @Local nameError: string = '';
  @Local saving: boolean = false;
  @Local defaultAvatar: string = '';
  private nameMax: number = DEFAULT_NAME_MAX;

  aboutToAppear(): void {
    this.shell.ask('/v1/hello', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const hello = readHello(body);
      if (hello?.limits?.profile_name_max !== undefined) {
        this.nameMax = hello.limits.profile_name_max;
      }
    });
    if (this.seen.profiles.length > 0) {
      const firstId = this.seen.profiles[0].id;
      this.shell.ask('/v1/profiles/' + encodeURIComponent(firstId) + '/avatars', (status: number, body: ArrayBuffer): void => {
        if (!good(status)) {
          return;
        }
        const sets = readAvatarSets(body);
        if (sets !== null && sets.sets.length > 0 && sets.sets[0].pictures.length > 0) {
          this.defaultAvatar = sets.sets[0].pictures[0].path;
        }
      });
    }
  }

  private save(): void {
    const trimmed = this.name.trim().slice(0, this.nameMax);
    if (trimmed.length === 0) {
      this.nameError = word(this.seen, 'error.name');
      return;
    }
    if (this.saving) {
      return;
    }
    this.saving = true;
    this.nameError = '';
    const body = encodeProfileCreate(trimmed, this.kids);
    this.shell.send('POST', '/v1/profiles', body, (status: number, replyBody: ArrayBuffer): void => {
      const created = good(status) ? readProfile(replyBody) : null;
      if (created === null) {
        this.saving = false;
        this.nameError = word(this.seen, 'error.try_again');
        return;
      }
      this.shell.ask('/v1/profiles', (listStatus: number, listBody: ArrayBuffer): void => {
        const list = good(listStatus) ? readProfileList(listBody) : null;
        if (list !== null) {
          this.shell.keepAll(list.profiles);
        } else {
          this.shell.keepAll(this.seen.profiles.concat([created]));
        }
        this.leave();
      });
    });
  }

  private previewLetter(): string {
    const trimmed = this.name.trim();
    return trimmed.length === 0 ? '+' : trimmed.slice(0, 1).toUpperCase();
  }

  build() {
    Column() {
      Row({ space: NOTICE_BAR_EDGE }) {
        Stack() {
          Image(ICON_BACK)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .borderRadius(round(CORNER_BUTTON, BAR_BOX))
        .onClick(() => this.leave())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
        .accessibilityText(word(this.seen, 'common.cancel'))

        Text(word(this.seen, 'profile.add'))
          .fontSize(NOTICE_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .maxLines(1)
          .textOverflow({ overflow: TextOverflow.Ellipsis })
          .layoutWeight(1)

        Row() {
          Text(word(this.seen, 'common.done'))
            .fontSize(WIDE_BUTTON_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.saving ? MUTED : INK)
        }
        .constraintSize({ minWidth: BAR_BOX, minHeight: BAR_BOX })
        .padding({ start: LengthMetrics.vp(CHIP_PAD), end: LengthMetrics.vp(CHIP_PAD) })
        .justifyContent(FlexAlign.Center)
        .alignItems(VerticalAlign.Center)
        .enabled(!this.saving)
        .onClick(() => this.save())
        .accessibilityGroup(true)
        .accessibilityLevel(READ_ANYWAY)
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      Scroll() {
        Column({ space: WIDE_BUTTON_GAP }) {
          Stack() {
            if (this.defaultAvatar.length > 0 && this.seen.server.length > 0) {
              Art({
                url: this.seen.server + this.defaultAvatar,
                wide: FACE_BOX,
                high: FACE_BOX,
                pictures: this.pictures,
              })
            } else {
              Text(this.previewLetter())
                .fontSize(FACE_LETTER_TYPE)
                .fontWeight(FontWeight.Bolder)
                .fontColor(INK)
            }
          }
          .width(FACE_BOX)
          .height(FACE_BOX)
          .backgroundColor(this.kids ? JOIN : ACCENT)
          .borderRadius(CORNER_CARD)
          .clip(true)
          .accessibilityLevel(SKIP_ALL)

          Column({ space: NOTICE_DATE_GAP }) {
            Text(word(this.seen, 'profile.name'))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(MUTED)
              .width('100%')

            TextInput({ text: this.name, placeholder: word(this.seen, 'profile.name') })
              .width('100%')
              .height(WIDE_BUTTON_HIGH)
              .backgroundColor(RAISED)
              .fontColor(INK)
              .placeholderColor(MUTED)
              .borderRadius(CORNER_FIELD)
              .maxLength(this.nameMax)
              .onChange((value: string) => {
                this.name = value;
                this.nameError = '';
              })
              .onSubmit(() => this.save())
              .accessibilityText(word(this.seen, 'profile.name'))

            if (this.nameError.length > 0) {
              Text(this.nameError)
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(JOIN)
                .width('100%')
            }
          }
          .width('100%')
          .alignItems(HorizontalAlign.Start)

          Row({ space: ROW_GAP }) {
            Column({ space: NOTICE_DATE_GAP }) {
              Text(word(this.seen, 'profile.age.kids'))
                .fontSize(NOTICE_NAME_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .width('100%')
              Text(word(this.seen, 'profile.add.kids'))
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(MUTED)
                .width('100%')
            }
            .layoutWeight(1)
            .alignItems(HorizontalAlign.Start)

            Toggle({ type: ToggleType.Switch, isOn: this.kids })
              .selectedColor(ACCENT)
              .onChange((isOn: boolean) => {
                this.kids = isOn;
              })
              .accessibilityText(word(this.seen, 'profile.add.kids'))
          }
          .width('100%')
          .padding(CARD_PAD)
          .backgroundColor(PLATE)
          .borderRadius(CORNER_CARD)
          .alignItems(VerticalAlign.Center)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(NOTICE_PAD_SIDE),
          end: LengthMetrics.vp(NOTICE_PAD_SIDE),
          top: LengthMetrics.vp(CARD_PAD),
          bottom: LengthMetrics.vp(CARD_PAD),
        })
        .alignItems(HorizontalAlign.Center)
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }
}

enum LockStage {
  None,
  Password,
  PinFirst,
  PinConfirm,
}

@ComponentV2
export struct EditProfileScreen {
  @Require @Param shell: Shell;
  @Require @Param seen: Seen;
  @Require @Param pictures: Pictures;
  @Require @Param start: Profile;
  @Event leave: () => void = () => {};

  @Local name: string = '';
  @Local avatar: string = '';
  @Local kids: boolean = false;
  @Local language: string = '';
  @Local hasPin: boolean = false;
  @Local nameError: string = '';
  @Local saving: boolean = false;
  @Local avatarSets: AvatarSet[] = [];
  @Local languages: Language[] = [];
  @Local pickAvatar: boolean = false;
  @Local pickLanguage: boolean = false;
  @Local askDelete: boolean = false;
  @Local lockStage: LockStage = LockStage.None;
  @Local lockPassword: string = '';
  @Local lockFirstPin: string = '';
  @Local lockSecondPin: string = '';
  @Local lockError: string = '';
  @Local lockBusy: boolean = false;

  private nameMax: number = DEFAULT_NAME_MAX;
  private pinDigits: number = DEFAULT_PIN_DIGITS;

  aboutToAppear(): void {
    this.name = this.start.name;
    this.avatar = this.start.avatar ?? '';
    this.kids = this.start.kids;
    this.language = this.start.language ?? this.seen.language;
    this.hasPin = this.start.has_pin;

    this.shell.ask('/v1/hello', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const hello = readHello(body);
      if (hello?.limits?.profile_name_max !== undefined) {
        this.nameMax = hello.limits.profile_name_max;
      }
      if (hello?.limits?.pin_digits !== undefined) {
        this.pinDigits = hello.limits.pin_digits;
      }
    });
    this.shell.ask('/v1/profiles/' + encodeURIComponent(this.start.id) + '/avatars', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const sets = readAvatarSets(body);
      if (sets !== null) {
        this.avatarSets = sets.sets;
      }
    });
    this.shell.ask('/v1/languages', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const list = readLanguageList(body);
      if (list !== null) {
        this.languages = list.languages;
      }
    });
  }

  private save(): void {
    const trimmed = this.name.trim().slice(0, this.nameMax);
    if (trimmed.length === 0) {
      this.nameError = word(this.seen, 'error.name');
      return;
    }
    if (this.saving) {
      return;
    }
    this.saving = true;
    this.nameError = '';
    const body = encodeProfileUpdate(
      trimmed,
      this.start.main ? false : this.kids,
      this.language,
      this.avatar.length > 0 ? this.avatar : undefined,
    );
    this.shell.send('PATCH', '/v1/profiles/' + encodeURIComponent(this.start.id), body, (status: number, replyBody: ArrayBuffer): void => {
      const updated = good(status) ? readProfile(replyBody) : null;
      if (updated === null) {
        this.saving = false;
        this.nameError = word(this.seen, 'error.try_again');
        return;
      }
      this.shell.keep(updated);
      if (updated.id === this.seen.active && updated.language !== undefined) {
        this.shell.speak(updated.language);
      }
      this.shell.ask('/v1/profiles', (listStatus: number, listBody: ArrayBuffer): void => {
        const list = good(listStatus) ? readProfileList(listBody) : null;
        if (list !== null) {
          this.shell.keepAll(list.profiles);
        }
        this.leave();
      });
    });
  }

  private deleteProfile(): void {
    if (this.start.main || this.saving) {
      return;
    }
    this.saving = true;
    this.askDelete = false;
    this.shell.send('DELETE', '/v1/profiles/' + encodeURIComponent(this.start.id), new ArrayBuffer(0), (status: number, _body: ArrayBuffer): void => {
      if (!good(status)) {
        this.saving = false;
        this.nameError = word(this.seen, 'error.try_again');
        return;
      }
      this.shell.ask('/v1/profiles', (listStatus: number, listBody: ArrayBuffer): void => {
        const list = good(listStatus) ? readProfileList(listBody) : null;
        if (list !== null) {
          this.shell.keepAll(list.profiles);
        } else {
          this.shell.keepAll(this.seen.profiles.filter((p: Profile) => p.id !== this.start.id));
        }
        this.leave();
      });
    });
  }

  private currentLanguageLabel(): string {
    for (const item of this.languages) {
      if (item.code === this.language) {
        return item.name;
      }
    }
    return this.language === this.seen.language ? word(this.seen, 'language.name') : this.language;
  }

  private startLockFlow(): void {
    this.lockPassword = '';
    this.lockFirstPin = '';
    this.lockSecondPin = '';
    this.lockError = '';
    this.lockStage = LockStage.Password;
  }

  private closeLockFlow(): void {
    this.lockStage = LockStage.None;
    this.lockPassword = '';
    this.lockFirstPin = '';
    this.lockSecondPin = '';
    this.lockError = '';
    this.lockBusy = false;
  }

  private confirmLockPassword(): void {
    if (this.lockBusy || this.lockPassword.length === 0) {
      return;
    }
    this.lockBusy = true;
    this.lockError = '';
    const body = encodeConfirm(this.lockPassword);
    this.lockPassword = '';
    this.shell.send('POST', '/v1/auth/confirm', body, (status: number, _body: ArrayBuffer): void => {
      this.lockBusy = false;
      if (!good(status)) {
        this.lockError = word(this.seen, status === 0 ? 'error.no_server' : 'error.sign_in');
        return;
      }
      if (this.hasPin) {
        this.removePin();
      } else {
        this.lockStage = LockStage.PinFirst;
      }
    });
  }

  private removePin(): void {
    this.lockBusy = true;
    this.shell.send('PUT', '/v1/profiles/' + encodeURIComponent(this.start.id) + '/pin', encodePinSet(undefined), (status: number, _body: ArrayBuffer): void => {
      this.lockBusy = false;
      if (!good(status)) {
        this.lockError = word(this.seen, 'error.try_again');
        return;
      }
      this.hasPin = false;
      this.refreshProfiles();
      this.closeLockFlow();
    });
  }

  private refreshProfiles(): void {
    this.shell.ask('/v1/profiles', (status: number, body: ArrayBuffer): void => {
      const list = good(status) ? readProfileList(body) : null;
      if (list !== null) {
        this.shell.keepAll(list.profiles);
      }
    });
  }

  private submitPinStep(): void {
    if (this.lockStage === LockStage.PinFirst) {
      if (this.lockFirstPin.length < this.pinDigits) {
        this.lockError = word(this.seen, 'profile.lock.pin.help');
        return;
      }
      this.lockError = '';
      this.lockSecondPin = '';
      this.lockStage = LockStage.PinConfirm;
      return;
    }
    if (this.lockSecondPin !== this.lockFirstPin) {
      this.lockError = word(this.seen, 'profile.lock.mismatch');
      this.lockSecondPin = '';
      return;
    }
    this.lockBusy = true;
    const pin = this.lockFirstPin;
    this.lockFirstPin = '';
    this.lockSecondPin = '';
    this.shell.send('PUT', '/v1/profiles/' + encodeURIComponent(this.start.id) + '/pin', encodePinSet(pin), (status: number, _body: ArrayBuffer): void => {
      this.lockBusy = false;
      if (!good(status)) {
        this.lockError = word(this.seen, 'error.try_again');
        return;
      }
      this.hasPin = true;
      this.refreshProfiles();
      this.closeLockFlow();
    });
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column() {
        Row({ space: NOTICE_BAR_EDGE }) {
          Stack() {
            Image(ICON_BACK)
              .width(BAR_ICON)
              .height(BAR_ICON)
              .fillColor(INK)
              .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
              .accessibilityLevel(SKIP_ALL)
          }
          .width(BAR_BOX)
          .height(BAR_BOX)
          .borderRadius(round(CORNER_BUTTON, BAR_BOX))
          .onClick(() => this.leave())
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
          .accessibilityText(word(this.seen, 'common.cancel'))

          Text(word(this.seen, 'profile.edit'))
            .fontSize(NOTICE_TITLE_TYPE)
            .fontWeight(FontWeight.Bold)
            .fontColor(INK)
            .maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .layoutWeight(1)

          Row() {
            Text(word(this.seen, 'common.done'))
              .fontSize(WIDE_BUTTON_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(this.saving ? MUTED : INK)
          }
          .constraintSize({ minWidth: BAR_BOX, minHeight: BAR_BOX })
          .padding({ start: LengthMetrics.vp(CHIP_PAD), end: LengthMetrics.vp(CHIP_PAD) })
          .justifyContent(FlexAlign.Center)
          .alignItems(VerticalAlign.Center)
          .enabled(!this.saving)
          .onClick(() => this.save())
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }
        .width('100%')
        .height(NOTICE_BAR)
        .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
        .alignItems(VerticalAlign.Center)

        Scroll() {
          Column({ space: WIDE_BUTTON_GAP }) {
            Stack({ alignContent: Alignment.BottomEnd }) {
              Face({
                person: previewOf(this.start, this.name.length > 0 ? this.name : this.start.name, this.kids, this.avatar),
                server: this.seen.server,
                pictures: this.pictures,
                box: FACE_BOX,
                letterType: FACE_LETTER_TYPE,
              })
              Stack() {
                Image(ICON_PENCIL)
                  .width(CHIP_CARET)
                  .height(CHIP_CARET)
                  .fillColor(INK)
                  .accessibilityLevel(SKIP_ALL)
              }
              .width(TITLE_ACTION_ICON)
              .height(TITLE_ACTION_ICON)
              .backgroundColor(RAISED)
              .border({ width: HAIRLINE, color: BACK })
              .borderRadius(round(CORNER_BUTTON, TITLE_ACTION_ICON))
              .margin({ bottom: LengthMetrics.vp(BADGE_INSET), end: LengthMetrics.vp(BADGE_INSET) })
              .accessibilityLevel(SKIP_ALL)
            }
            .width(FACE_BOX)
            .height(FACE_BOX)
            .onClick(() => {
              if (this.avatarSets.length > 0) {
                this.pickAvatar = true;
              }
            })
            .focusable(true)
            .accessibilityGroup(true)
            .accessibilityText(word(this.seen, 'say.avatar_pick'))

            Column({ space: NOTICE_DATE_GAP }) {
              Text(word(this.seen, 'profile.name'))
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(MUTED)
                .width('100%')

              TextInput({ text: this.name, placeholder: word(this.seen, 'profile.name') })
                .width('100%')
                .height(WIDE_BUTTON_HIGH)
                .backgroundColor(RAISED)
                .fontColor(INK)
                .placeholderColor(MUTED)
                .borderRadius(CORNER_FIELD)
                .maxLength(this.nameMax)
                .onChange((value: string) => {
                  this.name = value;
                  this.nameError = '';
                })
                .onSubmit(() => this.save())
                .accessibilityText(word(this.seen, 'profile.name'))

              if (this.nameError.length > 0) {
                Text(this.nameError)
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(JOIN)
                  .width('100%')
              }
            }
            .width('100%')
            .alignItems(HorizontalAlign.Start)

            if (!this.start.main) {
              Row({ space: ROW_GAP }) {
                Column({ space: NOTICE_DATE_GAP }) {
                  Text(word(this.seen, 'profile.age.kids'))
                    .fontSize(NOTICE_NAME_TYPE)
                    .fontWeight(FontWeight.Bold)
                    .fontColor(INK)
                    .width('100%')
                  Text(word(this.seen, 'profile.age.kids.help'))
                    .fontSize(NOTICE_DATE_TYPE)
                    .fontColor(MUTED)
                    .width('100%')
                }
                .layoutWeight(1)
                .alignItems(HorizontalAlign.Start)

                Toggle({ type: ToggleType.Switch, isOn: this.kids })
                  .selectedColor(ACCENT)
                  .onChange((isOn: boolean) => {
                    this.kids = isOn;
                  })
                  .accessibilityText(word(this.seen, 'profile.age.kids'))
              }
              .width('100%')
              .padding(CARD_PAD)
              .backgroundColor(PLATE)
              .borderRadius(CORNER_CARD)
              .alignItems(VerticalAlign.Center)
            }

            // Display language row
            Row({ space: ROW_GAP }) {
              Column({ space: NOTICE_DATE_GAP }) {
                Text(word(this.seen, 'profile.language'))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontWeight(FontWeight.Bold)
                  .fontColor(INK)
                  .width('100%')
                Text(this.currentLanguageLabel())
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(MUTED)
                  .width('100%')
              }
              .layoutWeight(1)
              .alignItems(HorizontalAlign.Start)

              Image(ICON_CARET_DOWN)
                .width(CHIP_CARET)
                .height(CHIP_CARET)
                .fillColor(MUTED)
                .accessibilityLevel(SKIP_ALL)
            }
            .width('100%')
            .padding(CARD_PAD)
            .backgroundColor(PLATE)
            .borderRadius(CORNER_CARD)
            .alignItems(VerticalAlign.Center)
            .onClick(() => {
              if (this.languages.length > 0) {
                this.pickLanguage = true;
              }
            })
            .focusable(true)
            .accessibilityGroup(true)

            // Profile lock row
            Row({ space: ROW_GAP }) {
              Image(ICON_LOCKED)
                .width(BAR_ICON)
                .height(BAR_ICON)
                .fillColor(INK)
                .accessibilityLevel(SKIP_ALL)

              Column({ space: NOTICE_DATE_GAP }) {
                Text(word(this.seen, 'profile.lock'))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontWeight(FontWeight.Bold)
                  .fontColor(INK)
                  .width('100%')
                Text(word(this.seen, this.hasPin ? 'profile.lock.remove' : 'profile.settings.lock'))
                  .fontSize(NOTICE_DATE_TYPE)
                  .fontColor(MUTED)
                  .width('100%')
              }
              .layoutWeight(1)
              .alignItems(HorizontalAlign.Start)

              Image(ICON_ONWARD)
                .width(BAR_ICON)
                .height(BAR_ICON)
                .fillColor(MUTED)
                .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
                .accessibilityLevel(SKIP_ALL)
            }
            .width('100%')
            .padding(CARD_PAD)
            .backgroundColor(PLATE)
            .borderRadius(CORNER_CARD)
            .alignItems(VerticalAlign.Center)
            .onClick(() => this.startLockFlow())
            .focusable(true)
            .accessibilityGroup(true)

            if (!this.start.main) {
              if (this.askDelete) {
                Column({ space: NOTICE_DATE_GAP }) {
                  Text(word(this.seen, 'profile.delete.ask'))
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
                    .onClick(() => { this.askDelete = false; })

                    Row() {
                      Text(word(this.seen, 'say.delete'))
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
                    .onClick(() => this.deleteProfile())
                  }
                  .width('100%')
                }
                .width('100%')
                .padding(CARD_PAD)
                .backgroundColor(PLATE)
                .borderRadius(CORNER_CARD)
              } else {
                Row() {
                  Text(word(this.seen, 'profile.delete'))
                    .fontSize(WIDE_BUTTON_TYPE)
                    .fontWeight(FontWeight.Bold)
                    .fontColor(JOIN)
                }
                .width('100%')
                .height(WIDE_BUTTON_HIGH)
                .justifyContent(FlexAlign.Center)
                .alignItems(VerticalAlign.Center)
                .backgroundColor(PLATE)
                .border({ width: HAIRLINE, color: argb(INK, 0.2) })
                .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
                .onClick(() => { this.askDelete = true; })
                .focusable(true)
                .accessibilityGroup(true)
              }
            }
          }
          .width('100%')
          .padding({
            start: LengthMetrics.vp(NOTICE_PAD_SIDE),
            end: LengthMetrics.vp(NOTICE_PAD_SIDE),
            top: LengthMetrics.vp(CARD_PAD),
            bottom: LengthMetrics.vp(CARD_PAD),
          })
          .alignItems(HorizontalAlign.Center)
        }
        .layoutWeight(1)
        .width('100%')
        .scrollBar(BarState.Off)
        .align(Alignment.TopStart)
      }
      .width('100%')
      .height('100%')

      if (this.pickAvatar) {
        this.avatarPickerOverlay()
      }

      if (this.pickLanguage) {
        this.languagePickerOverlay()
      }

      if (this.lockStage !== LockStage.None) {
        this.lockOverlay()
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  avatarPickerOverlay() {
    Column() {
      Row({ space: NOTICE_BAR_EDGE }) {
        Stack() {
          Image(ICON_BACK)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => { this.pickAvatar = false; })
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.back'))

        Text(word(this.seen, 'profile.icon'))
          .fontSize(NOTICE_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .layoutWeight(1)
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      Scroll() {
        Column({ space: WIDE_BUTTON_GAP }) {
          ForEach(this.avatarSets, (set: AvatarSet) => {
            Column({ space: ROW_GAP }) {
              Text(set.name)
                .fontSize(ROW_NAME_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .width('100%')
              List({ space: TILE_GAP }) {
                ForEach(set.pictures, (pic: AvatarPicture, idx: number) => {
                  ListItem() {
                    Stack() {
                      Art({
                        url: this.seen.server + pic.path,
                        wide: FACE_BOX,
                        high: FACE_BOX,
                        pictures: this.pictures,
                      })
                    }
                    .width(FACE_BOX)
                    .height(FACE_BOX)
                    .backgroundColor(RAISED)
                    .borderRadius(CORNER_CARD)
                    .border({
                      width: HAIRLINE,
                      color: this.avatar === pic.path ? ACCENT : argb(INK, 0.14),
                    })
                    .clip(true)
                    .onClick(() => {
                      this.avatar = pic.path;
                      this.pickAvatar = false;
                    })
                    .focusable(true)
                    .accessibilityGroup(true)
                    .accessibilityText(fill(fill(word(this.seen, 'say.avatar_in_set'), 'n', idx + 1), 'set', set.name))
                  }
                }, (pic: AvatarPicture) => pic.path)
              }
              .listDirection(Axis.Horizontal)
              .scrollBar(BarState.Off)
              .width('100%')
              .height(FACE_BOX)
            }
            .width('100%')
            .alignItems(HorizontalAlign.Start)
          }, (set: AvatarSet) => set.name)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(NOTICE_PAD_SIDE),
          end: LengthMetrics.vp(NOTICE_PAD_SIDE),
          top: LengthMetrics.vp(NOTICE_LIST_PAD),
          bottom: LengthMetrics.vp(CARD_PAD),
        })
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  languagePickerOverlay() {
    Column() {
      Row({ space: NOTICE_BAR_EDGE }) {
        Stack() {
          Image(ICON_BACK)
            .width(BAR_ICON)
            .height(BAR_ICON)
            .fillColor(INK)
            .scale(this.seen.rtl ? { x: -1 } : { x: 1 })
            .accessibilityLevel(SKIP_ALL)
        }
        .width(BAR_BOX)
        .height(BAR_BOX)
        .onClick(() => { this.pickLanguage = false; })
        .accessibilityGroup(true)
        .accessibilityText(word(this.seen, 'common.back'))

        Text(word(this.seen, 'profile.language'))
          .fontSize(NOTICE_TITLE_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .layoutWeight(1)
      }
      .width('100%')
      .height(NOTICE_BAR)
      .padding({ start: LengthMetrics.vp(NOTICE_BAR_EDGE), end: LengthMetrics.vp(NOTICE_BAR_EDGE) })
      .alignItems(VerticalAlign.Center)

      List({ space: TILE_GAP }) {
        ForEach(this.languages, (item: Language) => {
          ListItem() {
            Row() {
              Text(item.name)
                .fontSize(NOTICE_NAME_TYPE)
                .fontWeight(this.language === item.code ? FontWeight.Bold : FontWeight.Normal)
                .fontColor(this.language === item.code ? ACCENT : INK)
                .layoutWeight(1)
              if (this.language === item.code) {
                Image(ICON_CHECK)
                  .width(CHIP_CARET)
                  .height(CHIP_CARET)
                  .fillColor(ACCENT)
                  .accessibilityLevel(SKIP_ALL)
              }
            }
            .width('100%')
            .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
            .padding({
              start: LengthMetrics.vp(CARD_PAD),
              end: LengthMetrics.vp(CARD_PAD),
              top: LengthMetrics.vp(NOTICE_PAD_HIGH),
              bottom: LengthMetrics.vp(NOTICE_PAD_HIGH),
            })
            .backgroundColor(PLATE)
            .borderRadius(CORNER_CARD)
            .alignItems(VerticalAlign.Center)
            .onClick(() => {
              this.language = item.code;
              this.pickLanguage = false;
            })
            .focusable(true)
            .accessibilityGroup(true)
          }
        }, (item: Language) => item.code)
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .padding({
        start: LengthMetrics.vp(NOTICE_PAD_SIDE),
        end: LengthMetrics.vp(NOTICE_PAD_SIDE),
        top: LengthMetrics.vp(NOTICE_LIST_PAD),
        bottom: LengthMetrics.vp(CARD_PAD),
      })
    }
    .width('100%')
    .height('100%')
    .backgroundColor(BACK)
  }

  @Builder
  lockOverlay() {
    Stack({ alignContent: Alignment.Center }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.78))
        .onClick(() => this.closeLockFlow())

      Column({ space: ROW_GAP }) {
        Text(word(this.seen, this.hasPin ? 'profile.lock.remove' : 'profile.lock'))
          .fontSize(ROW_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')

        if (this.lockStage === LockStage.Password) {
          Text(word(this.seen, 'profile.lock.password.help'))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockPassword, placeholder: word(this.seen, 'signin.password') })
            .type(InputType.Password)
            .width('100%')
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .fontColor(INK)
            .borderRadius(CORNER_FIELD)
            .enabled(!this.lockBusy)
            .onChange((value: string) => {
              this.lockPassword = value;
              this.lockError = '';
            })
            .onSubmit(() => this.confirmLockPassword())
            .accessibilityText(word(this.seen, 'signin.password'))
        } else if (this.lockStage === LockStage.PinFirst) {
          Text(word(this.seen, 'profile.lock.pin.help'))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockFirstPin, placeholder: word(this.seen, 'say.pin') })
            .type(InputType.NUMBER_PASSWORD)
            .maxLength(this.pinDigits)
            .width('100%')
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .fontColor(INK)
            .borderRadius(CORNER_FIELD)
            .onChange((value: string) => {
              this.lockFirstPin = value;
              this.lockError = '';
            })
            .onSubmit(() => this.submitPinStep())
            .accessibilityText(word(this.seen, 'say.pin'))
        } else {
          Text(word(this.seen, 'profile.lock.confirm.help'))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockSecondPin, placeholder: word(this.seen, 'say.pin') })
            .type(InputType.NUMBER_PASSWORD)
            .maxLength(this.pinDigits)
            .width('100%')
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .fontColor(INK)
            .borderRadius(CORNER_FIELD)
            .enabled(!this.lockBusy)
            .onChange((value: string) => {
              this.lockSecondPin = value;
              this.lockError = '';
            })
            .onSubmit(() => this.submitPinStep())
            .accessibilityText(word(this.seen, 'say.pin'))
        }

        if (this.lockError.length > 0) {
          Text(this.lockError)
            .fontSize(FACE_NAME_TYPE)
            .fontColor(JOIN)
            .width('100%')
        }

        Row({ space: ROW_GAP }) {
          Button(word(this.seen, 'common.cancel'))
            .layoutWeight(1)
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
            .fontColor(INK)
            .onClick(() => this.closeLockFlow())
          Button(word(this.seen, this.lockStage === LockStage.PinFirst ? 'common.next' : 'common.done'))
            .layoutWeight(1)
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(ACCENT)
            .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
            .fontColor(INK)
            .enabled(!this.lockBusy)
            .onClick(() => {
              if (this.lockStage === LockStage.Password) {
                this.confirmLockPassword();
              } else {
                this.submitPinStep();
              }
            })
        }
        .width('100%')
      }
      .width('100%')
      .padding(CARD_PAD)
      .margin({ start: LengthMetrics.vp(NOTICE_PAD_SIDE), end: LengthMetrics.vp(NOTICE_PAD_SIDE) })
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.14) })
      .borderRadius(CORNER_PANEL)
    }
    .width('100%')
    .height('100%')
  }
}
