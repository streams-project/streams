import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacNotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var items: [NoticeItem] = []
    @State private var cursor: String?
    @State private var hasMore = false
    @State private var loading = true
    @State private var failed = false

    init(shell: Shell, seen: Seen, seedItems: [NoticeItem]? = nil) {
        self.shell = shell
        self.seen = seen
        if let seedItems {
            _items = State(initialValue: seedItems)
            _loading = State(initialValue: false)
        }
    }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 20) {
            Text(macFallbackWord(seen, "notifications.title", "Notifications"))
                .brand(24, 800)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            if loading && items.isEmpty {
                ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160)
            } else if failed && items.isEmpty {
                VStack(spacing: 12) {
                    Text(macFallbackWord(seen, "problem.offline.help", "Unable to load notifications.")).brand(15, 500).foregroundStyle(Muted)
                    Button { Task { await load() } } label: {
                        Text(macFallbackWord(seen, "problem.retry", "Try again"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 18)
                            .frame(height: 36)
                            .background(Color.white, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                }
                .frame(maxWidth: .infinity, minHeight: 160)
            } else if items.isEmpty {
                VStack(spacing: 14) {
                    Icon("icon_bell", 40, tint: Muted.opacity(0.6))
                    Text(macFallbackWord(seen, "notifications.empty", "You're all caught up."))
                        .brand(15, 500)
                        .foregroundStyle(Muted)
                }
                .frame(maxWidth: .infinity, minHeight: 180)
            } else {
                ScrollView {
                    VStack(spacing: 10) {
                        ForEach(items, id: \.id) { item in
                            Button {
                                markRead(item)
                                shell.go(macTitleAddress(item.tile.title))
                            } label: {
                                HStack(spacing: 14) {
                                    Circle()
                                        .fill(item.unread ? Accent : Color.clear)
                                        .frame(width: 8, height: 8)
                                    ZStack {
                                        RoundedRectangle(cornerRadius: Corner.card)
                                            .fill(Raised)
                                        if let url = wide(item.tile.images) ?? tall(item.tile.images) {
                                            Art(shell.pictures, url, box: CGSize(width: 96, height: 54))
                                                .frame(width: 96, height: 54)
                                        } else {
                                            Text(String(item.tile.name.prefix(2)).uppercased())
                                                .brand(15, 800)
                                                .foregroundStyle(Muted)
                                        }
                                    }
                                    .frame(width: 96, height: 54)
                                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))

                                    VStack(alignment: .leading, spacing: 3) {
                                        Text(item.tile.name)
                                            .brand(15, item.unread ? 700 : 500)
                                            .foregroundStyle(.white)
                                            .lineLimit(1)
                                        Text("\(labelFor(item.kind)) · \(item.date.rawValue)")
                                            .brand(12, 500)
                                            .foregroundStyle(Muted)
                                    }
                                    Spacer()
                                }
                                .padding(12)
                                .background(item.unread ? Raised.opacity(0.75) : Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }

                        if hasMore, let cursor {
                            Button { Task { await loadMore(cursor) } } label: {
                                Text(macFallbackWord(seen, "common.next", "Load more"))
                                    .brand(13, 600)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 18)
                                    .frame(height: 36)
                                    .background(Raised, in: MacRounded(Corner.button))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
        .task {
            if items.isEmpty { await load() }
        }
    }

    private func labelFor(_ kind: NoticeKind) -> String {
        switch kind {
        case .newArrival: return macFallbackWord(seen, "notifications.new_arrival", "New Arrival")
        case .coming: return macFallbackWord(seen, "notifications.coming", "Coming Soon")
        case .reminderLive: return macFallbackWord(seen, "notifications.reminder_live", "Reminder")
        case .newSeason: return macFallbackWord(seen, "notifications.new_season", "New Season")
        case .newEpisode: return macFallbackWord(seen, "notifications.new_episode", "New Episode")
        default: return macFallbackWord(seen, "notifications.title", "Update")
        }
    }

    private func markRead(_ item: NoticeItem) {
        guard item.unread else { return }
        if let idx = items.firstIndex(where: { $0.id == item.id }) {
            items[idx].unread = false
        }
        let body = (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()
        shell.send("POST", "/v1/notifications/read", body) { _, _ in
            shell.refreshNotifications()
        }
    }

    private func load() async {
        guard seen.active != nil || !seen.profiles.isEmpty else {
            items = []
            failed = false
            loading = false
            return
        }
        loading = true
        failed = false
        if let raw = await shell.read("/v1/notifications"),
           let feed = try? Notifications(serializedBytes: raw) {
            items = feed.items
            cursor = feed.hasCursor ? feed.cursor : nil
            hasMore = feed.hasMore_p
        } else {
            failed = true
        }
        loading = false
    }

    private func loadMore(_ c: String) async {
        if let raw = await shell.read("/v1/notifications?cursor=\(c)"),
           let feed = try? Notifications(serializedBytes: raw) {
            items.append(contentsOf: feed.items)
            cursor = feed.hasCursor ? feed.cursor : nil
            hasMore = feed.hasMore_p
        }
    }
}
