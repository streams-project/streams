import Contract
import Ports
import SurfacesShared
import SwiftUI

func macPageMargin(for width: CGFloat) -> CGFloat {
    if width >= 1280 { return 48 }
    if width >= 960 { return 36 }
    return 28
}

/// Full-bleed cinema top navigation chrome matching Netflix desktop web (`01-desktop-home.md`),
/// replacing generic macOS split-view sidebars with a sticky translucent cinema header.
struct MacShellScaffold<Content: SwiftUI.View>: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @ViewBuilder let content: () -> Content

    @State private var hoveredNav: String?
    @State private var showProfileMenu = false

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)
            let compact = geo.size.width < 960

            ZStack(alignment: .top) {
                Back.ignoresSafeArea()

                content()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding(.top, 64)

                VStack(spacing: 0) {
                    topBar(margin: margin, compact: compact)
                    if seen.offline {
                        offlineBanner(margin: margin)
                    }
                }
            }
            .background(Back)
        }
    }

    private func topBar(margin: CGFloat, compact: Bool) -> some SwiftUI.View {
        let here = seen.route.flatMap { $0.hasScreen ? $0.screen.word : nil } ?? "home"
        let isTitle = seen.route?.target == .title
        let isSignedIn = seen.active != nil || !seen.profiles.isEmpty
        // Leave clean clearance for macOS window traffic lights on the physical top-left.
        let leadingPad: CGFloat = seen.rtl ? margin : max(margin, 86)
        let trailingPad: CGFloat = seen.rtl ? max(margin, 92) : margin

        return HStack(spacing: compact ? 14 : 24) {
            // Brand mark + wordmark
            Button { shell.go(Address.home) } label: {
                HStack(spacing: 9) {
                    Mark(24)
                    if !seen.brand.isEmpty {
                        Text(seen.brand)
                            .brand(17, 800)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .fixedSize(horizontal: true, vertical: false)
                    }
                }
            }
            .buttonStyle(.plain)
            .says(seen.brand.isEmpty ? macFallbackWord(seen, "nav.home", "Home") : seen.brand)

            // Primary cinema nav links
            HStack(spacing: 4) {
                navTab(
                    macFallbackWord(seen, "nav.home", "Home"),
                    id: "nav.home",
                    active: !isTitle && (here == "home" || here == "kids")
                ) { shell.go(Address.home) }

                navTab(
                    macFallbackWord(seen, "nav.series", "Series"),
                    id: "nav.series",
                    active: here == "series"
                ) { shell.go(Address.series) }

                navTab(
                    macFallbackWord(seen, "nav.films", "Films"),
                    id: "nav.films",
                    active: here == "films"
                ) { shell.go(Address.films) }

                if isSignedIn {
                    navTab(
                        macFallbackWord(seen, "nav.mine", "My Library"),
                        id: "nav.mine",
                        active: here == "mine" || here == "my-list"
                    ) { shell.go(Address.mine) }
                }
            }

            Spacer(minLength: 12)

            // Right utility cluster: search, bell (signed-in), profile menu or visitor settings/help
            HStack(spacing: 8) {
                topIconButton(
                    icon: "icon_search",
                    label: macFallbackWord(seen, "nav.search", "Search"),
                    id: "nav.search",
                    active: here == "search"
                ) {
                    shell.go(Address.search)
                }

                if isSignedIn {
                    topIconButton(
                        icon: "icon_bell",
                        label: macFallbackWord(seen, "notifications.title", "Notifications"),
                        id: "nav.notifications",
                        active: here == "notifications",
                        badge: seen.unreadNotifications
                    ) {
                        shell.go(Address.notifications)
                    }

                    if let active = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first {
                        Button {
                            showProfileMenu.toggle()
                        } label: {
                            HStack(spacing: 6) {
                                ProfileAvatar(
                                    pictures: shell.pictures,
                                    profile: active,
                                    server: seen.server,
                                    size: 30,
                                    cornerRadius: Corner.field * 0.5
                                )
                                Image(systemName: "chevron.down")
                                    .font(.system(size: 10, weight: .bold))
                                    .foregroundStyle(.white.opacity(0.8))
                                    .rotationEffect(.degrees(showProfileMenu ? 180 : 0))
                                    .animation(.easeOut(duration: 0.14), value: showProfileMenu)
                            }
                            .padding(.horizontal, 6)
                            .frame(height: 36)
                            .background(
                                (hoveredNav == "nav.profiles" || showProfileMenu) ? Color.white.opacity(0.12) : Color.clear,
                                in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous)
                            )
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
                } else {
                    topIconButton(
                        icon: "icon_more",
                        systemIcon: "gearshape",
                        label: macFallbackWord(seen, "settings.title", "Settings"),
                        id: "nav.settings",
                        active: here == "settings"
                    ) {
                        shell.go(Address.settings)
                    }

                    topIconButton(
                        icon: "icon_question",
                        label: macFallbackWord(seen, "help.title", "Get Help"),
                        id: "nav.help",
                        active: here == "help"
                    ) {
                        shell.go(Address.help)
                    }
                }
            }
        }
        .padding(.leading, leadingPad)
        .padding(.trailing, trailingPad)
        .frame(height: 64)
        .background(
            LinearGradient(
                stops: [
                    .init(color: Back.opacity(0.96), location: 0.0),
                    .init(color: Back.opacity(0.86), location: 0.68),
                    .init(color: Back.opacity(0.0), location: 1.0),
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea(edges: .top)
        )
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
        let shape = RoundedRectangle(cornerRadius: Corner.button, style: .continuous)
        return Button(action: action) {
            Text(label)
                .brand(14, active ? 600 : 500)
                .foregroundStyle(active ? .white : .white.opacity(isHovered ? 0.92 : 0.70))
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
                .padding(.horizontal, 13)
                .frame(height: 34)
                .background(
                    active ? Color.white.opacity(0.18) : (isHovered ? Color.white.opacity(0.09) : Color.clear),
                    in: shape
                )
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
            ZStack(alignment: .topTrailing) {
                Group {
                    if let systemIcon {
                        Image(systemName: systemIcon)
                            .font(.system(size: 16, weight: .medium))
                            .foregroundStyle(active ? .white : .white.opacity(0.84))
                    } else {
                        Icon(icon, 19, tint: active ? .white : .white.opacity(0.84))
                    }
                }
                .frame(width: 36, height: 36)
                .background(
                    active ? Color.white.opacity(0.18) : (isHovered ? Color.white.opacity(0.12) : Color.clear),
                    in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous)
                )

                if badge > 0 {
                    Text(number(badge > 9 ? "9+" : badge))
                        .brand(9, 800)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .frame(minWidth: 15, minHeight: 15)
                        .background(Join, in: RoundedRectangle(cornerRadius: Corner.chipEnd, style: .continuous))
                        .offset(x: 2, y: 1)
                }
            }
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredNav = hovering ? id : (hoveredNav == id ? nil : hoveredNav)
        }
        .says(label, on: active)
        .accessibilityIdentifier(id)
    }

    private func offlineBanner(margin: CGFloat) -> some SwiftUI.View {
        HStack(spacing: 10) {
            Image(systemName: "wifi.slash")
                .foregroundStyle(.white)
            Text(macFallbackWord(seen, "error.offline", "You appear to be offline."))
                .brand(13, 600)
                .foregroundStyle(.white)
            Spacer(minLength: 8)
            Button { shell.retry() } label: {
                Text(macFallbackWord(seen, "error.try_again", "Try again"))
                    .brand(12, 700)
                    .foregroundStyle(Back)
                    .padding(.horizontal, 12)
                    .frame(height: 26)
                    .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
            }
            .buttonStyle(.plain)
            .saysItsWords()
        }
        .padding(.horizontal, margin)
        .padding(.vertical, 8)
        .background(Join.opacity(0.92))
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
                        Text(macFallbackWord(seen, "error.no_server", "Unable to load content."))
                            .brand(16, 600)
                            .foregroundStyle(Muted)
                        Button {
                            timedOut = false
                            shell.retry()
                        } label: {
                            Text(macFallbackWord(seen, "error.try_again", "Try again"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .padding(.horizontal, 20)
                                .frame(height: 40)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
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
                    Button { shell.retry() } label: {
                        Text(macFallbackWord(seen, "error.try_again", "Try again"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 20)
                            .frame(height: 40)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                GeometryReader { geo in
                    let margin = macPageMargin(for: geo.size.width)
                    let contentWidth = max(480, geo.size.width - margin * 2)
                    let tileBox = tileDimensions(for: geo.size.width, margin: margin)

                    ScrollView {
                        VStack(alignment: .leading, spacing: 30) {
                            if let hero {
                                heroCard(hero, availableWidth: contentWidth, compact: geo.size.width < 960)
                                    .padding(.horizontal, margin)
                            }
                            ForEach(Array(rows.enumerated()), id: \.element.id) { index, section in
                                rowView(section, margin: margin, tileBox: tileBox, titleSize: geo.size.width >= 1280 ? 21 : 17)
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
                        .padding(.top, 8)
                        .padding(.bottom, 36)
                    }
                    .scrollContentBackground(.hidden)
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

    /// Computes proportional 16:9 tile dimensions matching `00-design-tokens.md` viewport columns.
    private func tileDimensions(for viewportWidth: CGFloat, margin: CGFloat) -> CGSize {
        let columns: CGFloat = viewportWidth >= 1400 ? 5 : (viewportWidth >= 1040 ? 4 : 3)
        let gap: CGFloat = 10
        let peekRoom: CGFloat = 24
        let usable = max(320, viewportWidth - margin * 2 - peekRoom - gap * (columns - 1))
        let w = (usable / columns).rounded()
        let h = (w / 1.7777).rounded()
        return CGSize(width: w, height: h)
    }

    private func loadMore() async {
        guard !loadingMore, let cursor = nextCursor, !cursor.isEmpty else { return }
        let startKey = pagedScreenKey
        loadingMore = true
        if let raw = await shell.read("/v1/more/\(cursor)"),
           let page = try? Screen(serializedBytes: raw),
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

    private func heroCard(_ tile: Tile, availableWidth: CGFloat, compact: Bool) -> some SwiftUI.View {
        // Netflix desktop billboard ~2.18:1 aspect ratio, clamped so row 1 peeks cleanly below.
        let heroHeight = min(max((availableWidth / 2.22).rounded(), compact ? 270 : 350), 470)
        let shape = RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)

        return ZStack(alignment: .bottomLeading) {
            ZStack {
                LinearGradient(
                    colors: [Color(red: 0x15 / 255.0, green: 0x24 / 255.0, blue: 0x45 / 255.0), Plate],
                    startPoint: .topTrailing,
                    endPoint: .bottomLeading
                )
                if let url = wide(tile.images) {
                    Art(shell.pictures, url, box: CGSize(width: availableWidth, height: heroHeight))
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                LinearGradient(
                    stops: [
                        .init(color: Color.black.opacity(0.84), location: 0.0),
                        .init(color: Color.black.opacity(0.42), location: 0.48),
                        .init(color: Color.clear, location: 1.0),
                    ],
                    startPoint: seen.rtl ? .trailing : .leading,
                    endPoint: seen.rtl ? .leading : .trailing
                )
                LinearGradient(
                    colors: [Color.clear, Color.black.opacity(0.72)],
                    startPoint: .center,
                    endPoint: .bottom
                )
            }
            .frame(maxWidth: .infinity)
            .frame(height: heroHeight)
            .clipped()

            VStack(alignment: .leading, spacing: compact ? 12 : 16) {
                TitleWordmark(
                    shell.pictures,
                    logoURL: logo(tile.images),
                    title: tile.name,
                    box: CGSize(width: compact ? 260 : 360, height: compact ? 76 : 104),
                    fontSize: compact ? 30 : 42
                )

                if !tile.tags.isEmpty {
                    HStack(spacing: 8) {
                        ForEach(Array(tile.tags.prefix(3).enumerated()), id: \.offset) { idx, tag in
                            if idx > 0 {
                                Text("•").brand(14, 500).foregroundStyle(.white.opacity(0.4))
                            }
                            Text(tag)
                                .brand(14, 500)
                                .foregroundStyle(.white.opacity(0.88))
                                .lineLimit(1)
                        }
                    }
                }

                HStack(spacing: 12) {
                    Button {
                        shell.go(macIsSeries(tile.title) ? macTitleAddress(tile.title) : macWatchAddress(tile.title))
                    } label: {
                        HStack(spacing: 8) {
                            Icon("icon_play", 18, tint: Back)
                            Text(macFallbackWord(seen, "common.play", "Play"))
                                .brand(15, 700)
                                .foregroundStyle(Back)
                                .lineLimit(1)
                        }
                        .padding(.horizontal, 24)
                        .frame(height: 44)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    .accessibilityIdentifier("hero.play")

                    Button {
                        shell.go(macTitleAddress(tile.title))
                    } label: {
                        HStack(spacing: 8) {
                            Icon("icon_info", 18, tint: .white)
                            Text(macFallbackWord(seen, "common.more_info", "More Info"))
                                .brand(15, 600)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                        }
                        .padding(.horizontal, 22)
                        .frame(height: 44)
                        .background(Color(white: 0.5, opacity: 0.36), in: RoundedRectangle(cornerRadius: Corner.button, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: Corner.button, style: .continuous)
                                .stroke(Color.white.opacity(0.14), lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    .accessibilityIdentifier("hero.more_info")
                }
            }
            .padding(compact ? 24 : 36)
            .frame(maxWidth: 560, alignment: .leading)
        }
        .clipShape(shape)
        .overlay(shape.stroke(Color.white.opacity(0.08), lineWidth: 1))
    }

    private func rowView(_ section: Contract.Section, margin: CGFloat, tileBox: CGSize, titleSize: CGFloat) -> some SwiftUI.View {
        let tiles = section.tiles
        return VStack(alignment: .leading, spacing: 12) {
            if section.hasTitle, !section.title.isEmpty {
                Text(section.title)
                    .brand(titleSize, 600)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .padding(.horizontal, margin)
                    .accessibilityAddTraits(.isHeader)
            }

            ZStack(alignment: .trailing) {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 10) {
                        ForEach(Array(tiles.enumerated()), id: \.element.title.rawValue) { index, tile in
                            tileCard(tile, sectionKind: section.kind, rankFallback: index + 1, box: tileBox)
                        }
                    }
                    .padding(.horizontal, margin)
                    .padding(.vertical, 6)
                }

                // Subtle Netflix right-edge peek scrim (`00-design-tokens.md`: 48pt wide 50% Back)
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
            VStack(alignment: .leading, spacing: 7) {
                ZStack {
                    cardShape.fill(Plate)
                    Text(String(tile.name.prefix(2)).uppercased())
                        .brand(22, 800)
                        .foregroundStyle(Muted.opacity(0.4))
                    if let url = wide(tile.images) ?? tall(tile.images) {
                        Art(shell.pictures, url, box: box)
                            .frame(width: box.width, height: box.height)
                    }
                    LinearGradient(
                        colors: [Color.clear, Color.black.opacity(0.32)],
                        startPoint: .center,
                        endPoint: .bottom
                    )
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
                    if tile.hasPercent, tile.percent > 0 {
                        let pct = tile.percent
                        VStack {
                            Spacer()
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    Rectangle().fill(Color.white.opacity(0.24))
                                    Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, CGFloat(pct) / 100.0)))
                                }
                            }
                            .frame(height: 3)
                        }
                    }
                }
                .frame(width: box.width, height: box.height)
                .clipShape(cardShape)
                .overlay(
                    RoundedRectangle(cornerRadius: focusRadius, style: .continuous)
                        .stroke(isHovered ? Color.white : Color.white.opacity(0.07), lineWidth: isHovered ? 2 : 1)
                        .padding(isHovered ? -2 : 0)
                )
                .scaleEffect(isHovered ? 1.03 : 1.0)
                .animation(.easeOut(duration: 0.14), value: isHovered)

                Text(tile.name)
                    .brand(13, isHovered ? 600 : 500)
                    .foregroundStyle(isHovered ? .white : .white.opacity(0.86))
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .frame(width: box.width, alignment: .leading)
            }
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
