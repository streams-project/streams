// Key map, focus preservation by id, scroll, read-ahead, and spoken output on Notifications.
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "Contract.hpp"
#include "notifications.h"

using streams::notifications::Notice;
using streams::notifications::Notices;
using streams::notifications::Spot;
using streams::remote::Word;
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

std::string slurp(const std::string &path) {
    std::ifstream in(path);
    std::ostringstream buffer;
    buffer << in.rdbuf();
    return buffer.str();
}

Words loadStrings(const std::string &path) {
    const std::string raw = slurp(path);
    if (raw.empty()) {
        return {};
    }
    const contract::Json::Value doc = contract::Json::parse(raw);
    return contract::Json::map<std::string>(doc, [](const contract::Json::Value &v) {
        return contract::Json::as_text(v);
    });
}

Notice notice(const std::string &id, const std::string &name, bool unread = false,
              const std::string &kind = "notification.coming",
              const std::string &day = "2026-11-15") {
    Notice item;
    item.id = id;
    item.key = "movie:" + id;
    item.name = name;
    item.kind = kind;
    item.day = day;
    item.unread = unread;
    return item;
}

} // namespace

int main(int argc, char **argv) {
    if (argc < 2) {
        std::fprintf(stderr, "usage: notifications_test <path-to-strings-en.json>\n");
        return 2;
    }
    const Words book = loadStrings(argv[1]);
    ok(!book.empty(), "strings/en.json was found and parsed");
    for (const char *key : {"notifications.title", "notifications.empty", "say.unread",
                            "notification.coming", "notification.reminder_live",
                            "notification.new_arrival", "notification.new_season",
                            "notification.new_episode"}) {
        ok(book.count(key) == 1, key);
    }

    // Empty feed behavior and accessibility speech.
    {
        Spot empty{Notices{}};
        ok(empty.at() == 0 && empty.scrolled() == 0, "empty feed starts at 0 with 0 scroll");
        ok(empty.wantsMore(), "an empty feed asks to load its first page");
        ok(empty.choose() == Spot::Chose::Nothing && empty.chosen() == nullptr,
           "OK on an empty feed chooses nothing");
        ok(!empty.press(Word::Down) && !empty.press(Word::Up), "Up and Down stop on an empty feed");
        ok(!empty.press(Word::Left) && empty.leaves(Word::Left) && empty.leaves(Word::Back),
           "Left and Back leave without reporting a redraw");
        ok(!empty.leaves(Word::Right) && !empty.leaves(Word::Ok),
           "Right and OK never leave Notifications");
        ok(empty.says(book) ==
               book.at("notifications.title") + "\n" + book.at("notifications.empty"),
           "empty feed speaks title and empty message");
    }

    // Navigation, scroll window, read-ahead reach, and focus preservation by notice id.
    {
        Notices page;
        page.items = {notice("n1", "First", true, "notification.coming", "2026-11-10"),
                      notice("n2", "Second", false, "notification.new_arrival", "2026-11-11"),
                      notice("n3", "Third", true, "notification.new_season", "2026-11-12"),
                      notice("n4", "Fourth", false, "notification.new_episode", "2026-11-13"),
                      notice("n5", "Fifth", false, "", "2026-11-14")};
        page.more = true;

        Spot spot(page);
        ok(spot.at() == 0 && spot.scrolled() == 0, "starts on index 0");
        ok(!spot.wantsMore(), "at index 0 of 5 items, read-ahead has not reached the tail");
        ok(spot.says(book) ==
               book.at("notification.coming") + "\nFirst\n10 November 2026\n" + book.at("say.unread"),
           "spoken line joins kind, title, formatted day, and unread state");

        ok(!spot.press(Word::Up), "Up at top stops");
        ok(spot.press(Word::Down) && spot.at() == 1 && spot.scrolled() == 0,
           "Down moves to 1 inside the visible band");
        ok(spot.wantsMore(), "at index 1 of 5, at == last(4) - Reach(3) triggers wantsMore");
    }
    {
        // Re-check exact reach arithmetic with 7 items (`last=6`, `last - Reach = 3`).
        Notices page;
        for (int i = 0; i < 7; ++i) {
            page.items.push_back(notice("n" + std::to_string(i), "Title " + std::to_string(i),
                                        i == 1, "notification.new_arrival", "2026-11-15"));
        }
        page.more = true;
        Spot spot(page);
        ok(!spot.wantsMore(), "at 0 of 7 items with more=true, does not yet ask for more");
        spot.press(Word::Down);
        spot.press(Word::Down);
        ok(spot.at() == 2 && spot.scrolled() == 0 && !spot.wantsMore(),
           "line 2 of 3 visible rows stays unscrolled and before reach(3)");
        spot.press(Word::Down);
        ok(spot.at() == 3 && spot.scrolled() == 1 && spot.wantsMore(),
           "line 3 scrolls by 1 row and hits reach (last - 3 = 3)");

        // Focus stays on "n3" when a fresh notification is prepended at index 0.
        Notices fresh = page;
        fresh.items.insert(fresh.items.begin(), notice("n_new", "Newest", true));
        spot.arrived(fresh);
        ok(spot.at() == 4 && spot.chosen() != nullptr && spot.chosen()->id == "n3",
           "arrived() follows the focused notice by id when a new item prepends at the top");

        // Unknown kind omits the unknown wire label without dropping title/day; read() clears unread.
        spot.arrived(fresh.withRead("n3"));
        Notice custom = notice("c1", "Custom Show", false, "", "2026-11-16");
        Spot unknownSpot(Notices{{custom}, "", false});
        ok(unknownSpot.says(book) == "Custom Show\n16 November 2026",
           "unknown NoticeKind omits chip label and keeps title and formatted day");

        Notice badDay = notice("c2", "Bad Date Show", false, "", "2026-13-45");
        Spot badDaySpot(Notices{{badDay}, "", false});
        ok(badDay.dayWords().empty() && badDaySpot.says(book) == "Bad Date Show",
           "an unreadable notice day is drawn and spoken as nothing, never raw");

        // Deleting items clamps at_ to the end safely.
        spot.arrived(Notices{{notice("only", "Only One")}, "", false});
        ok(spot.at() == 0 && spot.chosen()->id == "only",
           "arrived() clamps cleanly when earlier notices vanish");
    }

    if (failures > 0) {
        std::printf("\n%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("\n%d of %d held\n", checks, checks);
    return 0;
}
