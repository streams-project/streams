// Waiting, Empty, Problem, and Lost scenes matching Android TV one-to-one.
#include "status_scene.h"

#include <algorithm>
#include <cmath>

#include "../surfaces/remote/paint.h"
#include "parts.h"

namespace streams::scene {
namespace {

constexpr float kCanvasW = static_cast<float>(paint::Ref::W);
constexpr float kCanvasH = static_cast<float>(paint::Ref::H);

float estimateLines(std::string_view text, float font_size, Weight weight, float max_w,
                    int max_lines) {
    if (text.empty()) {
        return 0.0f;
    }
    const float w = measureTextWidth(text, font_size, weight);
    const int lines = std::clamp(static_cast<int>(std::ceil(w / std::max(1.0f, max_w))), 1,
                                 std::max(1, max_lines));
    return static_cast<float>(lines);
}

std::string_view lookupWord(const streams::help::Words *words, std::string_view key) {
    if (words == nullptr) {
        return {};
    }
    auto it = words->find(std::string(key));
    if (it == words->end()) {
        return {};
    }
    return it->second;
}

} // namespace

void buildWaitingScene(Frame &frame, const streams::place::Feed &feed, const Context &ctx) {
    frame.reset();
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    // `WaitingView.java:46-50`: only draw the bar when tabs exist; focus = -1 lights the
    // destination tab without focusing any control.
    if (!feed.tabs.empty()) {
        drawTopBar(frame, feed, -1, ctx);
    }
}

void buildEmptyScene(Frame &frame, const streams::place::Feed *feed, int bar_focus,
                     std::string_view message, const Context &ctx) {
    frame.reset();
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (feed != nullptr && !feed->tabs.empty()) {
        drawTopBar(frame, *feed, bar_focus, ctx);
    }
    if (!message.empty()) {
        // `BrowseView.java:114-117`: 32px Normal Ink::MUTED centred in 1920x1080.
        constexpr float kFont = 32.0f;
        constexpr float kLineH = 42.0f;
        constexpr float kWidth = 1520.0f;
        constexpr float kX = (kCanvasW - kWidth) * 0.5f;
        const float lines = estimateLines(message, kFont, Weight::Normal, kWidth, 3);
        const float box_h = lines * kLineH;
        const float y = (kCanvasH - box_h) * 0.5f;
        frame.text({kX, y, kWidth, box_h}, message, kFont, Weight::Normal, paint::Ink::MUTED, 3,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Body);
    }
}

void buildProblemScene(Frame &frame, std::string_view heading, std::string_view line,
                       std::string_view button, const Context &ctx) {
    frame.reset();
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);

    // `Problem.kt:64-88`: centred column width 1000, 52px Bold heading, 20px gap, 32px Muted
    // line, and optional 44px gap + focused Pill when `button` is non-empty.
    constexpr float kColW = 1000.0f;
    constexpr float kColX = (kCanvasW - kColW) * 0.5f;
    constexpr float kHeadFont = 52.0f;
    constexpr float kHeadLineH = 64.0f;
    constexpr float kLineFont = 32.0f;
    constexpr float kLineH = 42.0f;
    constexpr float kHeadGap = 20.0f;
    constexpr float kBtnGap = 44.0f;

    const float head_lines = estimateLines(heading, kHeadFont, Weight::Bold, kColW, 2);
    const float head_h = head_lines > 0.0f ? head_lines * kHeadLineH : 0.0f;
    const float body_lines = estimateLines(line, kLineFont, Weight::Normal, kColW, 3);
    const float body_h = body_lines > 0.0f ? body_lines * kLineH : 0.0f;
    const bool has_btn = !button.empty();

    float total_h = head_h;
    if (body_h > 0.0f) {
        if (total_h > 0.0f) total_h += kHeadGap;
        total_h += body_h;
    }
    if (has_btn) {
        if (total_h > 0.0f) total_h += kBtnGap;
        total_h += kPillHeight;
    }

    float y = (kCanvasH - total_h) * 0.5f;
    if (head_h > 0.0f) {
        frame.text({kColX, y, kColW, head_h}, heading, kHeadFont, Weight::Bold, kWhite, 2,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Heading);
        y += head_h + kHeadGap;
    }
    if (body_h > 0.0f) {
        frame.text({kColX, y, kColW, body_h}, line, kLineFont, Weight::Normal, paint::Ink::MUTED, 3,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Body);
        y += body_h;
    }
    if (has_btn) {
        if (head_h > 0.0f || body_h > 0.0f) {
            y += kBtnGap;
        }
        const float pill_w = measurePillWidth(button);
        const float pill_x = (kCanvasW - pill_w) * 0.5f;
        drawPill(frame, pill_x, y, button, true, IconId::None, ctx.rtl, Role::Pill, 0);
    }
}

void buildProblemScene(Frame &frame, const streams::help::Problem &problem,
                       const streams::help::Words &words, const Context &ctx) {
    const std::string heading = problem.heading(words);
    const std::string line = problem.line(words);
    const std::string button = problem.button(words);
    buildProblemScene(frame, heading, line, button, ctx);
}

void buildLostScene(Frame &frame, std::string_view trouble, std::string_view server,
                    std::string_view again, const Context &ctx) {
    frame.reset();
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);

    // `Lost.kt:99-141`: centred column width 1100:
    //   - optional `trouble` (44px Bold White)
    //   - 24px gap + `server` (32px Normal white(75), ALWAYS drawn)
    //   - 56px gap + white capsule retry button (padX 56, padY 20, 32px Bold Back, ALWAYS drawn)
    constexpr float kColW = 1100.0f;
    constexpr float kColX = (kCanvasW - kColW) * 0.5f;
    constexpr float kTroubleFont = 44.0f;
    constexpr float kTroubleLineH = 54.0f;
    constexpr float kServerFont = 32.0f;
    constexpr float kServerLineH = 42.0f;
    constexpr float kServerGap = 24.0f;
    constexpr float kBtnGap = 56.0f;
    constexpr float kBtnPadX = 56.0f;
    constexpr float kBtnPadY = 20.0f;
    constexpr float kBtnFont = 32.0f;
    constexpr float kBtnH = kBtnPadY * 2.0f + 40.0f; // 80px capsule

    const float trouble_lines = estimateLines(trouble, kTroubleFont, Weight::Bold, kColW, 2);
    const float trouble_h = trouble_lines > 0.0f ? trouble_lines * kTroubleLineH : 0.0f;
    const float server_lines =
        server.empty() ? 1.0f : estimateLines(server, kServerFont, Weight::Normal, kColW, 2);
    const float server_h = server_lines * kServerLineH;

    const float total_h =
        (trouble_h > 0.0f ? trouble_h + kServerGap : 0.0f) + server_h + kBtnGap + kBtnH;
    float y = (kCanvasH - total_h) * 0.5f;

    if (trouble_h > 0.0f) {
        frame.text({kColX, y, kColW, trouble_h}, trouble, kTroubleFont, Weight::Bold, kWhite, 2,
                   Align::Center, VAlign::Center, true, ctx.rtl, Role::Heading);
        y += trouble_h + kServerGap;
    }

    // The server address is always emitted (`Lost.kt:112-119`), even when no words arrived.
    frame.text({kColX, y, kColW, server_h}, server, kServerFont, Weight::Normal,
               paint::Ink::white(75), 2, Align::Center, VAlign::Center, true, ctx.rtl, Role::Body);
    y += server_h + kBtnGap;

    // White capsule retry control (`Lost.kt:120-137`): stays on screen even if `again` is empty.
    const float text_w = again.empty() ? 0.0f : measureTextWidth(again, kBtnFont, Weight::Bold);
    const float btn_w = std::max(140.0f, text_w + kBtnPadX * 2.0f + 12.0f);
    const float btn_x = (kCanvasW - btn_w) * 0.5f;
    const Rect btn_r{btn_x, y, btn_w, kBtnH};
    frame.fillRect(btn_r, kBtnH * 0.5f, kWhite, Role::Pill, 0, true);
    if (!again.empty()) {
        frame.text({btn_x + kBtnPadX * 0.5f, y, btn_w - kBtnPadX, kBtnH}, again, kBtnFont,
                   Weight::Bold, paint::Ink::BACK, 1, Align::Center, VAlign::Center, false, ctx.rtl,
                   Role::None);
    }
}

void buildLostScene(Frame &frame, std::string_view server, const streams::help::Words &words,
                    const streams::help::Words *offline_words, const Context &ctx) {
    // `Lost.kt:81-82`: `words["error.no_server"] ?: offlineWords["error.no_server"]`,
    // `words["say.try_again"] ?: offlineWords["problem.retry"]`.
    std::string_view trouble = lookupWord(&words, "error.no_server");
    if (trouble.empty()) {
        trouble = lookupWord(offline_words, "error.no_server");
    }
    std::string_view again = lookupWord(&words, "say.try_again");
    if (again.empty()) {
        again = lookupWord(offline_words, "problem.retry");
    }
    buildLostScene(frame, trouble, server, again, ctx);
}

} // namespace streams::scene
