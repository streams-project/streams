// The one place protobuf bytes become this surface's types (decision 86).
//
// The server answers `application/x-protobuf`. `wire/` holds the generated messages; the screens,
// the host and the suites keep the types of `contract.ts` they were written against, so a title key
// is still `"movie:101"` and a word is still `"row"`. This file is the bridge, the way
// `contract-proto/convert` is for Rust, and it is held the same way: `src/tests/decode.test.ts`
// decodes every protobuf fixture Rust writes and must produce the JSON fixture it came from.
//
// It is generic, driven by the descriptor, because a hand written mapping per message is a second
// contract and nothing but a test would say when it drifted. What is not generic is named here:
//   * `TitleKey`, `CalendarDay` and `ContractDate` are text in this surface and messages on the wire,
//     and `Headers` and `TextMap` are bare maps;
//   * a scalar with no presence (`bool in_list = 11`) arrives as its default when the sender left it
//     out. It is reported as that default, never as absent: on this wire "absent" and "false" are the
//     same bytes. This surface reads `in_list === true` and nothing tells the two apart;
//   * the words of the enums come from `ContractWords.ts`, which `contract-gen` writes;
//   * a rule the schema states as a field option (`required`, `closed`, the day bounds) is read from
//     `platform/contract-proto/generated/rules.json`, which `contract-validate-gen` writes. An answer
//     that breaks one throws, as `JSON.parse` plus the old shape checks did: protobuf alone would
//     decode a page with its required fields missing and hand it to a screen.
//   * the two defaults the reader applies (`accounts_required`, a text direction) are below.
// A message with a `oneof` is not converted: nothing this surface reads has one, and a union needs
// its tag name, which only the JSON contract knows. It throws `Unsupported` rather than guess.

import rules from "../../../platform/contract-proto/generated/rules.json";
import { WORDS } from "../../../platform/contract/generated/types/ContractWords";
import { fromBinary, type DescField, type DescMessage } from "../wire/runtime/index.js";
import {
  MoreSchema,
  NavSchema,
  ProfileGateSchema,
  PublicTitlesSchema,
  ScreenSchema,
  SeasonSchema,
  SuggestionsSchema,
  TileSchema,
  TitleDetailSchema,
} from "../wire/contract/v1/screen_pb";
import { HelloSchema, LanguageListSchema, StringsSchema } from "../wire/contract/v1/hello_pb";
import { CommandAnswerSchema } from "../wire/contract/v1/command_pb";
import {
  AccountSchema,
  CodeSentSchema,
  DeviceCodeSchema,
  DeviceListSchema,
  DeviceTokenAnswerSchema,
  ProfileEnteredSchema,
  ProfileLimitsSchema,
  ProfileListSchema,
  ProfileSettingsSchema,
  SignedInSchema,
} from "../wire/contract/v1/account_pb";
import {
  HelpArticleSchema,
  HelpHomeSchema,
  HelpPolicySchema,
} from "../wire/contract/v1/help_pb";
import {
  NotificationCountSchema,
  NotificationsSchema,
} from "../wire/contract/v1/notification_pb";
import {
  MarksSchema,
  MoreAttemptsSchema,
  PlayAnswerSchema,
  SubtitleBodySchema,
  SubtitleListSchema,
} from "../wire/contract/v1/play_pb";
import { ErrorBodySchema } from "../wire/contract/v1/error_pb";
import type {
  Account,
  CodeSent,
  CommandAnswer,
  DeviceCode,
  DeviceList,
  DeviceTokenAnswer,
  ErrorBody,
  Hello,
  HelpArticle,
  HelpHome,
  HelpPolicy,
  LanguageList,
  Marks,
  More,
  MoreAttempts,
  Nav,
  NotificationCount,
  Notifications,
  PlayAnswer,
  ProfileEntered,
  ProfileGate,
  ProfileLimits,
  ProfileList,
  ProfileSettings,
  PublicTitles,
  Screen,
  Season,
  SignedIn,
  Strings,
  SubtitleBody,
  SubtitleList,
  Suggestions,
  Tile,
  TitleDetail,
} from "./contract";
import { ensureUtf8 } from "./utf8";

// Before the first `fromBinary`: a runtime with no `TextDecoder` gets the fallback.
ensureUtf8();

/** An answer that is not a value of the contract: a required field is missing, or a bound is broken. */
export class Refused extends Error {}

/** A message this converter does not carry, because it holds a `oneof`. */
export class Unsupported extends Error {}

const RULES = rules as Record<string, string[]>;

// What an absent field means on the wire, by `Message.field`. Both are reader-applied non-zero
// defaults in `contract-proto/convert`.
const DEFAULTS: Record<string, Record<string, unknown>> = {
  "contract.v1.Features": { accounts_required: true },
  "contract.v1.Strings": { dir: "ltr" },
  "contract.v1.Language": { dir: "ltr" },
};

const MAX_ID = 2147483647;

type Plain = { [key: string]: unknown };

function has(name: string, field: string, rule: string): boolean {
  return (RULES[`${name}.${field}`] ?? []).indexOf(rule) >= 0;
}

function pad(value: number, width: number): string {
  let text = String(value);
  while (text.length < width) text = "0" + text;
  return text;
}

/** A packed `YYYYMMDD` as `YYYY-MM-DD`. The bounds are the project's own (`screen.rs:106-112`). */
function day(name: string, packed: number | undefined): string {
  if (packed === undefined) throw new Refused(`${name}.ymd is missing`);
  const year = Math.floor(packed / 10000);
  const month = Math.floor(packed / 100) % 100;
  const date = packed % 100;
  if (packed > 99991231 || year < 0 || month < 1 || month > 12 || date < 1 || date > 31) {
    throw new Refused(`${name} ${packed} is not a day`);
  }
  return `${pad(year, 4)}-${pad(month, 2)}-${pad(date, 2)}`;
}

function number(value: unknown): number {
  const given = typeof value === "bigint" ? Number(value) : typeof value === "string" ? Number(value) : (value as number);
  if (typeof given !== "number" || !isFinite(given) || Math.abs(given) > 9007199254740991) {
    throw new Refused(`${String(value)} is not a number this surface can hold`);
  }
  return given;
}

// INT64, UINT64, FIXED64, SFIXED64, SINT64: the scalar types the runtime hands over as `bigint`, or,
// on a runtime with no `BigInt`, as a decimal string.
const WIDE = [3, 4, 6, 16, 18];

function scalar(field: DescField, value: unknown): unknown {
  // 64-bit values become numbers: every one in this contract is a count of milliseconds, seconds,
  // bytes or a packed date, far inside 2^53. Both forms the runtime may give are taken, and a test
  // runs the whole suite with `BUF_BIGINT_DISABLE=1` to hold the second.
  if (typeof value === "bigint") return number(value);
  if (typeof value === "string" && field.scalar !== undefined && WIDE.indexOf(field.scalar) >= 0) return number(value);
  if (value instanceof Uint8Array) throw new Unsupported(`${field.parent.typeName}.${field.name} is bytes`);
  return value;
}

function enumWord(field: DescField, value: unknown): string {
  if (field.enum === undefined) return "";
  const found = field.enum.values.find((one) => one.number === value);
  if (found === undefined) return "";
  return WORDS[field.enum.typeName]?.[found.name] ?? "";
}

/** A message this surface says as one value, with `done` false when it is an ordinary one. */
function special(desc: DescMessage, msg: Plain): { done: boolean; value?: unknown } {
  switch (desc.typeName) {
    // `Headers` and `TextMap` carry one map and nothing else; in this surface they are the map.
    case "contract.v1.Headers":
    case "contract.v1.TextMap":
      return { done: true, value: { ...(msg["values"] as Plain) } };
    case "contract.v1.TitleKey": {
      const kind = msg["kind"] as number;
      const id = msg["id"] === undefined ? undefined : number(msg["id"]);
      // `kind` is a closed enum: 0 and any number the schema does not declare are refused.
      const word = kind === 1 ? "movie" : kind === 2 ? "tv" : "";
      if (word === "" || id === undefined || id > MAX_ID) throw new Refused(`a title key of kind ${String(kind)} and id ${String(id)}`);
      return { done: true, value: `${word}:${id}` };
    }
    case "contract.v1.CalendarDay":
    case "contract.v1.ContractDate":
      return { done: true, value: day(desc.typeName, msg["ymd"] === undefined ? undefined : number(msg["ymd"])) };
    default:
      return { done: false };
  }
}

function message(desc: DescMessage, msg: Plain): unknown {
  const one = special(desc, msg);
  if (one.done) return one.value;
  const out: Plain = {};
  for (const field of desc.fields) {
    if (field.oneof !== undefined && field.proto.proto3Optional !== true) {
      throw new Unsupported(`${desc.typeName} has a oneof`);
    }
    const key = field.name;
    const given = msg[field.localName];
    const need = has(desc.typeName, key, "required");
    if (field.fieldKind === "list") {
      const list = (given ?? []) as unknown[];
      if (list.length === 0) {
        if (has(desc.typeName, key, "presence_lost")) out[key] = [];
        continue;
      }
      out[key] = list.map((one) => item(field, one));
    } else if (field.fieldKind === "map") {
      const entries = Object.keys((given ?? {}) as Plain);
      if (entries.length === 0) continue;
      const map: Plain = {};
      for (const name of entries) map[name] = item(field, ((given ?? {}) as Plain)[name]);
      out[key] = map;
    } else if (given === undefined) {
      if (need) throw new Refused(`${desc.typeName}.${key} is missing`);
    } else {
      out[key] = item(field, given);
    }
  }
  const fallback = DEFAULTS[desc.typeName];
  if (fallback !== undefined) {
    for (const key of Object.keys(fallback)) {
      if (out[key] === undefined) out[key] = fallback[key];
    }
  }
  return out;
}

function item(field: DescField, value: unknown): unknown {
  const kind = field.fieldKind === "list" ? field.listKind : field.fieldKind === "map" ? field.mapKind : field.fieldKind;
  if (kind === "message") {
    const inner = (field as { message: DescMessage }).message;
    return message(inner, value as Plain);
  }
  if (kind === "enum") return enumWord(field, value);
  return scalar(field, value);
}

/** Decode `bytes` as `desc` and say it in this surface's types. Throws `Refused` or `Unsupported`. */
export function convert(desc: DescMessage, bytes: Uint8Array): unknown {
  return message(desc, fromBinary(desc, bytes) as Plain);
}

export const decodeHello = (bytes: Uint8Array): Hello => convert(HelloSchema, bytes) as Hello;
export const decodeNav = (bytes: Uint8Array): Nav => convert(NavSchema, bytes) as Nav;
export const decodeScreen = (bytes: Uint8Array): Screen => convert(ScreenSchema, bytes) as Screen;
export const decodeTitle = (bytes: Uint8Array): TitleDetail => convert(TitleDetailSchema, bytes) as TitleDetail;
export const decodeSeason = (bytes: Uint8Array): Season => convert(SeasonSchema, bytes) as Season;
export const decodeMore = (bytes: Uint8Array): More => convert(MoreSchema, bytes) as More;
export const decodeStrings = (bytes: Uint8Array): Strings => convert(StringsSchema, bytes) as Strings;
export const decodeLimits = (bytes: Uint8Array): ProfileLimits => convert(ProfileLimitsSchema, bytes) as ProfileLimits;
export const decodeCommandAnswer = (bytes: Uint8Array): CommandAnswer =>
  convert(CommandAnswerSchema, bytes) as CommandAnswer;
export const decodePublicTitles = (bytes: Uint8Array): PublicTitles =>
  convert(PublicTitlesSchema, bytes) as PublicTitles;
export const decodeProfileGate = (bytes: Uint8Array): ProfileGate =>
  convert(ProfileGateSchema, bytes) as ProfileGate;
export const decodeSignedIn = (bytes: Uint8Array): SignedIn =>
  convert(SignedInSchema, bytes) as SignedIn;
export const decodeCodeSent = (bytes: Uint8Array): CodeSent =>
  convert(CodeSentSchema, bytes) as CodeSent;
export const decodeDeviceCode = (bytes: Uint8Array): DeviceCode =>
  convert(DeviceCodeSchema, bytes) as DeviceCode;
export const decodeDeviceTokenAnswer = (bytes: Uint8Array): DeviceTokenAnswer =>
  convert(DeviceTokenAnswerSchema, bytes) as DeviceTokenAnswer;
export const decodeProfileList = (bytes: Uint8Array): ProfileList =>
  convert(ProfileListSchema, bytes) as ProfileList;
export const decodeProfileEntered = (bytes: Uint8Array): ProfileEntered =>
  convert(ProfileEnteredSchema, bytes) as ProfileEntered;
export const decodeProfileSettings = (bytes: Uint8Array): ProfileSettings =>
  convert(ProfileSettingsSchema, bytes) as ProfileSettings;
export const decodePlayAnswer = (bytes: Uint8Array): PlayAnswer =>
  convert(PlayAnswerSchema, bytes) as PlayAnswer;
export const decodeMoreAttempts = (bytes: Uint8Array): MoreAttempts =>
  convert(MoreAttemptsSchema, bytes) as MoreAttempts;
export const decodeMarks = (bytes: Uint8Array): Marks =>
  convert(MarksSchema, bytes) as Marks;
export const decodeSubtitleList = (bytes: Uint8Array): SubtitleList =>
  convert(SubtitleListSchema, bytes) as SubtitleList;
export const decodeSubtitleBody = (bytes: Uint8Array): SubtitleBody =>
  convert(SubtitleBodySchema, bytes) as SubtitleBody;
export const decodeErrorBody = (bytes: Uint8Array): ErrorBody =>
  convert(ErrorBodySchema, bytes) as ErrorBody;
export const decodeAccount = (bytes: Uint8Array): Account =>
  convert(AccountSchema, bytes) as Account;
export const decodeHelpHome = (bytes: Uint8Array): HelpHome =>
  convert(HelpHomeSchema, bytes) as HelpHome;
export const decodeHelpArticle = (bytes: Uint8Array): HelpArticle =>
  convert(HelpArticleSchema, bytes) as HelpArticle;
export const decodeHelpPolicy = (bytes: Uint8Array): HelpPolicy =>
  convert(HelpPolicySchema, bytes) as HelpPolicy;
export const decodeNotifications = (bytes: Uint8Array): Notifications =>
  convert(NotificationsSchema, bytes) as Notifications;
export const decodeNotificationCount = (bytes: Uint8Array): NotificationCount =>
  convert(NotificationCountSchema, bytes) as NotificationCount;
export const decodeSuggestions = (bytes: Uint8Array): Suggestions =>
  convert(SuggestionsSchema, bytes) as Suggestions;
export const decodeTile = (bytes: Uint8Array): Tile =>
  convert(TileSchema, bytes) as Tile;
export const decodeDeviceList = (bytes: Uint8Array): DeviceList =>
  convert(DeviceListSchema, bytes) as DeviceList;
export const decodeLanguageList = (bytes: Uint8Array): LanguageList =>
  convert(LanguageListSchema, bytes) as LanguageList;
