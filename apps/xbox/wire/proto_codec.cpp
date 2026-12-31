#include "proto_codec.h"

#include <algorithm>
#include <cctype>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

#include "proto_tables.hpp"

namespace streams::wire {
namespace {

using contract::Refused;

const Message *find_message(std::string_view name) {
    static const std::unordered_map<std::string_view, const Message *> index = [] {
        std::unordered_map<std::string_view, const Message *> built;
        built.reserve(static_cast<std::size_t>(message_count) * 2);
        for (int at = 0; at < message_count; ++at) {
            built.emplace(std::string_view(messages[at].name), &messages[at]);
        }
        return built;
    }();
    auto it = index.find(name);
    return it == index.end() ? nullptr : it->second;
}

const Enum *find_enum(std::string_view name) {
    static const std::unordered_map<std::string_view, const Enum *> index = [] {
        std::unordered_map<std::string_view, const Enum *> built;
        built.reserve(static_cast<std::size_t>(enum_count) * 2);
        for (int at = 0; at < enum_count; ++at) {
            built.emplace(std::string_view(enums[at].name), &enums[at]);
        }
        return built;
    }();
    auto it = index.find(name);
    return it == index.end() ? nullptr : it->second;
}

const Field *find_field_by_name(const Message &msg, std::string_view name) {
    for (int i = 0; i < msg.count; ++i) {
        if (name == msg.fields[i].name) return &msg.fields[i];
    }
    return nullptr;
}

bool equalsIgnoreCase(std::string_view a, std::string_view b) {
    if (a.size() != b.size()) return false;
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (std::tolower(static_cast<unsigned char>(a[i])) !=
            std::tolower(static_cast<unsigned char>(b[i]))) {
            return false;
        }
    }
    return true;
}

std::uint64_t enum_number(std::string_view enum_name, std::string_view word) {
    const Enum *e = find_enum(enum_name);
    if (!e) throw Unsupported("unknown enum " + std::string(enum_name));
    for (int i = 0; i < e->count; ++i) {
        if (e->values[i].word != nullptr && word == e->values[i].word) {
            return static_cast<std::uint64_t>(e->values[i].number);
        }
    }
    for (int i = 0; i < e->count; ++i) {
        if (e->values[i].word != nullptr && equalsIgnoreCase(word, e->values[i].word)) {
            return static_cast<std::uint64_t>(e->values[i].number);
        }
    }
    throw Unsupported("unknown value '" + std::string(word) + "' for enum " +
                      std::string(enum_name));
}

std::string enum_word(std::string_view enum_name, std::uint64_t number) {
    const Enum *e = find_enum(enum_name);
    if (!e) return std::string();
    const int num = static_cast<int>(number);
    for (int i = 0; i < e->count; ++i) {
        if (e->values[i].number == num) {
            return e->values[i].word == nullptr ? std::string() : std::string(e->values[i].word);
        }
    }
    return std::string();
}

// ------------------------------------------------------------------------------- Low-level wire

void write_varint(std::string &out, std::uint64_t v) {
    do {
        unsigned char b = static_cast<unsigned char>(v & 0x7Fu);
        v >>= 7;
        if (v != 0) b |= 0x80u;
        out.push_back(static_cast<char>(b));
    } while (v != 0);
}

void write_tag(std::string &out, int field_number, int wire_type) {
    write_varint(out, (static_cast<std::uint64_t>(field_number) << 3) |
                          static_cast<std::uint64_t>(wire_type & 7));
}

void write_len_delim(std::string &out, int field_number, std::string_view payload) {
    write_tag(out, field_number, 2);
    write_varint(out, payload.size());
    out.append(payload.data(), payload.size());
}

void write_fixed64(std::string &out, int field_number, double v) {
    write_tag(out, field_number, 1);
    char raw[8];
    std::memcpy(raw, &v, 8);
    out.append(raw, 8);
}

std::uint64_t read_varint(std::string_view data, std::size_t &at) {
    std::uint64_t result = 0;
    int shift = 0;
    while (true) {
        if (at >= data.size() || shift > 63) {
            throw Refused("the message is cut short");
        }
        const unsigned char byte = static_cast<unsigned char>(data[at++]);
        result |= static_cast<std::uint64_t>(byte & 0x7Fu) << shift;
        shift += 7;
        if (byte < 0x80u) return result;
    }
}

struct WireItem {
    int number = 0;
    int wire = 0;
    std::uint64_t num = 0;
    std::string_view bytes;
};

void parse_items(std::string_view data, std::vector<WireItem> &items) {
    items.clear();
    std::size_t at = 0;
    while (at < data.size()) {
        const std::uint64_t key = read_varint(data, at);
        WireItem item;
        item.number = static_cast<int>(key >> 3);
        item.wire = static_cast<int>(key & 7);
        switch (item.wire) {
        case 0:
            item.num = read_varint(data, at);
            break;
        case 1:
            if (data.size() - at < 8) throw Refused("the message is cut short");
            std::memcpy(&item.num, data.data() + at, 8);
            at += 8;
            break;
        case 2: {
            const std::uint64_t size = read_varint(data, at);
            if (size > data.size() - at) throw Refused("the message is cut short");
            item.bytes = data.substr(at, static_cast<std::size_t>(size));
            at += static_cast<std::size_t>(size);
            break;
        }
        case 5:
            if (data.size() - at < 4) throw Refused("the message is cut short");
            std::memcpy(&item.num, data.data() + at, 4);
            at += 4;
            break;
        default:
            throw Refused("unexpected wire type " + std::to_string(item.wire));
        }
        items.push_back(item);
    }
}

// ------------------------------------------------------------------------------- Encoder

std::string encode_message(std::string_view name, const Node &node);

void encode_scalar(std::string &out, const Field &f, const Node &val) {
    switch (f.kind) {
    case Kind::Bool:
        write_tag(out, f.number, 0);
        write_varint(out, val.boolean ? 1u : 0u);
        break;
    case Kind::Varint:
        write_tag(out, f.number, 0);
        write_varint(out, val.varint);
        break;
    case Kind::Double:
        write_fixed64(out, f.number, val.real);
        break;
    case Kind::String:
    case Kind::Bytes:
        write_len_delim(out, f.number, val.text);
        break;
    case Kind::Enum: {
        std::uint64_t num =
            (val.kind == Node::Kind::Varint) ? val.varint : enum_number(f.ref, val.text);
        write_tag(out, f.number, 0);
        write_varint(out, num);
        break;
    }
    case Kind::Message: {
        std::string sub = encode_message(f.ref, val);
        write_len_delim(out, f.number, sub);
        break;
    }
    }
}

std::string encode_date(std::string_view name, const Message &msg, const Node &node) {
    const Field *ymd = find_field_by_name(msg, "ymd");
    if (!ymd) throw Unsupported(std::string(name) + " has no ymd field");
    std::uint64_t packed = 0;
    if (node.kind == Node::Kind::Varint) {
        packed = node.varint;
    } else if (node.kind == Node::Kind::Text) {
        int y = 0, m = 0, d = 0;
        if (std::sscanf(node.text.c_str(), "%d-%d-%d", &y, &m, &d) != 3 || y < 1 || m < 1 ||
            m > 12 || d < 1 || d > 31) {
            throw Refused("invalid date '" + node.text + "'");
        }
        packed = static_cast<std::uint64_t>(y) * 10000ULL +
                 static_cast<std::uint64_t>(m) * 100ULL + static_cast<std::uint64_t>(d);
    } else if (node.kind == Node::Kind::Message) {
        if (const Node *f = node.find("ymd")) {
            packed = f->varint;
        }
    }
    std::string out;
    write_tag(out, ymd->number, 0);
    write_varint(out, packed);
    return out;
}

std::string encode_title_key(const Message &msg, const Node &node) {
    const Field *kf = find_field_by_name(msg, "kind");
    const Field *idf = find_field_by_name(msg, "id");
    if (!kf || !idf) throw Unsupported("TitleKey schema fields missing");

    std::string_view kind_word;
    std::uint64_t id_val = 0;
    if (node.kind == Node::Kind::Text) {
        const auto colon = node.text.find(':');
        if (colon == std::string::npos) {
            throw Refused("invalid TitleKey '" + node.text + "'");
        }
        kind_word = std::string_view(node.text).substr(0, colon);
        std::string_view num_str = std::string_view(node.text).substr(colon + 1);
        if (num_str.empty()) throw Refused("invalid TitleKey '" + node.text + "'");
        for (char c : num_str) {
            if (!std::isdigit(static_cast<unsigned char>(c))) {
                throw Refused("invalid TitleKey '" + node.text + "'");
            }
            id_val = id_val * 10ULL + static_cast<std::uint64_t>(c - '0');
        }
    } else if (node.kind == Node::Kind::Message) {
        if (const Node *k = node.find("kind")) kind_word = k->text;
        if (const Node *i = node.find("id")) id_val = i->varint;
    } else {
        throw Refused("TitleKey expects text or message node");
    }

    const std::uint64_t knum = enum_number(kf->ref, kind_word);
    std::string out;
    write_tag(out, kf->number, 0);
    write_varint(out, knum);
    write_tag(out, idf->number, 0);
    write_varint(out, id_val);
    return out;
}

void encode_map_field(std::string &out, const Field &f, const Node &val) {
    for (const auto &[k, v] : val.map_entries) {
        std::string entry;
        // Standard protobuf map entry wire shape: key = 1 (string), value = 2.
        write_len_delim(entry, 1, k);
        Field val_field = f;
        val_field.number = 2;
        val_field.flags = 0;
        encode_scalar(entry, val_field, v);
        write_len_delim(out, f.number, entry);
    }
}

std::string encode_message(std::string_view name, const Node &node) {
    const Message *msg = find_message(name);
    if (!msg) throw Unsupported("unknown message " + std::string(name));

    if (name == "contract.v1.ContractDate" || name == "contract.v1.CalendarDay") {
        return encode_date(name, *msg, node);
    }
    if (name == "contract.v1.TitleKey") {
        return encode_title_key(*msg, node);
    }
    if ((name == "contract.v1.Headers" || name == "contract.v1.TextMap") &&
        node.kind == Node::Kind::Map) {
        const Field *vf = find_field_by_name(*msg, "values");
        if (!vf) throw Unsupported(std::string(name) + " has no values field");
        std::string out;
        encode_map_field(out, *vf, node);
        return out;
    }

    std::string out;
    for (const auto &[fname, fval] : node.fields) {
        const Field *f = find_field_by_name(*msg, fname);
        if (!f) {
            throw Unsupported(std::string(name) + " has no field '" + fname + "'");
        }
        if ((f->flags & MAP) != 0) {
            encode_map_field(out, *f, fval);
        } else if ((f->flags & REPEATED) != 0) {
            for (const Node &elem : fval.items) {
                encode_scalar(out, *f, elem);
            }
        } else {
            encode_scalar(out, *f, fval);
        }
    }
    return out;
}

// ------------------------------------------------------------------------------- Decoder

Node decode_message(std::string_view name, std::string_view bytes);

Node decode_scalar(const Field &f, const WireItem &item) {
    switch (f.kind) {
    case Kind::Bool:
        return Node::makeBool(item.num != 0);
    case Kind::Varint:
        return Node::makeVarint(item.num);
    case Kind::Double: {
        double d = 0.0;
        std::memcpy(&d, &item.num, 8);
        return Node::makeDouble(d);
    }
    case Kind::String:
        return Node::makeText(std::string(item.bytes));
    case Kind::Bytes:
        return Node::makeBytes(std::string(item.bytes));
    case Kind::Enum:
        return Node::makeText(enum_word(f.ref, item.num));
    case Kind::Message:
        return decode_message(f.ref, item.bytes);
    }
    return Node{};
}

Node decode_message(std::string_view name, std::string_view bytes) {
    const Message *msg = find_message(name);
    if (!msg) throw Unsupported("unknown message " + std::string(name));

    std::vector<WireItem> items;
    parse_items(bytes, items);

    if (name == "contract.v1.ContractDate" || name == "contract.v1.CalendarDay") {
        const Field *ymd = find_field_by_name(*msg, "ymd");
        std::uint64_t packed = 0;
        bool found = false;
        for (const auto &it : items) {
            if (ymd && it.number == ymd->number) {
                packed = it.num;
                found = true;
            }
        }
        if (!found) throw Refused(std::string(name) + ".ymd missing");
        const int y = static_cast<int>(packed / 10000ULL);
        const int m = static_cast<int>((packed / 100ULL) % 100ULL);
        const int d = static_cast<int>(packed % 100ULL);
        if (m < 1 || m > 12 || d < 1 || d > 31) {
            throw Refused(std::string(name) + " invalid date");
        }
        char buf[16];
        const int len = std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d", y, m, d);
        Node n = Node::makeText(std::string(buf, static_cast<std::size_t>(len)));
        n.raw_bytes.assign(bytes.data(), bytes.size());
        return n;
    }

    if (name == "contract.v1.TitleKey") {
        const Field *kf = find_field_by_name(*msg, "kind");
        const Field *idf = find_field_by_name(*msg, "id");
        std::uint64_t k = 0, id = 0;
        bool has_id = false;
        for (const auto &it : items) {
            if (kf && it.number == kf->number) k = it.num;
            if (idf && it.number == idf->number) {
                id = it.num;
                has_id = true;
            }
        }
        const std::string kw = kf ? enum_word(kf->ref, k) : std::string();
        if (kw.empty() || !has_id) throw Refused("invalid TitleKey");
        Node n = Node::makeText(kw + ":" + std::to_string(id));
        n.raw_bytes.assign(bytes.data(), bytes.size());
        return n;
    }

    if (name == "contract.v1.Headers" || name == "contract.v1.TextMap") {
        Node out;
        out.kind = Node::Kind::Map;
        out.raw_bytes.assign(bytes.data(), bytes.size());
        const Field *vf = find_field_by_name(*msg, "values");
        std::vector<WireItem> parts;
        for (const auto &entry : items) {
            if (!vf || entry.number != vf->number) continue;
            parse_items(entry.bytes, parts);
            std::string k;
            std::string v;
            for (const auto &p : parts) {
                if (p.number == 1) k.assign(p.bytes.data(), p.bytes.size());
                else if (p.number == 2) v.assign(p.bytes.data(), p.bytes.size());
            }
            out.map_entries.emplace_back(std::move(k), Node::makeText(std::move(v)));
        }
        return out;
    }

    Node out = Node::makeMessage();
    out.raw_bytes.assign(bytes.data(), bytes.size());

    // Group items by schema field so repeated/map fields merge cleanly and singular fields keep last.
    for (int fi = 0; fi < msg->count; ++fi) {
        const Field &f = msg->fields[fi];
        if ((f.flags & MAP) != 0) {
            Node m;
            m.kind = Node::Kind::Map;
            std::vector<WireItem> parts;
            for (const auto &entry : items) {
                if (entry.number != f.number) continue;
                parse_items(entry.bytes, parts);
                std::string k;
                const WireItem *vp = nullptr;
                for (const auto &p : parts) {
                    if (p.number == 1) k.assign(p.bytes.data(), p.bytes.size());
                    else if (p.number == 2) vp = &p;
                }
                Node val = vp ? decode_scalar(f, *vp) : Node::makeText("");
                m.map_entries.emplace_back(std::move(k), std::move(val));
            }
            if (!m.map_entries.empty()) {
                out.fields.emplace_back(f.name, std::move(m));
            }
        } else if ((f.flags & REPEATED) != 0) {
            Node arr = Node::makeArray();
            const bool numeric =
                f.kind != Kind::String && f.kind != Kind::Message && f.kind != Kind::Bytes;
            for (const auto &it : items) {
                if (it.number != f.number) continue;
                if (numeric && it.wire == 2) {
                    if (f.kind == Kind::Double) {
                        for (std::size_t off = 0; off + 8 <= it.bytes.size(); off += 8) {
                            WireItem each;
                            std::memcpy(&each.num, it.bytes.data() + off, 8);
                            arr.items.push_back(decode_scalar(f, each));
                        }
                    } else {
                        std::size_t off = 0;
                        while (off < it.bytes.size()) {
                            WireItem each;
                            each.num = read_varint(it.bytes, off);
                            arr.items.push_back(decode_scalar(f, each));
                        }
                    }
                } else {
                    arr.items.push_back(decode_scalar(f, it));
                }
            }
            if (!arr.items.empty()) {
                out.fields.emplace_back(f.name, std::move(arr));
            }
        } else {
            const WireItem *last = nullptr;
            for (const auto &it : items) {
                if (it.number == f.number) last = &it;
            }
            if (last != nullptr) {
                out.fields.emplace_back(f.name, decode_scalar(f, *last));
            }
        }
    }
    return out;
}

} // namespace

std::string encode(std::string_view name, const Node &node) {
    return encode_message(name, node);
}

Node decode(std::string_view name, std::string_view bytes) {
    return decode_message(name, bytes);
}

} // namespace streams::wire
