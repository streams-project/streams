import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacNotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    private let seeded: Bool

    @State private var items: [NoticeItem] = []
    @State private var cursor: String?
    @State private var loading = false
    @State private var failed = false
    @State private var failedStatus: Int?
    @State private var focusPage = UUID()
    @FocusState private var focusedNotice: String?
    @Environment(\.macTitleFocus) private var titleFocus

    init(shell: Shell, seen: Seen, seedItems: [NoticeItem]? = nil) {
        self.shell = shell
        self.seen = seen
        seeded = seedItems != nil
        if let seedItems { _items = State(initialValue: seedItems) }
    }

    var body: some SwiftUI.View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 16) {
                    Button { shell.back() } label: {
                        Icon("icon_back", 20, tint: .white)
                            .flipsForRightToLeftLayoutDirection(true)
                            .frame(width: 40, height: 40)
                            .background(Raised, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "common.back", "Back"))
                    Text(macFallbackWord(seen, "notifications.title", "Notifications"))
                        .brand(24, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)
                }
                .frame(height: 40)
                .padding(.bottom, 28)

                LazyVStack(spacing: 1) {
                    ForEach(items, id: \.id) { item in
                        noticeRow(item)
                    }
                }

                if loading {
                    message(macFallbackWord(seen, "say.loading", "Loading"))
                } else if failed {
                    VStack(spacing: 12) {
                        let key = macNoticeErrorKey(status: failedStatus, offline: seen.offline)
                        Text(macFallbackWord(seen, key, "Unable to load notifications."))
                            .brand(16, 400)
                            .foregroundStyle(Muted)
                            .multilineTextAlignment(.center)
                        feedButton("problem.retry", "Try Again") { Task { await readPage(cursor) } }
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 32)
                } else if items.isEmpty {
                    message(macFallbackWord(seen, "notifications.empty", "No notifications yet."))
                } else if let cursor {
                    feedButton("common.next", "Next") { Task { await readPage(cursor) } }
                        .frame(maxWidth: .infinity)
                        .padding(.top, 24)
                }
            }
            .frame(maxWidth: 880)
            .padding(.horizontal, 36)
            .padding(.top, 28)
            .padding(.bottom, 64)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.never)
        .scrollContentBackground(.hidden)
        .onChange(of: titleFocus?.returning) { _, target in
            if let target, target.page == focusPage { focusedNotice = target.control }
        }
        .task(id: seen.active) {
            guard !seeded else { return }
            items = []
            cursor = nil
            failed = false
            failedStatus = nil
            loading = false
            if seen.active != nil { await readPage(nil) }
        }
    }

    private func message(_ words: String) -> some SwiftUI.View {
        Text(words)
            .line(16, 400, high: 20)
            .foregroundStyle(Muted)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 32)
    }

    private func feedButton(_ key: String, _ fallback: String, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Text(macFallbackWord(seen, key, fallback))
                .brand(15, 500)
                .foregroundStyle(.white)
                .frame(minWidth: 180, minHeight: 42)
                .background(Raised, in: MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .saysItsWords()
    }

    private func noticeRow(_ item: NoticeItem) -> some SwiftUI.View {
        Button {
            markRead(item)
            titleFocus?.opened(item.tile.title, on: focusPage, control: item.id)
            shell.go(macTitleAddress(item.tile.title))
        } label: {
            HStack(spacing: 0) {
                Circle()
                    .fill(item.unread ? Accent : Color.clear)
                    .frame(width: 8, height: 8)
                    .frame(width: 34)
                ZStack {
                    Raised
                    if wide(item.tile.images) != nil {
                        Art(shell.pictures, images: item.tile.images, box: CGSize(width: 136, height: 76.5), fit: macPosterOnly(item.tile) != nil)
                    }
                }
                .frame(width: 136, height: 76.5)
                .clipShape(MacRounded(Corner.card))
                VStack(alignment: .leading, spacing: 0) {
                    if let label = labelFor(item.kind) {
                        Text(label).line(13, 500, high: 20)
                            .foregroundStyle(item.kind == .newArrival || item.kind == .reminderLive ? Accent : Muted)
                    }
                    Text(item.tile.name).line(17, item.unread ? 600 : 500, high: 24)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    let day = macFormatDay(item.date.rawValue, language: seen.language)
                    if !day.isEmpty {
                        Text(day).line(13, 400, high: 20)
                            .foregroundStyle(Muted)
                    }
                }
                .padding(.leading, 20)
                .padding(.trailing, 20)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(height: 107)
            .background(Plate, in: MacRounded(Corner.card))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focused($focusedNotice, equals: item.id)
        .saysItsWords()
        .accessibilityValue(item.unread ? macFallbackWord(seen, "say.unread", "Unread") : "")
    }

    private func labelFor(_ kind: NoticeKind) -> String? {
        switch kind {
        case .newArrival: return macFallbackWord(seen, "notification.new_arrival", "New Arrival")
        case .coming: return macFallbackWord(seen, "notification.coming", "Coming Soon")
        case .reminderLive: return macFallbackWord(seen, "notification.reminder_live", "Reminder")
        case .newSeason: return macFallbackWord(seen, "notification.new_season", "New Season")
        case .newEpisode: return macFallbackWord(seen, "notification.new_episode", "New Episode")
        default: return nil
        }
    }

    private func markRead(_ item: NoticeItem) {
        guard item.unread else { return }
        if let end = items.firstIndex(where: { $0.id == item.id }) {
            for index in 0...end { items[index].unread = false }
        }
        let body = (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()
        shell.send("POST", "/v1/notifications/read", body) { _, _ in
            shell.refreshNotifications()
        }
    }

    private func readPage(_ after: String?) async {
        guard !loading else { return }
        loading = true
        failed = false
        failedStatus = nil
        var path = "/v1/notifications"
        if let after {
            var address = URLComponents()
            address.path = path
            address.queryItems = [URLQueryItem(name: "cursor", value: after)]
            path = address.string ?? path
        }
        let (status, raw) = await shell.askStatus(path)
        guard !Task.isCancelled else { return }
        defer { loading = false }
        guard (200...299).contains(status), let feed = try? Notifications(serializedBytes: raw) else {
            failed = true
            failedStatus = status
            return
        }
        if after != nil {
            var ids = Set(items.map(\.id))
            items.append(contentsOf: feed.items.filter { ids.insert($0.id).inserted })
        } else {
            items = feed.items
        }
        cursor = feed.hasMore_p && feed.hasCursor && !feed.cursor.isEmpty && feed.cursor != after ? feed.cursor : nil
    }
}

/// Error copy key for notifications load failures: transport status 0 (dropped connection) uses the
/// same offline message as Web and Desktop even before `seen.offline` updates.
func macNoticeErrorKey(status: Int?, offline: Bool) -> String {
    (status == 0 || offline) ? "problem.offline.help" : "problem-failed"
}

/// Locale for calendar dates: bare `en` (or empty) formats the British way (`en-GB`).
func macDateLocale(_ language: String) -> Locale {
    let trimmed = language.trimmingCharacters(in: .whitespacesAndNewlines)
    let id = trimmed.isEmpty || trimmed.lowercased() == "en" ? "en-GB" : trimmed
    return Locale(identifier: id)
}

private func macParseIsoDay(_ raw: String) -> (year: Int, month: Int, day: Int, date: Date, calendar: Calendar)? {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    let parts = trimmed.split(separator: "-", omittingEmptySubsequences: false)
    guard parts.count == 3,
          parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
          let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]),
          (1...12).contains(month), (1...31).contains(day) else {
        return nil
    }
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC")!
    let components = DateComponents(calendar: calendar, timeZone: calendar.timeZone, year: year, month: month, day: day)
    guard components.isValidDate, let date = calendar.date(from: components) else {
        return nil
    }
    return (year, month, day, date, calendar)
}

/// Format an ISO calendar day (`YYYY-MM-DD`) as `"29 December 2026"` (`en-GB` for `en`, full month)
/// in the viewer's language and digits. Returns `""` when the day cannot be read.
func macFormatDay(_ raw: String, language: String) -> String {
    guard let parsed = macParseIsoDay(raw) else { return "" }
    let formatter = DateFormatter()
    formatter.calendar = parsed.calendar
    formatter.timeZone = parsed.calendar.timeZone
    formatter.locale = macDateLocale(language)
    formatter.setLocalizedDateFormatFromTemplate("dMMMMyyyy")
    return number(formatter.string(from: parsed.date))
}

/// Format an upcoming release day (`YYYY-MM-DD`) as `"14 January"`, adding the year only when it
/// is more than 11 months after `today`. Returns `""` when the day cannot be read.
func macComingDay(_ raw: String, language: String, today: Date = Date()) -> String {
    guard let parsed = macParseIsoDay(raw) else { return "" }
    let now = parsed.calendar.dateComponents([.year, .month, .day], from: today)
    let ny = now.year ?? 1970, nm = now.month ?? 1, nd = now.day ?? 1
    let totalMonths = ny * 12 + (nm - 1) + 11
    let ly = totalMonths >= 0 ? totalMonths / 12 : (totalMonths - 11) / 12
    let lm = ((totalMonths % 12) + 12) % 12 + 1
    let maxLimitDay = parsed.calendar.range(
        of: .day,
        in: .month,
        for: parsed.calendar.date(from: DateComponents(year: ly, month: lm, day: 1))!
    )?.count ?? 28
    let ld = min(nd, maxLimitDay)
    let includeYear = (parsed.year, parsed.month, parsed.day) > (ly, lm, ld)

    let formatter = DateFormatter()
    formatter.calendar = parsed.calendar
    formatter.timeZone = parsed.calendar.timeZone
    formatter.locale = macDateLocale(language)
    formatter.setLocalizedDateFormatFromTemplate(includeYear ? "dMMMMyyyy" : "dMMMM")
    return number(formatter.string(from: parsed.date))
}

