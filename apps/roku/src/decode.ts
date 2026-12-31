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
import { fromBinary, type DescMessage } from "../wire/runtime/index.js";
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
  AvatarSetsSchema,
  ProfileEnteredSchema,
  ProfileLimitsSchema,
  ProfileListSchema,
  ProfileSchema,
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
  AvatarSets,
  Profile,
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
const WIDE_SCALARS = new Set([3, 4, 6, 16, 18]);

type SpecialKind = 0 | 1 | 2 | 3; // 0=none, 1=mapWrapper, 2=titleKey, 3=day
type ValueKind = 0 | 1 | 2; // 0=scalar, 1=enum, 2=message

interface CompiledField {
  key: string;
  localName: string;
  fieldKind: "list" | "map" | "scalar" | "enum" | "message";
  valueKind: ValueKind;
  required: boolean;
  presenceLost: boolean;
  hasUnsupportedOneof: boolean;
  isWideScalar: boolean;
  fullName: string;
  innerMessage: DescMessage | null;
  enumMap: Map<number, string> | null;
}

interface CompiledMessage {
  typeName: string;
  specialKind: SpecialKind;
  fields: CompiledField[];
  defaults: [string, unknown][] | null;
}

const compiledCache = new WeakMap<DescMessage, CompiledMessage>();

function compileMessage(desc: DescMessage): CompiledMessage {
  const cached = compiledCache.get(desc);
  if (cached !== undefined) return cached;

  let specialKind: SpecialKind = 0;
  switch (desc.typeName) {
    case "contract.v1.Headers":
    case "contract.v1.TextMap":
      specialKind = 1;
      break;
    case "contract.v1.TitleKey":
      specialKind = 2;
      break;
    case "contract.v1.CalendarDay":
    case "contract.v1.ContractDate":
      specialKind = 3;
      break;
  }

  const fields: CompiledField[] = [];
  if (specialKind === 0) {
    for (const field of desc.fields) {
      const key = field.name;
      const ruleList = RULES[`${desc.typeName}.${key}`];
      const kind = field.fieldKind === "list" ? field.listKind : field.fieldKind === "map" ? field.mapKind : field.fieldKind;
      let valueKind: ValueKind = 0;
      let innerMessage: DescMessage | null = null;
      let enumMap: Map<number, string> | null = null;
      if (kind === "message") {
        valueKind = 2;
        innerMessage = (field as { message: DescMessage }).message;
      } else if (kind === "enum") {
        valueKind = 1;
        enumMap = new Map<number, string>();
        if (field.enum !== undefined) {
          const table = WORDS[field.enum.typeName];
          for (const one of field.enum.values) {
            enumMap.set(one.number, table?.[one.name] ?? "");
          }
        }
      }
      fields.push({
        key,
        localName: field.localName,
        fieldKind: field.fieldKind,
        valueKind,
        required: ruleList !== undefined && ruleList.indexOf("required") >= 0,
        presenceLost: ruleList !== undefined && ruleList.indexOf("presence_lost") >= 0,
        hasUnsupportedOneof: field.oneof !== undefined && field.proto.proto3Optional !== true,
        isWideScalar: field.scalar !== undefined && WIDE_SCALARS.has(field.scalar),
        fullName: `${desc.typeName}.${key}`,
        innerMessage,
        enumMap,
      });
    }
  }

  const fallback = DEFAULTS[desc.typeName];
  const defaults = fallback !== undefined ? Object.entries(fallback) : null;
  const plan: CompiledMessage = { typeName: desc.typeName, specialKind, fields, defaults };
  compiledCache.set(desc, plan);
  return plan;
}

function convertItem(field: CompiledField, value: unknown): unknown {
  if (field.valueKind === 2) {
    return message(field.innerMessage!, value as Plain);
  }
  if (field.valueKind === 1) {
    return field.enumMap?.get(value as number) ?? "";
  }
  if (typeof value === "bigint") return number(value);
  if (typeof value === "string" && field.isWideScalar) return number(value);
  if (value instanceof Uint8Array) throw new Unsupported(`${field.fullName} is bytes`);
  return value;
}

function message(desc: DescMessage, msg: Plain): unknown {
  const plan = compileMessage(desc);
  if (plan.specialKind !== 0) {
    if (plan.specialKind === 1) return { ...(msg["values"] as Plain) };
    if (plan.specialKind === 2) {
      const kind = msg["kind"] as number;
      const id = msg["id"] === undefined ? undefined : number(msg["id"]);
      // `kind` is a closed enum: 0 and any number the schema does not declare are refused.
      const word = kind === 1 ? "movie" : kind === 2 ? "tv" : "";
      if (word === "" || id === undefined || id > MAX_ID) {
        throw new Refused(`a title key of kind ${String(kind)} and id ${String(id)}`);
      }
      return `${word}:${id}`;
    }
    return day(plan.typeName, msg["ymd"] === undefined ? undefined : number(msg["ymd"]));
  }

  const out: Plain = {};
  const fields = plan.fields;
  for (let i = 0; i < fields.length; i++) {
    const field = fields[i]!;
    if (field.hasUnsupportedOneof) {
      throw new Unsupported(`${plan.typeName} has a oneof`);
    }
    const given = msg[field.localName];
    if (field.fieldKind === "list") {
      const list = given as unknown[] | undefined;
      if (list === undefined || list.length === 0) {
        if (field.presenceLost) out[field.key] = [];
        continue;
      }
      const mapped = new Array<unknown>(list.length);
      for (let j = 0; j < list.length; j++) {
        mapped[j] = convertItem(field, list[j]);
      }
      out[field.key] = mapped;
    } else if (field.fieldKind === "map") {
      const src = given as Plain | undefined;
      if (src === undefined) continue;
      const entries = Object.keys(src);
      if (entries.length === 0) continue;
      const map: Plain = {};
      for (let j = 0; j < entries.length; j++) {
        const name = entries[j]!;
        map[name] = convertItem(field, src[name]);
      }
      out[field.key] = map;
    } else if (given === undefined) {
      if (field.required) throw new Refused(`${field.fullName} is missing`);
    } else {
      out[field.key] = convertItem(field, given);
    }
  }
  if (plan.defaults !== null) {
    for (let i = 0; i < plan.defaults.length; i++) {
      const [key, val] = plan.defaults[i]!;
      if (out[key] === undefined) out[key] = val;
    }
  }
  return out;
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
export const decodeProfile = (bytes: Uint8Array): Profile => convert(ProfileSchema, bytes) as Profile;
export const decodeAvatarSets = (bytes: Uint8Array): AvatarSets => convert(AvatarSetsSchema, bytes) as AvatarSets;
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
