// Smoke test for the macOS CoreGraphics/CoreText preview painter and side-by-side sheet composer.
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <map>
#include <string>
#include <vector>

#include "../scene/parts.h"
#include "../scene/scene.h"
#include "brand_shape.h"
#include "mac_painter.h"

namespace {

bool checkPngDimensions(const std::string &path, std::uint32_t expected_w,
                        std::uint32_t expected_h) {
    std::ifstream in(path, std::ios::binary);
    if (!in) return false;
    unsigned char hdr[24] = {};
    in.read(reinterpret_cast<char *>(hdr), 24);
    if (in.gcount() != 24) return false;
    // PNG magic bytes.
    static constexpr unsigned char kMagic[8] = {0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'};
    for (int i = 0; i < 8; ++i) {
        if (hdr[i] != kMagic[i]) return false;
    }
    auto be32 = [](const unsigned char *p) {
        return (static_cast<std::uint32_t>(p[0]) << 24) |
               (static_cast<std::uint32_t>(p[1]) << 16) |
               (static_cast<std::uint32_t>(p[2]) << 8) | static_cast<std::uint32_t>(p[3]);
    };
    std::uint32_t w = be32(hdr + 16);
    std::uint32_t h = be32(hdr + 20);
    return w == expected_w && h == expected_h;
}

} // namespace

int main(int argc, char **argv) {
    std::string out_dir = argc > 1 ? argv[1] : "/tmp/streams-xbox-check";
    std::string png_path = out_dir + "/preview_smoke.png";
    std::string sheet_path = out_dir + "/preview_sheet_smoke.png";

    using namespace streams::scene;
    namespace paint = streams::paint;

    std::map<std::string, std::string> words = {{"badge.new", "New"}, {"badge.ranked", "Top {rank}"}};
    Context ctx{&words, "http://127.0.0.1:8080", "en", streams::paint::brand::name, "", false, 0};

    streams::place::Feed feed;
    feed.has_who = true;
    feed.who.name = "Alex";
    feed.has_bell = true;
    feed.unread = 2;
    feed.active = 0;
    feed.tabs = {{"Home", "home"}, {"Series", "series"}, {"Films", "films"}};

    Frame frame;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    drawTopBar(frame, feed, 0, ctx);
    drawPageHead(frame, "Preview Smoke", "CoreGraphics + CoreText scene renderer", false);
    drawPill(frame, 130.0f, 240.0f, "Play", true, IconId::Play, false);
    drawPill(frame, 360.0f, 240.0f, "More Info", false, IconId::None, false);
    drawAgeTicket(frame, 130.0f, 360.0f, "12+", "teen", 20.0f, false);
    streams::keys::Keys keys("test");
    drawKeyboard(frame, 130.0f, 430.0f, keys, "Cancel", "Done", true, false);

    assert(streams::preview::renderPng(frame, png_path));
    assert(checkPngDimensions(png_path, 1920, 1080));
    std::cout << "  rendered 1920x1080 PNG ok: " << png_path << "\n";

    assert(streams::preview::composeSheet(png_path, png_path, sheet_path, "Smoke Sheet"));
    assert(checkPngDimensions(sheet_path, 1916, 616));
    std::cout << "  composed 1916x616 comparison sheet ok: " << sheet_path << "\n";

    // Also render TopBar controller Y-hint on vs off (remote) proof pictures.
    auto renderHintProof = [&](bool controller_on, const std::string &path) {
        Context hctx = ctx;
        hctx.show_controller_hints = controller_on;
        Frame hf;
        hf.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
        drawTopBar(hf, feed, 0, hctx);
        hf.text({130.0f, 200.0f, 1400.0f, 54.0f},
                controller_on ? "Controller Input Active" : "Media Remote Input Active", 44.0f,
                Weight::Bold, kWhite, 1, Align::Start, VAlign::Center, false, false, Role::Heading);
        hf.text({130.0f, 268.0f, 1400.0f, 40.0f},
                controller_on ? "Y button hint appears beside Search (icon only)"
                              : "No controller hint shown on remote input",
                30.0f, Weight::Normal, paint::Ink::MUTED, 1, Align::Start, VAlign::Center, false,
                false, Role::Body);
        assert(streams::preview::renderPng(hf, path));
        assert(checkPngDimensions(path, 1920, 1080));
    };
    renderHintProof(true, out_dir + "/y-hint-controller.png");
    renderHintProof(false, out_dir + "/y-hint-remote.png");
    std::cout << "  rendered Y-hint controller/remote proof PNGs ok\n";
    std::cout << "preview_smoke passed\n";
    return 0;
}
