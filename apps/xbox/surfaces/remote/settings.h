// Settings: the seven-section sidebar, rows, confirmation prompt, and shared language grid.
//
// The eighth key map on this surface that needs no Windows. `Settings` holds the seven sections on
// the left (`Playback`, `Languages`, `Subtitles`, `History`, `Devices`, `Account`, `About`), the
// scrollable rows on the right, the live subtitle preview specification, and the two-line confirm
// prompt for destructive actions. `LanguagePicker` holds the four-column `TickGrid` shared with
// `gate::EditProfile`.
//
// No Win2D, no WinRT, no swap chain, no controller: every navigation branch, setting toggle,
// subtitle cycle, confirm default (`Cancel`), and grid step lives here.
//
// The twins, file for file:
//
//     Settings         settings/Settings.kt       settings/Settings.swift
//     buildRows        settings/SettingsRows.kt   settings/SettingsRows.swift
//     LanguagePicker   profiles/EditSteps.kt:194  profiles/EditSteps.swift:200
//     TickGrid         parts/TickGrid.kt          parts/TickGrid.swift
//     Question         settings/Settings.kt:239   parts/Question.swift
//
// It holds no English literals. Every label key (`settings.title`, `settings.intro`,
// `settings.playback`, `settings.languages`, `settings.subtitles`, `settings.history`,
// `settings.devices`, `settings.account`, `settings.about`, `settings.on`, `settings.off`,
// `settings.autoplay_next`, `settings.autoplay_previews`, `settings.audio_language`,
// `settings.subtitle_language`, `settings.subtitle_size`, `settings.size_small`,
// `settings.size_medium`, `settings.size_large`, `settings.subtitle_color`,
// `settings.color_white`, `settings.color_yellow`, `settings.subtitle_background`,
// `settings.bg_none`, `settings.bg_black`, `settings.subtitle_preview`, `settings.clear_history`,
// `settings.clear_history.ask`, `settings.cleared`, `settings.device_current`,
// `settings.device_remove`, `settings.device_remove.ask`, `settings.devices_sign_out_others`,
// `settings.devices_sign_out_others.ask`, `settings.account_email`, `settings.account_name`,
// `settings.sign_out_everywhere`, `settings.sign_out_everywhere.ask`, `common.cancel`,
// `say.chosen`) comes from `strings/*.json`.
#ifndef STREAMS_XBOX_SETTINGS_H
#define STREAMS_XBOX_SETTINGS_H

#include <cstdint>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "keys.h"
#include "remote.h"

namespace streams::settings {

using streams::remote::Word;

// A language file's key-to-translation table (`strings/<lang>.json`).
using Words = std::map<std::string, std::string>;

// Drawing and scroll geometry in 1080p reference pixels (`Settings.kt:50-53`, `TickGrid.kt:23-27`).
constexpr int MoveMs = 240;
constexpr int ScreenHeight = 1080;
constexpr int FirstLine = 262;
constexpr int LineStep = 78;

constexpr int GridLines = 8;
constexpr int GridColumns = 4;
constexpr int GridFirstMiddle = 293;
constexpr int GridLineStep = 75;
constexpr int GridColumnX[GridColumns] = {212, 612, 1015, 1425};

std::string lookup(const Words &words, std::string_view key);

// The seven sections of the left sidebar, in display order (`SettingsRows.kt:34-42`).
enum class Section : std::uint8_t {
    Playback,
    Languages,
    Subtitles,
    History,
    Devices,
    Account,
    About,
};

constexpr int SectionCount = 7;

const char *sectionKey(Section section);

// What activating a settings row does (`SettingsRows.kt:44-55`).
enum class Action : std::uint8_t {
    None,
    FlipAutoplayNext,
    FlipAutoplayPreviews,
    PickAudioLanguage,
    PickSubtitleLanguage,
    CycleSubtitleSize,
    CycleSubtitleColor,
    CycleSubtitleBackground,
    AskClearHistory,
    AskRemoveDevice,
    AskRemoveOtherDevices,
    AskSignOutEverywhere,
    AskDeleteAccount,
};

struct Language {
    std::string code;
    std::string name;
    bool rtl = false;
};

struct Device {
    std::string id;
    std::string name;
    std::string device_class;
    std::int64_t last_seen_ms = 0;
    bool current = false;
};

struct AccountInfo {
    std::string email;
    std::string first_name;
    std::string last_name;
};

struct Preferences {
    bool autoplay_next = true;
    bool autoplay_previews = true;
    std::string audio_language;
    std::string subtitle_language;
    std::string sub_size = "1";
    std::string sub_color = "#ffffff";
    std::string sub_bg = "none";
};

struct Row {
    std::string label;
    std::string value;
    Action action = Action::None;
    std::string target_id;
    std::string target_name;
    bool warn = false;
};

struct SubtitlePreviewSpec {
    int font_size_ref = 34;
    std::uint32_t color_argb = 0xFFFFFFFFu;
    std::uint32_t background_argb = 0x00000000u;
};

// Formats a device last-seen millisecond timestamp as day, full month, and year ("29 December 2026"),
// or empty when `ms <= 0`.
std::string formatSeenMs(std::int64_t ms, bool utc = false, const std::string &language = "en",
                         const std::string &digits = "");

// Computes the preview typography and colours for the chosen subtitle style (`SettingsRows.kt:214-221`).
SubtitlePreviewSpec subtitlePreviewOf(const std::string &size, const std::string &color,
                                      const std::string &background);

// Builds the right-hand rows for a section (`SettingsRows.kt:74-174`).
std::vector<Row> buildRows(Section section, const Words &words, const Preferences &prefs,
                           const std::vector<Language> &languages, const std::string &ui_language,
                           bool history_cleared, const std::vector<Device> &devices,
                           const AccountInfo &account, bool utc_dates = false);

// ------------------------------------------------------------------------------- LanguagePicker

// The four-column ticked language grid shared by `Settings` and `gate::EditProfile`.
// (`EditSteps.kt:194-223`, `TickGrid.kt:23-58`).
class LanguagePicker {
public:
    enum class Did : std::uint8_t { Nothing, Moved, Cancelled, Chosen };

    LanguagePicker() = default;
    LanguagePicker(const std::vector<Language> &list, const std::string &current,
                   bool allow_off = false, const std::string &off_label = std::string());

    const std::vector<Language> &options() const { return options_; }
    int ticked() const { return ticked_; }
    int at() const { return at_; }
    int cancelAt() const { return static_cast<int>(options_.size()); }
    bool onCancel() const { return at_ == cancelAt(); }
    bool onTicked() const { return !onCancel() && at_ == ticked_; }

    const std::string &chosen() const { return chosen_; }

    Did press(Word word);
    std::string saying(const Words &words) const;

private:
    std::vector<Language> options_;
    int ticked_ = 0;
    int at_ = 0;
    std::string chosen_;
};

// ------------------------------------------------------------------------------- Settings

class Settings {
public:
    enum class Did : std::uint8_t {
        Nothing,
        Moved,
        Went,
        SettingChanged,
        ClearHistory,
        RemoveDevice,
        RemoveOtherDevices,
        SignOutEverywhere,
        DeleteAccount,
        StepUpSubmitted,
    };

    enum class LangTarget : std::uint8_t { None, Audio, Subtitle };

    explicit Settings(const std::string &ui_language = "en");

    void setUiLanguage(const std::string &ui_language);
    void setPreferences(const Preferences &prefs);
    void setLanguages(const std::vector<Language> &languages);
    void setDevices(const std::vector<Device> &devices);
    void setAccount(const AccountInfo &account);

    int sectionIndex() const { return section_index_; }
    Section section() const;
    bool inRight() const { return right_; }
    int line() const { return line_; }
    int scrolledLines() const;

    bool pickingLanguage() const { return lang_target_ != LangTarget::None; }
    LangTarget languageTarget() const { return lang_target_; }
    const LanguagePicker &languagePicker() const { return lang_picker_; }

    bool confirming() const { return has_confirm_; }
    Action confirmAction() const { return confirm_action_; }
    int confirmAt() const { return confirm_at_; }
    const char *confirmPromptKey() const;
    const char *confirmYesKey() const;

    // 403 step-up identity confirmation for sensitive account/device mutations (`settings.confirm_identity`).
    void requestStepUp();
    // The server refused, or never answered, what the last press asked for. The word is drawn under
    // the page's title and said first, and the next press takes it away (`Settings.kt`).
    void refused();
    const char *refusedKey() const { return refused_ ? "error.no_server" : ""; }

    bool askingStepUp() const { return step_up_; }
    const char *stepUpPromptKey() const {
        return step_up_ ? "settings.confirm_identity" : "";
    }
    streams::keys::Keys &stepUpKeys() { return step_up_keys_; }
    const streams::keys::Keys &stepUpKeys() const { return step_up_keys_; }
    const std::string &stepUpPassword() const { return step_up_password_; }
    void forgetStepUpPassword() { step_up_password_.clear(); }

    const std::string &pendingDeviceId() const { return pending_device_id_; }
    const std::string &pendingDeviceName() const { return pending_device_name_; }

    const std::string &settingKey() const { return setting_key_; }
    const std::string &settingValue() const { return setting_value_; }
    bool historyCleared() const { return history_cleared_; }

    const Preferences &preferences() const { return prefs_; }
    SubtitlePreviewSpec subtitlePreview() const;

    std::vector<Row> rows(const Words &words, bool utc_dates = false) const;
    Did press(Word word, const Words &words = Words());
    std::string saying(const Words &words) const;

private:
    void clampLine(const Words &words);
    std::string hereSays(const Words &words) const;
    Did activateRow(const Row &row, const Words &words);
    Did executeConfirmed();
    void recordSubtitleStyle();

    std::string ui_language_ = "en";
    Preferences prefs_;
    std::vector<Language> languages_;
    std::vector<Device> devices_;
    AccountInfo account_;

    int section_index_ = 0;
    bool right_ = false;
    int line_ = 0;
    bool history_cleared_ = false;

    LangTarget lang_target_ = LangTarget::None;
    LanguagePicker lang_picker_;

    bool has_confirm_ = false;
    Action confirm_action_ = Action::None;
    int confirm_at_ = 1;
    std::string pending_device_id_;
    std::string pending_device_name_;

    bool refused_ = false;
    bool step_up_ = false;
    streams::keys::Keys step_up_keys_{std::string()};
    std::string step_up_password_;

    std::string setting_key_;
    std::string setting_value_;
};

} // namespace streams::settings

#endif // STREAMS_XBOX_SETTINGS_H
