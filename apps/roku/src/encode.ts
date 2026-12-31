// The other direction: this surface's types become protobuf bytes (decision 86).
//
// What a Roku sends is one batch of commands. What the suites need is any fixture said as the bytes
// the server would answer with, so the host is run against real wire data. Both are the reverse of
// `src/decode.ts`, driven by the same descriptors, and held the same way: `src/tests/encode.test.ts`
// encodes the JSON fixtures and must get the message Rust decoded from its own bytes.
//
// A `oneof` is not converted generically (see `decode.ts`). The one this surface sends, `Command`,
// is spelled out in `commandInit`: its JSON is `{ command: "list", ...fields }` and its message is
// `{ command: { case: "list", value: { ...fields } } }`.

import { WORDS } from "../../../platform/contract/generated/types/ContractWords";
import { create, toBinary, type DescEnum, type DescField, type DescMessage } from "../wire/runtime/index.js";
import { CommandBatchSchema, CommandSchema } from "../wire/contract/v1/command_pb";
import {
  CodeSendSchema,
  CodeSignInSchema,
  ConfirmSchema,
  DeviceCodeRequestSchema,
  DeviceTokenRequestSchema,
  PasswordSignInSchema,
  PinSetSchema,
  ProfileCreateSchema,
  ProfileEnterSchema,
  ProfileUpdateSchema,
  RefreshRequestSchema,
  SignOutSchema,
} from "../wire/contract/v1/account_pb";
import { NotificationReadSchema } from "../wire/contract/v1/notification_pb";
import {
  MarksRequestSchema,
  PlayEventsSchema,
  PlayRequestSchema,
  ReportSchema,
} from "../wire/contract/v1/play_pb";
import type {
  CodeSend,
  CodeSignIn,
  Command,
  Confirm,
  Report,
  DeviceCodeRequest,
  DeviceTokenRequest,
  MarksRequest,
  NotificationRead,
  PasswordSignIn,
  PinSet,
  PlayEvents,
  PlayRequest,
  ProfileCreate,
  ProfileEnter,
  ProfileUpdate,
  RefreshRequest,
  SignOut,
} from "./contract";
import { Refused, Unsupported } from "./decode";

type Plain = { [key: string]: unknown };

function wordValue(desc: DescEnum, word: string): number {
  const table = WORDS[desc.typeName] ?? {};
  const found = desc.values.find((one) => table[one.name] === word);
  if (found === undefined) throw new Refused(`${JSON.stringify(word)} is not a word of ${desc.typeName}`);
  return found.number;
}

/** `movie:101` as the message it is on the wire. */
function titleKey(text: string): Plain {
  const parts = text.split(":");
  const kind = parts[0] === "movie" ? 1 : parts[0] === "tv" ? 2 : 0;
  const id = parts[1] ?? "";
  if (kind === 0 || parts.length !== 2 || !/^[0-9]{1,10}$/.test(id)) throw new Refused(`${text} is not a title key`);
  return { kind, id };
}

/** `2026-11-05` as the packed day. */
function packedDay(text: string): Plain {
  const parts = text.split("-");
  if (parts.length !== 3) throw new Refused(`${text} is not a day`);
  return { ymd: String(Number(parts[0]) * 10000 + Number(parts[1]) * 100 + Number(parts[2])) };
}

function wire(field: DescField, value: unknown): unknown {
  const kind = field.fieldKind === "list" ? field.listKind : field.fieldKind === "map" ? field.mapKind : field.fieldKind;
  if (kind === "message") return init((field as { message: DescMessage }).message, value);
  if (kind === "enum") return wordValue((field as { enum: DescEnum }).enum, value as string);
  // A 64-bit field is a string in the generated types and a number here.
  if (typeof value === "number" && (field as { longAsString?: boolean }).longAsString === true) return String(value);
  return value;
}

/** The initialiser of a message, from this surface's value of it. */
export function init(desc: DescMessage, value: unknown): unknown {
  switch (desc.typeName) {
    case "contract.v1.TitleKey":
      return titleKey(value as string);
    case "contract.v1.CalendarDay":
    case "contract.v1.ContractDate":
      return packedDay(value as string);
    case "contract.v1.Headers":
    case "contract.v1.TextMap":
      return { values: value };
  }
  const plain = value as Plain;
  const out: Plain = {};
  for (const field of desc.fields) {
    if (field.oneof !== undefined && field.proto.proto3Optional !== true) {
      throw new Unsupported(`${desc.typeName} has a oneof`);
    }
    const given = plain[field.name];
    if (given === undefined) continue;
    if (field.fieldKind === "list") {
      out[field.localName] = (given as unknown[]).map((one) => wire(field, one));
    } else if (field.fieldKind === "map") {
      const map: Plain = {};
      for (const name of Object.keys(given as Plain)) map[name] = wire(field, (given as Plain)[name]);
      out[field.localName] = map;
    } else {
      out[field.localName] = wire(field, given);
    }
  }
  return out;
}

/** A message of `desc` from this surface's value of it, as bytes. */
export function encode(desc: DescMessage, value: unknown): Uint8Array {
  return toBinary(desc, create(desc, init(desc, value) as never));
}

function camel(name: string): string {
  const parts = name.split("_");
  return (parts[0] ?? "") + parts.slice(1).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join("");
}

/** A command as the message's initialiser: `{ command: "list", ... }` into the oneof. */
function commandInit(command: Command): unknown {
  const { command: tag, ...rest } = command as Plain & { command: string };
  const field = (CommandSchema.field as { [name: string]: DescField | undefined })[camel(tag)];
  if (field === undefined || field.fieldKind !== "message") throw new Refused(`${tag} is not a command`);
  return { command: { case: camel(tag), value: init(field.message, rest) } };
}

/** One `POST /v1/commands` body: each command with its own op id, in a batch. */
export function encodeCommands(commands: Command[], opId: () => string): Uint8Array {
  const batch = create(CommandBatchSchema, {
    ops: commands.map((one) => ({ opId: opId(), command: commandInit(one) })),
  } as never);
  return toBinary(CommandBatchSchema, batch);
}

/** A flattened JSON op (`{ op_id, age_ms, command: "list", ... }`) as a batch of one, for the suites. */
export function encodeOps(ops: Plain[]): Uint8Array {
  const made = ops.map((op) => {
    const { op_id: opId, age_ms: ageMs, ...command } = op;
    const one: Plain = { opId, command: commandInit(command as unknown as Command) };
    if (ageMs !== undefined) one["ageMs"] = String(ageMs);
    return one;
  });
  return toBinary(CommandBatchSchema, create(CommandBatchSchema, { ops: made } as never));
}

export const encodePasswordSignIn = (req: PasswordSignIn): Uint8Array =>
  encode(PasswordSignInSchema, req);
export const encodeCodeSend = (req: CodeSend): Uint8Array =>
  encode(CodeSendSchema, req);
export const encodeCodeSignIn = (req: CodeSignIn): Uint8Array =>
  encode(CodeSignInSchema, req);
export const encodeRefreshRequest = (req: RefreshRequest): Uint8Array =>
  encode(RefreshRequestSchema, req);
export const encodeSignOut = (req: SignOut): Uint8Array =>
  encode(SignOutSchema, req);
export const encodeDeviceCodeRequest = (req: DeviceCodeRequest): Uint8Array =>
  encode(DeviceCodeRequestSchema, req);
export const encodeDeviceTokenRequest = (req: DeviceTokenRequest): Uint8Array =>
  encode(DeviceTokenRequestSchema, req);
export const encodeProfileEnter = (req: ProfileEnter): Uint8Array =>
  encode(ProfileEnterSchema, req);
export const encodePlayRequest = (req: PlayRequest): Uint8Array =>
  encode(PlayRequestSchema, req);
export const encodeMarksRequest = (req: MarksRequest): Uint8Array =>
  encode(MarksRequestSchema, req);
export const encodePlayEvents = (req: PlayEvents): Uint8Array =>
  encode(PlayEventsSchema, req);
export const encodeNotificationRead = (req: NotificationRead): Uint8Array =>
  encode(NotificationReadSchema, req);
export const encodeReport = (req: Report): Uint8Array =>
  encode(ReportSchema, req);
export const encodeConfirm = (req: Confirm): Uint8Array =>
  encode(ConfirmSchema, req);
export const encodeProfileCreate = (req: ProfileCreate): Uint8Array =>
  encode(ProfileCreateSchema, req);
export const encodeProfileUpdate = (req: ProfileUpdate): Uint8Array =>
  encode(ProfileUpdateSchema, req);
export const encodePinSet = (req: PinSet): Uint8Array =>
  encode(PinSetSchema, req);
