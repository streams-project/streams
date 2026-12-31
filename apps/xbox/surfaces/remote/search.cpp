#include "search.h"

#include <algorithm>
#include <cctype>
#include <cstdlib>

namespace streams::search {
namespace {

constexpr std::uint32_t HangulBase = 0xAC00;
constexpr std::uint32_t HangulEnd = 0xD7A3;

constexpr std::uint32_t Choseong[] = {
    0x3131, 0x3132, 0x3134, 0x3137, 0x3138, 0x3139, 0x3141, 0x3142, 0x3143, 0x3145,
    0x3146, 0x3147, 0x3148, 0x3149, 0x314A, 0x314B, 0x314C, 0x314D, 0x314E,
};

constexpr std::uint32_t Jungseong[] = {
    0x314F, 0x3150, 0x3151, 0x3152, 0x3153, 0x3154, 0x3155, 0x3156, 0x3157, 0x3158, 0x3159,
    0x315A, 0x315B, 0x315C, 0x315D, 0x315E, 0x315F, 0x3160, 0x3161, 0x3162, 0x3163,
};

std::vector<std::uint32_t> decodeUtf8(const std::string &text) {
    std::vector<std::uint32_t> cps;
    std::size_t i = 0;
    while (i < text.size()) {
        const unsigned char b0 = static_cast<unsigned char>(text[i]);
        if (b0 < 0x80) {
            cps.push_back(b0);
            i += 1;
        } else if ((b0 & 0xE0) == 0xC0 && i + 1 < text.size()) {
            const unsigned char b1 = static_cast<unsigned char>(text[i + 1]);
            cps.push_back(((b0 & 0x1F) << 6) | (b1 & 0x3F));
            i += 2;
        } else if ((b0 & 0xF0) == 0xE0 && i + 2 < text.size()) {
            const unsigned char b1 = static_cast<unsigned char>(text[i + 1]);
            const unsigned char b2 = static_cast<unsigned char>(text[i + 2]);
            cps.push_back(((b0 & 0x0F) << 12) | ((b1 & 0x3F) << 6) | (b2 & 0x3F));
            i += 3;
        } else if ((b0 & 0xF8) == 0xF0 && i + 3 < text.size()) {
            const unsigned char b1 = static_cast<unsigned char>(text[i + 1]);
            const unsigned char b2 = static_cast<unsigned char>(text[i + 2]);
            const unsigned char b3 = static_cast<unsigned char>(text[i + 3]);
            cps.push_back(((b0 & 0x07) << 18) | ((b1 & 0x3F) << 12) | ((b2 & 0x3F) << 6) |
                          (b3 & 0x3F));
            i += 4;
        } else {
            cps.push_back(b0);
            i += 1;
        }
    }
    return cps;
}

void appendUtf8(std::string &out, std::uint32_t cp) {
    if (cp < 0x80) {
        out.push_back(static_cast<char>(cp));
    } else if (cp < 0x800) {
        out.push_back(static_cast<char>(0xC0 | (cp >> 6)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else if (cp < 0x10000) {
        out.push_back(static_cast<char>(0xE0 | (cp >> 12)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else {
        out.push_back(static_cast<char>(0xF0 | (cp >> 18)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 12) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    }
}

std::string encodeUtf8(const std::vector<std::uint32_t> &cps) {
    std::string out;
    for (std::uint32_t cp : cps) {
        appendUtf8(out, cp);
    }
    return out;
}

bool isWhitespaceOrRlm(std::uint32_t cp) {
    return cp == ' ' || cp == '\t' || cp == '\n' || cp == '\r' || cp == 0x200F;
}

std::uint32_t hangulOf(int cho, int jung, int jong = 0) {
    return HangulBase + static_cast<std::uint32_t>((cho * 21 + jung) * 28 + jong);
}

int indexIn(const std::uint32_t *table, std::size_t len, std::uint32_t cp) {
    for (std::size_t i = 0; i < len; ++i) {
        if (table[i] == cp) {
            return static_cast<int>(i);
        }
    }
    return -1;
}

int singleJong(std::uint32_t cp) {
    switch (cp) {
        case 0x3131: return 1;
        case 0x3132: return 2;
        case 0x3134: return 4;
        case 0x3137: return 7;
        case 0x3139: return 8;
        case 0x3141: return 16;
        case 0x3142: return 17;
        case 0x3145: return 19;
        case 0x3146: return 20;
        case 0x3147: return 21;
        case 0x3148: return 22;
        case 0x314A: return 23;
        case 0x314B: return 24;
        case 0x314C: return 25;
        case 0x314D: return 26;
        case 0x314E: return 27;
        default: return 0;
    }
}

int combineJong(int first_jong, std::uint32_t cp) {
    switch (first_jong) {
        case 1: return cp == 0x3145 ? 3 : 0;
        case 4: return cp == 0x3148 ? 5 : (cp == 0x314E ? 6 : 0);
        case 8:
            switch (cp) {
                case 0x3131: return 9;
                case 0x3141: return 10;
                case 0x3142: return 11;
                case 0x3145: return 12;
                case 0x314C: return 13;
                case 0x314D: return 14;
                case 0x314E: return 15;
                default: return 0;
            }
        case 17: return cp == 0x3145 ? 18 : 0;
        default: return 0;
    }
}

int decomposeJong(int jong) {
    switch (jong) {
        case 3: return 1;
        case 5:
        case 6: return 4;
        case 9:
        case 10:
        case 11:
        case 12:
        case 13:
        case 14:
        case 15: return 8;
        case 18: return 17;
        default: return 0;
    }
}

bool detachJong(int jong, int &rem_jong, int &next_cho) {
    switch (jong) {
        case 1: rem_jong = 0; next_cho = 0; return true;
        case 2: rem_jong = 0; next_cho = 1; return true;
        case 3: rem_jong = 1; next_cho = 9; return true;
        case 4: rem_jong = 0; next_cho = 2; return true;
        case 5: rem_jong = 4; next_cho = 12; return true;
        case 6: rem_jong = 4; next_cho = 18; return true;
        case 7: rem_jong = 0; next_cho = 3; return true;
        case 8: rem_jong = 0; next_cho = 5; return true;
        case 9: rem_jong = 8; next_cho = 0; return true;
        case 10: rem_jong = 8; next_cho = 6; return true;
        case 11: rem_jong = 8; next_cho = 7; return true;
        case 12: rem_jong = 8; next_cho = 9; return true;
        case 13: rem_jong = 8; next_cho = 16; return true;
        case 14: rem_jong = 8; next_cho = 17; return true;
        case 15: rem_jong = 8; next_cho = 18; return true;
        case 16: rem_jong = 0; next_cho = 6; return true;
        case 17: rem_jong = 0; next_cho = 7; return true;
        case 18: rem_jong = 17; next_cho = 9; return true;
        case 19: rem_jong = 0; next_cho = 9; return true;
        case 20: rem_jong = 0; next_cho = 10; return true;
        case 21: rem_jong = 0; next_cho = 11; return true;
        case 22: rem_jong = 0; next_cho = 12; return true;
        case 23: rem_jong = 0; next_cho = 14; return true;
        case 24: rem_jong = 0; next_cho = 15; return true;
        case 25: rem_jong = 0; next_cho = 16; return true;
        case 26: rem_jong = 0; next_cho = 17; return true;
        case 27: rem_jong = 0; next_cho = 18; return true;
        default: return false;
    }
}

std::uint32_t voiceKana(std::uint32_t last, std::uint32_t mark) {
    if (mark == 0x3099 || mark == 0x309B) {
        switch (last) {
            case 0x304B: return 0x304C; case 0x304D: return 0x304E; case 0x304F: return 0x3050;
            case 0x3051: return 0x3052; case 0x3053: return 0x3054; case 0x3055: return 0x3056;
            case 0x3057: return 0x3058; case 0x3059: return 0x305A; case 0x305B: return 0x305C;
            case 0x305D: return 0x305E; case 0x305F: return 0x3060; case 0x3061: return 0x3062;
            case 0x3064: return 0x3065; case 0x3066: return 0x3067; case 0x3068: return 0x3069;
            case 0x306F: return 0x3070; case 0x3072: return 0x3073; case 0x3075: return 0x3076;
            case 0x3078: return 0x3079; case 0x307B: return 0x307C; case 0x3046: return 0x3094;
            case 0x30AB: return 0x30AC; case 0x30AD: return 0x30AE; case 0x30AF: return 0x30B0;
            case 0x30B1: return 0x30B2; case 0x30B3: return 0x30B4; case 0x30B5: return 0x30B6;
            case 0x30B7: return 0x30B8; case 0x30B9: return 0x30BA; case 0x30BB: return 0x30BC;
            case 0x30BD: return 0x30BE; case 0x30BF: return 0x30C0; case 0x30C1: return 0x30C2;
            case 0x30C4: return 0x30C5; case 0x30C6: return 0x30C7; case 0x30C8: return 0x30C9;
            case 0x30CF: return 0x30D0; case 0x30D2: return 0x30D3; case 0x30D5: return 0x30D6;
            case 0x30D8: return 0x30D9; case 0x30DB: return 0x30DC; case 0x30A6: return 0x30F4;
            default: return 0;
        }
    }
    if (mark == 0x309A || mark == 0x309C) {
        switch (last) {
            case 0x306F: return 0x3071; case 0x3072: return 0x3074; case 0x3075: return 0x3077;
            case 0x3078: return 0x307A; case 0x307B: return 0x307D;
            case 0x30CF: return 0x30D1; case 0x30D2: return 0x30D4; case 0x30D5: return 0x30D7;
            case 0x30D8: return 0x30DA; case 0x30DB: return 0x30DD;
            default: return 0;
        }
    }
    return 0;
}

int clampInt(int value, int least, int most) { return std::min(std::max(value, least), most); }

int gridMove(int at, Word word, int last) {
    if (last < 0) {
        return 0;
    }
    switch (word) {
        case Word::Up: return at >= PostersAcross ? at - PostersAcross : at;
        case Word::Down: return at + PostersAcross <= last ? at + PostersAcross : at;
        case Word::Left: return (at % PostersAcross) > 0 ? at - 1 : at;
        case Word::Right: return (at % PostersAcross) < (PostersAcross - 1) && at < last ? at + 1 : at;
        default: return at;
    }
}

bool hasNonBlank(const std::string &text) {
    for (unsigned char ch : text) {
        if (!std::isspace(ch)) {
            return true;
        }
    }
    return false;
}

std::string utf8TakeFirstCodePoints(const std::string &text, int count) {
    const std::vector<std::uint32_t> cps = decodeUtf8(text);
    const std::size_t n = std::min(cps.size(), static_cast<std::size_t>(std::max(count, 0)));
    return encodeUtf8(std::vector<std::uint32_t>(cps.begin(), cps.begin() + n));
}

std::string fillHole(const std::string &pattern, std::string_view hole, const std::string &value) {
    const std::string token = "{" + std::string(hole) + "}";
    std::string out = pattern;
    std::size_t at = 0;
    while ((at = out.find(token, at)) != std::string::npos) {
        out.replace(at, token.size(), value);
        at += value.size();
    }
    return out;
}

} // namespace

// ------------------------------------------------------------------------------- LetterGrid

std::vector<std::uint32_t> LetterKeys::codePoints() const { return decodeUtf8(letters); }

std::optional<std::uint32_t> LetterKeys::at(int line, int column) const {
    if (line < 1 || column < 0 || column >= Across) {
        return std::nullopt;
    }
    const std::vector<std::uint32_t> cps = codePoints();
    const int col = mirrored ? (Across - 1 - column) : column;
    const std::size_t idx = static_cast<std::size_t>((line - 1) * Across + col);
    if (idx >= cps.size()) {
        return std::nullopt;
    }
    return cps[idx];
}

int LetterKeys::lines() const {
    const int count = static_cast<int>(codePoints().size());
    return 1 + (count + Across - 1) / Across;
}

std::vector<TopKey> LetterKeys::tops() const {
    if (globe) {
        return {TopKey::Space, TopKey::Digits, TopKey::Globe, TopKey::Delete};
    }
    return {TopKey::Space, TopKey::Digits, TopKey::Delete};
}

std::vector<ColRange> LetterKeys::parts() const {
    if (globe) {
        return {{0, 1}, {2, 3}, {4, 4}, {5, 6}};
    }
    return {{0, 2}, {3, 4}, {5, 6}};
}

std::optional<TopKey> LetterPlace::top(const LetterKeys &keys) const {
    if (line != 0) {
        return std::nullopt;
    }
    const std::vector<TopKey> t = keys.tops();
    const std::vector<ColRange> p = keys.parts();
    std::size_t part = 0;
    for (std::size_t i = 0; i < p.size(); ++i) {
        if (p[i].contains(column)) {
            part = i;
            break;
        }
    }
    return t[part];
}

std::optional<LetterPlace> LetterPlace::move(Word word, const LetterKeys &keys) const {
    auto fits = [&](const LetterPlace &place) {
        return place.line == 0 || keys.at(place.line, place.column).has_value();
    };
    const int last_line = keys.lines() - 1;
    switch (word) {
        case Word::Up:
            if (line > 0) {
                return LetterPlace{line - 1, column};
            }
            return std::nullopt;
        case Word::Down: {
            const LetterPlace below{line + 1, column};
            if (fits(below)) {
                return below;
            }
            if (line + 1 <= last_line) {
                int best_col = -1;
                int best_dist = 999;
                for (int c = 0; c < Across; ++c) {
                    const LetterPlace cand{line + 1, c};
                    if (!fits(cand)) {
                        continue;
                    }
                    const int dist = std::abs(c - column);
                    if (dist < best_dist) {
                        best_dist = dist;
                        best_col = c;
                    }
                }
                if (best_col >= 0) {
                    return LetterPlace{line + 1, best_col};
                }
            }
            return std::nullopt;
        }
        case Word::Left:
            if (line == 0) {
                const std::vector<ColRange> p = keys.parts();
                for (std::size_t i = 0; i < p.size(); ++i) {
                    if (p[i].contains(column)) {
                        if (i > 0) {
                            return LetterPlace{line, p[i - 1].first};
                        }
                        return std::nullopt;
                    }
                }
                return std::nullopt;
            }
            if (column > 0) {
                const LetterPlace left{line, column - 1};
                if (fits(left)) {
                    return left;
                }
            }
            return std::nullopt;
        case Word::Right:
            if (line == 0) {
                const std::vector<ColRange> p = keys.parts();
                for (std::size_t i = 0; i < p.size(); ++i) {
                    if (p[i].contains(column)) {
                        if (i + 1 < p.size()) {
                            return LetterPlace{line, p[i + 1].first};
                        }
                        return std::nullopt;
                    }
                }
                return std::nullopt;
            }
            if (column < Across - 1) {
                const LetterPlace right{line, column + 1};
                if (fits(right)) {
                    return right;
                }
            }
            return std::nullopt;
        default:
            return std::nullopt;
    }
}

std::string LetterPlace::press(const std::string &text, const LetterKeys &keys) const {
    const std::optional<TopKey> top_key = top(keys);
    if (top_key.has_value()) {
        switch (*top_key) {
            case TopKey::Space: return text + " ";
            case TopKey::Delete: return deleteLetter(text);
            case TopKey::Globe:
            case TopKey::Digits: return text;
        }
    }
    const std::optional<std::uint32_t> cp = keys.at(line, column);
    return cp.has_value() ? appendLetter(text, *cp) : text;
}

std::string appendLetter(const std::string &text, std::uint32_t cp) {
    std::vector<std::uint32_t> cps = decodeUtf8(text);
    if (cp == 0x3099 || cp == 0x309B || cp == 0x309A || cp == 0x309C) {
        if (!cps.empty()) {
            const std::uint32_t voiced = voiceKana(cps.back(), cp);
            if (voiced != 0) {
                cps.back() = voiced;
                return encodeUtf8(cps);
            }
        }
        cps.push_back(cp);
        return encodeUtf8(cps);
    }
    if (!cps.empty()) {
        const std::uint32_t last = cps.back();
        const int v_idx = indexIn(Jungseong, sizeof(Jungseong) / sizeof(Jungseong[0]), cp);
        const int c_idx = indexIn(Choseong, sizeof(Choseong) / sizeof(Choseong[0]), cp);
        const int last_cho = indexIn(Choseong, sizeof(Choseong) / sizeof(Choseong[0]), last);
        if (last_cho >= 0 && v_idx >= 0) {
            cps.back() = hangulOf(last_cho, v_idx, 0);
            return encodeUtf8(cps);
        }
        if (last >= HangulBase && last <= HangulEnd) {
            const int code = static_cast<int>(last - HangulBase);
            const int cho = code / (21 * 28);
            const int jung = (code % (21 * 28)) / 28;
            const int jong = code % 28;
            if (v_idx >= 0 && jong > 0) {
                int rem_jong = 0;
                int next_cho = 0;
                if (detachJong(jong, rem_jong, next_cho)) {
                    cps.back() = hangulOf(cho, jung, rem_jong);
                    cps.push_back(hangulOf(next_cho, v_idx, 0));
                    return encodeUtf8(cps);
                }
            } else if (c_idx >= 0) {
                if (jong == 0) {
                    const int j = singleJong(cp);
                    if (j > 0) {
                        cps.back() = hangulOf(cho, jung, j);
                        return encodeUtf8(cps);
                    }
                } else {
                    const int comp = combineJong(jong, cp);
                    if (comp > 0) {
                        cps.back() = hangulOf(cho, jung, comp);
                        return encodeUtf8(cps);
                    }
                }
            }
        }
    }
    cps.push_back(cp);
    return encodeUtf8(cps);
}

std::string deleteLetter(const std::string &text) {
    std::vector<std::uint32_t> cps = decodeUtf8(text);
    if (cps.empty()) {
        return std::string();
    }
    const std::uint32_t last = cps.back();
    if (last >= HangulBase && last <= HangulEnd) {
        const int code = static_cast<int>(last - HangulBase);
        const int cho = code / (21 * 28);
        const int jung = (code % (21 * 28)) / 28;
        const int jong = code % 28;
        if (jong > 0) {
            cps.back() = hangulOf(cho, jung, decomposeJong(jong));
        } else {
            cps.back() = Choseong[cho];
        }
        return encodeUtf8(cps);
    }
    cps.pop_back();
    return encodeUtf8(cps);
}

std::string trimQuery(const std::string &text) {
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

// ----------------------------------------------------------------------------------------- Search

void Search::setNav(const std::vector<Feed::Tab> &tabs, const std::vector<GenreItem> &genres,
                    const std::string &who_name, bool has_bell, int unread) {
    tabs_ = tabs;
    if (genres.size() > static_cast<std::size_t>(GenresLimit)) {
        genres_.assign(genres.begin(), genres.begin() + GenresLimit);
    } else {
        genres_ = genres;
    }
    who_name_ = who_name;
    has_bell_ = has_bell;
    unread_ = std::max(0, unread);
    if (!has_bell_ && tab_ == Feed::BELL_TAB) {
        tab_ = Feed::SEARCH_TAB;
    }
    if (who_name_.empty() && tab_ == Feed::WHO_TAB) {
        tab_ = Feed::SEARCH_TAB;
    }
    if (genre_ >= static_cast<int>(genres_.size())) {
        genre_ = std::max(0, static_cast<int>(genres_.size()) - 1);
    }
}

void Search::setText(const std::string &text) {
    text_ = text;
    if (trimQuery(text).empty()) {
        results_.clear();
        result_ = 0;
        load_state_ = LoadState::Idle;
    } else {
        load_state_ = LoadState::Loading;
    }
}

int Search::nextSuggestGeneration() {
    suggest_generation_ += 1;
    return suggest_generation_;
}

void Search::invalidateSuggestions() { suggest_generation_ += 1; }

void Search::dismissSuggestions() {
    suggest_generation_ += 1;
    suggestions_open_ = false;
    suggestion_ = 0;
    if (zone_ == Zone::Suggestions) {
        zone_ = Zone::Letters;
    }
}

int Search::nextSearchGeneration() {
    search_generation_ += 1;
    return search_generation_;
}

void Search::beginLoading() {
    if (!trimQuery(text_).empty()) {
        load_state_ = LoadState::Loading;
    }
}

void Search::setRecommended(const Recommended &recommended) {
    setRecommended(recommended.title, recommended.cards);
}

void Search::setRecommended(const std::string &title, const std::vector<Feed::Card> &tiles) {
    recommended_title_ = title;
    if (tiles.size() > static_cast<std::size_t>(OfferedLimit)) {
        offered_.assign(tiles.begin(), tiles.begin() + OfferedLimit);
    } else {
        offered_ = tiles;
    }
    result_ = clampInt(result_, 0, std::max(0, static_cast<int>(shown().size()) - 1));
    if (shown().empty() && zone_ == Zone::Results) {
        zone_ = Zone::Letters;
    }
}

void Search::clearRecommended() { setRecommended(std::string(), {}); }

void Search::setOffered(const std::vector<Feed::Card> &tiles) {
    setRecommended(std::string(), tiles);
}

void Search::landSuggestions(int generation, const std::vector<std::string> &items) {
    if (generation != suggest_generation_) {
        return;
    }
    std::vector<std::string> clean;
    for (const std::string &item : items) {
        if (hasNonBlank(item)) {
            clean.push_back(item);
        }
    }
    suggestions_ = std::move(clean);
    suggestions_open_ = !suggestions_.empty();
    suggestion_ = 0;
    if (suggestions_.empty() && zone_ == Zone::Suggestions) {
        zone_ = Zone::Letters;
    }
}

void Search::landResults(int generation, const std::vector<Feed::Card> &tiles,
                         bool focus_if_letters) {
    if (generation != search_generation_) {
        return;
    }
    results_ = tiles;
    result_ = 0;
    load_state_ = results_.empty() ? LoadState::Empty : LoadState::Ready;
    if (focus_if_letters && !results_.empty() && zone_ == Zone::Letters) {
        zone_ = Zone::Results;
    }
}

void Search::landFailed(int generation) {
    if (generation != search_generation_) {
        return;
    }
    results_.clear();
    result_ = 0;
    load_state_ = LoadState::Failed;
    if (zone_ == Zone::Results) {
        zone_ = Zone::Letters;
    }
}

const std::vector<Feed::Card> &Search::shown() const {
    return hasNonBlank(text_) ? results_ : offered_;
}

std::string Search::heading(const Words &words) const {
    if (hasNonBlank(text_)) {
        return text_;
    }
    if (!recommended_title_.empty()) {
        return recommended_title_;
    }
    return streams::settings::lookup(words, "search.recommended");
}

std::string Search::emptyMessage(const Words &words) const {
    return fillHole(streams::settings::lookup(words, "search.empty"), "query", trimQuery(text_));
}

LetterKeys Search::letterKeys(const Words &words, bool rtl) const {
    const std::string raw_own = streams::settings::lookup(words, "search.letters");
    std::vector<std::uint32_t> clean_cps;
    for (std::uint32_t cp : decodeUtf8(raw_own)) {
        if (!isWhitespaceOrRlm(cp)) {
            clean_cps.push_back(cp);
        }
    }
    const std::string own = encodeUtf8(clean_cps);
    const bool has_own = !own.empty() && own != EnglishLetters;
    const bool use_english = !has_own || english_;
    const std::string &alphabet = use_english ? std::string(EnglishLetters) : own;

    LetterKeys keys;
    keys.letters = digits_ ? std::string(DigitKeys) : alphabet;
    keys.globe = has_own;
    keys.mirrored = (use_english || digits_) && rtl;
    keys.switch_word = digits_ ? utf8TakeFirstCodePoints(alphabet, 3) : std::string("123");
    return keys;
}

Did Search::press(Word word, const Words &words, bool rtl) {
    target_tab_screen_.clear();
    target_genre_id_.clear();
    chosen_title_key_.clear();

    const LetterKeys keys = letterKeys(words, rtl);
    const std::vector<Feed::Card> &cards = shown();
    const bool show_sugg = showSuggestions();

    switch (zone_) {
        case Zone::Top:
            switch (word) {
                case Word::Left:
                    if (tab_ == Feed::BELL_TAB) {
                        tab_ = tabs_.empty() ? Feed::SEARCH_TAB
                                             : static_cast<int>(tabs_.size()) - 1;
                        return Did::Moved;
                    }
                    if (tab_ == 0) {
                        tab_ = Feed::SEARCH_TAB;
                        return Did::Moved;
                    }
                    if (tab_ > 0) {
                        tab_ -= 1;
                        return Did::Moved;
                    }
                    if (tab_ == Feed::SEARCH_TAB && !who_name_.empty()) {
                        tab_ = Feed::WHO_TAB;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Right:
                    if (tab_ == Feed::WHO_TAB) {
                        tab_ = Feed::SEARCH_TAB;
                        return Did::Moved;
                    }
                    if (tab_ == Feed::SEARCH_TAB) {
                        if (!tabs_.empty()) {
                            tab_ = 0;
                            return Did::Moved;
                        }
                        if (has_bell_) {
                            tab_ = Feed::BELL_TAB;
                            return Did::Moved;
                        }
                        return Did::Nothing;
                    }
                    if (tab_ == Feed::BELL_TAB) {
                        return Did::Nothing;
                    }
                    if (tab_ >= 0 && tab_ + 1 < static_cast<int>(tabs_.size())) {
                        tab_ += 1;
                        return Did::Moved;
                    }
                    if (tab_ >= 0 && tab_ + 1 == static_cast<int>(tabs_.size()) && has_bell_) {
                        tab_ = Feed::BELL_TAB;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Down:
                    zone_ = Zone::Letters;
                    return Did::Moved;
                case Word::Ok:
                    if (tab_ == Feed::WHO_TAB && !who_name_.empty()) {
                        return Did::OpenMenu;
                    }
                    if (tab_ == Feed::BELL_TAB && has_bell_) {
                        return Did::OpenNotifications;
                    }
                    if (tab_ >= 0 && static_cast<std::size_t>(tab_) < tabs_.size()) {
                        target_tab_screen_ = tabs_[static_cast<std::size_t>(tab_)].screen;
                        return Did::GoTab;
                    }
                    return Did::Nothing;
                case Word::Back:
                    tab_ = Feed::SEARCH_TAB;
                    zone_ = Zone::Letters;
                    return Did::Moved;
                case Word::Up:
                default:
                    return Did::Nothing;
            }
            return Did::Nothing;

        case Zone::Letters:
            switch (word) {
                case Word::Ok: {
                    const std::optional<TopKey> top_key = place_.top(keys);
                    if (top_key.has_value() && *top_key == TopKey::Globe) {
                        english_ = !english_;
                        digits_ = false;
                        place_ = LetterPlace{place_.line, clampInt(place_.column, 0, Across - 1)};
                        return Did::Moved;
                    }
                    if (top_key.has_value() && *top_key == TopKey::Digits) {
                        digits_ = !digits_;
                        return Did::Moved;
                    }
                    const std::string next_text = place_.press(text_, keys);
                    if (next_text != text_) {
                        text_ = next_text;
                        has_submitted_ = false;
                        submitted_query_.clear();
                        if (trimQuery(text_).empty()) {
                            results_.clear();
                            result_ = 0;
                            load_state_ = LoadState::Idle;
                        } else {
                            load_state_ = LoadState::Loading;
                        }
                        return Did::TextChanged;
                    }
                    return Did::Nothing;
                }
                case Word::Back:
                    return Did::Went;
                default: {
                    const std::optional<LetterPlace> next = place_.move(word, keys);
                    if (next.has_value()) {
                        place_ = *next;
                        return Did::Moved;
                    }
                    if (word == Word::Up) {
                        zone_ = Zone::Top;
                        return Did::Moved;
                    }
                    if (word == Word::Down && !genres_.empty()) {
                        zone_ = Zone::Genres;
                        return Did::Moved;
                    }
                    if (word == Word::Right && show_sugg &&
                        (place_.line <= 1 || cards.empty())) {
                        suggestion_ =
                            clampInt(suggestion_, 0, static_cast<int>(suggestions_.size()) - 1);
                        zone_ = Zone::Suggestions;
                        return Did::Moved;
                    }
                    if (word == Word::Right && !cards.empty()) {
                        zone_ = Zone::Results;
                        return Did::Moved;
                    }
                    if (word == Word::Right && show_sugg) {
                        suggestion_ =
                            clampInt(suggestion_, 0, static_cast<int>(suggestions_.size()) - 1);
                        zone_ = Zone::Suggestions;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                }
            }

        case Zone::Genres:
            switch (word) {
                case Word::Up:
                    if (genre_ > 0) {
                        genre_ -= 1;
                    } else {
                        zone_ = Zone::Letters;
                    }
                    return Did::Moved;
                case Word::Down:
                    if (genre_ + 1 < static_cast<int>(genres_.size())) {
                        genre_ += 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Right:
                    if (!cards.empty()) {
                        zone_ = Zone::Results;
                        return Did::Moved;
                    }
                    if (show_sugg) {
                        suggestion_ =
                            clampInt(suggestion_, 0, static_cast<int>(suggestions_.size()) - 1);
                        zone_ = Zone::Suggestions;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Ok:
                    if (genre_ >= 0 && static_cast<std::size_t>(genre_) < genres_.size()) {
                        target_genre_id_ = genres_[static_cast<std::size_t>(genre_)].genre;
                        return Did::GoGenre;
                    }
                    return Did::Nothing;
                case Word::Back:
                    return Did::Went;
                case Word::Left:
                default:
                    return Did::Nothing;
            }
            return Did::Nothing;

        case Zone::Suggestions:
            switch (word) {
                case Word::Left:
                    if (suggestion_ > 0) {
                        suggestion_ -= 1;
                    } else {
                        zone_ = Zone::Letters;
                    }
                    return Did::Moved;
                case Word::Right:
                    if (suggestion_ + 1 < static_cast<int>(suggestions_.size())) {
                        suggestion_ += 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Up:
                    zone_ = Zone::Top;
                    return Did::Moved;
                case Word::Down:
                    if (!cards.empty()) {
                        zone_ = Zone::Results;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Ok:
                    if (suggestion_ >= 0 &&
                        static_cast<std::size_t>(suggestion_) < suggestions_.size()) {
                        const std::string chosen =
                            suggestions_[static_cast<std::size_t>(suggestion_)];
                        dismissSuggestions();
                        submitted_query_ = chosen;
                        has_submitted_ = true;
                        text_ = chosen;
                        load_state_ = LoadState::Loading;
                        return Did::SearchNow;
                    }
                    return Did::Nothing;
                case Word::Back:
                    dismissSuggestions();
                    return Did::Moved;
                default:
                    return Did::Nothing;
            }
            return Did::Nothing;

        case Zone::Results: {
            if (word == Word::Ok) {
                if (result_ >= 0 && static_cast<std::size_t>(result_) < cards.size()) {
                    chosen_title_key_ = cards[static_cast<std::size_t>(result_)].key;
                    return Did::OpenTitle;
                }
                return Did::Nothing;
            }
            if (word == Word::Back) {
                zone_ = Zone::Letters;
                return Did::Moved;
            }
            if (word == Word::Left && (result_ % PostersAcross) == 0) {
                zone_ = Zone::Letters;
                return Did::Moved;
            }
            if (word == Word::Up && result_ < PostersAcross) {
                if (show_sugg) {
                    suggestion_ =
                        clampInt(suggestion_, 0, static_cast<int>(suggestions_.size()) - 1);
                    zone_ = Zone::Suggestions;
                } else {
                    zone_ = Zone::Top;
                }
                return Did::Moved;
            }
            const int last = static_cast<int>(cards.size()) - 1;
            const int moved = gridMove(result_, word, last);
            if (moved != result_) {
                result_ = moved;
                return Did::Moved;
            }
            return Did::Nothing;
        }
    }
    return Did::Nothing;
}

std::string Search::saying(const Words &words, bool rtl) const {
    const LetterKeys keys = letterKeys(words, rtl);
    const std::vector<Feed::Card> &cards = shown();
    switch (zone_) {
        case Zone::Top:
            if (tab_ == Feed::SEARCH_TAB) {
                return streams::settings::lookup(words, "nav.search");
            }
            if (tab_ == Feed::WHO_TAB) {
                return who_name_;
            }
            if (tab_ == Feed::BELL_TAB) {
                if (unread_ > 0) {
                    return fillHole(streams::settings::lookup(words, "say.notifications_unread"),
                                    "n", std::to_string(unread_));
                }
                return streams::settings::lookup(words, "notifications.title");
            }
            if (tab_ >= 0 && static_cast<std::size_t>(tab_) < tabs_.size()) {
                return tabs_[static_cast<std::size_t>(tab_)].label;
            }
            return std::string();

        case Zone::Letters: {
            const std::optional<TopKey> top_key = place_.top(keys);
            if (top_key.has_value()) {
                switch (*top_key) {
                    case TopKey::Space: return streams::settings::lookup(words, "say.space");
                    case TopKey::Delete: return streams::settings::lookup(words, "say.delete");
                    case TopKey::Globe: return streams::settings::lookup(words, "say.letters");
                    case TopKey::Digits: return keys.switch_word;
                }
            }
            const std::optional<std::uint32_t> cp = keys.at(place_.line, place_.column);
            if (!cp.has_value()) {
                return std::string();
            }
            return encodeUtf8({*cp});
        }

        case Zone::Genres:
            if (genre_ >= 0 && static_cast<std::size_t>(genre_) < genres_.size()) {
                return genres_[static_cast<std::size_t>(genre_)].label;
            }
            return std::string();

        case Zone::Suggestions:
            if (suggestion_ >= 0 &&
                static_cast<std::size_t>(suggestion_) < suggestions_.size()) {
                return suggestions_[static_cast<std::size_t>(suggestion_)];
            }
            return std::string();

        case Zone::Results:
            if (result_ >= 0 && static_cast<std::size_t>(result_) < cards.size()) {
                return cards[static_cast<std::size_t>(result_)].name;
            }
            return std::string();
    }
    return std::string();
}

} // namespace streams::search
