#!/usr/bin/env python3
"""The Xbox client's protobuf tables: generated from the schema's descriptor (decision 88, D6c).

Xbox is C++ with no protobuf library (Abseil and cmake are both out of reach of `check.sh`), and its
surfaces read the contract through `Contract.hpp`'s `T::read(Json::Value)`. So the wire reader in
`apps/xbox/wire/proto_reader.cpp` turns protobuf bytes into that same `Json::Value` tree, driven by a
table of the schema. This tool writes the table, `apps/xbox/wire/proto_tables.hpp`, from three files
already in the repository and nothing else:

  platform/contract-proto/generated/contract.descriptor.binpb  messages, field numbers, kinds
  platform/contract-proto/generated/rules.json                 required and presence_lost fields
  platform/contract/generated/types/ContractWords.ts           the word of each enum value, and the
                                                               fields the JSON contract leaves out

No protoc, no network, no Rust: it runs in CI, which has none of them. The same three inputs drive
`apps/roku/src/decode.ts`, and `apps/xbox/wire/proto_reader_test.cpp` holds the reader to the same
oracle: every `.pb` fixture Rust writes must read back to the JSON fixture it came from.

Commands:
  xbox_wire.py write   regenerate apps/xbox/wire/proto_tables.hpp
  xbox_wire.py check   regenerate in memory and compare; exits 1 on a difference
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
OUT = ROOT / "apps/xbox/wire/proto_tables.hpp"

# FieldDescriptorProto.Type
T_DOUBLE, T_INT64, T_UINT64, T_INT32, T_BOOL, T_STRING, T_MESSAGE, T_BYTES, T_UINT32, T_ENUM = (
    1, 3, 4, 5, 8, 9, 11, 12, 13, 14,
)
KIND = {
    T_DOUBLE: "Double", T_INT64: "Varint", T_UINT64: "Varint", T_INT32: "Varint", T_UINT32: "Varint",
    T_BOOL: "Bool", T_STRING: "String", T_BYTES: "Bytes", T_ENUM: "Enum", T_MESSAGE: "Message",
}

REPEATED, MAP, EXPLICIT, ONEOF, REQUIRED, LOST, OPTIONAL = 1, 2, 4, 8, 16, 32, 64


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
    """(number, wire type, value) of every field of one message."""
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


def c_string(text: str) -> str:
    return json.dumps(text, ensure_ascii=True)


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

    out = [
        "// Generated by platform/tools/xbox_wire.py from the schema's descriptor, rules.json and",
        "// ContractWords.ts. Do not edit. Held by `./check` (`xbox_wire.py check`).",
        "#ifndef STREAMS_XBOX_PROTO_TABLES_H",
        "#define STREAMS_XBOX_PROTO_TABLES_H",
        "",
        "namespace streams::wire {",
        "",
        "enum class Kind : unsigned char { Bool, Varint, Double, String, Bytes, Enum, Message };",
        "",
        "constexpr unsigned char REPEATED = 1, MAP = 2, EXPLICIT = 4, ONEOF = 8, REQUIRED = 16,",
        "                        LOST = 32, OPTIONAL = 64;",
        "",
        "// `ref` is the message or enum a field names, empty for a scalar. For a map, `kind` and `ref`",
        "// describe the value and the key is always a string (checked when this was generated).",
        "struct Field {",
        "    int number;",
        "    const char* name;",
        "    Kind kind;",
        "    unsigned char flags;",
        "    const char* ref;",
        "};",
        "struct Message {",
        "    const char* name;",
        "    const Field* fields;",
        "    int count;",
        "};",
        "struct EnumValue {",
        "    int number;",
        "    const char* word;",
        "};",
        "struct Enum {",
        "    const char* name;",
        "    const EnumValue* values;",
        "    int count;",
        "};",
        "",
    ]
    names = sorted(messages)
    for index, full in enumerate(names):
        simple = full.split(".")[-1]
        top = full.count(".") == 2
        lines = []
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
            if top and field.name in optional.get(simple, []):
                flags |= OPTIONAL
            lines.append(f"    {{{field.number}, {c_string(field.name)}, Kind::{kind}, {flags}, {c_string(ref)}}},")
        out.append(f"inline constexpr Field fields_{index}[] = {{")
        out.extend(lines or ["    {0, \"\", Kind::Bool, 0, \"\"},"])
        out.append("};")
    out.append("")
    out.append("inline constexpr Message messages[] = {")
    for index, full in enumerate(names):
        count = len(messages[full])
        out.append(f"    {{{c_string(full)}, fields_{index}, {count}}},")
    out.append("};")
    out.append(f"inline constexpr int message_count = {len(names)};")
    out.append("")
    enum_names = sorted(enums)
    for index, full in enumerate(enum_names):
        table = words.get(full, {})
        lines = []
        for vname, vnumber in enums[full]:
            word = table.get(vname)
            lines.append(f"    {{{vnumber}, {c_string(word)}}}," if word is not None else f"    {{{vnumber}, nullptr}},")
        out.append(f"inline constexpr EnumValue values_{index}[] = {{")
        out.extend(lines)
        out.append("};")
    out.append("")
    out.append("inline constexpr Enum enums[] = {")
    for index, full in enumerate(enum_names):
        out.append(f"    {{{c_string(full)}, values_{index}, {len(enums[full])}}},")
    out.append("};")
    out.append(f"inline constexpr int enum_count = {len(enum_names)};")
    out.append("")
    out.append("} // namespace streams::wire")
    out.append("")
    out.append("#endif")
    return "\n".join(out) + "\n"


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
            print("xbox_wire: apps/xbox/wire/proto_tables.hpp differs from the schema; run `xbox_wire.py write`")
            return 1
        print("xbox_wire: proto_tables.hpp matches the schema")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
