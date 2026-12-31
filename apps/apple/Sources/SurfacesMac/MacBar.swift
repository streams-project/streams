import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Every number of the bar and the pages under it is the web's (`apps/web/style.css`), which holds the
/// measured reference. The three desktops draw one page: change it there first, then here and in
/// `apps/desktop/src/surfaces/sizes.rs`.
func macPageMargin(for width: CGFloat) -> CGFloat {
    if width >= 1600 { return 60 }
    if width >= 1280 { return 48 }
    return 36
}

/// Six stops of a cosine between two shades, so no line shows where either ends.
func macEased(_ colour: Color, from: CGFloat, to end: CGFloat = 1) -> [Gradient.Stop] {
    [1, 0.933, 0.75, 0.5, 0.25, 0.067, 0].enumerated().map { step, share in
        .init(color: colour.opacity(from * share), location: end * CGFloat(step) / 6)
    }
}

/// Said by a page that has been scrolled out from under the bar, which then stands on its own ground.
struct MacScrolled: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

/// Where the menu leads that is not an address: the page of faces with something open on it, and the
/// place in Settings that moves a profile to another account.
struct MacMenuTo {
    var faces: (MacSent) -> Void = { _ in }
    var transfer: () -> Void = {}
}

private struct MacMenuToKey: EnvironmentKey { static let defaultValue = MacMenuTo() }

extension EnvironmentValues {
    var macMenuTo: MacMenuTo {
        get { self[MacMenuToKey.self] }
        set { self[MacMenuToKey.self] = newValue }
    }
}

/// One line of the menu under the viewer's picture, under the faces of the other profiles.
enum MacMenuItem: Hashable, CaseIterable {
    case switchProfile, manage, transfer, settings, help, signOut

    /// The lines a viewer has. A visitor has no profiles and nothing to sign out of. A child has the
    /// way to another profile and none to the account.
    static func shown(signedIn: Bool, kids: Bool, mayMove: Bool) -> [MacMenuItem] {
        guard signedIn else { return [.settings, .help] }
        if kids { return [.switchProfile, .help, .signOut] }
        return mayMove ? [.manage, .transfer, .settings, .help, .signOut] : [.manage, .settings, .help, .signOut]
    }

    var word: String {
        switch self {
        case .switchProfile: "menu.switch"
        case .manage: "profiles.manage"
        case .transfer: "settings.transfer"
        case .settings: "menu.settings"
        case .help: "menu.help"
        case .signOut: "menu.sign_out"
        }
    }

    /// The way out has no picture, as it is no place to go.
    var drawing: MacDrawing? {
        switch self {
        case .switchProfile: .shared("icon_person")
        case .manage: .shared("icon_pencil")
        case .transfer: .transfer
        case .settings: .shared("icon_gear")
        case .help: .shared("icon_question")
        case .signOut: nil
        }
    }

    @MainActor func open(_ shell: Shell, _ to: MacMenuTo) {
        switch self {
        case .switchProfile: shell.go(Address.profiles)
        case .manage: to.faces(.manage)
        case .transfer: to.transfer()
        case .settings: shell.go(Address.settings)
        case .help: shell.go(Address.help)
        case .signOut: shell.act(.signOut(ActionSignOut(everywhere: false)))
        }
    }
}

/// One line of the menu: another profile, or a place to go.
enum MacMenuRow: Hashable { case profile(String), item(MacMenuItem) }

func macNavAddress(_ item: NavItem) -> String {
    item.screen == .genre ? Address.genre + item.genre : Address.of(item.screen.word)
}

/// True for the place in the bar the viewer is on. Home and the kids' home name no screen of their own.
func macNavHere(_ route: RouteTarget?, _ item: NavItem) -> Bool {
    guard let route else { return false }
    let screen: ScreenName? = switch route.target {
    case .home: .home
    case .kidsHome: .kids
    default: route.hasScreen ? route.screen : nil
    }
    return screen == item.screen && (route.hasGenre ? route.genre : "") == (item.hasGenre ? item.genre : "")
}

/// The frame around every page but a title's and the player. Its controls float over the page on frosted
/// glass: the brand at the leading edge, the places to go in one capsule in the middle, and what belongs
/// to the viewer at the trailing edge. The desktop window's bar is this one (`browse.rs`, `bar`); the web
/// keeps a flat bar of its own, as high as this, so everything under the two stands in the same place.
struct MacShellScaffold<Content: SwiftUI.View>: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    /// True when the page runs up under the bar and leaves room for it itself.
    var bleeds = false
    var searchField: AnyView? = nil
    @ViewBuilder let content: () -> Content

    @State private var hovered: String?
    @State private var menuOpen = false
    @State private var scrolled = false
    /// True once a key has moved through the menu: only then is the line it is on drawn.
    @State private var menuByKey = false
    @FocusState private var menuAt: MacMenuRow?
    @Environment(\.accessibilityReduceMotion) private var still
    @Environment(\.macWindowButtons) private var windowButtons
    @Environment(\.macMenuTo) private var menuTo
    @Namespace private var glass

    private static var chip: CGSize { CGSize(width: 78, height: macChromeControl) }

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)

            ZStack(alignment: .top) {
                Back.ignoresSafeArea()

                content()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .padding(.top, bleeds ? 0 : macChromeRoom)
                    .onPreferenceChange(MacScrolled.self) { [$scrolled] now in $scrolled.wrappedValue = now }
                    .accessibilityHidden(menuOpen)

                VStack(spacing: 6) {
                    bar(margin: margin, wide: geo.size.width)
                    if seen.offline { MacOfflineLine(shell: shell, seen: seen) }
                }
                .accessibilityHidden(menuOpen)

                if menuOpen {
                    // A press anywhere else shuts it.
                    Color.clear.contentShape(Rectangle()).onTapGesture { menuOpen = false }
                        .accessibilityHidden(true)
                    menu
                        .accessibilityAddTraits(.isModal)
                        .padding(.top, (macChromeHeight + Self.chip.height) / 2 + 8)
                        .padding(.trailing, margin)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
            .background(Back)
            .onChange(of: seen.route) { _, _ in menuOpen = false }
            .modifier(MacPeekLayer(shell: shell, seen: seen, window: geo.size))
        }
    }

    private var here: ScreenName? { seen.route.flatMap { $0.hasScreen ? $0.screen : nil } }

    /// Signed in with a profile, or in the kids' home, which has no bell.
    private var isSignedIn: Bool { seen.active != nil || !seen.profiles.isEmpty }

    private func bar(margin: CGFloat, wide: CGFloat) -> some SwiftUI.View {
        let focused = searchField != nil || here == .settings || here == .help

        // The window's own buttons stay at the physical top left on a page of either direction.
        let start = seen.rtl ? margin : max(margin, windowButtons)
        let end = seen.rtl ? max(margin, windowButtons) : margin

        return ZStack {
            HStack(spacing: 0) {
                HStack(spacing: 12) {
                    // The account pages and Help have a way back of their own, over what they list.
                    if searchField != nil {
                        mark("icon_back", says: macFallbackWord(seen, "common.back", "Back"), id: "nav.back") { shell.back() }
                    }
                    Button { shell.go(Address.home) } label: {
                        Lockup(36).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .says(seen.brand.isEmpty ? macFallbackWord(seen, "nav.home", "Home") : seen.brand)
                }
                Spacer(minLength: 0)
                viewer.macGlassGroup()
            }
            .padding(.leading, start)
            .padding(.trailing, end)

            if !focused {
                let ends = margin + Self.chip.width + CGFloat(isSignedIn ? 2 : 1) * (8 + macChromeControl)
                places(MacCapsule(seen, wide: wide, from: start + Lockup.wide(36) + 12, to: wide - (end - margin) - ends - 12), wide: wide)
            }
        }
        .frame(height: macChromeHeight)
        .background(alignment: .top) {
            ZStack(alignment: .top) {
                MacBarShade(strength: 0.7, high: macChromeHeight).opacity(scrolled ? 0 : 1)
                // The page goes on under the glass. Behind the brand it is all but gone.
                VStack(spacing: 0) {
                    Back.opacity(0.97).frame(height: macChromeHeight * 0.7)
                    MacBarShade(strength: 0.97, high: macChromeHeight * 0.7)
                }
                .opacity(scrolled ? 1 : 0)
            }
            .animation(.linear(duration: 0.2), value: scrolled)
            .accessibilityHidden(true)
        }
    }

    private func places(_ capsule: MacCapsule, wide: CGFloat) -> some SwiftUI.View {
        let tabs = macBarTabs(seen.nav)
        return HStack(spacing: MacCapsule.gap) {
            ForEach(Array(zip(tabs, capsule.wides)), id: \.0.id) { item, itsWidth in
                let on = macNavHere(seen.route, item)
                let shape = MacRounded(Corner.button)
                Button { shell.go(macNavAddress(item)) } label: {
                    Text(item.label)
                        .brand(MacCapsule.type(wide).size, on ? 600 : 500)
                        .foregroundStyle(.white.opacity(on || hovered == item.id ? 1 : 0.86))
                        .lineLimit(1)
                        .frame(width: itsWidth, height: 46)
                        .background {
                            if on {
                                // One highlight for the whole capsule, so it slides from place to place.
                                shape.fill(Color.white.opacity(0.22)).macRim(Corner.button).matchedGeometryEffect(id: "here", in: glass)
                            } else if hovered == item.id {
                                shape.fill(Color.white.opacity(0.1))
                            }
                        }
                        .contentShape(shape)
                }
                .buttonStyle(.plain)
                .onHover { hover(item.id, $0) }
                .saysItsWords(on: on)
                .accessibilityIdentifier("nav.\(item.screen.word)")
            }
        }
        .padding(.horizontal, MacCapsule.beside)
        .padding(.vertical, 6)
        .macGlass(Corner.button)
        .padding(.leading, capsule.left)
        .frame(maxWidth: .infinity, alignment: .leading)
        .animation(still ? nil : .snappy(duration: 0.24), value: seen.route)
    }

    private var viewer: some SwiftUI.View {
        HStack(spacing: 8) {
            if let searchField {
                searchField.frame(width: 400, alignment: .trailing)
            } else if here != .settings && here != .help {
                mark("icon_search", says: macFallbackWord(seen, "nav.search", "Search"), id: "nav.search") { shell.go(Address.search) }
                if isSignedIn {
                    mark("icon_bell", says: macFallbackWord(seen, "notifications.title", "Notifications"), id: "nav.notifications",
                         on: here == .notifications, count: seen.unreadNotifications) { shell.go(Address.notifications) }
                }
            }
            // Everything about the viewer that is not a page is behind this one picture, for a
            // visitor too: where accounts are off nobody signs in, and Settings is still theirs.
            face(seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first)
        }
    }

    private func face(_ active: Profile?) -> some SwiftUI.View {
        let round = Corner.field / 2
        return Button {
            menuOpen.toggle()
            menuByKey = false
        } label: {
            HStack(spacing: 6) {
                if let active {
                    ProfileAvatar(
                        pictures: shell.pictures,
                        profile: macResolvedAvatarProfile(active, in: seen.profiles),
                        server: seen.server,
                        size: 38,
                        cornerRadius: round
                    )
                } else {
                    Icon("icon_person", 26, tint: .white)
                        .frame(width: 38, height: 38)
                        .background(Accent, in: MacRounded(round))
                }
                Icon("icon_caret_down", 18, tint: .white)
                    .rotationEffect(.degrees(menuOpen ? 180 : 0))
                    .animation(still ? nil : .easeOut(duration: 0.16), value: menuOpen)
            }
            .padding(.leading, (macChromeControl - 38) / 2)
            .frame(width: Self.chip.width, height: Self.chip.height, alignment: .leading)
            .macGlass(Corner.card, lit: menuOpen || hovered == "nav.profiles")
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hover("nav.profiles", $0) }
        .accessibilityLabel(macFallbackWord(seen, "say.more_options", "More options"))
        .accessibilityIdentifier("nav.profiles")
    }

    /// The other profiles, each one press away. A child changes profile on the page of faces.
    private var others: [Profile] {
        guard let active = seen.profiles.first(where: { $0.id == seen.active }), !active.kids else { return [] }
        return seen.profiles.filter { $0.id != active.id }
    }

    private var menuItems: [MacMenuItem] {
        let kids = seen.profiles.first { $0.id == seen.active }?.kids == true
        return MacMenuItem.shown(signedIn: isSignedIn, kids: kids, mayMove: !macMayMove(seen.profiles).isEmpty)
    }

    private func open(_ row: MacMenuRow) {
        menuOpen = false
        switch row {
        case .item(let item): item.open(shell, menuTo)
        case .profile(let id):
            if seen.profiles.first(where: { $0.id == id })?.hasPin_p == true {
                menuTo.faces(.enter(id))
            } else {
                shell.act(.enterProfile(ActionEnterProfile(profile: id)))
            }
        }
    }

    /// The website's own menu (`.top-menu`): 250 wide, lines of 48 with 4 between two of a kind, and the
    /// way out under a line of its own.
    private var menu: some SwiftUI.View {
        let rows = others.map { MacMenuRow.profile($0.id) } + menuItems.map(MacMenuRow.item)
        return VStack(spacing: 0) {
            VStack(spacing: 4) {
                ForEach(others) { one in
                    let says = one.hasPin_p ? seen.say("say.profile_locked").replacingOccurrences(of: "{name}", with: one.name) : one.name
                    menuRow(.profile(one.id), id: one.id, words: one.name, says: says) {
                        ProfileAvatar(
                            pictures: shell.pictures,
                            profile: macResolvedAvatarProfile(one, in: seen.profiles),
                            server: seen.server,
                            size: 32,
                            cornerRadius: Corner.field / 2
                        )
                    }
                }
            }
            VStack(spacing: 4) {
                ForEach(menuItems, id: \.self) { item in
                    let words = seen.say(item.word)
                    menuRow(.item(item), id: item.word, words: words, says: words) {
                        if let drawing = item.drawing { MacDrawn(drawing: drawing, tint: Muted) }
                    }
                    .padding(.top, item == .signOut ? 4 : 0)
                    .overlay(alignment: .top) {
                        if item == .signOut {
                            Color.white.opacity(0.16).frame(height: 1).padding(.horizontal, -5)
                        }
                    }
                }
            }
        }
        .padding(5)
        .frame(width: 250)
        .background(Raised, in: MacRounded(Corner.card))
        .shadow(color: .black.opacity(0.6), radius: 16, y: 12)
        .onAppear { menuAt = rows.first }
        .onKeyPress(phases: .down) { press in
            guard let at = menuAt.flatMap(rows.firstIndex) ?? rows.indices.first else { return .ignored }
            switch press.key {
            case .downArrow: menuAt = rows[(at + 1) % rows.count]
            case .upArrow: menuAt = rows[(at + rows.count - 1) % rows.count]
            case .home: menuAt = rows.first
            case .end: menuAt = rows.last
            case .escape, .tab: menuOpen = false
            case .return, .space: open(rows[at])
            default: return .ignored
            }
            menuByKey = true
            return .handled
        }
    }

    private func menuRow(_ row: MacMenuRow, id: String, words: String, says: String,
                         @ViewBuilder lead: () -> some SwiftUI.View) -> some SwiftUI.View {
        let lit = hovered == id || (menuByKey && menuAt == row)
        return Button { open(row) } label: {
            HStack(spacing: 12) {
                lead()
                Text(words).brand(16).foregroundStyle(.white).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 12)
            .frame(height: 48)
            .background(Color.white.opacity(lit ? 0.1 : 0), in: MacRounded(Corner.field))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable()
        .focused($menuAt, equals: row)
        .focusEffectDisabled()
        .onHover { hover(id, $0) }
        .says(says)
        .accessibilityIdentifier(id)
    }

    private func hover(_ id: String, _ on: Bool) {
        hovered = on ? id : (hovered == id ? nil : hovered)
    }

    /// One of the bar's plain pictures.
    private func mark(_ icon: String, says: String, id: String, on: Bool = false, count: Int = 0,
                      action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Icon(icon, 22, tint: .white)
                .frame(width: macChromeControl, height: macChromeControl)
                .overlay(alignment: .topTrailing) {
                    if count > 0 {
                        Text(number(count > 9 ? "9+" : count))
                            .brand(10, 700)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 4)
                            .frame(minWidth: 17, minHeight: 17)
                            .background(macBellBadgeColor, in: MacRounded(Corner.chipEnd))
                            .offset(x: 2, y: -1)
                    }
                }
                .macGlass(Corner.button, lit: on || hovered == id)
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .onHover { hover(id, $0) }
        .says(says, on: on)
        .accessibilityIdentifier(id)
    }
}

/// The bell's unread count uses the brand accent role, matching Web and Desktop.
let macBellBadgeColor = Accent

/// The primary destinations that fit the bar. Genre pages come from `/v1/nav` alongside them
/// (thirty or more on a real catalogue) and live on their own pages, matching Vision and TV.
func macBarTabs(_ nav: [NavItem]) -> [NavItem] {
    nav.filter { $0.screen != .genre }
}

/// The genre pages of `page`, which is Films or Series. The first word of a genre page's id says what
/// it holds, and `kids.` holds both. The website's and the desktop window's `NavItem::is_genre_of`.
func macGenres(_ nav: [NavItem], of page: ScreenName) -> [NavItem] {
    let kinds: Set<Substring> = switch page {
    case .films: ["film", "kids-film", "kids"]
    case .series: ["series", "kids-series", "kids"]
    default: []
    }
    return nav.filter { $0.screen == .genre && kinds.contains($0.genre.prefix { $0 != "." }) }
}

/// The entry whose name stands over the page of this screen: Films, Series, or one genre.
func macOver(_ nav: [NavItem], screen: ScreenName?, genre: String) -> NavItem? {
    switch screen {
    case .films, .series: nav.first { $0.screen == screen }
    case .genre: nav.first { $0.screen == .genre && $0.genre == genre }
    default: nil
    }
}

/// Where the capsule stands and how wide each place in it is: in the middle of the window, or as near
/// it as the brand and the viewer's controls leave, and squeezed only when the room runs out. The
/// desktop window's rule (`browse.rs`, `bar`).
struct MacCapsule: Equatable {
    static let gap: CGFloat = 2
    static let beside: CGFloat = 6

    /// The type of a place to go and the air at each end of it, both less in a narrow window.
    static func type(_ wide: CGFloat) -> (size: CGFloat, beside: CGFloat) { wide <= 1140 ? (15, 10) : (17, 20) }

    let left: CGFloat
    let wides: [CGFloat]

    init(words: [CGFloat], wide: CGFloat, from: CGFloat, to: CGFloat) {
        let own = words.map { $0 + 2 * Self.type(wide).beside }
        let edges = CGFloat(max(words.count - 1, 0)) * Self.gap + 2 * Self.beside
        let all = own.reduce(0, +)
        let squeeze = all > 0 ? min(1, max(0, to - from - edges) / all) : 1
        let capsule = all * squeeze + edges
        left = min(max((wide - capsule) / 2, from), max(to - capsule, from))
        wides = own.map { $0 * squeeze }
    }

    @MainActor init(_ seen: Seen, wide: CGFloat, from: CGFloat, to: CGFloat) {
        let words = macBarTabs(seen.nav).map { BrandFont.wide($0.label, Self.type(wide).size, macNavHere(seen.route, $0) ? 600 : 500) }
        self.init(words: words, wide: wide, from: from, to: to)
    }
}

/// The page's own colour behind the bar's controls, gone before it reaches the page.
private struct MacBarShade: SwiftUI.View {
    let strength: CGFloat
    let high: CGFloat

    var body: some SwiftUI.View {
        LinearGradient(stops: macEased(Back, from: strength), startPoint: .top, endPoint: .bottom)
            .frame(height: high)
            .allowsHitTesting(false)
    }
}
