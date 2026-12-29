// Search and its seven-across letter grid (`search/LetterGrid.kt` and `search/Search.kt`).
//
// The tenth screen state machine on Xbox that needs no Windows. Holds the 7-column `LetterGrid`
// (distinct from the 10-column QWERTY `keys::Keys` used on SignIn/Gate: top line of Space / 123 /
// Globe? / Delete, short-row nearest-column Down, Hangul syllable & Kana voicing composition, and
// RTL mirrored LTR sets) plus `Search` across all five zones: Top bar, Letters, Genres,
// Suggestions (`/v1/search/suggest`), and Results (4-across poster grid).
//
// No Win2D, no WinRT, no swap chain, no controller: every generation guard against stale network
// answers, zone transition rule, and screen-reader output lives here and is verified against
// `strings/en.json` and `Suggestions.basic.json`.
#ifndef STREAMS_XBOX_SEARCH_H
#define STREAMS_XBOX_SEARCH_H

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "place.h"
#include "remote.h"
#include "settings.h"

namespace streams::search {

using streams::place::Feed;
using streams::remote::Word;
using streams::settings::Words;

// Measured layout constants in 1080p reference pixels (`LetterGrid.kt:20-22`, `Search.kt:53-54`,
// `PosterGrid.kt`, and `GET /v1/screens/search` recommended section cap of 24).
constexpr int Across = 7;
constexpr int StepPx = 66;
constexpr int CellPx = 62;
constexpr int OfferedLimit = 24;
constexpr int GenresLimit = 6;
constexpr int PostersAcross = 4;
constexpr std::int64_t SettleMs = 350;

inline constexpr const char *EnglishLetters = "abcdefghijklmnopqrstuvwxyz'-";
inline constexpr const char *DigitKeys = "1234567890-&:.";

// Top line actions on `LetterGrid` (`LetterGrid.kt:70`).
enum class TopKey : std::uint8_t { Space, Digits, Globe, Delete };

struct ColRange {
    int first = 0;
    int last = 0;

    bool contains(int column) const { return column >= first && column <= last; }
};

// Keys shown on the seven-across letter grid (`LetterGrid.kt:38-67`).
struct LetterKeys {
    std::string letters = EnglishLetters;
    bool globe = false;
    bool mirrored = false;
    std::string switch_word = "123";

    std::vector<std::uint32_t> codePoints() const;
    std::optional<std::uint32_t> at(int line, int column) const;
    int lines() const;
    std::vector<TopKey> tops() const;
    std::vector<ColRange> parts() const;
    int highPx() const { return lines() * StepPx; }
};

// Cursor coordinate on `LetterGrid`. Line 0 holds Space/Digits/Globe?/Delete (`LetterGrid.kt:73`).
struct LetterPlace {
    int line = 1;
    int column = 0;

    bool operator==(const LetterPlace &other) const {
        return line == other.line && column == other.column;
    }

    std::optional<TopKey> top(const LetterKeys &keys) const;
    std::optional<LetterPlace> move(Word word, const LetterKeys &keys) const;
    std::string press(const std::string &text, const LetterKeys &keys) const;
};

// Joins UTF-8 codepoint composition/deletion matching `LetterGrid.kt:187-243`.
std::string appendLetter(const std::string &text, std::uint32_t codepoint);
std::string deleteLetter(const std::string &text);
std::string trimQuery(const std::string &text);

// ----------------------------------------------------------------------------------------- Search

enum class Zone : std::uint8_t { Top, Letters, Genres, Suggestions, Results };

struct GenreItem {
    std::string label;
    std::string genre;
};

// Recommended titles returned by `GET /v1/screens/search` before anything is typed.
// Keeps the server's exact section title and tile order (no fallback to Home on 404).
struct Recommended {
    std::string title;
    std::vector<Feed::Card> cards;
};

// Explicit load status for the search query results grid.
enum class LoadState : std::uint8_t { Idle, Loading, Ready, Empty, Failed };

// What a press on `Search` asks the shell above to do.
enum class Did : std::uint8_t {
    Nothing,
    Moved,
    TextChanged,
    SearchNow,
    OpenMenu,
    OpenNotifications,
    GoTab,
    GoGenre,
    OpenTitle,
    Went,
};

// Search state surviving back navigation from a title (`Search.kt:60-415`).
class Search {
public:
    void setNav(const std::vector<Feed::Tab> &tabs, const std::vector<GenreItem> &genres,
                const std::string &who_name = std::string(), bool has_bell = false, int unread = 0);

    const std::vector<Feed::Tab> &tabs() const { return tabs_; }
    const std::vector<GenreItem> &genres() const { return genres_; }
    bool hasWho() const { return !who_name_.empty(); }
    bool hasBell() const { return has_bell_; }
    int unread() const { return unread_; }

    const std::string &text() const { return text_; }
    void setText(const std::string &text);

    Zone zone() const { return zone_; }
    LoadState loadState() const { return load_state_; }
    const LetterPlace &place() const { return place_; }
    int tab() const { return tab_; }
    int genre() const { return genre_; }
    int suggestion() const { return suggestion_; }
    int result() const { return result_; }
    bool english() const { return english_; }
    bool digits() const { return digits_; }

    bool initialSuggestStarted() const { return initial_suggest_started_; }
    void markInitialSuggestStarted() { initial_suggest_started_ = true; }
    bool needsDebouncedFetch() const { return text_ != submitted_query_; }

    int suggestGeneration() const { return suggest_generation_; }
    int searchGeneration() const { return search_generation_; }
    int nextSuggestGeneration();
    void invalidateSuggestions();
    void dismissSuggestions();
    int nextSearchGeneration();

    void beginLoading();
    void setRecommended(const Recommended &recommended);
    void setRecommended(const std::string &title, const std::vector<Feed::Card> &tiles);
    void clearRecommended();
    void setOffered(const std::vector<Feed::Card> &tiles);
    void landSuggestions(int generation, const std::vector<std::string> &items);
    void landResults(int generation, const std::vector<Feed::Card> &tiles, bool focus_if_letters = false);
    void landFailed(int generation);

    const std::string &recommendedTitle() const { return recommended_title_; }
    const std::vector<Feed::Card> &offered() const { return offered_; }
    const std::vector<Feed::Card> &results() const { return results_; }
    const std::vector<std::string> &suggestions() const { return suggestions_; }
    bool showSuggestions() const { return suggestions_open_ && !suggestions_.empty(); }
    const std::vector<Feed::Card> &shown() const;

    // Heading above the results/recommendations grid: typed text when non-blank, otherwise the
    // server-written `recommended` title from `GET /v1/screens/search`, or `search.recommended`.
    std::string heading(const Words &words) const;

    // Localized empty-search message with `{query}` substituted (never leaving raw `{query}`).
    std::string emptyMessage(const Words &words) const;

    const std::string &targetTabScreen() const { return target_tab_screen_; }
    const std::string &targetGenreId() const { return target_genre_id_; }
    const std::string &chosenTitleKey() const { return chosen_title_key_; }
    const std::string &submittedQuery() const { return submitted_query_; }

    LetterKeys letterKeys(const Words &words, bool rtl = false) const;
    Did press(Word word, const Words &words = Words(), bool rtl = false);
    std::string saying(const Words &words, bool rtl = false) const;

private:
    std::vector<Feed::Tab> tabs_;
    std::vector<GenreItem> genres_;
    std::string who_name_;
    bool has_bell_ = false;
    int unread_ = 0;

    std::string text_;
    std::string submitted_query_;
    bool has_submitted_ = false;
    bool initial_suggest_started_ = false;
    LoadState load_state_ = LoadState::Idle;

    std::string recommended_title_;
    std::vector<Feed::Card> offered_;
    std::vector<Feed::Card> results_;
    std::vector<std::string> suggestions_;
    bool suggestions_open_ = false;
    int suggestion_ = 0;

    int suggest_generation_ = 0;
    int search_generation_ = 0;

    Zone zone_ = Zone::Letters;
    LetterPlace place_;
    int tab_ = Feed::SEARCH_TAB;
    int genre_ = 0;
    int result_ = 0;
    bool english_ = false;
    bool digits_ = false;

    std::string target_tab_screen_;
    std::string target_genre_id_;
    std::string chosen_title_key_;
};

} // namespace streams::search

#endif // STREAMS_XBOX_SEARCH_H
