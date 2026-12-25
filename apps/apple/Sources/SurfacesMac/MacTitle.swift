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

    var body: some SwiftUI.View {
        guard let detail = seen.detail else {
            return AnyView(
                VStack(spacing: 14) {
                    ProgressView().tint(.white)
                    Text(macFallbackWord(seen, "common.loading", "Loading…")).brand(14, 500).foregroundStyle(Muted)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            )
        }

        let isSeries = macIsSeries(detail.title)
        let path = macTitlePath(detail.title)
        return AnyView(
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    Button { shell.back() } label: {
                        HStack(spacing: 6) {
                            Icon("icon_back", 16, tint: Muted)
                            Text(macFallbackWord(seen, "player.back", "Back")).brand(13, 600).foregroundStyle(Muted)
                        }
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()

                    ZStack(alignment: .bottomLeading) {
                        RoundedRectangle(cornerRadius: Corner.panel)
                            .fill(Plate)
                            .overlay {
                                if let url = wide(detail.images) {
                                    Art(shell.pictures, url, box: CGSize(width: 1120, height: 360))
                                }
                            }
                            .overlay {
                                LinearGradient(
                                    colors: [Color.black.opacity(0.86), Color.black.opacity(0.25), Color.clear],
                                    startPoint: .leading,
                                    endPoint: .trailing
                                )
                            }
                            .frame(height: 300)
                            .clipShape(RoundedRectangle(cornerRadius: Corner.panel))

                        VStack(alignment: .leading, spacing: 10) {
                            Text(detail.name)
                                .brand(32, 800)
                                .foregroundStyle(.white)

                            HStack(spacing: 10) {
                                if let year = detail.year {
                                    Text(number(year)).brand(13, 600).foregroundStyle(Muted)
                                }
                                if let mins = detail.runtimeMin {
                                    Text(formatLength(seen.words, mins)).brand(13, 600).foregroundStyle(Muted)
                                }
                                if let age = detail.age?.label, !age.isEmpty {
                                    Text(age)
                                        .brand(11, 700)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Raised, in: RoundedRectangle(cornerRadius: 4))
                                }
                            }

                            if let synopsis = detail.overview, !synopsis.isEmpty {
                                Text(synopsis)
                                    .brand(14, 400)
                                    .foregroundStyle(.white.opacity(0.88))
                                    .lineLimit(3)
                                    .frame(maxWidth: 580, alignment: .leading)
                            }

                            HStack(spacing: 10) {
                                Button {
                                    if isSeries, let resume = detail.resume?.episode {
                                        shell.go("\(Address.watch)\(path)/\(resume.season)/\(resume.episode)")
                                    } else if isSeries {
                                        let seasonNum = selectedSeason ?? detail.seasons?.first?.number ?? 1
                                        let epNum = episodes.first?.number ?? 1
                                        shell.go("\(Address.watch)\(path)/\(seasonNum)/\(epNum)")
                                    } else {
                                        shell.go(Address.watch + path)
                                    }
                                } label: {
                                    HStack(spacing: 8) {
                                        Icon("icon_play", 16, tint: Back)
                                        Text(macFallbackWord(seen, detail.resume != nil ? "title.resume" : "common.play", detail.resume != nil ? "Resume" : "Play"))
                                            .brand(14, 700)
                                            .foregroundStyle(Back)
                                    }
                                    .padding(.horizontal, 20)
                                    .frame(height: 40)
                                    .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                                }
                                .buttonStyle(.plain)
                                .saysItsWords()

                                Button {
                                    inList.toggle()
                                    shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: detail.title)))))
                                } label: {
                                    HStack(spacing: 6) {
                                        Icon(inList ? "icon_check" : "icon_plus", 16, tint: .white)
                                        Text(macFallbackWord(seen, inList ? "title.in_list" : "title.my_list", inList ? "In My List" : "My List"))
                                            .brand(14, 600)
                                            .foregroundStyle(.white)
                                    }
                                    .padding(.horizontal, 16)
                                    .frame(height: 40)
                                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                                }
                                .buttonStyle(.plain)
                                .saysItsWords()
                            }
                        }
                        .padding(28)
                    }

                    if isSeries, let seasons = detail.seasons, !seasons.isEmpty {
                        VStack(alignment: .leading, spacing: 14) {
                            HStack(spacing: 8) {
                                Text(macFallbackWord(seen, "title.episodes", "Episodes"))
                                    .brand(18, 700)
                                    .foregroundStyle(.white)
                                Spacer()
                                Picker("", selection: Binding(
                                    get: { selectedSeason ?? seasons.first?.number ?? 1 },
                                    set: { next in selectedSeason = next; Task { await loadSeason(detail, next) } }
                                )) {
                                    ForEach(seasons, id: \.number) { s in
                                        Text("\(macFallbackWord(seen, "title.season", "Season")) \(number(s.number))").tag(s.number)
                                    }
                                }
                                .frame(width: 180)
                            }

                            ForEach(episodes, id: \.number) { ep in
                                Button {
                                    let seasonNum = selectedSeason ?? seasons.first?.number ?? 1
                                    shell.go("\(Address.watch)\(path)/\(seasonNum)/\(ep.number)")
                                } label: {
                                    HStack(spacing: 14) {
                                        RoundedRectangle(cornerRadius: Corner.card)
                                            .fill(Raised)
                                            .frame(width: 140, height: 78)
                                            .overlay {
                                                if let url = wide(ep.images) ?? tall(ep.images) {
                                                    Art(shell.pictures, url, box: CGSize(width: 140, height: 78))
                                                } else {
                                                    Icon("icon_play", 20, tint: .white.opacity(0.75))
                                                }
                                            }
                                            .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                        VStack(alignment: .leading, spacing: 4) {
                                            Text("\(number(ep.number)). \(ep.name)")
                                                .brand(15, 700)
                                                .foregroundStyle(.white)
                                            if let desc = ep.overview, !desc.isEmpty {
                                                Text(desc).brand(13, 400).foregroundStyle(Muted).lineLimit(2)
                                            }
                                        }
                                        Spacer()
                                        if let mins = ep.runtimeMin {
                                            Text(formatLength(seen.words, mins)).brand(12, 500).foregroundStyle(Muted)
                                        }
                                    }
                                    .padding(10)
                                    .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    if let more = detail.moreLikeThis, !more.isEmpty {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(macFallbackWord(seen, "title.more_like", "More Like This"))
                                .brand(18, 700)
                                .foregroundStyle(.white)
                            let cols = [GridItem(.adaptive(minimum: 160, maximum: 220), spacing: 14)]
                            LazyVGrid(columns: cols, spacing: 14) {
                                ForEach(more, id: \.title.rawValue) { tile in
                                    Button {
                                        shell.go(Address.title + macTitlePath(tile.title))
                                    } label: {
                                        VStack(alignment: .leading, spacing: 6) {
                                            RoundedRectangle(cornerRadius: Corner.card)
                                                .fill(Plate)
                                                .frame(height: 100)
                                                .overlay {
                                                    if let url = wide(tile.images) ?? tall(tile.images) {
                                                        Art(shell.pictures, url, box: CGSize(width: 200, height: 100))
                                                    } else {
                                                        Text(String(tile.name.prefix(2)).uppercased())
                                                            .brand(20, 800)
                                                            .foregroundStyle(Muted.opacity(0.7))
                                                    }
                                                }
                                                .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                            Text(tile.name).brand(13, 600).foregroundStyle(.white).lineLimit(1)
                                        }
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                }
                .padding(28)
            }
            .task(id: detail.title.rawValue) {
                inList = detail.inList ?? false
                if isSeries, let first = detail.seasons?.first?.number {
                    selectedSeason = first
                    await loadSeason(detail, first)
                }
            }
        )
    }

    private func loadSeason(_ detail: TitleDetail, _ number: Int) async {
        let path = macTitlePath(detail.title)
        if let text = await shell.read("/v1/titles/\(path)/seasons/\(number)"),
           let season = try? JSONDecoder().decode(Season.self, from: Data(text.utf8)) {
            episodes = season.episodes
        }
    }
}
