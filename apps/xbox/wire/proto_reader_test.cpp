// The protobuf reader against its oracle (decision 88, D6c).
//
// Rust writes the protobuf form of every valid JSON fixture (`platform/contract-proto/tests/
// convert_roundtrip.rs`, the folder `fixtures/2026-12-05`), and the JSON fixture is what Rust
// decoded those bytes back to. `proto_reader.cpp` must produce that JSON from the bytes, field for
// field. A fixture whose type holds a `oneof` or a `bytes` field is `Unsupported` and is counted,
// not skipped silently; every type this surface reads is in the compared set. This is the C++ twin
// of `apps/roku/src/tests/decode.test.ts` and is held the same way, down to the comparison: a
// scalar with no presence at its default, where the contract allows the field to be absent, is the
// same bytes as an absent one, so neither side of the comparison may carry it.
//
//     c++ -std=c++17 -Wall -Wextra -I platform/contract/generated/types -I apps/xbox/wire \
//         apps/xbox/wire/proto_reader.cpp apps/xbox/wire/proto_reader_test.cpp -o proto && \
//         ./proto platform/contract-proto/fixtures/2026-12-05 platform/contract/fixtures/2026-11-05/valid
#include <algorithm>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "proto_reader.h"
#include "proto_tables.hpp"

using contract::Json;
using streams::wire::Unsupported;
namespace wire = streams::wire;
namespace fs = std::filesystem;

namespace {

int checks = 0;
int failures = 0;

void ok(bool held, const std::string &what) {
    checks += 1;
    if (!held) {
        failures += 1;
        std::printf("FAIL %s\n", what.c_str());
    }
}

void say(bool held, const char *what) {
    checks += 1;
    std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) failures += 1;
}

std::string slurp(const fs::path &path) {
    std::ifstream file(path, std::ios::binary);
    std::ostringstream all;
    all << file.rdbuf();
    return all.str();
}

const wire::Message *message_named(const std::string &name) {
    for (int at = 0; at < wire::message_count; at++) {
        if (name == wire::messages[at].name) return &wire::messages[at];
    }
    return nullptr;
}

void erase_key(Json::Value &object, std::size_t at) {
    object.keys.erase(object.keys.begin() + static_cast<long>(at));
    object.items.erase(object.items.begin() + static_cast<long>(at));
}

bool at_default(const Json::Value &value) {
    switch (value.kind) {
    case Json::Kind::Bool: return !value.boolean;
    case Json::Kind::Whole: return value.whole == 0;
    case Json::Kind::Real: return value.real >= 0 && value.real <= 0;
    case Json::Kind::Text: return value.text.empty();
    default: return false;
    }
}

// `value` without the scalars that carry no presence on the wire and sit at their default, where
// the contract allows the field to be absent (`OPTIONAL` in the table).
void plain(const std::string &name, Json::Value &value) {
    const wire::Message *msg = message_named(name);
    if (msg == nullptr || value.kind != Json::Kind::Object) return;
    for (int at = 0; at < msg->count; at++) {
        const wire::Field &field = msg->fields[at];
        for (std::size_t index = 0; index < value.keys.size(); index++) {
            if (value.keys[index] != field.name) continue;
            Json::Value &given = value.items[index];
            if ((field.flags & wire::MAP) != 0) break;
            if (field.kind == wire::Kind::Message) {
                if ((field.flags & wire::REPEATED) != 0) {
                    for (Json::Value &each : given.items) plain(field.ref, each);
                } else {
                    plain(field.ref, given);
                }
            } else if ((field.flags & wire::OPTIONAL) != 0 && (field.flags & wire::EXPLICIT) == 0 &&
                       (field.flags & wire::REPEATED) == 0 && at_default(given)) {
                erase_key(value, index);
            }
            break;
        }
    }
}

// A message built by hand, for the refusals. `varint` and `field` write one field each.
std::string varint(unsigned long long held) {
    std::string out;
    do {
        unsigned char byte = held & 0x7F;
        held >>= 7;
        if (held != 0) byte |= 0x80;
        out.push_back(static_cast<char>(byte));
    } while (held != 0);
    return out;
}

int number_of(const std::string &message, const char *field) {
    const wire::Message *msg = message_named("contract.v1." + message);
    for (int at = 0; msg != nullptr && at < msg->count; at++) {
        if (std::string(msg->fields[at].name) == field) return msg->fields[at].number;
    }
    return -1;
}

std::string with_varint(const std::string &message, const char *field, unsigned long long held) {
    return varint(static_cast<unsigned long long>(number_of(message, field)) << 3) + varint(held);
}

std::string with_text(const std::string &message, const char *field, const std::string &held) {
    return varint((static_cast<unsigned long long>(number_of(message, field)) << 3) | 2) +
           varint(held.size()) + held;
}

template <class F> std::string refusal(F run) {
    try {
        run();
    } catch (const Unsupported &) {
        return "unsupported";
    } catch (const contract::Refused &) {
        return "refused";
    }
    return "read";
}

} // namespace

int main(int count, char **args) {
    if (count < 3) {
        std::printf("usage: proto <contract-proto fixtures folder> <contract valid fixtures folder>\n");
        return 2;
    }
    const fs::path pb = args[1];
    const fs::path valid = args[2];

    std::vector<std::string> stems;
    for (const auto &entry : fs::directory_iterator(pb)) {
        if (entry.path().extension() == ".pb") stems.push_back(entry.path().stem().string());
    }
    std::sort(stems.begin(), stems.end());

    std::vector<std::string> compared;
    int unsupported = 0;
    for (const std::string &stem : stems) {
        const std::string type = stem.substr(0, stem.find('.'));
        // The core's step protocol carries a constant `"type"` tag the message has no field for; a
        // Xbox host reads those through the core, not through this reader.
        if (type == "CoreConfig" || type == "CoreOut") {
            unsupported += 1;
            continue;
        }
        const std::string name = "contract.v1." + type;
        const std::string want_text = slurp(valid / (stem + ".json"));
        if (want_text.empty()) {
            ok(false, stem + ": no JSON fixture beside it");
            continue;
        }
        Json::Value want = Json::parse(want_text);
        try {
            Json::Value got = wire::to_json(name, slurp(pb / (stem + ".pb")));
            plain(name, got);
            plain(name, want);
            if (Json::same(got, want)) {
                compared.push_back(stem);
            } else {
                ok(false, stem + ": the reader's tree is not the JSON fixture");
            }
        } catch (const Unsupported &) {
            unsupported += 1;
        } catch (const contract::Refused &why) {
            ok(false, stem + ": refused: " + why.what());
        }
    }
    say(failures == 0, "every fixture it carries reads back to the JSON it came from");
    std::printf("     %zu fixtures compared, %d not converted (a oneof, bytes, or a constant tag)\n",
                compared.size(), unsupported);
    say(compared.size() > 100, "more than a hundred fixtures are compared");

    // Every type a surface here reads must be in the compared set and never set aside.
    const char *const READ[] = {"Hello", "Nav", "Screen", "TitleDetail", "Season", "More", "Strings",
                                "ProfileLimits", "Account", "ProfileSettings", "AvatarSets", "Profile",
                                "Notifications", "Suggestions"};
    for (const char *type : READ) {
        const bool have = std::any_of(compared.begin(), compared.end(), [&](const std::string &stem) {
            return stem.substr(0, stem.find('.')) == type;
        });
        ok(have, std::string(type) + " is compared");
    }
    say(failures == 0, "and every type a surface here reads is in the compared set");

    // What the reader refuses, and what the wire leaves to it.
    say(refusal([] { wire::to_json("contract.v1.Screen", ""); }) == "refused",
        "a screen with no name is refused, not drawn half filled");
    say(refusal([] { wire::to_json("contract.v1.Screen", "\x0a"); }) == "refused",
        "bytes cut short are refused");
    say(refusal([] { wire::to_json("contract.v1.TitleKey", ""); }) == "refused",
        "a title key of no kind is refused");
    say(refusal([] { wire::to_json("contract.v1.TitleKey", with_varint("TitleKey", "kind", 1) + with_varint("TitleKey", "id", 2147483648ULL)); }) == "refused",
        "and one whose id is over 31 bits");
    say(wire::to_json("contract.v1.TitleKey", with_varint("TitleKey", "kind", 2) + with_varint("TitleKey", "id", 7)).text == "tv:7",
        "a title key reads as the text the surfaces use");
    say(refusal([] { wire::to_json("contract.v1.CalendarDay", with_varint("CalendarDay", "ymd", 20261345)); }) == "refused",
        "a day that is not one is refused");
    say(wire::to_json("contract.v1.CalendarDay", with_varint("CalendarDay", "ymd", 20261105)).text == "2026-11-05",
        "and a day reads as YYYY-MM-DD");
    say(refusal([] { wire::to_json("contract.v1.Tile", with_text("Tile", "name", "Dune")); }) == "refused",
        "a tile with no title is refused");
    {
        const Json::Value features = wire::to_json("contract.v1.Features", "");
        bool found = false;
        for (std::size_t at = 0; at < features.keys.size(); at++) {
            if (features.keys[at] == "accounts_required") found = features.items[at].boolean;
        }
        say(found, "an absent accounts_required reads as true, the reader's default");
    }
    {
        const Json::Value image = wire::to_json("contract.v1.Image", with_varint("Image", "role", 99) + with_text("Image", "url", "https://x.example/a.jpg"));
        bool empty = false;
        for (std::size_t at = 0; at < image.keys.size(); at++) {
            if (image.keys[at] == "role") empty = image.items[at].text.empty();
        }
        say(empty, "an enum number this build does not know reads as no word, not as another word");
    }
    say(refusal([] { wire::to_json("contract.v1.Nothing", ""); }) == "unsupported",
        "a message the schema does not have is unsupported");

    if (failures > 0) {
        std::printf("%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("%d of %d held\n", checks, checks);
    return 0;
}
