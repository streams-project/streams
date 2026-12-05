// The converter against its oracle. Rust writes the protobuf form of every valid JSON fixture
// (`platform/contract-proto/tests/convert_roundtrip.rs`, the folder `fixtures/2026-12-05`), and the
// JSON fixture is what Rust decoded those bytes back to. `src/decode.ts` must produce that JSON from
// the bytes, field for field. A fixture whose type holds a `oneof` is not converted (`Unsupported`)
// and is counted, not skipped silently; the types this surface reads are all in the compared set.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { OPTIONAL, WORDS } from "../../../../platform/contract/generated/types/ContractWords";
import { Refused, Unsupported, convert } from "../decode";
import { create, toBinary, type DescMessage } from "../../wire/runtime/index.js";
import { FeaturesSchema } from "../../wire/contract/v1/hello_pb";
import { ImageSchema, TileSchema } from "../../wire/contract/v1/screen_pb";
import { CalendarDaySchema, type ImageRole, TitleKeySchema } from "../../wire/contract/v1/common_pb";
import { file_contract_v1_account } from "../../wire/contract/v1/account_pb";
import { file_contract_v1_client } from "../../wire/contract/v1/client_pb";
import { file_contract_v1_command } from "../../wire/contract/v1/command_pb";
import { file_contract_v1_common } from "../../wire/contract/v1/common_pb";
import { file_contract_v1_core } from "../../wire/contract/v1/core_pb";
import { file_contract_v1_driver } from "../../wire/contract/v1/driver_pb";
import { file_contract_v1_error } from "../../wire/contract/v1/error_pb";
import { file_contract_v1_finder } from "../../wire/contract/v1/finder_pb";
import { file_contract_v1_hello } from "../../wire/contract/v1/hello_pb";
import { file_contract_v1_help } from "../../wire/contract/v1/help_pb";
import { file_contract_v1_kept } from "../../wire/contract/v1/kept_pb";
import { file_contract_v1_notification } from "../../wire/contract/v1/notification_pb";
import { file_contract_v1_play } from "../../wire/contract/v1/play_pb";
import { file_contract_v1_screen } from "../../wire/contract/v1/screen_pb";

const ROOT = join(__dirname, "..", "..", "..", "..");
const FILES = [
  file_contract_v1_account, file_contract_v1_client, file_contract_v1_command, file_contract_v1_common,
  file_contract_v1_core, file_contract_v1_driver, file_contract_v1_error, file_contract_v1_finder,
  file_contract_v1_hello, file_contract_v1_help, file_contract_v1_kept, file_contract_v1_notification,
  file_contract_v1_play, file_contract_v1_screen,
];

const MESSAGES: Record<string, DescMessage> = {};
for (const file of FILES) for (const one of file.messages) MESSAGES[one.name] = one;

/** What this surface reads. Every one must be compared against its fixtures, never set aside. */
const READ = ["Hello", "Nav", "Screen", "TitleDetail", "Season", "More", "Strings", "ProfileLimits"];

/**
 * The two types whose JSON carries a constant `"type"` tag that the protobuf message has no field
 * for. They belong to the core's step protocol, which a Roku does not have (`host.ts`, foot).
 */
const TAGGED = ["CoreConfig", "CoreOut"];

const PROTO = join(ROOT, "platform", "contract-proto", "fixtures", "2026-12-05");
const VALID = join(ROOT, "platform", "contract", "fixtures", "2026-11-05", "valid");

function typeOf(file: string): string {
  return file.split(".")[0] ?? "";
}

describe("decode against the Rust protobuf fixtures", () => {
  const names = readdirSync(PROTO).filter((name) => name.endsWith(".pb"));
  const compared: string[] = [];
  const unsupported: string[] = [];
  const wrong: string[] = [];

  for (const name of names) {
    const stem = name.slice(0, name.length - 3);
    const desc = MESSAGES[typeOf(name)];
    if (desc === undefined) {
      wrong.push(`${stem}: no message named ${typeOf(name)}`);
      continue;
    }
    if (TAGGED.indexOf(typeOf(name)) >= 0) {
      unsupported.push(stem);
      continue;
    }
    const want = JSON.parse(readFileSync(join(VALID, stem + ".json"), "utf8"));
    try {
      const got = convert(desc, readFileSync(join(PROTO, name)));
      const a = JSON.stringify(sorted(plain(desc, got)));
      const b = JSON.stringify(sorted(plain(desc, want)));
      if (a === b) compared.push(stem);
      else wrong.push(`${stem}:\n  got  ${a}\n  want ${b}`);
    } catch (error) {
      if (error instanceof Unsupported) unsupported.push(stem);
      else wrong.push(`${stem}: ${String(error)}`);
    }
  }

  it("reproduces the JSON of every fixture it carries", () => {
    expect(wrong).toEqual([]);
  });

  it("carries every type this surface reads", () => {
    const set = READ.filter((one) => compared.filter((stem) => typeOf(stem) === one).length === 0);
    expect(set).toEqual([]);
    expect(unsupported.filter((stem) => READ.indexOf(typeOf(stem)) >= 0)).toEqual([]);
  });

  it("says how many it compared", () => {
    // Printed so a change in the count is a visible change in the run, not a silent one.
    console.log(`decode: ${compared.length} fixtures compared, ${unsupported.length} not converted (a oneof, or a constant tag)`);
    expect(compared.length > 100).toBe(true);
  });
});

describe("the words of the enums", () => {
  it("name every value of every word enum in the descriptor, and only those", () => {
    const problems: string[] = [];
    for (const file of FILES) {
      for (const one of file.enums) {
        const table = WORDS[one.typeName];
        if (table === undefined) continue;
        const real = one.values.map((value) => value.name).filter((name) => !name.endsWith("_UNSPECIFIED"));
        for (const name of real) if (table[name] === undefined) problems.push(`${one.typeName} has no word for ${name}`);
        for (const name of Object.keys(table)) if (real.indexOf(name) < 0) problems.push(`${one.typeName} words ${name}, which is not a value`);
      }
    }
    expect(problems).toEqual([]);
  });
});

describe("what the converter refuses", () => {
  it("a screen with no name is refused, not drawn half filled", () => {
    const desc = MESSAGES["Screen"];
    if (desc === undefined) throw new Error("no Screen");
    let said = "";
    try {
      convert(desc, new Uint8Array([]));
    } catch (error) {
      said = error instanceof Refused ? "refused" : String(error);
    }
    expect(said).toBe("refused");
  });
});

function refuses(desc: DescMessage, bytes: Uint8Array): boolean {
  try {
    convert(desc, bytes);
  } catch (error) {
    return error instanceof Refused;
  }
  return false;
}

describe("what the wire leaves to the reader", () => {
  it("reads an absent accounts_required as true, the reader's default", () => {
    const got = convert(FeaturesSchema, toBinary(FeaturesSchema, create(FeaturesSchema, {}))) as { accounts_required?: boolean };
    expect(got.accounts_required).toBe(true);
  });

  it("reads an enum number this build does not know as no word, not as another word", () => {
    const bytes = toBinary(ImageSchema, create(ImageSchema, { role: 99 as ImageRole, url: "https://x.example/a.jpg" }));
    const got = convert(ImageSchema, bytes) as { role?: string };
    expect(got.role).toBe("");
  });

  it("refuses a title key of no kind, and one whose id is over 31 bits", () => {
    expect(refuses(TitleKeySchema, toBinary(TitleKeySchema, create(TitleKeySchema, { kind: 0, id: "1" })))).toBe(true);
    expect(refuses(TitleKeySchema, toBinary(TitleKeySchema, create(TitleKeySchema, { kind: 1, id: "2147483648" })))).toBe(true);
  });

  it("refuses a day that is not one", () => {
    expect(refuses(CalendarDaySchema, toBinary(CalendarDaySchema, create(CalendarDaySchema, { ymd: "20261345" })))).toBe(true);
  });

  it("refuses a tile with no title, which the old shape check refused too", () => {
    expect(refuses(TileSchema, toBinary(TileSchema, create(TileSchema, { name: "Dune" })))).toBe(true);
  });
});

/** The same value with every object's keys in one order, so two writers compare equal. */
function sorted(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sorted);
  if (value !== null && typeof value === "object") {
    const out: { [key: string]: unknown } = {};
    for (const key of Object.keys(value as object).sort()) out[key] = sorted((value as { [key: string]: unknown })[key]);
    return out;
  }
  return value;
}

/**
 * `value` without the scalars that carry no presence on the wire and sit at their default, where
 * the contract allows the field to be absent: the bytes cannot say which the sender meant, so
 * neither side of the comparison may. (`src/decode.ts`, head.)
 */
function plain(desc: DescMessage, value: unknown): unknown {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return value;
  const out: { [key: string]: unknown } = { ...(value as { [key: string]: unknown }) };
  const optional = desc.parent === undefined ? OPTIONAL[desc.name] ?? [] : [];
  for (const field of desc.fields) {
    const given = out[field.name];
    if (given === undefined) continue;
    if (field.fieldKind === "message") out[field.name] = plain(field.message, given);
    else if (field.fieldKind === "list" && field.listKind === "message" && Array.isArray(given)) {
      out[field.name] = given.map((one) => plain(field.message, one));
    } else if (field.fieldKind === "scalar" && field.presence === 2 && optional.indexOf(field.name) >= 0) {
      if (given === false || given === 0 || given === "") delete out[field.name];
    }
  }
  return out;
}
