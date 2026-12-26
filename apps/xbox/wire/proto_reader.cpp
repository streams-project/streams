#include "proto_reader.h"

#include <cstdint>
#include <cstring>
#include <map>
#include <string>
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

struct Item {
    int number = 0;
    int wire = 0;
    std::uint64_t number_value = 0; // a varint, or the raw bits of a fixed field
    std::string bytes;              // a length-delimited field
};

std::uint64_t read_varint(const std::string &data, std::size_t &at) {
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

std::vector<Item> parse(const std::string &data) {
    std::vector<Item> items;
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
        items.push_back(std::move(item));
    }
    return items;
}

Value text(const std::string &held) {
    Value out;
    out.kind = Json::Kind::Text;
    out.text = held;
    return out;
}

Value whole(std::int64_t held) {
    Value out;
    out.kind = Json::Kind::Whole;
    out.whole = held;
    return out;
}

Value boolean(bool held) {
    Value out;
    out.kind = Json::Kind::Bool;
    out.boolean = held;
    return out;
}

Value real(double held) {
    Value out;
    out.kind = Json::Kind::Real;
    out.real = held;
    return out;
}

Value array() {
    Value out;
    out.kind = Json::Kind::Array;
    return out;
}

Value object() {
    Value out;
    out.kind = Json::Kind::Object;
    return out;
}

void put(Value &into, const std::string &key, Value value) {
    into.keys.push_back(key);
    into.items.push_back(std::move(value));
}

const Message *find_message(const std::string &name) {
    static const std::map<std::string, const Message *> index = [] {
        std::map<std::string, const Message *> built;
        for (int at = 0; at < message_count; at++) built[messages[at].name] = &messages[at];
        return built;
    }();
    const auto found = index.find(name);
    return found == index.end() ? nullptr : found->second;
}

const Enum *find_enum(const std::string &name) {
    static const std::map<std::string, const Enum *> index = [] {
        std::map<std::string, const Enum *> built;
        for (int at = 0; at < enum_count; at++) built[enums[at].name] = &enums[at];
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
            for (int at = 0; at < named->count; at++) {
                if (named->values[at].number == static_cast<int>(item.number_value)) {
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

Value message(const std::string &name, const std::string &bytes);

Value one(const Field &field, const Item &item) {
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

std::string pad(std::int64_t held, int width) {
    std::string out = std::to_string(held);
    while (static_cast<int>(out.size()) < width) out = "0" + out;
    return out;
}

// `YYYYMMDD` packed as `YYYY-MM-DD`. The bounds are the project's own (`screen.rs:106-112`).
Value day(const std::string &name, const Message &msg, const std::vector<Item> &items) {
    const Field *ymd = named(msg, "ymd");
    const Item *given = ymd == nullptr ? nullptr : last(items, ymd->number);
    if (given == nullptr) throw Refused(name + ".ymd is missing");
    const std::uint64_t packed = given->number_value;
    if (packed > 99991231ULL) throw Refused(name + " " + std::to_string(packed) + " is not a day");
    const std::int64_t year = static_cast<std::int64_t>(packed / 10000);
    const std::int64_t month = static_cast<std::int64_t>(packed / 100 % 100);
    const std::int64_t date = static_cast<std::int64_t>(packed % 100);
    if (month < 1 || month > 12 || date < 1 || date > 31) {
        throw Refused(name + " " + std::to_string(packed) + " is not a day");
    }
    return text(pad(year, 4) + "-" + pad(month, 2) + "-" + pad(date, 2));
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
    return text(std::string(word) + ":" + std::to_string(id->number_value));
}

// The entries of a map field: each one is a message of a key (1) and a value (2).
void map_into(Value &into, const Field &field, const std::vector<Item> &items) {
    Value held = object();
    for (const Item &entry : items) {
        if (entry.number != field.number) continue;
        std::string key;
        const Item *value = nullptr;
        const std::vector<Item> parts = parse(entry.bytes);
        for (const Item &part : parts) {
            if (part.number == 1) key = part.bytes;
        }
        value = last(parts, 2);
        Value converted;
        if (value != nullptr) {
            converted = one(field, *value);
        } else if (field.kind == Kind::Message) {
            converted = message(field.ref, "");
        } else {
            converted = fallback(field);
        }
        put(held, key, std::move(converted));
    }
    if (!held.keys.empty()) put(into, field.name, std::move(held));
}

void repeated_into(Value &into, const Field &field, const std::vector<Item> &items) {
    Value list = array();
    for (const Item &item : items) {
        if (item.number != field.number) continue;
        const bool numeric = field.kind != Kind::String && field.kind != Kind::Message && field.kind != Kind::Bytes;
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

Value message(const std::string &name, const std::string &bytes) {
    const Message *msg = find_message(name);
    if (msg == nullptr) throw Unsupported(name + " is not a message of the schema");
    const std::vector<Item> items = parse(bytes);

    // `Headers` and `TextMap` carry one map and nothing else; here they are the map.
    if (name == "contract.v1.Headers" || name == "contract.v1.TextMap") {
        Value holder = object();
        const Field *values = named(*msg, "values");
        if (values != nullptr) map_into(holder, *values, items);
        for (std::size_t at = 0; at < holder.keys.size(); at++) {
            if (holder.keys[at] == "values") return holder.items[at];
        }
        return object();
    }
    if (name == "contract.v1.TitleKey") return title_key(*msg, items);
    if (name == "contract.v1.CalendarDay" || name == "contract.v1.ContractDate") return day(name, *msg, items);

    Value out = object();
    for (int at = 0; at < msg->count; at++) {
        const Field &field = msg->fields[at];
        if ((field.flags & ONEOF) != 0) throw Unsupported(name + " has a oneof");
        const bool repeated = (field.flags & REPEATED) != 0;
        const bool explicit_presence = (field.flags & EXPLICIT) != 0;
        if (field.kind == Kind::Bytes && (!explicit_presence || last(items, field.number) != nullptr) && !repeated) {
            throw Unsupported(name + "." + field.name + " is bytes");
        }
        if ((field.flags & MAP) != 0) {
            map_into(out, field, items);
        } else if (repeated) {
            repeated_into(out, field, items);
        } else {
            const Item *given = last(items, field.number);
            if (given != nullptr) {
                put(out, field.name, one(field, *given));
            } else if (field.kind == Kind::Message || explicit_presence) {
                if ((field.flags & REQUIRED) != 0) throw Refused(name + "." + field.name + " is missing");
            } else {
                put(out, field.name, fallback(field));
            }
        }
    }

    // The two defaults the reader applies on this wire: both are non-zero, so an absent field and a
    // written one cannot be told apart by its bytes.
    auto absent = [&out](const char *key) {
        for (const std::string &held : out.keys) {
            if (held == key) return false;
        }
        return true;
    };
    if (name == "contract.v1.Features" && absent("accounts_required")) put(out, "accounts_required", boolean(true));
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
