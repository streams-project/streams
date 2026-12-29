// Search and LetterGrid tests: 7-column movement, Hangul composition, suggestions, and results.
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "Contract.hpp"
#include "search.h"

using streams::place::Feed;
using streams::remote::Word;
using streams::search::Did;
using streams::search::GenreItem;
using streams::search::LetterKeys;
using streams::search::LetterPlace;
using streams::search::Search;
using streams::search::TopKey;
using streams::search::Zone;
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

Did press(Search &screen, const char *keys, const Words &words, bool rtl = false) {
    Did did = Did::Nothing;
    for (const char *key = keys; *key != '\0'; ++key) {
        did = screen.press(wordOf(*key), words, rtl);
    }
    return did;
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

std::vector<Feed::Card> sampleTiles(int count) {
    std::vector<Feed::Card> cards;
    for (int i = 0; i < count; ++i) {
        Feed::Card card;
        card.key = "movie:" + std::to_string(100 + i);
        card.name = "Film " + std::to_string(i);
        cards.push_back(card);
    }
    return cards;
}

} // namespace

int main(int argc, char **argv) {
    if (argc < 2) {
        std::fprintf(stderr, "usage: search_test <path-to-strings-en.json>\n");
        return 2;
    }
    const Words book = loadStrings(argv[1]);
    ok(!book.empty(), "strings/en.json was found and parsed");
    for (const char *key : {"nav.search", "say.space", "say.delete", "say.letters",
                            "search.letters", "search.recommended", "search.empty",
                            "notifications.title", "say.notifications_unread"}) {
        ok(book.count(key) == 1, key);
    }

    // --------------------------------------------------------- LetterGrid mechanics & Hangul Jamo
    {
        LetterKeys keys;
        ok(keys.lines() == 5, "28 English keys fill 4 letter rows + 1 top row");
        ok(keys.parts().size() == 3, "English-only grid omits Globe on the top row");
        ok(LetterPlace{1, 0}.press("", keys) == "a", "letter (1,0) appends 'a'");

        // Short last row nearest-column Down drop and RTL mirrored reading.
        LetterKeys ko;
        ko.letters = "\xE3\x84\xB1\xE3\x84\xB4\xE3\x84\xB7\xE3\x84\xB9\xE3\x85\x81\xE3\x85\x82"
                     "\xE3\x85\x85\xE3\x85\x8F\xE3\x85\x93"; // 9 Hangul keys => row 2 has 2 cols
        ko.globe = true;
        ok(ko.lines() == 3 && ko.parts().size() == 4,
           "own-script LetterKeys enables Globe on top line");
        const auto drop = LetterPlace{1, 5}.move(Word::Down, ko);
        ok(drop.has_value() && drop->line == 2 && drop->column == 1,
           "Down from right column lands on nearest column of shorter bottom row");

        // Hangul syllable assembly and decomposition on delete.
        std::string hangulText = streams::search::appendLetter("", 0x3131); // ㄱ
        hangulText = streams::search::appendLetter(hangulText, 0x314F);     // ㅏ -> 가
        hangulText = streams::search::appendLetter(hangulText, 0x3131);     // ㄱ -> 각
        ok(hangulText == "\xEA\xB0\x81", "Hangul Jamo composes syllable block 각");
        ok(streams::search::deleteLetter(hangulText) == "\xEA\xB0\x80",
           "delete splits jongseong back to 가");

        // Mirrored RTL LTR grid fills English letters from the left column visually.
        LetterKeys rtlEnglish;
        rtlEnglish.mirrored = true;
        ok(rtlEnglish.at(1, 0) == static_cast<std::uint32_t>('g') &&
               rtlEnglish.at(1, 6) == static_cast<std::uint32_t>('a'),
           "mirrored LTR grid flips column index within rows of 7");
    }

    // --------------------------------------------------- Zones, Stale Guards, Suggestions, Results
    {
        Search search;
        search.setNav({{"Home", "home"}, {"Films", "films"}},
                      {{"Action", "80"}, {"Drama", "90"}}, "Sam");
        search.setOffered(sampleTiles(6));

        ok(search.zone() == Zone::Letters && search.saying(book) == "a",
           "Search starts on Letters at (1,0) saying 'a'");

        // Top-line keys: digits toggle and Space/Delete speech + editing.
        ok(press(search, "U", book) == Did::Moved && search.saying(book) == book.at("say.space"),
           "Up from row 1 reaches Space on top line");
        ok(press(search, "R", book) == Did::Moved && search.saying(book) == "123",
           "Right moves to 123 toggle");
        ok(press(search, "O", book) == Did::Moved && search.digits() &&
               search.saying(book) == "abc",
           "OK toggles digits and switch label shows first 3 letters");
        ok(press(search, "O", book) == Did::Moved && !search.digits(),
           "OK toggles back to letters");
        ok(press(search, "R", book) == Did::Moved && search.saying(book) == book.at("say.delete"),
           "Right moves to Delete key when Globe is absent");

        // Navigating up to Top bar and Back returning to Letters before leaving.
        ok(press(search, "U", book) == Did::Moved && search.zone() == Zone::Top &&
               search.saying(book) == book.at("nav.search"),
           "Up from top letter row enters Top bar on SEARCH_TAB");
        ok(press(search, "RO", book) == Did::GoTab && search.targetTabScreen() == "home",
           "Right then OK picks first tab and emits GoTab");
        ok(press(search, "B", book) == Did::Moved && search.zone() == Zone::Letters,
           "Back from Top bar returns focus to Letters");

        // Typing 'a' at (1,0), landing stale vs current suggestions.
        press(search, "LLD", book);
        ok(press(search, "O", book) == Did::TextChanged && search.text() == "a",
           "OK on letter 'a' updates search text");
        const int g1 = search.nextSuggestGeneration();
        const int g2 = search.nextSuggestGeneration();
        search.landSuggestions(g1, {"stale item"});
        ok(!search.showSuggestions(), "stale suggest generation is ignored");
        search.landSuggestions(g2, {"Action Hero", "Afterlife", ""});
        ok(search.showSuggestions() && search.suggestions().size() == 2,
           "current suggest generation populates non-blank suggestions");

        // Moving Right from top row enters Suggestions strip; Back dismisses; Right enters again.
        ok(press(search, "R", book) == Did::Moved, "Right moves to column 1 on letter row 1");
        // Walk to right edge of row 1 (col 6) then Right into Suggestions strip.
        ok(press(search, "RRRRR", book) == Did::Moved &&
               search.place() == LetterPlace{1, 6},
           "Right walks to the right edge of letter row 1");
        ok(press(search, "R", book) == Did::Moved && search.zone() == Zone::Suggestions &&
               search.saying(book) == "Action Hero",
           "Right from letter row 1 enters Suggestions strip");
        ok(press(search, "R", book) == Did::Moved && search.saying(book) == "Afterlife",
           "Right moves along Suggestion chips");
        ok(press(search, "LO", book) == Did::SearchNow && !search.showSuggestions() &&
               search.text() == "Action Hero" && search.submittedQuery() == "Action Hero",
           "OK on a suggestion dismisses strip, sets text/submittedQuery, and triggers SearchNow");

        // Land results and navigate 4-across PosterGrid + OK opens title.
        const int sr1 = search.nextSearchGeneration();
        const int sr2 = search.nextSearchGeneration();
        search.landResults(sr1, sampleTiles(2), true);
        ok(search.shown().empty(), "stale search generation is ignored");
        search.landResults(sr2, sampleTiles(6), true);
        ok(search.zone() == Zone::Results && search.result() == 0 &&
               search.saying(book) == "Film 0",
           "current search generation focuses Results grid when triggered from Letters");
        ok(press(search, "DR", book) == Did::Moved && search.result() == 5,
           "Down + Right moves across 4-across poster grid to index 5");
        ok(press(search, "O", book) == Did::OpenTitle && search.chosenTitleKey() == "movie:105",
           "OK on result tile emits OpenTitle with card key");
        ok(press(search, "LL", book) == Did::Moved && search.zone() == Zone::Letters,
           "Left at first column of Results returns to Letters");

        // Genres list under the letter grid.
        press(search, "DDDD", book);
        ok(search.zone() == Zone::Genres && search.saying(book) == "Action",
           "Down past last letter row enters Genres menu");
        ok(press(search, "DO", book) == Did::GoGenre && search.targetGenreId() == "90",
           "Down + OK in Genres opens selected genre id");
        ok(press(search, "B", book) == Did::Went, "Back from Genres leaves Search");
    }

    // ------------------- GET /v1/screens/search (24 tiles), TopBar WHO/BELL, empty/failed states
    {
        Search search;
        search.setNav({{"Home", "home"}, {"Films", "films"}},
                      {{"Action", "80"}}, "Sam", true, 3);
        search.setRecommended("Recommended for Sam", sampleTiles(30));

        ok(search.offered().size() == 24 && search.shown().size() == 24,
           "recommended tiles cap at 24 matching GET /v1/screens/search");
        ok(search.heading(book) == "Recommended for Sam",
           "before typing, heading keeps the server's recommended section title");

        // Reaching WHO_TAB (profile menu) and BELL_TAB (notifications) from Search TopBar.
        ok(press(search, "UU", book) == Did::Moved && search.zone() == Zone::Top &&
               search.tab() == Feed::SEARCH_TAB,
           "Up twice from Letters reaches Search TopBar");
        ok(press(search, "L", book) == Did::Moved && search.tab() == Feed::WHO_TAB &&
               search.saying(book) == "Sam",
           "Left from Search tab reaches profile avatar WHO_TAB");
        ok(press(search, "O", book) == Did::OpenMenu, "OK on WHO_TAB emits OpenMenu");
        ok(press(search, "RRRR", book) == Did::Moved && search.tab() == Feed::BELL_TAB,
           "Right walks past last tab onto BELL_TAB when signed in");
        const std::string bellSpeech = search.saying(book);
        ok(bellSpeech.find('3') != std::string::npos && bellSpeech.find('{') == std::string::npos,
           "BELL_TAB speech fills {n} unread count with no raw placeholder left");
        ok(press(search, "O", book) == Did::OpenNotifications,
           "OK on BELL_TAB emits OpenNotifications");

        // Up from Row 0 of Results with no suggestions reaches TopBar.
        press(search, "B", book); // back to Letters (line 0: Space -> 123 -> Delete -> Results)
        press(search, "RRR", book);
        ok(search.zone() == Zone::Results && search.result() == 0,
           "Right from letter grid enters recommended results grid");
        ok(press(search, "U", book) == Did::Moved && search.zone() == Zone::Top,
           "Up from row 0 of Results reaches TopBar when suggestions strip is closed");

        // 404 server response clears recommendations cleanly without any Home fallback.
        search.clearRecommended();
        ok(search.shown().empty() && search.heading(book) == book.at("search.recommended"),
           "404 clearRecommended leaves grid empty (no Home fallback) and falls back to string key");

        // Empty search results substitute {query} and leave zero {placeholder} tokens.
        search.setText("  zebra  ");
        ok(search.loadState() == streams::search::LoadState::Loading,
           "typing a non-blank query enters LoadState::Loading");
        const int gEmpty = search.nextSearchGeneration();
        search.landResults(gEmpty, {}, false);
        ok(search.loadState() == streams::search::LoadState::Empty,
           "empty search answer enters LoadState::Empty");
        const std::string emptyMsg = search.emptyMessage(book);
        ok(emptyMsg.find("zebra") != std::string::npos &&
               emptyMsg.find("{query}") == std::string::npos &&
               emptyMsg.find('{') == std::string::npos,
           "search.empty substitutes {query} with zero raw placeholders remaining");

        // Failed search respects generation guard and clears stale tiles.
        const int gStale = search.nextSearchGeneration();
        const int gLive = search.nextSearchGeneration();
        search.landFailed(gStale);
        ok(search.loadState() == streams::search::LoadState::Empty,
           "stale search failure is ignored");
        search.landFailed(gLive);
        ok(search.loadState() == streams::search::LoadState::Failed,
           "current search failure enters LoadState::Failed");
    }

    if (failures > 0) {
        std::printf("\n%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("\n%d of %d held\n", checks, checks);
    return 0;
}
