// Reading a server's protobuf answer into the type it is (and encoding screen request bodies).
//
// A `.ts` file so ArkTS `.ets` files receive ordinary typed objects without touching raw bytes or
// dynamic deserialization. Driven by `wire.ts` (generated tables from `contract.descriptor.binpb`).
// Refuses malformed bodies by returning `null` rather than throwing into a screen.
import {
  Account, Hello, HelpArticle, HelpHome, HelpPolicy, More, Nav, NotificationCount, Notifications,
  ProfileGate, Screen, Season, Strings, SubtitleBody, SubtitleList, Suggestions, TitleDetail,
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

export function encodeConfirm(password: string): ArrayBuffer {
  return encode('contract.v1.Confirm', { password });
}

/** `POST /v1/notifications/read` request body as protobuf bytes. */
export function encodeNotificationRead(upTo: string): ArrayBuffer {
  return encode('contract.v1.NotificationRead', { up_to: upTo });
}
