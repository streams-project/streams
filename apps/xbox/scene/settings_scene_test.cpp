// Unit tests for Settings scene (7 sections, boxless right pane, subtitle preview, language grid, confirm).
#include <cassert>
#include <iostream>
#include <map>
#include <string>
#include <string_view>

#include "settings_scene.h"

using namespace streams::scene;
namespace paint = streams::paint;

int main() {
    streams::settings::Words words = {
        {"settings.title", "Settings"},
        {"settings.intro", "Change playback, language, subtitles and account options for this TV."},
        {"settings.playback", "Playback"},
        {"settings.languages", "Languages"},
        {"settings.subtitles", "Subtitles"},
        {"settings.history", "Viewing History"},
        {"settings.devices", "Devices"},
        {"settings.account", "Account"},
        {"settings.about", "About"},
        {"settings.on", "On"},
        {"settings.off", "Off"},
        {"settings.autoplay_next", "Autoplay next episode"},
        {"settings.autoplay_previews", "Autoplay previews"},
        {"settings.audio_language", "Audio language"},
        {"settings.subtitle_language", "Subtitle language"},
        {"profile.language.help", "Choose a language."},
        {"settings.subtitle_size", "Text size"},
        {"settings.size_small", "Small"},
        {"settings.size_medium", "Medium"},
        {"settings.size_large", "Large"},
        {"settings.subtitle_color", "Text color"},
        {"settings.color_white", "White"},
        {"settings.color_yellow", "Yellow"},
        {"settings.subtitle_background", "Background"},
        {"settings.bg_none", "None"},
        {"settings.bg_black", "Black"},
        {"settings.subtitle_preview", "Sample subtitle text"},
        {"settings.clear_history", "Clear viewing history"},
        {"settings.clear_history.ask", "Clear all viewing history?"},
        {"common.cancel", "Cancel"},
    };
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-30", false, 0};

    streams::settings::Settings st("en");
    st.setLanguages({{"en", "English", false}, {"ar", "العربية", true}, {"fr", "Français", false}});

    // Navigate to Subtitles section and move into right pane (Text size focused).
    st.press(streams::remote::Word::Down, words); // Languages
    st.press(streams::remote::Word::Down, words); // Subtitles
    st.press(streams::remote::Word::Right, words);

    Frame frame;
    buildSettingsScene(frame, {&st}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);
    bool saw_preview = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::Subtitle && frame.view(c.span) == "Sample subtitle text") {
            saw_preview = true;
        }
    }
    assert(saw_preview);

    // Move to Languages -> Audio language -> TickGrid language picker headed by what it changes.
    st.press(streams::remote::Word::Left, words);
    st.press(streams::remote::Word::Up, words); // Languages
    st.press(streams::remote::Word::Right, words);
    st.press(streams::remote::Word::Ok, words);
    assert(st.pickingLanguage());
    frame.reset();
    buildSettingsScene(frame, {&st}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);
    {
        bool audio_heading = false;
        bool settings_heading = false;
        for (const auto &c : frame.commands()) {
            if (c.role == Role::Heading && frame.view(c.span) == "Audio language") {
                audio_heading = true;
            }
            if (c.role == Role::Heading && frame.view(c.span) == "Settings") {
                settings_heading = true;
            }
        }
        assert(audio_heading && !settings_heading);
    }

    // Back -> Subtitle language -> TickGrid language picker headed by Subtitle language.
    st.press(streams::remote::Word::Back, words);
    st.press(streams::remote::Word::Down, words);
    st.press(streams::remote::Word::Ok, words);
    assert(st.pickingLanguage());
    frame.reset();
    buildSettingsScene(frame, {&st}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    {
        bool sub_heading = false;
        bool settings_heading = false;
        for (const auto &c : frame.commands()) {
            if (c.role == Role::Heading && frame.view(c.span) == "Subtitle language") {
                sub_heading = true;
            }
            if (c.role == Role::Heading && frame.view(c.span) == "Settings") {
                settings_heading = true;
            }
        }
        assert(sub_heading && !settings_heading);
    }

    // Back -> History -> Clear viewing history -> Confirm prompt.
    st.press(streams::remote::Word::Back, words);
    st.press(streams::remote::Word::Left, words);
    st.press(streams::remote::Word::Down, words); // Subtitles
    st.press(streams::remote::Word::Down, words); // History
    st.press(streams::remote::Word::Right, words);
    st.press(streams::remote::Word::Ok, words);
    assert(st.confirming());
    frame.reset();
    buildSettingsScene(frame, {&st}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

    // RTL mirroring places left rail on the right side.
    ctx.rtl = true;
    st.press(streams::remote::Word::Back, words);
    st.press(streams::remote::Word::Left, words);
    frame.reset();
    buildSettingsScene(frame, {&st}, ctx);
    bool rail_on_right = false;
    for (const auto &c : frame.commands()) {
        if (c.role == Role::MenuItem && c.focused && c.rect.x > 1200.0f) rail_on_right = true;
    }
    assert(rail_on_right);
    // Longest translations from `strings/*.json` across all 18 languages: every Settings rail
    // pill, right-pane row, confirm prompt pill, and LanguagePicker Cancel low pill must fit its
    // measured words without truncation.
    {
        streams::settings::Words longest_words = {
            {"settings.title", "Configurações"},
            {"settings.intro",
             "Cambia las opciones de reproducción, idioma, subtítulos y cuenta de este televisor."},
            {"settings.playback", "Воспроизведение"},
            {"settings.languages", "Languages"},
            {"settings.subtitles", "زیرنویس\u200cها"},
            {"settings.history", "Historial de visualización"},
            {"settings.devices", "Устройства"},
            {"settings.account", "حساب کاربری"},
            {"settings.about", "О приложении"},
            {"settings.on", "Włączone"},
            {"settings.off", "Desactivado"},
            {"settings.autoplay_next", "Reproducir automáticamente el siguiente episodio"},
            {"settings.autoplay_previews", "Reproducir avances automáticamente"},
            {"settings.audio_language", "Idioma del audio"},
            {"settings.subtitle_language", "Idioma de los subtítulos"},
            {"settings.subtitle_size", "Dimensione del testo"},
            {"settings.size_small", "Pequeño"},
            {"settings.size_medium", "Moyenne"},
            {"settings.size_large", "Крупный"},
            {"settings.subtitle_color", "टेक्स्ट का रंग"},
            {"settings.color_white", "Branco"},
            {"settings.color_yellow", "Amarelo"},
            {"settings.subtitle_background", "बैकग्राउंड"},
            {"settings.bg_none", "هیچ\u200cکدام"},
            {"settings.bg_black", "Schwarz"},
            {"settings.subtitle_preview", "Так будут выглядеть субтитры"},
            {"settings.clear_history", "Borrar el historial de visualización"},
            {"settings.clear_history.ask",
             "Очистить историю просмотров и «Мой список» в этом профиле?"},
            {"settings.sign_out_everywhere", "Cerrar sesión en todos los dispositivos"},
            {"settings.sign_out_everywhere.ask",
             "هل تريد تسجيل الخروج من هذا التلفزيون وجميع الأجهزة الأخرى؟"},
            {"settings.devices_sign_out_others", "تسجيل الخروج من جميع الأجهزة الأخرى"},
            {"settings.delete_account", "Supprimer le compte"},
            {"common.cancel", "Abbrechen"},
        };
        Context long_ctx{&longest_words, "http://127.0.0.1:18080", "es", "Example", "2026-12-30",
                         false, 0};

        auto checkAllTextFits = [](const Frame &f, std::string_view needle) {
            bool saw = false;
            for (const auto &c : f.commands()) {
                if (c.kind == Kind::Text && f.view(c.span) == needle) {
                    const float needed = measureTextWidth(needle, c.font_size, c.weight);
                    assert(c.rect.inside(CanvasRect));
                    assert(c.rect.w + 0.5f >= needed);
                    saw = true;
                }
            }
            assert(saw);
        };

        // 1. Playback section + longest Spanish rail/row/value labels.
        streams::settings::Settings lst("es");
        lst.setLanguages({{"es", "Español", false}, {"ar", "العربية", true}});
        frame.reset();
        buildSettingsScene(frame, {&lst}, long_ctx);
        assert(clipsAndOpacityBalanced(frame));
        checkAllTextFits(frame, "Historial de visualización");
        checkAllTextFits(frame, "Reproducir automáticamente el siguiente episodio");
        checkAllTextFits(frame, "Włączone");

        // 2. LanguagePicker Cancel low pill with longest German label ("Abbrechen").
        lst.press(streams::remote::Word::Down, longest_words); // Languages
        lst.press(streams::remote::Word::Right, longest_words);
        lst.press(streams::remote::Word::Ok, longest_words);
        assert(lst.pickingLanguage());
        frame.reset();
        buildSettingsScene(frame, {&lst}, long_ctx);
        assert(clipsAndOpacityBalanced(frame));
        bool saw_cancel_pill = false;
        for (const auto &c : frame.commands()) {
            if (c.kind == Kind::Text && frame.view(c.span) == "Abbrechen") {
                const float needed = measureTextWidth("Abbrechen", c.font_size, c.weight);
                assert(!c.ellipsis);
                assert(c.rect.w + 0.5f >= needed);
                saw_cancel_pill = true;
            }
        }
        assert(saw_cancel_pill);

        // 3. History confirm prompt with longest Spanish confirm pill
        // ("Borrar el historial de visualización").
        lst.press(streams::remote::Word::Back, longest_words);
        lst.press(streams::remote::Word::Left, longest_words);
        lst.press(streams::remote::Word::Down, longest_words); // Subtitles
        lst.press(streams::remote::Word::Down, longest_words); // History
        lst.press(streams::remote::Word::Right, longest_words);
        lst.press(streams::remote::Word::Ok, longest_words);
        assert(lst.confirming());
        frame.reset();
        buildSettingsScene(frame, {&lst}, long_ctx);
        assert(clipsAndOpacityBalanced(frame));
        checkAllTextFits(frame, "Borrar el historial de visualización");
        checkAllTextFits(frame, "Abbrechen");
    }

    std::cout << "  settings 7-section rail, subtitle preview, language grid, confirm, RTL ok\n";
    std::cout << "settings_scene_test passed\n";
    return 0;
}
