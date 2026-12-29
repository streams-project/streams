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
                        Text(macFallbackWord(seen, seen.offline ? "problem.offline.help" : "problem-failed", "Unable to load notifications."))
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
        .task(id: seen.active) {
            guard !seeded else { return }
            items = []
            cursor = nil
            failed = false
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
            shell.go(macTitleAddress(item.tile.title))
        } label: {
            HStack(spacing: 0) {
                Circle()
                    .fill(item.unread ? Accent : Color.clear)
                    .frame(width: 8, height: 8)
                    .frame(width: 34)
                ZStack {
                    Raised
                    if let url = wide(item.tile.images) ?? tall(item.tile.images) {
                        Art(shell.pictures, url, box: CGSize(width: 136, height: 76.5))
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
                    Text(macFormatDay(item.date.rawValue, language: seen.language)).line(13, 400, high: 20)
                        .foregroundStyle(Muted)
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
        var path = "/v1/notifications"
        if let after {
            var address = URLComponents()
            address.path = path
            address.queryItems = [URLQueryItem(name: "cursor", value: after)]
            path = address.string ?? path
        }
        let raw = await shell.read(path)
        guard !Task.isCancelled else { return }
        defer { loading = false }
        guard let raw, let feed = try? Notifications(serializedBytes: raw) else {
            failed = true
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

/// Format an ISO calendar day (`YYYY-MM-DD`) in the viewer's language and digits, matching Web
/// (`toLocaleDateString` UTC) and Desktop (`dayWords`). Falls back to `number(raw)` if invalid.
func macFormatDay(_ raw: String, language: String) -> String {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    let parts = trimmed.split(separator: "-", omittingEmptySubsequences: false)
    guard parts.count == 3,
          parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
          let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]),
          (1...12).contains(month), (1...31).contains(day) else {
        return number(trimmed)
    }
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC")!
    let components = DateComponents(calendar: calendar, timeZone: calendar.timeZone, year: year, month: month, day: day)
    guard components.isValidDate, let date = calendar.date(from: components) else {
        return number(trimmed)
    }
    let formatter = DateFormatter()
    formatter.calendar = calendar
    formatter.timeZone = calendar.timeZone
    formatter.locale = Locale(identifier: language.isEmpty ? "en" : language)
    formatter.setLocalizedDateFormatFromTemplate("dMMMyyyy")
    return number(formatter.string(from: date))
}

