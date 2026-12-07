#!/usr/bin/env python3
"""The HarmonyOS client's protobuf tables: generated from the schema's descriptor.

HarmonyOS runs ArkTS / ES2017 TypeScript with no external protobuf package vendored into the repo.
`apps/harmony/contract/wire.ts` encodes and decodes `contract.v1` protobuf directly into the
generated TypeScript types of `contract.ts` (preserving `bytes` fields as `ArrayBuffer`), driven by
the table this script writes to `apps/harmony/contract/wire_tables.ts` from three files already in
the repository:

  platform/contract-proto/generated/contract.descriptor.binpb  messages, field numbers, kinds
  platform/contract-proto/generated/rules.json                 required, closed, presence_lost
  platform/contract/generated/types/ContractWords.ts           enum words and optional JSON fields

No protoc, no npm, no network: runs offline in `./check`.

Commands:
  harmony_wire.py write   regenerate apps/harmony/contract/wire_tables.ts
  harmony_wire.py check   regenerate in memory and compare; exits 1 on a difference
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DESCRIPTOR = ROOT / "platform/contract-proto/generated/contract.descriptor.binpb"
RULES = ROOT / "platform/contract-proto/generated/rules.json"
WORDS = ROOT / "platform/contract/generated/types/ContractWords.ts"
OUT = ROOT / "apps/harmony/contract/wire_tables.ts"

# FieldDescriptorProto.Type
T_DOUBLE, T_INT64, T_UINT64, T_INT32, T_BOOL, T_STRING, T_MESSAGE, T_BYTES, T_UINT32, T_ENUM = (
    1, 3, 4, 5, 8, 9, 11, 12, 13, 14,
)
KIND = {
    T_DOUBLE: "double",
    T_INT64: "sint",
    T_UINT64: "uint",
    T_INT32: "sint",
    T_UINT32: "uint",
    T_BOOL: "bool",
    T_STRING: "string",
    T_BYTES: "bytes",
    T_ENUM: "enum",
    T_MESSAGE: "message",
}

REPEATED, MAP, EXPLICIT, ONEOF, REQUIRED, LOST, OPTIONAL, CLOSED = 1, 2, 4, 8, 16, 32, 64, 128


def varint(data: bytes, at: int) -> tuple[int, int]:
    result = shift = 0
    while True:
        byte = data[at]
        at += 1
        result |= (byte & 0x7F) << shift
        shift += 7
        if byte < 0x80:
            return result, at


def fields(data: bytes):
    at = 0
    while at < len(data):
        key, at = varint(data, at)
        number, wire = key >> 3, key & 7
        if wire == 0:
            value, at = varint(data, at)
        elif wire == 2:
            size, at = varint(data, at)
            value, at = data[at:at + size], at + size
        elif wire == 1:
            value, at = data[at:at + 8], at + 8
        elif wire == 5:
            value, at = data[at:at + 4], at + 4
        else:
            raise SystemExit(f"descriptor: wire type {wire}")
        yield number, wire, value


class Field:
    def __init__(self) -> None:
        self.name = ""
        self.number = 0
        self.label = 1
        self.type = 0
        self.type_name = ""
        self.oneof = None
        self.explicit = False


def parse_field(data: bytes) -> Field:
    out = Field()
    for number, _, value in fields(data):
        if number == 1:
            out.name = value.decode()
        elif number == 3:
            out.number = value
        elif number == 4:
            out.label = value
        elif number == 5:
            out.type = value
        elif number == 6:
            out.type_name = value.decode().lstrip(".")
        elif number == 9:
            out.oneof = value
        elif number == 17:
            out.explicit = bool(value)
    return out


def walk_message(data: bytes, prefix: str, messages: dict, enums: dict, entries: dict) -> None:
    name = ""
    flist: list[Field] = []
    nested: list[bytes] = []
    inner_enums: list[bytes] = []
    map_entry = False
    for number, _, value in fields(data):
        if number == 1:
            name = value.decode()
        elif number == 2:
            flist.append(parse_field(value))
        elif number == 3:
            nested.append(value)
        elif number == 4:
            inner_enums.append(value)
        elif number == 7:
            for opt, _, flag in fields(value):
                if opt == 7 and flag:
                    map_entry = True
    full = f"{prefix}.{name}"
    if map_entry:
        entries[full] = flist
    else:
        messages[full] = flist
    for item in nested:
        walk_message(item, full, messages, enums, entries)
    for item in inner_enums:
        walk_enum(item, full, enums)


def walk_enum(data: bytes, prefix: str, enums: dict) -> None:
    name = ""
    values: list[tuple[str, int]] = []
    for number, _, value in fields(data):
        if number == 1:
            name = value.decode()
        elif number == 2:
            vname, vnumber = "", 0
            for a, _, b in fields(value):
                if a == 1:
                    vname = b.decode()
                elif a == 2:
                    vnumber = b
            values.append((vname, vnumber))
    enums[f"{prefix}.{name}"] = values


def read_words() -> tuple[dict, dict]:
    words: dict[str, dict[str, str]] = {}
    optional: dict[str, list[str]] = {}
    current = None
    section = ""
    for line in WORDS.read_text().splitlines():
        if line.startswith("export const WORDS"):
            section = "words"
        elif line.startswith("export const OPTIONAL"):
            section = "optional"
        elif section == "words":
            head = re.match(r'^  "([^"]+)": \{$', line)
            pair = re.match(r'^    "([^"]+)": "([^"]*)",$', line)
            if head:
                current = head.group(1)
                words[current] = {}
            elif pair and current:
                words[current][pair.group(1)] = pair.group(2)
        elif section == "optional":
            row = re.match(r'^  "([^"]+)": \[(.*)\],$', line)
            if row:
                optional[row.group(1)] = re.findall(r'"([^"]+)"', row.group(2))
    return words, optional


def generate() -> str:
    data = DESCRIPTOR.read_bytes()
    messages: dict[str, list[Field]] = {}
    entries: dict[str, list[Field]] = {}
    enums: dict[str, list[tuple[str, int]]] = {}
    for number, _, file in fields(data):
        if number != 1:
            continue
        package = ""
        for a, _, b in fields(file):
            if a == 2:
                package = b.decode()
        for a, _, b in fields(file):
            if a == 4:
                walk_message(b, package, messages, enums, entries)
            elif a == 5:
                walk_enum(b, package, enums)
    rules = json.loads(RULES.read_text())
    words, optional = read_words()

    msg_obj: dict[str, list[list]] = {}
    for full in sorted(messages):
        simple = full.split(".")[-1]
        top = full.count(".") == 2
        rows: list[list] = []
        for field in sorted(messages[full], key=lambda f: f.number):
            flags = 0
            kind = KIND[field.type]
            ref = field.type_name if field.type in (T_MESSAGE, T_ENUM) else ""
            if field.label == 3:
                flags |= REPEATED
            if field.type == T_MESSAGE and ref in entries:
                key, value = sorted(entries[ref], key=lambda f: f.number)
                if key.type != T_STRING:
                    raise SystemExit(f"{full}.{field.name}: a map with a key that is not a string")
                flags = MAP
                kind = KIND[value.type]
                ref = value.type_name if value.type in (T_MESSAGE, T_ENUM) else ""
            if field.explicit:
                flags |= EXPLICIT
            if field.oneof is not None and not field.explicit:
                flags |= ONEOF
            held = rules.get(f"{full}.{field.name}", [])
            if "required" in held:
                flags |= REQUIRED
            if "presence_lost" in held:
                flags |= LOST
            if "closed" in held:
                flags |= CLOSED
            if top and field.name in optional.get(simple, []):
                flags |= OPTIONAL
            if full in ("contract.v1.Effect.Http", "contract.v1.Event.HttpDone") and field.name == "headers":
                flags |= OPTIONAL
            rows.append([field.number, field.name, kind, flags, ref])
        msg_obj[full] = rows

    enum_obj: dict[str, dict[str, str | None]] = {}
    for full in sorted(enums):
        table = words.get(full, {})
        entries_map: dict[str, str | None] = {}
        for vname, vnumber in enums[full]:
            entries_map[str(vnumber)] = table.get(vname)
        enum_obj[full] = entries_map

    out = [
        "// Generated by platform/tools/harmony_wire.py from the schema's descriptor, rules.json and",
        "// ContractWords.ts. Do not edit. Held by `./check` (`harmony_wire.py check`).",
        "",
        "export type FieldKind = 'bool' | 'uint' | 'sint' | 'double' | 'string' | 'bytes' | 'enum' | 'message';",
        "export type FieldSpec = [number, string, FieldKind, number, string];",
        "",
        "export const REPEATED = 1;",
        "export const MAP = 2;",
        "export const EXPLICIT = 4;",
        "export const ONEOF = 8;",
        "export const REQUIRED = 16;",
        "export const LOST = 32;",
        "export const OPTIONAL = 64;",
        "export const CLOSED = 128;",
        "",
        "export const MESSAGES: Record<string, FieldSpec[]> = "
        + json.dumps(msg_obj, indent=2, ensure_ascii=True)
        + ";",
        "",
        "export const ENUMS: Record<string, Record<string, string | null>> = "
        + json.dumps(enum_obj, indent=2, ensure_ascii=True)
        + ";",
        "",
    ]
    return "\n".join(out)


def main() -> int:
    command = sys.argv[1] if len(sys.argv) > 1 else ""
    text = generate()
    if command == "write":
        OUT.parent.mkdir(parents=True, exist_ok=True)
        OUT.write_text(text)
        print(f"wrote {OUT.relative_to(ROOT)} ({len(text)} bytes)")
        return 0
    if command == "check":
        have = OUT.read_text() if OUT.exists() else ""
        if have != text:
            print("harmony_wire: apps/harmony/contract/wire_tables.ts differs from the schema; run `harmony_wire.py write`")
            return 1
        print("harmony_wire: wire_tables.ts matches the schema")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
