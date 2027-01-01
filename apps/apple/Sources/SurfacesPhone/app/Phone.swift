import Contract
import Ports
import SwiftUI

/// The root of the phone and tablet app: the language's direction, digits, plural forms and text
/// size, then the page the core routes to, the bar over it and the sheet over both.
public struct Phone: View {
    let shell: Shell
    @State private var place: Place
    @State private var search = SearchState()
    /// The page a title or the settings were opened from. It stays as it was under them, so going
    /// back finds it where it was left.
    @State private var ground: RouteTarget? = nil
    /// How far a swipe from the page's edge has drawn it aside.
    @State private var aside: CGFloat = 0
    @Environment(\.dynamicTypeSize) private var type
    @Environment(\.accessibilityReduceMotion) private var still

    public init(shell: Shell) {
        self.init(shell: shell, place: Place())
    }

    init(shell: Shell, place: Place) {
        self.shell = shell
        _place = State(initialValue: place)
    }

    public var body: some View {
        let seen = shell.seen
        BrandFont.scale = min(max(CGFloat(Double(seen.words["language.text_scale"] ?? "") ?? 1), 0.8), 1.4)
        BrandFont.asked = asked(type)
        Speaking.digits = seen.words["language.digits"] ?? "latn"
        Speaking.code = seen.language.isEmpty ? "en" : seen.language
        // Who is watching is asked again in place of whatever is up: the page, what lies under it, its
        // sheets and the saved films make way, so nothing of them is seen, read or gone back to.
        let asks = seen.asksWho
        let route = seen.stands
        let savedOpen = place.savedOpen && !asks
        let over = route.map { !$0.isGround } ?? false
        let below = over ? ground : route
        return GeometryReader { room in
            ZStack {
                Back.ignoresSafeArea()
                if let below, below.isGround, !asks, !seen.profiles.isEmpty || !over {
                    Pages(shell: shell, seen: seen, search: search, place: below)
                        .id("\(below.address) \(BrandFont.asked)")
                        .transition(.opacity)
                        // Out of sight and out of reach while something stands over it.
                        .allowsHitTesting(!over)
                        .unread(over || savedOpen || place.sheet != nil)
                        .overlay { if over { Color.black.opacity(0.4 * (1 - aside / max(1, room.size.width))).ignoresSafeArea().allowsHitTesting(false) } }
                }
                if over, let route {
                    page(seen, route)
                        .background(Back.ignoresSafeArea())
                        .id(asks ? "who" : route.target == .title ? route.address : route.target == .screen ? route.screen.word : String(route.target.rawValue))
                        // A page is set again when the text size changes under it, a film goes on.
                        .id(route.target == .watch ? 1 : BrandFont.asked)
                        .offset(x: seen.rtl ? -aside : aside)
                        .transition(.asymmetric(insertion: comes(from: .trailing, still).combined(with: .opacity), removal: .opacity))
                        .unread(!asks && (savedOpen || place.sheet != nil))
                }
                if savedOpen {
                    let apart = route == nil || route?.target == .wait || route?.target == .start
                    SavedPage(shell: shell, seen: seen, offline: apart)
                        .background(Back.ignoresSafeArea())
                        .id(BrandFont.asked)
                        .transition(.asymmetric(insertion: comes(from: .trailing, still).combined(with: .opacity), removal: .opacity))
                        .unread(place.sheet != nil)
                }
                if savedOpen ? !place.choosing : route?.keepsBar == true, !seen.nav.isEmpty || (seen.active != nil && !savedOpen) {
                    BarAtFoot(pictures: shell.pictures, items: makeBarItems(shell: shell, seen: seen, here: savedOpen ? "mine" : place.tab.word, leave: place.closeSaved) { place.topAsked += 1 })
                        .overlay(alignment: .bottomTrailing) { KidsPill(shell: shell, seen: seen, wide: room.size.width) }
                        .unread(place.sheet != nil)
                }
                // Before the server has answered: what is kept here can still be played without
                // overlapping Door's Sign In button.
                if !savedOpen, canOpenSaved, route == nil || route?.target == .wait {
                    QuietButton(word: seen.anyWords["downloads.title"] ?? "", high: 48) { place.openSaved() }
                        .padding(.bottom, 24)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                }
                if !asks, let said = place.said { Said(word: said, above: route?.keepsBar == true) }
                if !asks { SheetLayer(says: seen.words["say.close"] ?? "") }
            }
            .animation(.easeOut(duration: 0.25), value: seen.route)
            .simultaneousGesture(backSwipe(route, room.size.width, seen.rtl))
        }
        .environment(place)
        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
        .preferredColorScheme(.dark)
        // The reference draws no line for how far a page is scrolled.
        .scrollIndicators(.hidden)
        .onAppear { arrived(seen, leaveSaved: false) }
        .onChange(of: seen.route) { _, _ in arrived(seen, leaveSaved: true) }
        .onChange(of: seen.notices) { _, _ in
            // A notice about a page that is not there is drawn by the page itself; the player, the
            // doors and the gate have places of their own for theirs.
            let homes: Set<ScreenName> = [.home, .kids]
            let sameScreen = seen.screen.map { screen in
                let want = route?.page ?? .home
                return screen.name == want || (homes.contains(screen.name) && homes.contains(want))
            } ?? false
            let shown = route?.isGround == true ? sameScreen : route?.target == .title && seen.detail?.title == route?.title
            if shown, let word = seen.notice { place.say(seen.words[word] ?? word) }
        }
        .onChange(of: seen.asksWho) { _, asks in
            guard asks else { return }
            aside = 0
            place.close()
            place.closeSaved()
        }
        .onChange(of: seen.active) { _, _ in
            search = SearchState()
            ground = nil
        }
    }

    /// There is a place to keep files and someone they are kept for.
    private var canOpenSaved: Bool { shell.downloads != nil && shell.seen.active != nil }

    private func arrived(_ seen: Seen, leaveSaved: Bool) {
        aside = 0
        place.follow(seen.route, seen, leaveSaved: leaveSaved)
        if let route = seen.route, route.isGround { ground = route }
    }

    /// The system's own way back: a drag from the edge the page came in by. The core holds the
    /// path, not a navigation stack, so the phone draws the drag itself.
    private func backSwipe(_ route: RouteTarget?, _ wide: CGFloat, _ rtl: Bool) -> some Gesture {
        #if os(tvOS)
        TapGesture()
        #else
        DragGesture(minimumDistance: 12, coordinateSpace: .global)
            .onChanged { drag in
                guard goesBack(route), place.sheet == nil else { return }
                let from = rtl ? wide - drag.startLocation.x : drag.startLocation.x
                let moved = rtl ? -drag.translation.width : drag.translation.width
                guard from < 24, moved > 0, moved > abs(drag.translation.height) || aside > 0 else { return }
                aside = route?.isGround == true || place.steps.count > place.floor ? 0 : moved
            }
            .onEnded { drag in
                let from = rtl ? wide - drag.startLocation.x : drag.startLocation.x
                let moved = rtl ? -drag.translation.width : drag.translation.width
                let thrown = rtl ? -drag.predictedEndTranslation.width : drag.predictedEndTranslation.width
                guard goesBack(route), place.sheet == nil, from < 24, moved > abs(drag.translation.height) else {
                    withAnimation(.easeOut(duration: 0.2)) { aside = 0 }
                    return
                }
                if moved > wide / 3 || thrown > wide * 0.6 {
                    if place.pop() { return }
                    guard route?.isGround != true else { return shell.back() }
                    withAnimation(.easeOut(duration: 0.18)) { aside = wide } completion: { shell.back() }
                } else {
                    withAnimation(.easeOut(duration: 0.2)) { aside = 0 }
                }
            }
        #endif
    }

    private func goesBack(_ route: RouteTarget?) -> Bool {
        guard let route else { return false }
        switch route.target {
        case .title: return true
        case .screen: return ![.home, .kids, .search, .mine, .clips].contains(route.screen)
        default: return false
        }
    }

    @ViewBuilder
    private func page(_ seen: Seen, _ route: RouteTarget?) -> some View {
        let words = seen.anyWords
        switch route?.target {
        case .start: Door(shell: shell, seen: seen)
        case .signIn: SignIn(shell: shell, seen: seen)
        case .activate: ActivateView(shell: shell, seen: seen)
        case .profiles: GateView(shell: shell, seen: seen)
        case .title: Title(shell: shell, seen: seen)
        case .watch: Watch(shell: shell, seen: seen)
        case .screen: Pages(shell: shell, seen: seen, search: search)
        case .notFound:
            Problem(title: words["problem.not_found"] ?? "", help: words["problem.not_found.help"] ?? "", action: words["nav.home"] ?? "") {
                shell.go(Address.home)
            }
        case .upgrade:
            VStack(spacing: 0) {
                Mark(64)
                Problem(title: words["problem.upgrade"] ?? "", help: words["problem.upgrade.help"] ?? "").frame(maxHeight: 180)
            }
        default:
            // Before the core has answered at all.
            if seen.offline {
                Problem(title: words["problem.offline"] ?? "", help: words["problem.offline.help"] ?? "", action: words["problem.retry"] ?? "") { shell.retry() }
            } else {
                Mark(64)
            }
        }
    }
}

/// The sheet over the page: the page darkens behind it, and a tap beside it, a pull down or the
/// reader's own way out closes it.
private struct SheetLayer: View {
    @Environment(Place.self) private var place
    let says: String
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var pulled: CGFloat = 0

    var body: some View {
        if let sheet = place.sheet {
            ZStack {
                Color.black.opacity(place.dims ? 0.72 : 0)
                    .contentShape(Rectangle())
                    .ignoresSafeArea()
                    .onTapGesture { place.close() }
                    .accessibilityHidden(true)
                    .transition(.opacity)
                sheet
                    .offset(y: pulled)
                    #if !os(tvOS)
                    .simultaneousGesture(
                        DragGesture(minimumDistance: 16)
                            .onChanged { drag in
                                guard drag.startLocation.y < 90, drag.translation.height > abs(drag.translation.width) else { return }
                                pulled = max(0, drag.translation.height)
                            }
                            .onEnded { drag in
                                if pulled > 110 || (pulled > 0 && drag.predictedEndTranslation.height > 260) { place.close() }
                                withAnimation(.easeOut(duration: 0.2)) { pulled = 0 }
                            }
                    )
                    #endif
                    .transition(comes(from: .bottom, still).combined(with: .opacity))
            }
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
            .accessibilityAction(.escape) { place.close() }
            .zIndex(5)
        }
    }
}

/// A small word at the foot of the page: what was refused, or that it was done.
private struct Said: View {
    let word: String
    let above: Bool

    var body: some View {
        Text(word)
            .brand(15, 500)
            .foregroundStyle(Back)
            .multilineTextAlignment(.center)
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(.white, in: RoundedRectangle(cornerRadius: Corner.card))
            .padding(.horizontal, 20)
            .padding(.bottom, above ? barRoom + 4 : 24)
            .frame(maxWidth: 520, maxHeight: .infinity, alignment: .bottom)
            .transition(.opacity)
            .zIndex(6)
            .allowsHitTesting(false)
    }
}

/// On a tablet, the way to the children's profile stands at the foot of the page's end, beside the
/// bar (reference: `store_screens/ipad_1.jpg`). Drawn only when the account has such a profile and
/// it is not the one in use.
private struct KidsPill: View {
    let shell: Shell
    let seen: Seen
    let wide: CGFloat

    var body: some View {
        if wide >= 600, let kids = seen.profiles.first(where: \.kids), kids.id != seen.active, seen.route?.target != .title {
            Button { shell.act(.enterProfile(ActionEnterProfile(profile: kids.id))) } label: {
                HStack(spacing: 8) {
                    ProfileAvatar(pictures: shell.pictures, profile: kids, server: seen.server, size: 28, cornerRadius: 6)
                    Text(kids.name).brand(15, 600).foregroundStyle(.white).lineLimit(1)
                    Onward(size: 20)
                }
                .padding(.horizontal, 14)
                .frame(height: grown(48))
                .background(sheetFill.opacity(0.97), in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
                .overlay(RoundedRectangle(cornerRadius: min(Corner.button, 24)).stroke(hairline, lineWidth: 1))
            }
            .buttonStyle(Pressed())
            .saysItsWords()
            .padding(.trailing, 20)
            .padding(.bottom, 24)
        }
    }
}
