// Get Help, the Help Centre with its article/policy reader, and the problem screens.
//
// The seventh key map on this surface that needs no Windows. `GetHelp` is the diagnostic sidebar
// and action list reached from the profile menu or landing; `HelpCentre` browses server topics,
// article groups, and policies into `Reading`, a page scrolled a screenful at a time; and
// `Problem` handles `Target::not_found`, `Target::upgrade`, and the 8,000 ms offline fallback.
//
// No Win2D, no WinRT, no swap chain, no controller: every rule about which lines appear for a
// signed-in, signed-out, or kids viewer, how focus moves across topics and articles, and what
// Back and Left do at each depth lives here.
//
// The twins, file for file:
//
//     GetHelp      help/GetHelp.kt       help/GetHelp.swift
//     HelpCentre   help/HelpPage.kt      help/HelpPage.swift
//     Block        help/HelpText.kt      help/HelpText.swift
//     Problem      help/Problem.kt       help/Problem.swift
//
// Where the two television twins differ, this file notes it on the line:
//
//   1. `GetHelp.kt` offers `menu.exit` and `GetHelp.swift` omits it because tvOS apps cannot quit
//      themselves. Xbox UWP apps can exit, so `Info::can_exit` defaults to `true` and can be
//      cleared where exit is unavailable.
//   2. `GetHelp.kt:138-145` keeps `Left` inside the horizontal Sign Out / Cancel pills rather than
//      closing the prompt (`Back` closes it); `Settings` uses the vertical `Question` confirm
//      where `Left` closes.
//   3. `Problem.kt:140-141` refuses to show the offline problem screen until `problem.offline`
//      exists in `words`, so a server that never sent strings leaves the page waiting rather than
//      drawing an empty white pill.
//
// It holds no English literals. Every label key (`help.back`, `help.member`, `help.device`,
// `help.network`, `help.centre`, `help.settings`, `help.contact`, `help.check`, `help.check.ok`,
// `help.check.fail`, `help.check.hint`, `help.reload`, `menu.exit`, `menu.sign_out`,
// `common.cancel`, `help.policies`, `help.off`, `problem.not_found`, `problem.not_found.help`,
// `problem.upgrade`, `problem.upgrade.help`, `problem.offline`, `problem.offline.help`,
// `problem.retry`, `nav.home`) comes from `strings/*.json`.
#ifndef STREAMS_XBOX_HELP_H
#define STREAMS_XBOX_HELP_H

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "remote.h"

namespace streams::help {

using streams::remote::Word;

// A language file's key-to-translation table (`strings/<lang>.json`).
using Words = std::map<std::string, std::string>;

// Drawing and scroll geometry in 1080p reference pixels (`HelpPage.kt:45-49`).
constexpr int MoveMs = 240;
constexpr int ScrollPage = 320;
constexpr int ScreenHeight = 1080;
constexpr int FirstLine = 262;
constexpr int LineStep = 78;
constexpr int ReadingTop = 80;
constexpr int ReadingViewport = ScreenHeight - 160;
constexpr int CentreViewport = ScreenHeight - FirstLine - 60;

// How long Browse waits before reporting the offline problem screen (`Problem.kt:33`).
constexpr std::int64_t OfflineWaitMs = 8000;

std::string lookup(const Words &words, std::string_view key);
std::string fill(const std::string &pattern, std::string_view hole, const std::string &value);

// ------------------------------------------------------------------------------- HelpText & Home

// What a block of a help article or policy is (`Contract.hpp`'s `HelpBlockKind`).
enum class BlockKind : std::uint8_t {
    Paragraph,
    Heading,
    Steps,
    List,
    Note,
    Tool,
    Unknown,
};

struct Run {
    std::string text;
    bool bold = false;
    std::string link;
};

struct Line {
    std::vector<Run> runs;

    std::string plainText() const;
};

struct Block {
    BlockKind kind = BlockKind::Paragraph;
    std::vector<Line> lines;
    std::string tool;

    // Actions (`Tool`) are for apps that have them, and unknown kinds are skipped (`HelpText.kt:70-71`).
    bool drawn() const;
};

struct Section {
    std::string title;
    bool folded = false;
    std::vector<Block> blocks;

    // Folds stay open on a television; only drawable blocks remain.
    std::vector<Block> drawnBlocks() const;
};

struct Document {
    std::string id;
    std::string title;
    std::string updated;
    std::vector<Section> sections;
};

struct ArticleLink {
    std::string slug;
    std::string title;
    std::string summary;
};

struct PolicyLink {
    std::string id;
    std::string title;
};

struct Group {
    std::string id;
    std::string title;
    std::vector<ArticleLink> articles;
};

struct Topic {
    std::string id;
    std::string title;
    std::vector<Group> groups;
};

struct Home {
    std::vector<Topic> topics;
    std::vector<PolicyLink> policies;
    std::vector<ArticleLink> popular;
};

// ------------------------------------------------------------------------------- Actions

enum class Did : std::uint8_t {
    Nothing,
    Moved,
    Went,
    Settings,
    Check,
    Reload,
    Exit,
    SignOut,
    OpenArticle,
    OpenPolicy,
    GoHome,
    Retry,
    Leaves,
};

// ------------------------------------------------------------------------------- Reading

// An article or policy scrolled a screenful at a time (`HelpPage.kt:59-91`).
class Reading {
public:
    void arrived(const Document &doc);
    void clear();

    bool loaded() const { return loaded_; }
    const Document &document() const { return doc_; }

    void setContentHeight(int height_ref);
    int contentHeight() const { return content_height_; }
    int moved() const { return moved_; }
    int maxMoved() const;

    Did press(Word word);

private:
    bool loaded_ = false;
    Document doc_;
    int content_height_ = 0;
    int moved_ = 0;
};

// ------------------------------------------------------------------------------- HelpCentre

// Topics on the left and grouped articles (plus Policies) on the right (`HelpPage.kt:114-222`).
class HelpCentre {
public:
    enum class OpenKind : std::uint8_t { None, Article, Policy };

    struct Entry {
        std::string word;
        OpenKind kind = OpenKind::None;
        std::string target;

        bool focusable() const { return kind != OpenKind::None; }
    };

    void arrived(const Home &home);
    void failed();

    bool loaded() const { return has_home_; }
    bool asked() const { return asked_; }
    bool inRight() const { return right_; }
    int topic() const { return topic_; }
    int line() const { return line_; }

    bool reading() const { return reading_; }
    OpenKind readingKind() const { return reading_kind_; }
    const std::string &readingTarget() const { return reading_target_; }
    Reading &reader() { return reader_; }
    const Reading &reader() const { return reader_; }

    void openedDocument(const Document &doc);

    std::vector<std::string> topicLabels(const Words &words) const;
    std::vector<Entry> entries(const Words &words) const;
    std::vector<int> focusableIndices(const Words &words) const;
    int activeEntryIndex(const Words &words) const;
    int scrolledLines(const Words &words) const;

    Did press(Word word, const Words &words = Words());
    std::string saying(const Words &words) const;

private:
    void clamp();

    bool has_home_ = false;
    bool asked_ = false;
    Home home_;
    int topic_ = 0;
    bool right_ = false;
    int line_ = 0;

    bool reading_ = false;
    OpenKind reading_kind_ = OpenKind::None;
    std::string reading_target_;
    Reading reader_;
};

// ------------------------------------------------------------------------------- GetHelp

struct GetHelpInfo {
    bool signed_in = false;
    std::string profile_name;
    bool kids = false;
    std::string account_email;
    std::string language_display;
    std::string server;
    std::string support_email;
    std::string app_version;
    std::string software_version;
    std::string device_model;
    bool can_exit = true;
};

// Who and what this device/account is, and the ways to get unstuck (`GetHelp.kt:43-207`).
class GetHelp {
public:
    enum class MenuLine : std::uint8_t {
        Back,
        Member,
        Device,
        Network,
        Centre,
        Settings,
        Contact,
        Check,
        Reload,
        Exit,
        SignOut,
    };

    using Info = GetHelpInfo;

    struct Fact {
        std::string head;
        std::string value;
    };

    explicit GetHelp(const Info &info = Info());

    void arrived(const Info &info);
    const Info &info() const { return info_; }

    std::vector<MenuLine> lines() const;
    int at() const { return at_; }
    MenuLine currentLine() const;

    bool asking() const { return asking_; }
    int answer() const { return answer_; }

    bool inCentre() const { return in_centre_; }
    HelpCentre &centre() { return centre_; }
    const HelpCentre &centre() const { return centre_; }

    void checked(bool answered, std::int64_t took_ms);
    bool hasCheck() const { return has_check_; }

    std::vector<Fact> facts(const Words &words) const;
    std::string hint(const Words &words) const;
    std::string signOutAsk(const Words &words) const;

    Did press(Word word, const Words &words = Words());
    std::string saying(const Words &words) const;

    static const char *lineKey(MenuLine line);

private:
    Info info_;
    int at_ = 1;
    bool asking_ = false;
    int answer_ = 1;
    bool in_centre_ = false;
    HelpCentre centre_;
    bool has_check_ = false;
    bool check_ok_ = false;
    std::int64_t check_ms_ = 0;
};

// ------------------------------------------------------------------------------- Problem

// True when the loaded screen matches the active route target (`Problem.kt:120-125`).
bool screenHere(std::string_view route_target, const std::optional<std::string> &route_screen,
                const std::optional<std::string> &screen_name);

enum class ProblemKind : std::uint8_t { NotFound, Upgrade, Offline };

// NotFound, Upgrade, and the 8,000 ms Offline problem screen (`Problem.kt:36-156`).
class Problem {
public:
    explicit Problem(ProblemKind kind, const std::string &notice = std::string());

    ProblemKind kind() const { return kind_; }
    void setNotice(const std::string &notice);
    void resetWait(bool has_screen = false);
    void tick(std::int64_t elapsed_ms, bool has_screen);

    bool timedOut() const { return timed_out_; }
    bool hasScreen() const { return has_screen_; }
    int attempts() const { return attempts_; }

    // True when the problem view should be shown instead of Browse.
    bool visible(const Words &words) const;

    std::string heading(const Words &words) const;
    std::string line(const Words &words) const;
    std::string button(const Words &words) const;
    std::string saying(const Words &words) const;

    Did press(Word word);

private:
    ProblemKind kind_ = ProblemKind::Offline;
    std::string notice_;
    std::int64_t elapsed_ms_ = 0;
    bool has_screen_ = false;
    bool timed_out_ = false;
    int attempts_ = 0;
};

} // namespace streams::help

#endif // STREAMS_XBOX_HELP_H
