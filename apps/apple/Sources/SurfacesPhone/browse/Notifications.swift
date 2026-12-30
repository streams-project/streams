import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The notices: a line for each, newest first (reference: a dot at the page's edge while it is not
/// read, the title's wide picture 110 x 62, what happened in bold from 145, to which title, and the
/// day; lines 88 apart). A tap marks it read and opens its title.
public struct NotificationsView: View {
    let shell: Shell
    let seen: Seen

    @State private var items: [NoticeItem] = []
    @State private var cursor: String? = nil
    @State private var hasMore = false
    @State private var loading = true
    @State private var failed = false
    @State private var loadingMore = false

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let words = seen.words

        VStack(spacing: 0) {
            PlainBar(title: words["notifications.title"] ?? "", backSays: words["common.back"] ?? "") { shell.back() }
            if !items.isEmpty {
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 0) {
                        ForEach(items, id: \.id) { item in
                            Button { open(item) } label: { NoticeLine(shell: shell, item: item, words: words, language: seen.language) }
                                .buttonStyle(Pressed())
                                // The dot is the one thing on the line a person listening cannot
                                // see at all, so it is read as the line's state.
                                .saysItsWords(state: item.unread ? (words["say.unread"] ?? "") : "")
                                .onAppear { if item.id == items.last?.id, hasMore, !loadingMore, let cursor { loadMore(cursor) } }
                        }
                        Color.clear.frame(height: barRoom)
                    }
                    .padding(.top, 4)
                    .frame(maxWidth: 720)
                    .frame(maxWidth: .infinity)
                }
            } else if loading {
                WaitingLines(says: words["say.loading"] ?? "")
            } else if failed {
                Problem(
                    title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                    help: seen.offline ? words["problem.offline.help"] ?? "" : "",
                    action: words["problem.retry"] ?? ""
                ) { loadInitial() }
            } else {
                Problem(title: words["notifications.empty"] ?? "", art: .bell)
            }
        }
        .task { loadInitial() }
    }

    private func open(_ item: NoticeItem) {
        if item.unread {
            shell.send("POST", "/v1/notifications/read", (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()) { _, _ in
                shell.refreshNotifications()
            }
            if let index = items.firstIndex(where: { $0.id == item.id }) { items[index].unread = false }
        }
        shell.go(titleAddress(item.tile.title))
    }

    private func loadInitial() {
        loading = true
        failed = false
        shell.ask("/v1/notifications") { status, text in
            Task { @MainActor in
                loading = false
                if status == 401 || status == 403 {
                    items = []
                    failed = false
                    return
                }
                guard (200...299).contains(status),
                      let parsed = try? Notifications(serializedBytes: text) else {
                    failed = true
                    return
                }
                self.cursor = parsed.hasCursor ? parsed.cursor : nil
                self.hasMore = parsed.hasMore_p
                self.items = parsed.items
            }
        }
    }

    private func loadMore(_ c: String) {
        loadingMore = true
        shell.ask("/v1/notifications?cursor=\(c)") { status, text in
            Task { @MainActor in
                loadingMore = false
                guard (200...299).contains(status),
                      let parsed = try? Notifications(serializedBytes: text) else { return }
                self.cursor = parsed.hasCursor ? parsed.cursor : nil
                self.hasMore = parsed.hasMore_p
                self.items.append(contentsOf: parsed.items)
            }
        }
    }
}

/// One notice, drawn.
struct NoticeLine: View {
    let shell: Shell
    let item: NoticeItem
    let words: [String: String]
    let language: String

    private static let kinds: [NoticeKind: String] = [
        .coming: "notification.coming", .reminderLive: "notification.reminder_live", .newArrival: "notification.new_arrival",
        .newSeason: "notification.new_season", .newEpisode: "notification.new_episode",
    ]

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            Circle()
                .fill(item.unread ? Accent : .clear)
                .frame(width: 7, height: 7)
                .frame(width: 19, height: 62)
            Art(shell.pictures, wide(item.tile.images) ?? tall(item.tile.images), box: CGSize(width: 110, height: 62))
                .frame(width: 110, height: 62)
                .background(Plate)
                .clipShape(RoundedRectangle(cornerRadius: Corner.card))
            VStack(alignment: .leading, spacing: 4) {
                Text(Self.kinds[item.kind].flatMap { words[$0] } ?? "").brand(16, 700).foregroundStyle(.white)
                Text(item.tile.name).brand(16, 400).foregroundStyle(quietInk).lineLimit(2)
                Text(dayWords(item.date, language, "dMMMMy")).brand(14, 400).foregroundStyle(Muted)
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 16)
            .padding(.trailing, 12)
        }
        .padding(.vertical, 11)
        .frame(minHeight: 88)
    }
}
