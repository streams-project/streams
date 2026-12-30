// Where does the remote go on Settings, the language grid, and confirm prompts?
//
// Scripted key sequences and row/preview assertions against `settings.h` and `strings/en.json`.
// Nothing here needs an Xbox, a console, a Windows toolchain or a screen.
//
//     c++ -std=c++17 -Wall -Wextra -I platform/contract/generated/types \
//         apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/settings.cpp \
//         apps/xbox/surfaces/remote/settings_test.cpp -o settings && ./settings strings/en.json
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "Contract.hpp"
#include "settings.h"

using streams::remote::Word;
using streams::settings::AccountInfo;
using streams::settings::Action;
using streams::settings::Device;
using streams::settings::Language;
using streams::settings::LanguagePicker;
using streams::settings::Preferences;
using streams::settings::Row;
using streams::settings::Section;
using streams::settings::Settings;
using streams::settings::SubtitlePreviewSpec;
using streams::settings::Words;

namespace {

int checks = 0;
int failures = 0;

void ok(bool held, const char *what) {
    checks += 1;
    std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) {
        failures += 1;
    }
}

std::string slurp(const char *path) {
    std::ifstream file(path);
    if (!file) {
        std::printf("FAIL cannot read %s\n", path);
        failures += 1;
        return std::string();
    }
    std::ostringstream all;
    all << file.rdbuf();
    return all.str();
}

Words readWords(const char *path) {
    const std::string raw = slurp(path);
    if (raw.empty()) {
        return {};
    }
    const contract::Json::Value doc = contract::Json::parse(raw);
    return contract::Json::map<std::string>(doc, [](const contract::Json::Value &v) {
        return contract::Json::as_text(v);
    });
}

Word wordOf(char key) {
    switch (key) {
        case 'U': return Word::Up;
        case 'D': return Word::Down;
        case 'L': return Word::Left;
        case 'R': return Word::Right;
        case 'O': return Word::Ok;
        default: return Word::Back;
    }
}

Settings::Did press(Settings &screen, const char *keys, const Words &words) {
    Settings::Did did = Settings::Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = screen.press(wordOf(*key), words);
    }
    return did;
}

LanguagePicker::Did press(LanguagePicker &picker, const char *keys) {
    LanguagePicker::Did did = LanguagePicker::Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = picker.press(wordOf(*key));
    }
    return did;
}

std::vector<Language> manyLanguages() {
    std::vector<Language> out;
    for (int i = 0; i < 12; ++i) {
        out.push_back(Language{"l" + std::to_string(i), "Language " + std::to_string(i), false});
    }
    return out;
}

} // namespace

int main(int argc, char **argv) {
    const char *stringsPath = argc > 1 ? argv[1] : "strings/en.json";
    const Words book = readWords(stringsPath);

    // --------------------------------------------------- every settings key exists in strings
    {
        ok(!book.empty(), "strings/en.json was found and parsed");
        const char *const keys[] = {
            "common.cancel",
            "say.chosen",
            "settings.about",
            "settings.account",
            "settings.account_email",
            "settings.account_name",
            "settings.audio_language",
            "settings.autoplay_next",
            "settings.autoplay_previews",
            "settings.bg_black",
            "settings.bg_none",
            "settings.clear_history",
            "settings.clear_history.ask",
            "settings.cleared",
            "settings.color_white",
            "settings.color_yellow",
            "settings.confirm_identity",
            "settings.delete_account",
            "settings.delete_account.ask",
            "settings.device_current",
            "settings.device_remove",
            "settings.device_remove.ask",
            "settings.devices",
            "settings.devices_sign_out_others",
            "settings.devices_sign_out_others.ask",
            "settings.history",
            "settings.intro",
            "settings.languages",
            "settings.off",
            "settings.on",
            "settings.playback",
            "settings.sign_out_everywhere",
            "settings.sign_out_everywhere.ask",
            "settings.size_large",
            "settings.size_medium",
            "settings.size_small",
            "settings.subtitle_background",
            "settings.subtitle_color",
            "settings.subtitle_language",
            "settings.subtitle_preview",
            "settings.subtitle_size",
            "settings.subtitles",
            "settings.title",
        };
        bool all_present = true;
        for (const char *key : keys) {
            if (streams::settings::lookup(book, key).empty()) {
                std::printf("FAIL missing string key: %s\n", key);
                all_present = false;
            }
        }
        ok(all_present, "every string key Settings uses is present in strings/en.json");
    }

    // --------------------------------------------------------- sidebar, Playback, and Back/Left edges
    {
        Settings settings("en");
        ok(settings.section() == Section::Playback && !settings.inRight(),
           "Settings opens on the Playback section on the left");
        ok(settings.saying(book) == book.at("settings.playback"),
           "saying speaks the active section on the left");
        ok(press(settings, "U", book) == Settings::Did::Nothing, "Up at section 0 stays");
        ok(press(settings, "L", book) == Settings::Did::Went &&
               press(settings, "B", book) == Settings::Did::Went,
           "Left and Back from the left sidebar leave Settings");

        ok(press(settings, "R", book) == Settings::Did::Moved && settings.inRight() &&
               settings.line() == 0,
           "Right moves focus into the Playback rows");
        ok(settings.saying(book) == book.at("settings.autoplay_next") + ", " + book.at("settings.on"),
           "saying pairs the row label and current value");
        ok(press(settings, "O", book) == Settings::Did::SettingChanged &&
               settings.settingKey() == "autoplay_next" && settings.settingValue() == "false",
           "OK flips autoplay_next to false and reports CommandSetting fields");
        ok(press(settings, "DO", book) == Settings::Did::SettingChanged &&
               settings.settingKey() == "autoplay_previews" && settings.settingValue() == "false",
           "Down then OK flips autoplay_previews to false");
        ok(press(settings, "D", book) == Settings::Did::Nothing, "Down stops on the last row");
        ok(press(settings, "L", book) == Settings::Did::Moved && !settings.inRight(),
           "Left on the right panel returns focus to the left sidebar");
    }

    // --------------------------------------------------------- Languages & TickGrid (LanguagePicker)
    {
        LanguagePicker empty;
        ok(empty.onCancel() && press(empty, "U") == LanguagePicker::Did::Nothing &&
               press(empty, "O") == LanguagePicker::Did::Cancelled,
           "an empty LanguagePicker sits on Cancel and never underflows on Up");

        const auto langs = manyLanguages();
        LanguagePicker grid(langs, "l9");
        ok(grid.ticked() == 9 && grid.at() == 9, "LanguagePicker opens on the ticked language in col 2");
        ok(press(grid, "L") == LanguagePicker::Did::Moved && grid.at() == 1,
           "Left jumps back by GridLines (8) into col 1");
        ok(press(grid, "L") == LanguagePicker::Did::Cancelled,
           "Left from col 1 cancels LanguagePicker");
        LanguagePicker grid2(langs, "l7");
        ok(press(grid2, "D") == LanguagePicker::Did::Moved && grid2.onCancel(),
           "Down from the 8th line (index 7) lands on the Cancel pill");
        ok(press(grid2, "L") == LanguagePicker::Did::Cancelled,
           "Left from Cancel leaves the picker");
        LanguagePicker grid3(langs, "l0");
        ok(press(grid3, "DDDDDDDDU") == LanguagePicker::Did::Moved && grid3.at() == 7,
           "Up from Cancel lands on the last row of the first column");
        ok(press(grid3, "R") == LanguagePicker::Did::Nothing,
           "Right stops when +8 would exceed the list");
        ok(press(grid3, "UUUUR") == LanguagePicker::Did::Moved && grid3.at() == 11,
           "Right jumps +8 when the second column holds that row");

        // Drive Languages inside Settings.
        Settings settings("en");
        settings.setLanguages({{"ar", "العربية", true}, {"de", "Deutsch", false}, {"en", "English", false}});
        press(settings, "D", book);
        ok(settings.section() == Section::Languages && settings.rows(book)[0].value == "English" &&
               settings.rows(book)[1].value == book.at("settings.off"),
           "Languages defaults audio to ui_language name and subtitle to Off");
        ok(press(settings, "RO", book) == Settings::Did::Moved && settings.pickingLanguage() &&
               settings.languageTarget() == Settings::LangTarget::Audio,
           "OK on Audio language opens LanguagePicker without Off");
        ok(settings.languagePicker().options().size() == 3 &&
               settings.languagePicker().at() == 2,
           "Audio picker lists 3 languages and pre-focuses English");
        ok(settings.saying(book) == "English, " + book.at("say.chosen"),
           "saying appends say.chosen on the currently ticked language");
        ok(press(settings, "UO", book) == Settings::Did::SettingChanged &&
               !settings.pickingLanguage() && settings.settingKey() == "audio_language" &&
               settings.settingValue() == "de",
           "picking Deutsch emits audio_language = 'de'");

        // Subtitle picker prepends Off ("") and selects Off on row 0.
        ok(press(settings, "DO", book) == Settings::Did::Moved && settings.pickingLanguage() &&
               settings.languageTarget() == Settings::LangTarget::Subtitle &&
               settings.languagePicker().options().size() == 4,
           "Subtitle picker prepends Off before the server languages");
        ok(press(settings, "DDO", book) == Settings::Did::SettingChanged &&
               settings.settingValue() == "de",
           "choosing Deutsch sets subtitle_language = 'de'");
        ok(press(settings, "OUUO", book) == Settings::Did::SettingChanged &&
               settings.settingValue().empty() &&
               settings.rows(book)[1].value == book.at("settings.off"),
           "choosing Off clears subtitle_language to empty string");
    }

    // --------------------------------------------------------- Subtitles & SubtitlePreviewSpec
    {
        Settings settings("en");
        press(settings, "DD", book);
        ok(settings.section() == Section::Subtitles, "Down twice from Playback reaches Subtitles");
        SubtitlePreviewSpec spec = settings.subtitlePreview();
        ok(spec.font_size_ref == 34 && spec.color_argb == 0xFFFFFFFFu &&
               spec.background_argb == 0x00000000u,
           "default subtitle preview is medium (34), white, transparent background");

        ok(press(settings, "RO", book) == Settings::Did::SettingChanged &&
               settings.preferences().sub_size == "2" && settings.subtitlePreview().font_size_ref == 42,
           "cycling size once advances Medium -> Large (42 ref)");
        ok(press(settings, "O", book) == Settings::Did::SettingChanged &&
               settings.preferences().sub_size == "0" && settings.subtitlePreview().font_size_ref == 26,
           "cycling size again wraps Large -> Small (26 ref)");
        ok(press(settings, "O", book) == Settings::Did::SettingChanged &&
               settings.preferences().sub_size == "1",
           "cycling size a third time returns Small -> Medium");
        ok(press(settings, "DO", book) == Settings::Did::SettingChanged &&
               settings.preferences().sub_color == "#ffff00" &&
               settings.subtitlePreview().color_argb == 0xFFFFFF00u,
           "cycling color flips white -> yellow");
        ok(press(settings, "DO", book) == Settings::Did::SettingChanged &&
               settings.preferences().sub_bg == "black" &&
               settings.subtitlePreview().background_argb == 0xE6000000u,
           "cycling background flips none -> black (0xE6 alpha)");
        ok(settings.settingKey() == "subtitle_style" &&
               settings.settingValue() ==
                   "{\"size\":\"1\",\"color\":\"#ffff00\",\"background\":\"black\"}",
           "subtitle style serializes as expected JSON for CommandSetting");
    }

    // A colour the phones saved is the same colour here, whichever of the three ways it is written.
    for (const char *yellow : {"#FFFF00", "#ffd54f", "yellow"}) {
        Settings settings("en");
        streams::settings::Preferences saved;
        saved.sub_color = yellow;
        settings.setPreferences(saved);
        press(settings, "DDRD", book);
        ok(settings.saying(book) == book.at("settings.subtitle_color") + ", " +
                                        book.at("settings.color_yellow") &&
               settings.subtitlePreview().color_argb == 0xFFFFFF00u,
           "a saved yellow reads and draws as yellow");
        press(settings, "O", book);
        ok(settings.preferences().sub_color == "#ffffff", "and the first press turns it white");
    }

    // --------------------------------------------------------- History & confirm Question
    {
        Settings settings("en");
        press(settings, "DDD", book);
        ok(settings.section() == Section::History, "section 3 is History");
        ok(press(settings, "RO", book) == Settings::Did::Moved && settings.confirming() &&
               settings.confirmAt() == 1,
           "Clear history opens confirm prompt on Cancel (index 1)");
        ok(settings.saying(book) == book.at("common.cancel"),
           "screen reader speaks Cancel when confirm opens");
        ok(press(settings, "L", book) == Settings::Did::Moved && !settings.confirming() &&
               !settings.historyCleared(),
           "Left inside the confirm prompt cancels without clearing history");
        press(settings, "O", book);
        ok(press(settings, "U", book) == Settings::Did::Moved && settings.confirmAt() == 0 &&
               settings.saying(book) == book.at("settings.clear_history"),
           "Up selects the destructive confirmation line");
        ok(press(settings, "O", book) == Settings::Did::ClearHistory && !settings.confirming() &&
               settings.historyCleared() &&
               settings.rows(book)[0].value == book.at("settings.cleared"),
           "OK confirms ClearHistory and marks historyCleared");
        settings.refused();
        ok(!settings.historyCleared(), "a refused clearing does not go on reading as cleared");
        press(settings, "OUO", book);
        press(settings, "LD", book);
        ok(!settings.historyCleared(),
           "leaving History for another section resets historyCleared");
    }

    // --------------------------------------------------------- Devices, Account, and About
    {
        ok(streams::settings::formatSeenMs(0, true).empty(), "zero timestamp formats empty");
        ok(streams::settings::formatSeenMs(1793836800000LL, true) == "5 November 2026",
           "positive epoch ms formats as day, full month, and year");

        Settings settings("en");
        std::vector<Device> devs;
        devs.push_back(Device{"d1", "Living room", "tv", 1793836800000LL, true});
        for (int i = 2; i <= 10; ++i) {
            devs.push_back(Device{"d" + std::to_string(i), "Device " + std::to_string(i), "box",
                                  1793836800000LL, false});
        }
        settings.setDevices(devs);
        settings.setAccount(AccountInfo{"viewer@host.example", "Sam", "Ple"});

        press(settings, "DDDD", book);
        const auto devRows = settings.rows(book, true);
        ok(devRows.size() == 11 &&
               devRows[0].label == "Living room (tv) \xC2\xB7 " + book.at("settings.device_current") &&
               devRows[0].action == Action::None &&
               devRows[0].value == "5 November 2026",
           "current device shows middle-dot tag, formatted date, and no remove action");
        ok(press(settings, "RO", book) == Settings::Did::Nothing,
           "OK on the current device does nothing");
        ok(press(settings, "D", book) == Settings::Did::Moved &&
               press(settings, "O", book) == Settings::Did::Moved && settings.confirming() &&
               settings.confirmAction() == Action::AskRemoveDevice,
           "OK on another device asks to remove it");
        ok(press(settings, "UO", book) == Settings::Did::RemoveDevice &&
               settings.pendingDeviceId() == "d2",
           "confirming AskRemoveDevice emits RemoveDevice with target id");

        ok(std::string(settings.refusedKey()).empty(), "nothing is refused until the server says so");
        const std::string here = settings.saying(book);
        settings.refused();
        ok(std::string(settings.refusedKey()) == "error.no_server" &&
               settings.saying(book) == book.at("error.no_server") + "\n" + here,
           "a refused removal is said first, then where the remote is");
        press(settings, "U", book);
        ok(std::string(settings.refusedKey()).empty() && settings.line() == 0,
           "and it goes with the next press");
        press(settings, "D", book);

        press(settings, "DDDDDDDDD", book);
        ok(settings.line() == 10 && settings.scrolledLines() == 3,
           "scrolling past row 7 updates scrolledLines");
        ok(press(settings, "OUO", book) == Settings::Did::RemoveOtherDevices,
           "last row in Devices confirms RemoveOtherDevices");

        press(settings, "LD", book);
        const auto acctRows = settings.rows(book);
        ok(settings.section() == Section::Account && acctRows.size() == 3 &&
               acctRows[0].value == "viewer@host.example" && acctRows[1].value == "Sam Ple" &&
               acctRows[2].action == Action::AskDeleteAccount && acctRows[2].warn,
           "Account displays email, trimmed full name, and warning Delete account row");
        ok(press(settings, "RO", book) == Settings::Did::Nothing,
           "Account email and name rows are read-only");
        ok(press(settings, "DDO", book) == Settings::Did::Moved && settings.confirming() &&
               settings.confirmAction() == Action::AskDeleteAccount &&
               std::string(settings.confirmPromptKey()) == "settings.delete_account.ask",
           "OK on Delete account opens settings.delete_account.ask confirmation on Cancel");
        ok(press(settings, "UO", book) == Settings::Did::DeleteAccount && !settings.confirming(),
           "confirming AskDeleteAccount emits DeleteAccount");

        // When the server responds 403 step_up_required, the shell opens step-up password entry.
        settings.requestStepUp();
        ok(settings.askingStepUp() &&
               settings.saying(book) == book.at("settings.confirm_identity"),
           "requestStepUp opens the 60-key password step-up prompt");
        settings.stepUpKeys().hold("hunter2");
        ok(press(settings, "DDDDDLLLLLLLLLLRO", book) == Settings::Did::StepUpSubmitted &&
               !settings.askingStepUp() && settings.stepUpPassword() == "hunter2" &&
               settings.stepUpKeys().text().empty(),
           "Done on step-up keyboard submits password and clears keyboard buffer");
        ok(press(settings, "L", book) == Settings::Did::Moved &&
               settings.stepUpPassword().empty(),
           "step-up password is forgotten automatically on the next press");

        press(settings, "D", book);
        ok(settings.section() == Section::About &&
               press(settings, "ROUO", book) == Settings::Did::SignOutEverywhere,
           "About offers Sign Out Everywhere behind confirmation");
    }

    if (failures > 0) {
        std::printf("\n%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("\n%d of %d held\n", checks, checks);
    return 0;
}
