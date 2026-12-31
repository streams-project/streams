import Foundation
import SurfacesShared

// Every date is written in full, "29 December 2026". A coming day drops its year while there is
// only one day it can mean: eleven months from today and nearer.

private let utc = TimeZone(identifier: "UTC")!

private func calendar(_ zone: TimeZone) -> Calendar {
    var made = Calendar(identifier: .gregorian)
    made.timeZone = zone
    return made
}

private func written(_ date: Date, _ template: String, _ zone: TimeZone) -> String {
    let code = Speaking.code.isEmpty || Speaking.code == "en" ? "en_GB" : Speaking.code
    let formatter = DateFormatter()
    formatter.calendar = calendar(zone)
    formatter.timeZone = zone
    formatter.locale = Locale(identifier: "\(code)@numbers=\(Speaking.digits.isEmpty ? "latn" : Speaking.digits)")
    formatter.setLocalizedDateFormatFromTemplate(template)
    return formatter.string(from: date)
}

/// A contract day, "2026-12-29", or nil for anything that is not a day.
private func dayOf(_ raw: String) -> Date? {
    let parts = raw.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: "-", omittingEmptySubsequences: false)
    guard parts.map(\.count) == [4, 2, 2] else { return nil }
    let numbers = parts.compactMap { Int($0) }
    guard numbers.count == 3 else { return nil }
    let days = calendar(utc)
    let made = DateComponents(calendar: days, timeZone: utc, year: numbers[0], month: numbers[1], day: numbers[2])
    return made.isValidDate(in: days) ? days.date(from: made) : nil
}

func dayWords(_ raw: String) -> String {
    dayOf(raw).map { written($0, "dMMMMy", utc) } ?? ""
}

func comingDayWords(_ raw: String, today: Date = Date(), here: TimeZone = .current) -> String {
    guard let target = dayOf(raw) else { return "" }
    let now = calendar(here).dateComponents([.year, .month, .day], from: today)
    let start = calendar(utc).date(from: DateComponents(year: now.year, month: now.month, day: now.day)) ?? today
    let limit = calendar(utc).date(byAdding: .month, value: 11, to: start) ?? start
    return written(target, target > limit ? "dMMMMy" : "dMMMM", utc)
}

func momentWords(_ ms: Int64, here: TimeZone = .current) -> String {
    ms > 0 ? written(Date(timeIntervalSince1970: Double(ms) / 1000), "dMMMMy", here) : ""
}
