// Calendar day and moment formatting for the remote surface, the same rule as Android TV's
// `parts/Days.kt`, Apple TV's `parts/Days.swift`, and Roku's `days.ts`:
//
// - Something still to come (coming soon, Remind Me): day and full month, no year ("14 January").
//   Add the year only when it is strictly more than 11 months away.
// - Everything else (notifications, devices, viewing history): day, full month, and year
//   ("29 December 2026").
// - Plain `en` writes British order (day before month). Other languages keep their own order and
//   their own digits.
// - A day that cannot be read is drawn as nothing, never as `2026-12-29`.
#ifndef STREAMS_XBOX_DAYS_H
#define STREAMS_XBOX_DAYS_H

#include <cstdint>
#include <string>
#include <string_view>

namespace streams::days {

// Parses a strict Gregorian `YYYY-MM-DD` calendar day. Returns false for any malformed or
// out-of-range date (such as `2026-13-45` or `2026-02-29`).
bool parseDay(std::string_view raw, int &year, int &month, int &day);

// Full calendar day: "29 December 2026" in English, or empty when unreadable.
std::string dayWords(std::string_view raw, std::string_view language = "en",
                     std::string_view digits = "");

// Coming-soon calendar day: "14 January" unless strictly more than 11 months after `today`
// (`YYYY-MM-DD`; empty uses the current local calendar day). Empty when unreadable.
std::string comingDayWords(std::string_view raw, std::string_view language = "en",
                           std::string_view digits = "", std::string_view today = "");

// Epoch milliseconds as day, full month, and year ("29 December 2026"), or empty when `ms <= 0`.
std::string momentWords(std::int64_t ms, bool utc = false, std::string_view language = "en",
                        std::string_view digits = "");

} // namespace streams::days

#endif // STREAMS_XBOX_DAYS_H
