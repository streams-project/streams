import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacShellScaffold<Content: SwiftUI.View>: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @ViewBuilder let content: () -> Content

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let sidebarWidth: CGFloat = geo.size.width < 960 ? 214 : 228
            HStack(spacing: 0) {
                sidebar
                    .frame(width: sidebarWidth)
                    .frame(maxHeight: .infinity)
                    .background(Plate)
                    .overlay(alignment: .trailing) {
                        Rectangle().fill(Color.white.opacity(0.08)).frame(width: 1)
                    }

                content()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Back)
            }
            .background(Back)
        }
    }

    private var sidebar: some SwiftUI.View {
        let here = seen.route.flatMap { $0.hasScreen ? $0.screen.word : nil } ?? "home"
        let isTitle = seen.route?.target == .title
        return VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                Mark(26)
                if !seen.brand.isEmpty {
                    Text(seen.brand)
                        .brand(16, 800)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                }
            }
            .padding(.horizontal, 14)
            .padding(.top, 18)
            .padding(.bottom, 12)

            sidebarRow("icon_home", macFallbackWord(seen, "nav.home", "Home"), active: !isTitle && (here == "home" || here == "kids")) {
                shell.go(Address.home)
            }
            sidebarRow("icon_episodes", macFallbackWord(seen, "nav.series", "Series"), active: here == "series") {
                shell.go(Address.series)
            }
            sidebarRow("icon_play", macFallbackWord(seen, "nav.films", "Films"), active: here == "films") {
                shell.go(Address.films)
            }
            sidebarRow("icon_plus", macFallbackWord(seen, "nav.mine", "My Library"), active: here == "mine" || here == "my-list") {
                shell.go(Address.mine)
            }
            sidebarRow("icon_search", macFallbackWord(seen, "nav.search", "Search"), active: here == "search") {
                shell.go(Address.search)
            }

            Divider().overlay(Color.white.opacity(0.08)).padding(.horizontal, 14).padding(.vertical, 8)

            sidebarRow(
                "icon_bell",
                macFallbackWord(seen, "notifications.title", "Notifications"),
                active: here == "notifications",
                badge: seen.unreadNotifications
            ) {
                shell.go(Address.notifications)
            }
            sidebarRow("icon_more", macFallbackWord(seen, "settings.title", "Settings"), active: here == "settings", systemIcon: "gearshape") {
                shell.go(Address.settings)
            }
            sidebarRow("icon_question", macFallbackWord(seen, "help.title", "Get Help"), active: here == "help") {
                shell.go(Address.help)
            }

            Spacer()

            if let active = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first {
                Button { shell.go(Address.profiles) } label: {
                    HStack(spacing: 10) {
                        RoundedRectangle(cornerRadius: 6)
                            .fill(active.kids ? Join : Accent)
                            .frame(width: 28, height: 28)
                            .overlay(
                                Text(String(active.name.prefix(1)).uppercased())
                                    .brand(13, 800)
                                    .foregroundStyle(.white)
                            )
                        VStack(alignment: .leading, spacing: 1) {
                            Text(active.name).brand(13, 700).foregroundStyle(.white).lineLimit(1)
                            Text(macFallbackWord(seen, "profiles.choose", "Switch Profile"))
                                .brand(11, 400)
                                .foregroundStyle(Muted)
                                .lineLimit(1)
                        }
                        Spacer(minLength: 0)
                    }
                    .padding(10)
                    .background(Raised.opacity(0.65), in: RoundedRectangle(cornerRadius: min(Corner.button, 12)))
                }
                .buttonStyle(.plain)
                .padding(12)
                .saysItsWords()
            }
        }
        .background(Plate)
    }

    private func sidebarRow(_ icon: String, _ label: String, active: Bool, badge: Int = 0, systemIcon: String? = nil, action: @escaping () -> Void) -> some SwiftUI.View {
        let shape = RoundedRectangle(cornerRadius: min(Corner.button, 10))
        return Button(action: action) {
            HStack(spacing: 10) {
                if let systemIcon {
                    Image(systemName: systemIcon)
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(active ? .white : Muted)
                        .frame(width: 18, height: 18)
                } else {
                    Icon(icon, 18, tint: active ? .white : Muted)
                }
                Text(label)
                    .brand(14, active ? 700 : 500)
                    .foregroundStyle(active ? .white : Muted)
                    .lineLimit(1)
                    .truncationMode(.tail)
                Spacer(minLength: 4)
                if badge > 0 {
                    Text(number(badge > 9 ? "9+" : badge))
                        .brand(11, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(Join, in: Capsule())
                        .fixedSize()
                }
            }
            .padding(.horizontal, 12)
            .frame(height: 36)
            .background(active ? Accent.opacity(0.24) : Color.clear, in: shape)
            .overlay {
                if active {
                    shape.inset(by: 0.5).stroke(Accent.opacity(0.45), lineWidth: 1)
                }
            }
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 10)
        .saysItsWords(on: active)
    }
}

struct MacBrowseView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var hoveredTileId: String?
    @State private var timedOut = false

    var body: some SwiftUI.View {
        let sections = seen.screen?.sections ?? []
        let hero = sections.first(where: { $0.kind == .hero })?.tiles.first
        let rows = sections.filter { $0.kind != .hero && !$0.tiles.isEmpty }
        let isMine = seen.route?.screen == .mine || seen.route?.screen == .myList

        if seen.screen == nil {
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
                            .frame(height: 38)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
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
            .task {
                try? await Task.sleep(nanoseconds: 8_000_000_000)
                if seen.screen == nil { timedOut = true }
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
                        .frame(height: 38)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            GeometryReader { geo in
                let contentWidth = max(400, geo.size.width - 48)
                ScrollView {
                    VStack(alignment: .leading, spacing: 26) {
                        if let hero {
                            heroCard(hero, availableWidth: contentWidth)
                        }
                        ForEach(rows, id: \.id) { section in
                            rowView(section)
                        }
                    }
                    .padding(.horizontal, 24)
                    .padding(.vertical, 22)
                }
            }
        }
    }

    private func heroCard(_ tile: Tile, availableWidth: CGFloat) -> some SwiftUI.View {
        let heroHeight = min(max((availableWidth * 9.0 / 16.0 * 0.68).rounded(), 270), 420)
        return ZStack(alignment: .bottomLeading) {
            ZStack {
                LinearGradient(
                    colors: [Color(red: 0x16 / 255.0, green: 0x26 / 255.0, blue: 0x4A / 255.0), Plate],
                    startPoint: .topTrailing,
                    endPoint: .bottomLeading
                )
                if let url = wide(tile.images) {
                    Art(shell.pictures, url, box: CGSize(width: availableWidth, height: heroHeight))
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                LinearGradient(
                    colors: [Color.black.opacity(0.86), Color.black.opacity(0.36), Color.clear],
                    startPoint: .leading,
                    endPoint: .trailing
                )
            }
            .frame(maxWidth: .infinity)
            .frame(height: heroHeight)
            .clipped()

            VStack(alignment: .leading, spacing: 12) {
                Text(tile.name)
                    .brand(32, 800)
                    .foregroundStyle(.white)
                    .lineLimit(2)

                HStack(spacing: 12) {
                    Button {
                        let path = macTitlePath(tile.title)
                        shell.go(macIsSeries(tile.title) ? Address.title + path : Address.watch + path)
                    } label: {
                        HStack(spacing: 8) {
                            Icon("icon_play", 16, tint: Back)
                            Text(macFallbackWord(seen, "common.play", "Play"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .lineLimit(1)
                        }
                        .padding(.horizontal, 20)
                        .frame(height: 40)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()

                    Button {
                        shell.go(Address.title + macTitlePath(tile.title))
                    } label: {
                        Text(macFallbackWord(seen, "common.more_info", "More Info"))
                            .brand(14, 700)
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .padding(.horizontal, 18)
                            .frame(height: 40)
                            .background(Raised.opacity(0.92), in: RoundedRectangle(cornerRadius: Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
            }
            .padding(26)
            .frame(maxWidth: 540, alignment: .leading)
        }
        .clipShape(RoundedRectangle(cornerRadius: Corner.panel))
        .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.08), lineWidth: 1))
    }

    private func rowView(_ section: Contract.Section) -> some SwiftUI.View {
        let tiles = section.tiles
        return VStack(alignment: .leading, spacing: 10) {
            if section.hasTitle, !section.title.isEmpty {
                Text(section.title)
                    .brand(18, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .accessibilityAddTraits(.isHeader)
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 14) {
                    ForEach(tiles, id: \.title.rawValue) { tile in
                        tileCard(tile)
                    }
                }
                .padding(.vertical, 4)
            }
        }
    }

    private func tileCard(_ tile: Tile) -> some SwiftUI.View {
        let isHovered = hoveredTileId == tile.title.rawValue
        let box = CGSize(width: 210, height: 118)
        return Button {
            shell.go(Address.title + macTitlePath(tile.title))
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                ZStack {
                    RoundedRectangle(cornerRadius: Corner.card)
                        .fill(Plate)
                    Text(String(tile.name.prefix(2)).uppercased())
                        .brand(24, 800)
                        .foregroundStyle(Muted.opacity(0.5))
                    if let url = wide(tile.images) ?? tall(tile.images) {
                        Art(shell.pictures, url, box: box)
                            .frame(width: box.width, height: box.height)
                    }
                    if tile.hasPercent, tile.percent > 0 {
                        let pct = tile.percent
                        VStack {
                            Spacer()
                            GeometryReader { geo in
                                ZStack(alignment: .leading) {
                                    Rectangle().fill(Color.white.opacity(0.22))
                                    Rectangle().fill(Accent).frame(width: geo.size.width * min(1, max(0, CGFloat(pct) / 100.0)))
                                }
                            }
                            .frame(height: 4)
                        }
                    }
                }
                .frame(width: box.width, height: box.height)
                .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                .overlay(RoundedRectangle(cornerRadius: Corner.card).stroke(isHovered ? Accent : Color.white.opacity(0.08), lineWidth: isHovered ? 2 : 1))
                .scaleEffect(isHovered ? 1.03 : 1.0)
                .animation(.easeOut(duration: 0.14), value: isHovered)

                Text(tile.name)
                    .brand(13, 600)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .frame(width: box.width, alignment: .leading)
            }
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            hoveredTileId = hovering ? tile.title.rawValue : (hoveredTileId == tile.title.rawValue ? nil : hoveredTileId)
        }
        .says(tile.name)
    }
}
