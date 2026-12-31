// Unit tests for Settings scene (7 sections, boxless right pane, subtitle preview, language grid, confirm).
#include <cassert>
#include <iostream>
#include <map>
#include <string>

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

    // Move to Languages -> Audio language -> TickGrid language picker.
    st.press(streams::remote::Word::Left, words);
    st.press(streams::remote::Word::Up, words); // Languages
    st.press(streams::remote::Word::Right, words);
    st.press(streams::remote::Word::Ok, words);
    assert(st.pickingLanguage());
    frame.reset();
    buildSettingsScene(frame, {&st}, ctx);
    assert(clipsAndOpacityBalanced(frame));
    assert(countFocused(frame, Role::MenuItem) == 1);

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
    std::cout << "  settings 7-section rail, subtitle preview, language grid, confirm, RTL ok\n";
    std::cout << "settings_scene_test passed\n";
    return 0;
}
