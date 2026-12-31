#include "settings.h"

#include <algorithm>
#include <cctype>
#include <cstdio>

#include "days.h"

namespace streams::settings {
namespace {

std::string lowerAscii(const std::string &text) {
    std::string out = text;
    for (char &ch : out) {
        ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    }
    return out;
}

std::string trimSpaces(const std::string &text) {
    std::size_t from = 0;
    while (from < text.size() && std::isspace(static_cast<unsigned char>(text[from]))) {
        from += 1;
    }
    std::size_t to = text.size();
    while (to > from && std::isspace(static_cast<unsigned char>(text[to - 1]))) {
        to -= 1;
    }
    return text.substr(from, to - from);
}

std::string findLanguageName(const std::vector<Language> &languages, const std::string &code) {
    for (const Language &lang : languages) {
        if (lang.code == code) {
            return lang.name;
        }
    }
    return code;
}

std::string subtitleStyleJson(const std::string &size, const std::string &color,
                              const std::string &bg) {
    return "{\"size\":\"" + size + "\",\"color\":\"" + color + "\",\"background\":\"" + bg + "\"}";
}

} // namespace

std::string lookup(const Words &words, std::string_view key) {
    const auto found = words.find(std::string(key));
    return found == words.end() ? std::string() : found->second;
}

const char *sectionKey(Section section) {
    switch (section) {
        case Section::Playback: return "settings.playback";
        case Section::Languages: return "settings.languages";
        case Section::Subtitles: return "settings.subtitles";
        case Section::History: return "settings.history";
        case Section::Devices: return "settings.devices";
        case Section::Account: return "settings.account";
        case Section::About: return "settings.about";
    }
    return "settings.playback";
}

std::string formatSeenMs(std::int64_t ms, bool utc, const std::string &language,
                         const std::string &digits) {
    return streams::days::momentWords(ms, utc, language, digits);
}

namespace {

// Yellow in the three ways it is saved: the televisions write the first, the phones the second.
bool isYellow(const std::string &color) {
    const std::string low = lowerAscii(color);
    return low == "#ffff00" || low == "#ffd54f" || low == "yellow";
}

} // namespace

SubtitlePreviewSpec subtitlePreviewOf(const std::string &size, const std::string &color,
                                      const std::string &background) {
    SubtitlePreviewSpec spec;
    if (size == "0") {
        spec.font_size_ref = 26;
    } else if (size == "2") {
        spec.font_size_ref = 42;
    } else {
        spec.font_size_ref = 34;
    }
    spec.color_argb = isYellow(color) ? 0xFFFFFF00u : 0xFFFFFFFFu;
    // `SettingsRows.kt:221`: Color.Black.copy(alpha = 0.9f) -> round(0.9 * 255) = 230 (0xE6).
    spec.background_argb = background == "black" ? 0xE6000000u : 0x00000000u;
    return spec;
}

std::vector<Row> buildRows(Section section, const Words &words, const Preferences &prefs,
                           const std::vector<Language> &languages, const std::string &ui_language,
                           bool history_cleared, const std::vector<Device> &devices,
                           const AccountInfo &account, bool utc_dates) {
    const std::string on_word = lookup(words, "settings.on");
    const std::string off_word = lookup(words, "settings.off");

    switch (section) {
        case Section::Playback:
            return {
                {lookup(words, "settings.autoplay_next"),
                 prefs.autoplay_next ? on_word : off_word,
                 Action::FlipAutoplayNext,
                 {},
                 {},
                 false},
                {lookup(words, "settings.autoplay_previews"),
                 prefs.autoplay_previews ? on_word : off_word,
                 Action::FlipAutoplayPreviews,
                 {},
                 {},
                 false},
            };
        case Section::Languages: {
            const std::string effective_ui = ui_language.empty() ? std::string("en") : ui_language;
            const std::string &audio_code =
                prefs.audio_language.empty() ? effective_ui : prefs.audio_language;
            const std::string audio_name = findLanguageName(languages, audio_code);
            const std::string sub_name =
                prefs.subtitle_language.empty()
                    ? off_word
                    : findLanguageName(languages, prefs.subtitle_language);
            return {
                {lookup(words, "settings.audio_language"),
                 audio_name,
                 Action::PickAudioLanguage,
                 {},
                 {},
                 false},
                {lookup(words, "settings.subtitle_language"),
                 sub_name,
                 Action::PickSubtitleLanguage,
                 {},
                 {},
                 false},
            };
        }
        case Section::Subtitles: {
            std::string size_word;
            if (prefs.sub_size == "0") {
                size_word = lookup(words, "settings.size_small");
            } else if (prefs.sub_size == "2") {
                size_word = lookup(words, "settings.size_large");
            } else {
                size_word = lookup(words, "settings.size_medium");
            }
            const std::string color_word = isYellow(prefs.sub_color)
                                               ? lookup(words, "settings.color_yellow")
                                               : lookup(words, "settings.color_white");
            const std::string bg_word = prefs.sub_bg == "black"
                                            ? lookup(words, "settings.bg_black")
                                            : lookup(words, "settings.bg_none");
            return {
                {lookup(words, "settings.subtitle_size"),
                 size_word,
                 Action::CycleSubtitleSize,
                 {},
                 {},
                 false},
                {lookup(words, "settings.subtitle_color"),
                 color_word,
                 Action::CycleSubtitleColor,
                 {},
                 {},
                 false},
                {lookup(words, "settings.subtitle_background"),
                 bg_word,
                 Action::CycleSubtitleBackground,
                 {},
                 {},
                 false},
            };
        }
        case Section::History:
            return {
                {lookup(words, "settings.clear_history"),
                 history_cleared ? lookup(words, "settings.cleared") : std::string(),
                 Action::AskClearHistory,
                 {},
                 {},
                 false},
            };
        case Section::Devices: {
            std::vector<Row> out;
            out.reserve(devices.size() + 1);
            const std::string effective_ui = ui_language.empty() ? std::string("en") : ui_language;
            const std::string digits = lookup(words, "language.digits");
            for (const Device &device : devices) {
                const std::string tag =
                    device.current ? (" \xC2\xB7 " + lookup(words, "settings.device_current"))
                                   : std::string();
                const std::string label = device.name + " (" + device.device_class + ")" + tag;
                const std::string seen_text =
                    formatSeenMs(device.last_seen_ms, utc_dates, effective_ui, digits);
                const Action act = device.current ? Action::None : Action::AskRemoveDevice;
                out.push_back({label, seen_text, act, device.id, device.name, false});
            }
            out.push_back({lookup(words, "settings.devices_sign_out_others"),
                           std::string(),
                           Action::AskRemoveOtherDevices,
                           {},
                           {},
                           false});
            return out;
        }
        case Section::Account: {
            std::string full_name;
            if (!account.first_name.empty() && !account.last_name.empty()) {
                full_name = account.first_name + " " + account.last_name;
            } else {
                full_name = account.first_name + account.last_name;
            }
            full_name = trimSpaces(full_name);
            return {
                {lookup(words, "settings.account_email"), account.email, Action::None, {}, {}, false},
                {lookup(words, "settings.account_name"), full_name, Action::None, {}, {}, false},
                {lookup(words, "settings.delete_account"),
                 std::string(),
                 Action::AskDeleteAccount,
                 {},
                 {},
                 true},
            };
        }
        case Section::About:
            return {
                {lookup(words, "settings.sign_out_everywhere"),
                 std::string(),
                 Action::AskSignOutEverywhere,
                 {},
                 {},
                 false},
            };
    }
    return {};
}

// ------------------------------------------------------------------------------- LanguagePicker

LanguagePicker::LanguagePicker(const std::vector<Language> &list, const std::string &current,
                               bool allow_off, const std::string &off_label) {
    if (allow_off) {
        options_.push_back(Language{std::string(), off_label, false});
    }
    options_.insert(options_.end(), list.begin(), list.end());
    ticked_ = 0;
    for (std::size_t index = 0; index < options_.size(); ++index) {
        if (options_[index].code == current) {
            ticked_ = static_cast<int>(index);
            break;
        }
    }
    at_ = ticked_;
}

// `EditSteps.kt:199-216` and `EditSteps.swift:225-241` branch for branch.
LanguagePicker::Did LanguagePicker::press(Word word) {
    const int count = static_cast<int>(options_.size());
    const int cancel_at = count;
    switch (word) {
        case Word::Up:
            if (at_ == cancel_at) {
                if (count == 0) {
                    return Did::Nothing;
                }
                at_ = std::min(GridLines, count) - 1;
                return Did::Moved;
            }
            if (at_ % GridLines > 0) {
                at_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (at_ == cancel_at) {
                return Did::Nothing;
            }
            if (at_ % GridLines == GridLines - 1 || at_ == count - 1) {
                at_ = cancel_at;
                return Did::Moved;
            }
            at_ += 1;
            return Did::Moved;
        case Word::Left:
            // Left from the first column, or from Cancel, leaves the languages unchanged.
            if (at_ != cancel_at && at_ >= GridLines) {
                at_ -= GridLines;
                return Did::Moved;
            }
            return Did::Cancelled;
        case Word::Right:
            if (at_ != cancel_at && at_ + GridLines <= count - 1) {
                at_ += GridLines;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Ok:
            if (at_ >= 0 && at_ < count) {
                chosen_ = options_[static_cast<std::size_t>(at_)].code;
                return Did::Chosen;
            }
            return Did::Cancelled;
        case Word::Back:
            return Did::Cancelled;
        default:
            return Did::Nothing;
    }
    return Did::Nothing;
}

std::string LanguagePicker::saying(const Words &words) const {
    if (onCancel()) {
        return lookup(words, "common.cancel");
    }
    if (at_ < 0 || static_cast<std::size_t>(at_) >= options_.size()) {
        return std::string();
    }
    const std::string &name = options_[static_cast<std::size_t>(at_)].name;
    if (at_ == ticked_) {
        const std::string chosen_word = lookup(words, "say.chosen");
        if (!chosen_word.empty()) {
            return name + ", " + chosen_word;
        }
    }
    return name;
}

// ------------------------------------------------------------------------------- Settings

Settings::Settings(const std::string &ui_language)
    : ui_language_(ui_language.empty() ? std::string("en") : ui_language) {}

void Settings::setUiLanguage(const std::string &ui_language) {
    ui_language_ = ui_language.empty() ? std::string("en") : ui_language;
}

void Settings::setPreferences(const Preferences &prefs) { prefs_ = prefs; }

void Settings::setLanguages(const std::vector<Language> &languages) { languages_ = languages; }

void Settings::setDevices(const std::vector<Device> &devices) {
    devices_ = devices;
    clampLine(Words());
}

void Settings::setAccount(const AccountInfo &account) { account_ = account; }

Section Settings::section() const { return static_cast<Section>(section_index_); }

int Settings::scrolledLines() const { return std::max(0, line_ - 7); }

void Settings::clampLine(const Words &words) {
    const std::vector<Row> list = rows(words);
    if (list.empty()) {
        line_ = 0;
        right_ = false;
    } else if (line_ >= static_cast<int>(list.size())) {
        line_ = static_cast<int>(list.size()) - 1;
    }
}

const char *Settings::confirmPromptKey() const {
    switch (confirm_action_) {
        case Action::AskClearHistory: return "settings.clear_history.ask";
        case Action::AskRemoveDevice: return "settings.device_remove.ask";
        case Action::AskRemoveOtherDevices: return "settings.devices_sign_out_others.ask";
        case Action::AskSignOutEverywhere: return "settings.sign_out_everywhere.ask";
        case Action::AskDeleteAccount: return "settings.delete_account.ask";
        default: return "";
    }
}

const char *Settings::confirmYesKey() const {
    switch (confirm_action_) {
        case Action::AskClearHistory: return "settings.clear_history";
        case Action::AskRemoveDevice: return "settings.device_remove";
        case Action::AskRemoveOtherDevices: return "settings.devices_sign_out_others";
        case Action::AskSignOutEverywhere: return "settings.sign_out_everywhere";
        case Action::AskDeleteAccount: return "settings.delete_account";
        default: return "";
    }
}

void Settings::requestStepUp() {
    step_up_ = true;
    step_up_password_.clear();
    step_up_keys_.hold(std::string());
}

void Settings::refused() {
    refused_ = true;
    history_cleared_ = false;
}

SubtitlePreviewSpec Settings::subtitlePreview() const {
    return subtitlePreviewOf(prefs_.sub_size, prefs_.sub_color, prefs_.sub_bg);
}

std::vector<Row> Settings::rows(const Words &words, bool utc_dates) const {
    return buildRows(section(), words, prefs_, languages_, ui_language_, history_cleared_,
                     devices_, account_, utc_dates);
}

void Settings::recordSubtitleStyle() {
    setting_key_ = "subtitle_style";
    setting_value_ = subtitleStyleJson(prefs_.sub_size, prefs_.sub_color, prefs_.sub_bg);
}

Settings::Did Settings::executeConfirmed() {
    const Action action = confirm_action_;
    has_confirm_ = false;
    confirm_action_ = Action::None;
    switch (action) {
        case Action::AskClearHistory:
            history_cleared_ = true;
            return Did::ClearHistory;
        case Action::AskRemoveDevice:
            return Did::RemoveDevice;
        case Action::AskRemoveOtherDevices:
            return Did::RemoveOtherDevices;
        case Action::AskSignOutEverywhere:
            return Did::SignOutEverywhere;
        case Action::AskDeleteAccount:
            return Did::DeleteAccount;
        default:
            return Did::Nothing;
    }
}

Settings::Did Settings::activateRow(const Row &row, const Words &words) {
    switch (row.action) {
        case Action::None:
            return Did::Nothing;
        case Action::FlipAutoplayNext:
            prefs_.autoplay_next = !prefs_.autoplay_next;
            setting_key_ = "autoplay_next";
            setting_value_ = prefs_.autoplay_next ? "true" : "false";
            return Did::SettingChanged;
        case Action::FlipAutoplayPreviews:
            prefs_.autoplay_previews = !prefs_.autoplay_previews;
            setting_key_ = "autoplay_previews";
            setting_value_ = prefs_.autoplay_previews ? "true" : "false";
            return Did::SettingChanged;
        case Action::PickAudioLanguage: {
            lang_target_ = LangTarget::Audio;
            const std::string &current =
                prefs_.audio_language.empty() ? ui_language_ : prefs_.audio_language;
            lang_picker_ = LanguagePicker(languages_, current, false);
            return Did::Moved;
        }
        case Action::PickSubtitleLanguage: {
            lang_target_ = LangTarget::Subtitle;
            lang_picker_ = LanguagePicker(languages_, prefs_.subtitle_language, true,
                                          lookup(words, "settings.off"));
            return Did::Moved;
        }
        case Action::CycleSubtitleSize:
            if (prefs_.sub_size == "0") {
                prefs_.sub_size = "1";
            } else if (prefs_.sub_size == "1") {
                prefs_.sub_size = "2";
            } else {
                prefs_.sub_size = "0";
            }
            recordSubtitleStyle();
            return Did::SettingChanged;
        case Action::CycleSubtitleColor:
            prefs_.sub_color = isYellow(prefs_.sub_color) ? "#ffffff" : "#ffff00";
            recordSubtitleStyle();
            return Did::SettingChanged;
        case Action::CycleSubtitleBackground:
            prefs_.sub_bg = prefs_.sub_bg == "black" ? "none" : "black";
            recordSubtitleStyle();
            return Did::SettingChanged;
        case Action::AskClearHistory:
        case Action::AskRemoveDevice:
        case Action::AskRemoveOtherDevices:
        case Action::AskSignOutEverywhere:
        case Action::AskDeleteAccount:
            has_confirm_ = true;
            confirm_action_ = row.action;
            confirm_at_ = 1;
            pending_device_id_ = row.target_id;
            pending_device_name_ = row.target_name;
            return Did::Moved;
    }
    return Did::Nothing;
}

Settings::Did Settings::press(Word word, const Words &words) {
    forgetStepUpPassword();
    refused_ = false;

    if (step_up_) {
        const streams::keys::Did typed = step_up_keys_.press(word);
        switch (typed) {
            case streams::keys::Did::Went:
                step_up_ = false;
                step_up_keys_.hold(std::string());
                return Did::Moved;
            case streams::keys::Did::Done:
                if (step_up_keys_.text().empty()) {
                    step_up_ = false;
                    return Did::Moved;
                }
                step_up_password_ = step_up_keys_.text();
                step_up_keys_.hold(std::string());
                step_up_ = false;
                return Did::StepUpSubmitted;
            case streams::keys::Did::Moved:
            case streams::keys::Did::Typed:
            case streams::keys::Did::Turned:
                return Did::Moved;
            case streams::keys::Did::Above:
            case streams::keys::Did::Nothing:
                return Did::Nothing;
        }
        return Did::Nothing;
    }
    if (lang_target_ != LangTarget::None) {
        const LanguagePicker::Did picked = lang_picker_.press(word);
        if (picked == LanguagePicker::Did::Moved) {
            return Did::Moved;
        }
        if (picked == LanguagePicker::Did::Nothing) {
            return Did::Nothing;
        }
        const LangTarget target = lang_target_;
        lang_target_ = LangTarget::None;
        if (picked == LanguagePicker::Did::Cancelled) {
            return Did::Moved;
        }
        const std::string chosen = lang_picker_.chosen();
        if (target == LangTarget::Audio) {
            prefs_.audio_language = chosen;
            setting_key_ = "audio_language";
            setting_value_ = chosen;
        } else {
            prefs_.subtitle_language = chosen;
            setting_key_ = "subtitle_language";
            setting_value_ = chosen;
        }
        return Did::SettingChanged;
    }

    if (has_confirm_) {
        switch (word) {
            case Word::Up:
                if (confirm_at_ > 0) {
                    confirm_at_ -= 1;
                    return Did::Moved;
                }
                return Did::Nothing;
            case Word::Down:
                if (confirm_at_ < 1) {
                    confirm_at_ += 1;
                    return Did::Moved;
                }
                return Did::Nothing;
            case Word::Ok:
                if (confirm_at_ == 0) {
                    return executeConfirmed();
                }
                has_confirm_ = false;
                confirm_action_ = Action::None;
                return Did::Moved;
            case Word::Back:
            case Word::Left:
                has_confirm_ = false;
                confirm_action_ = Action::None;
                return Did::Moved;
            case Word::Right:
            default:
                return Did::Nothing;
        }
        return Did::Nothing;
    }

    const std::vector<Row> list = rows(words);
    if (line_ >= static_cast<int>(list.size()) && !list.empty()) {
        line_ = static_cast<int>(list.size()) - 1;
    }

    if (word == Word::Back && right_) {
        right_ = false;
        return Did::Moved;
    }
    if (word == Word::Back) {
        return Did::Went;
    }
    if (right_ && word == Word::Left) {
        right_ = false;
        return Did::Moved;
    }
    if (word == Word::Left) {
        // On the sections column, the left edge of the page, Left goes back.
        return Did::Went;
    }
    if (right_ && word == Word::Up) {
        if (line_ > 0) {
            line_ -= 1;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if (right_ && word == Word::Down) {
        if (line_ + 1 < static_cast<int>(list.size())) {
            line_ += 1;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if (right_ && word == Word::Ok) {
        if (line_ >= 0 && static_cast<std::size_t>(line_) < list.size()) {
            return activateRow(list[static_cast<std::size_t>(line_)], words);
        }
        return Did::Nothing;
    }
    if (word == Word::Up) {
        if (section_index_ > 0) {
            section_index_ -= 1;
            line_ = 0;
            history_cleared_ = false;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if (word == Word::Down) {
        if (section_index_ + 1 < SectionCount) {
            section_index_ += 1;
            line_ = 0;
            history_cleared_ = false;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if ((word == Word::Right || word == Word::Ok) && !list.empty()) {
        right_ = true;
        return Did::Moved;
    }
    return Did::Nothing;
}

std::string Settings::saying(const Words &words) const {
    const std::string here = hereSays(words);
    const std::string why = refused_ ? lookup(words, refusedKey()) : std::string();
    if (why.empty() || here.empty()) {
        return why + here;
    }
    return why + "\n" + here;
}

std::string Settings::hereSays(const Words &words) const {
    if (step_up_) {
        return lookup(words, "settings.confirm_identity");
    }
    if (lang_target_ != LangTarget::None) {
        return lang_picker_.saying(words);
    }
    if (has_confirm_) {
        return confirm_at_ == 1 ? lookup(words, "common.cancel") : lookup(words, confirmYesKey());
    }
    if (right_) {
        const std::vector<Row> list = rows(words);
        if (line_ >= 0 && static_cast<std::size_t>(line_) < list.size()) {
            const Row &row = list[static_cast<std::size_t>(line_)];
            return row.value.empty() ? row.label : (row.label + ", " + row.value);
        }
        return std::string();
    }
    return lookup(words, sectionKey(section()));
}

} // namespace streams::settings
