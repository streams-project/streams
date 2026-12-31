import Contract
import Foundation
import Observation
import Ports
import SurfacesShared
import SwiftUI

private let feedPath = "/v1/notifications"
private let kinds: Set<NoticeKind> = [.coming, .reminderLive, .newArrival, .newSeason, .newEpisode]

func noticeKey(_ kind: NoticeKind) -> String { kinds.contains(kind) ? "notification.\(kind.word)" : "" }

/// Everything down to and with this one is read, as the server marks it.
func readTo(_ id: String, _ items: [NoticeItem]) -> [NoticeItem] {
    guard let last = items.firstIndex(where: { $0.id == id }) else { return items }
    var out = items
    for index in 0...last { out[index].unread = false }
    return out
}

/// The notifications read so far and the cursor to the next page.
@Observable
@MainActor
final class NoticeFeed {
    var items: [NoticeItem] = []
    var next: String?
    var state = "say.loading"
    var reading = false

    func load(_ shell: Shell) async {
        state = "say.loading"
        guard let got = await page(shell, feedPath) else { return state = "error.no_server" }
        state = "notifications.empty"
        items = got.items
        next = got.hasMore_p && got.hasCursor ? got.cursor : nil
    }

    func more(_ shell: Shell) async {
        guard let mark = next, !reading else { return }
        reading = true
        defer { reading = false }
        guard let got = await page(shell, "\(feedPath)?cursor=\(mark)") else { return }
        let have = Set(items.map(\.id))
        items += got.items.filter { !have.contains($0.id) }
        next = got.hasMore_p && got.hasCursor ? got.cursor : nil
    }

    func markRead(_ id: String) {
        items = readTo(id, items)
    }

    private func page(_ shell: Shell, _ path: String) async -> Notifications? {
        await shell.read(path).flatMap { try? Notifications(serializedBytes: $0) }
    }
}

struct NoticeLine: SwiftUI.View {
    let pictures: Pictures
    let notice: NoticeItem
    let words: [String: String]
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        let box = CGSize(width: page.of(330), height: (page.of(330) * 9 / 16).rounded())
        let kind = words[noticeKey(notice.kind)] ?? ""
        Button(action: act) {
            HStack(spacing: 20) {
                ZStack {
                    Raised
                    Art(pictures, images: notice.tile.images, box: box)
                }
                .frame(width: box.width, height: box.height)
                .clipped()
                VStack(alignment: .leading, spacing: 6) {
                    if !kind.isEmpty { Text(kind).brand(page.of(28), 700).foregroundStyle(Accent) }
                    HStack(spacing: 10) {
                        // A window is read from arm's length, where a dot is seen.
                        if notice.unread { Circle().fill(Accent).frame(width: 10, height: 10) }
                        Text(notice.tile.name).brand(page.of(40), 700).foregroundStyle(notice.unread ? Ink : Muted).lineLimit(2)
                    }
                    Text(dayWords(notice.date.rawValue)).brand(page.of(28)).foregroundStyle(Muted)
                }
                .multilineTextAlignment(.leading)
                .padding(.vertical, 12)
                Spacer(minLength: 0)
            }
            .background(Raised)
            .clipShape(shapeOf(Round.panel))
        }
        .buttonStyle(.plain)
        .reachable(
            says: [kind, notice.tile.name, dayWords(notice.date.rawValue)].filter { !$0.isEmpty }.joined(separator: "\n"),
            state: notice.unread ? words["say.unread"] ?? "" : "", corner: Round.panel
        )
    }
}

struct Notices: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var feed = NoticeFeed()

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            VStack(alignment: .leading, spacing: 20) {
                PageHead(title: seen.say("notifications.title"), backWord: seen.say("common.back"), page: page, back: shell.back)
                if feed.items.isEmpty {
                    VStack(spacing: 20) {
                        Text(seen.say(feed.state)).brand(page.of(30)).foregroundStyle(Muted)
                        if feed.state == "error.no_server" {
                            Pill(word: seen.say("problem.retry"), first: true, page: page) { Task { await feed.load(shell) } }
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ScrollView {
                        LazyVStack(spacing: 12) {
                            ForEach(Array(feed.items.enumerated()), id: \.element.id) { index, notice in
                                NoticeLine(pictures: shell.pictures, notice: notice, words: seen.words, page: page) { open(notice) }
                                    .onAppear { if index >= feed.items.count - 3 { Task { await feed.more(shell) } } }
                            }
                        }
                        .padding(.horizontal, page.edge)
                        .padding(.bottom, page.edge)
                    }
                }
            }
        }
        .task { await feed.load(shell) }
    }

    private func open(_ notice: NoticeItem) {
        if notice.unread {
            feed.markRead(notice.id)
            let body = (try? NotificationRead.with { $0.upTo = notice.id }.serializedData()) ?? Data()
            shell.send("POST", feedPath + "/read", body) { _, _ in shell.refreshNotifications() }
        }
        shell.go(titleAddress(notice.tile.title))
    }
}
