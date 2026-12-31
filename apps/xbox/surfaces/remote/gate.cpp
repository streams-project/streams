#include "gate.h"

#include <algorithm>

#include "days.h"

namespace streams::gate {
namespace {

std::string trimmed(const std::string &text) {
    std::size_t from = 0;
    while (from < text.size() && text[from] == ' ') {
        from += 1;
    }
    std::size_t to = text.size();
    while (to > from && text[to - 1] == ' ') {
        to -= 1;
    }
    return text.substr(from, to - from);
}

int codePointCount(const std::string &text) {
    int count = 0;
    for (unsigned char ch : text) {
        if ((ch & 0xC0u) != 0x80u) {
            count += 1;
        }
    }
    return count;
}

std::string takeCodePoints(const std::string &text, int max_points) {
    if (max_points <= 0) {
        return std::string();
    }
    int count = 0;
    std::size_t at = 0;
    while (at < text.size()) {
        if ((static_cast<unsigned char>(text[at]) & 0xC0u) != 0x80u) {
            if (count == max_points) {
                break;
            }
            count += 1;
        }
        at += 1;
    }
    return text.substr(0, at);
}

std::string fillToken(const std::string &pattern, const std::string &token,
                      const std::string &value) {
    std::string out = pattern;
    std::size_t at = 0;
    while ((at = out.find(token, at)) != std::string::npos) {
        out.replace(at, token.size(), value);
        at += value.size();
    }
    return out;
}

std::string fillAge(const std::string &pattern, const std::string &age) {
    return fillToken(pattern, "{age}", age);
}

} // namespace

// ------------------------------------------------------------------------------- FeatureItem

std::string FeatureItem::lineText(const streams::settings::Words &words,
                                  const std::string &language,
                                  const std::string &today) const {
    if (line_kind == "ranked" && has_rank && rank > 0) {
        const bool is_series = media == "tv" || key.rfind("tv:", 0) == 0;
        const std::string pattern =
            streams::settings::lookup(words, is_series ? "gate.ranked.series" : "gate.ranked.films");
        return fillToken(pattern, "{rank}", std::to_string(rank));
    }
    if (line_kind == "coming" && !date.empty()) {
        const std::string pattern = streams::settings::lookup(words, "gate.coming");
        const std::string formatted = streams::days::comingDayWords(
            date, language, streams::settings::lookup(words, "language.digits"), today);
        if (pattern.empty() || formatted.empty()) {
            return std::string();
        }
        return fillToken(pattern, "{date}", "\u2068" + formatted + "\u2069");
    }
    if (line_kind == "seasons_coming" && !date.empty()) {
        const std::string pattern = streams::settings::lookup(words, "gate.seasons_coming");
        const std::string formatted = streams::days::comingDayWords(
            date, language, streams::settings::lookup(words, "language.digits"), today);
        if (pattern.empty() || formatted.empty()) {
            return std::string();
        }
        return fillToken(pattern, "{date}", "\u2068" + formatted + "\u2069");
    }
    return std::string();
}

// ------------------------------------------------------------------------------- ProfileMenu

ProfileMenu::ProfileMenu(const Person &current, const std::vector<Person> &all, bool can_exit) {
    entries_.push_back(Entry{EntryKind::Switch, current});
    for (const Person &person : all) {
        if (person.id != current.id) {
            entries_.push_back(Entry{EntryKind::Other, person});
        }
    }
    if (!current.kids) {
        entries_.push_back(Entry{EntryKind::Settings, Person()});
    }
    entries_.push_back(Entry{EntryKind::Help, Person()});
    if (can_exit) {
        entries_.push_back(Entry{EntryKind::Exit, Person()});
    }
}

const ProfileMenu::Entry *ProfileMenu::current() const {
    if (at_ < 0 || static_cast<std::size_t>(at_) >= entries_.size()) {
        return nullptr;
    }
    return &entries_[static_cast<std::size_t>(at_)];
}

ProfileMenu::MenuDid ProfileMenu::press(Word word) {
    has_picked_ = false;
    switch (word) {
        case Word::Up:
            if (at_ > 0) {
                at_ -= 1;
                return MenuDid::Moved;
            }
            return MenuDid::Nothing;
        case Word::Down:
            if (at_ + 1 < static_cast<int>(entries_.size())) {
                at_ += 1;
                return MenuDid::Moved;
            }
            return MenuDid::Nothing;
        case Word::Back:
        case Word::Left:
            return MenuDid::Went;
        case Word::Ok: {
            const Entry *entry = current();
            if (entry == nullptr) {
                return MenuDid::Nothing;
            }
            switch (entry->kind) {
                case EntryKind::Switch: return MenuDid::SwitchProfiles;
                case EntryKind::Other:
                    has_picked_ = true;
                    picked_ = entry->person;
                    return MenuDid::PickProfile;
                case EntryKind::Settings: return MenuDid::OpenSettings;
                case EntryKind::Help: return MenuDid::OpenHelp;
                case EntryKind::Exit: return MenuDid::ExitApp;
            }
            return MenuDid::Nothing;
        }
        case Word::Right:
        default:
            return MenuDid::Nothing;
    }
    return MenuDid::Nothing;
}

std::string ProfileMenu::saying(const streams::settings::Words &words,
                                const std::string &brand) const {
    const Entry *entry = current();
    if (entry == nullptr) {
        return std::string();
    }
    switch (entry->kind) {
        case EntryKind::Switch: return streams::settings::lookup(words, "menu.switch");
        case EntryKind::Other: return entry->person.name;
        case EntryKind::Settings: return streams::settings::lookup(words, "menu.settings");
        case EntryKind::Help: return streams::settings::lookup(words, "menu.help");
        case EntryKind::Exit: {
            const std::string raw = streams::settings::lookup(words, "menu.exit");
            return brand.empty() ? raw : fillToken(raw, "{brand}", brand);
        }
    }
    return std::string();
}

// ------------------------------------------------------------------------------- Pin

Pin::Pin(int digits) : digits_(static_cast<std::size_t>(std::max(digits, 1)), 0) {}

int Pin::digit(int index) const {
    if (index < 0 || static_cast<std::size_t>(index) >= digits_.size()) {
        return -1;
    }
    return digits_[static_cast<std::size_t>(index)];
}

std::string Pin::value() const {
    std::string out;
    out.reserve(digits_.size());
    for (int digit : digits_) {
        out.push_back(static_cast<char>('0' + digit));
    }
    return out;
}

// Only a 403 says that the PIN was wrong (`pinRefusal` in `PinPanel.kt`).
void Pin::answered(int status) {
    asking_ = false;
    refused_ = status >= 200 && status <= 299 ? nullptr
               : status == 0                  ? "error.no_server"
               : status == 403                ? "error.pin_wrong"
               : status == 429                ? "error.rate_limited"
                                              : "error.try_again";
}

// A translation of `PinPanel.kt:97-111` branch for branch and in the same order.
Did Pin::press(Word word) {
    const int last = digits() - 1;
    switch (word) {
        case Word::Left:
            // `:99`. Left past the first digit goes back, as Back does: note 187's "PIN: Left at
            // the first digit goes back".
            if (at_ > 0) {
                at_ -= 1;
                return Did::Moved;
            }
            return Did::Went;
        case Word::Right:
            // `:100`.
            if (at_ < last) {
                at_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Up:
            // `:101-104`. Every digit is a wheel, so the ends do not stop it.
            digits_[static_cast<std::size_t>(at_)] = (digits_[static_cast<std::size_t>(at_)] + 1) % 10;
            refused_ = nullptr;
            return Did::Moved;
        case Word::Down:
            // `:105-108`.
            digits_[static_cast<std::size_t>(at_)] = (digits_[static_cast<std::size_t>(at_)] + 9) % 10;
            refused_ = nullptr;
            return Did::Moved;
        case Word::Ok:
            // `:109`, and `:80-81`'s guard with it: a held A sends once.
            if (asking_) {
                return Did::Nothing;
            }
            asking_ = true;
            return Did::Asks;
        case Word::Back:
            // `:110`.
            return Did::Went;
        default:
            return Did::Nothing;
    }
}

// ------------------------------------------------------------------------------- PictureRows

std::vector<AvatarRow> avatarRowsOf(const std::vector<AvatarRow> &sets,
                                    const std::string &history_label,
                                    const std::string &worn_avatar_path) {
    if (worn_avatar_path.empty() || worn_avatar_path[0] != '/') {
        return sets;
    }
    std::vector<AvatarRow> out;
    out.reserve(sets.size() + 1);
    if (!sets.empty()) {
        out.push_back(sets[0]);
    }
    out.push_back(AvatarRow{history_label, {worn_avatar_path}});
    for (std::size_t index = 1; index < sets.size(); ++index) {
        out.push_back(sets[index]);
    }
    return out;
}

void PictureFocus::reset() {
    row_ = 0;
    columns_.clear();
}

int PictureFocus::column(int of_row) const {
    const auto found = columns_.find(of_row);
    return found == columns_.end() ? 0 : found->second;
}

std::string PictureFocus::chosen(const std::vector<AvatarRow> &rows) const {
    if (row_ < 0 || static_cast<std::size_t>(row_) >= rows.size()) {
        return std::string();
    }
    const std::vector<std::string> &pics = rows[static_cast<std::size_t>(row_)].pictures;
    const int col = column(row_);
    if (col < 0 || static_cast<std::size_t>(col) >= pics.size()) {
        return std::string();
    }
    return pics[static_cast<std::size_t>(col)];
}

Did PictureFocus::press(Word word, const std::vector<AvatarRow> &rows) {
    if (rows.empty()) {
        return Did::Nothing;
    }
    const int col = column(row_);
    switch (word) {
        case Word::Up:
            if (row_ > 0) {
                row_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (row_ + 1 < static_cast<int>(rows.size())) {
                row_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Left:
            if (col > 0) {
                columns_[row_] = col - 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Right:
            if (row_ >= 0 && static_cast<std::size_t>(row_) < rows.size() &&
                col + 1 < static_cast<int>(rows[static_cast<std::size_t>(row_)].pictures.size())) {
                columns_[row_] = col + 1;
                return Did::Moved;
            }
            return Did::Nothing;
        default:
            return Did::Nothing;
    }
}

// ------------------------------------------------------------------------------- EditLock

EditLock::EditLock(const Person &person, int pin_digits)
    : person_(person), pin_digits_(std::max(pin_digits, 1)) {
    beginDigits();
}

void EditLock::beginDigits() {
    digits_.assign(static_cast<std::size_t>(pin_digits_), 0);
    at_ = 0;
}

int EditLock::digit(int index) const {
    if (index < 0 || static_cast<std::size_t>(index) >= digits_.size()) {
        return -1;
    }
    return digits_[static_cast<std::size_t>(index)];
}

std::string EditLock::pinValue() const {
    std::string out;
    out.reserve(digits_.size());
    for (int d : digits_) {
        out.push_back(static_cast<char>('0' + d));
    }
    return out;
}

std::string EditLock::bullets() const {
    const int count = codePointCount(keys_.text());
    std::string out;
    out.reserve(static_cast<std::size_t>(count) * 3);
    for (int i = 0; i < count; ++i) {
        out += "\xE2\x80\xA2";
    }
    return out;
}

void EditLock::forget() {
    password_.clear();
    first_pin_.clear();
    new_pin_.clear();
}

Did EditLock::press(Word word) {
    if (step_ == LockStep::Password) {
        password_.clear();
        if (busy_) {
            return word == Word::Back ? Did::Went : Did::Nothing;
        }
        const streams::keys::Did did = keys_.press(word);
        switch (did) {
            case streams::keys::Did::Above:
            case streams::keys::Did::Nothing:
                return Did::Nothing;
            case streams::keys::Did::Went:
                keys_.hold(std::string());
                forget();
                return Did::Went;
            case streams::keys::Did::Done: {
                const std::string chosen = keys_.text();
                keys_.hold(std::string());
                if (chosen.empty()) {
                    refused_ = true;
                    return Did::Moved;
                }
                password_ = chosen;
                busy_ = true;
                return Did::ConfirmPassword;
            }
            case streams::keys::Did::Moved:
            case streams::keys::Did::Typed:
            case streams::keys::Did::Turned:
                return Did::Moved;
        }
        return Did::Nothing;
    }

    // `LockStep::First` / `LockStep::Second`: `LockSteps.kt:146-173`.
    // Notice `Left` stops at digit 0 here (unlike `PinPanel` where `Left` at 0 leaves).
    const int count = static_cast<int>(digits_.size());
    switch (word) {
        case Word::Left:
            if (at_ > 0) {
                at_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Right:
            if (at_ < count - 1) {
                at_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Up:
            digits_[static_cast<std::size_t>(at_)] =
                (digits_[static_cast<std::size_t>(at_)] + 1) % 10;
            mismatch_ = false;
            return Did::Moved;
        case Word::Down:
            digits_[static_cast<std::size_t>(at_)] =
                (digits_[static_cast<std::size_t>(at_)] + 9) % 10;
            mismatch_ = false;
            return Did::Moved;
        case Word::Ok: {
            if (busy_) {
                return Did::Nothing;
            }
            const std::string entered = pinValue();
            if (step_ == LockStep::First) {
                first_pin_ = entered;
                mismatch_ = false;
                step_ = LockStep::Second;
                beginDigits();
                return Did::Moved;
            }
            if (entered != first_pin_) {
                first_pin_.clear();
                mismatch_ = true;
                step_ = LockStep::First;
                beginDigits();
                return Did::Moved;
            }
            busy_ = true;
            clearing_pin_ = false;
            new_pin_ = entered;
            return Did::SavePin;
        }
        case Word::Back:
            forget();
            return Did::Went;
        default:
            return Did::Nothing;
    }
    return Did::Nothing;
}

Did EditLock::passwordConfirmed(bool ok) {
    busy_ = false;
    password_.clear();
    if (!ok) {
        refused_ = true;
        return Did::Moved;
    }
    if (person_.has_pin) {
        busy_ = true;
        clearing_pin_ = true;
        new_pin_.clear();
        return Did::SavePin;
    }
    refused_ = false;
    step_ = LockStep::First;
    beginDigits();
    return Did::Moved;
}

Did EditLock::pinSaved(bool ok) {
    busy_ = false;
    if (!ok) {
        refused_ = true;
        return Did::Moved;
    }
    person_.has_pin = !clearing_pin_;
    forget();
    return Did::Edit;
}

// ------------------------------------------------------------------------------- AddProfile

AddProfile::AddProfile(int name_max) : name_max_(std::max(name_max, 1)) {}

std::string AddProfile::previewName() const {
    const std::string clean = trimmed(keys_.text());
    return clean.empty() ? std::string("+") : keys_.text();
}

bool AddProfile::previewKids() const { return step_ == AddStep::Kids && kids_at_ == 1; }

Did AddProfile::press(Word word) {
    if (step_ == AddStep::Name) {
        const streams::keys::Did did = keys_.press(word);
        if (codePointCount(keys_.text()) > name_max_) {
            keys_.hold(takeCodePoints(keys_.text(), name_max_));
        }
        switch (did) {
            case streams::keys::Did::Above:
            case streams::keys::Did::Nothing:
                return Did::Nothing;
            case streams::keys::Did::Went:
                return Did::Went;
            case streams::keys::Did::Done: {
                const std::string clean = trimmed(keys_.text());
                if (clean.empty()) {
                    refused_ = true;
                    nameless_ = true;
                    return Did::Moved;
                }
                keys_.hold(takeCodePoints(clean, name_max_));
                refused_ = false;
                step_ = AddStep::Kids;
                kids_at_ = 0;
                return Did::Moved;
            }
            case streams::keys::Did::Moved:
            case streams::keys::Did::Typed:
            case streams::keys::Did::Turned:
                return Did::Moved;
        }
        return Did::Nothing;
    }

    // `AddStep::Kids`: `AddProfile.kt:169-178`, `AddProfile.swift:114-122`.
    switch (word) {
        case Word::Up:
            if (kids_at_ > 0) {
                kids_at_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (kids_at_ < 1) {
                kids_at_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Ok:
            if (busy_) {
                return Did::Nothing;
            }
            busy_ = true;
            pending_name_ = takeCodePoints(trimmed(keys_.text()), name_max_);
            pending_kids_ = (kids_at_ == 1);
            return Did::CreateProfile;
        case Word::Back:
            // Return to Name step with the typed name intact instead of discarding the wizard.
            step_ = AddStep::Name;
            return Did::Moved;
        default:
            return Did::Nothing;
    }
}

Did AddProfile::answered(bool ok) {
    busy_ = false;
    if (!ok) {
        refused_ = true;
        nameless_ = false;
        step_ = AddStep::Name;
        return Did::Moved;
    }
    return Did::Went;
}

// ------------------------------------------------------------------------------- EditProfile

EditProfile::EditProfile(const Person &person, int pin_digits, const std::string &ui_language)
    : person_(person),
      pin_digits_(std::max(pin_digits, 1)),
      ui_language_(ui_language.empty() ? std::string("en") : ui_language),
      name_keys_(person.name),
      lock_(person, pin_digits_) {}

void EditProfile::setLanguages(const std::vector<streams::settings::Language> &languages) {
    languages_ = languages;
}

void EditProfile::rebuildAvatarRows() {
    avatar_rows_ = avatarRowsOf(raw_sets_, history_label_, person_.avatar);
}

void EditProfile::setAvatarSets(const std::vector<AvatarRow> &sets,
                                const std::string &history_label) {
    raw_sets_ = sets;
    history_label_ = history_label;
    rebuildAvatarRows();
    clampMenu();
}

void EditProfile::setAgeRating(const std::string &age_rating) { age_rating_ = age_rating; }

void EditProfile::setUiLanguage(const std::string &ui_language) {
    ui_language_ = ui_language.empty() ? std::string("en") : ui_language;
}

std::vector<EditProfile::EditStep> EditProfile::menuLines() const {
    std::vector<EditStep> out;
    out.push_back(EditStep::Name);
    if (!raw_sets_.empty()) {
        out.push_back(EditStep::Icon);
    }
    out.push_back(EditStep::Language);
    out.push_back(EditStep::Lock);
    if (!person_.main) {
        out.push_back(EditStep::Delete);
    }
    return out;
}

void EditProfile::clampMenu() {
    const int last = static_cast<int>(menuLines().size());
    if (menu_at_ > last) {
        menu_at_ = last;
    }
    if (menu_at_ < 0) {
        menu_at_ = 0;
    }
}

bool EditProfile::onDonePill() const {
    return menu_at_ == static_cast<int>(menuLines().size());
}

std::string EditProfile::languageName() const {
    const std::string &code = person_.language.empty() ? ui_language_ : person_.language;
    for (const streams::settings::Language &lang : languages_) {
        if (lang.code == code) {
            return lang.name;
        }
    }
    return std::string();
}

EditProfile::AgeNote EditProfile::ageNote(const streams::settings::Words &words) const {
    const std::string key = person_.kids ? std::string("kids") : age_rating_;
    const std::string chip_key = "profile.age." + key;
    const std::string help_key = "profile.age." + key + ".help";

    AgeNote note;
    note.chip = streams::settings::lookup(words, chip_key);
    if (note.chip.empty()) {
        note.chip = fillAge(streams::settings::lookup(words, "profile.age.limit"), age_rating_);
    }
    note.help = streams::settings::lookup(words, help_key);
    if (note.help.empty()) {
        note.help = streams::settings::lookup(words, "profile.age.limit.help");
    }
    note.top_ref = menuLines().size() > 4 ? 750 : 690;
    return note;
}

Did EditProfile::press(Word word) {
    // What was refused is said until the next press, as on the other televisions.
    refused_ = false;
    nameless_ = false;
    switch (step_) {
        case EditStep::Menu:
        case EditStep::Delete: {
            if (asking_delete_) {
                switch (word) {
                    case Word::Up:
                        if (delete_at_ > 0) {
                            delete_at_ -= 1;
                            return Did::Moved;
                        }
                        return Did::Nothing;
                    case Word::Down:
                        if (delete_at_ < 1) {
                            delete_at_ += 1;
                            return Did::Moved;
                        }
                        return Did::Nothing;
                    case Word::Ok:
                        if (delete_at_ == 0) {
                            if (busy_) {
                                return Did::Nothing;
                            }
                            busy_ = true;
                            return Did::DeleteProfile;
                        }
                        asking_delete_ = false;
                        return Did::Moved;
                    case Word::Back:
                    case Word::Left:
                        asking_delete_ = false;
                        return Did::Moved;
                    default:
                        return Did::Nothing;
                }
            }
            const std::vector<EditStep> lines = menuLines();
            const int done_at = static_cast<int>(lines.size());
            switch (word) {
                case Word::Up:
                    if (menu_at_ > 0) {
                        menu_at_ -= 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Down:
                    if (menu_at_ < done_at) {
                        menu_at_ += 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Ok: {
                    if (menu_at_ >= done_at) {
                        return Did::Went;
                    }
                    const EditStep chosen = lines[static_cast<std::size_t>(menu_at_)];
                    if (chosen == EditStep::Delete) {
                        asking_delete_ = true;
                        delete_at_ = 1;
                        return Did::Moved;
                    }
                    step_ = chosen;
                    if (chosen == EditStep::Name) {
                        name_keys_ = streams::keys::Keys(person_.name);
                    } else if (chosen == EditStep::Icon) {
                        rebuildAvatarRows();
                        icon_focus_.reset();
                    } else if (chosen == EditStep::Language) {
                        const std::string &current =
                            person_.language.empty() ? ui_language_ : person_.language;
                        lang_picker_ = streams::settings::LanguagePicker(languages_, current, false);
                    } else if (chosen == EditStep::Lock) {
                        lock_ = EditLock(person_, pin_digits_);
                    }
                    return Did::Moved;
                }
                case Word::Back:
                case Word::Left:
                    return Did::Went;
                default:
                    return Did::Nothing;
            }
        }
        case EditStep::Name: {
            const streams::keys::Did did = name_keys_.press(word);
            switch (did) {
                case streams::keys::Did::Above:
                case streams::keys::Did::Nothing:
                    return Did::Nothing;
                case streams::keys::Did::Went:
                    step_ = EditStep::Menu;
                    return Did::Moved;
                case streams::keys::Did::Done:
                    if (trimmed(name_keys_.text()).empty()) {
                        refused_ = true;
                        nameless_ = true;
                        return Did::Moved;
                    }
                    pending_patch_ = ProfilePatch();
                    pending_patch_.has_name = true;
                    pending_patch_.name = name_keys_.text();
                    busy_ = true;
                    return Did::SaveProfile;
                case streams::keys::Did::Moved:
                case streams::keys::Did::Typed:
                case streams::keys::Did::Turned:
                    return Did::Moved;
            }
            return Did::Nothing;
        }
        case EditStep::Icon: {
            if (word == Word::Back) {
                step_ = EditStep::Menu;
                return Did::Moved;
            }
            if (word == Word::Ok) {
                const std::string path = icon_focus_.chosen(avatar_rows_);
                if (path.empty()) {
                    step_ = EditStep::Menu;
                    return Did::Moved;
                }
                pending_patch_ = ProfilePatch();
                pending_patch_.has_avatar = true;
                pending_patch_.avatar = path;
                busy_ = true;
                return Did::SaveProfile;
            }
            return icon_focus_.press(word, avatar_rows_);
        }
        case EditStep::Language: {
            const streams::settings::LanguagePicker::Did did = lang_picker_.press(word);
            if (did == streams::settings::LanguagePicker::Did::Moved) {
                return Did::Moved;
            }
            if (did == streams::settings::LanguagePicker::Did::Nothing) {
                return Did::Nothing;
            }
            if (did == streams::settings::LanguagePicker::Did::Cancelled) {
                step_ = EditStep::Menu;
                return Did::Moved;
            }
            pending_patch_ = ProfilePatch();
            pending_patch_.has_language = true;
            pending_patch_.language = lang_picker_.chosen();
            busy_ = true;
            return Did::SaveProfile;
        }
        case EditStep::Lock: {
            const Did did = lock_.press(word);
            if (did == Did::Went) {
                step_ = EditStep::Menu;
                return Did::Moved;
            }
            return did;
        }
    }
    return Did::Nothing;
}

Did EditProfile::saved(bool ok, const Person &updated) {
    busy_ = false;
    if (!ok) {
        refused_ = true;
        return Did::Moved;
    }
    person_ = updated;
    refused_ = false;
    rebuildAvatarRows();
    step_ = EditStep::Menu;
    clampMenu();
    return Did::Moved;
}

Did EditProfile::deleted(bool ok) {
    busy_ = false;
    asking_delete_ = false;
    refused_ = !ok;
    return ok ? Did::Went : Did::Moved;
}

Did EditProfile::passwordConfirmed(bool ok) { return lock_.passwordConfirmed(ok); }

Did EditProfile::pinSaved(bool ok) {
    const Did did = lock_.pinSaved(ok);
    if (did == Did::Edit) {
        person_.has_pin = lock_.person().has_pin;
        step_ = EditStep::Menu;
        clampMenu();
        return Did::Moved;
    }
    return did;
}

// ------------------------------------------------------------------------------- Gate

Gate::Gate(const std::vector<Person> &people, int profiles_max, int pin_digits, bool from_inside,
           int name_max, const std::string &ui_language)
    : people_(people),
      profiles_max_(profiles_max),
      pin_digits_(std::max(pin_digits, 1)),
      name_max_(std::max(name_max, 1)),
      from_inside_(from_inside),
      ui_language_(ui_language.empty() ? std::string("en") : ui_language),
      pin_panel_(std::max(pin_digits, 1)),
      adder_(std::max(name_max, 1)) {}

void Gate::setLanguages(const std::vector<streams::settings::Language> &languages) {
    languages_ = languages;
    if (step_ == Step::Edit) {
        editor_.setLanguages(languages_);
    }
}

void Gate::setAvatarSets(const std::vector<AvatarRow> &sets, const std::string &history_label) {
    avatar_sets_ = sets;
    history_label_ = history_label;
    if (step_ == Step::Edit) {
        editor_.setAvatarSets(avatar_sets_, history_label_);
    }
}

void Gate::setAgeRating(const std::string &age_rating) {
    age_rating_ = age_rating;
    if (step_ == Step::Edit) {
        editor_.setAgeRating(age_rating_);
    }
}

void Gate::setUiLanguage(const std::string &ui_language) {
    ui_language_ = ui_language.empty() ? std::string("en") : ui_language;
    if (step_ == Step::Edit) {
        editor_.setUiLanguage(ui_language_);
    }
}

void Gate::openEditor(const Person &person) {
    editor_ = EditProfile(person, pin_digits_, ui_language_);
    editor_.setLanguages(languages_);
    editor_.setAvatarSets(avatar_sets_, history_label_);
    editor_.setAgeRating(age_rating_);
    step_ = Step::Edit;
}

void Gate::openAdder() {
    adder_ = AddProfile(name_max_);
    step_ = Step::Add;
}

bool Gate::canAdd() const { return static_cast<int>(people_.size()) < profiles_max_; }

int Gate::lastPlace() const {
    const int count = static_cast<int>(people_.size());
    return canAdd() ? count : count - 1;
}

const Person *Gate::on() const {
    if (at_ < 0 || static_cast<std::size_t>(at_) >= people_.size()) {
        return nullptr;
    }
    return &people_[static_cast<std::size_t>(at_)];
}

void Gate::wanted(const std::string &id) { wanted_ = id; }

void Gate::arrived(const std::vector<Person> &people) {
    people_ = people;
    if (!wanted_.empty()) {
        for (std::size_t index = 0; index < people_.size(); ++index) {
            if (people_[index].id == wanted_) {
                at_ = static_cast<int>(index);
                wanted_.clear();
                break;
            }
        }
    }
    const int last = lastPlace();
    if (last >= 0 && at_ > last) {
        at_ = last;
    }
    if (at_ < 0) {
        at_ = 0;
    }
}

void Gate::forget() { pin_.clear(); }

void Gate::closed(const std::string &made) {
    step_ = Step::Chooser;
    pencil_ = false;
    if (made.empty()) {
        return;
    }
    for (std::size_t index = 0; index < people_.size(); ++index) {
        if (people_[index].id == made) {
            at_ = static_cast<int>(index);
            wanted_.clear();
            return;
        }
    }
    wanted(made);
}

Did Gate::answered(int status) {
    if (step_ != Step::Pin) {
        return Did::Nothing;
    }
    pin_panel_.answered(status);
    if (pin_panel_.refused()) {
        return Did::Nothing;
    }
    // `Profiles.kt:94-103`. Which of the two the digits were for was decided before the panel
    // opened, and the pencil is still on.
    pin_ = pin_panel_.value();
    const bool toEdit = pencil_;
    pin_panel_ = Pin(pin_digits_);
    if (toEdit) {
        openEditor(entered_);
        forget();
        return Did::Edit;
    }
    step_ = Step::Chooser;
    return Did::Enter;
}

Did Gate::created(bool ok, const std::string &made, const std::vector<Person> &updated) {
    if (step_ != Step::Add) {
        return Did::Nothing;
    }
    const Did did = adder_.answered(ok);
    if (!ok) {
        return did;
    }
    if (!updated.empty()) {
        arrived(updated);
    }
    closed(made);
    return Did::Moved;
}

Did Gate::savedEdit(bool ok, const Person &updated) {
    if (step_ != Step::Edit) {
        return Did::Nothing;
    }
    const Did did = editor_.saved(ok, updated);
    if (ok) {
        for (Person &person : people_) {
            if (person.id == updated.id) {
                person = updated;
                break;
            }
        }
    }
    return did;
}

Did Gate::deletedEdit(bool ok, const std::vector<Person> &updated) {
    if (step_ != Step::Edit) {
        return Did::Nothing;
    }
    const std::string deleted_id = editor_.person().id;
    const Did did = editor_.deleted(ok);
    if (!ok) {
        return did;
    }
    if (!updated.empty()) {
        arrived(updated);
    } else {
        std::vector<Person> remaining;
        remaining.reserve(people_.size());
        for (const Person &person : people_) {
            if (person.id != deleted_id) {
                remaining.push_back(person);
            }
        }
        arrived(remaining);
    }
    closed();
    return Did::Moved;
}

Did Gate::passwordConfirmed(bool ok) {
    if (step_ != Step::Edit) {
        return Did::Nothing;
    }
    return editor_.passwordConfirmed(ok);
}

Did Gate::pinSaved(bool ok) {
    if (step_ != Step::Edit) {
        return Did::Nothing;
    }
    const Did did = editor_.pinSaved(ok);
    if (ok) {
        for (Person &person : people_) {
            if (person.id == editor_.person().id) {
                person.has_pin = editor_.person().has_pin;
                break;
            }
        }
    }
    return did;
}

// A translation of `Profiles.kt:111-150` branch for branch and in the same order.
Did Gate::pressChooser(Word word) {
    const Person *person = on();
    switch (word) {
        case Word::Up:
            // `:113-118`. Moving off a profile puts the pencil away.
            if (at_ <= 0) {
                return Did::Nothing;
            }
            at_ -= 1;
            pencil_ = false;
            return Did::Moved;
        case Word::Down:
            // `:119-124`.
            if (at_ >= lastPlace()) {
                return Did::Nothing;
            }
            at_ += 1;
            pencil_ = false;
            return Did::Moved;
        case Word::Left:
            // `:125`. Left puts the pencil on the profile, which is the only place on this surface
            // where Left at the left edge is not a way out: there is something there to go to. The
            // Add row has no pencil, so Left on it is nothing.
            if (person == nullptr || pencil_) {
                return Did::Nothing;
            }
            pencil_ = true;
            return Did::Moved;
        case Word::Right:
            // `:126`.
            if (!pencil_) {
                return Did::Nothing;
            }
            pencil_ = false;
            return Did::Moved;
        case Word::Ok:
            // `:127-135`, in the Kotlin's own order: a locked profile asks for its PIN before the
            // pencil is read, so editing a locked profile unlocks it first.
            if (person == nullptr) {
                openAdder();
                return Did::Add;
            }
            has_entered_ = true;
            entered_ = *person;
            if (person->has_pin) {
                pin_panel_ = Pin(pin_digits_);
                forget();
                step_ = Step::Pin;
                return Did::Moved;
            }
            if (pencil_) {
                openEditor(*person);
                return Did::Edit;
            }
            forget();
            return Did::Enter;
        case Word::Back:
            // `:146`, and the one line on this surface where the two twins disagree.
            return from_inside_ ? Did::Went : Did::Nothing;
        default:
            return Did::Nothing;
    }
}

Did Gate::press(Word word) {
    if (step_ == Step::Pin) {
        const Did did = pin_panel_.press(word);
        if (did == Did::Went) {
            // `Profiles.kt:104`: the panel closes and the chooser is where it was, pencil and all.
            forget();
            step_ = Step::Chooser;
            return Did::Moved;
        }
        if (did == Did::Asks) {
            pin_ = pin_panel_.value();
        }
        return did;
    }
    if (step_ == Step::Edit) {
        const Did did = editor_.press(word);
        if (did == Did::Went) {
            closed();
            return Did::Moved;
        }
        return did;
    }
    if (step_ == Step::Add) {
        const Did did = adder_.press(word);
        if (did == Did::Went) {
            closed();
            return Did::Moved;
        }
        return did;
    }
    return pressChooser(word);
}

} // namespace streams::gate
