#include "days.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <ctime>

namespace streams::days {
namespace {

bool isLeap(int year) { return (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0); }

int daysInMonth(int year, int month) {
    static constexpr int kDays[12] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    if (month < 1 || month > 12) {
        return 0;
    }
    return month == 2 && isLeap(year) ? 29 : kDays[month - 1];
}

std::string_view trimView(std::string_view s) {
    while (!s.empty() && std::isspace(static_cast<unsigned char>(s.front()))) {
        s.remove_prefix(1);
    }
    while (!s.empty() && std::isspace(static_cast<unsigned char>(s.back()))) {
        s.remove_suffix(1);
    }
    return s;
}

bool readDigits(std::string_view s, int &out) {
    if (s.empty()) {
        return false;
    }
    int value = 0;
    for (char c : s) {
        if (c < '0' || c > '9') {
            return false;
        }
        value = value * 10 + (c - '0');
    }
    out = value;
    return true;
}

std::string baseLanguage(std::string_view language) {
    std::string out;
    for (char c : trimView(language)) {
        if (c == '-' || c == '_') {
            break;
        }
        out.push_back(static_cast<char>(std::tolower(static_cast<unsigned char>(c))));
    }
    return out.empty() ? std::string("en") : out;
}

enum class DigitSet : std::uint8_t { Latn, Arab, ArabExt };

DigitSet resolveDigits(const std::string &lang, std::string_view digits) {
    if (digits == "arab") {
        return DigitSet::Arab;
    }
    if (digits == "arabext") {
        return DigitSet::ArabExt;
    }
    if (digits == "latn") {
        return DigitSet::Latn;
    }
    if (lang == "ar") {
        return DigitSet::Arab;
    }
    if (lang == "fa") {
        return DigitSet::ArabExt;
    }
    return DigitSet::Latn;
}

std::string localizeDigits(const std::string &text, DigitSet set) {
    if (set == DigitSet::Latn) {
        return text;
    }
    std::string out;
    out.reserve(text.size() * 2);
    for (char c : text) {
        if (c >= '0' && c <= '9') {
            const int d = c - '0';
            if (set == DigitSet::Arab) {
                // U+0660..U+0669 -> UTF-8 D9 A0..A9
                out.push_back(static_cast<char>(0xD9));
                out.push_back(static_cast<char>(0xA0 + d));
            } else {
                // U+06F0..U+06F9 -> UTF-8 DB B0..B9
                out.push_back(static_cast<char>(0xDB));
                out.push_back(static_cast<char>(0xB0 + d));
            }
        } else {
            out.push_back(c);
        }
    }
    return out;
}

struct Months {
    const char *names[12];
};

const Months &monthsFor(const std::string &lang) {
    static constexpr Months kEn = {{"January", "February", "March", "April", "May", "June",
                                    "July", "August", "September", "October", "November",
                                    "December"}};
    static constexpr Months kAr = {{"يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو",
                                    "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"}};
    static constexpr Months kDe = {{"Januar", "Februar", "März", "April", "Mai", "Juni",
                                    "Juli", "August", "September", "Oktober", "November",
                                    "Dezember"}};
    static constexpr Months kEs = {{"enero", "febrero", "marzo", "abril", "mayo", "junio",
                                    "julio", "agosto", "septiembre", "octubre", "noviembre",
                                    "diciembre"}};
    static constexpr Months kFa = {{"ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن",
                                    "ژوئیه", "اوت", "سپتامبر", "اکتبر", "نوامبر", "دسامبر"}};
    static constexpr Months kFr = {{"janvier", "février", "mars", "avril", "mai", "juin",
                                    "juillet", "août", "septembre", "octobre", "novembre",
                                    "décembre"}};
    static constexpr Months kHe = {{"ינואר", "פברואר", "מרץ", "אפריל", "מאי", "יוני",
                                    "יולי", "אוגוסט", "ספטמבר", "אוקטובר", "נובמבר", "דצמבר"}};
    static constexpr Months kHi = {{"जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून",
                                    "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर"}};
    static constexpr Months kIt = {{"gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno",
                                    "luglio", "agosto", "settembre", "ottobre", "novembre",
                                    "dicembre"}};
    static constexpr Months kNl = {{"januari", "februari", "maart", "april", "mei", "juni",
                                    "juli", "augustus", "september", "oktober", "november",
                                    "december"}};
    static constexpr Months kPl = {{"stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca",
                                    "lipca", "sierpnia", "września", "października", "listopada",
                                    "grudnia"}};
    static constexpr Months kPt = {{"janeiro", "fevereiro", "março", "abril", "maio", "junho",
                                    "julho", "agosto", "setembro", "outubro", "novembro",
                                    "dezembro"}};
    static constexpr Months kRu = {{"января", "февраля", "марта", "апреля", "мая", "июня",
                                    "июля", "августа", "сентября", "октября", "ноября", "декабря"}};
    static constexpr Months kSv = {{"januari", "februari", "mars", "april", "maj", "juni",
                                    "juli", "augusti", "september", "oktober", "november",
                                    "december"}};
    static constexpr Months kTr = {{"Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran",
                                    "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"}};

    if (lang == "ar") return kAr;
    if (lang == "de") return kDe;
    if (lang == "es") return kEs;
    if (lang == "fa") return kFa;
    if (lang == "fr") return kFr;
    if (lang == "he" || lang == "iw") return kHe;
    if (lang == "hi") return kHi;
    if (lang == "it") return kIt;
    if (lang == "nl") return kNl;
    if (lang == "pl") return kPl;
    if (lang == "pt") return kPt;
    if (lang == "ru") return kRu;
    if (lang == "sv") return kSv;
    if (lang == "tr") return kTr;
    return kEn;
}

std::string formatParts(int year, int month, int day, const std::string &lang, DigitSet digits,
                        bool with_year) {
    const std::string y = std::to_string(year);
    const std::string m = std::to_string(month);
    const std::string d = std::to_string(day);
    std::string raw;

    if (lang == "ja" || lang == "zh") {
        raw = with_year ? (y + "年" + m + "月" + d + "日") : (m + "月" + d + "日");
    } else if (lang == "ko") {
        raw = with_year ? (y + "년 " + m + "월 " + d + "일") : (m + "월 " + d + "일");
    } else {
        const std::string month_name = monthsFor(lang).names[month - 1];
        if (lang == "de") {
            raw = with_year ? (d + ". " + month_name + " " + y) : (d + ". " + month_name);
        } else if (lang == "es" || lang == "pt") {
            raw = with_year ? (d + " de " + month_name + " de " + y) : (d + " de " + month_name);
        } else if (lang == "he" || lang == "iw") {
            raw = with_year ? (d + " ב" + month_name + " " + y) : (d + " ב" + month_name);
        } else if (lang == "ru") {
            raw = with_year ? (d + " " + month_name + " " + y + " г.") : (d + " " + month_name);
        } else {
            raw = with_year ? (d + " " + month_name + " " + y) : (d + " " + month_name);
        }
    }
    return localizeDigits(raw, digits);
}

bool moreThan11MonthsAway(int y, int m, int d, int ty, int tm, int td) {
    const int zero_month = (tm - 1) + 11;
    const int lim_y = ty + zero_month / 12;
    const int lim_m = (zero_month % 12) + 1;
    const int lim_d = std::min(td, daysInMonth(lim_y, lim_m));
    if (y != lim_y) return y > lim_y;
    if (m != lim_m) return m > lim_m;
    return d > lim_d;
}

bool currentLocalDay(int &year, int &month, int &day) {
    const std::time_t now = std::time(nullptr);
    const std::tm *local = std::localtime(&now);
    if (local == nullptr) {
        return false;
    }
    year = local->tm_year + 1900;
    month = local->tm_mon + 1;
    day = local->tm_mday;
    return true;
}

} // namespace

bool parseDay(std::string_view raw, int &year, int &month, int &day) {
    const std::string_view s = trimView(raw);
    if (s.size() != 10 || s[4] != '-' || s[7] != '-') {
        return false;
    }
    int y = 0;
    int m = 0;
    int d = 0;
    if (!readDigits(s.substr(0, 4), y) || !readDigits(s.substr(5, 2), m) ||
        !readDigits(s.substr(8, 2), d)) {
        return false;
    }
    if (m < 1 || m > 12 || d < 1 || d > daysInMonth(y, m)) {
        return false;
    }
    year = y;
    month = m;
    day = d;
    return true;
}

std::string dayWords(std::string_view raw, std::string_view language, std::string_view digits) {
    int y = 0;
    int m = 0;
    int d = 0;
    if (!parseDay(raw, y, m, d)) {
        return std::string();
    }
    const std::string lang = baseLanguage(language);
    return formatParts(y, m, d, lang, resolveDigits(lang, digits), true);
}

std::string comingDayWords(std::string_view raw, std::string_view language, std::string_view digits,
                           std::string_view today) {
    int y = 0;
    int m = 0;
    int d = 0;
    if (!parseDay(raw, y, m, d)) {
        return std::string();
    }
    int ty = 0;
    int tm = 0;
    int td = 0;
    const bool have_today = today.empty() ? currentLocalDay(ty, tm, td) : parseDay(today, ty, tm, td);
    const bool with_year = have_today && moreThan11MonthsAway(y, m, d, ty, tm, td);
    const std::string lang = baseLanguage(language);
    return formatParts(y, m, d, lang, resolveDigits(lang, digits), with_year);
}

std::string momentWords(std::int64_t ms, bool utc, std::string_view language,
                        std::string_view digits) {
    if (ms <= 0) {
        return std::string();
    }
    const std::time_t seconds = static_cast<std::time_t>(ms / 1000);
    const std::tm *converted = utc ? std::gmtime(&seconds) : std::localtime(&seconds);
    if (converted == nullptr) {
        return std::string();
    }
    const int y = converted->tm_year + 1900;
    const int m = converted->tm_mon + 1;
    const int d = converted->tm_mday;
    if (m < 1 || m > 12 || d < 1 || d > 31) {
        return std::string();
    }
    const std::string lang = baseLanguage(language);
    return formatParts(y, m, d, lang, resolveDigits(lang, digits), true);
}

} // namespace streams::days
