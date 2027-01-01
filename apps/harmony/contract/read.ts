// Reading a server's protobuf answer into the type it is (and encoding screen request bodies).
//
// A `.ts` file so ArkTS `.ets` files receive ordinary typed objects without touching raw bytes or
// dynamic deserialization. Driven by `wire.ts` (generated tables from `contract.descriptor.binpb`).
// Refuses malformed bodies by returning `null` rather than throwing into a screen.
import {
  Account, AvatarSets, DeviceDecision, DeviceList, DownloadOffer, ErrorBody, Hello, HelpArticle,
  HelpHome, HelpPolicy, HelpResults, LanguageList, More, Nav, NotificationCount, Notifications, PinSet, Profile,
  ProfileCreate, ProfileGate, ProfileLimits, ProfileList, ProfileSettings, ProfileUpdate, PublicTitles, RecoveryFinish,
  RecoveryStart, Screen, Season, SignUp, Strings, SubtitleBody, SubtitleList, Suggestions,
  TitleDetail,
} from './contract';
import { decode, encode } from './wire';

function read<T>(msgName: string, body: ArrayBuffer): T | null {
  try {
    return decode<T>(msgName, body);
  } catch {
    return null;
  }
}

/** True for a status the server means as an answer. */
export function good(status: number): boolean {
  return status >= 200 && status <= 299;
}

export function readScreen(body: ArrayBuffer): Screen | null {
  return read<Screen>('contract.v1.Screen', body);
}

export function readSuggestions(body: ArrayBuffer): Suggestions | null {
  return read<Suggestions>('contract.v1.Suggestions', body);
}

export function readMore(body: ArrayBuffer): More | null {
  return read<More>('contract.v1.More', body);
}

export function readNav(body: ArrayBuffer): Nav | null {
  return read<Nav>('contract.v1.Nav', body);
}

export function readTitle(body: ArrayBuffer): TitleDetail | null {
  return read<TitleDetail>('contract.v1.TitleDetail', body);
}

export function readDownloadOffer(body: ArrayBuffer): DownloadOffer | null {
  return read<DownloadOffer>('contract.v1.DownloadOffer', body);
}

export function readSeason(body: ArrayBuffer): Season | null {
  return read<Season>('contract.v1.Season', body);
}

export function readStrings(body: ArrayBuffer): Strings | null {
  return read<Strings>('contract.v1.Strings', body);
}

export function readNotificationCount(body: ArrayBuffer): NotificationCount | null {
  return read<NotificationCount>('contract.v1.NotificationCount', body);
}

/** `GET /v1/notifications`, a page of the feed with its cursor. */
export function readNotifications(body: ArrayBuffer): Notifications | null {
  return read<Notifications>('contract.v1.Notifications', body);
}

export function readHello(body: ArrayBuffer): Hello | null {
  return read<Hello>('contract.v1.Hello', body);
}

export function readProfileGate(body: ArrayBuffer): ProfileGate | null {
  return read<ProfileGate>('contract.v1.ProfileGate', body);
}

export function readProfile(body: ArrayBuffer): Profile | null {
  return read<Profile>('contract.v1.Profile', body);
}

export function readProfileLimits(body: ArrayBuffer): ProfileLimits | null {
  return read<ProfileLimits>('contract.v1.ProfileLimits', body);
}

export function encodeProfileLimits(limits: ProfileLimits): ArrayBuffer {
  return encode('contract.v1.ProfileLimits', limits);
}

export function readProfileList(body: ArrayBuffer): ProfileList | null {
  return read<ProfileList>('contract.v1.ProfileList', body);
}

export function readAvatarSets(body: ArrayBuffer): AvatarSets | null {
  return read<AvatarSets>('contract.v1.AvatarSets', body);
}

export function readLanguageList(body: ArrayBuffer): LanguageList | null {
  return read<LanguageList>('contract.v1.LanguageList', body);
}

export function readProfileSettings(body: ArrayBuffer): ProfileSettings | null {
  return read<ProfileSettings>('contract.v1.ProfileSettings', body);
}

export function readDeviceList(body: ArrayBuffer): DeviceList | null {
  return read<DeviceList>('contract.v1.DeviceList', body);
}

export function readSubtitleList(body: ArrayBuffer): SubtitleList | null {
  return read<SubtitleList>('contract.v1.SubtitleList', body);
}

export function readSubtitleBody(body: ArrayBuffer): SubtitleBody | null {
  return read<SubtitleBody>('contract.v1.SubtitleBody', body);
}

export function readAccount(body: ArrayBuffer): Account | null {
  return read<Account>('contract.v1.Account', body);
}

export function readHelpHome(body: ArrayBuffer): HelpHome | null {
  return read<HelpHome>('contract.v1.HelpHome', body);
}

export function readHelpArticle(body: ArrayBuffer): HelpArticle | null {
  return read<HelpArticle>('contract.v1.HelpArticle', body);
}

export function readHelpPolicy(body: ArrayBuffer): HelpPolicy | null {
  return read<HelpPolicy>('contract.v1.HelpPolicy', body);
}

/** `GET /v1/help/search`. */
export function readHelpResults(body: ArrayBuffer): HelpResults | null {
  return read<HelpResults>('contract.v1.HelpResults', body);
}

/** `GET /v1/public/trending`, the titles a visitor may see. */
export function readPublicTitles(body: ArrayBuffer): PublicTitles | null {
  return read<PublicTitles>('contract.v1.PublicTitles', body);
}

export function readErrorBody(body: ArrayBuffer): ErrorBody | null {
  return read<ErrorBody>('contract.v1.ErrorBody', body);
}

export function encodeConfirm(password: string): ArrayBuffer {
  return encode('contract.v1.Confirm', { password });
}

export function encodeSignUp(email: string, password: string, firstName: string, lastName: string): ArrayBuffer {
  const payload: SignUp = {
    email,
    password,
    first_name: firstName,
    last_name: lastName,
  };
  return encode('contract.v1.SignUp', payload);
}

export function encodeRecoveryStart(email: string): ArrayBuffer {
  const payload: RecoveryStart = { email };
  return encode('contract.v1.RecoveryStart', payload);
}

export function encodeRecoveryFinish(email: string, code: string, newPassword: string): ArrayBuffer {
  const payload: RecoveryFinish = { email, code, new_password: newPassword };
  return encode('contract.v1.RecoveryFinish', payload);
}

export function encodeDeviceDecision(userCode: string): ArrayBuffer {
  const payload: DeviceDecision = { user_code: userCode };
  return encode('contract.v1.DeviceDecision', payload);
}

export function encodeProfileCreate(name: string, kids: boolean): ArrayBuffer {
  const payload: ProfileCreate = { name, kids };
  return encode('contract.v1.ProfileCreate', payload);
}

export function encodeProfileUpdate(
  name: string,
  kids: boolean,
  language: string,
  avatar?: string,
): ArrayBuffer {
  const payload: ProfileUpdate = avatar !== undefined && avatar.length > 0
    ? { name, kids, language, avatar }
    : { name, kids, language };
  return encode('contract.v1.ProfileUpdate', payload);
}

export function encodePinSet(pin?: string): ArrayBuffer {
  const payload: PinSet = pin !== undefined && pin.length > 0 ? { pin } : {};
  return encode('contract.v1.PinSet', payload);
}

/** `POST /v1/reports` request body as protobuf bytes. */
export function encodeReport(code: string, build: string, detail?: string): ArrayBuffer {
  return encode('contract.v1.Report', { code, build, detail });
}

/** `POST /v1/notifications/read` request body as protobuf bytes. */
export function encodeNotificationRead(upTo: string): ArrayBuffer {
  return encode('contract.v1.NotificationRead', { up_to: upTo });
}
