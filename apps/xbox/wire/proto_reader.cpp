#include "proto_reader.h"

#include <algorithm>
#include <array>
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

using contract::Json;
using contract::Refused;
using Value = Json::Value;

// The most a 64-bit field may hold, which is the most a number can carry exactly. Every one in this
// contract is a count of milliseconds, seconds, bytes or a packed date, far inside it.
constexpr std::uint64_t MAX_EXACT = 9007199254740991ULL;
constexpr std::uint64_t MAX_ID = 2147483647ULL;
constexpr int FAST_FIELD_LIMIT = 64;

struct Item {
    int number = 0;
    int wire = 0;
    std::uint64_t number_value = 0; // a varint, or the raw bits of a fixed field
    std::string_view bytes;         // zero-copy slice into the input buffer
};

inline std::uint64_t read_varint(std::string_view data, std::size_t &at) {
    if (at < data.size()) {
        const unsigned char b0 = static_cast<unsigned char>(data[at]);
        if (b0 < 0x80) {
            at += 1;
            return b0;
        }
    }
    std::uint64_t result = 0;
    int shift = 0;
    while (true) {
        if (at >= data.size() || shift > 63) {
            throw Refused("the message is cut short");
        }
        const unsigned char byte = static_cast<unsigned char>(data[at++]);
        result |= static_cast<std::uint64_t>(byte & 0x7F) << shift;
        shift += 7;
        if (byte < 0x80) {
            return result;
        }
    }
}

void parse_into(std::string_view data, std::vector<Item> &items) {
    items.clear();
    if (data.empty()) {
        return;
    }
    const std::size_t est = std::min<std::size_t>(data.size() / 2 + 1, 32);
    if (items.capacity() < est) {
        items.reserve(est);
    }
    std::size_t at = 0;
    while (at < data.size()) {
        const std::uint64_t key = read_varint(data, at);
        Item item;
        item.number = static_cast<int>(key >> 3);
        item.wire = static_cast<int>(key & 7);
        switch (item.wire) {
        case 0:
            item.number_value = read_varint(data, at);
            break;
        case 1:
            if (data.size() - at < 8) throw Refused("the message is cut short");
            std::memcpy(&item.number_value, data.data() + at, 8);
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
            std::memcpy(&item.number_value, data.data() + at, 4);
            at += 4;
            break;
        default:
            throw Refused("a field of wire type " + std::to_string(item.wire));
        }
        items.push_back(item);
    }
}

inline Value text(std::string_view held) {
    Value out;
    out.kind = Json::Kind::Text;
    out.text.assign(held.data(), held.size());
    return out;
}

inline Value whole(std::int64_t held) {
    Value out;
    out.kind = Json::Kind::Whole;
    out.whole = held;
    return out;
}

inline Value boolean(bool held) {
    Value out;
    out.kind = Json::Kind::Bool;
    out.boolean = held;
    return out;
}

inline Value real(double held) {
    Value out;
    out.kind = Json::Kind::Real;
    out.real = held;
    return out;
}

inline Value array() {
    Value out;
    out.kind = Json::Kind::Array;
    return out;
}

inline Value object() {
    Value out;
    out.kind = Json::Kind::Object;
    return out;
}

inline void put(Value &into, std::string_view key, Value value) {
    into.keys.emplace_back(key.data(), key.size());
    into.items.push_back(std::move(value));
}

const Message *find_message(std::string_view name) {
    static const std::unordered_map<std::string_view, const Message *> index = [] {
        std::unordered_map<std::string_view, const Message *> built;
        built.reserve(static_cast<std::size_t>(message_count) * 2);
        for (int at = 0; at < message_count; at++) {
            built.emplace(std::string_view(messages[at].name), &messages[at]);
        }
        return built;
    }();
    const auto found = index.find(name);
    return found == index.end() ? nullptr : found->second;
}

const Enum *find_enum(std::string_view name) {
    static const std::unordered_map<std::string_view, const Enum *> index = [] {
        std::unordered_map<std::string_view, const Enum *> built;
        built.reserve(static_cast<std::size_t>(enum_count) * 2);
        for (int at = 0; at < enum_count; at++) {
            built.emplace(std::string_view(enums[at].name), &enums[at]);
        }
        return built;
    }();
    const auto found = index.find(name);
    return found == index.end() ? nullptr : found->second;
}

// What a field of this kind reads as, from one item. A varint that is a number the contract
// cannot hold exactly is refused rather than rounded.
Value scalar(const Field &field, const Item &item) {
    switch (field.kind) {
    case Kind::Bool:
        return boolean(item.number_value != 0);
    case Kind::Varint: {
        const std::int64_t signed_value = static_cast<std::int64_t>(item.number_value);
        const std::uint64_t magnitude = signed_value < 0 ? static_cast<std::uint64_t>(-signed_value)
                                                         : item.number_value;
        if (magnitude > MAX_EXACT) {
            throw Refused(std::to_string(item.number_value) + " is not a number this surface can hold");
        }
        return whole(signed_value);
    }
    case Kind::Double: {
        double held = 0;
        std::memcpy(&held, &item.number_value, 8);
        return real(held);
    }
    case Kind::String:
        return text(item.bytes);
    case Kind::Enum: {
        const Enum *named = find_enum(field.ref);
        if (named != nullptr) {
            const int num = static_cast<int>(item.number_value);
            if (num >= 0 && num < named->count && named->values[num].number == num) {
                return text(named->values[num].word == nullptr ? "" : named->values[num].word);
            }
            for (int at = 0; at < named->count; at++) {
                if (named->values[at].number == num) {
                    // A value with no word (the unspecified one) reads as no word, as in JSON.
                    return text(named->values[at].word == nullptr ? "" : named->values[at].word);
                }
            }
        }
        return text("");
    }
    default:
        throw Unsupported(std::string(field.name) + " is not a scalar");
    }
}

Value message(std::string_view name, std::string_view bytes);

inline Value one(const Field &field, const Item &item) {
    if (field.kind == Kind::Message) return message(field.ref, item.bytes);
    return scalar(field, item);
}

// The value a scalar with no presence takes when the bytes leave it out.
Value fallback(const Field &field) {
    Item none;
    switch (field.kind) {
    case Kind::Bool:
    case Kind::Varint:
    case Kind::Enum:
    case Kind::Double:
        return scalar(field, none);
    default:
        return text("");
    }
}

const Field *named(const Message &msg, const char *name) {
    for (int at = 0; at < msg.count; at++) {
        if (std::strcmp(msg.fields[at].name, name) == 0) return &msg.fields[at];
    }
    return nullptr;
}

const Item *last(const std::vector<Item> &items, int number) {
    const Item *found = nullptr;
    for (const Item &item : items) {
        if (item.number == number) found = &item;
    }
    return found;
}

// `YYYYMMDD` packed as `YYYY-MM-DD`. The bounds are the project's own (`screen.rs:106-112`).
Value day(std::string_view name, const Message &msg, const std::vector<Item> &items) {
    const Field *ymd = named(msg, "ymd");
    const Item *given = ymd == nullptr ? nullptr : last(items, ymd->number);
    if (given == nullptr) throw Refused(std::string(name) + ".ymd is missing");
    const std::uint64_t packed = given->number_value;
    if (packed > 99991231ULL) {
        throw Refused(std::string(name) + " " + std::to_string(packed) + " is not a day");
    }
    const int year = static_cast<int>(packed / 10000);
    const int month = static_cast<int>(packed / 100 % 100);
    const int date = static_cast<int>(packed % 100);
    if (month < 1 || month > 12 || date < 1 || date > 31) {
        throw Refused(std::string(name) + " " + std::to_string(packed) + " is not a day");
    }
    char buf[16];
    const int len = std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d", year, month, date);
    return text(std::string_view(buf, static_cast<std::size_t>(len)));
}

Value title_key(const Message &msg, const std::vector<Item> &items) {
    const Field *kind_field = named(msg, "kind");
    const Field *id_field = named(msg, "id");
    const Item *kind = kind_field == nullptr ? nullptr : last(items, kind_field->number);
    const Item *id = id_field == nullptr ? nullptr : last(items, id_field->number);
    const std::uint64_t k = kind == nullptr ? 0 : kind->number_value;
    const char *word = k == 1 ? "movie" : k == 2 ? "tv" : "";
    if (word[0] == '\0' || id == nullptr || id->number_value > MAX_ID) {
        throw Refused("a title key of kind " + std::to_string(k) + " and no usable id");
    }
    char buf[24];
    const int len = std::snprintf(buf, sizeof(buf), "%s:%llu", word,
                                  static_cast<unsigned long long>(id->number_value));
    return text(std::string_view(buf, static_cast<std::size_t>(len)));
}

// The entries of a map field: each one is a message of a key (1) and a value (2).
void map_into(Value &into, const Field &field, const std::vector<Item> &items,
              std::size_t count_hint) {
    Value held = object();
    if (count_hint > 0) {
        held.keys.reserve(count_hint);
        held.items.reserve(count_hint);
    }
    std::vector<Item> parts;
    for (const Item &entry : items) {
        if (entry.number != field.number) continue;
        std::string_view key;
        const Item *value = nullptr;
        parse_into(entry.bytes, parts);
        for (const Item &part : parts) {
            if (part.number == 1) key = part.bytes;
            else if (part.number == 2) value = &part;
        }
        Value converted;
        if (value != nullptr) {
            converted = one(field, *value);
        } else if (field.kind == Kind::Message) {
            converted = message(field.ref, {});
        } else {
            converted = fallback(field);
        }
        put(held, key, std::move(converted));
    }
    if (!held.keys.empty()) put(into, field.name, std::move(held));
}

void repeated_into(Value &into, const Field &field, const std::vector<Item> &items,
                   std::size_t count_hint) {
    Value list = array();
    if (count_hint > 0) {
        list.items.reserve(count_hint);
    }
    const bool numeric =
        field.kind != Kind::String && field.kind != Kind::Message && field.kind != Kind::Bytes;
    for (const Item &item : items) {
        if (item.number != field.number) continue;
        if (numeric && item.wire == 2) {
            // Packed: one length-delimited run of varints, or of fixed 64-bit values.
            if (field.kind == Kind::Double) {
                for (std::size_t at = 0; at + 8 <= item.bytes.size(); at += 8) {
                    Item each;
                    std::memcpy(&each.number_value, item.bytes.data() + at, 8);
                    list.items.push_back(scalar(field, each));
                }
            } else {
                std::size_t at = 0;
                while (at < item.bytes.size()) {
                    Item each;
                    each.number_value = read_varint(item.bytes, at);
                    list.items.push_back(scalar(field, each));
                }
            }
        } else {
            list.items.push_back(one(field, item));
        }
    }
    if (list.items.empty()) {
        if ((field.flags & LOST) != 0) put(into, field.name, std::move(list));
        return;
    }
    put(into, field.name, std::move(list));
}

Value message(std::string_view name, std::string_view bytes) {
    const Message *msg = find_message(name);
    if (msg == nullptr) throw Unsupported(std::string(name) + " is not a message of the schema");
    std::vector<Item> items;
    parse_into(bytes, items);

    // `Headers` and `TextMap` carry one map and nothing else; here they are the map.
    if (name == "contract.v1.Headers" || name == "contract.v1.TextMap") {
        Value holder = object();
        const Field *values = named(*msg, "values");
        if (values != nullptr) map_into(holder, *values, items, items.size());
        for (std::size_t at = 0; at < holder.keys.size(); at++) {
            if (holder.keys[at] == "values") return std::move(holder.items[at]);
        }
        return object();
    }
    if (name == "contract.v1.TitleKey") return title_key(*msg, items);
    if (name == "contract.v1.CalendarDay" || name == "contract.v1.ContractDate") {
        return day(name, *msg, items);
    }

    // Single-pass index of field numbers < FAST_FIELD_LIMIT for O(1) presence/count/last lookup.
    std::array<const Item *, FAST_FIELD_LIMIT> last_fast{};
    std::array<std::uint16_t, FAST_FIELD_LIMIT> count_fast{};
    for (const Item &item : items) {
        if (item.number >= 0 && item.number < FAST_FIELD_LIMIT) {
            last_fast[static_cast<std::size_t>(item.number)] = &item;
            if (count_fast[static_cast<std::size_t>(item.number)] < 65535) {
                count_fast[static_cast<std::size_t>(item.number)] += 1;
            }
        }
    }

    auto find_last = [&](int num) -> const Item * {
        if (num >= 0 && num < FAST_FIELD_LIMIT) {
            return last_fast[static_cast<std::size_t>(num)];
        }
        return last(items, num);
    };

    Value out = object();
    out.keys.reserve(static_cast<std::size_t>(msg->count));
    out.items.reserve(static_cast<std::size_t>(msg->count));

    for (int at = 0; at < msg->count; at++) {
        const Field &field = msg->fields[at];
        if ((field.flags & ONEOF) != 0) throw Unsupported(std::string(name) + " has a oneof");
        const bool repeated = (field.flags & REPEATED) != 0;
        const bool explicit_presence = (field.flags & EXPLICIT) != 0;
        const Item *given = find_last(field.number);
        if (field.kind == Kind::Bytes && (!explicit_presence || given != nullptr) && !repeated) {
            throw Unsupported(std::string(name) + "." + field.name + " is bytes");
        }
        if ((field.flags & MAP) != 0) {
            if (given != nullptr) {
                const std::size_t hint = (field.number >= 0 && field.number < FAST_FIELD_LIMIT)
                                             ? count_fast[static_cast<std::size_t>(field.number)]
                                             : 0;
                map_into(out, field, items, hint);
            }
        } else if (repeated) {
            if (given != nullptr) {
                const std::size_t hint = (field.number >= 0 && field.number < FAST_FIELD_LIMIT)
                                             ? count_fast[static_cast<std::size_t>(field.number)]
                                             : 0;
                repeated_into(out, field, items, hint);
            } else if ((field.flags & LOST) != 0) {
                put(out, field.name, array());
            }
        } else {
            if (given != nullptr) {
                put(out, field.name, one(field, *given));
            } else if (field.kind == Kind::Message || explicit_presence) {
                if ((field.flags & REQUIRED) != 0) {
                    throw Refused(std::string(name) + "." + field.name + " is missing");
                }
            } else {
                put(out, field.name, fallback(field));
            }
        }
    }

    // The two defaults the reader applies on this wire: both are non-zero, so an absent field and a
    // written one cannot be told apart by its bytes.
    auto absent = [&out](std::string_view key) {
        for (const std::string &held : out.keys) {
            if (held == key) return false;
        }
        return true;
    };
    if (name == "contract.v1.Features" && absent("accounts_required")) {
        put(out, "accounts_required", boolean(true));
    }
    if ((name == "contract.v1.Strings" || name == "contract.v1.Language") && absent("dir")) {
        put(out, "dir", text("ltr"));
    }
    return out;
}

} // namespace

contract::Json::Value to_json(const std::string &name, const std::string &bytes) {
    return message(name, bytes);
}

} // namespace streams::wire
