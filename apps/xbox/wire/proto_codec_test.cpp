// Tests the schema-table-driven protobuf codec (`proto_codec.cpp`) and `CoreWireBridge` against
// both the `.pb` fixtures Rust writes and the real `libbridge_c.a` native core static library.
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <memory>
#include <sstream>
#include <string>

#include "../app/app.h"
#include "../app/core_wire_bridge.h"
#include "proto_codec.h"

namespace {

using namespace streams::wire;
using namespace streams::app;
namespace fs = std::filesystem;

int g_checks = 0;
int g_failures = 0;

void ok(bool held, const char *what) {
    g_checks += 1;
    std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) g_failures += 1;
}

std::string slurp(const fs::path &p) {
    std::ifstream f(p, std::ios::binary);
    std::ostringstream ss;
    ss << f.rdbuf();
    return ss.str();
}

} // namespace

int main(int argc, char **argv) {
    if (argc < 2) {
        std::printf("usage: proto_codec_test <contract-proto fixtures folder>\n");
        return 2;
    }
    const fs::path pb_dir(argv[1]);

    // 1. Decode every CoreConfig, CoreIn, CoreOut, Command, and DriverCommand/Event `.pb` fixture.
    int decoded_oneof_fixtures = 0;
    for (const auto &entry : fs::directory_iterator(pb_dir)) {
        if (entry.path().extension() != ".pb") continue;
        const std::string stem = entry.path().stem().string();
        const std::string type = stem.substr(0, stem.find('.'));
        if (type == "CoreConfig" || type == "CoreIn" || type == "CoreOut" || type == "Command" ||
            type == "DriverCommand" || type == "DriverEvent") {
            const std::string raw = slurp(entry.path());
            try {
                Node n = decode("contract.v1." + type, raw);
                (void)n;
                decoded_oneof_fixtures += 1;
            } catch (const std::exception &e) {
                std::printf("FAIL decode %s: %s\n", stem.c_str(), e.what());
                g_failures += 1;
            }
        }
    }
    ok(decoded_oneof_fixtures >= 20, "decodes all Core/Command/Driver protobuf fixtures");

    // 2. Round-trip encode/decode of binary bytes + oneof arms + map + TitleKey + ContractDate.
    {
        Node ev = Node::makeMessage();
        ev.put("id", Node::makeText("req-9"));
        Node hd = Node::makeMessage();
        hd.put("status", Node::makeVarint(200));
        hd.put("headers", Node::makeMap({{"etag", "\"abc\""}}));
        std::string bin("\x00\x01\xff\x7f\x80", 5);
        hd.put("body", Node::makeBytes(bin));
        ev.put("http_done", std::move(hd));

        Node cin = Node::makeMessage();
        cin.put("contract", Node::makeText("2026-11-05"));
        cin.put("now_ms", Node::makeVarint(1700000000123ULL));
        cin.put("mono_ms", Node::makeVarint(4567ULL));
        Node arr = Node::makeArray();
        arr.items.push_back(std::move(ev));
        cin.put("events", std::move(arr));

        const std::string encoded = encode("contract.v1.CoreIn", cin);
        const Node back = decode("contract.v1.CoreIn", encoded);
        ok(back.str("contract") == "2026-11-05", "ContractDate round-trips via schema table");
        ok(back.u64("now_ms") == 1700000000123ULL && back.u64("mono_ms") == 4567ULL,
           "CoreIn timestamps round-trip");
        const Node *evs = back.find("events");
        ok(evs != nullptr && evs->items.size() == 1, "CoreIn events array round-trips");
        const Node *back_hd = evs ? evs->items[0].find("http_done") : nullptr;
        ok(back_hd != nullptr && back_hd->u64("status") == 200 && back_hd->str("body") == bin,
           "Event.HttpDone binary bytes preserve embedded NUL and high bytes");
        auto hdrs = back_hd ? back_hd->strMap("headers") : std::map<std::string, std::string>{};
        ok(hdrs["etag"] == "\"abc\"", "Event.HttpDone map field round-trips");
    }

    // 3. Round-trip REST write encoders through CoreWireBridge.
    {
        CoreWireBridge b;
        const std::string nr = b.encodeNotificationRead("n-42");
        ok(decode("contract.v1.NotificationRead", nr).str("up_to") == "n-42",
           "NotificationRead encodes via schema table");
        const std::string pc = b.encodeProfileCreate("Sam", true);
        const Node pcn = decode("contract.v1.ProfileCreate", pc);
        ok(pcn.str("name") == "Sam" && pcn.flag("kids"), "ProfileCreate encodes via schema table");
        const std::string ps = b.encodePinSet(std::string("1234"));
        ok(decode("contract.v1.PinSet", ps).str("pin") == "1234", "PinSet encodes via schema table");
        const std::string rp =
            b.encodeReport("viewer_audio", "xbox 0.1.0", std::string("title=tv:20 at_ms=45000"));
        const Node rpn = decode("contract.v1.Report", rp);
        ok(rpn.str("code") == "viewer_audio" && rpn.str("build") == "xbox 0.1.0" &&
               rpn.str("detail") == "title=tv:20 at_ms=45000",
           "Report encodes via schema table");
    }

    // 4. Drive the REAL native Rust core (`libbridge_c.a`) through `App` + `CoreWireBridge`!
    {
        App app(std::make_unique<CoreWireBridge>());
        AppConfig cfg;
        cfg.server = "http://127.0.0.1:18499";
        cfg.version = "1.0.0"; // meets Hello.basic.pb client_min (tv >= 1.0.0)
        cfg.seed = "0123456789abcdef0123456789abcdef";
        cfg.brand_name = "Sample Video";

        std::int64_t now_ms = 1700000000000LL;
        std::int64_t mono_ms = 1000;
        ok(app.start(cfg, now_ms, mono_ms), "App starts and opens the real native Rust core");

        // Answer any initial secret/store effects emitted by the real core, and verify it asks
        // for `/v1/hello`.
        bool saw_hello_req = false;
        const std::string hello_pb = slurp(pb_dir / "Hello.basic.pb");
        const std::string strings_pb = slurp(pb_dir / "Strings.en.pb");
        ok(!hello_pb.empty() && !strings_pb.empty(), "real Hello.basic.pb and Strings.en.pb loaded");

        for (int round = 0; round < 8; ++round) {
            auto secrets = app.outbox().secret;
            auto stores = app.outbox().store;
            auto https = app.outbox().http;
            app.clearOutbox();
            if (secrets.empty() && stores.empty() && https.empty()) break;

            for (const auto &s : secrets) {
                mono_ms += 5;
                app.onSecretDone(s.id, std::nullopt, false, now_ms + mono_ms, mono_ms);
            }
            for (const auto &st : stores) {
                mono_ms += 5;
                app.onStoreDone(st.id, std::nullopt, {}, false, now_ms + mono_ms, mono_ms);
            }
            for (const auto &h : https) {
                mono_ms += 10;
                if (h.path == "/v1/hello") {
                    saw_hello_req = true;
                    app.onHttpDone(h.id, 200, {}, hello_pb, now_ms + mono_ms, mono_ms);
                } else if (h.path.rfind("/v1/strings/", 0) == 0) {
                    app.onHttpDone(h.id, 200, {}, strings_pb, now_ms + mono_ms, mono_ms);
                } else {
                    app.onHttpDone(h.id, 404, {}, "", now_ms + mono_ms, mono_ms);
                }
            }
        }

        ok(saw_hello_req, "real Rust core requested GET /v1/hello on startup");
        ok(app.brand() == "Sample Video", "App read brand name from real protobuf Hello");
        ok(!app.words().empty(), "App loaded interface words from real protobuf Strings.en.pb");
        ok(app.activeScreen() == ActiveScreen::DoorLanding,
           "real Rust core transitioned App from Waiting to DoorLanding");

        const auto &frame = app.render(now_ms + mono_ms, mono_ms);
        ok(!frame.commands().empty() && streams::scene::clipsAndOpacityBalanced(frame),
           "DoorLanding built from real Rust core renders cleanly");
    }

    if (g_failures > 0) {
        std::printf("%d of %d failed\n", g_failures, g_checks);
        return 1;
    }
    std::printf("%d of %d held\n", g_checks, g_checks);
    return 0;
}
