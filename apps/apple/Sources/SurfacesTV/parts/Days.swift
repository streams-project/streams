import Foundation

/// Calendar day and moment formatting, the same rule as Android TV's `parts/Days.kt`:
///
/// - Something still to come (coming soon, Remind Me): day and full month with no year
///   ("14 January"), adding the year only when the date is strictly more than 11 months away.
/// - Everything else (notifications, devices, viewing history): day, full month, and year
///   ("29 December 2026").
/// - Plain `en` uses `en_GB` (day before month). Other languages keep their own order and digits.
/// - A day that cannot be read is drawn as nothing, never as the wire's `2026-12-29`.
private func gregorianUTC() -> Calendar {
    var cal = Calendar(identifier: .gregorian)
    cal.timeZone = TimeZone(identifier: "UTC")!
    return cal
}

private func parseDay(_ raw: String) -> Date? {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    let parts = trimmed.split(separator: "-", omittingEmptySubsequences: false)
    guard parts.count == 3,
          parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
          let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2])
    else { return nil }
    let cal = gregorianUTC()
    var comps = DateComponents()
    comps.calendar = cal
    comps.timeZone = cal.timeZone
    comps.year = year
    comps.month = month
    comps.day = day
    guard comps.isValidDate(in: cal) else { return nil }
    return cal.date(from: comps)
}

private func dateLocale(language: String, digits: String) -> Locale {
    let base = (language.isEmpty || language == "en") ? "en_GB" : language
    let nums = digits.isEmpty ? "latn" : digits
    return Locale(identifier: "\(base)@numbers=\(nums)")
}

private func formatDate(
    _ date: Date,
    template: String,
    language: String,
    digits: String,
    timeZone: TimeZone
) -> String {
    var cal = Calendar(identifier: .gregorian)
    cal.timeZone = timeZone
    let formatter = DateFormatter()
    formatter.calendar = cal
    formatter.timeZone = timeZone
    formatter.locale = dateLocale(language: language, digits: digits)
    formatter.setLocalizedDateFormatFromTemplate(template)
    return formatter.string(from: date)
}

/// Full calendar day: "29 December 2026" in English, or nothing when `raw` is not a valid day.
public func dayWords(
    _ raw: String,
    language: String = Speaking.code,
    digits: String = Speaking.digits
) -> String {
    guard let date = parseDay(raw) else { return "" }
    return formatDate(
        date,
        template: "dMMMMy",
        language: language,
        digits: digits,
        timeZone: TimeZone(identifier: "UTC")!
    )
}

/// A day still to come (coming soon, Remind Me): "14 January" unless more than 11 months away.
public func comingDayWords(
    _ raw: String,
    language: String = Speaking.code,
    digits: String = Speaking.digits,
    today: Date = Date(),
    todayTimeZone: TimeZone = .current
) -> String {
    guard let target = parseDay(raw) else { return "" }
    var localCal = Calendar(identifier: .gregorian)
    localCal.timeZone = todayTimeZone
    let nowParts = localCal.dateComponents([.year, .month, .day], from: today)
    let utc = gregorianUTC()
    let todayUTC = utc.date(from: DateComponents(year: nowParts.year, month: nowParts.month, day: nowParts.day)) ?? today
    let limit = utc.date(byAdding: .month, value: 11, to: todayUTC) ?? todayUTC
    let template = target > limit ? "dMMMMy" : "dMMMM"
    return formatDate(
        target,
        template: template,
        language: language,
        digits: digits,
        timeZone: TimeZone(identifier: "UTC")!
    )
}

/// An epoch millisecond timestamp as day, full month, and year ("29 December 2026"), or nothing if <= 0.
public func momentWords(
    _ ms: Int,
    language: String = Speaking.code,
    digits: String = Speaking.digits,
    timeZone: TimeZone = .current
) -> String {
    guard ms > 0 else { return "" }
    let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
    return formatDate(
        date,
        template: "dMMMMy",
        language: language,
        digits: digits,
        timeZone: timeZone
    )
}
