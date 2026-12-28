import Contract
import Ports
import SurfacesShared
import SwiftUI

/// A title's own page: its picture across the window, melting into the page, with everything there is
/// to say and do in one column under it. It has no bar over the picture, only the way back.
struct MacTitleView: SwiftUI.View {
    @Environment(\.macWindowButtons) private var windowButtons
    let shell: Shell
    let seen: Seen

    @State private var selectedSeason: Int?
    @State private var episodes: [Episode] = []
    @State private var inList = false
    @State private var reminded = false
    @State private var rating: Rating?
    @State private var timedOut = false
    @State private var hovered: String?

    var body: some SwiftUI.View {
        ZStack(alignment: .top) {
            Back.ignoresSafeArea()
            if let detail = seen.detail, macShows(detail.title, seen) {
                page(detail)
            } else {
                waiting
            }
            MacTopFade(strength: 0.42)
            chrome
        }
    }

    private var chrome: some SwiftUI.View {
        // Beside the window's own buttons, which stay at the physical left on a page of either direction.
        HStack {
            Button { shell.back() } label: {
                Icon("icon_back", 17, tint: .white)
                    .frame(width: 40, height: 40)
                    .macGlass(Corner.button, lit: hovered == "back")
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .keyboardShortcut(.escape, modifiers: [])
            .onHover { hover("back", $0) }
            .says(macFallbackWord(seen, "common.back", "Back"))
            .accessibilityIdentifier("title.back")
            Spacer()
        }
        .padding(.leading, seen.rtl ? 28 : windowButtons)
        .padding(.trailing, 28)
        .frame(height: macChromeHeight)
        .overlay {
            if seen.offline { MacOfflineLine(shell: shell, seen: seen) }
        }
    }

    private func hover(_ id: String, _ on: Bool) {
        hovered = on ? id : (hovered == id ? nil : hovered)
    }

    private var waiting: some SwiftUI.View {
        VStack(spacing: 16) {
            if timedOut {
                Text(macFallbackWord(seen, "problem.offline.help", "Check your connection and try again."))
                    .brand(16, 600)
                    .foregroundStyle(Muted)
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
                        .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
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

    private func page(_ detail: TitleDetail) -> some SwiftUI.View {
        GeometryReader { geo in
            let column = min(1080, geo.size.width - macPageMargin(for: geo.size.width) * 2)
            let compact = geo.size.width < 960
            // The whole 16:9 picture where the window has the height for it, and never so much of it
            // that the page under it is out of sight.
            let high = min((geo.size.width * 9 / 16).rounded(), max(360, (geo.size.height * 0.74).rounded()))

            ScrollView {
                VStack(spacing: 0) {
                    ZStack(alignment: .bottom) {
                        MacBleed(pictures: shell.pictures, url: wide(detail.images), size: CGSize(width: geo.size.width, height: high), rtl: seen.rtl)

                        VStack(alignment: .leading, spacing: compact ? 18 : 24) {
                            TitleWordmark(
                                shell.pictures,
                                logoURL: logo(detail.images),
                                title: detail.name,
                                box: CGSize(width: compact ? 280 : 420, height: compact ? 88 : 132),
                                fontSize: compact ? 38 : 56
                            )
                            .frame(maxWidth: 820, alignment: .leading)
                            .accessibilityAddTraits(.isHeader)
                            actions(detail)
                        }
                        .frame(width: column, alignment: .leading)
                        .padding(.bottom, 22)
                    }

                    VStack(alignment: .leading, spacing: 44) {
                        facts(detail, width: column)
                        if macIsSeries(detail.title), !detail.seasons.isEmpty {
                            episodesSection(detail, compact: compact)
                        }
                        if !detail.moreLikeThis.isEmpty {
                            moreLikeSection(detail.moreLikeThis, width: column, columns: compact ? 3 : 4)
                        }
                    }
                    .frame(width: column, alignment: .leading)
                    .padding(.top, 6)
                    .padding(.bottom, 56)
                }
                .frame(width: geo.size.width)
            }
            .scrollContentBackground(.hidden)
            // A scroll bar with a gutter would take its width from the picture.
            .scrollIndicators(.never)
            .macSoftEdge()
            // Another title opened from this one starts at its own top.
            .id(detail.title.rawValue)
            .task(id: detail.title.rawValue) {
                inList = detail.inList
                reminded = detail.reminderSet
                rating = detail.hasRating ? detail.rating : nil
                episodes = []
                if macIsSeries(detail.title), let first = firstSeason(detail) {
                    selectedSeason = first
                    await loadSeason(detail, first)
                }
            }
        }
    }

    /// The season the viewer is in the middle of, or else the first.
    private func firstSeason(_ detail: TitleDetail) -> Int? {
        if let at = resumed(detail), detail.seasons.contains(where: { Int($0.number) == Int(at.season) }) {
            return Int(at.season)
        }
        return detail.seasons.first.map { Int($0.number) }
    }

    private func resumed(_ detail: TitleDetail) -> EpisodeRef? {
        detail.hasResume && detail.resume.hasEpisode ? detail.resume.episode : nil
    }

    private func play(_ detail: TitleDetail) {
        guard macIsSeries(detail.title) else { return shell.go(macWatchAddress(detail.title)) }
        if let at = resumed(detail) {
            shell.go("\(macWatchAddress(detail.title))/\(at.season)/\(at.episode)")
        } else {
            let season = selectedSeason ?? firstSeason(detail) ?? 1
            let episode = episodes.first.map { Int($0.number) } ?? 1
            shell.go("\(macWatchAddress(detail.title))/\(season)/\(episode)")
        }
    }

    private func actions(_ detail: TitleDetail) -> some SwiftUI.View {
        HStack(spacing: 10) {
            if !detail.hasAvailableFrom {
                Button { play(detail) } label: {
                    HStack(spacing: 9) {
                        Icon("icon_play", 18, tint: Back)
                        Text(macFallbackWord(seen, detail.hasResume ? "title.resume" : "common.play", detail.hasResume ? "Resume" : "Play"))
                            .brand(16, 700)
                            .foregroundStyle(Back)
                    }
                    .padding(.leading, 24)
                    .padding(.trailing, 28)
                    .frame(height: 46)
                    .background(Color.white.opacity(hovered == "play" ? 0.84 : 1), in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .onHover { hover("play", $0) }
                .saysItsWords()
                .accessibilityIdentifier("title.play")
                .padding(.trailing, 4)
            } else {
                Button {
                    reminded.toggle()
                    shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: reminded, title: detail.title)))))
                } label: {
                    HStack(spacing: 8) {
                        Icon(reminded ? "icon_check" : "icon_bell", 17, tint: Back)
                        Text(macFallbackWord(seen, reminded ? "title.reminded" : "title.remind", reminded ? "Reminder Set" : "Remind Me"))
                            .brand(16, 700)
                            .foregroundStyle(Back)
                    }
                    .padding(.horizontal, 24)
                    .frame(height: 46)
                    .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords(on: reminded)
                .padding(.trailing, 4)
            }

            Button {
                inList.toggle()
                shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: detail.title)))))
            } label: {
                Icon(inList ? "icon_check" : "icon_plus", 18, tint: .white)
                    .modifier(MacDisc(on: inList, hovered: hovered == "list"))
            }
            .buttonStyle(.plain)
            .onHover { hover("list", $0) }
            .says(macFallbackWord(seen, inList ? "list.added" : "list.add", inList ? "In My List" : "My List"), state: inList ? macFallbackWord(seen, "settings.on", "On") : "")

            reactionButton(detail.title, .down, "icon_thumb_down", macFallbackWord(seen, "player.down", "Not for me"))
            reactionButton(detail.title, .up, "icon_thumb_up", macFallbackWord(seen, "player.up", "I like this"))
            reactionButton(detail.title, .love, "icon_love", macFallbackWord(seen, "player.love", "Love this!"))
        }
    }

    private func reactionButton(_ key: TitleKey, _ target: Rating, _ icon: String, _ label: String) -> some SwiftUI.View {
        let active = rating == target
        return Button {
            let next: Rating? = active ? nil : target
            rating = next
            shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: next, title: key)))))
        } label: {
            Icon(active ? icon + "_filled" : icon, 18, tint: .white)
                .modifier(MacDisc(on: active, hovered: hovered == icon))
        }
        .buttonStyle(.plain)
        .onHover { hover(icon, $0) }
        .says(label, state: active ? macFallbackWord(seen, "settings.on", "On") : "")
    }

    /// What it is on the leading side, what it is like on the trailing one.
    private func facts(_ detail: TitleDetail, width: CGFloat) -> some SwiftUI.View {
        let gap: CGFloat = 40
        let main = detail.genres.isEmpty ? width : ((width - gap) * 0.64).rounded()
        return HStack(alignment: .top, spacing: gap) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 10) {
                    ForEach(Array(factWords(detail).enumerated()), id: \.offset) { index, word in
                        if index > 0 {
                            Text("·").brand(16, 700).foregroundStyle(.white.opacity(0.45)).accessibilityHidden(true)
                        }
                        Text(word).brand(16, 500).foregroundStyle(.white.opacity(0.78))
                    }
                    if detail.hasAge, !detail.age.label.isEmpty {
                        AgeTicket(detail.age, size: 14).padding(.leading, 2)
                    }
                }
                .frame(minHeight: 26)

                if detail.hasOverview, !detail.overview.isEmpty {
                    Text(detail.macSynopsis)
                        .brand(16, 400)
                        .foregroundStyle(.white.opacity(0.94))
                        .lineSpacing(6)
                        .lineLimit(5)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(width: main, alignment: .leading)

            if !detail.genres.isEmpty {
                (Text(genresLabel).foregroundStyle(Muted) + Text(detail.genres.joined(separator: ", ")).foregroundStyle(.white.opacity(0.94)))
                    .font(BrandFont.of(15, 500))
                    .lineSpacing(6)
                    .padding(.top, 3)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private func factWords(_ detail: TitleDetail) -> [String] {
        var words: [String] = []
        if detail.hasYear { words.append(number(Int(detail.year))) }
        if macIsSeries(detail.title) {
            if !detail.seasons.isEmpty { words.append(seen.words.counted("title.season", detail.seasons.count)) }
        } else if detail.hasRuntimeMin {
            words.append(formatLength(seen.words, Int(detail.runtimeMin)))
        }
        return words.filter { !$0.isEmpty }
    }

    private var genresLabel: String {
        let word = macWordOrEnglish(seen, "title.genres", english: "Genres", elsewhere: seen.say("nav.categories"))
        return word.isEmpty ? "" : word + ": "
    }

    private func episodesSection(_ detail: TitleDetail, compact: Bool) -> some SwiftUI.View {
        let season = selectedSeason ?? firstSeason(detail) ?? 1
        return VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .center) {
                Text(macWordOrEnglish(seen, "title.episodes", english: "Episodes", elsewhere: seen.say("title.episodes_more")))
                    .brand(24, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                if detail.seasons.count > 1 {
                    seasonMenu(detail, season: season)
                } else {
                    Text(seasonWord(season)).brand(16, 500).foregroundStyle(.white.opacity(0.78))
                }
            }

            VStack(spacing: 0) {
                ForEach(episodes, id: \.number) { episode in
                    MacHairline()
                    episodeRow(episode, of: detail, season: season, compact: compact)
                }
                MacHairline().opacity(episodes.isEmpty ? 0 : 1)
            }
        }
    }

    private func seasonWord(_ season: Int) -> String {
        macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", season)
    }

    private func seasonMenu(_ detail: TitleDetail, season: Int) -> some SwiftUI.View {
        Menu {
            Picker(macFallbackWord(seen, "say.season_pick", "Choose a season"), selection: Binding(
                get: { season },
                set: { next in
                    guard next != season else { return }
                    selectedSeason = next
                    Task { await loadSeason(detail, next) }
                }
            )) {
                ForEach(detail.seasons, id: \.number) { each in
                    Text(seasonWord(Int(each.number))).tag(Int(each.number))
                }
            }
            .pickerStyle(.inline)
            .labelsHidden()
        } label: {
            HStack(spacing: 9) {
                Text(seasonWord(season)).brand(15, 600).foregroundStyle(.white)
                Image(systemName: "chevron.down")
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(.white.opacity(0.85))
            }
            .padding(.leading, 18)
            .padding(.trailing, 15)
            .frame(height: 38)
            .background(Color.white.opacity(hovered == "season" ? 0.18 : 0.10), in: MacRounded(Corner.button))
            .overlay(MacRounded(Corner.button).strokeBorder(Color.white.opacity(0.24), lineWidth: 0.5))
            .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .onHover { hover("season", $0) }
        .says(macFallbackWord(seen, "say.season_pick", "Choose a season"), state: seasonWord(season))
        .accessibilityIdentifier("title.season")
    }

    private func episodeRow(_ episode: Episode, of detail: TitleDetail, season: Int, compact: Bool) -> some SwiftUI.View {
        let id = "episode-\(episode.number)"
        let lit = hovered == id
        let box = compact ? CGSize(width: 144, height: 81) : CGSize(width: 176, height: 99)
        let frame = RoundedRectangle(cornerRadius: Corner.field, style: .continuous)

        return Button {
            shell.go("\(macWatchAddress(detail.title))/\(season)/\(episode.number)")
        } label: {
            HStack(alignment: .center, spacing: 0) {
                Text(number(Int(episode.number)))
                    .brand(22, 500)
                    .foregroundStyle(.white.opacity(0.72))
                    .monospacedDigit()
                    .frame(width: compact ? 44 : 58)

                ZStack {
                    Plate
                    if let url = wide(episode.images) ?? tall(episode.images) {
                        Art(shell.pictures, url, box: box)
                    }
                    Color.black.opacity(lit ? 0.28 : 0)
                    Icon("icon_play", lit ? 15 : 12, tint: .white)
                        .frame(width: lit ? 42 : 32, height: lit ? 42 : 32)
                        .background(Color.black.opacity(lit ? 0.62 : 0.46), in: Circle())
                        .overlay(Circle().strokeBorder(Color.white.opacity(lit ? 1 : 0.55), lineWidth: 1))
                    if episode.hasPercent, episode.percent > 0 {
                        VStack {
                            Spacer()
                            progress(CGFloat(episode.percent) / 100)
                        }
                    }
                }
                .frame(width: box.width, height: box.height)
                .clipShape(frame)
                .overlay(frame.strokeBorder(Color.white.opacity(0.08), lineWidth: 1))

                VStack(alignment: .leading, spacing: 7) {
                    HStack(alignment: .firstTextBaseline, spacing: 20) {
                        Text(episode.name)
                            .brand(16, 700)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                        Spacer(minLength: 0)
                        if episode.hasRuntimeMin {
                            Text(formatLength(seen.words, Int(episode.runtimeMin)))
                                .brand(14, 500)
                                .foregroundStyle(.white.opacity(0.78))
                                .fixedSize()
                        }
                    }
                    if episode.hasOverview, !episode.overview.isEmpty {
                        Text(episode.overview)
                            .brand(14, 400)
                            .foregroundStyle(.white.opacity(0.68))
                            .lineSpacing(4)
                            .lineLimit(2)
                            .frame(maxWidth: 640, alignment: .leading)
                    }
                }
                .padding(.leading, 20)
                .padding(.trailing, 18)
            }
            .padding(.vertical, 18)
            .background(Color.white.opacity(lit ? 0.07 : 0))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hover(id, $0) }
        .animation(.easeOut(duration: 0.14), value: lit)
        .saysItsWords()
    }

    private func progress(_ share: CGFloat) -> some SwiftUI.View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Rectangle().fill(Color.white.opacity(0.3))
                Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, share)))
            }
        }
        .frame(height: 3)
    }

    private func moreLikeSection(_ more: [Tile], width: CGFloat, columns: Int) -> some SwiftUI.View {
        let gap: CGFloat = 18
        let wide = ((width - gap * CGFloat(columns - 1)) / CGFloat(columns)).rounded(.down)
        let box = CGSize(width: wide, height: (wide * 9 / 16).rounded())
        return VStack(alignment: .leading, spacing: 18) {
            Text(macFallbackWord(seen, "title.more_like", "More Like This"))
                .brand(24, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
            LazyVGrid(
                columns: Array(repeating: GridItem(.fixed(wide), spacing: gap, alignment: .top), count: columns),
                alignment: .leading,
                spacing: gap
            ) {
                ForEach(more, id: \.title.rawValue) { tile in
                    Button { shell.go(macTitleAddress(tile.title)) } label: {
                        MacTitleCard(pictures: shell.pictures, tile: tile, box: box)
                    }
                    .buttonStyle(MacCardStyle())
                    .says(tile.name)
                }
            }
        }
    }

    /// Reads one season. Leaving a season or a title cancels nothing that is already on its way, so
    /// the answer is kept only while both are still what the page shows: two series share a season 1,
    /// and the number alone would let the last title's episodes land under this one.
    private func loadSeason(_ detail: TitleDetail, _ number: Int) async {
        episodes = []
        let path = macTitlePath(detail.title)
        if let text = await shell.read("/v1/titles/\(path)/seasons/\(number)"),
           let season = try? Season(serializedBytes: text),
           selectedSeason == number,
           seen.detail?.title == detail.title,
           macShows(detail.title, seen) {
            episodes = season.episodes
        }
    }
}

/// True while the page is on this title, or names no title at all.
@MainActor
func macShows(_ title: TitleKey, _ seen: Seen) -> Bool {
    seen.route?.hasTitle != true || seen.route?.title == title
}

/// A box with one of the brand's corners. `brand.json` asks for a fully round end with a number
/// larger than any button, and SwiftUI's continuous curve draws such a number with a point at each
/// end and a stray tick on its outline, so an end that is fully round is drawn as a half circle.
struct MacRounded: InsettableShape {
    let corner: CGFloat
    private var inset: CGFloat = 0

    init(_ corner: CGFloat) { self.corner = corner }

    func path(in rect: CGRect) -> Path {
        let box = rect.insetBy(dx: inset, dy: inset)
        guard box.width > 0, box.height > 0 else { return Path() }
        let round = min(box.width, box.height) / 2
        let radius = max(0, corner - inset)
        return radius >= round
            ? Path(roundedRect: box, cornerRadius: round, style: .circular)
            : Path(roundedRect: box, cornerRadius: radius, style: .continuous)
    }

    func inset(by amount: CGFloat) -> MacRounded {
        var next = self
        next.inset += amount
        return next
    }
}

/// The one line that parts two things on a page.
struct MacHairline: SwiftUI.View {
    var body: some SwiftUI.View {
        Rectangle()
            .fill(Color.white.opacity(0.12))
            .frame(height: 1)
            .accessibilityHidden(true)
    }
}

extension TitleDetail {
    /// The bundled starter catalogue appends a test-environment note to its generated
    /// description. Only recognize that complete template, never edit editorial copy.
    var macSynopsis: String {
        let starter = "An invented story about \(name)"
        return overview == starter + " that only exists for tests of this server." ? starter + "." : overview
    }
}
