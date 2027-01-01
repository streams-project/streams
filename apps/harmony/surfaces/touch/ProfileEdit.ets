// Add Profile and Edit Profile screens for touch devices, ported from
// `apps/android/surfaces/phone/src/main/kotlin/streams/phone/profiles/{AddProfile,EditProfile}.kt`
// with capture `161811` rounded row cards holding the person's settings (age rating, Profile
// Lock, Display Language, and for the active profile: Audio & Subtitles, Subtitle appearance,
// Autoplay next episode, Autoplay previews, Viewing History, and Clear viewing history).
import { LengthMetrics } from '@kit.ArkUI';
import {
  ADDRESS, AvatarPicture, AvatarSet, Language, Profile, ProfileLimits, ProfileSettings, SettingKey,
} from '../../contract/contract';
import { clearHistoryCommand, commandAction, settingCommand } from '../../contract/effects';
import {
  encodeConfirm, encodePinSet, encodeProfileCreate, encodeProfileLimits, good, readAvatarSets,
  readHello, readLanguageList, readProfile, readProfileLimits, readProfileList, readProfileSettings,
} from '../../contract/read';
import { Pictures, Seen, Shell } from '../../ports/Ports';
import { AgeLimit, ageLevels, AgeView, ageWording, Limits } from './AgeRatings';
import { Face } from './Face';
import { READ_ANYWAY, SKIP_ALL } from './Heard';
import {
  ICON_CHECK, ICON_EPISODES, ICON_FACE, ICON_INFO, ICON_LANGUAGE, ICON_LOCKED, ICON_LOCK_OPEN,
  ICON_NEXT, ICON_PENCIL, ICON_PLAY, ICON_REPORT, ICON_RESTART, ICON_SUBTITLES,
} from './Icons';
import { refusal } from './Page';
import { LineArrow, PageBar, PageSwitch, SECOND_INK } from './Parts';
import { Art } from './Pictures';
import {
  DEFAULT_PROFILE_NAME_MAX, ProfileEditHost, ProfileEditSaver, ProfileEditView, ProfileSnapshot,
} from './ProfileEditSave';
import { fill, lead, number, word, wordFor } from './Words';
import {
  ACCENT, argb, BACK, BLACK, brandFont, CORNER_BUTTON, CORNER_CARD, CORNER_CHIP, CORNER_FIELD,
  CORNER_PANEL, INK, JOIN, MUTED, PLATE, RAISED, round, SUBTITLE_YELLOW,
} from './Theme';
import {
  BADGE_INSET, BAR_BOX, BAR_ICON, CARD_PAD, CHIP_CARET, EDIT_AVATAR_BOX, EDIT_BADGE_BOX,
  EDIT_BADGE_CORNER, EDIT_BADGE_ICON, EDIT_NAME_HIGH, EDIT_NAME_MAX, EDIT_NAME_TYPE, FACE_BOX,
  FACE_LETTER_TYPE, FACE_NAME_TYPE, HAIRLINE, NOTICE_BAR_EDGE, NOTICE_DATE_GAP,
  NOTICE_DATE_TYPE, NOTICE_LIST_PAD, NOTICE_NAME_TYPE, NOTICE_PAD_HIGH, NOTICE_PAD_SIDE,
  ROW_GAP, ROW_NAME_TYPE, SETTINGS_ROW_HIGH, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y,
  SETTINGS_SECTION_GAP, SETTINGS_SUB_GAP, SUBTITLE_CHIP_HIGH, SUBTITLE_PREVIEW_HIGH,
  SUBTITLE_SIZE_LARGE, SUBTITLE_SIZE_SMALL, SUBTITLE_TAB_LINE, TILE_GAP, TITLE_AGE_PAD_SIDE,
  TITLE_AGE_PAD_TOP, TITLE_FACTS_TYPE, TITLE_NAME_TYPE, TITLE_SYNOPSIS_TYPE, TYPED_EDGE_HERE,
  WIDE_BUTTON_GAP, WIDE_BUTTON_HIGH, WIDE_BUTTON_TYPE,
} from './Sizes';

const DEFAULT_PIN_DIGITS: number = 4;

function snapshotOf(person: Profile, fallbackLanguage: string): ProfileSnapshot {
  const lang = person.language !== undefined && person.language.length > 0 ? person.language : fallbackLanguage;
  return {
    id: person.id,
    name: person.name,
    kids: person.kids,
    main: person.main,
    language: lang,
    avatar: person.avatar ?? '',
  };
}

class EditHost implements ProfileEditHost {
  private readonly patchFn: (body: ArrayBuffer, done: (kept: ProfileSnapshot | null, error: string) => void) => void;
  private readonly speakFn: (language: string) => void;
  private readonly leaveFn: () => void;
  private readonly emptyErrorFn: () => string;
  private readonly viewFn: (view: ProfileEditView) => void;

  constructor(
    patchFn: (body: ArrayBuffer, done: (kept: ProfileSnapshot | null, error: string) => void) => void,
    speakFn: (language: string) => void,
    leaveFn: () => void,
    emptyErrorFn: () => string,
    viewFn: (view: ProfileEditView) => void,
  ) {
    this.patchFn = patchFn;
    this.speakFn = speakFn;
    this.leaveFn = leaveFn;
    this.emptyErrorFn = emptyErrorFn;
    this.viewFn = viewFn;
  }

  patch(body: ArrayBuffer, done: (kept: ProfileSnapshot | null, error: string) => void): void {
    this.patchFn(body, done);
  }

  onSpeak(language: string): void {
    this.speakFn(language);
  }

  onLeave(): void {
    this.leaveFn();
  }

  emptyNameError(): string {
    return this.emptyErrorFn();
  }

  onView(view: ProfileEditView): void {
    this.viewFn(view);
  }
}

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
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Event leave: () => void = () => {};

  @Local name: string = '';
  @Local kids: boolean = false;
  @Local nameError: string = '';
  @Local nameFocused: boolean = false;
  @Local saving: boolean = false;
  @Local defaultAvatar: string = '';
  private nameMax: number = DEFAULT_PROFILE_NAME_MAX;

  aboutToAppear(): void {
    this.shell.holdBack?.(() => {
      this.leave();
      return true;
    });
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

  aboutToDisappear(): void {
    this.shell.holdBack?.(null);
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
        this.nameError = refusal(this.seen, replyBody);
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
      PageBar({
        seen: this.seen,
        name: word(this.seen, 'profile.add'),
        back: () => this.leave(),
      })

      Scroll() {
        Column({ space: WIDE_BUTTON_GAP }) {
          Text(fill(word(this.seen, 'profile.add.help'), 'brand', this.seen.brand))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(FACE_NAME_TYPE)
            .fontColor(SECOND_INK)
            .textAlign(TextAlign.Center)
            .width('100%')

          Stack() {
            if (this.defaultAvatar.length > 0 && this.seen.server.length > 0) {
              Art({
                url: this.seen.server + this.defaultAvatar,
                wide: EDIT_AVATAR_BOX,
                high: EDIT_AVATAR_BOX,
                pictures: this.pictures,
              })
            } else {
              Text(this.previewLetter())
                .fontFamily(brandFont(this.seen, 800))
                .fontSize(FACE_LETTER_TYPE)
                .fontWeight(FontWeight.Bolder)
                .fontColor(INK)
            }
          }
          .width(EDIT_AVATAR_BOX)
          .height(EDIT_AVATAR_BOX)
          .backgroundColor(this.kids ? JOIN : ACCENT)
          .borderRadius(CORNER_CARD)
          .clip(true)
          .accessibilityLevel(SKIP_ALL)

          Column({ space: NOTICE_DATE_GAP }) {
            TextInput({ text: this.name, placeholder: word(this.seen, 'profile.name') })
              .fontFamily(brandFont(this.seen))
              .width('100%')
              .constraintSize({ maxWidth: EDIT_NAME_MAX })
              .height(EDIT_NAME_HIGH)
              .backgroundColor(argb(INK, 0.16))
              .fontColor(INK)
              .caretColor(INK)
              .placeholderColor(MUTED)
              .fontSize(EDIT_NAME_TYPE)
              .border({
                width: this.nameFocused || this.nameError.length > 0 ? TYPED_EDGE_HERE : 0,
                color: this.nameError.length > 0 ? JOIN : INK,
              })
              .borderRadius(CORNER_FIELD)
              .maxLength(this.nameMax)
              .enterKeyType(EnterKeyType.Done)
              .onFocus(() => {
                this.nameFocused = true;
              })
              .onBlur(() => {
                this.nameFocused = false;
              })
              .onChange((value: string) => {
                if (value !== this.name) {
                  this.name = value;
                  this.nameError = '';
                }
              })
              .onSubmit(() => this.save())
              .accessibilityText(word(this.seen, 'profile.name'))
              .accessibilityDescription(this.nameError)

            if (this.nameError.length > 0) {
              Text(this.nameError)
                .textAlign(lead(this.seen, this.nameError))
                .fontFamily(brandFont(this.seen, 500))
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(JOIN)
                .width('100%')
                .constraintSize({ maxWidth: EDIT_NAME_MAX })
            }
          }
          .width('100%')
          .alignItems(HorizontalAlign.Center)

          Row({ space: ROW_GAP }) {
            Image(ICON_FACE)
              .width(BAR_ICON)
              .height(BAR_ICON)
              .fillColor(INK)
              .accessibilityLevel(SKIP_ALL)
            Column({ space: SETTINGS_SUB_GAP }) {
              Text(word(this.seen, 'profile.age.kids'))
                .textAlign(lead(this.seen, word(this.seen, 'profile.age.kids')))
                .fontFamily(brandFont(this.seen, 700))
                .fontSize(NOTICE_NAME_TYPE)
                .fontWeight(FontWeight.Bold)
                .fontColor(INK)
                .width('100%')
              Text(word(this.seen, 'profile.age.kids.help'))
                .textAlign(lead(this.seen, word(this.seen, 'profile.age.kids.help')))
                .fontFamily(brandFont(this.seen, 400))
                .fontSize(NOTICE_DATE_TYPE)
                .fontColor(SECOND_INK)
                .width('100%')
            }
            .layoutWeight(1)
            .alignItems(HorizontalAlign.Start)

            PageSwitch({
              on: this.kids,
              says: word(this.seen, 'profile.add.kids'),
              changed: (isOn: boolean) => {
                this.kids = isOn;
              },
            })
          }
          .width('100%')
          .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
          .padding({
            start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
            end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
            top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
            bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
          })
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)
          .alignItems(VerticalAlign.Center)

          Row() {
            Text(word(this.seen, 'common.save'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WIDE_BUTTON_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(this.saving ? MUTED : BACK)
          }
          .width('100%')
          .height(WIDE_BUTTON_HIGH)
          .justifyContent(FlexAlign.Center)
          .alignItems(VerticalAlign.Center)
          .backgroundColor(this.saving ? RAISED : INK)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .enabled(!this.saving)
          .onClick(() => this.save())
          .focusable(true)
          .accessibilityGroup(true)
          .accessibilityLevel(READ_ANYWAY)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(CARD_PAD),
          end: LengthMetrics.vp(CARD_PAD),
          top: LengthMetrics.vp(CARD_PAD),
          bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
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
    .padding({ top: LengthMetrics.vp(this.topInset) })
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
  @Param topInset: number = 0;
  @Param bottomInset: number = 0;
  @Event leave: () => void = () => {};

  @Local name: string = '';
  @Local avatar: string = '';
  @Local kids: boolean = false;
  @Local language: string = '';
  @Local hasPin: boolean = false;
  @Local nameError: string = '';
  @Local saveError: string = '';
  @Local nameFocused: boolean = false;
  @Local deleting: boolean = false;
  @Local avatarSets: AvatarSet[] = [];
  @Local languages: Language[] = [];

  // Active-profile personal playback & subtitle settings (capture 161811).
  @Local autoplayNext: boolean = true;
  @Local autoplayPreviews: boolean = true;
  @Local audioLang: string = '';
  @Local subLang: string = '';
  @Local subSize: string = '1';
  @Local subColor: string = '';
  @Local subBg: string = 'none';
  @Local historyCleared: boolean = false;

  @Local pickAvatar: boolean = false;
  @Local pickLanguage: boolean = false;
  @Local pickSpoken: boolean = false;
  @Local spokenSubTab: boolean = false;
  @Local showSubtitleLook: boolean = false;
  @Local askClearHistory: boolean = false;
  @Local askDelete: boolean = false;
  @Local lockStage: LockStage = LockStage.None;
  @Local lockPassword: string = '';
  @Local lockFirstPin: string = '';
  @Local lockSecondPin: string = '';
  @Local lockError: string = '';
  @Local lockBusy: boolean = false;
  @Local ages: AgeView = { rating: '', failed: '', asking: false, busy: false, refused: '' };
  @Local showAges: boolean = false;
  @Local agePassword: string = '';
  @Local limitsRefused: boolean = false;

  private nameMax: number = DEFAULT_PROFILE_NAME_MAX;
  private pinDigits: number = DEFAULT_PIN_DIGITS;
  private saver: ProfileEditSaver | null = null;
  private age: AgeLimit | null = null;
  private keptKids: boolean = false;
  private readonly editedSettings: Set<SettingKey> = new Set<SettingKey>();

  private isActiveProfile(): boolean {
    return this.start.id === this.seen.active;
  }

  private applyView(view: ProfileEditView): void {
    this.name = view.name;
    this.kids = view.kids;
    this.language = view.language;
    this.avatar = view.avatar;
    this.nameError = view.nameError;
    this.saveError = view.saveError;
  }

  private shownError(): string {
    return this.nameError.length > 0 ? this.nameError : this.saveError;
  }

  private close(): void {
    if (this.saver !== null) {
      this.saver.close();
    } else {
      this.leave();
    }
  }

  private handleBack(): boolean {
    if (this.ages.asking) {
      this.closeAgePassword();
      return true;
    }
    if (this.showAges) {
      this.showAges = false;
      return true;
    }
    if (this.showSubtitleLook) {
      this.showSubtitleLook = false;
      return true;
    }
    if (this.pickAvatar) {
      this.pickAvatar = false;
      return true;
    }
    if (this.pickLanguage) {
      this.pickLanguage = false;
      return true;
    }
    if (this.pickSpoken) {
      this.pickSpoken = false;
      return true;
    }
    if (this.askClearHistory) {
      this.askClearHistory = false;
      return true;
    }
    if (this.askDelete) {
      this.askDelete = false;
      return true;
    }
    if (this.lockStage !== LockStage.None) {
      this.closeLockFlow();
      return true;
    }
    this.close();
    return true;
  }

  aboutToAppear(): void {
    const initial = snapshotOf(this.start, this.seen.language);
    this.hasPin = this.start.has_pin;
    const path = '/v1/profiles/' + encodeURIComponent(this.start.id);
    const host = new EditHost(
      (body: ArrayBuffer, done: (kept: ProfileSnapshot | null, error: string) => void): void => {
        this.shell.send('PATCH', path, body, (status: number, replyBody: ArrayBuffer): void => {
          const updated = good(status) ? readProfile(replyBody) : null;
          if (updated !== null) {
            this.shell.keep(updated);
            done(snapshotOf(updated, this.seen.language), '');
            // A change of Kids may move the level the server keeps.
            if (updated.kids !== this.keptKids) {
              this.keptKids = updated.kids;
              this.readLimits();
            }
          } else {
            done(null, refusal(this.seen, replyBody));
          }
        });
      },
      (language: string): void => {
        this.shell.speak(language);
      },
      (): void => {
        this.leave();
      },
      (): string => word(this.seen, 'error.name'),
      (view: ProfileEditView): void => {
        this.applyView(view);
      },
    );
    this.saver = new ProfileEditSaver(initial, this.isActiveProfile(), host);
    this.applyView(this.saver.view());
    this.keptKids = this.start.kids;
    this.age = new AgeLimit({
      put: (next: Limits, done: (status: number) => void): void => {
        const limits: ProfileLimits = { age_rating: next.age_rating, blocked_titles: next.blocked_titles };
        this.shell.send('PUT', '/v1/profiles/' + encodeURIComponent(this.start.id) + '/limits', encodeProfileLimits(limits), (status: number, _body: ArrayBuffer): void => {
          done(status);
        });
      },
      confirm: (password: string, done: (status: number) => void): void => {
        this.shell.send('POST', '/v1/auth/confirm', encodeConfirm(password), (status: number, _body: ArrayBuffer): void => {
          done(status);
        });
      },
      onView: (view: AgeView): void => {
        this.ages = view;
      },
    });
    this.readLimits();

    this.shell.holdBack?.(() => this.handleBack());

    this.shell.ask('/v1/hello', (status: number, body: ArrayBuffer): void => {
      if (!good(status)) {
        return;
      }
      const hello = readHello(body);
      if (hello?.limits?.profile_name_max !== undefined) {
        this.nameMax = hello.limits.profile_name_max;
        this.saver?.setNameMax(this.nameMax);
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
    if (this.isActiveProfile()) {
      this.shell.ask('/v1/profiles/me/settings', (status: number, body: ArrayBuffer): void => {
        if (!this.isActiveProfile() || !good(status)) {
          return;
        }
        const loaded: ProfileSettings | null = readProfileSettings(body);
        if (loaded === null) {
          return;
        }
        if (!this.editedSettings.has('autoplay_next')) {
          this.autoplayNext = loaded.autoplay_next;
        }
        if (!this.editedSettings.has('autoplay_previews')) {
          this.autoplayPreviews = loaded.autoplay_previews;
        }
        if (!this.editedSettings.has('audio_language')) {
          this.audioLang = loaded.audio_language ?? '';
        }
        if (!this.editedSettings.has('subtitle_language')) {
          this.subLang = loaded.subtitle_language ?? '';
        }
        const style = loaded.subtitle_style;
        if (style !== undefined && !this.editedSettings.has('subtitle_style')) {
          this.subSize = style['size'] ?? '1';
          this.subColor = style['color'] ?? '';
          this.subBg = style['background'] ?? 'none';
        }
      });
    }
  }

  aboutToDisappear(): void {
    this.shell.holdBack?.(null);
    this.saver?.onDisappear();
  }

  private sendSetting(key: SettingKey, value: string): void {
    this.editedSettings.add(key);
    this.shell.act(commandAction(settingCommand(key, value)));
  }

  private isYellow(): boolean {
    return this.subColor.toLowerCase() === SUBTITLE_YELLOW;
  }

  private hasBlackBg(): boolean {
    return this.subBg === 'black' || this.subBg === BLACK;
  }

  private sendSubtitleStyle(): void {
    const color = this.isYellow() ? SUBTITLE_YELLOW : INK;
    const bg = this.hasBlackBg() ? 'black' : 'none';
    const json = '{"size":"' + this.subSize + '","color":"' + color + '","background":"' + bg + '"}';
    this.sendSetting('subtitle_style', json);
  }

  private subtitleSizeLabel(): string {
    if (this.subSize === '0') {
      return word(this.seen, 'settings.size_small');
    }
    if (this.subSize === '2') {
      return word(this.seen, 'settings.size_large');
    }
    return word(this.seen, 'settings.size_medium');
  }

  private previewFontSize(): number {
    if (this.subSize === '0') {
      return TITLE_FACTS_TYPE;
    }
    if (this.subSize === '2') {
      return TITLE_NAME_TYPE;
    }
    return TITLE_SYNOPSIS_TYPE;
  }

  private languageName(code: string): string {
    for (const item of this.languages) {
      if (item.code === code) {
        return item.name;
      }
    }
    return code;
  }

  private spokenSummary(): string {
    const named: string[] = [];
    if (this.audioLang.length > 0) {
      named.push(this.languageName(this.audioLang));
    }
    if (this.subLang.length > 0) {
      named.push(this.languageName(this.subLang));
    }
    return named.length === 0 ? word(this.seen, 'settings.languages') : named.join(', ');
  }

  private deleteProfile(): void {
    if (this.start.main || this.deleting) {
      return;
    }
    this.deleting = true;
    this.askDelete = false;
    this.shell.send('DELETE', '/v1/profiles/' + encodeURIComponent(this.start.id), new ArrayBuffer(0), (status: number, replyBody: ArrayBuffer): void => {
      if (!good(status)) {
        this.deleting = false;
        this.saver?.reportError(refusal(this.seen, replyBody));
        return;
      }
      this.saver?.markDeleted();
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

  private readLimits(): void {
    const mark: number = this.age?.mark() ?? 0;
    this.shell.ask('/v1/profiles/' + encodeURIComponent(this.start.id) + '/limits', (status: number, body: ArrayBuffer): void => {
      const limits = good(status) ? readProfileLimits(body) : null;
      this.limitsRefused = limits === null;
      if (limits !== null) {
        this.age?.hold({ age_rating: limits.age_rating, blocked_titles: limits.blocked_titles }, mark);
      }
    });
  }

  private ageName(rating: string, kids: boolean): string {
    const said = ageWording(rating, kids);
    return fill(wordFor(this.seen, said.name), 'age', number(said.age));
  }

  private ageHelp(rating: string, kids: boolean): string {
    return wordFor(this.seen, ageWording(rating, kids).help);
  }

  private ageCard(): string[] {
    return this.ages.rating.length > 0 ? [this.ageName(this.ages.rating, this.kids)] : [];
  }

  /** With no level to show, the Kids switch keeps its old place on the main page. */
  private kidsAlone(): boolean {
    return !this.start.main && this.limitsRefused && this.ages.rating.length === 0;
  }

  private closeAgePassword(): void {
    this.agePassword = '';
    this.age?.dismiss();
  }

  private sendAgePassword(): void {
    const typed = this.agePassword;
    this.agePassword = '';
    this.age?.password(typed);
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
    if (this.showSubtitleLook) {
      this.subtitleLookScreen()
    } else {
      Stack({ alignContent: Alignment.TopStart }) {
        Column() {
          PageBar({
            seen: this.seen,
            name: word(this.seen, 'profile.edit'),
            back: () => this.close(),
          })

          Scroll() {
            Column({ space: SETTINGS_SECTION_GAP }) {
              // Centered 108 vp avatar + white 26 vp rounded-square pencil badge (capture 161811).
              Stack({ alignContent: Alignment.BottomEnd }) {
                Face({
                  seen: this.seen,
                  person: previewOf(this.start, this.name.length > 0 ? this.name : this.start.name, this.kids, this.avatar),
                  server: this.seen.server,
                  pictures: this.pictures,
                  box: EDIT_AVATAR_BOX,
                  letterType: FACE_LETTER_TYPE,
                })
                Stack() {
                  Image(ICON_PENCIL)
                    .width(EDIT_BADGE_ICON)
                    .height(EDIT_BADGE_ICON)
                    .fillColor(BACK)
                    .accessibilityLevel(SKIP_ALL)
                }
                .width(EDIT_BADGE_BOX)
                .height(EDIT_BADGE_BOX)
                .backgroundColor(INK)
                .borderRadius(EDIT_BADGE_CORNER)
                .offset({ x: BADGE_INSET, y: BADGE_INSET })
                .accessibilityLevel(SKIP_ALL)
              }
              .width(EDIT_AVATAR_BOX)
              .height(EDIT_AVATAR_BOX)
              .margin({ bottom: LengthMetrics.vp(CARD_PAD) })
              .onClick(() => {
                if (this.avatarSets.length > 0) {
                  this.pickAvatar = true;
                }
              })
              .focusable(true)
              .accessibilityGroup(true)
              .accessibilityText(word(this.seen, 'say.avatar_pick'))

              // Centered 301 x 56 vp name field (capture 161811).
              Column({ space: NOTICE_DATE_GAP }) {
                TextInput({ text: this.name, placeholder: word(this.seen, 'profile.name') })
                  .fontFamily(brandFont(this.seen))
                  .width('100%')
                  .constraintSize({ maxWidth: EDIT_NAME_MAX })
                  .height(EDIT_NAME_HIGH)
                  .backgroundColor(argb(INK, 0.16))
                  .fontColor(INK)
                  .caretColor(INK)
                  .placeholderColor(MUTED)
                  .fontSize(EDIT_NAME_TYPE)
                  .border({
                    width: this.nameFocused || this.nameError.length > 0 ? TYPED_EDGE_HERE : 0,
                    color: this.nameError.length > 0 ? JOIN : INK,
                  })
                  .borderRadius(CORNER_FIELD)
                  .maxLength(this.nameMax)
                  .enterKeyType(EnterKeyType.Done)
                  .onFocus(() => {
                    this.nameFocused = true;
                  })
                  .onBlur(() => {
                    this.nameFocused = false;
                    this.saver?.saveName();
                  })
                  .onChange((value: string) => {
                    this.saver?.onNameInput(value);
                  })
                  .onSubmit(() => {
                    this.saver?.saveName();
                  })
                  .accessibilityText(word(this.seen, 'profile.name'))
                  .accessibilityDescription(this.shownError())

                if (this.nameError.length > 0) {
                  Text(this.nameError)
                    .textAlign(lead(this.seen, this.nameError))
                    .fontFamily(brandFont(this.seen, 500))
                    .fontSize(NOTICE_DATE_TYPE)
                    .fontColor(JOIN)
                    .width('100%')
                    .constraintSize({ maxWidth: EDIT_NAME_MAX })
                }
                if (this.saveError.length > 0 && this.saveError !== this.nameError) {
                  Text(this.saveError)
                    .textAlign(lead(this.seen, this.saveError))
                    .fontFamily(brandFont(this.seen, 500))
                    .fontSize(NOTICE_DATE_TYPE)
                    .fontColor(JOIN)
                    .width('100%')
                    .constraintSize({ maxWidth: EDIT_NAME_MAX })
                }
              }
              .width('100%')
              .padding({ bottom: LengthMetrics.vp(ROW_GAP) })
              .alignItems(HorizontalAlign.Center)

              // Age rating card, once the server has said what it keeps. A builder keeps the
              // words it was first handed, so the card is made again when they change.
              ForEach(this.ageCard(), (name: string) => {
                this.optionCard(
                  ICON_REPORT,
                  INK,
                  name,
                  this.ageHelp(this.ages.rating, this.kids),
                  () => { this.showAges = true; },
                )
              }, (name: string) => name)

              if (this.kidsAlone()) {
                this.switchCard(
                  ICON_FACE,
                  word(this.seen, 'profile.age.kids'),
                  word(this.seen, 'profile.age.kids.help'),
                  word(this.seen, 'profile.add.kids'),
                  this.kids,
                  (isOn: boolean) => { this.saver?.saveKids(isOn); },
                )
              }

              // Profile Lock card (capture 161811).
              this.optionCard(
                this.hasPin ? ICON_LOCKED : ICON_LOCK_OPEN,
                this.hasPin ? ACCENT : INK,
                word(this.seen, 'profile.lock'),
                word(this.seen, this.hasPin ? 'settings.on' : 'profile.settings.lock'),
                () => this.startLockFlow(),
              )

              // Display Language card (capture 161811).
              this.optionCard(
                ICON_LANGUAGE,
                INK,
                word(this.seen, 'profile.language'),
                this.currentLanguageLabel(),
                () => {
                  if (this.languages.length > 0) {
                    this.pickLanguage = true;
                  }
                },
              )

              // Active profile personal settings (capture 161811).
              if (this.isActiveProfile()) {
                this.optionCard(
                  ICON_SUBTITLES,
                  INK,
                  word(this.seen, 'player.audio_subtitles'),
                  this.spokenSummary(),
                  () => {
                    this.spokenSubTab = false;
                    this.pickSpoken = true;
                  },
                )
                this.optionCard(
                  ICON_INFO,
                  INK,
                  word(this.seen, 'settings.subtitles'),
                  this.subtitleSizeLabel(),
                  () => { this.showSubtitleLook = true; },
                )
                this.switchCard(
                  ICON_NEXT,
                  word(this.seen, 'settings.autoplay_next'),
                  '',
                  word(this.seen, 'settings.autoplay_next'),
                  this.autoplayNext,
                  (isOn: boolean) => {
                    if (isOn === this.autoplayNext) {
                      return;
                    }
                    this.autoplayNext = isOn;
                    this.sendSetting('autoplay_next', isOn ? 'true' : 'false');
                  },
                )
                this.switchCard(
                  ICON_PLAY,
                  word(this.seen, 'settings.autoplay_previews'),
                  '',
                  word(this.seen, 'settings.autoplay_previews'),
                  this.autoplayPreviews,
                  (isOn: boolean) => {
                    if (isOn === this.autoplayPreviews) {
                      return;
                    }
                    this.autoplayPreviews = isOn;
                    this.sendSetting('autoplay_previews', isOn ? 'true' : 'false');
                  },
                )
                this.optionCard(
                  ICON_EPISODES,
                  INK,
                  word(this.seen, 'settings.history'),
                  '',
                  () => {
                    this.saver?.flushBeforeNavigate();
                    this.leave();
                    this.shell.go(ADDRESS.ACTIVITY);
                  },
                )
                this.optionCard(
                  ICON_RESTART,
                  INK,
                  word(this.seen, this.historyCleared ? 'settings.cleared' : 'settings.clear_history'),
                  '',
                  () => {
                    if (!this.historyCleared) {
                      this.askClearHistory = true;
                    }
                  },
                )
              }

              // Delete Profile footer (non-main only).
              if (!this.start.main) {
                if (this.askDelete) {
                  Column({ space: NOTICE_DATE_GAP }) {
                    Text(word(this.seen, 'profile.delete.ask'))
                      .textAlign(lead(this.seen, word(this.seen, 'profile.delete.ask')))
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
                      .onClick(() => { this.askDelete = false; })

                      Row() {
                        Text(word(this.seen, 'say.delete'))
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
                      .onClick(() => this.deleteProfile())
                    }
                    .width('100%')
                  }
                  .width('100%')
                  .padding(CARD_PAD)
                  .margin({ top: LengthMetrics.vp(CARD_PAD) })
                  .backgroundColor(PLATE)
                  .borderRadius(CORNER_CARD)
                } else {
                  Row() {
                    Text(word(this.seen, 'profile.delete'))
                      .fontFamily(brandFont(this.seen, 700))
                      .fontSize(WIDE_BUTTON_TYPE)
                      .fontWeight(FontWeight.Bold)
                      .fontColor(JOIN)
                  }
                  .width('100%')
                  .height(WIDE_BUTTON_HIGH)
                  .margin({ top: LengthMetrics.vp(CARD_PAD) })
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
              start: LengthMetrics.vp(CARD_PAD),
              end: LengthMetrics.vp(CARD_PAD),
              top: LengthMetrics.vp(NOTICE_BAR_EDGE),
              bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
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
        .padding({ top: LengthMetrics.vp(this.topInset) })

        if (this.pickAvatar) {
          this.avatarPickerOverlay()
        }

        if (this.pickLanguage) {
          this.languagePickerOverlay()
        }

        if (this.pickSpoken) {
          this.spokenPickerOverlay()
        }

        if (this.askClearHistory) {
          this.clearHistoryOverlay()
        }

        if (this.lockStage !== LockStage.None) {
          this.lockOverlay()
        }

        if (this.showAges) {
          this.agePageOverlay()
        }

        if (this.ages.asking) {
          this.agePasswordOverlay()
        }
      }
      .width('100%')
      .height('100%')
      .backgroundColor(BACK)
    }
  }

  @Builder
  optionCard(icon: Resource, iconTint: string, title: string, subtitle: string, run: () => void) {
    Row({ space: ROW_GAP }) {
      Image(icon)
        .width(BAR_ICON)
        .height(BAR_ICON)
        .fillColor(iconTint)
        .accessibilityLevel(SKIP_ALL)
      Column({ space: SETTINGS_SUB_GAP }) {
        Text(title)
          .textAlign(lead(this.seen, title))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
        if (subtitle.length > 0) {
          Text(subtitle)
            .textAlign(lead(this.seen, subtitle))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(SECOND_INK)
            .maxLines(2)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
            .width('100%')
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
      LineArrow({ seen: this.seen })
    }
    .width('100%')
    .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
    .padding({
      start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
      bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
    })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityLevel(READ_ANYWAY)
  }

  @Builder
  switchCard(icon: Resource, title: string, subtitle: string, says: string, on: boolean, changed: (v: boolean) => void) {
    Row({ space: ROW_GAP }) {
      Image(icon)
        .width(BAR_ICON)
        .height(BAR_ICON)
        .fillColor(INK)
        .accessibilityLevel(SKIP_ALL)
      Column({ space: SETTINGS_SUB_GAP }) {
        Text(title)
          .textAlign(lead(this.seen, title))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(NOTICE_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
        if (subtitle.length > 0) {
          Text(subtitle)
            .textAlign(lead(this.seen, subtitle))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(NOTICE_DATE_TYPE)
            .fontColor(SECOND_INK)
            .width('100%')
        }
      }
      .layoutWeight(1)
      .alignItems(HorizontalAlign.Start)
      PageSwitch({ on: on, says: says, changed: changed })
    }
    .width('100%')
    .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
    .padding({
      start: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      end: LengthMetrics.vp(SETTINGS_ROW_PAD_X),
      top: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
      bottom: LengthMetrics.vp(SETTINGS_ROW_PAD_Y),
    })
    .backgroundColor(PLATE)
    .border({ width: HAIRLINE, color: argb(INK, 0.08) })
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
  }

  @Builder
  subtitleLookScreen() {
    Column() {
      PageBar({
        seen: this.seen,
        name: word(this.seen, 'settings.subtitles'),
        back: () => { this.showSubtitleLook = false; },
      })

      Scroll() {
        Column({ space: SETTINGS_SECTION_GAP }) {
          Stack({ alignContent: Alignment.Bottom }) {
            Text(word(this.seen, 'settings.subtitle_preview'))
              .fontFamily(brandFont(this.seen, 600))
              .fontSize(this.previewFontSize())
              .fontWeight(FontWeight.Medium)
              .fontColor(this.isYellow() ? SUBTITLE_YELLOW : INK)
              .backgroundColor(this.hasBlackBg() ? BLACK : argb(BLACK, 0))
              .borderRadius(CORNER_CHIP)
              .padding({
                start: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
                end: LengthMetrics.vp(TITLE_AGE_PAD_SIDE),
                top: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
                bottom: LengthMetrics.vp(TITLE_AGE_PAD_TOP),
              })
              .margin({ bottom: LengthMetrics.vp(CARD_PAD) })
          }
          .width('100%')
          .height(SUBTITLE_PREVIEW_HIGH)
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)

          // Text size (A / A / A)
          Row({ space: ROW_GAP }) {
            Text(word(this.seen, 'settings.subtitle_size'))
              .textAlign(lead(this.seen, word(this.seen, 'settings.subtitle_size')))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(NOTICE_NAME_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .layoutWeight(1)
            Row({ space: NOTICE_DATE_GAP }) {
              this.sizeChip('0', SUBTITLE_SIZE_SMALL, word(this.seen, 'settings.size_small'))
              this.sizeChip('1', NOTICE_NAME_TYPE, word(this.seen, 'settings.size_medium'))
              this.sizeChip('2', SUBTITLE_SIZE_LARGE, word(this.seen, 'settings.size_large'))
            }
          }
          .width('100%')
          .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
          .padding({ start: LengthMetrics.vp(SETTINGS_ROW_PAD_X), end: LengthMetrics.vp(SETTINGS_ROW_PAD_X) })
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)
          .alignItems(VerticalAlign.Center)

          // Text colour (White / Yellow)
          Row({ space: ROW_GAP }) {
            Text(word(this.seen, 'settings.subtitle_color'))
              .textAlign(lead(this.seen, word(this.seen, 'settings.subtitle_color')))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(NOTICE_NAME_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .layoutWeight(1)
            Row({ space: NOTICE_DATE_GAP }) {
              this.choiceChip(word(this.seen, 'settings.color_white'), !this.isYellow(), () => {
                this.subColor = INK;
                this.sendSubtitleStyle();
              })
              this.choiceChip(word(this.seen, 'settings.color_yellow'), this.isYellow(), () => {
                this.subColor = SUBTITLE_YELLOW;
                this.sendSubtitleStyle();
              })
            }
          }
          .width('100%')
          .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
          .padding({ start: LengthMetrics.vp(SETTINGS_ROW_PAD_X), end: LengthMetrics.vp(SETTINGS_ROW_PAD_X) })
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)
          .alignItems(VerticalAlign.Center)

          // Background (None / Black)
          Row({ space: ROW_GAP }) {
            Text(word(this.seen, 'settings.subtitle_background'))
              .textAlign(lead(this.seen, word(this.seen, 'settings.subtitle_background')))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(NOTICE_NAME_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
              .layoutWeight(1)
            Row({ space: NOTICE_DATE_GAP }) {
              this.choiceChip(word(this.seen, 'settings.bg_none'), !this.hasBlackBg(), () => {
                this.subBg = 'none';
                this.sendSubtitleStyle();
              })
              this.choiceChip(word(this.seen, 'settings.bg_black'), this.hasBlackBg(), () => {
                this.subBg = 'black';
                this.sendSubtitleStyle();
              })
            }
          }
          .width('100%')
          .constraintSize({ minHeight: SETTINGS_ROW_HIGH })
          .padding({ start: LengthMetrics.vp(SETTINGS_ROW_PAD_X), end: LengthMetrics.vp(SETTINGS_ROW_PAD_X) })
          .backgroundColor(PLATE)
          .border({ width: HAIRLINE, color: argb(INK, 0.08) })
          .borderRadius(CORNER_CARD)
          .alignItems(VerticalAlign.Center)
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(CARD_PAD),
          end: LengthMetrics.vp(CARD_PAD),
          top: LengthMetrics.vp(SETTINGS_SECTION_GAP),
          bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
        })
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
    }
    .width('100%')
    .height('100%')
    .padding({ top: LengthMetrics.vp(this.topInset) })
    .backgroundColor(BACK)
  }

  @Builder
  sizeChip(code: string, sampleSize: number, spoken: string) {
    Row() {
      Text('A')
        .fontFamily(brandFont(this.seen, 700))
        .fontSize(sampleSize)
        .fontWeight(FontWeight.Bold)
        .fontColor(this.subSize === code ? BACK : INK)
    }
    .constraintSize({ minWidth: BAR_BOX, minHeight: SUBTITLE_CHIP_HIGH })
    .padding({ start: LengthMetrics.vp(ROW_GAP), end: LengthMetrics.vp(ROW_GAP) })
    .backgroundColor(this.subSize === code ? INK : argb(INK, 0.08))
    .borderRadius(CORNER_CHIP)
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .onClick(() => {
      this.subSize = code;
      this.sendSubtitleStyle();
    })
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(spoken)
  }

  @Builder
  choiceChip(label: string, on: boolean, run: () => void) {
    Row() {
      Text(label)
        .fontFamily(brandFont(this.seen, 500))
        .fontSize(FACE_NAME_TYPE)
        .fontColor(on ? BACK : INK)
    }
    .constraintSize({ minWidth: BAR_BOX, minHeight: SUBTITLE_CHIP_HIGH })
    .padding({ start: LengthMetrics.vp(ROW_GAP), end: LengthMetrics.vp(ROW_GAP) })
    .backgroundColor(on ? INK : argb(INK, 0.08))
    .borderRadius(CORNER_CHIP)
    .justifyContent(FlexAlign.Center)
    .alignItems(VerticalAlign.Center)
    .onClick(run)
    .focusable(true)
    .accessibilityGroup(true)
  }

  @Builder
  spokenPickerOverlay() {
    Column() {
      PageBar({
        seen: this.seen,
        name: word(this.seen, 'player.audio_subtitles'),
        back: () => { this.pickSpoken = false; },
      })

      Row() {
        Column() {
          Text(word(this.seen, 'player.audio'))
            .fontFamily(brandFont(this.seen, !this.spokenSubTab ? 700 : 500))
            .fontSize(NOTICE_NAME_TYPE)
            .fontColor(!this.spokenSubTab ? INK : MUTED)
            .padding({ top: LengthMetrics.vp(ROW_GAP), bottom: LengthMetrics.vp(ROW_GAP) })
          Stack().width('100%').height(!this.spokenSubTab ? SUBTITLE_TAB_LINE : HAIRLINE).backgroundColor(!this.spokenSubTab ? ACCENT : argb(INK, 0.1))
        }
        .layoutWeight(1)
        .onClick(() => { this.spokenSubTab = false; })

        Column() {
          Text(word(this.seen, 'player.subtitles'))
            .fontFamily(brandFont(this.seen, this.spokenSubTab ? 700 : 500))
            .fontSize(NOTICE_NAME_TYPE)
            .fontColor(this.spokenSubTab ? INK : MUTED)
            .padding({ top: LengthMetrics.vp(ROW_GAP), bottom: LengthMetrics.vp(ROW_GAP) })
          Stack().width('100%').height(this.spokenSubTab ? SUBTITLE_TAB_LINE : HAIRLINE).backgroundColor(this.spokenSubTab ? ACCENT : argb(INK, 0.1))
        }
        .layoutWeight(1)
        .onClick(() => { this.spokenSubTab = true; })
      }
      .width('100%')

      List({ space: TILE_GAP }) {
        if (this.spokenSubTab) {
          ListItem() {
            this.languageChoiceRow(word(this.seen, 'player.subtitles_off'), this.subLang.length === 0, () => {
              this.subLang = '';
              this.sendSetting('subtitle_language', '');
            })
          }
        }
        Repeat<Language>(this.languages)
          .each((held: RepeatItem<Language>) => {
            ListItem() {
              this.languageChoiceRow(
                held.item.name,
                this.spokenSubTab ? this.subLang === held.item.code : this.audioLang === held.item.code,
                () => {
                  if (this.spokenSubTab) {
                    this.subLang = held.item.code;
                    this.sendSetting('subtitle_language', held.item.code);
                  } else {
                    this.audioLang = held.item.code;
                    this.sendSetting('audio_language', held.item.code);
                  }
                },
              )
            }
          })
          .key((item: Language) => item.code)
          .virtualScroll()
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .padding({
        start: LengthMetrics.vp(CARD_PAD),
        end: LengthMetrics.vp(CARD_PAD),
        top: LengthMetrics.vp(NOTICE_LIST_PAD),
        bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
      })
    }
    .width('100%')
    .height('100%')
    .padding({ top: LengthMetrics.vp(this.topInset) })
    .backgroundColor(BACK)
  }

  @Builder
  languageChoiceRow(label: string, chosen: boolean, pick: () => void) {
    Row() {
      Text(label)
        .textAlign(lead(this.seen, label))
        .fontFamily(brandFont(this.seen, chosen ? 700 : 400))
        .fontSize(NOTICE_NAME_TYPE)
        .fontWeight(chosen ? FontWeight.Bold : FontWeight.Normal)
        .fontColor(chosen ? ACCENT : INK)
        .layoutWeight(1)
      if (chosen) {
        Image(ICON_CHECK)
          .width(CHIP_CARET)
          .height(CHIP_CARET)
          .fillColor(ACCENT)
          .accessibilityLevel(SKIP_ALL)
      }
    }
    .width('100%')
    .constraintSize({ minHeight: WIDE_BUTTON_HIGH })
    .padding({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
    .backgroundColor(PLATE)
    .borderRadius(CORNER_CARD)
    .alignItems(VerticalAlign.Center)
    .onClick(pick)
    .focusable(true)
    .accessibilityGroup(true)
  }

  @Builder
  clearHistoryOverlay() {
    Stack({ alignContent: Alignment.Center }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.78))
        .onClick(() => { this.askClearHistory = false; })

      Column({ space: WIDE_BUTTON_GAP }) {
        Text(word(this.seen, 'settings.clear_history.ask'))
          .textAlign(lead(this.seen, word(this.seen, 'settings.clear_history.ask')))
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
          .onClick(() => { this.askClearHistory = false; })

          Row() {
            Text(word(this.seen, 'settings.clear_history'))
              .fontFamily(brandFont(this.seen, 700))
              .fontSize(WIDE_BUTTON_TYPE)
              .fontWeight(FontWeight.Bold)
              .fontColor(INK)
          }
          .layoutWeight(1)
          .height(WIDE_BUTTON_HIGH)
          .justifyContent(FlexAlign.Center)
          .alignItems(VerticalAlign.Center)
          .backgroundColor(ACCENT)
          .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
          .onClick(() => {
            this.askClearHistory = false;
            this.historyCleared = true;
            this.shell.act(commandAction(clearHistoryCommand()));
          })
        }
        .width('100%')
      }
      .width('100%')
      .padding(CARD_PAD)
      .margin({ start: LengthMetrics.vp(CARD_PAD), end: LengthMetrics.vp(CARD_PAD) })
      .backgroundColor(PLATE)
      .border({ width: HAIRLINE, color: argb(INK, 0.14) })
      .borderRadius(CORNER_PANEL)
    }
    .width('100%')
    .height('100%')
  }

  @Builder
  avatarPickerOverlay() {
    Column() {
      PageBar({
        seen: this.seen,
        name: word(this.seen, 'profile.icon'),
        back: () => { this.pickAvatar = false; },
      })

      List({ space: WIDE_BUTTON_GAP }) {
        Repeat<AvatarSet>(this.avatarSets)
          .each((heldSet: RepeatItem<AvatarSet>) => {
            ListItem() {
              Column({ space: ROW_GAP }) {
                Text(heldSet.item.name)
                  .textAlign(lead(this.seen, heldSet.item.name))
                  .fontFamily(brandFont(this.seen, 700))
                  .fontSize(ROW_NAME_TYPE)
                  .fontWeight(FontWeight.Bold)
                  .fontColor(INK)
                  .width('100%')
                List({ space: TILE_GAP }) {
                  Repeat<AvatarPicture>(heldSet.item.pictures)
                    .each((heldPic: RepeatItem<AvatarPicture>) => {
                      ListItem() {
                        Stack() {
                          Art({
                            url: this.seen.server + heldPic.item.path,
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
                          color: this.avatar === heldPic.item.path ? ACCENT : argb(INK, 0.14),
                        })
                        .clip(true)
                        .onClick(() => {
                          this.pickAvatar = false;
                          this.saver?.saveAvatar(heldPic.item.path);
                        })
                        .focusable(true)
                        .accessibilityGroup(true)
                        .accessibilityText(
                          fill(fill(word(this.seen, 'say.avatar_in_set'), 'n', heldPic.index + 1), 'set', heldSet.item.name),
                        )
                      }
                    })
                    .key((pic: AvatarPicture) => pic.path)
                    .virtualScroll()
                }
                .listDirection(Axis.Horizontal)
                .scrollBar(BarState.Off)
                .width('100%')
                .height(FACE_BOX)
              }
              .width('100%')
              .alignItems(HorizontalAlign.Start)
            }
          })
          .key((set: AvatarSet) => set.name)
          .virtualScroll()
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .padding({
        start: LengthMetrics.vp(NOTICE_PAD_SIDE),
        end: LengthMetrics.vp(NOTICE_PAD_SIDE),
        top: LengthMetrics.vp(NOTICE_LIST_PAD),
        bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
      })
    }
    .width('100%')
    .height('100%')
    .padding({ top: LengthMetrics.vp(this.topInset) })
    .backgroundColor(BACK)
  }

  // The levels this profile may watch up to, and for anyone but the main profile, the Kids switch.
  @Builder
  agePageOverlay() {
    Column() {
      PageBar({
        seen: this.seen,
        name: this.start.name,
        back: () => { this.showAges = false; },
      })

      Scroll() {
        Column({ space: TILE_GAP }) {
          Text(this.ageHelp(this.ages.rating, this.kids))
            .textAlign(lead(this.seen, this.ageHelp(this.ages.rating, this.kids)))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(SECOND_INK)
            .width('100%')

          if (this.ages.failed.length > 0) {
            Text(wordFor(this.seen, this.ages.failed))
              .textAlign(lead(this.seen, wordFor(this.seen, this.ages.failed)))
              .fontFamily(brandFont(this.seen, 500))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(JOIN)
              .width('100%')
          }

          ForEach(ageLevels(this.kids), (rating: string) => {
            Row() {
              Text(this.ageName(rating, false))
                .textAlign(lead(this.seen, this.ageName(rating, false)))
                .fontFamily(brandFont(this.seen, this.ages.rating === rating ? 700 : 400))
                .fontSize(NOTICE_NAME_TYPE)
                .fontWeight(this.ages.rating === rating ? FontWeight.Bold : FontWeight.Normal)
                .fontColor(INK)
                .layoutWeight(1)
              if (this.ages.rating === rating) {
                Image(ICON_CHECK)
                  .width(CHIP_CARET)
                  .height(CHIP_CARET)
                  .fillColor(INK)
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
            .onClick(() => this.age?.pick(rating))
            .focusable(true)
            .accessibilityGroup(true)
            .accessibilitySelected(this.ages.rating === rating)
          }, (rating: string) => rating)

          // The main profile is a grown-up's, and stays one.
          if (!this.start.main) {
            this.switchCard(
              ICON_FACE,
              word(this.seen, 'profile.age.kids'),
              word(this.seen, 'profile.age.kids.help'),
              word(this.seen, 'profile.add.kids'),
              this.kids,
              (isOn: boolean) => { this.saver?.saveKids(isOn); },
            )
          }

          if (this.saveError.length > 0) {
            Text(this.saveError)
              .textAlign(lead(this.seen, this.saveError))
              .fontFamily(brandFont(this.seen, 500))
              .fontSize(NOTICE_DATE_TYPE)
              .fontColor(JOIN)
              .width('100%')
          }
        }
        .width('100%')
        .padding({
          start: LengthMetrics.vp(NOTICE_PAD_SIDE),
          end: LengthMetrics.vp(NOTICE_PAD_SIDE),
          top: LengthMetrics.vp(NOTICE_LIST_PAD),
          bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
        })
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Off)
      .align(Alignment.TopStart)
    }
    .width('100%')
    .height('100%')
    .padding({ top: LengthMetrics.vp(this.topInset) })
    .backgroundColor(BACK)
  }

  // Asks for the account's password before a change the server will not make without it.
  @Builder
  agePasswordOverlay() {
    Stack({ alignContent: Alignment.Center }) {
      Stack()
        .width('100%')
        .height('100%')
        .backgroundColor(argb(BLACK, 0.78))
        .onClick(() => this.closeAgePassword())

      Column({ space: ROW_GAP }) {
        Text(word(this.seen, 'signin.password'))
          .textAlign(lead(this.seen, word(this.seen, 'signin.password')))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(ROW_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')
        TextInput({ text: this.agePassword, placeholder: word(this.seen, 'signin.password') })
          .fontFamily(brandFont(this.seen))
          .type(InputType.Password)
          .width('100%')
          .height(WIDE_BUTTON_HIGH)
          .backgroundColor(RAISED)
          .fontColor(INK)
          .borderRadius(CORNER_FIELD)
          .enabled(!this.ages.busy)
          .onChange((value: string) => {
            this.agePassword = value;
          })
          .onSubmit(() => this.sendAgePassword())
          .accessibilityText(word(this.seen, 'signin.password'))

        if (this.ages.refused.length > 0) {
          Text(wordFor(this.seen, this.ages.refused))
            .textAlign(lead(this.seen, wordFor(this.seen, this.ages.refused)))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(FACE_NAME_TYPE)
            .fontColor(JOIN)
            .width('100%')
        }

        Row({ space: ROW_GAP }) {
          Button(word(this.seen, 'common.cancel'))
            .fontFamily(brandFont(this.seen))
            .layoutWeight(1)
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
            .fontColor(INK)
            .onClick(() => this.closeAgePassword())
          Button(word(this.seen, 'common.next'))
            .fontFamily(brandFont(this.seen))
            .layoutWeight(1)
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(ACCENT)
            .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
            .fontColor(INK)
            .enabled(!this.ages.busy)
            .onClick(() => this.sendAgePassword())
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

  @Builder
  languagePickerOverlay() {
    Column() {
      PageBar({
        seen: this.seen,
        name: word(this.seen, 'profile.language'),
        back: () => { this.pickLanguage = false; },
      })

      List({ space: TILE_GAP }) {
        Repeat<Language>(this.languages)
          .each((held: RepeatItem<Language>) => {
            ListItem() {
              Row() {
                Text(held.item.name)
                  .textAlign(lead(this.seen, held.item.name))
                  .fontFamily(brandFont(this.seen, this.language === held.item.code ? 700 : 400))
                  .fontSize(NOTICE_NAME_TYPE)
                  .fontWeight(this.language === held.item.code ? FontWeight.Bold : FontWeight.Normal)
                  .fontColor(this.language === held.item.code ? ACCENT : INK)
                  .layoutWeight(1)
                if (this.language === held.item.code) {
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
                this.pickLanguage = false;
                this.saver?.saveLanguage(held.item.code);
              })
              .focusable(true)
              .accessibilityGroup(true)
            }
          })
          .key((item: Language) => item.code)
          .virtualScroll()
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Off)
      .padding({
        start: LengthMetrics.vp(NOTICE_PAD_SIDE),
        end: LengthMetrics.vp(NOTICE_PAD_SIDE),
        top: LengthMetrics.vp(NOTICE_LIST_PAD),
        bottom: LengthMetrics.vp(CARD_PAD + this.bottomInset),
      })
    }
    .width('100%')
    .height('100%')
    .padding({ top: LengthMetrics.vp(this.topInset) })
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
          .textAlign(lead(this.seen, word(this.seen, this.hasPin ? 'profile.lock.remove' : 'profile.lock')))
          .fontFamily(brandFont(this.seen, 700))
          .fontSize(ROW_NAME_TYPE)
          .fontWeight(FontWeight.Bold)
          .fontColor(INK)
          .width('100%')

        if (this.lockStage === LockStage.Password) {
          Text(word(this.seen, 'profile.lock.password.help'))
            .textAlign(lead(this.seen, word(this.seen, 'profile.lock.password.help')))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockPassword, placeholder: word(this.seen, 'signin.password') })
            .fontFamily(brandFont(this.seen))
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
            .textAlign(lead(this.seen, word(this.seen, 'profile.lock.pin.help')))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockFirstPin, placeholder: word(this.seen, 'say.pin') })
            .fontFamily(brandFont(this.seen))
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
            .textAlign(lead(this.seen, word(this.seen, 'profile.lock.confirm.help')))
            .fontFamily(brandFont(this.seen, 400))
            .fontSize(TITLE_FACTS_TYPE)
            .fontColor(MUTED)
            .width('100%')
          TextInput({ text: this.lockSecondPin, placeholder: word(this.seen, 'say.pin') })
            .fontFamily(brandFont(this.seen))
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
            .textAlign(lead(this.seen, this.lockError))
            .fontFamily(brandFont(this.seen, 500))
            .fontSize(FACE_NAME_TYPE)
            .fontColor(JOIN)
            .width('100%')
        }

        Row({ space: ROW_GAP }) {
          Button(word(this.seen, 'common.cancel'))
            .fontFamily(brandFont(this.seen))
            .layoutWeight(1)
            .height(WIDE_BUTTON_HIGH)
            .backgroundColor(RAISED)
            .borderRadius(round(CORNER_BUTTON, WIDE_BUTTON_HIGH))
            .fontColor(INK)
            .onClick(() => this.closeLockFlow())
          Button(word(this.seen, this.lockStage === LockStage.PinFirst ? 'common.next' : 'common.done'))
            .fontFamily(brandFont(this.seen))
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
