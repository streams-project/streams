// Where does the remote go on Get Help, the Help Centre, article reading, and problem screens?
//
// Scripted key sequences, clock ticks, and string-key checks against `help.h` and
// `strings/en.json`. Nothing here needs an Xbox, a console, a Windows toolchain or a screen.
//
//     c++ -std=c++17 -Wall -Wextra -I platform/contract/generated/types \
//         apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/help.cpp \
//         apps/xbox/surfaces/remote/help_test.cpp -o help && ./help strings/en.json
#include <algorithm>
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "Contract.hpp"
#include "help.h"

using streams::help::ArticleLink;
using streams::help::Block;
using streams::help::BlockKind;
using streams::help::Did;
using streams::help::Document;
using streams::help::GetHelp;
using streams::help::Group;
using streams::help::HelpCentre;
using streams::help::Home;
using streams::help::Line;
using streams::help::PolicyLink;
using streams::help::Problem;
using streams::help::ProblemKind;
using streams::help::Reading;
using streams::help::Run;
using streams::help::Section;
using streams::help::Topic;
using streams::help::Words;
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

template <typename Screen>
Did press(Screen &screen, const char *keys, const Words &words) {
    Did did = Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = screen.press(wordOf(*key), words);
    }
    return did;
}

Did press(Problem &problem, const char *keys) {
    Did did = Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = problem.press(wordOf(*key));
    }
    return did;
}

Home sampleHome() {
    Home home;
    Topic start;
    start.id = "start";
    start.title = "Start here";
    Group basics;
    basics.id = "basics";
    basics.title = "Basics";
    basics.articles = {
        ArticleLink{"first", "Getting started", "Where to begin"},
        ArticleLink{"second", "Watching offline", "Downloads"},
    };
    Group billing;
    billing.id = "billing";
    billing.title = "Plans";
    for (int i = 0; i < 8; ++i) {
        billing.articles.push_back(ArticleLink{"plan-" + std::to_string(i),
                                               "Plan " + std::to_string(i), ""});
    }
    start.groups = {basics, billing};

    Topic playback;
    playback.id = "play";
    playback.title = "Playback";
    Group sound;
    sound.id = "sound";
    sound.title = "Audio";
    sound.articles = {ArticleLink{"subtitles", "Subtitles", ""}};
    playback.groups = {sound};

    home.topics = {start, playback};
    home.policies = {PolicyLink{"terms", "Terms"}, PolicyLink{"privacy", "Privacy"}};
    return home;
}

Document sampleArticle() {
    Document doc;
    doc.id = "first";
    doc.title = "Getting started";

    Section s1;
    Block p;
    p.kind = BlockKind::Paragraph;
    Line l1;
    l1.runs = {Run{"Open the ", false, ""}, Run{"menu", true, ""}};
    p.lines = {l1};

    Block tool;
    tool.kind = BlockKind::Tool;
    tool.tool = "diagnostics";

    Block unk;
    unk.kind = BlockKind::Unknown;

    s1.blocks = {p, tool, unk};

    Section s2;
    s2.title = "More";
    s2.folded = true;
    Block list;
    list.kind = BlockKind::List;
    Line l2;
    l2.runs = {Run{"Help", false, "/help"}};
    list.lines = {l2};
    s2.blocks = {list};

    doc.sections = {s1, s2};
    return doc;
}

int indexOfLine(const std::vector<GetHelp::MenuLine> &lines, GetHelp::MenuLine wanted) {
    for (std::size_t i = 0; i < lines.size(); ++i) {
        if (lines[i] == wanted) {
            return static_cast<int>(i);
        }
    }
    return -1;
}

} // namespace

int main(int argc, char **argv) {
    const char *stringsPath = argc > 1 ? argv[1] : "strings/en.json";
    const Words book = readWords(stringsPath);

    // --------------------------------------------------- every help & problem key exists in strings
    {
        ok(!book.empty(), "strings/en.json was found and parsed");
        const char *const keys[] = {
            "common.cancel",
            "help.account_email",
            "help.app_version",
            "help.back",
            "help.centre",
            "help.centre.hint",
            "help.check",
            "help.check.fail",
            "help.check.hint",
            "help.check.ok",
            "help.contact",
            "help.contact.hint",
            "help.contact.none",
            "help.device",
            "help.exit.hint",
            "help.intro",
            "help.language",
            "help.member",
            "help.model",
            "help.network",
            "help.off",
            "help.policies",
            "help.profile_name",
            "help.reload",
            "help.reload.hint",
            "help.server",
            "help.settings",
            "help.settings.hint",
            "help.sign_out.hint",
            "help.software",
            "menu.exit",
            "menu.help",
            "menu.sign_out",
            "menu.sign_out.ask",
            "nav.home",
            "problem.not_found",
            "problem.not_found.help",
            "problem.offline",
            "problem.offline.help",
            "problem.retry",
            "problem.upgrade",
            "problem.upgrade.help",
        };
        bool all_present = true;
        for (const char *key : keys) {
            if (streams::help::lookup(book, key).empty()) {
                std::printf("FAIL missing string key: %s\n", key);
                all_present = false;
            }
        }
        ok(all_present, "every string key GetHelp, HelpCentre, and Problem use is in strings/en.json");
    }

    // --------------------------------------------------------- GetHelp line visibility & navigation
    {
        GetHelp::Info adult;
        adult.signed_in = true;
        adult.profile_name = "Sam";
        adult.kids = false;
        adult.account_email = "viewer@host.example";
        adult.language_display = "English";
        adult.server = "https://box.invalid";
        adult.support_email = "support@host.example";
        adult.app_version = "1.0.0";
        adult.software_version = "Xbox OS";
        adult.device_model = "Series X";

        GetHelp help(adult);
        const auto lines = help.lines();
        ok(lines.size() == 11, "a signed-in adult sees all eleven GetHelp menu lines");
        ok(help.at() == 1 && help.currentLine() == GetHelp::MenuLine::Member,
           "GetHelp opens at index 1 on Member when signed in");
        ok(help.saying(book) == book.at("help.member"), "saying speaks the active line");
        ok(help.facts(book).size() == 3 && help.facts(book)[0].value == "Sam" &&
               help.facts(book)[1].value == "viewer@host.example",
           "Member shows profile name, account email, and language facts");
        ok(press(help, "O", book) == Did::Nothing,
           "OK on an information-only line like Member does nothing");
        ok(press(help, "R", book) == Did::Nothing,
           "Right on GetHelp does nothing because the right pane holds no focusable controls");
        ok(press(help, "U", book) == Did::Moved && help.currentLine() == GetHelp::MenuLine::Back,
           "Up moves to Back at index 0");
        ok(press(help, "U", book) == Did::Nothing, "Up at index 0 stops");
        ok(press(help, "O", book) == Did::Went, "OK on Back leaves GetHelp");
        ok(press(help, "L", book) == Did::Went && press(help, "B", book) == Did::Went,
           "Left and Back from the left menu leave GetHelp");

        // Walk to Device, Network, Settings, Contact, Check, Reload, Exit, SignOut.
        ok(press(help, "DD", book) == Did::Moved && help.currentLine() == GetHelp::MenuLine::Device,
           "Down twice reaches Device");
        ok(help.facts(book).size() == 3 && help.facts(book)[2].value == "Series X",
           "Device displays app version, software version, and device model");

        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::Network &&
               help.facts(book)[0].value == "https://box.invalid",
           "Network shows the active server address");

        press(help, "DD", book);
        ok(help.currentLine() == GetHelp::MenuLine::Settings &&
               press(help, "O", book) == Did::Settings,
           "OK on Settings asks the shell to open Settings");

        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::Contact &&
               help.facts(book).size() == 1 && help.facts(book)[0].value == "support@host.example",
           "Contact displays the server support email when provided");

        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::Check &&
               help.hint(book) == book.at("help.check.hint"),
           "Check starts with the check hint before probing /v1/ready");
        ok(press(help, "O", book) == Did::Check, "OK on Check requests a server probe");
        help.checked(true, 42);
        ok(help.hint(book).find("42") != std::string::npos,
           "a successful probe formats the elapsed milliseconds into help.check.ok");
        help.checked(false, 100);
        ok(help.hint(book) == book.at("help.check.fail"),
           "a failed probe shows help.check.fail");

        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::Reload && press(help, "O", book) == Did::Reload,
           "OK on Reload restarts from Address.START");

        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::Exit && press(help, "O", book) == Did::Exit,
           "OK on Exit closes the app");

        // Sign out confirmation prompt.
        press(help, "D", book);
        ok(help.currentLine() == GetHelp::MenuLine::SignOut && !help.asking(),
           "Down reaches Sign Out");
        ok(press(help, "O", book) == Did::Moved && help.asking() && help.answer() == 1,
           "OK on Sign Out opens the prompt defaulting to Cancel (index 1)");
        ok(help.signOutAsk(book) == book.at("menu.sign_out.ask"),
           "Sign Out confirmation reads menu.sign_out.ask");
        ok(help.saying(book) == book.at("common.cancel"),
           "screen reader speaks Cancel while the prompt defaults there");
        ok(press(help, "R", book) == Did::Nothing && help.answer() == 1,
           "Right stops at Cancel");
        ok(press(help, "U", book) == Did::Nothing && press(help, "D", book) == Did::Nothing,
           "Up and Down do nothing inside the horizontal Sign Out prompt");
        ok(press(help, "L", book) == Did::Moved && help.answer() == 0 && help.asking(),
           "Left moves to Sign Out without closing the prompt");
        ok(help.saying(book) == book.at("menu.sign_out"),
           "screen reader speaks Sign Out when selected");
        ok(press(help, "L", book) == Did::Nothing, "Left again stops at Sign Out");
        ok(press(help, "B", book) == Did::Moved && !help.asking(),
           "Back closes the Sign Out prompt");
        press(help, "OO", book);
        ok(!help.asking(), "OK on default Cancel dismisses the prompt without signing out");
        ok(press(help, "OLO", book) == Did::SignOut,
           "OK then Left then OK confirms signing out");
    }

    // --------------------------------------------------- GetHelp kids, signed-out, and tvOS parity
    {
        GetHelp::Info kids;
        kids.signed_in = true;
        kids.kids = true;
        GetHelp kidsHelp(kids);
        const auto kidsLines = kidsHelp.lines();
        ok(indexOfLine(kidsLines, GetHelp::MenuLine::Member) >= 0 &&
               indexOfLine(kidsLines, GetHelp::MenuLine::SignOut) >= 0 &&
               indexOfLine(kidsLines, GetHelp::MenuLine::Settings) == -1,
           "a kids profile keeps Member and Sign Out and hides Settings");

        GetHelp::Info guest;
        guest.signed_in = false;
        guest.can_exit = false;
        GetHelp guestHelp(guest);
        const auto guestLines = guestHelp.lines();
        ok(indexOfLine(guestLines, GetHelp::MenuLine::Member) == -1 &&
               indexOfLine(guestLines, GetHelp::MenuLine::Settings) == -1 &&
               indexOfLine(guestLines, GetHelp::MenuLine::SignOut) == -1 &&
               indexOfLine(guestLines, GetHelp::MenuLine::Exit) == -1,
           "signed-out without Exit omits Member, Settings, Sign Out, and Exit");
        ok(guestHelp.currentLine() == GetHelp::MenuLine::Device,
           "when signed out, index 1 opens directly on Device");

        // Move to Contact with empty support_email.
        while (guestHelp.currentLine() != GetHelp::MenuLine::Contact) {
            press(guestHelp, "D", book);
        }
        ok(guestHelp.facts(book).empty() && guestHelp.hint(book) == book.at("help.contact.none"),
           "Contact with no support_email displays help.contact.none");
    }

    // ------------------------------------------------------- HelpCentre, HelpText, and Reading
    {
        GetHelp::Info info;
        info.signed_in = true;
        GetHelp help(info);
        while (help.currentLine() != GetHelp::MenuLine::Centre) {
            press(help, "D", book);
        }
        ok(press(help, "O", book) == Did::Moved && help.inCentre(),
           "OK on Help Centre opens HelpCentre inside GetHelp");
        ok(press(help, "L", book) == Did::Nothing && press(help, "R", book) == Did::Nothing &&
               press(help, "O", book) == Did::Nothing,
           "while /v1/help has not loaded, Left, Right, and OK do nothing");
        help.centre().failed();
        ok(help.saying(book) == book.at("help.off"),
           "a failed /v1/help read reports help.off");
        ok(press(help, "B", book) == Did::Moved && !help.inCentre(),
           "and Back leaves HelpCentre back to GetHelp even when /v1/help failed");

        press(help, "O", book);
        help.centre().arrived(sampleHome());
        const auto topics = help.centre().topicLabels(book);
        ok(topics.size() == 3 && topics[0] == "Start here" && topics[1] == "Playback" &&
               topics[2] == book.at("help.policies"),
           "HelpCentre topics append help.policies after the server topics");
        ok(help.centre().entries(book).size() == 12 &&
               help.centre().focusableIndices(book).size() == 10,
           "entries interleave group headings with focusable articles");
        ok(help.saying(book) == "Start here", "on left column, saying speaks the active topic");

        // Enter right column, walk past headings and scroll threshold.
        ok(press(help, "R", book) == Did::Moved && help.centre().inRight() &&
               help.centre().activeEntryIndex(book) == 1,
           "Right enters the article column on the first focusable article (index 1, skipping heading 0)");
        ok(help.saying(book) == "Getting started", "saying speaks the active article");
        ok(press(help, "U", book) == Did::Nothing, "Up on the first article stops");
        press(help, "DDDDDDDDD", book);
        ok(help.centre().activeEntryIndex(book) == 11 && help.centre().scrolledLines(book) == 4,
           "Down skips the second group heading and computes scrolled lines above row 7");
        ok(press(help, "D", book) == Did::Nothing, "Down stops on the last article");
        ok(press(help, "L", book) == Did::Moved && !help.centre().inRight(),
           "Left on the right column returns focus to the left topic column");

        // Switch topic to Playback then Policies; Down/Up resets right-column line to 0.
        ok(press(help, "DD", book) == Did::Moved && help.centre().topic() == 2 &&
               help.centre().line() == 0,
           "Down to Policies resets the right column line to 0");
        press(help, "R", book);
        ok(help.centre().inRight() && help.centre().entries(book)[1].word == "Terms",
           "Policies topic shows help.policies heading and policy entries");
        ok(press(help, "O", book) == Did::OpenPolicy && help.centre().reading() &&
               help.centre().readingTarget() == "terms",
           "OK on a policy triggers Did::OpenPolicy");
        ok(press(help, "L", book) == Did::Nothing,
           "while the policy is still loading, Left does nothing (only Back leaves)");
        ok(press(help, "B", book) == Did::Moved && !help.centre().reading(),
           "Back while loading returns to the HelpCentre list");

        // Return to the topics column, move up to Start here, enter Articles, and open the first article.
        ok(press(help, "LUURO", book) == Did::OpenArticle &&
               help.centre().reading() &&
               help.centre().readingKind() == HelpCentre::OpenKind::Article &&
               help.centre().readingTarget() == "first",
           "switching back up to Start here and pressing OK on the first article triggers Did::OpenArticle");
        const Document art = sampleArticle();
        ok(art.sections[0].drawnBlocks().size() == 1 &&
               art.sections[0].blocks[0].lines[0].plainText() == "Open the menu",
           "HelpText skips Tool and Unknown blocks and joins runs into plain text");
        help.centre().openedDocument(art);
        help.centre().reader().setContentHeight(1600);
        ok(help.saying(book).empty(), "Reading announces nothing on press");
        ok(press(help, "D", book) == Did::Moved && help.centre().reader().moved() == 320,
           "Down scrolls Reading by 320 ref px");
        ok(press(help, "DD", book) == Did::Moved && help.centre().reader().moved() == 680,
           "Down clamps at contentHeight - (1080 - 160)");
        ok(press(help, "D", book) == Did::Nothing, "Down at the bottom stops");
        ok(press(help, "U", book) == Did::Moved && help.centre().reader().moved() == 360,
           "Up scrolls Reading back by 320 ref px");
        ok(press(help, "L", book) == Did::Moved && !help.centre().reading(),
           "Left inside Reading returns to the HelpCentre article list");
        ok(press(help, "BL", book) == Did::Moved && !help.inCentre(),
           "Back leaves the article column and Left leaves HelpCentre back to GetHelp");
    }

    // ---------------------------------------------------------------------- Problem screens
    {
        ok(streams::help::screenHere("home", std::nullopt, std::string("home")),
           "screenHere matches home target against screen name 'home'");
        ok(streams::help::screenHere("kids_home", std::nullopt, std::string("kids")),
           "screenHere maps kids_home target to screen name 'kids'");
        ok(!streams::help::screenHere("screen", std::string("search"), std::string("home")),
           "screenHere rejects a screen left over from another tab");
        ok(!streams::help::screenHere("home", std::nullopt, std::nullopt),
           "screenHere returns false when no screen has arrived yet");
        ok(streams::help::screenHere("screen", std::string("games"), std::nullopt),
           "Games tab has no server screen and never triggers the 8 s Offline error");

        Problem notFound(ProblemKind::NotFound);
        ok(notFound.visible(book) && notFound.heading(book) == book.at("problem.not_found") &&
               notFound.button(book) == book.at("nav.home"),
           "NotFound problem reads heading and nav.home button from strings");
        ok(press(notFound, "O") == Did::GoHome && press(notFound, "B") == Did::GoHome,
           "both OK and Back on NotFound send the viewer Home");

        Problem upgrade(ProblemKind::Upgrade);
        ok(upgrade.visible(book) && upgrade.button(book).empty() &&
               upgrade.saying(book).empty(),
           "Upgrade problem has no button");
        ok(press(upgrade, "O") == Did::Nothing && press(upgrade, "B") == Did::Leaves,
           "Upgrade ignores OK and leaves to system/shell on Back");

        Problem offline(ProblemKind::Offline);
        offline.tick(7999, false);
        ok(!offline.timedOut() && !offline.visible(book),
           "Offline problem stays hidden before 8,000 ms");
        offline.tick(8000, false);
        ok(offline.timedOut() && !offline.visible(Words{}),
           "even after 8,000 ms, Offline stays hidden when words have not arrived");
        ok(offline.visible(book) && offline.line(book) == book.at("problem.offline.help"),
           "once words exist and 8,000 ms elapsed, Offline displays problem.offline.help");
        offline.setNotice("Maintenance until 06:00");
        ok(offline.line(book) == "Maintenance until 06:00",
           "a server notice replaces problem.offline.help when non-empty");
        ok(press(offline, "O") == Did::Retry && offline.attempts() == 1 && !offline.timedOut(),
           "OK on Offline increments attempts, resets the 8,000 ms timer, and asks for Retry");
        ok(press(offline, "B") == Did::Went, "Back on Offline goes back");
    }

    if (failures > 0) {
        std::printf("\n%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("\n%d of %d held\n", checks, checks);
    return 0;
}
