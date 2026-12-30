// Where the viewer is on the profile gate, and what each of the six words does from there.
//
// The fourth thing on this surface that needs no Windows: the first screen a viewer sees after the
// door, and the only one that stands between a television and somebody else's profile. A column of
// faces, a pencil beside the one in focus, a panel of digits in front of a locked one, and the
// profile editor (`EditProfile`, `EditLock`, `PictureFocus`, `LanguagePicker`) and adder
// (`AddProfile`) opened from the pencil and the Add row. No Win2D, no WinRT, no swap chain, no
// controller.
//
// The twins, file for file:
//
//     Chooser      profiles/Profiles.kt:111-150   the column, the pencil, and what OK opens
//     Pin          profiles/PinPanel.kt:97-111    four digits, and Left out of the first one
//     AddProfile   profiles/AddProfile.kt         name keyboard (nameMax), then Kids choice
//     EditProfile  profiles/EditProfile.kt        menu, name, avatar rows, language, lock, delete
//     EditSteps    profiles/EditSteps.kt          EditMenu, AgeNote, EditName, EditIcon, EditLanguage
//     EditLock     profiles/LockSteps.kt          account password step-up, then set/confirm/clear PIN
//     PictureRows  profiles/PictureRows.kt        themed avatar rows and per-row column focus
//
// and beside each, `apps/apple/Sources/SurfacesTV/profiles/`, which is the same key map in Swift
// and disagrees about Back in one place. That disagreement is the whole of the hard part and it is
// written out at `Gate::pressChooser`.
//
// It holds no words a viewer reads and no limits of its own: how many profiles an account may have,
// how long a profile name may be, and how many digits a PIN has are the server's
// (`server/crates/server-accounts/src/limits.rs`, carried to a screen as `contract::Limits` by
// `/v1/hello`), so they are given to this class and not written in it.
//
// Secrets stay short-lived: `Pin` and `Gate` drop entered PIN digits via `forget()` once read, and
// `EditLock` drops the step-up account password and candidate PINs via `forget()`.
#ifndef STREAMS_XBOX_GATE_H
#define STREAMS_XBOX_GATE_H

#include <cstdint>
#include <map>
#include <string>
#include <vector>

#include "keys.h"
#include "remote.h"
#include "settings.h"

namespace streams::gate {

using streams::remote::Word;

// Fallback limits used only before `/v1/hello` lands (`Profiles.kt:34-36`).
constexpr int DefaultProfilesMax = 5;
constexpr int DefaultNameMax = 32;
constexpr int DefaultPinDigits = 4;

// Avatar grid drawing and scroll geometry in 1080p reference pixels (`PictureRows.kt:29-35`).
namespace pic {
constexpr int Tile = 243;
constexpr int Across = 270;
constexpr int Down = 311;
constexpr int FirstX = 395;
constexpr int FirstY = 260;
constexpr int MoveMs = 240;
constexpr int Ahead = 6;
} // namespace pic

// One profile, flattened. The twin of `contract::Profile` as the gate reads it.
struct Person {
    std::string id;
    std::string name;

    // The picture, already made absolute against the server by `reading::face`, or empty for the
    // letter.
    std::string picture;

    // True for a child's profile, which changes the plate behind the letter.
    bool kids = false;

    // True when this profile is behind a PIN.
    bool has_pin = false;

    // The language the shell speaks once this profile is entered. `Profiles.kt:133`.
    std::string language;

    // True for the primary account profile, which cannot be deleted (`EditSteps.kt:89`).
    bool main = false;

    // Raw avatar path from `contract::Profile::avatar` (e.g. `"/avatars/a.png"`), for `History`
    // row injection in `avatarRowsOf`.
    std::string avatar;
};

// One featured backdrop title on the Profile Gate (`ProfileGate` / `GateTitle` / `GateLine`).
struct FeatureItem {
    std::string key;
    std::string name;
    std::string backdrop;
    std::string logo;
    // `GateLineKind`: `"ranked"`, `"coming"`, `"seasons_coming"`, or `"none"`.
    std::string line_kind;
    // `TitleKind`: `"film"` or `"tv"` (empty when absent).
    std::string media;
    bool has_rank = false;
    std::int64_t rank = 0;
    std::string date;

    // Formats the localized feature line (`gate.ranked.films`, `gate.ranked.series`, `gate.coming`,
    // `gate.seasons_coming`) with all placeholders filled and coming-soon dates formatted without
    // the year unless strictly more than 11 months after `today`, or empty when unreadable.
    std::string lineText(const streams::settings::Words &words,
                         const std::string &language = "en",
                         const std::string &today = "") const;
};

// Top-left Profile Menu overlay (`ProfileMenu.kt` / Roku `ProfileMenu.tsx`): floating card over a
// dimmed browse or search page offering Switch Profiles, other profiles, Settings (hidden for
// kids), Get Help, and Exit.
class ProfileMenu {
public:
    enum class EntryKind : std::uint8_t { Switch, Other, Settings, Help, Exit };

    struct Entry {
        EntryKind kind = EntryKind::Switch;
        Person person;
    };

    enum class MenuDid : std::uint8_t {
        Nothing,
        Moved,
        Went,
        SwitchProfiles,
        PickProfile,
        OpenSettings,
        OpenHelp,
        ExitApp,
    };

    ProfileMenu(const Person &current, const std::vector<Person> &all, bool can_exit = true);

    const std::vector<Entry> &entries() const { return entries_; }
    int at() const { return at_; }
    const Entry *current() const;
    const Person *picked() const { return has_picked_ ? &picked_ : nullptr; }

    MenuDid press(Word word);
    std::string saying(const streams::settings::Words &words,
                       const std::string &brand = std::string()) const;

private:
    std::vector<Entry> entries_;
    int at_ = 0;
    bool has_picked_ = false;
    Person picked_;
};

// What a press did. The shell above reads it and acts; nothing here speaks to a server.
enum class Did : std::uint8_t {
    // The press reached an edge, or the gate is busy. Nothing moved and nothing opened.
    Nothing,
    // The remote is somewhere else on the gate, editor, or adder.
    Moved,
    // The screen/panel is done and returns to its parent.
    Went,
    // A profile is to be entered. `entered()` is who, and `pin()` is what they typed, which is
    // empty for a profile with no PIN and is gone as soon as it has been read once.
    Enter,
    // The profile under the remote is to be edited. `entered()` is who.
    Edit,
    // A new profile is to be made.
    Add,
    // The PIN digits are to go to the server. `pin()` is what to send, `entered()` is whose profile.
    Asks,
    // The adder requests `POST /v1/profiles` with `pendingName()` and `pendingKids()`.
    CreateProfile,
    // The editor requests `PATCH /v1/profiles/{id}` with `pendingPatch()`.
    SaveProfile,
    // The editor requests `DELETE /v1/profiles/{id}`.
    DeleteProfile,
    // The lock flow requests `POST /v1/auth/confirm` with `password()`.
    ConfirmPassword,
    // The lock flow requests `PUT /v1/profiles/{id}/pin` (`clearingPin()` or `newPin()`).
    SavePin,
};

// Which part of the gate is showing. `Profiles.kt:70-106`.
enum class Step : std::uint8_t { Chooser, Pin, Edit, Add };

// ------------------------------------------------------------------------------- Pin

// The panel of digits in front of a locked profile (`PinPanel.kt:97-111`).
class Pin {
public:
    explicit Pin(int digits);

    int digits() const { return static_cast<int>(digits_.size()); }
    int at() const { return at_; }
    int digit(int index) const;

    std::string value() const;
    bool refused() const { return refused_ != nullptr; }
    // Why, as a key of `strings/`. Empty when nothing was refused.
    const char *refusedKey() const { return refused_ == nullptr ? "" : refused_; }
    bool asking() const { return asking_; }

    // The HTTP status of the answer, 0 when none came.
    void answered(int status);
    Did press(Word word);

private:
    std::vector<int> digits_;
    int at_ = 0;
    const char *refused_ = nullptr;
    bool asking_ = false;
};

// ------------------------------------------------------------------------------- PictureRows

// A themed row of avatar paths (`PictureRows.kt:38`).
struct AvatarRow {
    std::string label;
    std::vector<std::string> pictures;
};

// Prepends the worn avatar as a `History` row after the first set when `worn_avatar_path` starts
// with `/` (`EditProfile.kt:27-31`).
std::vector<AvatarRow> avatarRowsOf(const std::vector<AvatarRow> &sets,
                                    const std::string &history_label,
                                    const std::string &worn_avatar_path);

// Two-dimensional focus across themed avatar rows, keeping each row's column (`PictureRows.kt:42-60`).
class PictureFocus {
public:
    void reset();
    int row() const { return row_; }
    int column(int of_row) const;
    std::string chosen(const std::vector<AvatarRow> &rows) const;

    Did press(Word word, const std::vector<AvatarRow> &rows);

private:
    int row_ = 0;
    std::map<int, int> columns_;
};

// ------------------------------------------------------------------------------- EditLock

// Account password step-up followed by setting/confirming or clearing a profile PIN (`LockSteps.kt`).
class EditLock {
public:
    enum class LockStep : std::uint8_t { Password, First, Second };

    explicit EditLock(const Person &person = Person(), int pin_digits = DefaultPinDigits);

    LockStep step() const { return step_; }
    const Person &person() const { return person_; }

    streams::keys::Keys &keys() { return keys_; }
    const streams::keys::Keys &keys() const { return keys_; }

    bool refused() const { return refused_; }
    bool mismatch() const { return mismatch_; }
    bool busy() const { return busy_; }

    int digits() const { return static_cast<int>(digits_.size()); }
    int at() const { return at_; }
    int digit(int index) const;
    std::string pinValue() const;

    // Bullet mask matching code-point count of `keys().text()`, so password characters are never
    // exposed (`LockSteps.kt:131`, `LockSteps.swift:89-92`).
    std::string bullets() const;

    const std::string &password() const { return password_; }
    bool clearingPin() const { return clearing_pin_; }
    const std::string &newPin() const { return new_pin_; }

    void forget();

    Did press(Word word);
    Did passwordConfirmed(bool ok);
    Did pinSaved(bool ok);

private:
    void beginDigits();

    Person person_;
    int pin_digits_ = DefaultPinDigits;
    LockStep step_ = LockStep::Password;
    streams::keys::Keys keys_;
    bool refused_ = false;
    bool mismatch_ = false;
    bool busy_ = false;

    std::string password_;
    std::string first_pin_;
    bool clearing_pin_ = false;
    std::string new_pin_;
    std::vector<int> digits_;
    int at_ = 0;
};

// ------------------------------------------------------------------------------- AddProfile

// Two-step flow to create a profile: name keyboard first, then Kids choice (`AddProfile.kt:78-186`).
class AddProfile {
public:
    enum class AddStep : std::uint8_t { Name, Kids };

    explicit AddProfile(int name_max = DefaultNameMax);

    AddStep step() const { return step_; }
    int nameMax() const { return name_max_; }

    streams::keys::Keys &keys() { return keys_; }
    const streams::keys::Keys &keys() const { return keys_; }

    bool refused() const { return refused_; }
    // Why, as a key of `strings/`: a name is missing, or the server said no. Empty when neither.
    const char *refusedKey() const {
        return !refused_ ? "" : nameless_ ? "error.name" : "error.try_again";
    }
    int kidsAt() const { return kids_at_; }
    bool busy() const { return busy_; }

    const std::string &pendingName() const { return pending_name_; }
    bool pendingKids() const { return pending_kids_; }

    std::string previewName() const;
    bool previewKids() const;

    Did press(Word word);
    Did answered(bool ok);

private:
    int name_max_ = DefaultNameMax;
    AddStep step_ = AddStep::Name;
    streams::keys::Keys keys_;
    bool refused_ = false;
    bool nameless_ = false; // refused here, for want of a name, and never sent
    int kids_at_ = 0;
    bool busy_ = false;
    std::string pending_name_;
    bool pending_kids_ = false;
};

// ------------------------------------------------------------------------------- EditProfile

// Edit Profile flow: menu, name keyboard, avatar rows, language grid, lock steps, and delete prompt
// (`EditProfile.kt` & `EditSteps.kt`).
class EditProfile {
public:
    enum class EditStep : std::uint8_t { Menu, Name, Icon, Language, Lock, Delete };

    struct AgeNote {
        std::string chip;
        std::string help;
        int top_ref = 690;
    };

    struct ProfilePatch {
        bool has_name = false;
        std::string name;
        bool has_avatar = false;
        std::string avatar;
        bool has_language = false;
        std::string language;
    };

    explicit EditProfile(const Person &person = Person(), int pin_digits = DefaultPinDigits,
                         const std::string &ui_language = "en");

    void setLanguages(const std::vector<streams::settings::Language> &languages);
    void setAvatarSets(const std::vector<AvatarRow> &sets,
                       const std::string &history_label = std::string());
    void setAgeRating(const std::string &age_rating);
    void setUiLanguage(const std::string &ui_language);

    EditStep step() const { return step_; }
    const Person &person() const { return person_; }

    std::vector<EditStep> menuLines() const;
    int menuAt() const { return menu_at_; }
    bool onDonePill() const;
    bool askingDelete() const { return asking_delete_; }
    int deleteAt() const { return delete_at_; }
    bool refused() const { return refused_; }
    // Why, as a key of `strings/`: a name is missing, or the server said no. Empty when neither.
    const char *refusedKey() const {
        return !refused_ ? "" : nameless_ ? "error.name" : "error.try_again";
    }
    bool busy() const { return busy_; }

    streams::keys::Keys &nameKeys() { return name_keys_; }
    const streams::keys::Keys &nameKeys() const { return name_keys_; }
    const PictureFocus &iconFocus() const { return icon_focus_; }
    const std::vector<AvatarRow> &avatarRows() const { return avatar_rows_; }
    const streams::settings::LanguagePicker &languagePicker() const { return lang_picker_; }
    EditLock &lockFlow() { return lock_; }
    const EditLock &lockFlow() const { return lock_; }

    const ProfilePatch &pendingPatch() const { return pending_patch_; }
    AgeNote ageNote(const streams::settings::Words &words) const;
    std::string languageName() const;

    Did press(Word word);
    Did saved(bool ok, const Person &updated);
    Did deleted(bool ok);
    Did passwordConfirmed(bool ok);
    Did pinSaved(bool ok);

private:
    void clampMenu();
    void rebuildAvatarRows();

    Person person_;
    int pin_digits_ = DefaultPinDigits;
    std::string ui_language_ = "en";
    std::string age_rating_;
    std::vector<streams::settings::Language> languages_;
    std::vector<AvatarRow> raw_sets_;
    std::string history_label_;
    std::vector<AvatarRow> avatar_rows_;

    EditStep step_ = EditStep::Menu;
    int menu_at_ = 0;
    bool asking_delete_ = false;
    int delete_at_ = 1;
    bool refused_ = false;
    bool nameless_ = false; // refused here, for want of a name, and never sent
    bool busy_ = false;

    streams::keys::Keys name_keys_;
    PictureFocus icon_focus_;
    streams::settings::LanguagePicker lang_picker_;
    EditLock lock_;
    ProfilePatch pending_patch_;
};

// ------------------------------------------------------------------------------- Gate

// The gate: a column of profiles, the PIN panel, and the profile editor and adder.
class Gate {
public:
    Gate(const std::vector<Person> &people, int profiles_max, int pin_digits, bool from_inside,
         int name_max = DefaultNameMax, const std::string &ui_language = "en");

    void arrived(const std::vector<Person> &people);

    void setLanguages(const std::vector<streams::settings::Language> &languages);
    void setAvatarSets(const std::vector<AvatarRow> &sets,
                       const std::string &history_label = std::string());
    void setAgeRating(const std::string &age_rating);
    void setUiLanguage(const std::string &ui_language);

    Step step() const { return step_; }
    const std::vector<Person> &people() const { return people_; }

    int at() const { return at_; }
    int lastPlace() const;
    bool canAdd() const;
    bool pencil() const { return pencil_; }

    const Person *on() const;
    const Person *entered() const { return has_entered_ ? &entered_ : nullptr; }
    const std::string &pin() const { return pin_; }

    Pin *panel() { return step_ == Step::Pin ? &pin_panel_ : nullptr; }
    const Pin *panel() const { return step_ == Step::Pin ? &pin_panel_ : nullptr; }

    EditProfile *editor() { return step_ == Step::Edit ? &editor_ : nullptr; }
    const EditProfile *editor() const { return step_ == Step::Edit ? &editor_ : nullptr; }

    AddProfile *adder() { return step_ == Step::Add ? &adder_ : nullptr; }
    const AddProfile *adder() const { return step_ == Step::Add ? &adder_ : nullptr; }

    // The HTTP status of the answer to the PIN, 0 when none came.
    Did answered(int status);
    Did created(bool ok, const std::string &made = std::string(),
                const std::vector<Person> &updated = {});
    Did savedEdit(bool ok, const Person &updated);
    Did deletedEdit(bool ok, const std::vector<Person> &updated = {});
    Did passwordConfirmed(bool ok);
    Did pinSaved(bool ok);

    void closed(const std::string &made);
    void closed() { closed(std::string()); }

    Did press(Word word);
    void forget();

private:
    Did pressChooser(Word word);
    void openEditor(const Person &person);
    void openAdder();
    void wanted(const std::string &id);

    std::vector<Person> people_;
    int profiles_max_ = 0;
    int pin_digits_ = 1;
    int name_max_ = DefaultNameMax;
    bool from_inside_ = false;
    std::string ui_language_ = "en";
    std::string age_rating_;
    std::vector<streams::settings::Language> languages_;
    std::vector<AvatarRow> avatar_sets_;
    std::string history_label_;

    Step step_ = Step::Chooser;
    int at_ = 0;
    bool pencil_ = false;
    Pin pin_panel_;
    EditProfile editor_;
    AddProfile adder_;
    std::string pin_;
    bool has_entered_ = false;
    Person entered_;
    std::string wanted_;
};

} // namespace streams::gate

#endif // STREAMS_XBOX_GATE_H
