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
    @State private var hoveredEpisode: Int?
    @State private var hoveredMore: String?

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
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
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
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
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
            let margin = macPageMargin(for: geo.size.width)
            let wideLayout = geo.size.width >= 940
            let contentWidth = min(1120, max(480, geo.size.width - margin * 2))
            let heroHeight = min(max((contentWidth * 9.0 / 16.0 * 0.62).rounded(), wideLayout ? 340 : 250), 440)
            let heroShape = RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)

            ZStack(alignment: .top) {
                // Subtle atmospheric backdrop bleed fading gently into cinema darkness
                if let url = wide(detail.images) {
                    Art(shell.pictures, url, box: CGSize(width: geo.size.width, height: 420))
                        .frame(width: geo.size.width, height: 420)
                        .opacity(0.18)
                        .blur(radius: 26)
                        .mask(
                            LinearGradient(
                                colors: [Color.white, Color.clear],
                                startPoint: .top,
                                endPoint: .bottom
                            )
                        )
                        .ignoresSafeArea()
                        .accessibilityHidden(true)
                }

                ScrollView {
                    VStack(alignment: .leading, spacing: 28) {
                        // Cinema hero banner with floating circular Back button
                        ZStack(alignment: .bottomLeading) {
                            ZStack {
                                heroShape.fill(Plate)
                                if let url = wide(detail.images) {
                                    Art(shell.pictures, url, box: CGSize(width: contentWidth, height: heroHeight))
                                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                                }
                                LinearGradient(
                                    stops: [
                                        .init(color: Color.black.opacity(0.86), location: 0.0),
                                        .init(color: Color.black.opacity(0.36), location: 0.50),
                                        .init(color: Color.clear, location: 1.0),
                                    ],
                                    startPoint: seen.rtl ? .trailing : .leading,
                                    endPoint: seen.rtl ? .leading : .trailing
                                )
                                LinearGradient(
                                    colors: [Color.clear, Color.black.opacity(0.76)],
                                    startPoint: .center,
                                    endPoint: .bottom
                                )
                            }
                            .frame(height: heroHeight)
                            .clipShape(heroShape)
                            .overlay(heroShape.stroke(Color.white.opacity(0.08), lineWidth: 1))

                            // Floating circular back control (matching desktop detail modal)
                            VStack {
                                HStack {
                                    Button { shell.back() } label: {
                                        Icon("icon_back", 16, tint: .white)
                                            .frame(width: 36, height: 36)
                                            .background(Color.black.opacity(0.62), in: Circle())
                                            .overlay(Circle().stroke(Color.white.opacity(0.18), lineWidth: 1))
                                    }
                                    .buttonStyle(.plain)
                                    .keyboardShortcut(.escape, modifiers: [])
                                    .says(macFallbackWord(seen, "common.back", "Back"))
                                    .accessibilityIdentifier("title.back")
                                    Spacer()
                                }
                                .padding(18)
                                Spacer()
                            }

                            VStack(alignment: .leading, spacing: 16) {
                                TitleWordmark(
                                    shell.pictures,
                                    logoURL: logo(detail.images),
                                    title: detail.name,
                                    box: CGSize(width: wideLayout ? 360 : 260, height: wideLayout ? 108 : 76),
                                    fontSize: wideLayout ? 38 : 30
                                )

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
                                                Icon("icon_play", 17, tint: Back)
                                                Text(macFallbackWord(seen, detail.hasResume ? "title.resume" : "common.play", detail.hasResume ? "Resume" : "Play"))
                                                    .brand(15, 700)
                                                    .foregroundStyle(Back)
                                            }
                                            .padding(.horizontal, 24)
                                            .frame(height: 44)
                                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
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
                                            .padding(.horizontal, 20)
                                            .frame(height: 44)
                                            .background(reminded ? Color.white : Accent, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
                                        }
                                        .buttonStyle(.plain)
                                        .saysItsWords(on: reminded)
                                    }

                                    // Circular outlined desktop detail action controls (`07-desktop-detail-modal.md`)
                                    Button {
                                        inList.toggle()
                                        shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: detail.title)))))
                                    } label: {
                                        Icon(inList ? "icon_check" : "icon_plus", 18, tint: .white)
                                            .frame(width: 42, height: 42)
                                            .background(Color(white: 0.16, opacity: 0.72), in: Circle())
                                            .overlay(Circle().stroke(Color.white.opacity(inList ? 0.9 : 0.45), lineWidth: 1.5))
                                    }
                                    .buttonStyle(.plain)
                                    .says(macFallbackWord(seen, inList ? "list.added" : "list.add", inList ? "In My List" : "My List"), state: inList ? macFallbackWord(seen, "settings.on", "On") : "")

                                    reactionButton(detail.title, .down, "icon_thumb_down", "icon_thumb_down_filled", macFallbackWord(seen, "player.down", "Not for me"))
                                    reactionButton(detail.title, .up, "icon_thumb_up", "icon_thumb_up_filled", macFallbackWord(seen, "player.up", "I like this"))
                                    reactionButton(detail.title, .love, "icon_love", "icon_love_filled", macFallbackWord(seen, "player.love", "Love this!"))
                                }
                            }
                            .padding(wideLayout ? 34 : 24)
                            .frame(maxWidth: 640, alignment: .leading)
                        }

                        // Two-column desktop metadata grid (`07-desktop-detail-modal.md`)
                        Group {
                            if wideLayout {
                                HStack(alignment: .top, spacing: 36) {
                                    metadataLeft(detail, isSeries: isSeries)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                    metadataRight(detail)
                                        .frame(width: 260, alignment: .leading)
                                }
                            } else {
                                VStack(alignment: .leading, spacing: 14) {
                                    metadataLeft(detail, isSeries: isSeries)
                                    metadataRight(detail)
                                }
                            }
                        }
                        .padding(.horizontal, 4)

                        // Episodes section matching founder's two-column modern rounded-rect reference
                        if isSeries, !detail.seasons.isEmpty {
                            episodesSection(detail: detail, path: path, wideLayout: wideLayout)
                        }

                        // More Like This
                        if !detail.moreLikeThis.isEmpty {
                            moreLikeSection(detail.moreLikeThis)
                        }
                    }
                    .frame(maxWidth: contentWidth, alignment: .leading)
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, margin)
                    .padding(.top, 10)
                    .padding(.bottom, 44)
                }
                .scrollContentBackground(.hidden)
            }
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

    private func metadataLeft(_ detail: TitleDetail, isSeries: Bool) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                if detail.hasYear {
                    Text(number(Int(detail.year)))
                        .brand(14, 500)
                        .foregroundStyle(Color.white.opacity(0.75))
                }
                if isSeries && !detail.seasons.isEmpty {
                    Text("•").brand(14, 500).foregroundStyle(.white.opacity(0.35))
                    let seasonsWord = seen.words.counted("title.season", detail.seasons.count)
                    let fallback = detail.seasons.count == 1 ? "1 Season" : "\(detail.seasons.count) Seasons"
                    Text(seasonsWord.isEmpty ? fallback : seasonsWord)
                        .brand(14, 500)
                        .foregroundStyle(Color.white.opacity(0.75))
                } else if detail.hasRuntimeMin {
                    Text("•").brand(14, 500).foregroundStyle(.white.opacity(0.35))
                    Text(formatLength(seen.words, Int(detail.runtimeMin)))
                        .brand(14, 500)
                        .foregroundStyle(Color.white.opacity(0.75))
                }
                if detail.hasAge, !detail.age.label.isEmpty {
                    Text(detail.age.label)
                        .brand(11, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 3)
                        .background(Color.white.opacity(0.14), in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous))
                }
            }

            if detail.hasOverview, !detail.overview.isEmpty {
                Text(detail.overview)
                    .brand(15, 400)
                    .foregroundStyle(.white.opacity(0.90))
                    .lineSpacing(4)
                    .lineLimit(4)
            }
        }
    }

    private func metadataRight(_ detail: TitleDetail) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            if !detail.genres.isEmpty {
                (Text(macFallbackWord(seen, "title.genres", "Genres") + ": ")
                    .font(BrandFont.of(13, 500))
                    .foregroundStyle(Muted)
                + Text(detail.genres.joined(separator: ", "))
                    .font(BrandFont.of(13, 500))
                    .foregroundStyle(.white.opacity(0.9)))
                .lineSpacing(3)
            }
            if detail.hasAge, !detail.age.label.isEmpty {
                (Text(macFallbackWord(seen, "title.maturity", "Maturity") + ": ")
                    .font(BrandFont.of(13, 500))
                    .foregroundStyle(Muted)
                + Text(detail.age.label)
                    .font(BrandFont.of(13, 500))
                    .foregroundStyle(.white.opacity(0.9)))
                .lineSpacing(3)
            }
        }
    }

    private func episodesSection(detail: TitleDetail, path: String, wideLayout: Bool) -> some SwiftUI.View {
        let seasons = detail.seasons
        let activeSeason = selectedSeason ?? seasons.first.map { Int($0.number) } ?? 1

        return VStack(alignment: .leading, spacing: 18) {
            Divider().overlay(Color.white.opacity(0.08))

            if wideLayout {
                HStack(alignment: .top, spacing: 36) {
                    // Left architectural season selector (`8pt` rounded rows matching reference)
                    VStack(alignment: .leading, spacing: 6) {
                        Text(macFallbackWord(seen, "title.episodes_more", "Episodes"))
                            .brand(20, 700)
                            .foregroundStyle(.white)
                            .padding(.bottom, 8)
                            .accessibilityAddTraits(.isHeader)

                        ForEach(seasons, id: \.number) { s in
                            let num = Int(s.number)
                            let chosen = activeSeason == num
                            Button {
                                selectedSeason = num
                                Task { await loadSeason(detail, num) }
                            } label: {
                                HStack {
                                    Text(macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", num))
                                        .brand(14, chosen ? 600 : 500)
                                        .foregroundStyle(chosen ? .white : .white.opacity(0.68))
                                    Spacer()
                                    if s.episodeCount > 0 {
                                        Text(number(Int(s.episodeCount)))
                                            .brand(12, 500)
                                            .foregroundStyle(chosen ? .white.opacity(0.85) : Muted)
                                    }
                                }
                                .padding(.horizontal, 14)
                                .frame(height: 40)
                                .background(
                                    chosen ? Color.white.opacity(0.14) : Color.clear,
                                    in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous)
                                )
                            }
                            .buttonStyle(.plain)
                            .saysItsWords(on: chosen)
                        }
                    }
                    .frame(width: 224, alignment: .leading)

                    // Right episode list with modern 10pt rounded thumbnails & concentric focus ring
                    VStack(spacing: 14) {
                        ForEach(episodes, id: \.number) { ep in
                            episodeRow(ep, path: path, seasonNum: activeSeason, thumbSize: CGSize(width: 214, height: 120))
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
            } else {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Text(macFallbackWord(seen, "title.episodes_more", "Episodes"))
                            .brand(20, 700)
                            .foregroundStyle(.white)
                        Spacer()
                        Picker("", selection: Binding(
                            get: { activeSeason },
                            set: { next in selectedSeason = next; Task { await loadSeason(detail, next) } }
                        )) {
                            ForEach(seasons, id: \.number) { s in
                                Text(macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", Int(s.number))).tag(Int(s.number))
                            }
                        }
                        .frame(width: 160)
                    }

                    ForEach(episodes, id: \.number) { ep in
                        episodeRow(ep, path: path, seasonNum: activeSeason, thumbSize: CGSize(width: 164, height: 92))
                    }
                }
            }
        }
    }

    private func episodeRow(_ ep: Episode, path: String, seasonNum: Int, thumbSize: CGSize) -> some SwiftUI.View {
        let epNum = Int(ep.number)
        let isHovered = hoveredEpisode == epNum
        let thumbShape = RoundedRectangle(cornerRadius: Corner.card, style: .continuous)
        let focusRadius = isHovered && Corner.card > 0 ? Corner.card + 2 : Corner.card

        return Button {
            shell.go("\(macWatchAddress(seen.detail?.title ?? TitleKey()))/\(seasonNum)/\(ep.number)")
        } label: {
            HStack(alignment: .top, spacing: 18) {
                ZStack(alignment: .bottomLeading) {
                    ZStack {
                        thumbShape.fill(Raised)
                        if let url = wide(ep.images) ?? tall(ep.images) {
                            Art(shell.pictures, url, box: thumbSize)
                                .frame(width: thumbSize.width, height: thumbSize.height)
                        }
                        LinearGradient(
                            colors: [Color.clear, Color.black.opacity(0.62)],
                            startPoint: .center,
                            endPoint: .bottom
                        )
                        if isHovered {
                            Circle()
                                .fill(Color.black.opacity(0.55))
                                .frame(width: 42, height: 42)
                                .overlay(Circle().stroke(Color.white.opacity(0.85), lineWidth: 1.5))
                                .overlay(Icon("icon_play", 16, tint: .white))
                        }
                    }
                    .frame(width: thumbSize.width, height: thumbSize.height)
                    .clipShape(thumbShape)

                    VStack(alignment: .leading, spacing: 0) {
                        let epWord = seen.say("title.episode")
                        let epLabel = epWord.isEmpty
                            ? "Episode \(number(epNum))"
                            : epWord.fill("n", ep.number)
                        Text(epLabel)
                            .brand(12, 600)
                            .foregroundStyle(.white.opacity(0.92))
                            .padding(.horizontal, 10)
                            .padding(.bottom, ep.hasPercent && ep.percent > 0 ? 7 : 8)

                        if ep.hasPercent, ep.percent > 0 {
                            let pct = ep.percent
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    Rectangle().fill(Color.white.opacity(0.26))
                                    Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, CGFloat(pct) / 100.0)))
                                }
                            }
                            .frame(height: 3)
                        }
                    }
                }
                .frame(width: thumbSize.width, height: thumbSize.height)
                .clipShape(thumbShape)
                .overlay(
                    RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                        .stroke(isHovered ? Color.white : Color.white.opacity(0.08), lineWidth: isHovered ? 2 : 1)
                        .padding(isHovered ? -2 : 0)
                )

                VStack(alignment: .leading, spacing: 6) {
                    Text(ep.name)
                        .brand(16, 700)
                        .foregroundStyle(.white)
                        .lineLimit(1)

                    if ep.hasOverview, !ep.overview.isEmpty {
                        Text(ep.overview)
                            .brand(13.5, 400)
                            .foregroundStyle(Muted)
                            .lineSpacing(3)
                            .lineLimit(3)
                    }

                    if ep.hasRuntimeMin {
                        Text("(\(formatLength(seen.words, Int(ep.runtimeMin))))")
                            .brand(12, 500)
                            .foregroundStyle(Muted.opacity(0.85))
                            .padding(.top, 2)
                    }
                }
                .padding(.top, 4)

                Spacer(minLength: 0)
            }
            .padding(10)
            .background(
                isHovered ? Color.white.opacity(0.06) : Color.clear,
                in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredEpisode = hovering ? epNum : (hoveredEpisode == epNum ? nil : hoveredEpisode)
        }
        .saysItsWords()
    }

    private func moreLikeSection(_ more: [Tile]) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            Divider().overlay(Color.white.opacity(0.08))
            Text(macFallbackWord(seen, "title.more_like", "More Like This"))
                .brand(20, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            let cols = [GridItem(.adaptive(minimum: 200, maximum: 260), spacing: 14)]
            LazyVGrid(columns: cols, spacing: 16) {
                ForEach(more, id: \.title.rawValue) { tile in
                    let isHovered = hoveredMore == tile.title.rawValue
                    let shape = RoundedRectangle(cornerRadius: Corner.card, style: .continuous)
                    let focusRadius = isHovered && Corner.card > 0 ? Corner.card + 2 : Corner.card
                    Button {
                        shell.go(macTitleAddress(tile.title))
                    } label: {
                        VStack(alignment: .leading, spacing: 7) {
                            ZStack {
                                shape.fill(Plate)
                                Text(String(tile.name.prefix(2)).uppercased())
                                    .brand(20, 800)
                                    .foregroundStyle(Muted.opacity(0.45))
                                if let url = wide(tile.images) ?? tall(tile.images) {
                                    Art(shell.pictures, url, box: CGSize(width: 240, height: 135))
                                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                                }
                            }
                            .aspectRatio(16 / 9, contentMode: .fit)
                            .clipShape(shape)
                            .overlay(
                                RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                                    .stroke(isHovered ? Color.white : Color.white.opacity(0.08), lineWidth: isHovered ? 2 : 1)
                                    .padding(isHovered ? -2 : 0)
                            )
                            Text(tile.name)
                                .brand(13, 600)
                                .foregroundStyle(isHovered ? .white : .white.opacity(0.88))
                                .lineLimit(1)
                        }
                    }
                    .buttonStyle(.plain)
                    .onHover { hovering in
                        hoveredMore = hovering ? tile.title.rawValue : (hoveredMore == tile.title.rawValue ? nil : hoveredMore)
                    }
                    .says(tile.name)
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
                .frame(width: 42, height: 42)
                .background(Color(white: 0.16, opacity: 0.72), in: Circle())
                .overlay(Circle().stroke(active ? Accent : Color.white.opacity(0.45), lineWidth: 1.5))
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
