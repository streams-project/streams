import Contract
import Ports
import SurfacesShared
import SwiftUI

func macPageMargin(for width: CGFloat) -> CGFloat {
    if width >= 1280 { return 48 }
    if width >= 960 { return 36 }
    return 28
}

/// The hero and the first complete set of tiles share both edges. Any next tile
/// starts inside the trailing margin, so the viewer can see the row scrolls.
struct MacBrowseLayout {
    /// AgeTicket applies the language scale before it decides whether to cut the notches.
    static func heroTicketSize(for scale: CGFloat) -> CGFloat {
        max(12.5, AgeTicket.notchFrom / scale)
    }

    let margin: CGFloat
    let gap: CGFloat = 10
    let tile: CGSize
    let hero: CGSize

    init(page: CGSize) {
        margin = macPageMargin(for: page.width)
        let width = max(0, page.width - 2 * margin)
        let columns = min(6, max(1, floor((width + gap) / (180 + gap))))
        let tileWidth = (width - gap * (columns - 1)) / columns
        tile = CGSize(width: tileWidth, height: tileWidth * 9 / 16)

        // Keep the first row's titles visible on shorter windows.
        let available = page.height - macChromeRoom - 80 - tile.height
        hero = CGSize(width: width, height: min(width * 0.46, max(288, available)))
    }
}

/// The frame around every page but a title's and the player: no bar, only controls that float over the
/// page on frosted glass. The brand is at the leading edge, the places to go are one capsule in the
/// middle, and what belongs to the viewer is at the trailing edge.
struct MacShellScaffold<Content: SwiftUI.View>: SwiftUI.View {
    @Environment(\.macWindowButtons) private var windowButtons
    let shell: Shell
    let seen: Seen
    /// True when the page draws a picture up to the top edge and leaves room for the chrome itself.
    var bleeds = false
    var searchField: AnyView? = nil
    @ViewBuilder let content: () -> Content

    @State private var hoveredNav: String?
    @State private var showProfileMenu = false
    @Namespace private var glass

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)

            ZStack(alignment: .top) {
                Back.ignoresSafeArea()

                content()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding(.top, bleeds ? 0 : macChromeRoom)

                if bleeds { MacTopFade() }

                VStack(spacing: 6) {
                    chrome(margin: margin, compact: geo.size.width < 960)
                    if seen.offline { MacOfflineLine(shell: shell, seen: seen) }
                }
            }
            .background(Back)
        }
    }

    private func chrome(margin: CGFloat, compact: Bool) -> some SwiftUI.View {
        let here = seen.route.flatMap { $0.hasScreen ? $0.screen.word : nil } ?? "home"
        // The window's own buttons stay at the physical top left on a page of either direction.
        let leadingPad: CGFloat = seen.rtl ? margin : max(margin, windowButtons)
        let trailingPad: CGFloat = seen.rtl ? max(margin, windowButtons + 16) : margin
        let focused = searchField != nil || here == "settings" || here == "help"

        // Two sides that grow alike keep the capsule in the middle, and none can lie over another.
        return HStack(spacing: 12) {
            HStack(spacing: 14) {
                if focused {
                    topIconButton(icon: "icon_back", label: macFallbackWord(seen, "common.back", "Back"),
                                  id: "nav.back", active: false) { shell.back() }
                }
                Button { shell.go(Address.home) } label: {
                    HStack(spacing: 9) {
                        Mark(26)
                        if !seen.brand.isEmpty, !compact {
                            Text(seen.brand)
                                .brand(18, 800)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                                .shadow(color: .black.opacity(0.4), radius: 6)
                        }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .says(seen.brand.isEmpty ? macFallbackWord(seen, "nav.home", "Home") : seen.brand)
            }
            .padding(.leading, leadingPad)
            .frame(maxWidth: .infinity, alignment: .leading)

            if !focused {
                places(here: here)
                    .layoutPriority(1)
            }

            viewer(here: here)
                .macGlassGroup()
                .layoutPriority(searchField == nil ? 0 : 1)
                .padding(.trailing, trailingPad)
                .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .frame(height: macChromeHeight)
    }

    private func places(here: String) -> some SwiftUI.View {
        HStack(spacing: 2) {
            navTab(macFallbackWord(seen, "nav.home", "Home"), id: "nav.home", active: here == "home" || here == "kids") {
                shell.go(Address.home)
            }
            navTab(macFallbackWord(seen, "nav.series", "Series"), id: "nav.series", active: here == "series") {
                shell.go(Address.series)
            }
            navTab(macFallbackWord(seen, "nav.films", "Films"), id: "nav.films", active: here == "films") {
                shell.go(Address.films)
            }
            if isSignedIn {
                navTab(macFallbackWord(seen, "nav.mine", "My Library"), id: "nav.mine", active: here == "mine" || here == "my-list") {
                    shell.go(Address.mine)
                }
            }
        }
        .padding(.horizontal, 5)
        .padding(.vertical, 6)
        .macGlass(Corner.button)
        .animation(.snappy(duration: 0.24), value: here)
    }

    private var isSignedIn: Bool { seen.active != nil || !seen.profiles.isEmpty }

    private func viewer(here: String) -> some SwiftUI.View {
        HStack(spacing: 8) {
            if let searchField {
                searchField.frame(width: 340, alignment: .trailing)
            } else if here != "settings" && here != "help" {
                topIconButton(
                    icon: "icon_search",
                    label: macFallbackWord(seen, "nav.search", "Search"),
                    id: "nav.search",
                    active: false
                ) { shell.go(Address.search) }
            }

            if isSignedIn {
                if here != "settings" && here != "help" {
                    topIconButton(
                        icon: "icon_bell",
                        label: macFallbackWord(seen, "notifications.title", "Notifications"),
                        id: "nav.notifications",
                        active: here == "notifications",
                        badge: seen.unreadNotifications
                    ) { shell.go(Address.notifications) }
                }
                if let active = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first {
                    profileButton(active)
                }
            } else if here != "settings" && here != "help" {
                topIconButton(
                    icon: "icon_more",
                    systemIcon: "gearshape",
                    label: macFallbackWord(seen, "settings.title", "Settings"),
                    id: "nav.settings",
                    active: here == "settings"
                ) { shell.go(Address.settings) }

                topIconButton(
                    icon: "icon_question",
                    label: macFallbackWord(seen, "help.title", "Get Help"),
                    id: "nav.help",
                    active: here == "help"
                ) { shell.go(Address.help) }
            }
        }
    }

    private func profileButton(_ active: Profile) -> some SwiftUI.View {
        let avatarSize: CGFloat = 32
        return Button { showProfileMenu.toggle() } label: {
            HStack(spacing: 7) {
                ProfileAvatar(
                    pictures: shell.pictures,
                    profile: active,
                    server: seen.server,
                    size: avatarSize,
                    cornerRadius: Corner.field / 2
                )
                Image(systemName: "chevron.down")
                    .font(.system(size: 9, weight: .bold))
                    .foregroundStyle(.white.opacity(0.85))
                    .rotationEffect(.degrees(showProfileMenu ? 180 : 0))
                    .animation(.easeOut(duration: 0.14), value: showProfileMenu)
            }
            .padding(.leading, (macChromeControl - avatarSize) / 2)
            .padding(.trailing, 11)
            .frame(height: macChromeControl)
            .macGlass(Corner.field / 2 + (macChromeControl - avatarSize) / 2, lit: hoveredNav == "nav.profiles" || showProfileMenu)
        }
        .buttonStyle(.plain)
        .fixedSize()
        .onHover { hovering in
            hoveredNav = hovering ? "nav.profiles" : (hoveredNav == "nav.profiles" ? nil : hoveredNav)
        }
        .popover(isPresented: $showProfileMenu, arrowEdge: .bottom) {
            profileDropdown(active: active)
        }
        .accessibilityLabel(active.name)
        .accessibilityIdentifier("nav.profiles")
    }

    private func profileDropdown(active: Profile) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(seen.profiles, id: \.id) { profile in
                Button {
                    showProfileMenu = false
                    if profile.id != active.id {
                        if profile.hasPin_p {
                            shell.go(Address.profiles)
                        } else {
                            shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
                        }
                    }
                } label: {
                    HStack(spacing: 10) {
                        ProfileAvatar(
                            pictures: shell.pictures,
                            profile: profile,
                            server: seen.server,
                            size: 28,
                            cornerRadius: Corner.field * 0.5
                        )
                        Text(profile.name)
                            .brand(13.5, profile.id == active.id ? 700 : 500)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                        Spacer(minLength: 8)
                        if profile.id == active.id {
                            Icon("icon_check", 13, tint: Accent)
                        }
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }

            Divider().overlay(Color.white.opacity(0.10)).padding(.vertical, 4)

            dropdownRow(macFallbackWord(seen, "profiles.choose", "Switch Profile")) {
                showProfileMenu = false
                shell.go(Address.profiles)
            }
            dropdownRow(macFallbackWord(seen, "settings.title", "Settings")) {
                showProfileMenu = false
                shell.go(Address.settings)
            }
            dropdownRow(macFallbackWord(seen, "help.title", "Get Help")) {
                showProfileMenu = false
                shell.go(Address.help)
            }

            Divider().overlay(Color.white.opacity(0.10)).padding(.vertical, 4)

            dropdownRow(macFallbackWord(seen, "settings.device_remove", "Sign Out"), tint: Join) {
                showProfileMenu = false
                shell.act(.signOut(ActionSignOut(everywhere: false)))
            }
        }
        .padding(10)
        .frame(width: 224)
        .background(Plate)
    }

    private func dropdownRow(_ label: String, tint: Color = .white.opacity(0.92), action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Text(label)
                .brand(13.5, 500)
                .foregroundStyle(tint)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private func navTab(_ label: String, id: String, active: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        let isHovered = hoveredNav == id
        let shape = MacRounded(Corner.button)
        return Button(action: action) {
            Text(label)
                .brand(15, active ? 600 : 500)
                .foregroundStyle(.white.opacity(active || isHovered ? 1 : 0.86))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .padding(.horizontal, 16)
                .frame(height: 38)
                .background {
                    if active {
                        // One highlight for the whole capsule, so it slides from place to place.
                        shape.fill(Color.white.opacity(0.22))
                            .macRim(Corner.button)
                            .matchedGeometryEffect(id: "here", in: glass)
                    } else if isHovered {
                        shape.fill(Color.white.opacity(0.10))
                    }
                }
                .contentShape(shape)
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredNav = hovering ? id : (hoveredNav == id ? nil : hoveredNav)
        }
        .saysItsWords(on: active)
        .accessibilityIdentifier(id)
    }

    private func topIconButton(
        icon: String,
        systemIcon: String? = nil,
        label: String,
        id: String,
        active: Bool,
        badge: Int = 0,
        action: @escaping () -> Void
    ) -> some SwiftUI.View {
        let isHovered = hoveredNav == id
        return Button(action: action) {
            Group {
                if let systemIcon {
                    Image(systemName: systemIcon)
                        .font(.system(size: 16, weight: .medium))
                        .foregroundStyle(.white)
                } else {
                    Icon(icon, 18, tint: .white)
                }
            }
            .frame(width: macChromeControl, height: macChromeControl)
            // Part of what the glass holds: the system draws its glass over anything beside it.
            .overlay(alignment: .topTrailing) {
                if badge > 0 {
                    Text(number(badge > 9 ? "9+" : badge))
                        .brand(10, 800)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .frame(minWidth: 17, minHeight: 17)
                        .background(Accent, in: MacRounded(Corner.chipEnd))
                        .offset(x: 2, y: -1)
                }
            }
            .macGlass(Corner.button, lit: active || isHovered)
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredNav = hovering ? id : (hoveredNav == id ? nil : hoveredNav)
        }
        .says(label, on: active)
        .accessibilityIdentifier(id)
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
    return wanted == nil || screen.name == wanted
}

struct MacBrowseView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var hoveredTileId: String?
    @State private var timedOut = false
    @State private var extraSections: [Contract.Section] = []
    @State private var nextCursor: String?
    @State private var loadingMore = false
    @State private var pagedScreenKey: String = ""
    /// A tile lacks the year, duration and age mark. Fetch them once per featured title.
    @State private var heroDetail: TitleDetail?

    var body: some SwiftUI.View {
        let screenMatches = macScreenHere(seen)
        let baseSections = screenMatches ? (seen.screen?.sections ?? []) : []
        let allSections = baseSections + extraSections
        let hero = allSections.first(where: { $0.kind == .hero })?.tiles.first
        let rows = allSections.filter { $0.kind != .hero && !$0.tiles.isEmpty }
        let isMine = seen.route?.screen == .mine || seen.route?.screen == .myList
        let routeKey = "\(seen.route?.target.word ?? "")-\(seen.route?.screen.word ?? "")-\(seen.route?.genre ?? "")-\(seen.screen?.name.word ?? "")"

        Group {
            if !screenMatches {
                VStack(spacing: 14) {
                    if timedOut {
                        Text(macFallbackWord(seen, "problem.offline.help", "Unable to load content."))
                            .brand(16, 600)
                            .foregroundStyle(Muted)
                        Button {
                            timedOut = false
                            shell.retry()
                        } label: {
                            Text(macFallbackWord(seen, "problem.retry", "Try again"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .padding(.horizontal, 20)
                                .frame(height: 40)
                                .background(Color.white, in: MacRounded(Corner.button))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    } else {
                        ProgressView().tint(.white)
                        Text(macFallbackWord(seen, "say.loading", "Loading…"))
                            .brand(14, 500)
                            .foregroundStyle(Muted)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .task(id: routeKey) {
                    timedOut = false
                    try? await Task.sleep(nanoseconds: 8_000_000_000)
                    if !macScreenHere(seen) { timedOut = true }
                }
            } else if hero == nil && rows.isEmpty {
                VStack(spacing: 14) {
                    Icon(isMine ? "icon_plus" : "icon_home", 40, tint: Muted.opacity(0.6))
                    Text(macFallbackWord(seen, isMine ? "mine.empty" : "error.page_refused", isMine ? "Nothing saved yet." : "Nothing to show here yet."))
                        .brand(16, 600)
                        .foregroundStyle(Muted)
                    Button {
                        if isMine { shell.go(Address.home) } else { shell.retry() }
                    } label: {
                        Text(isMine ? macFallbackWord(seen, "nav.home", "Home") : macFallbackWord(seen, "problem.retry", "Try again"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 20)
                            .frame(height: 40)
                            .background(Color.white, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                GeometryReader { geo in
                    let layout = MacBrowseLayout(page: geo.size)

                    ScrollView {
                        VStack(alignment: .leading, spacing: 30) {
                            if let hero {
                                heroCard(hero, size: layout.hero, compact: geo.size.width < 960)
                                    .padding(.horizontal, layout.margin)
                                    .task(id: hero.title.rawValue) { await readHero(hero.title) }
                            }
                            ForEach(Array(rows.enumerated()), id: \.element.id) { index, section in
                                rowView(section, layout: layout, titleSize: geo.size.width >= 1280 ? 21 : 17)
                                    .onAppear {
                                        if index >= rows.count - 2 {
                                            Task { await loadMore() }
                                        }
                                    }
                            }
                            if loadingMore {
                                ProgressView()
                                    .tint(.white)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 12)
                            }
                        }
                        .padding(.top, macChromeRoom)
                        .padding(.bottom, 36)
                        .background(alignment: .top) {
                            if let hero {
                                // Behind the bar and down to a fifth above the card's foot. It is
                                // part of the page, so it leaves with the card.
                                MacHeroGlow(pictures: shell.pictures, url: wide(hero.images))
                                    .frame(height: macChromeRoom + layout.hero.height * 0.8)
                            }
                        }
                    }
                    .scrollContentBackground(.hidden)
                    .scrollIndicators(.never)
                    .macSoftEdge()
                    .background(Back)
                }
            }
        }
        .onChange(of: routeKey, initial: true) { _, key in
            guard pagedScreenKey != key else { return }
            pagedScreenKey = key
            extraSections = []
            loadingMore = false
            nextCursor = (screenMatches && seen.screen?.hasCursor == true) ? seen.screen?.cursor : nil
        }
    }

    private func readHero(_ title: TitleKey) async {
        guard heroDetail?.title != title,
              let raw = await shell.read("/v1/titles/\(macTitlePath(title))"),
              let detail = try? TitleDetail(serializedBytes: raw),
              detail.title == title, !Task.isCancelled else { return }
        heroDetail = detail
    }

    private func loadMore() async {
        guard !loadingMore, let cursor = nextCursor, !cursor.isEmpty else { return }
        let startKey = pagedScreenKey
        loadingMore = true
        if let raw = await shell.read("/v1/more/\(cursor)"),
           let page = try? More(serializedBytes: raw),
           pagedScreenKey == startKey {
            let existingIds = Set((seen.screen?.sections ?? []).map(\.id) + extraSections.map(\.id))
            let fresh = page.sections.filter { $0.kind != .hero && !$0.tiles.isEmpty && !existingIds.contains($0.id) }
            extraSections.append(contentsOf: fresh)
            nextCursor = page.hasCursor ? page.cursor : nil
        } else if pagedScreenKey == startKey {
            nextCursor = nil
        }
        if pagedScreenKey == startKey {
            loadingMore = false
        }
    }

    /// The facts of a title in one line, told apart by dots that stay behind the words.
    private func factsLine(_ facts: [String]) -> Text {
        facts.dropFirst().reduce(Text(facts.first ?? "").foregroundColor(.white)) { line, fact in
            line + Text("  •  ").foregroundColor(.white.opacity(0.4)) + Text(fact).foregroundColor(.white)
        }
    }

    private var factDot: some SwiftUI.View {
        Text("•").brand(16, 500).foregroundStyle(.white.opacity(0.4)).accessibilityHidden(true)
    }

    private func heroCard(_ tile: Tile, size: CGSize, compact: Bool) -> some SwiftUI.View {
        let inset = (size.width * 0.026).rounded()
        let detail = heroDetail.flatMap { $0.title == tile.title ? $0 : nil }
        let facts = macHeroFacts(tile, detail, seen)
        let actionHeight: CGFloat = compact ? 42 : 48
        let actionInset: CGFloat = compact ? 20 : 28
        // The story is there where the card is tall enough to leave the picture its room.
        let storyLines = compact || size.height < 400 ? 0 : size.height < 520 ? 2 : 3

        return ZStack(alignment: .bottomLeading) {
            Plate
            if let url = wide(tile.images) {
                Art(shell.pictures, url, box: size)
            }
            // A gradient's ends are the window's, so the shade is put under the words in either direction.
            LinearGradient(colors: [.black.opacity(0.68), .clear],
                           startPoint: seen.rtl ? .trailing : .leading, endPoint: seen.rtl ? .leading : .trailing)
            LinearGradient(colors: [.clear, .black.opacity(0.52)], startPoint: .center, endPoint: .bottom)

            VStack(alignment: .leading, spacing: 0) {
                TitleWordmark(
                    shell.pictures,
                    logoURL: logo(tile.images),
                    title: tile.name,
                    box: CGSize(width: compact ? 260 : 460, height: compact ? 76 : 134),
                    fontSize: compact ? 34 : 56
                )
                .frame(maxWidth: .infinity, alignment: .leading)

                HStack(spacing: 8) {
                    if !facts.isEmpty {
                        factsLine(facts)
                            .brand(compact ? 14 : 16, 500)
                            .lineLimit(1)
                    }
                    if let detail, detail.hasAge, !detail.age.label.isEmpty {
                        if !facts.isEmpty { factDot }
                        AgeTicket(detail.age, size: MacBrowseLayout.heroTicketSize(for: BrandFont.scale))
                            .fixedSize()
                    }
                }
                .padding(.top, 16)

                if storyLines > 0, let story = detail?.overview, !story.isEmpty {
                    Text(story)
                        .brand(18, 400).lineSpacing(5)
                        .foregroundStyle(.white)
                        .lineLimit(storyLines)
                        .frame(maxWidth: 580, alignment: .leading)
                        .padding(.top, 12)
                }

                HStack(spacing: 14) {
                    Button {
                        shell.go(macIsSeries(tile.title) ? macTitleAddress(tile.title) : macWatchAddress(tile.title))
                    } label: {
                        HStack(spacing: 8) {
                            Icon("icon_play", compact ? 20 : 21, tint: Back)
                            Text(macFallbackWord(seen, "common.play", "Play"))
                                .brand(compact ? 16 : 17, 700)
                                .foregroundStyle(Back)
                                .lineLimit(1)
                        }
                        .padding(.horizontal, actionInset)
                        .frame(height: actionHeight)
                        .background(Color.white, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    .accessibilityIdentifier("hero.play")

                    Button {
                        shell.go(macTitleAddress(tile.title))
                    } label: {
                        Text(macFallbackWord(seen, "common.more_info", "More Info"))
                            .brand(compact ? 16 : 17, 600)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .padding(.horizontal, actionInset)
                            .frame(height: actionHeight)
                            .background(Color(white: 0.5).opacity(0.4), in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    .accessibilityIdentifier("hero.more_info")
                }
                .padding(.top, compact ? 18 : 28)
            }
            .frame(maxWidth: compact ? 560 : 760, alignment: .leading)
            .padding(inset)
        }
        .frame(width: size.width, height: size.height)
        .clipShape(MacRounded(Corner.panel))
        .macRim(Corner.panel)
    }

    private func rowView(_ section: Contract.Section, layout: MacBrowseLayout, titleSize: CGFloat) -> some SwiftUI.View {
        let tiles = section.tiles
        return VStack(alignment: .leading, spacing: 12) {
            if section.hasTitle, !section.title.isEmpty {
                Text(section.title)
                    .brand(titleSize, 600)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .padding(.horizontal, layout.margin)
                    .accessibilityAddTraits(.isHeader)
            }

            ZStack(alignment: .trailing) {
                ScrollView(.horizontal, showsIndicators: false) {
                    // By their tops: a tile with a bar under it is taller than one without.
                    HStack(alignment: .top, spacing: layout.gap) {
                        ForEach(Array(tiles.enumerated()), id: \.element.title.rawValue) { index, tile in
                            tileCard(tile, sectionKind: section.kind, rankFallback: index + 1, box: layout.tile)
                        }
                    }
                    .padding(.horizontal, layout.margin)
                    .padding(.vertical, 6)
                }

                // Subtle right-edge peek scrim (`00-design-tokens.md`: 48pt wide 50% Back)
                LinearGradient(
                    colors: [Back.opacity(0.0), Back.opacity(0.65)],
                    startPoint: seen.rtl ? .trailing : .leading,
                    endPoint: seen.rtl ? .leading : .trailing
                )
                .frame(width: 44)
                .allowsHitTesting(false)
            }
        }
    }

    private func tileCard(_ tile: Tile, sectionKind: SectionKind, rankFallback: Int, box: CGSize) -> some SwiftUI.View {
        let isHovered = hoveredTileId == tile.title.rawValue
        let rankBadge = tile.badges.first(where: { $0.kind == .ranked && $0.hasRank }).map { Int($0.rank) }
            ?? (sectionKind == .ranked ? rankFallback : nil)
        let isNew = tile.badges.contains(where: { $0.kind == .new })
        let cardShape = RoundedRectangle(cornerRadius: Corner.card, style: .continuous)
        let focusRadius = isHovered && Corner.card > 0 ? Corner.card + 2 : Corner.card

        return Button {
            shell.go(macTitleAddress(tile.title))
        } label: {
            ZStack {
                cardShape.fill(Plate)
                if let url = wide(tile.images) ?? tall(tile.images) {
                    Art(shell.pictures, url, box: box)
                        .frame(width: box.width, height: box.height)
                }
                MacTileCaption(name: tile.name)
                if rankBadge != nil || isNew {
                    VStack {
                        HStack(spacing: 5) {
                            if let rankBadge {
                                Text(macFallbackWord(seen, "badge.ranked", "#{rank}").fill("rank", rankBadge))
                                    .brand(10, 800)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 3)
                                    .background(Color.black.opacity(0.82), in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous))
                            }
                            if isNew {
                                Text(macFallbackWord(seen, "badge.new", "New"))
                                    .brand(10, 800)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 3)
                                    .background(Accent.opacity(0.95), in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous))
                            }
                            Spacer(minLength: 0)
                        }
                        .padding(8)
                        Spacer(minLength: 0)
                    }
                }
            }
            .frame(width: box.width, height: box.height)
            .clipShape(cardShape)
            .overlay(
                RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                    .stroke(isHovered ? Color.white : Color.clear, lineWidth: 2)
                    .padding(isHovered ? -2 : 0)
            )
            // How far through it is stands under the picture, where no round corner cuts it.
            .padding(.bottom, tile.hasPercent && tile.percent > 0 ? 11 : 0)
            .overlay(alignment: .bottom) {
                if tile.hasPercent, tile.percent > 0 {
                    let wide = box.width * 0.68
                    Capsule().fill(Color.white.opacity(0.24))
                        .overlay(alignment: .leading) {
                            Capsule().fill(Accent).frame(width: wide * min(1, CGFloat(tile.percent) / 100))
                        }
                        .frame(width: wide, height: 3)
                }
            }
            .scaleEffect(isHovered ? 1.03 : 1.0)
            .animation(.easeOut(duration: 0.14), value: isHovered)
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
            if sectionKind == .continue {
                Button(role: .destructive) {
                    shell.act(.command(ActionCommand(command: .hide(CommandHide(title: tile.title)))))
                } label: {
                    Text(macFallbackWord(seen, "row.remove", "Remove from Row"))
                }
            }
        }
        .onHover { hovering in
            hoveredTileId = hovering ? tile.title.rawValue : (hoveredTileId == tile.title.rawValue ? nil : hoveredTileId)
        }
        .says(tile.name)
    }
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
        if series {
            if !detail.seasons.isEmpty { facts.append(seen.words.counted("title.season", detail.seasons.count)) }
        } else if detail.hasRuntimeMin {
            facts.append(formatLength(seen.words, Int(detail.runtimeMin)))
        }
    }
    return facts.filter { !$0.isEmpty }
}
