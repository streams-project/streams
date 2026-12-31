#include "settings_scene.h"

#include <algorithm>
#include <array>
#include <string>
#include <vector>

#include "parts.h"

namespace streams::scene {

void buildSettingsScene(Frame &frame, const SettingsSceneView &view, const Context &ctx) {
    namespace S = paint::Settings;
    using Section = streams::settings::Section;
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.settings == nullptr) return;

    const auto &st = *view.settings;
    streams::settings::Words empty_words;
    const auto &words_ref = ctx.words ? *ctx.words : empty_words;

    // 1. Full-screen 4-column LanguagePicker sub-view (`Settings.kt:132-154`).
    if (st.pickingLanguage()) {
        std::string_view heading_key =
            (st.languageTarget() == streams::settings::Settings::LangTarget::Audio)
                ? "settings.audio_language"
                : "settings.subtitle_language";
        drawPageHead(frame, word(ctx, heading_key), word(ctx, "profile.language.help"), ctx.rtl);
        const auto &picker = st.languagePicker();
        std::vector<std::string_view> labels;
        labels.reserve(picker.options().size());
        for (const auto &opt : picker.options()) labels.push_back(opt.name);
        drawTickGrid(frame, labels, picker.ticked(), picker.onCancel() ? -1 : picker.at(), ctx.rtl);
        drawLowPill(frame, 900.0f, word(ctx, "common.cancel"), picker.onCancel(), ctx.rtl,
                    picker.cancelAt());
        return;
    }

    // 2. Step-up password confirmation (`settings.confirm_identity`).
    if (st.askingStepUp()) {
        drawPageHead(frame, word(ctx, "settings.title"), word(ctx, st.stepUpPromptKey()), ctx.rtl);
        drawKeyboard(frame, static_cast<float>(paint::Corner::SUB_EDGE), 302.0f, st.stepUpKeys(),
                     word(ctx, "common.cancel"), word(ctx, "common.next"), true, ctx.rtl);
        Rect field_r = mirrorX({960.0f, 340.0f, 800.0f, 76.0f}, ctx.rtl);
        frame.strokeRect(field_r, static_cast<float>(paint::Corner::field()), paint::Ink::white(50),
                         2.0f, Role::Card);
        std::size_t cp = 0;
        for (unsigned char c : st.stepUpKeys().text()) {
            if ((c & 0xC0) != 0x80) ++cp;
        }
        cp = std::min<std::size_t>(cp, 64);
        std::array<char, 64 * 3> dots{};
        for (std::size_t i = 0; i < cp; ++i) {
            dots[i * 3 + 0] = '\xE2';
            dots[i * 3 + 1] = '\x80';
            dots[i * 3 + 2] = '\xA2';
        }
        if (cp > 0) {
            frame.text({field_r.x + 26.0f, field_r.y, field_r.w - 52.0f, field_r.h},
                       std::string_view(dots.data(), cp * 3), 32.0f, Weight::Normal, kWhite, 1,
                       Align::Start, VAlign::Center, true, false, Role::Body);
        }
        return;
    }

    // 3. Standard 7-section layout (`Settings.kt:300-354`).
    std::string_view ref_key = st.refusedKey();
    std::string_view intro =
        !ref_key.empty() ? word(ctx, ref_key) : word(ctx, "settings.intro");
    drawPageHead(frame, word(ctx, "settings.title"), intro, ctx.rtl);

    static constexpr Section kSections[streams::settings::SectionCount] = {
        Section::Playback, Section::Languages, Section::Subtitles, Section::History,
        Section::Devices,  Section::Account,   Section::About,
    };
    std::array<MenuItem, streams::settings::SectionCount> rail_items{};
    for (int i = 0; i < streams::settings::SectionCount; ++i) {
        rail_items[static_cast<std::size_t>(i)] = {
            word(ctx, streams::settings::sectionKey(kSections[i])), IconId::None};
    }

    int rail_focus = (st.inRight() || st.confirming()) ? -1 : st.sectionIndex();
    float max_rail_label = 0.0f;
    for (const auto &item : rail_items) {
        max_rail_label =
            std::max(max_rail_label, measureTextWidth(item.label, 30.0f, Weight::Bold));
    }
    float rail_w = std::clamp(
        std::max(static_cast<float>(S::RAIL_WIDE), max_rail_label + 72.0f),
        static_cast<float>(S::RAIL_WIDE), static_cast<float>(S::PANE_X - S::RAIL_X - 40));
    drawMenu(frame, static_cast<float>(S::RAIL_X), static_cast<float>(S::FIRST_LINE), rail_w,
             rail_items.data(), rail_items.size(), rail_focus, st.sectionIndex(), ctx.rtl);

    // Right pane clipped to `(700, 262, 1100, 758)` (`Settings.kt:311`).
    constexpr float pane_h = static_cast<float>(paint::Ref::H - S::FIRST_LINE - 60);
    frame.pushClip(mirrorX({static_cast<float>(S::PANE_X), static_cast<float>(S::FIRST_LINE),
                            1100.0f, pane_h},
                           ctx.rtl),
                   0.0f);

    if (st.confirming()) {
        frame.text(mirrorX({static_cast<float>(S::PANE_X + 16 + S::MENU_WORDS),
                            static_cast<float>(S::FIRST_LINE + 8), 960.0f, 84.0f},
                           ctx.rtl),
                   word(ctx, st.confirmPromptKey()), 32.0f, Weight::Normal, kWhite, 2, Align::Start,
                   VAlign::Top, true, ctx.rtl, Role::Body);
        MenuItem confirm_items[2] = {
            {word(ctx, st.confirmYesKey()), IconId::None},
            {word(ctx, "common.cancel"), IconId::None},
        };
        float max_confirm_w =
            std::max(measureTextWidth(confirm_items[0].label, 30.0f, Weight::Bold),
                     measureTextWidth(confirm_items[1].label, 30.0f, Weight::Bold));
        float confirm_w = std::clamp(std::max(520.0f, max_confirm_w + 76.0f), 520.0f, 1040.0f);
        drawMenu(frame, static_cast<float>(S::PANE_X + 16), static_cast<float>(S::FIRST_LINE + 96),
                 confirm_w, confirm_items, 2, st.confirmAt(), -1, ctx.rtl);
    } else {
        auto rows = st.rows(words_ref);
        float scroll_y = static_cast<float>(st.scrolledLines() * S::ROW_STEP);
        float y = static_cast<float>(S::FIRST_LINE) - scroll_y;

        for (int i = 0; i < static_cast<int>(rows.size()); ++i) {
            if (y + S::ROW_HIGH >= S::FIRST_LINE && y <= S::FIRST_LINE + pane_h) {
                const auto &row = rows[static_cast<std::size_t>(i)];
                bool on = st.inRight() && (i == st.line());
                Rect pill = mirrorX({static_cast<float>(S::PANE_X), y,
                                     static_cast<float>(S::PANE_WIDE),
                                     static_cast<float>(S::ROW_HIGH)},
                                    ctx.rtl);
                if (on) {
                    frame.fillRect(pill, S::ROW_HIGH * 0.5f, kWhite, Role::MenuItem, i, true);
                }

                std::uint32_t lbl_col = on ? paint::Ink::BACK : kWhite;
                std::uint32_t val_col =
                    row.warn ? paint::Ink::JOIN : (on ? paint::Ink::BACK : paint::Ink::MUTED);

                float inset = static_cast<float>(S::ROW_INSET_X);
                float val_w = row.value.empty()
                                  ? 0.0f
                                  : std::min(440.0f,
                                             measureTextWidth(row.value, 30.0f, Weight::Medium) +
                                                 24.0f);
                float lbl_w = static_cast<float>(S::PANE_WIDE) - inset * 2.0f -
                              (val_w > 0.0f ? (val_w + 24.0f) : 0.0f);

                frame.text(mirrorX({static_cast<float>(S::PANE_X) + inset, y, lbl_w,
                                    static_cast<float>(S::ROW_HIGH)},
                                   ctx.rtl),
                           row.label, 30.0f, Weight::Normal, lbl_col, 1, Align::Start,
                           VAlign::Center, true, ctx.rtl, on ? Role::None : Role::MenuItem, i);
                if (!row.value.empty()) {
                    frame.text(mirrorX({static_cast<float>(S::PANE_X + S::PANE_WIDE) - inset - val_w,
                                        y, val_w, static_cast<float>(S::ROW_HIGH)},
                                       ctx.rtl),
                               row.value, 30.0f, Weight::Medium, val_col, 1, Align::End,
                               VAlign::Center, true, ctx.rtl);
                }
            }
            y += static_cast<float>(S::ROW_STEP);
        }

        // Live Subtitle Preview card (`SettingsRows.kt:207-243`).
        if (st.section() == Section::Subtitles) {
            float py = y + 28.0f;
            if (py <= S::FIRST_LINE + pane_h) {
                auto spec = st.subtitlePreview();
                Rect box = mirrorX({static_cast<float>(S::PANE_X + 16), py, 1040.0f, 140.0f},
                                   ctx.rtl);
                frame.fillRect(box, static_cast<float>(paint::Corner::field()), paint::Ink::RAISED,
                               Role::Card);

                std::string_view sample = word(ctx, "settings.subtitle_preview");
                float fsz = static_cast<float>(spec.font_size_ref);
                if ((spec.background_argb >> 24) != 0) {
                    float tw = std::min(980.0f, measureTextWidth(sample, fsz, Weight::Bold) + 40.0f);
                    float th = fsz + 22.0f;
                    Rect bg_r{box.x + (box.w - tw) * 0.5f, box.y + (box.h - th) * 0.5f, tw, th};
                    frame.fillRect(bg_r, static_cast<float>(paint::Corner::chip()),
                                   spec.background_argb);
                }
                frame.text(box, sample, fsz, Weight::Bold, spec.color_argb, 1, Align::Center,
                           VAlign::Center, true, ctx.rtl, Role::Subtitle);
            }
        }
    }

    frame.popClip();
}

} // namespace streams::scene
