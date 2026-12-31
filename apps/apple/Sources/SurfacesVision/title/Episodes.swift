import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The season a viewer is in the middle of, or the first.
func seasonToOpen(_ data: TitleDetail) -> Int {
    let now = data.hasResume && data.resume.hasEpisode ? Int(data.resume.episode.season) : nil
    if let now, data.seasons.contains(where: { Int($0.number) == now }) { return now }
    return data.seasons.first.map { Int($0.number) } ?? 1
}

/// The television's episodes page as a part of the title's own: seasons at the side, stills and
/// their stories beside them. A tap chooses a season; nothing changes for being looked at.
struct Episodes: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let data: TitleDetail
    let page: Page
    @State private var chosen: Int?
    @State private var read: [Int: [Episode]] = [:]
    @State private var lost: Set<Int> = []

    var body: some SwiftUI.View {
        let season = chosen ?? seasonToOpen(data)
        Group {
            if page.narrow {
                VStack(alignment: .leading, spacing: 20) {
                    ScrollView(.horizontal) {
                        HStack(spacing: 12) { seasons(season) }.padding(.horizontal, page.edge)
                    }
                    .scrollIndicators(.hidden)
                    .padding(.horizontal, -page.edge)
                    episodes(season)
                }
            } else {
                HStack(alignment: .top, spacing: page.of(60)) {
                    VStack(spacing: 4) { seasons(season) }.frame(width: page.of(546))
                    episodes(season)
                }
            }
        }
        .padding(.horizontal, page.edge)
        .task(id: season) { await bring(season) }
    }

    private func bring(_ season: Int) async {
        guard read[season] == nil else { return }
        lost.remove(season)
        let answer = await shell.read("/v1/titles/\(data.path)/seasons/\(season)")
        guard !Task.isCancelled else { return }
        if let answer, let got = try? Season(serializedBytes: answer) { read[season] = got.episodes } else { lost.insert(season) }
    }

    private func seasons(_ here: Int) -> some SwiftUI.View {
        ForEach(data.seasons, id: \.number) { season in
            SeasonLine(
                name: seen.say("title.season.number").fill("n", season.number),
                count: seen.say("title.episodes.count").fill("n", season.episodeCount),
                chosen: Int(season.number) == here, chosenWord: seen.say("say.chosen"), page: page
            ) { chosen = Int(season.number) }
        }
    }

    @ViewBuilder
    private func episodes(_ season: Int) -> some SwiftUI.View {
        if let list = read[season] {
            LazyVStack(alignment: .leading, spacing: page.of(24)) {
                ForEach(list, id: \.number) { episode in
                    EpisodeRow(
                        pictures: shell.pictures, episode: episode, words: seen.words, page: page
                    ) { shell.go("\(Address.watch)\(data.path)/\(season)/\(episode.number)") }
                }
            }
        } else if lost.contains(season) {
            VStack(alignment: .leading, spacing: 16) {
                Text(seen.say("error.no_server")).brand(page.of(28)).foregroundStyle(InkSoft)
                Pill(word: seen.say("problem.retry"), icon: "icon_restart", first: true, page: page) {
                    Task { await bring(season) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            VStack(spacing: page.of(24)) {
                ForEach(0..<3, id: \.self) { _ in
                    HStack {
                        shapeOf(Round.card).fill(Plate).frame(width: EpisodeRow.still(page).width, height: EpisodeRow.still(page).height)
                        Spacer(minLength: 0)
                    }
                }
            }
            .accessibilityElement()
            .accessibilityLabel(seen.say("say.loading"))
        }
    }
}

struct SeasonLine: SwiftUI.View {
    let name: String
    let count: String
    let chosen: Bool
    let chosenWord: String
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        Button(action: act) {
            HStack(spacing: 20) {
                Text(name).brand(page.of(30), chosen ? 700 : 400).foregroundStyle(Ink).lineLimit(1)
                if !page.narrow { Spacer(minLength: 0) }
                Text(count).brand(max(page.of(24), 14)).foregroundStyle(InkSoft).lineLimit(1)
            }
            .padding(.horizontal, page.of(32))
            .frame(minHeight: Reach.target)
            .background(chosen ? Quiet : .clear, in: Capsule())
        }
        .buttonStyle(.plain)
        .reachable(says: sayBoth(name, count), state: chosen ? chosenWord : "", corner: Reach.target / 2)
    }
}

/// One episode as one thing to look at: its still, then its name, story and length.
struct EpisodeRow: SwiftUI.View {
    let pictures: Pictures
    let episode: Episode
    let words: [String: String]
    let page: Page
    let act: () -> Void

    static func still(_ page: Page) -> CGSize {
        let wide = max(page.of(430), 200)
        return CGSize(width: wide, height: (wide * 9 / 16).rounded())
    }

    var body: some SwiftUI.View {
        let still = Self.still(page), label = (words["title.episode"] ?? "").fill("n", episode.number)
        let length = episode.hasRuntimeMin && episode.runtimeMin > 0 ? words.counted("title.length.minutes", Int(episode.runtimeMin)) : ""
        let percent = episode.hasPercent ? episode.percent : 0
        Button(action: act) {
            HStack(alignment: .center, spacing: page.of(32)) {
                ZStack(alignment: .bottomLeading) {
                    Raised
                    Art(pictures, images: episode.images, box: still)
                    LinearGradient(
                        stops: [.init(color: Back.opacity(0), location: 0.5), .init(color: Back.opacity(0.75), location: 1)],
                        startPoint: .top, endPoint: .bottom
                    )
                    Text(label).brand(max(page.of(24), 14), 600).foregroundStyle(Ink).padding(14)
                }
                .frame(width: still.width, height: still.height)
                .overlay(alignment: .bottom) { if percent > 0 { WatchedBar(percent: percent) } }
                .clipShape(shapeOf(Round.card))
                VStack(alignment: .leading, spacing: 6) {
                    Text(episode.name).brand(page.of(30), 700).foregroundStyle(Ink).lineLimit(2)
                    Text(episode.overview)
                        .brand(max(page.of(24), 15)).lines(max(page.of(24), 15), max(page.of(32), 21))
                        .foregroundStyle(InkSoft).lineLimit(3)
                    if !length.isEmpty { Text(length).brand(max(page.of(24), 14)).foregroundStyle(Muted) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: page.of(760), alignment: .leading)
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .reachable(
            says: [
                label, episode.name, episode.overview, length,
                percent > 0 ? (words["say.watched_percent"] ?? "").fill("percent", percent) : "",
            ].filter { !$0.isEmpty }.joined(separator: "\n"),
            corner: Round.card
        )
    }
}
