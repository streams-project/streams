#include "help_scene.h"

#include "brand_shape.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <string>
#include <vector>

#include "parts.h"

namespace streams::scene {

namespace {

void drawReading(Frame &frame, const streams::help::Reading &reader, const Context &ctx) {
    using BK = streams::help::BlockKind;
    constexpr float x = static_cast<float>(paint::Corner::SUB_EDGE);
    constexpr float w = 1500.0f;
    float y = static_cast<float>(streams::help::ReadingTop) - static_cast<float>(reader.moved());
    const auto &doc = reader.document();

    if (y + 72.0f >= 0.0f && y <= paint::Ref::H) {
        frame.text(mirrorX({x, y, w, 68.0f}, ctx.rtl), doc.title, 56.0f, Weight::ExtraBold, kWhite,
                   2, Align::Start, VAlign::Top, true, ctx.rtl, Role::Heading);
    }
    y += 104.0f;

    for (const auto &sec : doc.sections) {
        if (!sec.title.empty()) {
            if (y + 48.0f >= 0.0f && y <= paint::Ref::H) {
                frame.text(mirrorX({x, y, w, 46.0f}, ctx.rtl), sec.title, 36.0f, Weight::Bold,
                           kWhite, 2, Align::Start, VAlign::Top, true, ctx.rtl, Role::Heading);
            }
            y += 72.0f;
        }
        for (const auto &block : sec.drawnBlocks()) {
            if (block.kind == BK::Heading) {
                if (!block.lines.empty()) {
                    std::string txt = block.lines[0].plainText();
                    if (y + 48.0f >= 0.0f && y <= paint::Ref::H) {
                        frame.text(mirrorX({x, y, w, 46.0f}, ctx.rtl), txt, 36.0f, Weight::Bold,
                                   kWhite, 2, Align::Start, VAlign::Top, true, ctx.rtl,
                                   Role::Heading);
                    }
                    y += 72.0f;
                }
            } else if (block.kind == BK::Paragraph || block.kind == BK::Note) {
                if (!block.lines.empty()) {
                    std::string txt = block.lines[0].plainText();
                    float tw = (block.kind == BK::Note) ? (w - 48.0f) : w;
                    int est_lines = std::clamp(
                        static_cast<int>(std::ceil(measureTextWidth(txt, 30.0f, Weight::Normal) /
                                                   std::max(1.0f, tw))),
                        1, 8);
                    float bh = static_cast<float>(est_lines * 44 + 8);
                    if (block.kind == BK::Note) {
                        float box_h = bh + 48.0f;
                        if (y + box_h >= 0.0f && y <= paint::Ref::H) {
                            Rect br = mirrorX({x, y, w, box_h}, ctx.rtl);
                            frame.fillRect(br, static_cast<float>(paint::Corner::field()),
                                           paint::Ink::white(10), Role::Card);
                            frame.text(mirrorX({x + 24.0f, y + 24.0f, tw, bh}, ctx.rtl), txt, 30.0f,
                                       Weight::Normal, paint::Ink::white(90), 8, Align::Start,
                                       VAlign::Top, true, ctx.rtl, Role::Body);
                        }
                        y += box_h + 28.0f;
                    } else {
                        if (y + bh >= 0.0f && y <= paint::Ref::H) {
                            frame.text(mirrorX({x, y, w, bh}, ctx.rtl), txt, 30.0f, Weight::Normal,
                                       paint::Ink::white(90), 8, Align::Start, VAlign::Top, true,
                                       ctx.rtl, Role::Body);
                        }
                        y += bh + 28.0f;
                    }
                }
            } else if (block.kind == BK::Steps || block.kind == BK::List) {
                for (int li = 0; li < static_cast<int>(block.lines.size()); ++li) {
                    std::string txt = block.lines[static_cast<std::size_t>(li)].plainText();
                    int est_lines = std::clamp(
                        static_cast<int>(std::ceil(measureTextWidth(txt, 30.0f, Weight::Normal) /
                                                   (w - 52.0f))),
                        1, 6);
                    float lh = static_cast<float>(est_lines * 44 + 4);
                    if (y + lh >= 0.0f && y <= paint::Ref::H) {
                        if (block.kind == BK::Steps) {
                            Span n = frame.internInt(li + 1);
                            Span mark = frame.internJoin(frame.view(n), ".");
                            frame.textSpan(mirrorX({x, y, 52.0f, 44.0f}, ctx.rtl), mark, 30.0f,
                                           Weight::Bold, kWhite, 1, Align::Start, VAlign::Top,
                                           false, ctx.rtl);
                        } else {
                            frame.text(mirrorX({x, y, 52.0f, 44.0f}, ctx.rtl), "\xE2\x80\xA2",
                                       30.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top,
                                       false, ctx.rtl);
                        }
                        frame.text(mirrorX({x + 52.0f, y, w - 52.0f, lh}, ctx.rtl), txt, 30.0f,
                                   Weight::Normal, paint::Ink::white(90), 6, Align::Start,
                                   VAlign::Top, true, ctx.rtl, Role::Body);
                    }
                    y += lh + 12.0f;
                }
                y += 16.0f;
            }
        }
    }
}

void drawHelpCentre(Frame &frame, const streams::help::HelpCentre &centre, const Context &ctx) {
    namespace S = paint::Settings;
    if (centre.reading()) {
        drawReading(frame, centre.reader(), ctx);
        return;
    }

    drawPageHead(frame, word(ctx, "help.centre"), word(ctx, "help.intro"), ctx.rtl);
    if (!centre.loaded()) {
        if (centre.asked()) {
            frame.text({200.0f, 480.0f, 1520.0f, 100.0f}, word(ctx, "help.off"), 32.0f,
                       Weight::Normal, paint::Ink::MUTED, 2, Align::Center, VAlign::Center, true,
                       ctx.rtl, Role::Body);
        }
        return;
    }

    streams::help::Words empty_words;
    const auto &words_ref = ctx.words ? *ctx.words : empty_words;
    auto topic_labels = centre.topicLabels(words_ref);
    std::vector<MenuItem> t_items;
    t_items.reserve(topic_labels.size());
    for (const auto &lbl : topic_labels) t_items.push_back({lbl, IconId::None});

    drawMenu(frame, static_cast<float>(S::RAIL_X), static_cast<float>(S::FIRST_LINE),
             static_cast<float>(S::RAIL_WIDE), t_items.data(), t_items.size(),
             centre.inRight() ? -1 : centre.topic(), centre.topic(), ctx.rtl);

    auto entries = centre.entries(words_ref);
    int active_idx = centre.activeEntryIndex(words_ref);
    int scroll = centre.scrolledLines(words_ref);
    constexpr float pane_h = static_cast<float>(streams::help::CentreViewport);

    frame.pushClip(mirrorX({static_cast<float>(S::PANE_X), static_cast<float>(S::FIRST_LINE),
                            1100.0f, pane_h},
                           ctx.rtl),
                   0.0f);

    float y = static_cast<float>(S::FIRST_LINE) - static_cast<float>(scroll * S::ROW_STEP);
    for (int i = 0; i < static_cast<int>(entries.size()); ++i) {
        if (y + S::ROW_HIGH >= S::FIRST_LINE && y <= S::FIRST_LINE + pane_h) {
            const auto &e = entries[static_cast<std::size_t>(i)];
            bool on = centre.inRight() && (i == active_idx);
            Rect pill = mirrorX({static_cast<float>(S::PANE_X), y,
                                 static_cast<float>(S::PANE_WIDE),
                                 static_cast<float>(S::ROW_HIGH)},
                                ctx.rtl);
            if (on) {
                frame.fillRect(pill, S::ROW_HIGH * 0.5f, kWhite, Role::MenuItem, i, true);
            }
            std::uint32_t fg = on ? paint::Ink::BACK : (e.focusable() ? kWhite : paint::Ink::MUTED);
            Weight wt = e.focusable() ? (on ? Weight::Bold : Weight::Normal) : Weight::Bold;
            frame.text(mirrorX({static_cast<float>(S::PANE_X + 32), y,
                                static_cast<float>(S::PANE_WIDE - 64),
                                static_cast<float>(S::ROW_HIGH)},
                               ctx.rtl),
                       e.word, 30.0f, wt, fg, 1, Align::Start, VAlign::Center, true, ctx.rtl,
                       on ? Role::None : (e.focusable() ? Role::MenuItem : Role::Heading), i);
        }
        y += static_cast<float>(S::ROW_STEP);
    }

    frame.popClip();
}

} // namespace

void buildHelpScene(Frame &frame, const HelpSceneView &view, const Context &ctx) {
    namespace H = paint::Help;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.help == nullptr) return;

    const auto &gh = *view.help;
    if (gh.inCentre()) {
        drawHelpCentre(frame, gh.centre(), ctx);
        return;
    }

    // 1. Heading `menu.help` at `(SUB_EDGE, 60)` (`GetHelp.kt:161`).
    frame.text(mirrorX({static_cast<float>(paint::Corner::SUB_EDGE),
                        static_cast<float>(H::HEADING_Y), 1000.0f, 56.0f},
                       ctx.rtl),
               word(ctx, "menu.help"), 44.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top,
               true, ctx.rtl, Role::Heading);

    // 2. Left rail menu at `(94, 136, 560)` (`GetHelp.kt:162-167`).
    auto lines = gh.lines();
    std::string_view brand = ctx.brand.empty() ? streams::paint::brand::name : ctx.brand;
    std::array<Span, 12> label_spans{};
    std::array<MenuItem, 12> items{};
    std::size_t n = std::min(lines.size(), items.size());
    for (std::size_t i = 0; i < n; ++i) {
        std::string_view raw = word(ctx, streams::help::GetHelp::lineKey(lines[i]));
        label_spans[i] = frame.internFill(raw, "{brand}", brand);
        items[i] = {frame.view(label_spans[i]), IconId::None};
    }

    int focus = gh.asking() ? -1 : gh.at();
    int kept = gh.asking() ? gh.at() : -1;
    drawMenu(frame, static_cast<float>(H::RAIL_X), static_cast<float>(H::RAIL_Y),
             static_cast<float>(H::RAIL_WIDE), items.data(), n, focus, kept, ctx.rtl);

    // 3. Right pane at `(720, 136, 1040)` (`GetHelp.kt:168-223`).
    streams::help::Words empty_words;
    const auto &words_ref = ctx.words ? *ctx.words : empty_words;
    auto facts = gh.facts(words_ref);
    float y = static_cast<float>(H::PANE_Y);
    if (!facts.empty()) {
        for (int i = 0; i < static_cast<int>(facts.size()); ++i) {
            const auto &f = facts[static_cast<std::size_t>(i)];
            frame.text(mirrorX({static_cast<float>(H::PANE_X), y, static_cast<float>(H::PANE_WIDE),
                                40.0f},
                               ctx.rtl),
                       f.head, 30.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top, true,
                       ctx.rtl, Role::Heading, i);
            frame.text(mirrorX({static_cast<float>(H::PANE_X),
                                y + static_cast<float>(H::FACT_HEAD_TO_VALUE),
                                static_cast<float>(H::PANE_WIDE), 38.0f},
                               ctx.rtl),
                       f.value, 28.0f, Weight::Normal, paint::Ink::MUTED, 1, Align::Start,
                       VAlign::Top, true, ctx.rtl, Role::Body, i);
            y += static_cast<float>(H::FACT_STEP);
        }
    } else {
        std::string hint = gh.hint(words_ref);
        if (!hint.empty()) {
            Span hs = frame.internFill(hint, "{brand}", brand);
            frame.textSpan(mirrorX({static_cast<float>(H::PANE_X), y, 900.0f, 120.0f}, ctx.rtl), hs,
                           30.0f, Weight::Normal, paint::Ink::white(85), 3, Align::Start,
                           VAlign::Top, true, ctx.rtl, Role::Body);
            y += 100.0f;
        }
        if (gh.asking()) {
            std::string ask = gh.signOutAsk(words_ref);
            if (!ask.empty()) {
                frame.text(mirrorX({static_cast<float>(H::PANE_X), y + 20.0f, 900.0f, 52.0f},
                                   ctx.rtl),
                           ask, 34.0f, Weight::Bold, kWhite, 2, Align::Start, VAlign::Top, true,
                           ctx.rtl, Role::Heading);
                y += 84.0f;
            }
            float w0 = drawPill(frame, static_cast<float>(H::PANE_X), y + 20.0f,
                                word(ctx, "menu.sign_out"), gh.answer() == 0, IconId::None, ctx.rtl,
                                Role::Button, 0);
            drawPill(frame, static_cast<float>(H::PANE_X) + w0 + 20.0f, y + 20.0f,
                     word(ctx, "common.cancel"), gh.answer() == 1, IconId::None, ctx.rtl,
                     Role::Button, 1);
        }
    }
}

} // namespace streams::scene
