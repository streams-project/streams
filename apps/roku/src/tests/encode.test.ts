// The encoder against the same oracle as the decoder: the protobuf Rust wrote for each valid JSON
// fixture. `src/encode.ts` takes the JSON and must produce a message equal to the one Rust's bytes
// decode to. Equal as messages, not as bytes: two encoders may order a map or skip a default
// differently and mean the same thing.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { Refused, Unsupported } from "../decode";
import { encode, encodeCommands, encodeOps } from "../encode";
import { equals, fromBinary, type DescMessage } from "../../wire/runtime/index.js";
import { CommandBatchSchema, CommandSchema } from "../../wire/contract/v1/command_pb";
import { file_contract_v1_account } from "../../wire/contract/v1/account_pb";
import { file_contract_v1_common } from "../../wire/contract/v1/common_pb";
import { file_contract_v1_hello } from "../../wire/contract/v1/hello_pb";
import { file_contract_v1_notification } from "../../wire/contract/v1/notification_pb";
import { file_contract_v1_screen } from "../../wire/contract/v1/screen_pb";
import type { Command } from "../contract";

const ROOT = join(__dirname, "..", "..", "..", "..");
const PROTO = join(ROOT, "platform", "contract-proto", "fixtures", "2026-12-05");
const VALID = join(ROOT, "platform", "contract", "fixtures", "2026-11-05", "valid");

const MESSAGES: Record<string, DescMessage> = {};
for (const file of [
  file_contract_v1_account, file_contract_v1_common, file_contract_v1_hello,
  file_contract_v1_notification, file_contract_v1_screen,
]) {
  for (const one of file.messages) MESSAGES[one.name] = one;
}

/** What this surface reads: its suites say these as bytes. */
const READ = ["Hello", "Nav", "Screen", "TitleDetail", "Season", "More", "Strings", "ProfileLimits"];

describe("encode against the Rust protobuf fixtures", () => {
  const problems: string[] = [];
  const equal: string[] = [];
  for (const name of readdirSync(PROTO).filter((one) => one.endsWith(".pb"))) {
    const stem = name.slice(0, name.length - 3);
    const type = stem.split(".")[0] ?? "";
    const desc = MESSAGES[type];
    if (desc === undefined) continue;
    const json = JSON.parse(readFileSync(join(VALID, stem + ".json"), "utf8"));
    try {
      const mine = fromBinary(desc, encode(desc, json));
      const theirs = fromBinary(desc, readFileSync(join(PROTO, name)));
      if (equals(desc, mine, theirs)) equal.push(stem);
      else problems.push(`${stem} differs`);
    } catch (error) {
      if (!(error instanceof Unsupported)) problems.push(`${stem}: ${String(error)}`);
    }
  }

  it("makes the message Rust decoded, for every fixture it carries", () => {
    expect(problems).toEqual([]);
  });

  it("carries every type this surface reads", () => {
    const missing = READ.filter((one) => equal.filter((stem) => stem.split(".")[0] === one).length === 0);
    expect(missing).toEqual([]);
  });
});

describe("the commands a Roku sends", () => {
  it("a batch with two ops is the batch Rust wrote", () => {
    const json = JSON.parse(readFileSync(join(VALID, "CommandBatch.basic.json"), "utf8")) as { ops: { [key: string]: unknown }[] };
    const mine = fromBinary(CommandBatchSchema, encodeOps(json.ops));
    const theirs = fromBinary(CommandBatchSchema, readFileSync(join(PROTO, "CommandBatch.basic.pb")));
    expect(equals(CommandBatchSchema, mine, theirs)).toBe(true);
  });

  it("every kind of command is the command Rust wrote", () => {
    const wrong: string[] = [];
    let seen = 0;
    for (const name of readdirSync(PROTO).filter((one) => one.startsWith("Command.") && one.endsWith(".pb"))) {
      const stem = name.slice(0, name.length - 3);
      const json = JSON.parse(readFileSync(join(VALID, stem + ".json"), "utf8")) as { [key: string]: unknown };
      const batch = fromBinary(CommandBatchSchema, encodeOps([{ op_id: "op", ...json }]));
      const mine = batch.ops[0]?.command;
      const theirs = fromBinary(CommandSchema, readFileSync(join(PROTO, name)));
      if (mine === undefined || !equals(CommandSchema, mine, theirs)) wrong.push(stem);
      seen += 1;
    }
    expect(wrong).toEqual([]);
    expect(seen >= 10).toBe(true);
  });

  it("gives each command its own op id, and one the server accepts", () => {
    let next = 0;
    const commands: Command[] = [
      { command: "list", in_list: true, title: "movie:1" },
      { command: "rate", rating: "up", title: "movie:1" },
    ];
    const batch = fromBinary(CommandBatchSchema, encodeCommands(commands, () => `roku-${(next += 1)}`));
    expect(batch.ops.map((op) => op.opId)).toEqual(["roku-1", "roku-2"]);
  });

  it("refuses a command that is not one, and a title key that is not one", () => {
    let said = "";
    try {
      encodeCommands([{ command: "dance" } as unknown as Command], () => "x");
    } catch (error) {
      said = error instanceof Refused ? "refused" : String(error);
    }
    expect(said).toBe("refused");
    try {
      encodeCommands([{ command: "hide", title: "film:1" } as unknown as Command], () => "x");
      said = "accepted";
    } catch (error) {
      said = error instanceof Refused ? "refused" : String(error);
    }
    expect(said).toBe("refused");
  });
});
