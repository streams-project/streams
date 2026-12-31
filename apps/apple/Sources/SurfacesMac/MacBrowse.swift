import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// The hero and the rows under it, at the sizes the web's sheet gives them.
struct MacBrowseLayout {
    /// AgeTicket applies the language scale before it decides whether to cut the notches.
    static func heroTicketSize(for scale: CGFloat) -> CGFloat {
        max(14, AgeTicket.notchFrom / scale)
    }

    /// Between a row's name and its tiles: the gap, then the air the tiles keep above and below them.
    static let nameGap: CGFloat = 10
    static let tileAir: CGFloat = 4
    static let rowGap: CGFloat = 32
    /// A Top 10 poster's height for a width of one: the desktop window's `RANKED_HIGH`.
    static let posterHigh: CGFloat = 178.8 / 125.1

    let page: CGSize
    let margin: CGFloat
    let gap: CGFloat = 8
    let across: Int
    let tile: CGSize
    /// A search's own titles across, the space between two lines of them, and their size: one fewer
    /// than a row from 1600 up. The desktop window's `sizes::found`.
    let found: (across: Int, between: CGFloat, tile: CGSize)
    let hero: CGSize
    let heroMost: CGFloat
    let heroTop: CGFloat
    let heroFoot: CGFloat
    let heroInset: CGFloat
    let rowName: (size: CGFloat, high: CGFloat)
    let story: (size: CGFloat, high: CGFloat)

    /// The strip under the bar with a page's name in it. `HEAD_HIGH` in the desktop window's sizes.
    static let headHigh: CGFloat = 52
    /// The strip on this page, or nothing.
    let head: CGFloat

    init(page: CGSize, head: CGFloat = 0) {
        self.page = page
        self.head = head
        let wide = page.width
        margin = macPageMargin(for: wide)
        across = wide < 1280 ? 4 : wide < 1600 ? 5 : wide < 1920 ? 6 : 7
        let width = max(0, wide - 2 * margin)
        let tileWide = max(0, (width - gap * CGFloat(across - 1)) / CGFloat(across))
        tile = CGSize(width: tileWide, height: tileWide * 0.5614)
        let many = wide < 1280 ? 4 : wide < 1920 ? 5 : 6
        let foundWide = max(0, (width - gap * CGFloat(many - 1)) / CGFloat(many))
        found = (many, wide < 1280 ? 16 : wide < 1920 ? 20 : 24, CGSize(width: foundWide, height: foundWide * 0.5614))

        heroTop = wide < 1280 ? 6 : wide < 1920 ? 8 : 12
        heroFoot = wide < 1280 ? 26 : wide < 1600 ? 36 : 32
        heroInset = wide < 1600 ? 36 : 40
        rowName = wide < 1280 ? (18, 23) : (24, 30.5)
        story = wide < 1280 ? (18, 27) : wide < 1920 ? (20, 28) : (24, 30)
        // The first row's name and the tops of its tiles stay in the window.
        heroMost = max(360, page.height - macChromeHeight - heroTop - heroFoot - rowName.high - Self.nameGap - Self.tileAir - 64)
        hero = CGSize(width: width, height: min(width * 741 / 1616, max(360, heroMost - head)))
    }
}

@MainActor
func macScreenHere(_ seen: Seen) -> Bool {
    guard let screen = seen.screen else { return false }
    let wanted: ScreenName? = switch seen.route?.target {
    case .home: .home
    case .kidsHome: .kids
    default: seen.route.flatMap { $0.hasScreen ? $0.screen : nil }
    }
    if let routePath = seen.route?.screenPath {
        if let origin = seen.screenOrigin {
            guard origin.path == routePath,
                  origin.profile == seen.active,
                  origin.scope == seen.scope
            else { return false }
        } else if wanted == .genre, seen.route?.hasGenre == true, !(seen.route?.genre.isEmpty ?? true) {
            // Multiple genre pages share `ScreenName.genre`, so a body without its originating
            // address cannot be matched to the active heading.
            return false
        }
    }
    return wanted == nil || screen.name == wanted
}

struct MacBrowseView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    private static let page = "page"
    @State private var hoveredHero: String?
    @State private var timedOut = false
    @State private var extraSections: [Contract.Section] = []
    @State private var nextCursor: String?
    @State private var loadingMore = false
    @State private var pagedScreenKey: String = ""
    /// A tile lacks the year, duration and age mark. Fetch them once per featured title.
    @State private var heroDetail: TitleDetail?
    /// Core skips `ScreenName::Games`; this view fetches `/v1/screens/games` directly.
    @State private var gamesScreen: Screen?
    @State private var gamesFailed = false
    @State private var gamesRetry = 0
    @State private var genresOpen = false
    @State private var genreHovered: String?
    /// More genres stand below the ones the open list shows.
    @State private var genresBelow = false
    @FocusState private var genreAt: String?
    /// The keys have moved in the list, so it shows where they stand.
    @State private var genreKeyed = false
    /// Vertical travel direction for ahead-of-viewport card prefetching.
    @State private var scrollingDown = true
    @State private var lastScrollDown: CGFloat = 0

    var body: some SwiftUI.View {
        let isGames = seen.route?.screen == .games
        let activeScreen: Screen? = isGames ? gamesScreen : (macScreenHere(seen) ? seen.screen : nil)
        let screenMatches = activeScreen != nil || (isGames && gamesFailed)
        let baseSections = activeScreen?.sections ?? []
        let allSections = baseSections + extraSections
        let hero = allSections.first(where: { $0.kind == .hero })?.tiles.first
        let rows = allSections.filter {
            $0.kind != .hero && (!$0.tiles.isEmpty || ($0.kind == .notice && $0.hasNotice))
        }
        let isMine = seen.route?.screen == .mine || seen.route?.screen == .myList
        let routeKey = "\(seen.route?.target.word ?? "")-\(seen.route?.screen.word ?? "")-\(seen.route?.genre ?? "")-\(activeScreen?.name.word ?? "")"

        Group {
            if !screenMatches {
                Group {
                    if timedOut {
                        VStack(spacing: 16) {
                            Text(macFallbackWord(seen, "problem.offline.help", "Check your connection and try again."))
                                .line(16, 400, high: 20)
                                .foregroundStyle(Muted)
                                .multilineTextAlignment(.center)
                                .frame(maxWidth: 437)
                            Button {
                                timedOut = false
                                if isGames {
                                    gamesFailed = false
                                    gamesScreen = nil
                                    gamesRetry += 1
                                } else {
                                    shell.retry()
                                }
                            } label: {
                                Text(macFallbackWord(seen, "problem.retry", "Try Again"))
                                    .brand(15, 500)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 20)
                                    .frame(minWidth: 180, minHeight: 42)
                                    .background(Raised, in: MacRounded(Corner.button))
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }
                        .padding(.horizontal, 36)
                        .padding(.top, 208)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                    } else {
                        MacWaitingBrowse(withHero: !isMine && !isGames)
                            .accessibilityLabel(macFallbackWord(seen, "say.loading", "Loading"))
                    }
                }
                .task(id: routeKey) {
                    timedOut = false
                    try? await Task.sleep(nanoseconds: 8_000_000_000)
                    if !macScreenHere(seen) { timedOut = true }
                }
            } else if isMine && hero == nil && rows.isEmpty {
                Text(macFallbackWord(seen, "mine.empty", "Nothing saved yet."))
                    .line(16, 400, high: 20)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 437)
                    .padding(.horizontal, 36)
                    .padding(.top, 96)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            } else if hero == nil && rows.isEmpty {
                VStack(spacing: 16) {
                    Text(macFallbackWord(seen, "error.page_refused", "This page is not available on this profile."))
                        .line(16, 400, high: 20)
                        .foregroundStyle(Muted)
                        .multilineTextAlignment(.center)
                        .frame(maxWidth: 437)
                    Button {
                        if isGames {
                            gamesFailed = false
                            gamesScreen = nil
                            gamesRetry += 1
                        } else {
                            shell.retry()
                        }
                    } label: {
                        Text(macFallbackWord(seen, "problem.retry", "Try Again"))
                            .brand(15, 500)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 20)
                            .frame(minWidth: 180, minHeight: 42)
                            .background(Raised, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
                .padding(.horizontal, 36)
                .padding(.top, 208)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            } else {
                GeometryReader { geo in
                    let over = macOver(seen.nav, screen: activeScreen?.name, genre: seen.route?.genre ?? "")
                    let genres = over.map { macGenres(seen.nav, of: $0.screen) } ?? []
                    let layout = MacBrowseLayout(page: geo.size, head: over == nil ? 0 : MacBrowseLayout.headHigh)

                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            if let over { pageHead(over, genres: genres, layout: layout) }
                            if let hero {
                                heroCard(hero, layout: layout)
                                    .padding(.top, layout.heroTop)
                                    .padding(.horizontal, layout.margin)
                                    .padding(.bottom, layout.heroFoot)
                                    .task(id: hero.title.rawValue) { await readHero(hero.title) }
                            } else if over != nil {
                                Color.clear.frame(height: MacBrowseLayout.rowGap)
                            }
                            ForEach(Array(rows.enumerated()), id: \.element.id) { index, section in
                                if section.kind == .notice && section.hasNotice {
                                    noticeCard(section.notice, layout: layout)
                                } else {
                                    let ahead = scrollingDown
                                        ? Array(rows.dropFirst(index + 1).lazy.filter {
                                            $0.kind != .notice && $0.kind != .ranked
                                        }.prefix(3))
                                        : Array(rows.prefix(index).reversed().lazy.filter {
                                            $0.kind != .notice && $0.kind != .ranked
                                        }.prefix(3))
                                    MacRow(shell: shell, seen: seen, section: section, layout: layout,
                                           nextTiles: ahead.flatMap { $0.tiles.prefix(layout.across) })
                                }
                            }
                        }
                        .overlay(alignment: .topLeading) {
                            if genresOpen, let over { genreList(genres, over: over, layout: layout) }
                        }
                        .padding(.top, macChromeHeight + (hero == nil && over == nil ? MacBrowseLayout.rowGap : 0))
                        .background(alignment: .top) {
                            if let hero {
                                // Behind the bar and down to a fifth above the card's foot. It is
                                // part of the page, so it leaves with the card.
                                MacHeroGlow(pictures: shell.pictures, url: wide(hero.images))
                                    .frame(height: macChromeHeight + layout.head + layout.heroTop + layout.hero.height * 0.8)
                            }
                        }
                        .background {
                            GeometryReader { inner in
                                let minY = inner.frame(in: .named(Self.page)).minY
                                let down = max(0, -minY)
                                let needMore = macShouldLoadMoreRows(
                                    contentHeight: inner.size.height,
                                    scrolledDown: down,
                                    viewportHeight: geo.size.height
                                )
                                Color.clear
                                    .preference(key: MacScrolled.self, value: minY < -8)
                                    .onChange(of: down) { _, next in
                                        let delta = next - lastScrollDown
                                        if abs(delta) > 8 {
                                            scrollingDown = delta > 0
                                            lastScrollDown = next
                                        }
                                    }
                                    .onChange(of: needMore, initial: true) { _, near in
                                        if near { Task { await loadMore(activeScreen: activeScreen) } }
                                    }
                                    .onChange(of: nextCursor) { _, _ in
                                        if needMore { Task { await loadMore(activeScreen: activeScreen) } }
                                    }
                            }
                        }
                    }
                    .coordinateSpace(.named(Self.page))
                    .scrollContentBackground(.hidden)
                    .scrollIndicators(.never)
                    .background(Back)
                }
            }
        }
        .onChange(of: routeKey) { _, _ in genresOpen = false }
        .onChange(of: "\(routeKey)|\(activeScreen?.cursor ?? "")", initial: true) { _, key in
            guard pagedScreenKey != key else { return }
            pagedScreenKey = key
            extraSections = []
            loadingMore = false
            nextCursor = (activeScreen?.hasCursor == true && !(activeScreen?.cursor.isEmpty ?? true))
                ? activeScreen?.cursor
                : nil
        }
        .task(id: "\(isGames)-\(seen.active ?? "")-\(gamesRetry)") {
            guard isGames else {
                gamesScreen = nil
                gamesFailed = false
                return
            }
            gamesFailed = false
            if let raw = await shell.read("/v1/screens/games"),
               let decoded = try? Screen(serializedBytes: raw) {
                guard !Task.isCancelled else { return }
                gamesScreen = decoded
            } else if !Task.isCancelled {
                gamesScreen = nil
                gamesFailed = true
            }
        }
    }

    /// The website's `.page-head`: the page's name, and the button of its genres where it has any.
    private func pageHead(_ over: NavItem, genres: [NavItem], layout: MacBrowseLayout) -> some SwiftUI.View {
        HStack(spacing: 14) {
            Text(over.label)
                .brand(24, 700)
                .foregroundStyle(.white)
                .lineLimit(1)
                .accessibilityAddTraits(.isHeader)
            if !genres.isEmpty {
                Button { genresOpen.toggle() } label: {
                    HStack(spacing: 8) {
                        Text(seen.say("title.genres")).brand(15, 500).foregroundStyle(.white).fixedSize()
                        Icon("icon_caret_down", 18, tint: .white)
                            .rotationEffect(.degrees(genresOpen ? 180 : 0))
                    }
                    .padding(.horizontal, 14)
                    .frame(height: 36)
                    .background(.white.opacity(genresOpen || genreHovered == "genres" ? 0.2 : 0.12), in: MacRounded(Corner.button))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .onHover { genreHovered = $0 ? "genres" : nil }
                .saysItsWords()
                .accessibilityIdentifier("browse.genres")
            }
        }
        .padding(.horizontal, layout.margin)
        .frame(height: MacBrowseLayout.headHigh)
    }

    /// The website's `.genres-list`, hung from its button. A press anywhere else shuts it.
    private func genreList(_ genres: [NavItem], over: NavItem, layout: MacBrowseLayout) -> some SwiftUI.View {
        // Whole lines, as many as the window has room for.
        let lines = min(CGFloat(genres.count), max(1, ((min(560, layout.page.height - 170) - 10) / 48).rounded(.down)))
        let high = 10 + 48 * lines
        return ZStack(alignment: .topLeading) {
            Color.clear
                .contentShape(Rectangle())
                .onTapGesture { genresOpen = false }
                .accessibilityHidden(true)
            ScrollViewReader { reader in
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(genres, id: \.id) { item in
                            Button { choose(item) } label: {
                                Text(item.label)
                                    .brand(16)
                                    .foregroundStyle(.white)
                                    .lineLimit(1)
                                    .padding(.horizontal, 12)
                                    .frame(maxWidth: .infinity, minHeight: 48, maxHeight: 48, alignment: .leading)
                                    .background(.white.opacity(genreHovered == item.id || (genreKeyed && genreAt == item.id) ? 0.1 : 0), in: MacRounded(Corner.field))
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .focusable()
                            .focused($genreAt, equals: item.id)
                            .focusEffectDisabled()
                            .onHover { genreHovered = $0 ? item.id : nil }
                            .saysItsWords()
                            .id(item.id)
                        }
                    }
                    .padding(5)
                    .background {
                        GeometryReader { list in
                            let below = list.frame(in: .named("genres")).maxY > high + 1
                            Color.clear.onChange(of: below, initial: true) { _, now in genresBelow = now }
                        }
                    }
                }
                .coordinateSpace(.named("genres"))
                .scrollIndicators(.never)
                // The last line in view goes dim while there are more below it.
                .overlay(alignment: .bottom) {
                    if genresBelow { Raised.opacity(0.6).frame(height: 48).padding(.bottom, 5).allowsHitTesting(false) }
                }
                .onChange(of: genreAt) { _, at in if let at { reader.scrollTo(at) } }
            }
            .frame(width: 280, height: high)
            .background(Raised, in: MacRounded(Corner.card))
            .clipShape(MacRounded(Corner.card))
            .shadow(color: .black.opacity(0.6), radius: 16, y: 12)
            .padding(.leading, layout.margin + BrandFont.wide(over.label, 24, 700) + 14)
            .padding(.top, 8 + 36 + 6)
            .onAppear { genreKeyed = false; genreAt = genres.first?.id }
            .onKeyPress(phases: .down) { press in
                guard let at = genres.firstIndex(where: { $0.id == genreAt }) ?? genres.indices.first else { return .ignored }
                genreKeyed = true
                switch press.key {
                case .downArrow: genreAt = genres[(at + 1) % genres.count].id
                case .upArrow: genreAt = genres[(at + genres.count - 1) % genres.count].id
                case .home: genreAt = genres.first?.id
                case .end: genreAt = genres.last?.id
                case .escape, .tab: genresOpen = false
                case .return, .space: choose(genres[at])
                default: return .ignored
                }
                return .handled
            }
        }
    }

    private func choose(_ item: NavItem) {
        genresOpen = false
        shell.go(macNavAddress(item))
    }

    private func noticeCard(_ notice: Notice, layout: MacBrowseLayout) -> some SwiftUI.View {
        let cardWidth = max(0, layout.page.width - 2 * layout.margin)
        let inner = max(0, cardWidth - 2 * layout.heroInset)
        return VStack(alignment: .leading, spacing: 8) {
            Text(notice.text)
                .line(layout.rowName.size, 500, high: layout.rowName.high)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
            if notice.hasActionAddress, !notice.actionAddress.isEmpty {
                let label = notice.hasActionLabel && !notice.actionLabel.isEmpty
                    ? notice.actionLabel
                    : macFallbackWord(seen, "common.play", "Play")
                Button { shell.go(notice.actionAddress) } label: {
                    Text(label)
                        .brand(17, 500)
                        .foregroundStyle(.white)
                        .frame(width: min(inner, 691.2), height: 48)
                        .background(Accent, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .padding(layout.heroInset)
        .frame(width: cardWidth, alignment: .leading)
        .background(Plate, in: MacRounded(Corner.panel))
        .padding(.horizontal, layout.margin)
        .padding(.vertical, 8)
    }

    private func readHero(_ title: TitleKey) async {
        guard heroDetail?.title != title,
              let raw = await shell.read("/v1/titles/\(macTitlePath(title))"),
              let detail = try? TitleDetail(serializedBytes: raw),
              detail.title == title, !Task.isCancelled else { return }
        heroDetail = detail
    }

    private func loadMore(activeScreen: Screen?) async {
        guard !loadingMore, let cursor = nextCursor, !cursor.isEmpty else { return }
        let startKey = pagedScreenKey
        loadingMore = true
        if let raw = await shell.read("/v1/more/\(cursor)"),
           let page = try? More(serializedBytes: raw),
           pagedScreenKey == startKey {
            let existingIds = Set((activeScreen?.sections ?? []).map(\.id) + extraSections.map(\.id))
            let fresh = page.sections.filter {
                $0.kind != .hero
                    && (!$0.tiles.isEmpty || ($0.kind == .notice && $0.hasNotice))
                    && !existingIds.contains($0.id)
            }
            extraSections.append(contentsOf: fresh)
            nextCursor = page.hasCursor && !page.cursor.isEmpty ? page.cursor : nil
        } else if pagedScreenKey == startKey {
            nextCursor = nil
        }
        if pagedScreenKey == startKey {
            loadingMore = false
        }
    }

    /// The facts of a title in one line, told apart by dots that stay behind the words.
    private func factsLine(_ facts: [String], _ age: AgeMark?) -> some SwiftUI.View {
        HStack(spacing: 0) {
            ForEach(Array(facts.enumerated()), id: \.offset) { place, fact in
                if place > 0 { dot(16, 500) }
                exactly(fact).foregroundStyle(.white)
            }
            if let age {
                if !facts.isEmpty { dot(14, 500) }
                AgeTicket(age, size: MacBrowseLayout.heroTicketSize(for: BrandFont.scale)).fixedSize().offset(y: 0.5)
            }
        }
        // The half pixel a browser's line stands above this toolkit's.
        .offset(y: -0.5)
        .frame(height: 24)
    }

    /// A word at its own width to the fraction: taken up to whole pixels, a line of them drifts.
    private func exactly(_ words: String, _ size: CGFloat = 16, _ weight: Int = 500) -> some SwiftUI.View {
        Text(words).brand(size, weight).fixedSize().frame(width: BrandFont.wide(words, size, weight), alignment: .leading)
    }

    /// The dot before a fact, in that fact's own type.
    private func dot(_ size: CGFloat, _ weight: Int) -> some SwiftUI.View {
        exactly("•", size, weight).foregroundStyle(.white.opacity(0.4)).padding(.horizontal, 8).accessibilityHidden(true)
    }

    private func heroCard(_ tile: Tile, layout: MacBrowseLayout) -> some SwiftUI.View {
        let size = layout.hero
        let detail = heroDetail.flatMap { $0.title == tile.title ? $0 : nil }
        let age = detail.flatMap { $0.hasAge && !$0.age.label.isEmpty ? $0.age : nil }
        let inner = size.width - 2 * layout.heroInset
        let (from, to): (UnitPoint, UnitPoint) = seen.rtl ? (.trailing, .leading) : (.leading, .trailing)

        return ZStack(alignment: .bottomLeading) {
            Plate
            if let url = wide(tile.images) {
                Art(shell.pictures, url, box: size, fit: url == macPosterOnly(tile), hold: 0.2)
            }
            LinearGradient(stops: macEased(Back, from: 0.68, to: 0.66), startPoint: from, endPoint: to)
            LinearGradient(stops: macEased(Back, from: 0.55, to: 0.6), startPoint: .bottom, endPoint: .top)

            VStack(alignment: .leading, spacing: 0) {
                TitleWordmark(
                    shell.pictures,
                    logoURL: logo(tile.images),
                    title: tile.name,
                    box: CGSize(width: inner * 0.33, height: min(143, layout.heroMost * 0.22)),
                    fontSize: 56,
                    line: 66,
                    stand: .bottomLeading
                )
                .accessibilityAddTraits(.isHeader)

                factsLine(macHeroFacts(tile, detail, seen), age)
                    .padding(.top, 16)

                if let story = detail?.overview, !story.isEmpty {
                    Text(story)
                        .line(layout.story.size, 400, high: layout.story.high)
                        .foregroundStyle(.white)
                        .lineLimit(3)
                        .frame(width: size.width * 0.384, alignment: .leading)
                        .padding(.top, 8)
                }

                HStack(spacing: 12) {
                    heroButton("hero.play") {
                        shell.go(macIsSeries(tile.title) ? macTitleAddress(tile.title) : macWatchAddress(tile.title))
                    } label: {
                        HStack(spacing: 8) {
                            Icon("icon_play", 24, tint: Back)
                            Text(macFallbackWord(seen, "common.play", "Play")).brand(17, 600).foregroundStyle(Back).lineLimit(1)
                        }
                        .padding(.leading, 24)
                        .padding(.trailing, 28)
                        .frame(height: 48)
                        // A sixth of black over it while the pointer is there.
                        .background(Color(white: hoveredHero == "hero.play" ? 0.84 : 1), in: MacRounded(Corner.button))
                    }
                    heroButton("hero.more_info") {
                        shell.go(macTitleAddress(tile.title))
                    } label: {
                        Text(macFallbackWord(seen, "common.more_info", "More Info"))
                            .brand(17, 600)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .padding(.horizontal, 28)
                            .frame(height: 48)
                            .background(MacOverPicture.opacity(hoveredHero == "hero.more_info" ? 0.6 : 0.4), in: MacRounded(Corner.button))
                    }
                }
                .padding(.top, 32)
            }
            .frame(width: max(0, inner), alignment: .leading)
            .padding(layout.heroInset)
        }
        .frame(width: size.width, height: size.height)
        .clipShape(MacRounded(Corner.panel))
        .overlay(MacRounded(Corner.panel).strokeBorder(Color.white.opacity(0.04), lineWidth: 1).allowsHitTesting(false))
    }

    private func heroButton(_ id: String, action: @escaping () -> Void, @ViewBuilder label: () -> some SwiftUI.View) -> some SwiftUI.View {
        Button(action: action, label: label)
            .buttonStyle(.plain)
            .onHover { hoveredHero = $0 ? id : (hoveredHero == id ? nil : hoveredHero) }
            .animation(.linear(duration: 0.12), value: hoveredHero)
            .saysItsWords()
            .accessibilityIdentifier(id)
    }
}

/// Flat placeholder geometry while a browse screen is loading: hero block + rows at final tile size.
private struct MacWaitingBrowse: SwiftUI.View {
    let withHero: Bool

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let layout = MacBrowseLayout(page: geo.size)
            VStack(alignment: .leading, spacing: 0) {
                if withHero {
                    MacRounded(Corner.panel)
                        .fill(Plate)
                        .frame(width: layout.hero.width, height: layout.hero.height)
                        .padding(.horizontal, layout.margin)
                        .padding(.bottom, layout.heroFoot)
                }
                ForEach(0..<4, id: \.self) { _ in
                    VStack(alignment: .leading, spacing: 0) {
                        MacRounded(Corner.chip)
                            .fill(Plate)
                            .frame(width: layout.tile.width * 2, height: layout.rowName.high)
                            .padding(.bottom, MacBrowseLayout.nameGap + MacBrowseLayout.tileAir)
                        HStack(spacing: layout.gap) {
                            ForEach(0..<layout.across, id: \.self) { _ in
                                MacRounded(Corner.card)
                                    .fill(Raised)
                                    .frame(width: layout.tile.width, height: layout.tile.height)
                            }
                        }
                        .padding(.bottom, MacBrowseLayout.tileAir + MacBrowseLayout.rowGap)
                    }
                    .padding(.horizontal, layout.margin)
                }
            }
            .padding(.top, macChromeHeight + (withHero ? layout.heroTop : MacBrowseLayout.rowGap))
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .clipped()
            .background(Back)
        }
        .accessibilityElement(children: .ignore)
    }
}

/// The grey a control over a picture is made of, at 40 of 100, and 60 under the pointer.
let MacOverPicture = Color(red: 128 / 255.0, green: 128 / 255.0, blue: 128 / 255.0)

/// The poster's address when a title has no wide picture: it is shown whole, not cut to a wide place.
func macPosterOnly(_ images: [Contract.Image]) -> String? {
    images.contains { $0.role == .backdrop || $0.role == .still } ? nil : tall(images)
}

func macPosterOnly(_ tile: Tile) -> String? {
    macPosterOnly(tile.images)
}

/// The same two-window prefetch rule as Web (`browse.rs`) and Desktop (`more.rs`):
/// read the next page of rows once the viewer is within two viewports of the foot.
func macShouldLoadMoreRows(contentHeight: CGFloat, scrolledDown: CGFloat, viewportHeight: CGFloat) -> Bool {
    viewportHeight > 0 && contentHeight - (scrolledDown + viewportHeight) <= 2 * viewportHeight
}

/// Read the next tiles of a row once at most two full pages of tiles remain ahead.
func macShouldLoadMoreTiles(total: Int, first: Int, across: Int) -> Bool {
    max(0, total - (first + across)) <= 2 * across
}

/// Append only tiles not already present in `existing`, preserving order.
func macMergeUniqueTiles(_ existing: [Tile], with incoming: [Tile]) -> [Tile] {
    var seenIds = Set(existing.map(\.title.rawValue))
    return incoming.filter { seenIds.insert($0.title.rawValue).inserted }
}

/// A row of titles: its name, its tiles on the page's own margins, and over each margin a way to turn
/// a whole page of them.
struct MacRow: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let section: Contract.Section
    let layout: MacBrowseLayout
    var nextTiles: [Tile] = []

    /// The tile at the leading margin, which a drag moves as well as an arrow.
    @State private var first: String?
    @State private var hover = MacRowHover()
    /// What was taken out of this row here, before the server has heard it.
    @State private var gone: Set<String> = []
    /// Additional tiles loaded through `GET /v1/more/{cursor}` as the viewer pages along the row.
    @State private var extraTiles: [Tile] = []
    @State private var rowCursor: String?
    @State private var rowSeed: String = ""
    @State private var loadingTiles = false
    @Environment(\.accessibilityReduceMotion) private var still
    @Environment(\.displayScale) private var displayScale

    var body: some SwiftUI.View {
        let combined = section.tiles + extraTiles
        let tiles = combined.filter { !gone.contains($0.title.rawValue) }
        let at = first.flatMap { id in tiles.firstIndex { $0.title.rawValue == id } } ?? 0
        let last = max(0, tiles.count - layout.across)
        let seed = "\(section.id)|\(section.hasCursor ? section.cursor : "")|\(section.tiles.count)"
        if !tiles.isEmpty {
            row(tiles, at: at, last: last)
                .onChange(of: seed, initial: true) { _, next in
                    guard rowSeed != next else { return }
                    rowSeed = next
                    gone = []
                    extraTiles = []
                    loadingTiles = false
                    rowCursor = section.hasCursor && !section.cursor.isEmpty ? section.cursor : nil
                    if macShouldLoadMoreTiles(total: section.tiles.count, first: 0, across: layout.across) {
                        Task { await loadMoreTiles() }
                    }
                }
                .onChange(of: first) { _, _ in
                    if macShouldLoadMoreTiles(total: tiles.count, first: at, across: layout.across) {
                        Task { await loadMoreTiles() }
                    }
                }
        }
    }

    private func loadMoreTiles() async {
        guard !loadingTiles, let cursor = rowCursor, !cursor.isEmpty else { return }
        let startSeed = rowSeed
        loadingTiles = true
        if let raw = await shell.read("/v1/more/\(cursor)"),
           let more = try? More(serializedBytes: raw),
           rowSeed == startSeed {
            let fresh = macMergeUniqueTiles(section.tiles + extraTiles, with: more.tiles)
            extraTiles.append(contentsOf: fresh)
            rowCursor = more.hasCursor && !more.cursor.isEmpty ? more.cursor : nil
        } else if rowSeed == startSeed {
            rowCursor = nil
        }
        if rowSeed == startSeed {
            loadingTiles = false
        }
    }

    private func remove(_ tile: Tile) {
        gone.insert(tile.title.rawValue)
        shell.act(.command(ActionCommand(command: .hide(CommandHide(title: tile.title)))))
    }

    private func row(_ tiles: [Tile], at: Int, last: Int) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            if section.hasTitle, !section.title.isEmpty {
                Text(section.title)
                    .brand(layout.rowName.size, 500)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(height: layout.rowName.high)
                    .padding(.horizontal, layout.margin)
                    .padding(.bottom, MacBrowseLayout.nameGap)
                    .accessibilityAddTraits(.isHeader)
            }

            ScrollView(.horizontal, showsIndicators: false) {
                // By their tops: a tile with a bar under it is taller than one without.
                LazyHStack(alignment: .top, spacing: layout.gap) {
                    ForEach(Array(tiles.enumerated()), id: \.element.title.rawValue) { index, tile in
                        MacRowHoverTile(id: tile.title.rawValue, hover: hover) { lit, moved in
                            card(tile, rankFallback: index + 1, lit: lit, moved: moved)
                        }
                    }
                }
                .scrollTargetLayout()
                .padding(.vertical, MacBrowseLayout.tileAir)
            }
            .contentMargins(.horizontal, layout.margin, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned(limitBehavior: .never))
            .scrollPosition(id: $first, anchor: .leading)
            // A tile under the pointer grows past the row.
            .scrollClipDisabled()
            .overlay(alignment: .leading) {
                if at > 0 { step("‹", "common.back", to: max(0, at - layout.across), tiles) }
            }
            .overlay(alignment: .trailing) {
                if at < last { step("›", "common.next", to: min(last, at + layout.across), tiles) }
            }
            .zIndex(1)
        }
        .padding(.bottom, MacBrowseLayout.rowGap)
        .modifier(MacRowAbove(hover: hover))
        .background {
            GeometryReader { geo in
                let frame = geo.frame(in: .named("page"))
                let onScreen = frame.maxY > 0 && frame.minY < layout.page.height
                let requests = onScreen ? nextTiles.compactMap {
                    $0.hasCard ? MacCardRequests($0.card, box: layout.tile, scale: displayScale) : nil
                } : []
                Color.clear.task(id: requests, priority: .utility) {
                    guard !requests.isEmpty else { return }
                    // Give visible tiles the first opportunity to ask their picture port.
                    try? await Task.sleep(for: .milliseconds(50))
                    guard !Task.isCancelled else { return }
                    for request in requests {
                        shell.pictures.warm(request.picture)
                        shell.pictures.warm(request.lettering)
                    }
                }
            }
        }
    }

    private func step(_ arrow: String, _ word: String, to place: Int, _ tiles: [Tile]) -> some SwiftUI.View {
        Button {
            withAnimation(still ? nil : .timingCurve(0.4, 0, 0.2, 1, duration: 0.75)) {
                first = tiles[place].title.rawValue
            }
            if macShouldLoadMoreTiles(total: tiles.count, first: place, across: layout.across) {
                Task { await loadMoreTiles() }
            }
        } label: {
            Text(arrow)
                .brand(28, 400)
                .foregroundStyle(.white)
                .flipsForRightToLeftLayoutDirection(true)
                .frame(width: layout.margin, height: (section.kind == .ranked ? layout.tile.width / 2 * MacBrowseLayout.posterHigh : layout.tile.height) + 2 * MacBrowseLayout.tileAir)
                .background(Back.opacity(0.5))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .says(macFallbackWord(seen, word, ""))
        .accessibilityIdentifier(word == "common.back" ? "row.back" : "row.next")
    }

    private func card(
        _ tile: Tile, rankFallback: Int, lit: Bool, moved: @escaping (Bool) -> Void
    ) -> some SwiftUI.View {
        let half = layout.tile.width / 2
        let ranked = section.kind == .ranked
        let box = ranked ? CGSize(width: half, height: half * MacBrowseLayout.posterHigh) : layout.tile
        let rank = ranked ? tile.badges.first(where: { $0.hasRank }).map { Int($0.rank) } ?? rankFallback : nil
        let isNew = tile.badges.contains(where: { $0.kind == .new })

        return Button {
            shell.go(macTitleAddress(tile.title))
        } label: {
            MacTileFace(pictures: shell.pictures, tile: tile, box: box, page: layout.page.width,
                        poster: ranked, hasBadge: isNew)
                .overlay(alignment: !ranked && tile.hasCard && tile.card.top + tile.card.high / 2 >= 500 ? .top : .bottom) {
                    if isNew { newMark.padding(.vertical, 8) }
                }
                .overlay {
                    macCardShape(Corner.card + 4, poster: ranked)
                        .strokeBorder(Color.white.opacity(lit ? 1 : 0), lineWidth: 2).padding(-4)
                }
                // How far through it is stands under the picture, where no round corner cuts it.
                .padding(.bottom, tile.hasPercent && tile.percent > 0 ? 11 : 0)
                .overlay(alignment: .bottom) {
                    if tile.hasPercent, tile.percent > 0 {
                        let wide = box.width * 0.68
                        Capsule().fill(Color.white.opacity(0.24))
                            .overlay(alignment: .leading) {
                                Rectangle().fill(Accent).frame(width: wide * min(1, CGFloat(tile.percent) / 100))
                            }
                            .clipShape(Capsule())
                            .frame(width: wide, height: 3)
                    }
                }
                .scaleEffect(lit && !still ? 1.03 : 1)
                .animation(still ? nil : .easeOut(duration: 0.16), value: lit)
        }
        .buttonStyle(.plain)
        .contextMenu {
            Button(macFallbackWord(seen, "common.more_info", "More Info")) {
                shell.go(macTitleAddress(tile.title))
            }
            if !macIsSeries(tile.title) {
                Button(macFallbackWord(seen, "common.play", "Play")) {
                    shell.go(macWatchAddress(tile.title))
                }
            }
            if section.kind == .continue {
                Button(role: .destructive) { remove(tile) } label: {
                    Text(macFallbackWord(seen, "row.continue.remove", "Remove from row"))
                }
            }
        }
        .onHover(perform: moved)
        .modifier(MacPeeks(tile: tile, ranked: ranked, box: box,
                           remove: section.kind == .continue ? { remove(tile) } : nil, titled: !ranked))
        .says(tile.name)
        // The numeral goes on under the poster.
        .background(alignment: .topLeading) {
            if let rank { MacRankPlace(rank: rank, box: box) }
        }
        .padding(.leading, rank == nil ? 0 : box.width)
    }

    private var newMark: some SwiftUI.View {
        Text(macFallbackWord(seen, "badge.new", "New"))
            .brand(13, 700)
            .foregroundStyle(.white)
            .padding(.horizontal, 9)
            .frame(height: 22)
            .background(Join, in: MacRounded(Corner.chip))
    }
}

/// A row comes above its neighbours while a tile grows under the pointer.
@MainActor @Observable
private final class MacRowHover {
    private(set) var raised = false
    @ObservationIgnored private var hovered: String?

    func moved(_ id: String, _ inside: Bool) {
        if inside { hovered = id }
        else if hovered == id { hovered = nil }
        let next = hovered != nil
        if raised != next { raised = next }
    }
}

/// Only the row's drawing order depends on whether any tile is hovered.
private struct MacRowAbove: ViewModifier {
    let hover: MacRowHover

    func body(content: Content) -> some SwiftUI.View {
        content.zIndex(hover.raised ? 1 : 0)
    }
}

/// A change under the pointer rebuilds this tile's label, not every card in the row.
private struct MacRowHoverTile<Content: SwiftUI.View>: SwiftUI.View {
    let id: String
    let hover: MacRowHover
    let content: (Bool, @escaping (Bool) -> Void) -> Content
    @State private var lit = false

    var body: some SwiftUI.View {
        content(lit) { inside in
            guard lit != inside else { return }
            lit = inside
            hover.moved(id, inside)
        }
        .zIndex(lit ? 1 : 0)
        .onDisappear {
            if lit {
                lit = false
                hover.moved(id, false)
            }
        }
    }
}

/// A place in a Top 10 row: a numeral as tall as the poster that goes on under it. Two digits are
/// smaller, and in the middle of its height. The desktop window's numbers (`sizes.rs`, `rank_place`).
private struct MacRankPlace: SwiftUI.View {
    let rank: Int
    /// The poster.
    let box: CGSize
    @Environment(\.layoutDirection) private var direction

    var body: some SwiftUI.View {
        let half = box.width
        let (size, foot, start): (CGFloat, CGFloat, CGFloat) = switch rank {
        case 1: (1.811, 1.372, 0.322)
        case ..<10: (1.811, 1.372, 0.0925)
        default: (1.382, 1.217, -0.029)
        }
        let ink: Double = switch rank {
        case 1: 0.5
        case 2: 0.45
        case 3: 0.4
        case 4: 0.35
        default: 0.3
        }
        // Where the line begins to fade and where it is gone: under the poster it is not there.
        let (from, to): (CGFloat, CGFloat) = rank < 10 ? (0.64, 1.03) : (0.15, 1.25)
        let room = half * 0.1
        Canvas { context, canvas in
            // Drawn shapes, 1 to 10 in every language.
            let digits = BrandFont.outline(String(rank), half * size, 800)
            let at = room + half * start
            let left = direction == .rightToLeft ? canvas.width - at - digits.wide : at
            let path = Path(digits.path).applying(CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: left, ty: room + half * foot))
            // Filled over its line, so the strokes a digit is built of never show.
            let along = [from, to].map { step in
                let x = room + half * step
                return CGPoint(x: direction == .rightToLeft ? canvas.width - x : x, y: 0)
            }
            let fade = Gradient(colors: [.white.opacity(ink), .white.opacity(0)])
            context.stroke(path, with: .linearGradient(fade, startPoint: along[0], endPoint: along[1]), lineWidth: half * 0.074)
            context.fill(path, with: .color(Back))
        }
        .frame(width: half * 1.7 + 2 * room, height: box.height + 2 * room)
        .offset(x: -half - room, y: -room)
        .allowsHitTesting(false)
    }
}

/// A tile's outline. A Top 10 poster is square where the numeral goes on under it.
func macCardShape(_ corner: CGFloat, poster: Bool) -> UnevenRoundedRectangle {
    let start = poster ? 0 : corner
    return UnevenRoundedRectangle(topLeadingRadius: start, bottomLeadingRadius: start, bottomTrailingRadius: corner, topTrailingRadius: corner, style: .circular)
}

/// A title's picture in a wide tile, or its name in the middle of a plate where it has none.
struct MacTileFace: SwiftUI.View {
    let pictures: Ports.Pictures
    let tile: Tile
    let box: CGSize
    let page: CGFloat
    var poster = false
    var hasBadge = false

    var body: some SwiftUI.View {
        Group {
            if poster {
                let art = Art(pictures, images: tile.images, box: box, kind: .tall)
                ZStack {
                    Raised
                    Text(tile.name)
                        .line(size, 600, high: size * 1.25)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 8)
                        .opacity(art.url == nil ? 1 : 0)
                    art
                }
            } else {
                MacWideCard(pictures: pictures, tile: tile, box: box, page: page, hasBadge: hasBadge)
            }
        }
        .frame(width: box.width, height: box.height)
        .clipShape(macCardShape(Corner.card, poster: poster))
    }

    private var size: CGFloat { min(15, max(12, page * 0.0135)) }
}

/// The light a hero's picture throws on the page behind it. Nothing until the picture is read.
private struct MacHeroGlow: SwiftUI.View {
    let pictures: Ports.Pictures
    let url: String?
    @State private var ink: Color?

    var body: some SwiftUI.View {
        LinearGradient(
            stops: artGlowStops.map { .init(color: (ink ?? .clear).opacity(ink == nil ? 0 : $0.strength), location: $0.at) },
            startPoint: .top, endPoint: .bottom
        )
        .animation(.linear(duration: 0.6), value: ink)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: url) {
            guard let url, case .painted(let held) = await pictures.picture(wanted(url, CGSize(width: 320, height: 180), 1, pixels: true)),
                  let image = (held as? NSImage)?.cgImage(forProposedRect: nil, context: nil, hints: nil),
                  let pixels = artGlowPixels(image), let found = artGlow(pixels), !Task.isCancelled else { return }
            ink = Color(red: Double(found.red) / 255, green: Double(found.green) / 255, blue: Double(found.blue) / 255)
        }
    }
}

/// The line under a hero's name: its kind, one genre, its year and how much of it there is. Before
/// its page has been read, only what the tile knows.
@MainActor
func macHeroFacts(_ tile: Tile, _ detail: TitleDetail?, _ seen: Seen) -> [String] {
    let series = macIsSeries(tile.title)
    var facts = [seen.say(series ? "title.kind.series" : "title.kind.film")]
    facts.append(tile.tags.first ?? detail?.genres.first ?? "")
    if let detail {
        if detail.hasYear { facts.append(number(Int(detail.year))) }
        if !detail.seasons.isEmpty {
            facts.append(seen.words.counted("title.season", detail.seasons.count))
        } else if detail.hasRuntimeMin {
            facts.append(macLength(seen, Int(detail.runtimeMin)))
        }
    }
    return facts.filter { !$0.isEmpty }
}

/// How long something runs, as `1h 52m`, or `47m` for less than an hour.
@MainActor
func macLength(_ seen: Seen, _ minutes: Int) -> String {
    seen.say(minutes < 60 ? "title.length.minutes" : "title.length.hours")
        .replacingOccurrences(of: "{h}", with: number(minutes / 60))
        .replacingOccurrences(of: "{m}", with: number(minutes % 60))
}
