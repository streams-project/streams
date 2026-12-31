// The words, by key. No English appears in this folder.
//
// `strings/en.json` holds 301 keys (counted 2026-11-12 with
// `python3 -c "import json;print(len(json.load(open('strings/en.json'))))"`) and the server hands a
// client one language's worth at `/v1/strings/{lang}` (`platform/contract/src/api.rs:183`). A
// screen asks for a key and draws whatever came back; a key with no word behind it draws nothing,
// which is how a missing translation looks on every other surface too.
//
// The keys below are the ones the screens in this folder ask for. Each was checked against
// `strings/en.json` on 2026-11-12.

/** A word by its key, or an empty string. The television surface reads `words[key].orEmpty()`. */
export function say(words: Record<string, string>, key: string): string {
  return words[key] ?? "";
}

/**
 * A word's `{name}` place filled with a value, isolated (U+2068, U+2069) so a number, a title or an
 * address keeps its own order inside a line of either direction.
 * (`apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:62-67`)
 */
export function fill(word: string, name: string, value: string | number): string {
  return word.replace(`{${name}}`, `⁨${value}⁩`);
}

/**
 * The plural form a count takes in a language, as CLDR names them: zero, one, two, few, many,
 * other. A mirror of `apps/android/surfaces/shared/src/main/kotlin/streams/shared/Theme.kt:99-128`,
 * branch for branch.
 *
 * This is not decoration. Four of the eighteen language files carry keys English has not —
 * `ar` 310, `he` 307, `pl` 304, `ru` 304 against `en` 301 (counted 2026-11-12, note 219) — and
 * every extra one is a plural form of `title.length.hours` or `title.season`. A surface that
 * appended a word instead of choosing a form would be wrong in those four languages and nowhere
 * else, which is the kind of wrong nobody sees.
 */
export function pluralOf(n: number, lang: string): string {
  const base = lang.split("-")[0] ?? lang;
  switch (base) {
    case "ar":
      if (n === 0) return "zero";
      if (n === 1) return "one";
      if (n === 2) return "two";
      if (n % 100 >= 3 && n % 100 <= 10) return "few";
      if (n % 100 >= 11 && n % 100 <= 99) return "many";
      return "other";
    case "ru":
    case "uk":
      if (n % 10 === 1 && n % 100 !== 11) return "one";
      if (n % 10 >= 2 && n % 10 <= 4 && !(n % 100 >= 12 && n % 100 <= 14)) return "few";
      return "many";
    case "pl":
      if (n === 1) return "one";
      if (n % 10 >= 2 && n % 10 <= 4 && !(n % 100 >= 12 && n % 100 <= 14)) return "few";
      return "many";
    case "he":
    case "iw":
      if (n === 1) return "one";
      if (n === 2) return "two";
      return "other";
    case "ja":
    case "ko":
    case "zh":
      return "other";
    case "fa":
      return n === 1 ? "one" : "other";
    case "fr":
    case "pt":
    case "hi":
      return n <= 1 ? "one" : "other";
    default:
      return n === 1 ? "one" : "other";
  }
}

/**
 * A counted word: `{base}.{form}` for the count's plural form, else `other`, `many`, then `one`.
 * (`Theme.kt:130-134`)
 *
 * The fallback chain is load-bearing and is why this is not a one-liner: English holds
 * `title.season.one` and `title.season.many` and no `title.season.other`, so two seasons in English
 * reach the word only through the second step of the chain.
 */
export function counted(
  words: Record<string, string>,
  base: string,
  n: number,
  lang: string,
): string {
  const forms = [pluralOf(n, lang), "other", "many", "one"];
  for (const form of forms) {
    const word = words[`${base}.${form}`];
    if (word !== undefined) return fill(word, "n", number(n, say(words, KEY.digits)));
  }
  return "";
}

/**
 * A number as the interface's language writes it. (`Theme.kt:88-97`)
 *
 * The digit set is a word like any other: `language.digits` carries `latn`, `arab` or `arabext`,
 * so no language is named here.
 */
export function number(value: string | number, digits: string): string {
  const plain = String(value);
  const zero = digits === "arab" ? 0x0660 : digits === "arabext" ? 0x06f0 : 0;
  if (zero === 0) return plain;
  let out = "";
  for (const mark of plain) {
    const at = "0123456789".indexOf(mark);
    out += at < 0 ? mark : String.fromCharCode(zero + at);
  }
  return out;
}

/** The keys this surface asks for. */
/**
 * Why something asked of the server did not happen, as a key of `strings/`. Only a 403 says that what
 * was typed is `wrong`. (`pinRefusal` in `PinPanel.kt`)
 */
export function refusalKey(status: number, wrong: string): string {
  if (status === 0) return KEY.errorNoServer;
  if (status === 403) return wrong;
  return status === 429 ? KEY.errorRateLimited : KEY.errorTryAgain;
}

export const KEY = {
  navHome: "nav.home",
  navSearch: "nav.search",
  play: "common.play",
  moreInfo: "common.more_info",
  cancel: "common.cancel",
  done: "common.done",
  reportProblem: "report.problem",
  reportSent: "report.sent",
  problemFailed: "problem-failed",
  back: "common.back",
  doorHelp: "door.help",
  doorJoin: "door.join",
  doorSignIn: "door.sign_in",
  doorTrending: "door.trending",
  doorWatch: "door.watch",
  signinChoose: "signin.choose",
  signinPhone: "signin.phone",
  signinPhoneTv: "signin.phone.tv",
  signinRemote: "signin.remote",
  signinEmail: "signin.email",
  signinPassword: "signin.password",
  signinCode: "signin.code",
  signinCodeSend: "signin.code.send",
  signinUseCode: "signin.use_code",
  signinUsePassword: "signin.use_password",
  signinGetting: "signin.getting",
  signinOff: "signin.off",
  signinStep1: "signin.step1",
  signinStep2: "signin.step2",
  profilesChoose: "profiles.choose",
  profileAdd: "profile.add",
  profileAddHelp: "profile.add.help",
  profileAddKids: "profile.add.kids",
  profileAddKidsNo: "profile.add.kids.no",
  profileAddKidsYes: "profile.add.kids.yes",
  profileAgeLimit: "profile.age.limit",
  profileAgeLimitHelp: "profile.age.limit.help",
  profileIcon: "profile.icon",
  profileIconHelp: "profile.icon.help",
  profileIconHistory: "profile.icon.history",
  profileLockRemove: "profile.lock.remove",
  profileLockPasswordHelp: "profile.lock.password.help",
  profileLockPinHelp: "profile.lock.pin.help",
  profileLockConfirmHelp: "profile.lock.confirm.help",
  profileLockMismatch: "profile.lock.mismatch",
  profileNameHelp: "profile.name.help",
  errorName: "error.name",
  next: "common.next",
  sayPin: "say.pin",
  profileEdit: "profile.edit",
  profileEditHelp: "profile.edit.help",
  profileName: "profile.name",
  profileLanguage: "profile.language",
  profileLanguageHelp: "profile.language.help",
  profileLock: "profile.lock",
  profileDelete: "profile.delete",
  profileDeleteAsk: "profile.delete.ask",
  profileAge18: "profile.age.18",
  profileAge18Help: "profile.age.18.help",
  profileAgeKids: "profile.age.kids",
  profileAgeKidsHelp: "profile.age.kids.help",
  profilePinEnter: "profile.pin.enter",
  profileBadgeKids: "profile.badge.kids",
  gateComing: "gate.coming",
  gateRankedFilms: "gate.ranked.films",
  gateRankedSeries: "gate.ranked.series",
  gateSeasonsComing: "gate.seasons_coming",
  menuSwitch: "menu.switch",
  menuHelp: "menu.help",
  menuSettings: "menu.settings",
  menuExit: "menu.exit",
  menuSignOut: "menu.sign_out",
  menuSignOutAsk: "menu.sign_out.ask",
  helpTitle: "help.title",
  helpIntro: "help.intro",
  helpBack: "help.back",
  helpMember: "help.member",
  helpDevice: "help.device",
  helpAppVersion: "help.app_version",
  helpModel: "help.model",
  helpSoftware: "help.software",
  helpNetwork: "help.network",
  helpCentre: "help.centre",
  helpCentreHint: "help.centre.hint",
  helpSettings: "help.settings",
  helpSettingsHint: "help.settings.hint",
  helpContact: "help.contact",
  helpContactHint: "help.contact.hint",
  helpContactNone: "help.contact.none",
  helpCheck: "help.check",
  helpCheckHint: "help.check.hint",
  helpCheckOk: "help.check.ok",
  helpCheckFail: "help.check.fail",
  helpReload: "help.reload",
  helpReloadHint: "help.reload.hint",
  helpSignOutHint: "help.sign_out.hint",
  helpPolicies: "help.policies",
  helpOff: "help.off",
  helpAccountEmail: "help.account_email",
  helpProfileName: "help.profile_name",
  helpServer: "help.server",
  helpLanguage: "help.language",
  notificationsTitle: "notifications.title",
  notificationsEmpty: "notifications.empty",
  notificationComing: "notification.coming",
  notificationNewArrival: "notification.new_arrival",
  notificationNewEpisode: "notification.new_episode",
  notificationNewSeason: "notification.new_season",
  notificationReminderLive: "notification.reminder_live",
  sayNotificationsUnread: "say.notifications_unread",
  searchRecommended: "search.recommended",
  searchEmpty: "search.empty",
  searchLetters: "search.letters",
  sayLetters: "say.letters",
  settingsTitle: "settings.title",
  settingsIntro: "settings.intro",
  settingsPlayback: "settings.playback",
  settingsLanguages: "settings.languages",
  settingsSubtitles: "settings.subtitles",
  settingsHistory: "settings.history",
  settingsDevices: "settings.devices",
  settingsAbout: "settings.about",
  settingsOn: "settings.on",
  settingsOff: "settings.off",
  settingsAutoplayNext: "settings.autoplay_next",
  settingsAutoplayPreviews: "settings.autoplay_previews",
  settingsAudioLanguage: "settings.audio_language",
  settingsSubtitleLanguage: "settings.subtitle_language",
  settingsSubtitleSize: "settings.subtitle_size",
  settingsSizeSmall: "settings.size_small",
  settingsSizeMedium: "settings.size_medium",
  settingsSizeLarge: "settings.size_large",
  settingsSubtitleColor: "settings.subtitle_color",
  settingsColorWhite: "settings.color_white",
  settingsColorYellow: "settings.color_yellow",
  settingsSubtitleBackground: "settings.subtitle_background",
  settingsBgNone: "settings.bg_none",
  settingsBgBlack: "settings.bg_black",
  settingsSubtitlePreview: "settings.subtitle_preview",
  settingsDeviceCurrent: "settings.device_current",
  settingsDeviceRemove: "settings.device_remove",
  settingsDeviceRemoveAsk: "settings.device_remove.ask",
  settingsDevicesSignOutOthers: "settings.devices_sign_out_others",
  settingsDevicesSignOutOthersAsk: "settings.devices_sign_out_others.ask",
  settingsAccount: "settings.account",
  settingsAccountEmail: "settings.account_email",
  settingsAccountName: "settings.account_name",
  settingsClearHistory: "settings.clear_history",
  settingsClearHistoryAsk: "settings.clear_history.ask",
  settingsCleared: "settings.cleared",
  settingsSignOutEverywhere: "settings.sign_out_everywhere",
  settingsSignOutEverywhereAsk: "settings.sign_out_everywhere.ask",
  settingsDeleteAccount: "settings.delete_account",
  settingsDeleteAccountAsk: "settings.delete_account.ask",
  settingsConfirmIdentity: "settings.confirm_identity",
  playerAudio: "player.audio",
  playerBack: "player.back",
  playerDown: "player.down",
  playerUp: "player.up",
  playerLove: "player.love",
  playerHint: "player.hint",
  playerLive: "player.live",
  playerNext: "player.next",
  playerNextSubtitle: "player.next_subtitle",
  playerOther: "player.other",
  playerRestart: "player.restart",
  playerSkipIntro: "player.skip_intro",
  playerSkipRecap: "player.skip_recap",
  playerSpeed: "player.speed",
  playerStill: "player.still",
  playerStillNo: "player.still.no",
  playerStillYes: "player.still.yes",
  playerSubtitles: "player.subtitles",
  playerSubtitlesOff: "player.subtitles_off",
  playerWithSubtitles: "player.with_subtitles",
  problemNotFound: "problem.not_found",
  problemNotFoundHelp: "problem.not_found.help",
  problemUpgrade: "problem.upgrade",
  problemUpgradeHelp: "problem.upgrade.help",
  problemOffline: "problem.offline",
  problemOfflineHelp: "problem.offline.help",
  problemRetry: "problem.retry",
  errorNoSource: "error.no_source",
  errorSignIn: "error.sign_in",
  errorCode: "error.code",
  errorPinWrong: "error.pin_wrong",
  errorRateLimited: "error.rate_limited",
  errorTryAgain: "error.try_again",
  sayPause: "say.pause",
  sayPosition: "say.position",
  sayChosen: "say.chosen",
  sayDelete: "say.delete",
  saySpace: "say.space",
  sayShift: "say.shift",
  gamesSoon: "games.soon",
  mineEmpty: "mine.empty",
  titleResume: "title.resume",
  titleContinueEpisode: "title.continue_episode",
  titlePlayEpisode: "title.play_episode",
  titleEpisodes: "title.episodes",
  titleEpisodesMore: "title.episodes_more",
  titleEpisode: "title.episode",
  titleSeasonNumber: "title.season.number",
  titleEpisodesCount: "title.episodes.count",
  titleLengthMinutes: "title.length.minutes",
  titleMoreLike: "title.more_like",
  listAdd: "list.add",
  rowContinueRemove: "row.continue.remove",
  remindMe: "remind.me",
  remindSet: "remind.set",
  listAdded: "list.added",
  badgeNew: "badge.new",
  badgeNewEpisode: "badge.new_episode",
  badgeRanked: "badge.ranked",
  badgeTop10: "badge.top_10",
  /**
   * What a screen says when this app has a server and cannot reach it. Both keys were added for
   * the television on 2026-11-13 and exist in all eighteen languages;
   * `src/tests/words.test.ts` is what holds that true for this folder. (`tv/app/Lost.kt:81-82`)
   */
  errorNoServer: "error.no_server",
  sayTryAgain: "say.try_again",
  titleRefused: "error.title_refused",
  /** How the language writes its digits, and whether it wants larger text. (`Television.kt:53-56`) */
  digits: "language.digits",
  textScale: "language.text_scale",
};

/**
 * Two things a person hears one after the other, as one label: a title and the row it sits in. The
 * break is a line end rather than a word or a comma, so no language's punctuation or word order is
 * decided in the code. (`apps/android/surfaces/tv/src/main/kotlin/streams/tv/app/Spoken.kt:74-80`,
 * used at `Browse.kt:264`)
 */
export function sayBoth(first: string | null | undefined, second: string | null | undefined): string {
  return [first, second].filter((word) => word !== null && word !== undefined && word !== "").join("\n");
}

// ----------------------------------------------------------------------- Calendar days & moments
//
// The same rule as Android TV's `parts/Days.kt`, Apple TV's `parts/Days.swift`, and Xbox's `days.cpp`:
// - Something still to come (coming soon, Remind Me): day and full month, no year ("14 January").
//   Add the year only when it is strictly more than 11 months away.
// - Everything else (notifications, devices, viewing history): day, full month, year
//   ("29 December 2026").
// - Plain `en` writes British order (`en-GB`: day before month). Other languages keep their own
//   order and their own digits.
// - A day that cannot be read is drawn as nothing, never as `2026-12-29`.

export interface CalendarParts {
  readonly year: number;
  readonly month: number;
  readonly day: number;
}

const ISO_DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Parses a strict Gregorian `YYYY-MM-DD` calendar day, or returns null when unreadable. */
export function parseDay(raw: string | undefined | null): CalendarParts | null {
  if (raw === undefined || raw === null) return null;
  const match = ISO_DAY.exec(raw.trim());
  if (match === null) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return null;
  const check = new Date(Date.UTC(year, month - 1, day));
  if (
    check.getUTCFullYear() !== year ||
    check.getUTCMonth() !== month - 1 ||
    check.getUTCDate() !== day
  ) {
    return null;
  }
  return { year, month, day };
}

function daysInMonth(year: number, month: number): number {
  return new Date(Date.UTC(year, month, 0)).getUTCDate();
}

// The months, by language, in the form a full day takes ("29 December", "29 grudnia").
//
// They are written out because this device may have no `Intl`: nothing in the SDK mentions one, and
// without it every date on the screen was empty. `apps/xbox/surfaces/remote/days.cpp` holds the
// same table for the same reason. Japanese, Korean and Chinese write the month as its number.
const MONTHS: Readonly<Record<string, readonly string[]>> = {
  en: [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
  ],
  ar: [
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو",
    "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر",
  ],
  de: [
    "Januar", "Februar", "März", "April", "Mai", "Juni",
    "Juli", "August", "September", "Oktober", "November", "Dezember",
  ],
  es: [
    "enero", "febrero", "marzo", "abril", "mayo", "junio",
    "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre",
  ],
  fa: [
    "ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن",
    "ژوئیه", "اوت", "سپتامبر", "اکتبر", "نوامبر", "دسامبر",
  ],
  fr: [
    "janvier", "février", "mars", "avril", "mai", "juin",
    "juillet", "août", "septembre", "octobre", "novembre", "décembre",
  ],
  he: [
    "ינואר", "פברואר", "מרץ", "אפריל", "מאי", "יוני",
    "יולי", "אוגוסט", "ספטמבר", "אוקטובר", "נובמבר", "דצמבר",
  ],
  hi: [
    "जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून",
    "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर",
  ],
  it: [
    "gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno",
    "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre",
  ],
  nl: [
    "januari", "februari", "maart", "april", "mei", "juni",
    "juli", "augustus", "september", "oktober", "november", "december",
  ],
  pl: [
    "stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca",
    "lipca", "sierpnia", "września", "października", "listopada", "grudnia",
  ],
  pt: [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho",
    "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
  ],
  ru: [
    "января", "февраля", "марта", "апреля", "мая", "июня",
    "июля", "августа", "сентября", "октября", "ноября", "декабря",
  ],
  sv: [
    "januari", "februari", "mars", "april", "maj", "juni",
    "juli", "augusti", "september", "oktober", "november", "december",
  ],
  tr: [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
    "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık",
  ],
};

function addMonths(base: CalendarParts, months: number): CalendarParts {
  const zeroMonth = base.month - 1 + months;
  const year = base.year + Math.floor(zeroMonth / 12);
  const month = ((zeroMonth % 12) + 12) % 12 + 1;
  const day = Math.min(base.day, daysInMonth(year, month));
  return { year, month, day };
}

function compareDay(a: CalendarParts, b: CalendarParts): number {
  if (a.year !== b.year) return a.year - b.year;
  if (a.month !== b.month) return a.month - b.month;
  return a.day - b.day;
}

function todayLocal(): CalendarParts {
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

/** A day in the order of its language, and in its digits. (`days.cpp`, `formatParts`) */
function written(at: CalendarParts, language: string | undefined, digits: string | undefined, withYear: boolean): string {
  const lang = ((language ?? "").trim().split(/[-_]/)[0] ?? "").toLowerCase() || "en";
  const { year, month, day } = at;
  const tail = (before: string): string => (withYear ? `${before}${year}` : "");
  const line = (): string => {
    if (lang === "ja" || lang === "zh") return `${withYear ? `${year}年` : ""}${month}月${day}日`;
    if (lang === "ko") return `${withYear ? `${year}년 ` : ""}${month}월 ${day}일`;
    const name = (MONTHS[lang === "iw" ? "he" : lang] ?? MONTHS["en"])?.[month - 1] ?? "";
    if (lang === "de") return `${day}. ${name}${tail(" ")}`;
    if (lang === "es" || lang === "pt") return `${day} de ${name}${tail(" de ")}`;
    if (lang === "he" || lang === "iw") return `${day} ב${name}${tail(" ")}`;
    if (lang === "ru") return `${day} ${name}${withYear ? ` ${year} г.` : ""}`;
    return `${day} ${name}${tail(" ")}`;
  };
  return number(line(), digits || (lang === "ar" ? "arab" : lang === "fa" ? "arabext" : "latn"));
}

/** Full calendar day: "29 December 2026" in English, or nothing when unreadable. */
export function dayWords(
  raw: string | undefined | null,
  language?: string,
  digits?: string,
): string {
  const parsed = parseDay(raw);
  if (parsed === null) return "";
  return written(parsed, language, digits, true);
}

/**
 * A day still to come (coming soon, Remind Me): day and full month with no year ("14 January"),
 * adding the year only when strictly more than 11 months away.
 */
export function comingDayWords(
  raw: string | undefined | null,
  language?: string,
  digits?: string,
  today?: CalendarParts,
): string {
  const parsed = parseDay(raw);
  if (parsed === null) return "";
  const limit = addMonths(today ?? todayLocal(), 11);
  const withYear = compareDay(parsed, limit) > 0;
  return written(parsed, language, digits, withYear);
}

/** "Coming on 14 January", or nothing for a day that cannot be read. */
export function comingOn(
  words: Record<string, string>,
  day: string | undefined | null,
  language?: string,
  today?: CalendarParts,
): string {
  const formatted = comingDayWords(day, language, say(words, KEY.digits), today);
  const pattern = say(words, KEY.gateComing);
  return formatted === "" || pattern === "" ? "" : fill(pattern, "date", formatted);
}

/** An epoch millisecond timestamp as day, full month, and year ("29 December 2026"), or nothing if <= 0. */
export function momentWords(
  ms: number | undefined | null,
  language?: string,
  digits?: string,
  utc = false,
): string {
  if (ms === undefined || ms === null || !Number.isFinite(ms) || ms <= 0) return "";
  const at = new Date(ms);
  const day = utc
    ? { year: at.getUTCFullYear(), month: at.getUTCMonth() + 1, day: at.getUTCDate() }
    : { year: at.getFullYear(), month: at.getMonth() + 1, day: at.getDate() };
  return written(day, language, digits, true);
}
