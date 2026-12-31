#include "help.h"

#include <algorithm>

namespace streams::help {
namespace {

int clampInt(int value, int least, int most) {
    return std::min(std::max(value, least), most);
}

} // namespace

std::string lookup(const Words &words, std::string_view key) {
    const auto found = words.find(std::string(key));
    return found == words.end() ? std::string() : found->second;
}

std::string fill(const std::string &pattern, std::string_view hole, const std::string &value) {
    const std::string token = "{" + std::string(hole) + "}";
    std::string out = pattern;
    std::size_t at = 0;
    while ((at = out.find(token, at)) != std::string::npos) {
        out.replace(at, token.size(), value);
        at += value.size();
    }
    return out;
}

// ------------------------------------------------------------------------------- HelpText & Home

std::string Line::plainText() const {
    std::string out;
    for (const Run &run : runs) {
        out += run.text;
    }
    return out;
}

bool Block::drawn() const {
    return kind != BlockKind::Tool && kind != BlockKind::Unknown;
}

std::vector<Block> Section::drawnBlocks() const {
    std::vector<Block> out;
    for (const Block &block : blocks) {
        if (block.drawn()) {
            out.push_back(block);
        }
    }
    return out;
}

// ------------------------------------------------------------------------------- Reading

void Reading::arrived(const Document &doc) {
    doc_ = doc;
    loaded_ = true;
    moved_ = 0;
}

void Reading::clear() {
    loaded_ = false;
    doc_ = Document();
    content_height_ = 0;
    moved_ = 0;
}

int Reading::maxMoved() const {
    return std::max(0, content_height_ - ReadingViewport);
}

void Reading::setContentHeight(int height_ref) {
    content_height_ = std::max(0, height_ref);
    moved_ = clampInt(moved_, 0, maxMoved());
}

Did Reading::press(Word word) {
    if (!loaded_) {
        // `HelpPage.swift:86, 106`: black while loading; only Back leaves.
        return word == Word::Back ? Did::Went : Did::Nothing;
    }
    switch (word) {
        case Word::Up: {
            const int next = std::max(0, moved_ - ScrollPage);
            if (next == moved_) {
                return Did::Nothing;
            }
            moved_ = next;
            return Did::Moved;
        }
        case Word::Down: {
            const int next = std::min(maxMoved(), moved_ + ScrollPage);
            if (next == moved_) {
                return Did::Nothing;
            }
            moved_ = next;
            return Did::Moved;
        }
        case Word::Back:
        case Word::Left:
            // `HelpPage.kt:71-72`: Up and Down scroll; Left and Back return to the list.
            return Did::Went;
        case Word::Right:
        case Word::Ok:
        default:
            break;
    }
    return Did::Nothing;
}

// ------------------------------------------------------------------------------- HelpCentre

void HelpCentre::clamp() {
    const int topic_count = static_cast<int>(home_.topics.size()) + 1;
    topic_ = clampInt(topic_, 0, topic_count - 1);
    const std::vector<int> focusable = focusableIndices(Words());
    if (focusable.empty()) {
        line_ = 0;
        right_ = false;
    } else {
        line_ = clampInt(line_, 0, static_cast<int>(focusable.size()) - 1);
    }
}

void HelpCentre::arrived(const Home &home) {
    home_ = home;
    has_home_ = true;
    asked_ = true;
    clamp();
}

void HelpCentre::failed() {
    has_home_ = false;
    asked_ = true;
}

void HelpCentre::openedDocument(const Document &doc) {
    reader_.arrived(doc);
}

std::vector<std::string> HelpCentre::topicLabels(const Words &words) const {
    std::vector<std::string> out;
    if (!has_home_) {
        return out;
    }
    out.reserve(home_.topics.size() + 1);
    for (const Topic &topic : home_.topics) {
        out.push_back(topic.title);
    }
    out.push_back(lookup(words, "help.policies"));
    return out;
}

std::vector<HelpCentre::Entry> HelpCentre::entries(const Words &words) const {
    std::vector<Entry> out;
    if (!has_home_) {
        return out;
    }
    if (topic_ == static_cast<int>(home_.topics.size())) {
        Entry header;
        header.word = lookup(words, "help.policies");
        out.push_back(header);
        for (const PolicyLink &policy : home_.policies) {
            Entry item;
            item.word = policy.title;
            item.kind = OpenKind::Policy;
            item.target = policy.id;
            out.push_back(item);
        }
        return out;
    }
    if (topic_ < 0 || static_cast<std::size_t>(topic_) >= home_.topics.size()) {
        return out;
    }
    const Topic &chosen = home_.topics[static_cast<std::size_t>(topic_)];
    for (const Group &group : chosen.groups) {
        Entry header;
        header.word = group.title;
        out.push_back(header);
        for (const ArticleLink &article : group.articles) {
            Entry item;
            item.word = article.title;
            item.kind = OpenKind::Article;
            item.target = article.slug;
            out.push_back(item);
        }
    }
    return out;
}

std::vector<int> HelpCentre::focusableIndices(const Words &words) const {
    const std::vector<Entry> list = entries(words);
    std::vector<int> out;
    for (std::size_t at = 0; at < list.size(); ++at) {
        if (list[at].focusable()) {
            out.push_back(static_cast<int>(at));
        }
    }
    return out;
}

int HelpCentre::activeEntryIndex(const Words &words) const {
    const std::vector<int> focusable = focusableIndices(words);
    if (line_ < 0 || static_cast<std::size_t>(line_) >= focusable.size()) {
        return -1;
    }
    return focusable[static_cast<std::size_t>(line_)];
}

int HelpCentre::scrolledLines(const Words &words) const {
    const int at = activeEntryIndex(words);
    return std::max(0, at - 7);
}

// `HelpPage.kt:155-180` and `HelpPage.swift:178-195` branch for branch.
Did HelpCentre::press(Word word, const Words &words) {
    if (reading_) {
        const Did did = reader_.press(word);
        if (did == Did::Went) {
            reading_ = false;
            reading_kind_ = OpenKind::None;
            reading_target_.clear();
            reader_.clear();
            return Did::Moved;
        }
        return did;
    }
    if (!has_home_) {
        return word == Word::Back ? Did::Went : Did::Nothing;
    }

    const std::vector<Entry> list = entries(words);
    const std::vector<int> focusable = focusableIndices(words);
    const int topic_count = static_cast<int>(home_.topics.size()) + 1;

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
        // On the topics column, the left edge of the page, Left returns to Get Help.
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
        if (line_ + 1 < static_cast<int>(focusable.size())) {
            line_ += 1;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if (right_ && word == Word::Ok) {
        const int entry_index = activeEntryIndex(words);
        if (entry_index < 0 || static_cast<std::size_t>(entry_index) >= list.size()) {
            return Did::Nothing;
        }
        const Entry &chosen = list[static_cast<std::size_t>(entry_index)];
        reading_ = true;
        reading_kind_ = chosen.kind;
        reading_target_ = chosen.target;
        reader_.clear();
        return chosen.kind == OpenKind::Policy ? Did::OpenPolicy : Did::OpenArticle;
    }
    if (word == Word::Up) {
        if (topic_ > 0) {
            topic_ -= 1;
            line_ = 0;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if (word == Word::Down) {
        if (topic_ + 1 < topic_count) {
            topic_ += 1;
            line_ = 0;
            return Did::Moved;
        }
        return Did::Nothing;
    }
    if ((word == Word::Right || word == Word::Ok) && !focusable.empty()) {
        right_ = true;
        return Did::Moved;
    }
    return Did::Nothing;
}

std::string HelpCentre::saying(const Words &words) const {
    if (reading_) {
        return std::string();
    }
    if (!has_home_) {
        return asked_ ? lookup(words, "help.off") : std::string();
    }
    if (right_) {
        const std::vector<Entry> list = entries(words);
        const int index = activeEntryIndex(words);
        if (index >= 0 && static_cast<std::size_t>(index) < list.size()) {
            return list[static_cast<std::size_t>(index)].word;
        }
        return std::string();
    }
    const std::vector<std::string> labels = topicLabels(words);
    if (topic_ >= 0 && static_cast<std::size_t>(topic_) < labels.size()) {
        return labels[static_cast<std::size_t>(topic_)];
    }
    return std::string();
}

// ------------------------------------------------------------------------------- GetHelp

GetHelp::GetHelp(const Info &info) : info_(info) {
    const int count = static_cast<int>(lines().size());
    at_ = clampInt(1, 0, count - 1);
}

void GetHelp::arrived(const Info &info) {
    info_ = info;
    const int count = static_cast<int>(lines().size());
    at_ = clampInt(at_, 0, count - 1);
}

const char *GetHelp::lineKey(MenuLine line) {
    switch (line) {
        case MenuLine::Back: return "help.back";
        case MenuLine::Member: return "help.member";
        case MenuLine::Device: return "help.device";
        case MenuLine::Network: return "help.network";
        case MenuLine::Centre: return "help.centre";
        case MenuLine::Settings: return "help.settings";
        case MenuLine::Contact: return "help.contact";
        case MenuLine::Check: return "help.check";
        case MenuLine::Reload: return "help.reload";
        case MenuLine::Exit: return "menu.exit";
        case MenuLine::SignOut: return "menu.sign_out";
    }
    return "help.back";
}

std::vector<GetHelp::MenuLine> GetHelp::lines() const {
    std::vector<MenuLine> out;
    out.push_back(MenuLine::Back);
    if (info_.signed_in) {
        out.push_back(MenuLine::Member);
    }
    out.push_back(MenuLine::Device);
    out.push_back(MenuLine::Network);
    out.push_back(MenuLine::Centre);
    if (info_.signed_in && !info_.kids) {
        out.push_back(MenuLine::Settings);
    }
    out.push_back(MenuLine::Contact);
    out.push_back(MenuLine::Check);
    out.push_back(MenuLine::Reload);
    if (info_.can_exit) {
        out.push_back(MenuLine::Exit);
    }
    if (info_.signed_in) {
        out.push_back(MenuLine::SignOut);
    }
    return out;
}

GetHelp::MenuLine GetHelp::currentLine() const {
    const std::vector<MenuLine> menu = lines();
    if (at_ < 0 || static_cast<std::size_t>(at_) >= menu.size()) {
        return MenuLine::Back;
    }
    return menu[static_cast<std::size_t>(at_)];
}

void GetHelp::checked(bool answered, std::int64_t took_ms) {
    has_check_ = true;
    check_ok_ = answered;
    check_ms_ = std::max<std::int64_t>(0, took_ms);
}

std::vector<GetHelp::Fact> GetHelp::facts(const Words &words) const {
    switch (currentLine()) {
        case MenuLine::Member:
            return {
                {lookup(words, "help.profile_name"), info_.profile_name},
                {lookup(words, "help.account_email"), info_.account_email},
                {lookup(words, "help.language"), info_.language_display},
            };
        case MenuLine::Device:
            return {
                {lookup(words, "help.app_version"), info_.app_version},
                {lookup(words, "help.software"), info_.software_version},
                {lookup(words, "help.model"), info_.device_model},
            };
        case MenuLine::Network:
            return {{lookup(words, "help.server"), info_.server}};
        case MenuLine::Contact:
            if (!info_.support_email.empty()) {
                return {{lookup(words, "help.contact.hint"), info_.support_email}};
            }
            return {};
        default:
            return {};
    }
}

std::string GetHelp::hint(const Words &words) const {
    switch (currentLine()) {
        case MenuLine::Centre:
            return lookup(words, "help.centre.hint");
        case MenuLine::Settings:
            return lookup(words, "help.settings.hint");
        case MenuLine::Contact:
            return info_.support_email.empty() ? lookup(words, "help.contact.none") : std::string();
        case MenuLine::Check:
            if (!has_check_) {
                return lookup(words, "help.check.hint");
            }
            return check_ok_ ? fill(lookup(words, "help.check.ok"), "ms", std::to_string(check_ms_))
                             : lookup(words, "help.check.fail");
        case MenuLine::Reload:
            return lookup(words, "help.reload.hint");
        case MenuLine::Exit:
            return lookup(words, "help.exit.hint");
        case MenuLine::SignOut:
            return lookup(words, "help.sign_out.hint");
        default:
            return std::string();
    }
}

std::string GetHelp::signOutAsk(const Words &words) const {
    return lookup(words, "menu.sign_out.ask");
}

Did GetHelp::press(Word word, const Words &words) {
    if (in_centre_) {
        const Did did = centre_.press(word, words);
        if (did == Did::Went) {
            in_centre_ = false;
            return Did::Moved;
        }
        return did;
    }
    if (asking_) {
        switch (word) {
            case Word::Left:
                if (answer_ == 0) {
                    return Did::Nothing;
                }
                answer_ = 0;
                return Did::Moved;
            case Word::Right:
                if (answer_ == 1) {
                    return Did::Nothing;
                }
                answer_ = 1;
                return Did::Moved;
            case Word::Back:
                asking_ = false;
                return Did::Moved;
            case Word::Ok:
                if (answer_ == 0) {
                    return Did::SignOut;
                }
                asking_ = false;
                return Did::Moved;
            default:
                return Did::Nothing;
        }
    }
    const std::vector<MenuLine> menu = lines();
    switch (word) {
        case Word::Up:
            if (at_ > 0) {
                at_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (at_ + 1 < static_cast<int>(menu.size())) {
                at_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Back:
        case Word::Left:
            // The menu is the left edge of the page: Left goes back, as Back does.
            return Did::Went;
        case Word::Ok:
            switch (currentLine()) {
                case MenuLine::Back:
                    return Did::Went;
                case MenuLine::Centre:
                    in_centre_ = true;
                    return Did::Moved;
                case MenuLine::Settings:
                    return Did::Settings;
                case MenuLine::Check:
                    return Did::Check;
                case MenuLine::Reload:
                    return Did::Reload;
                case MenuLine::Exit:
                    return Did::Exit;
                case MenuLine::SignOut:
                    asking_ = true;
                    answer_ = 1;
                    return Did::Moved;
                case MenuLine::Member:
                case MenuLine::Device:
                case MenuLine::Network:
                case MenuLine::Contact:
                    return Did::Nothing;
            }
            return Did::Nothing;
        case Word::Right:
        default:
            return Did::Nothing;
    }
    return Did::Nothing;
}

std::string GetHelp::saying(const Words &words) const {
    if (in_centre_) {
        return centre_.saying(words);
    }
    if (asking_) {
        return lookup(words, answer_ == 0 ? "menu.sign_out" : "common.cancel");
    }
    return lookup(words, lineKey(currentLine()));
}

// ------------------------------------------------------------------------------- Problem

bool screenHere(std::string_view route_target, const std::optional<std::string> &route_screen,
                const std::optional<std::string> &screen_name) {
    // Games carries no server screen (empty state only), so it must never trigger the 8 s Offline
    // problem fallback.
    if (route_screen.has_value() && *route_screen == "games") {
        return true;
    }
    if (!screen_name.has_value()) {
        return false;
    }
    std::optional<std::string> wanted;
    if (route_target == "home") {
        wanted = std::string("home");
    } else if (route_target == "kids_home") {
        wanted = std::string("kids");
    } else {
        wanted = route_screen;
    }
    return !wanted.has_value() || *screen_name == *wanted;
}

Problem::Problem(ProblemKind kind, const std::string &notice) : kind_(kind), notice_(notice) {}

void Problem::setNotice(const std::string &notice) { notice_ = notice; }

void Problem::resetWait(bool has_screen) {
    elapsed_ms_ = 0;
    has_screen_ = has_screen;
    timed_out_ = false;
}

void Problem::tick(std::int64_t elapsed_ms, bool has_screen) {
    has_screen_ = has_screen;
    if (has_screen) {
        elapsed_ms_ = 0;
        timed_out_ = false;
        return;
    }
    elapsed_ms_ = std::max<std::int64_t>(0, elapsed_ms);
    if (elapsed_ms_ >= OfflineWaitMs) {
        timed_out_ = true;
    }
}

bool Problem::visible(const Words &words) const {
    if (kind_ != ProblemKind::Offline) {
        return true;
    }
    // `Problem.kt:140-141`: with no words yet, keep waiting instead of drawing a wordless pill.
    return timed_out_ && !has_screen_ && !lookup(words, "problem.offline").empty();
}

std::string Problem::heading(const Words &words) const {
    switch (kind_) {
        case ProblemKind::NotFound: return lookup(words, "problem.not_found");
        case ProblemKind::Upgrade: return lookup(words, "problem.upgrade");
        case ProblemKind::Offline: return lookup(words, "problem.offline");
    }
    return std::string();
}

std::string Problem::line(const Words &words) const {
    switch (kind_) {
        case ProblemKind::NotFound:
            return lookup(words, "problem.not_found.help");
        case ProblemKind::Upgrade:
            return lookup(words, "problem.upgrade.help");
        case ProblemKind::Offline:
            return !notice_.empty() ? notice_ : lookup(words, "problem.offline.help");
    }
    return std::string();
}

std::string Problem::button(const Words &words) const {
    switch (kind_) {
        case ProblemKind::NotFound: return lookup(words, "nav.home");
        case ProblemKind::Upgrade: return std::string();
        case ProblemKind::Offline: return lookup(words, "problem.retry");
    }
    return std::string();
}

std::string Problem::saying(const Words &words) const {
    return button(words);
}

Did Problem::press(Word word) {
    switch (word) {
        case Word::Ok:
            switch (kind_) {
                case ProblemKind::NotFound:
                    return Did::GoHome;
                case ProblemKind::Upgrade:
                    return Did::Nothing;
                case ProblemKind::Offline:
                    attempts_ += 1;
                    resetWait(false);
                    return Did::Retry;
            }
            return Did::Nothing;
        case Word::Back:
            switch (kind_) {
                case ProblemKind::NotFound:
                    return Did::GoHome;
                case ProblemKind::Upgrade:
                    return Did::Leaves;
                case ProblemKind::Offline:
                    return Did::Went;
            }
            return Did::Nothing;
        default:
            return Did::Nothing;
    }
}

} // namespace streams::help
