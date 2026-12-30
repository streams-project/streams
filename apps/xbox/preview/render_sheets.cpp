// Generates 1920x1080 Xbox preview PNGs and side-by-side Android TV vs Xbox comparison sheets
// into the evidence directory for visual verification of every screen.
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <string>
#include <vector>

#include "../scene/door_scene.h"
#include "../scene/gate_scene.h"
#include "../scene/parts.h"
#include "../scene/scene.h"
#include "mac_painter.h"

namespace {

using namespace streams::scene;

// Minimal flat JSON string-map parser for `strings/*.json` (avoids pulling Contract.hpp).
std::map<std::string, std::string> loadWords(const std::string &path) {
    std::ifstream in(path);
    std::string s((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    std::map<std::string, std::string> out;
    std::size_t i = 0;
    auto skipWs = [&]() {
        while (i < s.size() && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n')) ++i;
    };
    auto readStr = [&](std::string &dst) -> bool {
        skipWs();
        if (i >= s.size() || s[i] != '"') return false;
        ++i;
        dst.clear();
        while (i < s.size() && s[i] != '"') {
            if (s[i] == '\\' && i + 1 < s.size()) {
                ++i;
                if (s[i] == 'n') dst.push_back('\n');
                else if (s[i] == 't') dst.push_back('\t');
                else dst.push_back(s[i]);
            } else {
                dst.push_back(s[i]);
            }
            ++i;
        }
        if (i < s.size() && s[i] == '"') {
            ++i;
            return true;
        }
        return false;
    };
    skipWs();
    if (i < s.size() && s[i] == '{') ++i;
    while (i < s.size()) {
        skipWs();
        if (i >= s.size() || s[i] == '}') break;
        std::string k, v;
        if (!readStr(k)) break;
        skipWs();
        if (i < s.size() && s[i] == ':') ++i;
        if (!readStr(v)) break;
        out[k] = v;
        skipWs();
        if (i < s.size() && s[i] == ',') ++i;
    }
    return out;
}

void renderAndSheet(const Frame &frame, const std::string &out_dir, const std::string &ref_dir,
                    const std::string &slug, const std::string &ref_file,
                    const std::string &title) {
    std::string raw_png = out_dir + "/raw-" + slug + ".png";
    std::string sheet_png = out_dir + "/" + slug + "-sheet.png";
    if (!streams::preview::renderPng(frame, raw_png)) {
        std::cerr << "failed to render " << raw_png << "\n";
        std::exit(1);
    }
    std::string ref_path = ref_file.empty() ? std::string() : (ref_dir + "/" + ref_file);
    if (!streams::preview::composeSheet(ref_path, raw_png, sheet_png, title)) {
        std::cerr << "failed to compose sheet " << sheet_png << "\n";
        std::exit(1);
    }
    std::cout << "  wrote " << sheet_png << "\n";
}

} // namespace

int main(int argc, char **argv) {
    std::string words_path = argc > 1 ? argv[1] : "strings/en.json";
    std::string out_dir =
        argc > 2 ? argv[2]
                 : "/Users/ibrahim/code/platform/.notes/dec29-night/evidence/xbox-screens";
    std::string ref_dir =
        argc > 3 ? argv[3]
                 : "/Users/ibrahim/code/platform/.notes/streams-client-readiness/screenshots";

    std::filesystem::create_directories(out_dir);
    auto words = loadWords(words_path);
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Streams", "2026-12-30", false, 0};
    Frame frame;

    // 1. Door — Landing
    {
        std::vector<streams::door::Card> cards = {{"mv:1", "Vellin Compbel"}};
        std::vector<DoorCardVisual> visuals = {{
            "mv:1",
            "Vellin Compbel",
            "",
            "",
            "An invented story about Vellin Compbel that only exists for tests of this server.",
            "Action",
            1977,
            100,
            0,
            "12+",
            "teen",
        }};
        streams::door::Landing landing(cards);
        frame.reset();
        buildDoorLanding(frame, {&landing, &visuals, 0, 320, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "01-door-landing", "gtv-01-door.png",
                       "01 · Door — Landing");
    }

    // 2. Door — Sign In (Phone)
    {
        streams::door::SignIn si;
        si.setPhone(streams::door::PhoneState::Ready, "http://127.0.0.1:18080/activate", "XHQCGZHC");
        frame.reset();
        buildSignInScene(frame, {&si, {}, "http://127.0.0.1:18080/activate?code=XHQCGZHC"}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "02-door-signin-phone", "gtv-02-signin.png",
                       "02 · Door — Sign In (Phone)");
    }

    // 3. Door — Sign In (Remote + Keyboard)
    {
        streams::door::SignIn si;
        si.press(streams::remote::Word::Right);
        si.press(streams::remote::Word::Down);
        si.keys().hold("viewer@streams.local");
        frame.reset();
        buildSignInScene(frame, {&si, {}, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "02b-door-signin-remote", "",
                       "02b · Door — Sign In (Remote Keyboard)");
    }

    // 4. Profile Gate — Chooser
    {
        std::vector<streams::gate::Person> people = {
            {"p1", "Test", "", false, false, "en", true, ""},
            {"p2", "Kids", "", true, false, "en", false, ""},
        };
        streams::gate::FeatureItem feat;
        feat.key = "mv:1";
        feat.name = "Norric Orchcot";
        streams::gate::Gate gate(people, 5, 4, false);
        frame.reset();
        buildGateScene(frame, {&gate, &feat, "Crime"}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "03-gate-chooser", "gtv-03-profiles.png",
                       "03 · Profile Gate — Chooser");

        // Sub-states: Edit Menu & PIN panel & Add Profile
        gate.press(streams::remote::Word::Left);
        gate.press(streams::remote::Word::Ok);
        frame.reset();
        buildGateScene(frame, {&gate, nullptr, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "03b-gate-edit", "",
                       "03b · Profile Gate — Edit Profile");
    }

    return 0;
}
