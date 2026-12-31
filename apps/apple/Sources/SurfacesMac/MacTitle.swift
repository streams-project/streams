import Contract
import Ports
import SurfacesShared
import SwiftUI

/// A title's own page: its picture across the window, melting into the page, with everything there is
/// to say and do in one column under it. It has no bar over the picture, only the way back.
struct MacTitleView: SwiftUI.View {
    @Environment(\.macWindowButtons) private var windowButtons
    @Environment(\.accessibilityReduceMotion) private var still
    @Environment(\.displayScale) private var displayScale
    let shell: Shell
    let seen: Seen
    var presentation: MacTitlePresentation? = nil

    private var inPopup: Bool { presentation != nil }

    @State private var selectedSeason: Int?
    @State private var episodes: [Episode] = []
    @State private var inList = false
    @State private var reminded = false
    @State private var rating: Rating?
    @State private var timedOut = false
    @State private var hovered: String?
    /// The title the viewer is saying something is wrong with.
    @State private var reporting: TitleKey?

    var body: some SwiftUI.View {
        ZStack(alignment: .top) {
            Group {
                if let presentation {
                    let detail = seen.detail.flatMap { macShows($0.title, seen) ? $0 : nil }
                    MacTitlePopup(presentation: presentation, title: detail?.name ?? "",
                                  closeWord: macFallbackWord(seen, "say.close", "Close")) {
                        let width = presentation.width
                        let high = width * 9 / 16
                        if let detail {
                            contents(detail, size: CGSize(width: width, height: high), column: width - 2 * MacTitlePresentation.inset)
                                .task(id: detail.title) { await prepare(detail) }
                        } else {
                            waiting.frame(width: width, height: high)
                        }
                    }
                } else {
                    Back.ignoresSafeArea()
                    if let detail = seen.detail, macShows(detail.title, seen) {
                        page(detail)
                    } else {
                        waiting
                    }
                    chrome
                }
            }
            .disabled(reporting != nil)
            .accessibilityHidden(reporting != nil)
            if let reporting {
                MacReportCard(shell: shell, seen: seen, title: reporting) { self.reporting = nil }
            }
        }
    }

    private var chrome: some SwiftUI.View {
        GeometryReader { geo in chrome(margin: macPageMargin(for: geo.size.width)) }
    }

    private func chrome(margin: CGFloat) -> some SwiftUI.View {
        // Beside the window's own buttons, which stay at the physical left on a page of either direction.
        HStack {
            Button { shell.back() } label: {
                Icon("icon_back", 22, tint: .white).modifier(MacDisc(on: false, hovered: hovered == "back"))
            }
            .buttonStyle(.plain)
            .keyboardShortcut(.escape, modifiers: [])
            .onHover { hover("back", $0) }
            .says(macFallbackWord(seen, "common.back", "Back"))
            .accessibilityIdentifier("title.back")
            Spacer()
        }
        .padding(.leading, seen.rtl ? margin : max(margin, windowButtons))
        .padding(.trailing, margin)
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
            let size = geo.size
            let column = min(1080, size.width - macPageMargin(for: size.width) * 2)
            // The whole 16:9 picture where the window has the height for it, and never so much of it
            // that the page under it is out of sight.
            let high = min(size.width * 9 / 16, max(360, size.height * 0.74))

            ScrollView {
                contents(detail, size: CGSize(width: size.width, height: high), column: column)
            }
            .scrollContentBackground(.hidden)
            // A scroll bar with a gutter would take its width from the picture.
            .scrollIndicators(.never)
            // Another title opened from this one starts at its own top.
            .modifier(MacArrival())
            .id(detail.title.rawValue)
            .task(id: detail.title) { await prepare(detail) }
        }
    }

    private func contents(_ detail: TitleDetail, size: CGSize, column: CGFloat) -> some SwiftUI.View {
        VStack(spacing: 0) {
            ZStack(alignment: .bottom) {
                picture(detail, size)

                VStack(alignment: .leading, spacing: inPopup ? 20 : 24) {
                    TitleWordmark(
                        shell.pictures,
                        logoURL: logo(detail.images),
                        title: detail.name,
                        box: inPopup ? CGSize(width: 380, height: 120) : CGSize(width: 420, height: 132),
                        fontSize: inPopup ? 44 : 56,
                        line: inPopup ? 52 : 66,
                        stand: .bottomLeading
                    )
                    .frame(maxWidth: inPopup ? 620 : 820, alignment: .leading)
                    .accessibilityAddTraits(.isHeader)
                    actions(detail)
                }
                .frame(width: column, alignment: .leading)
                .padding(.bottom, inPopup ? 28 : 22)

                if MacTroubleKind.offered(seen) {
                    flag(detail).frame(width: column, alignment: .trailing).padding(.bottom, inPopup ? 30 : 24)
                }
            }
            .frame(height: size.height)

            VStack(alignment: .leading, spacing: inPopup ? 36 : 44) {
                facts(detail, width: column)
                if !detail.seasons.isEmpty { episodesSection(detail) }
                if !detail.moreLikeThis.isEmpty {
                    moreLikeSection(detail.moreLikeThis, width: column, page: size.width)
                }
            }
            .frame(width: column, alignment: .leading)
            .padding(.top, inPopup ? 12 : 6)
            .padding(.bottom, inPopup ? 48 : 56)
        }
        .frame(width: size.width)
    }

    private func prepare(_ detail: TitleDetail) async {
        inList = detail.inList
        reminded = detail.reminderSet
        rating = detail.hasRating ? detail.rating : nil
        episodes = []
        if macIsSeries(detail.title), let first = firstSeason(detail) {
            selectedSeason = first
            await loadSeason(detail, first)
        }
    }

    /// The picture across the window, held by its top because faces are up there, dark on the side the
    /// words are on and the page's own colour before its last row of pixels.
    private func picture(_ detail: TitleDetail, _ size: CGSize) -> some SwiftUI.View {
        let (from, to): (UnitPoint, UnitPoint) = seen.rtl ? (.trailing, .leading) : (.leading, .trailing)
        return ZStack(alignment: .bottom) {
            if let url = wide(detail.images, pixels: inPopup ? pictureWidth(size.width, displayScale) : .max) {
                Art(shell.pictures, url, box: size, fit: macPosterOnly(detail.images) != nil, hold: 0)
                    .frame(width: size.width, height: size.height)
            }
            if inPopup {
                LinearGradient(stops: macEased(Plate, from: 1), startPoint: .bottom, endPoint: .top)
                    .frame(height: size.height * 0.56 + 1)
            } else {
                LinearGradient(stops: macEased(Back, from: 0.80, to: 0.72), startPoint: from, endPoint: to)
                LinearGradient(stops: macEased(Back, from: 1, to: 0.66), startPoint: .bottom, endPoint: .top)
                    .padding(.bottom, -1)
            }
        }
        .frame(width: size.width, height: size.height)
        .accessibilityHidden(true)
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
        let disc: CGFloat = inPopup ? 40 : 44
        return HStack(spacing: 8) {
            if !detail.hasAvailableFrom {
                main("title.play", icon: "icon_play", macFallbackWord(seen, detail.hasResume && detail.resume.positionS > 0 ? "title.resume" : "common.play", "Play")) { play(detail) }
            } else {
                main("title.remind", icon: nil, macFallbackWord(seen, reminded ? "remind.set" : "remind.me", "Remind Me"), on: reminded) {
                    reminded.toggle()
                    shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: reminded, title: detail.title)))))
                }
                let coming = macComingDay(detail.availableFrom.rawValue, language: seen.language)
                if !coming.isEmpty {
                    Text(macFallbackWord(seen, "gate.coming", "{date}").replacingOccurrences(of: "{date}", with: coming))
                        .brand(16, 500)
                        .foregroundStyle(.white.opacity(0.78))
                        .padding(.trailing, 4)
                }
            }

            MacMark(icon: inList ? "icon_check" : "icon_plus", says: macFallbackWord(seen, inList ? "list.added" : "list.add", "My List"), size: disc, keyboard: inPopup) {
                inList.toggle()
                shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: detail.title)))))
            }
            .accessibilityIdentifier("title.list")
            MacThumb(shell: shell, seen: seen, title: detail.title, rating: $rating, size: disc, keyboard: inPopup)
        }
        // What comes up over a disc is over the lettering too.
        .zIndex(1)
    }

    /// Across from the row: something is wrong with this title.
    private func flag(_ detail: TitleDetail) -> some SwiftUI.View {
        Button { reporting = detail.title } label: {
            MacDrawn(drawing: .flag, size: 22).modifier(MacDisc(on: false, hovered: hovered == "report", size: inPopup ? 40 : 44))
        }
        .buttonStyle(.plain)
        .onHover { hover("report", $0) }
        .says(seen.say(MacTroubleKind.heading))
        .help(seen.say(MacTroubleKind.heading))
        .accessibilityIdentifier("title.report")
    }

    /// The hero's own button.
    private func main(_ id: String, icon: String?, _ word: String, on: Bool = false, action: @escaping () -> Void) -> some SwiftUI.View {
        let font: CGFloat = inPopup ? 16 : 17
        return Button(action: action) {
            HStack(spacing: 8) {
                if let icon { Icon(icon, inPopup ? 20 : 24, tint: Back) }
                Text(word).brand(font, 600).foregroundStyle(Back).fixedSize().frame(width: BrandFont.wide(word, font, 600), alignment: .leading)
            }
            .padding(.leading, inPopup || icon == nil ? 28 : 24)
            .padding(.trailing, 28)
            .frame(height: inPopup ? 44 : 48)
            .background(Color(white: hovered == id ? 0.84 : 1), in: MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .onHover { hover(id, $0) }
        .saysItsWords(on: on)
        .accessibilityIdentifier(id)
        .padding(.trailing, 4)
    }

    /// What it is on the leading side, what kind of thing it is on the trailing one.
    private func facts(_ detail: TitleDetail, width: CGFloat) -> some SwiftUI.View {
        let gap: CGFloat = inPopup ? 32 : 40
        let castLine = macCreditLine(macFallbackWord(seen, "title.starring", "Starring: {names}"), names: detail.cast)
        let makerKey = macMakersKey(for: detail.title)
        let makerFallback = macIsSeries(detail.title) ? "Created by: {names}" : "Directed by: {names}"
        let makerLine = macCreditLine(macFallbackWord(seen, makerKey, makerFallback), names: detail.madeBy)
        let hasMeta = !detail.genres.isEmpty || castLine != nil || makerLine != nil
        let main = hasMeta ? (width - gap) * (inPopup ? 0.62 : 0.64) : width
        return HStack(alignment: .top, spacing: gap) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 10) {
                    Text(factWords(detail).joined(separator: " · ")).brand(16, 500).foregroundStyle(.white.opacity(0.78))
                    if detail.hasAge, !detail.age.label.isEmpty {
                        AgeTicket(detail.age, size: inPopup ? 14 : MacBrowseLayout.heroTicketSize(for: BrandFont.scale))
                    }
                }
                .frame(height: 26)

                if detail.hasOverview, !detail.overview.isEmpty {
                    Text(detail.overview)
                        .line(16, 400, high: 26)
                        .foregroundStyle(.white)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(width: main, alignment: .leading)

            if hasMeta {
                VStack(alignment: .leading, spacing: 8) {
                    if !detail.genres.isEmpty {
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(detail.genres, id: \.self) { genre in
                                Text(genre).brand(14, 400).foregroundStyle(.white).frame(height: 24)
                            }
                        }
                    }
                    if let castLine {
                        creditRow(castLine)
                    }
                    if let makerLine {
                        creditRow(makerLine)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private func creditRow(_ credit: MacCreditLine) -> some SwiftUI.View {
        (Text(credit.prefix).foregroundStyle(Muted)
            + Text(credit.names).foregroundStyle(.white)
            + Text(credit.suffix).foregroundStyle(Muted))
            .line(14, 400, high: 22)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func factWords(_ detail: TitleDetail) -> [String] {
        var words: [String] = []
        if detail.hasYear { words.append(number(Int(detail.year))) }
        if !detail.seasons.isEmpty {
            words.append(seen.words.counted("title.season", detail.seasons.count))
        } else if detail.hasRuntimeMin {
            words.append(macLength(seen, Int(detail.runtimeMin)))
        }
        return words.filter { !$0.isEmpty }
    }

    private func heading(_ words: String) -> some SwiftUI.View {
        Text(words)
            .brand(24, 500)
            .foregroundStyle(.white)
            .lineLimit(1)
            .frame(height: 29.5)
            .accessibilityAddTraits(.isHeader)
    }

    private func episodesSection(_ detail: TitleDetail) -> some SwiftUI.View {
        let season = selectedSeason ?? firstSeason(detail) ?? 1
        return VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 16) {
                heading(macFallbackWord(seen, "title.episodes_more", "Episodes"))
                Spacer(minLength: 0)
                if detail.seasons.count > 1 { seasonMenu(detail, season: season) }
            }
            if !episodes.isEmpty {
                VStack(spacing: 0) {
                    ForEach(episodes, id: \.number) { episode in
                        MacHairline()
                        episodeRow(episode, of: detail, season: season)
                    }
                    MacHairline()
                }
            }
        }
    }

    private func seasonWord(_ season: Int) -> String {
        macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", season)
    }

    private func seasonMenu(_ detail: TitleDetail, season: Int) -> some SwiftUI.View {
        // As wide as the longest of them, so it does not move when another is picked.
        let long = detail.seasons.map { BrandFont.wide(seasonWord(Int($0.number)), 15, 500) }.max() ?? 0
        return Menu {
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
            HStack(spacing: 4) {
                Text(seasonWord(season)).brand(15, 500).foregroundStyle(.white).fixedSize().frame(width: long, alignment: .leading)
                Icon("icon_caret_down", 24, tint: .white)
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 40)
            .background(MacOverPicture.opacity(hovered == "season" ? 0.6 : 0.4), in: MacRounded(Corner.button))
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

    private func episodeRow(_ episode: Episode, of detail: TitleDetail, season: Int) -> some SwiftUI.View {
        let id = "episode-\(episode.number)"
        let box = inPopup ? CGSize(width: 136, height: 76.5) : CGSize(width: 176, height: 99)
        let stills = inPopup ? episode.images.filter { $0.role == .still } : []
        let pictures = stills.isEmpty ? episode.images : stills
        let hasStill = wide(pictures) != nil

        return Button {
            shell.go("\(macWatchAddress(detail.title))/\(season)/\(episode.number)")
        } label: {
            HStack(spacing: 0) {
                Text(number(Int(episode.number)))
                    .brand(22, 500)
                    .foregroundStyle(Muted)
                    .monospacedDigit()
                    .frame(width: inPopup ? 48 : 58)

                if hasStill {
                    ZStack(alignment: .bottom) {
                        Raised
                        Art(shell.pictures, images: pictures, box: box, fit: inPopup && macPosterOnly(pictures) != nil)
                        if episode.hasPercent, episode.percent > 0 { progress(CGFloat(episode.percent) / 100) }
                    }
                    .frame(width: box.width, height: box.height)
                    .clipShape(MacRounded(inPopup ? Corner.card : Corner.field))
                    .padding(.trailing, inPopup ? 16 : 20)
                }

                VStack(alignment: .leading, spacing: inPopup ? 4 : 6) {
                    HStack(spacing: 20) {
                        Text(episode.name).brand(16, 600).foregroundStyle(.white).lineLimit(1)
                        Spacer(minLength: 0)
                        if episode.hasRuntimeMin {
                            Text(macLength(seen, Int(episode.runtimeMin))).brand(14, 400).foregroundStyle(Muted).fixedSize()
                        }
                    }
                    .frame(height: 20)
                    if episode.hasOverview, !episode.overview.isEmpty {
                        Text(episode.overview)
                            .line(14, 400, high: 20)
                            .foregroundStyle(Muted)
                            .lineLimit(2)
                            .frame(maxWidth: inPopup ? 560 : 640, alignment: .leading)
                    }
                }
            }
            .frame(minHeight: box.height)
            .padding(.vertical, inPopup ? 16 : 18)
            .padding(.trailing, inPopup ? 16 : 18)
            .background(Color.white.opacity(hovered == id ? 0.1 : 0))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hover(id, $0) }
        .saysItsWords()
    }

    private func progress(_ share: CGFloat) -> some SwiftUI.View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Rectangle().fill(Color.white.opacity(0.16))
                Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, share)))
            }
        }
        .frame(height: 4)
    }

    private func moreLikeSection(_ more: [Tile], width: CGFloat, page: CGFloat) -> some SwiftUI.View {
        let (across, gap): (CGFloat, CGFloat) = (inPopup ? 3 : 4, 16)
        let wide = (width - gap * (across - 1)) / across
        let box = CGSize(width: wide, height: wide * 9 / 16)
        let rows = stride(from: 0, to: more.count, by: Int(across)).map { Array(more[$0..<min($0 + Int(across), more.count)]) }
        return VStack(alignment: .leading, spacing: 16) {
            heading(macFallbackWord(seen, "title.more_like", "More Like This"))
            VStack(alignment: .leading, spacing: gap) {
                ForEach(rows, id: \.first?.title.rawValue) { row in
                    HStack(spacing: gap) {
                        ForEach(row, id: \.title.rawValue) { tile in
                            let id = tile.title.rawValue
                            Button {
                                if let presentation { presentation.related(tile.title) }
                                else { shell.go(macTitleAddress(tile.title)) }
                            } label: {
                                MacTileFace(pictures: shell.pictures, tile: tile, box: box, page: page)
                                    .overlay { MacRounded(Corner.card + 4).strokeBorder(Color.white.opacity(hovered == id ? 1 : 0), lineWidth: 2).padding(-4) }
                                    .scaleEffect(hovered == id && !still ? 1.03 : 1)
                                    .animation(still ? nil : .easeOut(duration: 0.16), value: hovered == id)
                            }
                            .buttonStyle(.plain)
                            .onHover { hover(id, $0) }
                            .says(tile.name)
                        }
                    }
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
            : Path(roundedRect: box, cornerRadius: radius, style: .circular)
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

/// A localized credit line split around `{names}` so the label is muted and the names are white.
struct MacCreditLine: Equatable {
    let prefix: String
    let names: String
    let suffix: String
}

/// The string key for a title's makers (`title.created_by` for series, `title.directed_by` for films).
func macMakersKey(for title: TitleKey) -> String {
    macIsSeries(title) ? "title.created_by" : "title.directed_by"
}

/// Format a credit template (`"Starring: {names}"`) with trimmed non-empty names joined by `", "`.
func macCreditLine(_ template: String, names: [String]) -> MacCreditLine? {
    let joined = names
        .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
        .filter { !$0.isEmpty }
        .joined(separator: ", ")
    guard !joined.isEmpty else { return nil }
    if let range = template.range(of: "{names}") {
        return MacCreditLine(
            prefix: String(template[..<range.lowerBound]),
            names: joined,
            suffix: String(template[range.upperBound...])
        )
    }
    return MacCreditLine(prefix: "", names: joined, suffix: "")
}

/// A page that has just been opened fades in from its own ground, in the time the web's sheet and the
/// desktop window's painter take over it.
private struct MacArrival: ViewModifier {
    @State private var here = false

    func body(content: Content) -> some SwiftUI.View {
        content
            .opacity(here ? 1 : 0)
            .onAppear { withAnimation(.linear(duration: 0.117)) { here = true } }
    }
}
