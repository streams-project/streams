import Contract
import Ports
import SurfacesShared
import SwiftUI

/// What this phone keeps for the profile in use: films, and a series as one row that opens its
/// episodes. The list is the core's; nothing here knows what may be kept or for how long. The
/// reference's own page was not captured, so rows take the sizes of its episode rows and the storage
/// bar those of its settings.
struct SavedPage: View {
    let shell: Shell
    let seen: Seen
    var offline = false

    @Environment(Place.self) private var place: Place?
    @State private var series: TitleKey?
    @State private var picked: Set<String> = []

    var body: some View {
        let words = seen.anyWords
        let all = seen.saved
        let editing = place?.choosing == true
        let inside = series.map { title in
            all.filter { $0.title == title }.sorted { ($0.episode.season, $0.episode.episode) < ($1.episode.season, $1.episode.episode) }
        } ?? []
        let open = !inside.isEmpty
        let rows = open ? inside.map { [$0] } : gathered(all)

        VStack(spacing: 0) {
            HStack(spacing: 0) {
                Button { back(open) } label: { Icon("icon_back", 24, tint: .white).frame(width: 48, height: 48) }
                    .buttonStyle(Pressed())
                    .padding(.leading, 4)
                    .says(words["common.back"] ?? "")
                Text(open ? inside[0].card.name : words["downloads.title"] ?? "")
                    .brand(capped(24), 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if editing {
                    Button { leave() } label: {
                        Text(words["common.done"] ?? "").brand(16, 700).foregroundStyle(.white).padding(.horizontal, 16).frame(minHeight: 48)
                    }
                    .buttonStyle(Pressed())
                    .saysItsWords()
                } else if !all.isEmpty {
                    Button { place?.choosing = true } label: { Icon("icon_pencil", 24, tint: .white).frame(width: 48, height: 48) }
                        .buttonStyle(Pressed())
                        .padding(.trailing, 4)
                        .says(words["profiles.edit"] ?? "")
                }
            }
            .frame(height: topBarHeight)

            if offline || seen.offline || all.contains(where: { $0.state == .waitingConnection }) { notice(words["downloads.offline"] ?? "") }
            if place?.didNotOpen == true { notice(words["downloads.open_error"] ?? "") }

            if all.isEmpty {
                nothing(words)
            } else {
                if !open {
                    StorageBar(shell: shell, seen: seen, words: words, framed: true)
                        .frame(maxWidth: 760)
                        .padding(.horizontal, 12)
                        .padding(.top, 4)
                        .padding(.bottom, 8)
                }
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 16) {
                        ForEach(rows, id: \.first!.key) { held in
                            let keys = Set(held.map(\.key))
                            let whole = !open && held[0].hasEpisode
                            SavedRow(shell: shell, held: held, words: words, isSeries: whole, picked: editing ? picked.isSuperset(of: keys) : nil) {
                                sheet(held[0], words)
                            } open: {
                                if editing {
                                    if picked.isSuperset(of: keys) { picked.subtract(keys) } else { picked.formUnion(keys) }
                                } else if whole {
                                    series = held[0].title
                                } else if held[0].state == .done {
                                    play(held[0])
                                } else {
                                    sheet(held[0], words)
                                }
                            }
                        }
                    }
                    .frame(maxWidth: 760)
                    .frame(maxWidth: .infinity)
                    .padding(.top, 8)
                    .padding(.bottom, editing ? 24 : barRoom + 24)
                }
                .clipped()
                if editing { delete(all, words) }
            }
        }
        .onChange(of: all.isEmpty) { _, none in if none { leave() } }
        // The last episode of a series was deleted: its page has nothing left to show.
        .onChange(of: open) { _, open in if !open { series = nil } }
        .onDisappear { leave() }
    }

    /// A film alone, a series with every episode of it, in the order they were asked for.
    private func gathered(_ all: [DownloadView]) -> [[DownloadView]] {
        var order: [TitleKey] = []
        var held: [TitleKey: [DownloadView]] = [:]
        for item in all {
            if held[item.title] == nil { order.append(item.title) }
            held[item.title, default: []].append(item)
        }
        return order.compactMap { held[$0] }
    }

    private func back(_ open: Bool) {
        if place?.choosing == true { leave() } else if open { series = nil } else { place?.closeSaved() }
    }

    private func leave() {
        place?.choosing = false
        picked = []
    }

    private func play(_ item: DownloadView) { Task { await place?.open(shell, item) } }

    private func sheet(_ item: DownloadView, _ words: [String: String]) {
        place?.show { DownloadSheet(shell: shell, words: words, item: item) { play(item) } }
    }

    private func delete(_ all: [DownloadView], _ words: [String: String]) -> some View {
        let some = !picked.isEmpty
        return Button {
            for item in all where picked.contains(item.key) { shell.keep(.remove, item.title, item.which) }
            leave()
        } label: {
            Text((words["say.delete"] ?? "") + (some ? " (\(number(picked.count)))" : ""))
                .brand(16, 700)
                .foregroundStyle(some ? Color.black : Muted)
                .frame(maxWidth: 480, minHeight: 48)
                .background(some ? .white : Raised, in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
        }
        .buttonStyle(Pressed())
        .disabled(!some)
        .saysItsWords()
        .padding(.horizontal, 12)
        .padding(.top, 12)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity)
        .background(Back.ignoresSafeArea(edges: .bottom))
        .overlay(alignment: .top) { hairline.frame(height: 1) }
    }

    @ViewBuilder
    private func notice(_ says: String) -> some View {
        if !says.isEmpty {
            Text(says)
                .brand(14, 400)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
        }
    }

    private func nothing(_ words: [String: String]) -> some View {
        VStack(spacing: 0) {
            Icon("icon_download", 56, tint: Muted).frame(width: 120, height: 120).background(Plate, in: Circle()).decoration()
            Text(words["downloads.empty"] ?? "").brand(20, 700).foregroundStyle(.white).padding(.top, 24)
            Text(words["downloads.help"] ?? "").brand(16, 400).foregroundStyle(Muted).padding(.top, 8)
            // With no answer from a server yet there is no page to go to.
            if !seen.nav.isEmpty {
                LightButton(word: words["downloads.find"] ?? "", high: 48) {
                    place?.closeSaved()
                    shell.go(Address.home)
                }
                .padding(.top, 24)
            }
        }
        .multilineTextAlignment(.center)
        .padding(.horizontal, 32)
        .padding(.bottom, barRoom)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

/// One download, or one series and what is kept of it. `picked` is nothing while none is being chosen.
struct SavedRow: View {
    let shell: Shell
    let held: [DownloadView]
    let words: [String: String]
    let isSeries: Bool
    let picked: Bool?
    let mark: () -> Void
    let open: () -> Void

    var body: some View {
        let item = held[0]
        // A series says what its unfinished episode is doing, or how much it takes once all are here.
        let loud = held.first { $0.state == .running } ?? held.first { $0.state != .done }
        let state = isSeries && loud == nil ? fileSize(words, held.reduce(0) { $0 + $1.totalBytes }) : (loud ?? item).stateWords(words)
        HStack(spacing: 0) {
            Button(action: open) {
                HStack(spacing: 12) {
                    Art(shell.pictures, item.card.hasImage ? item.card.image : nil, box: CGSize(width: 130, height: 80))
                        .frame(width: 130, height: 80)
                        .opacity(isSeries || item.state == .done ? 1 : 0.5)
                        .background(Plate)
                        .overlay { if !isSeries, item.state == .done, picked == nil { PlayDisc(size: 36) } }
                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                    VStack(alignment: .leading, spacing: 3) {
                        Text(name(item)).brand(14, 700).foregroundStyle(.white).lineLimit(2)
                        let facts = facts(item)
                        if !facts.isEmpty { Text(facts).brand(12, 400).foregroundStyle(Muted).lineLimit(1) }
                        Text(state).brand(12, 400).foregroundStyle((loud ?? item).stopped ? .white : Muted).lineLimit(2)
                    }
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .buttonStyle(Pressed())
            .saysItsWords(on: picked == true)
            if let picked {
                Pick(on: picked).frame(width: 48, height: 48).decoration()
            } else if isSeries {
                Onward().frame(width: 48, height: 48)
            } else {
                Button(action: mark) { DownloadMark(item: item).frame(width: 48, height: 48) }
                    .buttonStyle(Pressed())
                    .says(words["say.more_options"] ?? "", state: state)
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 4)
    }

    private func name(_ item: DownloadView) -> String {
        guard !isSeries, let episode = item.which else { return item.card.name }
        return "\(number(episode.episode)). \(item.card.episodeName.isEmpty ? item.card.name : item.card.episodeName)"
    }

    private func facts(_ item: DownloadView) -> String {
        if isSeries, held.count > 1 { return (words["title.episodes.count"] ?? "").fill("n", held.count) }
        if isSeries, let episode = item.which { return episodeMark(episode) }
        let season = item.which.map { (words["title.season.number"] ?? "").fill("n", $0.season) } ?? ""
        let long = item.card.runtimeMin > 0 ? shortLength(words, Int(item.card.runtimeMin)) : ""
        return [season, long].filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

/// A round place for a tick, filled once chosen.
private struct Pick: View {
    let on: Bool

    var body: some View {
        ZStack {
            Circle().fill(on ? Accent : .clear)
            Circle().strokeBorder(on ? Accent : Muted, lineWidth: 1.5)
            if on { Icon("icon_check", 14, tint: .white) }
        }
        .frame(width: 24, height: 24)
    }
}

/// What fills this phone: everything else, this app's downloads, and what is free. The numbers are
/// the device's. Measured on the reference's settings (`user_phone_screens` 055): a bar 12 high with
/// squares of 8 under it.
struct StorageBar: View {
    let shell: Shell
    let seen: Seen
    let words: [String: String]
    var framed = false
    @State private var found: Storage?

    var body: some View {
        // Read again as files come and go, and every hundred megabytes while one is moving.
        // A stack and not a group: work hung on a group with nothing in it is never begun.
        let step = seen.saved.map { "\($0.state) \($0.bytes / 100_000_000)" }.joined()
        VStack(spacing: 0) {
            if let found, found.total > 0 {
                let other = max(0, found.total - found.free - found.used)
                let parts: [(Color, String, Int64)] = [
                    (.white, words["downloads.used"] ?? "", other), (Accent, seen.brand, found.used), (Muted, words["downloads.free"] ?? "", found.free),
                ]
                let content = VStack(spacing: 12) {
                    GeometryReader { room in
                        HStack(spacing: 0) {
                            ForEach(parts, id: \.1) { ink, _, bytes in ink.frame(width: room.size.width * CGFloat(Double(bytes) / Double(found.total))) }
                        }
                    }
                    .frame(height: 12)
                    .clipShape(RoundedRectangle(cornerRadius: Corner.chip / 3))
                    .decoration()
                    HStack(spacing: 4) {
                        ForEach(Array(parts.enumerated()), id: \.offset) { at, part in
                            if at > 0 { Spacer(minLength: 0) }
                            HStack(spacing: 4) {
                                part.0.frame(width: 8, height: 8)
                                Text("\(part.1) • \(fileSize(words, UInt64(max(0, part.2))))").brand(13, 400).foregroundStyle(Muted).lineLimit(1).minimumScaleFactor(0.8)
                            }
                        }
                    }
                }
                if framed {
                    content
                        .padding(.horizontal, 16)
                        .padding(.vertical, 14)
                        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                        .overlay { RoundedRectangle(cornerRadius: Corner.card).strokeBorder(.white.opacity(0.08), lineWidth: 1) }
                } else {
                    content
                }
            }
        }
        .task(id: step) { found = await shell.downloads?.storage() }
    }
}
