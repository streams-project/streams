import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacTitleView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var selectedSeason: Int?
    @State private var episodes: [Episode] = []
    @State private var inList = false
    @State private var reminded = false
    @State private var rating: Rating?
    @State private var timedOut = false

    @ViewBuilder
    var body: some SwiftUI.View {
        if let detail = seen.detail,
           seen.route?.hasTitle != true || detail.title == seen.route?.title {
            detailBody(detail)
        } else {
            VStack(spacing: 16) {
                if timedOut {
                    Text(macFallbackWord(seen, "error.no_server", "Cannot reach your server."))
                        .brand(16, 600)
                        .foregroundStyle(Muted)
                    HStack(spacing: 12) {
                        Button { shell.back() } label: {
                            Text(macFallbackWord(seen, "common.back", "Back"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 18)
                                .frame(height: 38)
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()

                        Button {
                            timedOut = false
                            if let route = seen.route, route.hasTitle {
                                shell.swap(macTitleAddress(route.title))
                            } else {
                                shell.retry()
                            }
                        } label: {
                            Text(macFallbackWord(seen, "problem.retry", "Try Again"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .padding(.horizontal, 20)
                                .frame(height: 38)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                } else {
                    ProgressView().tint(.white)
                    Text(macFallbackWord(seen, "say.loading", "Loading…")).brand(14, 500).foregroundStyle(Muted)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .task(id: seen.route.flatMap { $0.hasTitle ? $0.title.rawValue : nil } ?? "") {
                timedOut = false
                try? await Task.sleep(nanoseconds: 8_000_000_000)
                if seen.detail == nil || (seen.route?.hasTitle == true && seen.detail?.title != seen.route?.title) {
                    timedOut = true
                }
            }
        }
    }

    private func detailBody(_ detail: TitleDetail) -> some SwiftUI.View {
        let isSeries = macIsSeries(detail.title)
        let path = macTitlePath(detail.title)
        return GeometryReader { geo in
            let contentWidth = max(400, geo.size.width - 56)
            let heroHeight = min(max((contentWidth * 9.0 / 16.0 * 0.65).rounded(), 280), 420)
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    Button { shell.back() } label: {
                        HStack(spacing: 6) {
                            Icon("icon_back", 16, tint: Muted)
                            Text(macFallbackWord(seen, "common.back", "Back")).brand(13, 600).foregroundStyle(Muted)
                        }
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(.escape, modifiers: [])
                    .saysItsWords()
                    .accessibilityIdentifier("title.back")

                    ZStack(alignment: .bottomLeading) {
                        RoundedRectangle(cornerRadius: Corner.panel)
                            .fill(Plate)
                            .overlay {
                                if let url = wide(detail.images) {
                                    Art(shell.pictures, url, box: CGSize(width: contentWidth, height: heroHeight))
                                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                                }
                            }
                            .overlay {
                                LinearGradient(
                                    colors: [Color.black.opacity(0.88), Color.black.opacity(0.32), Color.clear],
                                    startPoint: .leading,
                                    endPoint: .trailing
                                )
                            }
                            .frame(height: heroHeight)
                            .clipShape(RoundedRectangle(cornerRadius: Corner.panel))

                        VStack(alignment: .leading, spacing: 10) {
                            Text(detail.name)
                                .brand(32, 800)
                                .foregroundStyle(.white)
                                .lineLimit(2)

                            HStack(spacing: 10) {
                                if detail.hasYear {
                                    Text(number(Int(detail.year))).brand(13, 600).foregroundStyle(Muted)
                                }
                                if isSeries && !detail.seasons.isEmpty {
                                    let seasonsWord = seen.words.counted("title.season", detail.seasons.count)
                                    let fallback = detail.seasons.count == 1 ? "1 Season" : "\(detail.seasons.count) Seasons"
                                    Text(seasonsWord.isEmpty ? fallback : seasonsWord)
                                        .brand(13, 600)
                                        .foregroundStyle(Muted)
                                } else if detail.hasRuntimeMin {
                                    Text(formatLength(seen.words, Int(detail.runtimeMin))).brand(13, 600).foregroundStyle(Muted)
                                }
                                if detail.hasAge, !detail.age.label.isEmpty {
                                    Text(detail.age.label)
                                        .brand(11, 700)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Raised, in: RoundedRectangle(cornerRadius: 4))
                                }
                                if !detail.genres.isEmpty {
                                    Text(detail.genres.prefix(3).joined(separator: " · "))
                                        .brand(12, 500)
                                        .foregroundStyle(Muted)
                                        .lineLimit(1)
                                }
                            }

                            if detail.hasOverview, !detail.overview.isEmpty {
                                Text(detail.overview)
                                    .brand(14, 400)
                                    .foregroundStyle(.white.opacity(0.88))
                                    .lineLimit(3)
                                    .frame(maxWidth: 620, alignment: .leading)
                            }

                            HStack(spacing: 10) {
                                if !detail.hasAvailableFrom {
                                    Button {
                                        if isSeries, detail.hasResume, detail.resume.hasEpisode {
                                            let resume = detail.resume.episode
                                            shell.go("\(macWatchAddress(detail.title))/\(resume.season)/\(resume.episode)")
                                        } else if isSeries {
                                            let seasonNum = selectedSeason ?? detail.seasons.first.map { Int($0.number) } ?? 1
                                            let epNum = episodes.first.map { Int($0.number) } ?? 1
                                            shell.go("\(macWatchAddress(detail.title))/\(seasonNum)/\(epNum)")
                                        } else {
                                            shell.go(macWatchAddress(detail.title))
                                        }
                                    } label: {
                                        HStack(spacing: 8) {
                                            Icon("icon_play", 16, tint: Back)
                                            Text(macFallbackWord(seen, detail.hasResume ? "title.resume" : "common.play", detail.hasResume ? "Resume" : "Play"))
                                                .brand(14, 700)
                                                .foregroundStyle(Back)
                                        }
                                        .padding(.horizontal, 20)
                                        .frame(height: 40)
                                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords()
                                    .accessibilityIdentifier("title.play")
                                } else {
                                    Button {
                                        reminded.toggle()
                                        shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: reminded, title: detail.title)))))
                                    } label: {
                                        HStack(spacing: 6) {
                                            Icon(reminded ? "icon_check" : "icon_bell", 16, tint: reminded ? Back : .white)
                                            Text(macFallbackWord(seen, reminded ? "title.reminded" : "title.remind", reminded ? "Reminder Set" : "Remind Me"))
                                                .brand(14, 700)
                                                .foregroundStyle(reminded ? Back : .white)
                                        }
                                        .padding(.horizontal, 18)
                                        .frame(height: 40)
                                        .background(reminded ? Color.white : Accent, in: RoundedRectangle(cornerRadius: Corner.button))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords(on: reminded)
                                }

                                Button {
                                    inList.toggle()
                                    shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: detail.title)))))
                                } label: {
                                    HStack(spacing: 6) {
                                        Icon(inList ? "icon_check" : "icon_plus", 16, tint: .white)
                                        Text(macFallbackWord(seen, inList ? "list.added" : "list.add", inList ? "In My List" : "My List"))
                                            .brand(14, 600)
                                            .foregroundStyle(.white)
                                    }
                                    .padding(.horizontal, 16)
                                    .frame(height: 40)
                                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                                }
                                .buttonStyle(.plain)
                                .saysItsWords(on: inList)

                                reactionButton(detail.title, .down, "icon_thumb_down", "icon_thumb_down_filled", macFallbackWord(seen, "player.down", "Not for me"))
                                reactionButton(detail.title, .up, "icon_thumb_up", "icon_thumb_up_filled", macFallbackWord(seen, "player.up", "I like this"))
                                reactionButton(detail.title, .love, "icon_love", "icon_love_filled", macFallbackWord(seen, "player.love", "Love this!"))
                            }
                        }
                        .padding(28)
                    }

                    if isSeries, !detail.seasons.isEmpty {
                        let seasons = detail.seasons
                        VStack(alignment: .leading, spacing: 14) {
                            HStack(spacing: 8) {
                                Text(macFallbackWord(seen, "title.episodes_more", "Episodes"))
                                    .brand(18, 700)
                                    .foregroundStyle(.white)
                                Spacer()
                                Picker("", selection: Binding(
                                    get: { selectedSeason ?? seasons.first.map { Int($0.number) } ?? 1 },
                                    set: { next in selectedSeason = next; Task { await loadSeason(detail, next) } }
                                )) {
                                    ForEach(seasons, id: \.number) { s in
                                        Text(macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", Int(s.number))).tag(Int(s.number))
                                    }
                                }
                                .frame(width: 180)
                            }

                            ForEach(episodes, id: \.number) { ep in
                                Button {
                                    let seasonNum = selectedSeason ?? seasons.first.map { Int($0.number) } ?? 1
                                    shell.go("\(Address.watch)\(path)/\(seasonNum)/\(ep.number)")
                                } label: {
                                    HStack(spacing: 14) {
                                        ZStack {
                                            RoundedRectangle(cornerRadius: Corner.card)
                                                .fill(Raised)
                                            Icon("icon_play", 20, tint: .white.opacity(0.65))
                                            if let url = wide(ep.images) ?? tall(ep.images) {
                                                Art(shell.pictures, url, box: CGSize(width: 144, height: 81))
                                                    .frame(width: 144, height: 81)
                                            }
                                            if ep.hasPercent, ep.percent > 0 {
                                                let pct = ep.percent
                                                VStack {
                                                    Spacer()
                                                    GeometryReader { geo in
                                                        ZStack(alignment: .leading) {
                                                            Rectangle().fill(Color.white.opacity(0.25))
                                                            Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, CGFloat(pct) / 100.0)))
                                                        }
                                                    }
                                                    .frame(height: 3)
                                                }
                                            }
                                        }
                                        .frame(width: 144, height: 81)
                                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))

                                        VStack(alignment: .leading, spacing: 4) {
                                            Text("\(number(Int(ep.number))). \(ep.name)")
                                                .brand(15, 700)
                                                .foregroundStyle(.white)
                                                .lineLimit(1)
                                            if ep.hasOverview, !ep.overview.isEmpty {
                                                Text(ep.overview).brand(13, 400).foregroundStyle(Muted).lineLimit(2)
                                            }
                                        }
                                        Spacer()
                                        if ep.hasRuntimeMin {
                                            Text(formatLength(seen.words, Int(ep.runtimeMin))).brand(12, 500).foregroundStyle(Muted)
                                        }
                                    }
                                    .padding(10)
                                    .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                                }
                                .buttonStyle(.plain)
                                .saysItsWords()
                            }
                        }
                    }

                    if !detail.moreLikeThis.isEmpty {
                        let more = detail.moreLikeThis
                        VStack(alignment: .leading, spacing: 12) {
                            Text(macFallbackWord(seen, "title.more_like", "More Like This"))
                                .brand(18, 700)
                                .foregroundStyle(.white)
                            let cols = [GridItem(.adaptive(minimum: 160, maximum: 220), spacing: 14)]
                            LazyVGrid(columns: cols, spacing: 14) {
                                ForEach(more, id: \.title.rawValue) { tile in
                                    Button {
                                        shell.go(macTitleAddress(tile.title))
                                    } label: {
                                        VStack(alignment: .leading, spacing: 6) {
                                            ZStack {
                                                RoundedRectangle(cornerRadius: Corner.card)
                                                    .fill(Plate)
                                                Text(String(tile.name.prefix(2)).uppercased())
                                                    .brand(20, 800)
                                                    .foregroundStyle(Muted.opacity(0.5))
                                                if let url = wide(tile.images) ?? tall(tile.images) {
                                                    Art(shell.pictures, url, box: CGSize(width: 220, height: 124))
                                                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                                                }
                                            }
                                            .aspectRatio(16 / 9, contentMode: .fit)
                                            .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                            Text(tile.name).brand(13, 600).foregroundStyle(.white).lineLimit(1)
                                        }
                                    }
                                    .buttonStyle(.plain)
                                    .says(tile.name)
                                }
                            }
                        }
                    }
                }
                .padding(28)
            }
            .scrollContentBackground(.hidden)
            .background(Back)
            .task(id: detail.title.rawValue) {
                inList = detail.inList
                reminded = detail.reminderSet
                rating = detail.hasRating ? detail.rating : nil
                episodes = []
                if isSeries, let first = detail.seasons.first.map({ Int($0.number) }) {
                    selectedSeason = first
                    await loadSeason(detail, first)
                }
            }
        }
    }

    private func reactionButton(_ key: TitleKey, _ target: Rating, _ offIcon: String, _ onIcon: String, _ label: String) -> some SwiftUI.View {
        let active = rating == target
        return Button {
            let next: Rating? = active ? nil : target
            rating = next
            shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: next, title: key)))))
        } label: {
            Icon(active ? onIcon : offIcon, 18, tint: active ? Accent : .white)
                .frame(width: 40, height: 40)
                .background(Raised, in: Circle())
        }
        .buttonStyle(.plain)
        .says(label, state: active ? macFallbackWord(seen, "settings.on", "On") : "")
    }

    private func loadSeason(_ detail: TitleDetail, _ number: Int) async {
        episodes = []
        let path = macTitlePath(detail.title)
        if let text = await shell.read("/v1/titles/\(path)/seasons/\(number)"),
           let season = try? Season(serializedBytes: text),
           selectedSeason == number {
            episodes = season.episodes
        }
    }
}
