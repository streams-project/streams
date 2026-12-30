// Calendar day and moment formatting across languages, digits, and the 11-month coming-soon rule.
#include <cstdio>
#include <string>

#include "days.h"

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

bool hasAsciiDigit(const std::string &s) {
    for (char c : s) {
        if (c >= '0' && c <= '9') {
            return true;
        }
    }
    return false;
}

} // namespace

int main() {
    ok(streams::days::dayWords("2026-12-29") == "29 December 2026",
       "English writes day before full month and year");
    ok(streams::days::dayWords("2026-01-05", "en", "latn") == "5 January 2026",
       "single-digit day has no leading zero");

    const std::string ar = streams::days::dayWords("2026-12-29", "ar", "arab");
    ok(ar == "٢٩ ديسمبر ٢٠٢٦" && !hasAsciiDigit(ar),
       "Arabic uses Arabic month and Arabic-Indic digits");
    ok(streams::days::dayWords("2026-12-29", "ja", "latn") == "2026年12月29日",
       "Japanese uses year-month-day order");
    ok(streams::days::dayWords("2026-12-29", "de", "latn") == "29. Dezember 2026",
       "German keeps ordinal dot and full month");
    ok(streams::days::dayWords("2026-12-29", "es", "latn") == "29 de diciembre de 2026",
       "Spanish keeps 'de' joiners");
    ok(streams::days::dayWords("2026-12-29", "fa", "arabext") == "۲۹ دسامبر ۲۰۲۶",
       "Persian uses extended Arabic-Indic digits");

    ok(streams::days::comingDayWords("2027-01-14", "en", "latn", "2026-12-29") == "14 January",
       "coming soon omits the year within 11 months");
    ok(streams::days::comingDayWords("2027-11-29", "en", "latn", "2026-12-29") == "29 November",
       "exactly 11 months away still omits the year");
    ok(streams::days::comingDayWords("2027-11-30", "en", "latn", "2026-12-29") ==
           "30 November 2027",
       "more than 11 months away adds the year");
    ok(streams::days::comingDayWords("2028-01-14", "en", "latn", "2026-12-29") ==
           "14 January 2028",
       "over a year away adds the year");

    ok(streams::days::comingDayWords("2027-01-14", "ar", "arab", "2026-12-29") == "١٤ يناير",
       "Arabic coming soon omits year with Arabic-Indic digits");
    ok(streams::days::comingDayWords("2027-01-14", "ja", "latn", "2026-12-29") == "1月14日",
       "Japanese coming soon keeps month-day order");
    ok(streams::days::comingDayWords("2027-01-14", "es", "latn", "2026-12-29") == "14 de enero",
       "Spanish coming soon keeps 'de' before month");
    ok(streams::days::comingDayWords("2027-01-14", "ru", "latn", "2026-12-29") == "14 января",
       "Russian coming soon uses genitive month without year");

    ok(streams::days::dayWords("2026-13-45").empty() &&
           streams::days::dayWords("2026-02-29").empty() &&
           streams::days::dayWords("").empty() &&
           streams::days::comingDayWords("bad-date").empty(),
       "unreadable or impossible days draw as nothing, never raw");
    ok(streams::days::dayWords("2024-02-29") == "29 February 2024",
       "leap day parses cleanly");

    ok(streams::days::momentWords(0, true).empty() &&
           streams::days::momentWords(-1, true).empty(),
       "zero or negative epoch ms formats empty");
    ok(streams::days::momentWords(1793836800000LL, true, "en", "latn") == "5 November 2026",
       "epoch ms formats as day, full month, and year");
    ok(streams::days::momentWords(1798000000000LL, true, "en", "latn") == "23 December 2026",
       "December epoch ms formats as British full date");

    std::printf("\n%d of %d held\n", checks - failures, checks);
    return failures == 0 ? 0 : 1;
}
