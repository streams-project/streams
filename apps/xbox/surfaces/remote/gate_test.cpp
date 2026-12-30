// Where does the remote go on the profile gate, and what stands in front of a locked profile?
//
// A scripted key sequence against the state machine in `gate.h`. Nothing here needs an Xbox, a
// console, a Windows toolchain or a screen.
//
//     c++ -std=c++17 -Wall -Wextra apps/xbox/surfaces/remote/remote.cpp \
//         apps/xbox/surfaces/remote/gate.cpp apps/xbox/surfaces/remote/gate_test.cpp \
//         -o gate && ./gate
#include <cstdio>
#include <string>
#include <utility>
#include <vector>

#include "gate.h"

using streams::gate::Did;
using streams::gate::Gate;
using streams::gate::Person;
using streams::gate::Pin;
using streams::gate::Step;
using streams::remote::Word;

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

template <typename T>
Did press(T &on, const char *keys) {
    Did did = Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = on.press(wordOf(*key));
    }
    return did;
}

// The panel, read through answers that cannot be mistaken for real ones when there is no panel.
//
// Without these a mutation that stops the panel opening at all crashes the suite on a null read
// instead of printing the checks it broke, and a test that crashes proves less than one that
// fails: the output is what says which rule went.
int panelAt(const Gate &gate) {
    const Pin *panel = gate.panel();
    return panel == nullptr ? -2 : panel->at();
}

int panelDigits(const Gate &gate) {
    const Pin *panel = gate.panel();
    return panel == nullptr ? -2 : panel->digits();
}

int panelDigit(const Gate &gate, int index) {
    const Pin *panel = gate.panel();
    return panel == nullptr ? -2 : panel->digit(index);
}

bool panelRefused(const Gate &gate) {
    const Pin *panel = gate.panel();
    return panel != nullptr && panel->refused();
}

bool panelAsking(const Gate &gate) {
    const Pin *panel = gate.panel();
    return panel != nullptr && panel->asking();
}

Person person(const std::string &id, bool locked = false) {
    Person made;
    made.id = id;
    made.name = id;
    made.has_pin = locked;
    return made;
}

// Three profiles, the second behind a PIN.
std::vector<Person> three() {
    return {person("a"), person("b", true), person("c")};
}

// The server's own limits, which are given to the gate and never written in it.
constexpr int ProfilesMax = 5;
constexpr int PinDigits = 4;

} // namespace

int main() {
    // ------------------------------------------------------------------ the column
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        ok(gate.step() == Step::Chooser && gate.at() == 0, "the gate opens on the first profile");
        ok(gate.canAdd() && gate.lastPlace() == 3,
           "an account with room has one more place than it has profiles: the Add row");
        ok(press(gate, "D") == Did::Moved && gate.at() == 1, "Down walks the column");
        ok(press(gate, "DDD") == Did::Nothing && gate.at() == 3,
           "and stops on the Add row, which is the last place there is");
        ok(gate.on() == nullptr, "no profile is under the remote there");
        ok(press(gate, "UUU") == Did::Moved && gate.at() == 0, "Up walks it back");
        ok(press(gate, "U") == Did::Nothing, "and stops at the first");

        Gate full(std::vector<Person>(ProfilesMax, person("x")), ProfilesMax, PinDigits, false);
        ok(!full.canAdd() && full.lastPlace() == ProfilesMax - 1,
           "an account with no room has no Add row");
    }

    // ------------------------------------------------------------------ the pencil
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        ok(press(gate, "L") == Did::Moved && gate.pencil(),
           "Left puts the pencil on the profile: the one left edge on this surface that is not a "
           "way out");
        ok(press(gate, "L") == Did::Nothing && gate.pencil(), "and Left again is nothing");
        ok(press(gate, "R") == Did::Moved && !gate.pencil(), "Right puts it away");
        ok(press(gate, "R") == Did::Nothing, "and Right again is nothing");
        press(gate, "L");
        ok(press(gate, "D") == Did::Moved && !gate.pencil(),
           "moving off the profile puts the pencil away with it");
        press(gate, "DD");
        ok(gate.at() == 3 && press(gate, "L") == Did::Nothing && !gate.pencil(),
           "the Add row has no pencil to put on");
    }

    // ------------------------------------------------------------------ what OK opens
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        ok(press(gate, "O") == Did::Enter && gate.entered() != nullptr &&
               gate.entered()->id == "a",
           "OK on an open profile enters it");
        ok(gate.pin().empty(), "with no digits, because it asked for none");

        press(gate, "L");
        ok(press(gate, "O") == Did::Edit && gate.step() == Step::Edit,
           "OK with the pencil on opens the editor");
        gate.closed();
        ok(gate.step() == Step::Chooser && !gate.pencil(),
           "and the editor closing puts the gate back with the pencil away");

        press(gate, "DDD");
        ok(press(gate, "O") == Did::Add && gate.step() == Step::Add,
           "OK on the Add row opens the adder");
        gate.closed("d");
        ok(gate.step() == Step::Chooser && gate.at() == 3,
           "a profile made is not in the list yet, so the column has not moved");
        std::vector<Person> four = three();
        four.push_back(person("d"));
        gate.arrived(four);
        ok(gate.at() == 3 && gate.on() != nullptr && gate.on()->id == "d",
           "and the answer that carries it moves the column onto it");
    }

    // ------------------------------------------------------------------ a locked profile
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "D");
        ok(press(gate, "O") == Did::Moved && gate.step() == Step::Pin,
           "OK on a locked profile opens the panel instead of entering it");
        ok(panelDigits(gate) == PinDigits,
           "with as many digits as the server asked for");
        ok(panelAt(gate) == 0, "on the first of them");

        ok(press(gate, "U") == Did::Moved && panelDigit(gate, 0) == 1, "Up counts a digit on");
        ok(press(gate, "D") == Did::Moved && panelDigit(gate, 0) == 0, "Down counts it back");
        ok(press(gate, "D") == Did::Moved && panelDigit(gate, 0) == 9,
           "and the digit is a wheel, so Down below zero reaches nine");
        ok(press(gate, "U") == Did::Moved && panelDigit(gate, 0) == 0, "and Up past nine wraps");

        ok(press(gate, "R") == Did::Moved && panelAt(gate) == 1, "Right walks the digits");
        ok(press(gate, "RRR") == Did::Nothing && panelAt(gate) == 3,
           "and stops at the last one");
        ok(press(gate, "LLL") == Did::Moved && panelAt(gate) == 0, "Left walks them back");
        ok(press(gate, "L") == Did::Moved && gate.step() == Step::Chooser,
           "and Left out of the first digit closes the panel: note 187's PIN row");
        ok(gate.at() == 1 && gate.on() != nullptr && gate.on()->id == "b",
           "leaving the column where it was, on the profile that is locked");
    }

    // ------------------------------------------------------------------ the digits and the server
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "DO");
        press(gate, "URUURUUUR");
        ok(panelDigit(gate, 0) == 1 && panelDigit(gate, 1) == 2 && panelDigit(gate, 2) == 3,
           "the digits are turned one at a time");
        ok(press(gate, "O") == Did::Asks && gate.pin() == "1230",
           "OK sends them, and what it sends is what was turned");
        ok(panelAsking(gate), "and the panel is waiting");
        ok(press(gate, "O") == Did::Nothing,
           "a second OK while it waits sends nothing, which a held A on a controller would "
           "otherwise do");

        ok(gate.answered(403) == Did::Nothing && panelRefused(gate),
           "a refusal keeps the panel and says so");
        ok(press(gate, "U") == Did::Moved && !panelRefused(gate),
           "and turning any digit takes the refusal off again");

        for (const auto &[status, key] : std::vector<std::pair<int, std::string>>{
                 {0, "error.no_server"}, {403, "error.pin_wrong"}, {429, "error.rate_limited"}, {500, "error.try_again"}}) {
            press(gate, "O");
            gate.answered(status);
            ok(gate.panel() != nullptr && gate.panel()->refusedKey() == key,
               "the PIN is called wrong only when the server says it is");
        }
        press(gate, "U");
        ok(std::string(gate.panel()->refusedKey()).empty(), "and nothing is said after a digit is turned");

        ok(press(gate, "O") == Did::Asks, "the panel can be answered again");
        ok(gate.answered(200) == Did::Enter && gate.step() == Step::Chooser,
           "and the right digits enter the profile");
        ok(gate.entered() != nullptr && gate.entered()->id == "b", "which profile is said");
        ok(!gate.pin().empty(), "with the digits to send with it");
        gate.forget();
        ok(gate.pin().empty(), "and the gate drops them when the shell has read them");
    }

    // ------------------------------------------------------------------ editing a locked profile
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "DL");
        ok(press(gate, "O") == Did::Moved && gate.step() == Step::Pin,
           "the pencil on a locked profile still asks for the PIN first");
        press(gate, "O");
        ok(gate.answered(200) == Did::Edit && gate.step() == Step::Edit,
           "and the right digits open the editor rather than entering the profile");
        ok(gate.pin().empty(), "the digits are not carried into the editor");
    }

    // ------------------------------------------------------------------ the panel keeps nothing
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "DO");
        press(gate, "UUU");
        ok(panelDigit(gate, 0) == 3, "a digit is turned");
        ok(press(gate, "O") == Did::Asks && !gate.pin().empty(),
           "they are sent, so the gate is holding them");
        gate.answered(403);
        press(gate, "B");
        ok(gate.step() == Step::Chooser, "Back closes the panel");
        ok(gate.pin().empty(),
           "and the digits go with it: a panel the viewer walked away from leaves nothing behind");
        press(gate, "O");
        ok(panelDigit(gate, 0) == 0 && panelAt(gate) == 0,
           "and opening it again starts from nothing: the panel keeps no digits between tries");

        // The other way out of a panel, and the one that matters: a profile that needs no PIN
        // must not be entered carrying the digits somebody typed for the profile beside it.
        press(gate, "UUUB");
        ok(gate.at() == 1, "the remote is back on the locked profile, panel closed");
        press(gate, "U");
        ok(press(gate, "O") == Did::Enter && gate.at() == 0 && gate.pin().empty(),
           "and the profile above it, which has no PIN, is entered with no digits at all");
    }

    // ------------------------------------------------------------------ the digits travel no
    //                                                                    further than one profile
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "DO");
        press(gate, "UO");
        gate.answered(200);
        ok(gate.entered() != nullptr && gate.entered()->id == "b" && !gate.pin().empty(),
           "a profile unlocked leaves its digits in hand for the shell to send with it");
        press(gate, "U");
        ok(press(gate, "O") == Did::Enter && gate.entered()->id == "a" && gate.pin().empty(),
           "and the profile above it, which needs no PIN, is entered with none of them, whether "
           "or not the shell remembered to drop them");
    }

    // ------------------------------------------------------------------ Back, and the one
    //                                                                    disagreement
    {
        Gate start(three(), ProfilesMax, PinDigits, false);
        ok(press(start, "B") == Did::Nothing,
           "Back at the start of a run does nothing: the app stays open, as Netflix does and as "
           "note 239 measured our own television doing");
        ok(press(start, "BBBB") == Did::Nothing && start.step() == Step::Chooser,
           "and pressing it again changes nothing, five presses deep");

        Gate inside(three(), ProfilesMax, PinDigits, true);
        ok(press(inside, "B") == Did::Went,
           "the same gate opened with Switch Profiles goes back to the page");
        press(inside, "DO");
        ok(inside.step() == Step::Pin && press(inside, "B") == Did::Moved &&
               inside.step() == Step::Chooser,
           "and Back from the panel closes the panel first, one level at a time");
    }

    // ------------------------------------------------------------------ a fresh list of profiles
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        press(gate, "DD");
        ok(gate.at() == 2, "the remote is on the third profile");

        std::vector<Person> fewer = {person("a")};
        gate.arrived(fewer);
        ok(gate.at() == 1,
           "an answer with fewer profiles clamps the column into it, onto the Add row");

        Gate full(std::vector<Person>(ProfilesMax, person("x")), ProfilesMax, PinDigits, false);
        press(full, "DDDD");
        ok(full.at() == 4, "a full account walks to its last profile");
        std::vector<Person> four(4, person("x"));
        full.arrived(four);
        ok(full.at() == 4 && full.canAdd() && full.lastPlace() == 4,
           "and one deleted leaves the remote on the Add row that has just appeared");
    }

    // ------------------------------------------------------------------ the panel on its own
    {
        Pin panel(0);
        ok(panel.digits() == 1,
           "a panel of no digits is a panel of one: there would be nothing to answer otherwise");
        ok(panel.digit(0) == 0 && panel.digit(1) == -1 && panel.digit(-1) == -1,
           "and it answers nothing for a digit it has not got");
        ok(panel.value() == "0", "its value is what it shows");
    }

    // --------------------------------------------------------- AddProfile, EditProfile, EditLock
    {
        Gate gate(three(), ProfilesMax, PinDigits, false);
        gate.setLanguages({{"en", "English", false}, {"fr", "Français", false}});
        gate.setAvatarSets({{"Classic", {"/art/a.png", "/art/b.png"}}}, "History");
        gate.setAgeRating("15");

        // Adder flow from the Add row.
        press(gate, "DDDO");
        ok(gate.step() == Step::Add && gate.adder() != nullptr,
           "OK on the Add row opens AddProfile");
        press(gate, "DDDRO");
        ok(gate.step() == Step::Add && gate.adder()->refused() &&
               gate.adder()->step() == streams::gate::AddProfile::AddStep::Name,
           "Done on a blank profile name refuses and stays on the keyboard");
        ok(std::string(gate.adder()->refusedKey()) == "error.name",
           "and the word for it asks for a name");
        press(gate, "UUULO"); // return from Done (5,5) to 'g' (2,4) and type 'g'
        ok(gate.adder()->previewName() == "g", "typing adds a character to AddProfile preview");
        press(gate, "DDDRO");
        ok(gate.adder()->step() == streams::gate::AddProfile::AddStep::Kids &&
               !gate.adder()->previewKids(),
           "Done on a non-blank name advances to the Kids choice");
        ok(press(gate, "B") == Did::Moved &&
               gate.adder()->step() == streams::gate::AddProfile::AddStep::Name &&
               gate.adder()->previewName() == "g",
           "Back from Kids step returns to Name with typed text intact");
        press(gate, "O"); // still focused on Done (5,5) -> advances back to Kids
        press(gate, "D");
        ok(gate.adder()->previewKids(), "Down picks the Kids option");
        ok(press(gate, "O") == Did::CreateProfile && gate.adder()->pendingName() == "g" &&
               gate.adder()->pendingKids(),
           "OK submits CreateProfile with pending name and kids flag");
        gate.created(false, "", {});
        ok(gate.step() == Step::Add &&
               std::string(gate.adder()->refusedKey()) == "error.try_again",
           "a creation the server refused says to try again, not that the name is missing");
        press(gate, "ODO");
        std::vector<Person> with_four = three();
        Person created_person = person("d");
        with_four.push_back(created_person);
        gate.created(true, "d", with_four);
        ok(gate.step() == Step::Chooser && gate.people().size() == 4 &&
               gate.on() != nullptr && gate.on()->id == "d",
           "created() returns to Chooser focused on the newly created profile");

        // Pencil on profile 'm' opens EditProfile (main => Delete is absent).
        Gate editorGate({[] {
                            Person main_p = person("m");
                            main_p.main = true;
                            main_p.avatar = "/art/custom.png";
                            return main_p;
                        }(),
                         person("p2")},
                        ProfilesMax, PinDigits, false);
        editorGate.setLanguages({{"en", "English", false}, {"fr", "Français", false}});
        editorGate.setAvatarSets({{"Classic", {"/art/a.png", "/art/b.png"}}}, "History");
        editorGate.setAgeRating("15");

        press(editorGate, "LO");
        ok(editorGate.step() == Step::Edit && editorGate.editor() != nullptr,
           "pencil + OK opens EditProfile");
        ok(editorGate.editor() != nullptr && editorGate.editor()->menuLines().size() == 4,
           "a main profile omits Delete from EditProfile menuLines");
        press(editorGate, "O"); // Name
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Name,
           "first menu line opens Name editor");
        editorGate.editor()->nameKeys().hold("  ");
        press(editorGate, "DDDRO");
        ok(!editorGate.editor()->busy() &&
               std::string(editorGate.editor()->refusedKey()) == "error.name",
           "a blank name is refused here and never sent");
        press(editorGate, "UUUL");
        ok(std::string(editorGate.editor()->refusedKey()).empty(),
           "and the next press takes the word away");
        editorGate.editor()->nameKeys().hold("m");
        press(editorGate, "O"); // types 'g'
        ok(press(editorGate, "DDDRO") == Did::SaveProfile &&
               editorGate.editor() != nullptr &&
               editorGate.editor()->pendingPatch().has_name &&
               editorGate.editor()->pendingPatch().name == "mg",
           "Done on Name emits SaveProfile with updated name");
        Person updated = editorGate.people()[0];
        editorGate.savedEdit(false, updated);
        ok(editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Name &&
               std::string(editorGate.editor()->refusedKey()) == "error.try_again",
           "a refused name stays on the keyboard and says to try again");
        updated.name = "mg";
        editorGate.savedEdit(true, updated);
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Menu &&
               editorGate.editor()->person().name == "mg",
           "savedEdit updates person and returns to EditProfile Menu");

        // Icon + History row + Language + Lock + Delete on non-main profile.
        press(editorGate, "DO"); // Icon
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Icon &&
               editorGate.editor()->avatarRows().size() == 2 &&
               editorGate.editor()->avatarRows()[1].label == "History",
           "Icon step includes History row when worn avatar starts with '/'");
        press(editorGate, "DR"); // walk PictureFocus
        press(editorGate, "B");  // back to Menu
        press(editorGate, "DO"); // Language
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Language,
           "Language opens LanguagePicker");
        press(editorGate, "DO"); // French
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->pendingPatch().has_language &&
               editorGate.editor()->pendingPatch().language == "fr",
           "choosing French sets pending language patch");
        updated.language = "fr";
        editorGate.savedEdit(true, updated);

        press(editorGate, "DO"); // Lock
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->step() == streams::gate::EditProfile::EditStep::Lock,
           "Lock opens EditLock");
        press(editorGate, "O"); // types 'g' into password keyboard
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->lockFlow().bullets() == "\xE2\x80\xA2",
           "EditLock masks typed password as bullets");
        ok(press(editorGate, "DDDRO") == Did::ConfirmPassword &&
               editorGate.editor() != nullptr &&
               editorGate.editor()->lockFlow().password() == "g",
           "Done on password requests ConfirmPassword");
        editorGate.passwordConfirmed(true);
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->lockFlow().step() == streams::gate::EditLock::LockStep::First,
           "confirmed password advances EditLock to First PIN digit entry");
        editorGate.press(Word::Back); // back from Lock step -> Menu

        // Return to Chooser, move down to 'p2', turn pencil on, open EditProfile, and confirm Delete.
        press(editorGate, "BDLO");
        ok(editorGate.step() == Step::Edit &&
               editorGate.editor() != nullptr &&
               editorGate.editor()->menuLines().size() == 5,
           "a non-main profile includes Delete in EditProfile");
        press(editorGate, "DDDDO"); // Delete -> confirm prompt defaulting Cancel (1)
        ok(editorGate.editor() != nullptr &&
               editorGate.editor()->askingDelete() && editorGate.editor()->deleteAt() == 1,
           "Delete opens confirm prompt defaulting to Cancel");
        ok(press(editorGate, "UO") == Did::DeleteProfile,
           "Up then OK confirms DeleteProfile");
        editorGate.deletedEdit(false, {});
        ok(editorGate.step() == Step::Edit && !editorGate.editor()->askingDelete() &&
               editorGate.editor()->refused() &&
               std::string(editorGate.editor()->refusedKey()) == "error.try_again",
           "a refused deletion goes back to the lines and says to try again");
        press(editorGate, "U");
        ok(!editorGate.editor()->refused(), "until the next press");
        ok(press(editorGate, "DOUO") == Did::DeleteProfile, "and it can be asked again");
        editorGate.deletedEdit(true, {updated});
        ok(editorGate.step() == Step::Chooser && editorGate.people().size() == 1,
           "deletedEdit returns to Chooser with updated profiles");
    }

    // --------------------------------------------------------- ProfileMenu & Gate FeatureItem
    {
        Person adult = person("p1");
        adult.name = "Sam";
        Person kid = person("p2");
        kid.name = "Kids";
        kid.kids = true;
        Person other = person("p3");
        other.name = "Alex";

        streams::settings::Words book = {
            {"menu.switch", "Switch Profiles"},
            {"menu.settings", "Settings"},
            {"menu.help", "Get Help"},
            {"menu.exit", "Exit {brand}"},
            {"gate.ranked.series", "No. {rank} in Series Today"},
            {"gate.ranked.films", "No. {rank} in Films Today"},
            {"gate.coming", "Coming on {date}"},
            {"gate.seasons_coming", "Seasons coming on {date}"},
        };

        streams::gate::ProfileMenu menu(adult, {adult, kid, other}, true);
        ok(menu.entries().size() == 6 &&
               menu.saying(book, "Bramble") == "Switch Profiles",
           "adult ProfileMenu has Switch + 2 others + Settings + Help + Exit");
        ok(menu.press(Word::Ok) == streams::gate::ProfileMenu::MenuDid::SwitchProfiles,
           "OK on first ProfileMenu entry opens Switch Profiles");
        ok(menu.press(Word::Down) == streams::gate::ProfileMenu::MenuDid::Moved &&
               menu.saying(book, "Bramble") == "Kids",
           "Down moves to first other profile");
        ok(menu.press(Word::Ok) == streams::gate::ProfileMenu::MenuDid::PickProfile &&
               menu.picked() != nullptr && menu.picked()->id == "p2",
           "OK on another profile picks it");
        menu.press(Word::Down); // Alex
        menu.press(Word::Down); // Settings
        ok(menu.press(Word::Ok) == streams::gate::ProfileMenu::MenuDid::OpenSettings,
           "adult ProfileMenu exposes Settings");
        menu.press(Word::Down); // Help
        ok(menu.press(Word::Ok) == streams::gate::ProfileMenu::MenuDid::OpenHelp,
           "Help opens Get Help");
        menu.press(Word::Down); // Exit
        const std::string exitLabel = menu.saying(book, "Bramble");
        ok(exitLabel == "Exit Bramble" && exitLabel.find('{') == std::string::npos &&
               menu.press(Word::Ok) == streams::gate::ProfileMenu::MenuDid::ExitApp,
           "Exit fills {brand} and triggers ExitApp");
        ok(menu.press(Word::Left) == streams::gate::ProfileMenu::MenuDid::Went &&
               menu.press(Word::Back) == streams::gate::ProfileMenu::MenuDid::Went,
           "Left and Back dismiss ProfileMenu");

        streams::gate::ProfileMenu kidsMenu(kid, {adult, kid}, false);
        bool kidsHasSettings = false;
        bool kidsHasExit = false;
        for (const auto &entry : kidsMenu.entries()) {
            if (entry.kind == streams::gate::ProfileMenu::EntryKind::Settings) {
                kidsHasSettings = true;
            }
            if (entry.kind == streams::gate::ProfileMenu::EntryKind::Exit) {
                kidsHasExit = true;
            }
        }
        ok(!kidsHasSettings && !kidsHasExit && kidsMenu.entries().size() == 3,
           "kids ProfileMenu hides Settings and respects can_exit=false");

        streams::gate::FeatureItem rankedSeries;
        rankedSeries.key = "tv:2003";
        rankedSeries.line_kind = "ranked";
        rankedSeries.media = "tv";
        rankedSeries.has_rank = true;
        rankedSeries.rank = 5;
        const std::string rankedText = rankedSeries.lineText(book);
        ok(rankedText == "No. 5 in Series Today" && rankedText.find('{') == std::string::npos,
           "FeatureItem fills {rank} for ranked series with zero raw placeholders");

        streams::gate::FeatureItem coming;
        coming.key = "movie:2001";
        coming.line_kind = "coming";
        coming.date = "2027-01-14";
        ok(coming.lineText(book, "en", "2026-12-29") == "Coming on \u2068" "14 January\u2069",
           "FeatureItem formats coming dates without year within 11 months, isolated");
        coming.date = "2028-01-14";
        ok(coming.lineText(book, "en", "2026-12-29") == "Coming on \u2068" "14 January 2028\u2069",
           "FeatureItem adds the year when a coming date is more than 11 months away");
        coming.date = "2026-13-45";
        ok(coming.lineText(book, "en", "2026-12-29").empty(),
           "FeatureItem draws nothing when the coming date cannot be read");
    }

    std::printf("\n%d of %d held\n", checks - failures, checks);
    return failures == 0 ? 0 : 1;
}
