// Schema-table-driven protobuf encoder and full decoder (including `oneof` and `bytes`) backed
// strictly by `proto_tables.hpp`.
//
// Zero field numbers or enum numbers are written by hand anywhere in `apps/xbox/`: every field
// number, wire kind, map entry, oneof arm, and enum value is resolved from the generated
// `streams::wire::messages` and `streams::wire::enums` tables.
#ifndef STREAMS_XBOX_PROTO_CODEC_H
#define STREAMS_XBOX_PROTO_CODEC_H

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "proto_reader.h"

namespace streams::wire {

// Generic protobuf value node supporting every schema construct (`oneof`, `bytes`, `map`,
// `repeated`, nested messages, and special wire shapes `TitleKey`, `CalendarDay`, `ContractDate`,
// `Headers`, `TextMap`).
struct Node {
    enum class Kind : std::uint8_t {
        Empty,
        Bool,
        Varint,
        Double,
        Text,   // UTF-8 string, enum word, TitleKey ("movie:1"), or date ("YYYY-MM-DD")
        Bytes,  // Raw binary payload (arbitrary bytes, never base64-escaped)
        Message,
        Array,
        Map,
    };

    Kind kind = Kind::Empty;
    bool boolean = false;
    std::uint64_t varint = 0;
    double real = 0.0;
    std::string text;
    std::vector<std::pair<std::string, Node>> fields;
    std::vector<Node> items;
    std::vector<std::pair<std::string, Node>> map_entries;
    // When decoded from wire bytes, holds the original serialized bytes of a Message node so
    // callers can pass sub-messages straight to `streams::wire::read<contract::T>(...)`.
    std::string raw_bytes;

    static Node makeBool(bool v) {
        Node n;
        n.kind = Kind::Bool;
        n.boolean = v;
        return n;
    }
    static Node makeVarint(std::uint64_t v) {
        Node n;
        n.kind = Kind::Varint;
        n.varint = v;
        return n;
    }
    static Node makeDouble(double v) {
        Node n;
        n.kind = Kind::Double;
        n.real = v;
        return n;
    }
    static Node makeText(std::string v) {
        Node n;
        n.kind = Kind::Text;
        n.text = std::move(v);
        return n;
    }
    static Node makeBytes(std::string v) {
        Node n;
        n.kind = Kind::Bytes;
        n.text = std::move(v);
        return n;
    }
    static Node makeMessage() {
        Node n;
        n.kind = Kind::Message;
        return n;
    }
    static Node makeArray() {
        Node n;
        n.kind = Kind::Array;
        return n;
    }
    static Node makeMap(const std::map<std::string, std::string> &entries) {
        Node n;
        n.kind = Kind::Map;
        n.map_entries.reserve(entries.size());
        for (const auto &[k, v] : entries) {
            n.map_entries.emplace_back(k, makeText(v));
        }
        return n;
    }

    Node &put(std::string name, Node value) {
        fields.emplace_back(std::move(name), std::move(value));
        return *this;
    }

    const Node *find(std::string_view name) const {
        for (const auto &[k, v] : fields) {
            if (k == name) return &v;
        }
        return nullptr;
    }

    std::string str(std::string_view name) const {
        const Node *n = find(name);
        return n ? n->text : std::string();
    }

    std::optional<std::string> optStr(std::string_view name) const {
        const Node *n = find(name);
        if (!n) return std::nullopt;
        return n->text;
    }

    std::uint64_t u64(std::string_view name, std::uint64_t fallback = 0) const {
        const Node *n = find(name);
        return n ? n->varint : fallback;
    }

    std::optional<std::uint64_t> optU64(std::string_view name) const {
        const Node *n = find(name);
        if (!n) return std::nullopt;
        return n->varint;
    }

    bool flag(std::string_view name, bool fallback = false) const {
        const Node *n = find(name);
        return n ? n->boolean : fallback;
    }

    std::map<std::string, std::string> strMap(std::string_view name) const {
        std::map<std::string, std::string> out;
        const Node *n = find(name);
        if (!n) return out;
        for (const auto &[k, v] : n->map_entries) {
            out[k] = v.text;
        }
        return out;
    }
};

// Encodes `node` as protobuf bytes for schema message `name` (e.g. `"contract.v1.CoreConfig"`).
// Throws `Unsupported` for unknown messages/fields/enum values and `contract::Refused` for invalid
// `TitleKey` or `CalendarDay`/`ContractDate` strings.
std::string encode(std::string_view name, const Node &node);

// Decodes protobuf `bytes` for schema message `name`, including messages with `oneof` and `bytes`
// fields (`CoreConfig`, `CoreIn`, `CoreOut`, `Effect`, `Event`, `Action`, `View`, `DriverCommand`,
// `DriverEvent`, `Command`).
Node decode(std::string_view name, std::string_view bytes);

} // namespace streams::wire

#endif // STREAMS_XBOX_PROTO_CODEC_H
