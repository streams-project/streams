import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// What the whole phone shares and no one page owns: the tab the viewer is in, the sheet over the
/// page, and the ask to go back to the top of a page whose tab was tapped again.
@Observable
@MainActor
final class Place {
    /// The bar's own place, which a title or a notice opened from it does not change.
    var tab: ScreenName = .home
    /// Counts the taps on the tab already open.
    var topAsked = 0
    private(set) var sheet: AnyView?
    /// The pages opened one over another inside the settings, the last in view. The core has one
    /// address for all of them.
    private(set) var steps: [SettingsStep] = []
    /// How many of them were there on arrival. Going back from the first of those leaves the
    /// settings, since the viewer never saw the page under it.
    private(set) var floor = 0
    /// Whether the way in was asked for by someone new. The core has one address for signing in and
    /// for joining.
    var joining = false
    /// The page of downloads lies over whatever opened it, and goes when anything else is opened.
    private(set) var savedOpen = false
    /// Its rows are being chosen for deleting, and the bar gives way to the button.
    var choosing = false
    /// The last file asked for would not play.
    private(set) var didNotOpen = false
    /// Whether the page darkens behind what lies over it.
    private(set) var dims = true
    /// A small word at the foot of the page, said once.
    private(set) var said: String?
    private var saying: Task<Void, Never>?
    /// How many notices the app had heard when the page in view was asked for. One more, with no
    /// page to show, is the page's own refusal.
    private var heard = 0

    /// Settles which page of the settings is met first. Said before going to their address.
    func enter(_ steps: [SettingsStep]) {
        self.steps = steps
        floor = steps.count
    }

    func push(_ step: SettingsStep) {
        withAnimation(.easeOut(duration: 0.25)) { steps.append(step) }
    }

    /// Goes one page back inside the settings, and says whether there was one to go back to.
    func pop() -> Bool {
        guard steps.count > floor else { return false }
        withAnimation(.easeOut(duration: 0.22)) { _ = steps.removeLast() }
        return true
    }

    /// Lays this over the page, which darkens behind a sheet and stays as it is behind a menu.
    func show(dims: Bool = true, @ViewBuilder _ content: () -> some SwiftUI.View) {
        let made = AnyView(content())
        self.dims = dims
        withAnimation(.easeOut(duration: 0.28)) { sheet = made }
    }

    func close() {
        withAnimation(.easeIn(duration: 0.2)) { sheet = nil }
    }

    /// Says a word at the foot of the page for a while, then takes it away.
    func say(_ word: String) {
        guard !word.isEmpty else { return }
        saying?.cancel()
        withAnimation(.easeOut(duration: 0.2)) { said = word }
        saying = Task { [weak self] in
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            withAnimation(.easeIn(duration: 0.2)) { self?.said = nil }
        }
    }

    func openSaved() {
        didNotOpen = false
        withAnimation(.easeOut(duration: 0.25)) { savedOpen = true }
    }

    func closeSaved() {
        withAnimation(.easeOut(duration: 0.22)) { savedOpen = false }
    }

    /// Plays a file this device keeps.
    func open(_ shell: Shell, _ item: DownloadView) async {
        didNotOpen = false
        didNotOpen = await shell.downloads?.play(item.key) != true
        if didNotOpen, !savedOpen { openSaved(); didNotOpen = true }
    }

    /// Whether the page in view was refused while nothing of it is there to show.
    func refused(_ seen: Seen) -> Bool { seen.notices > heard || seen.offline }

    /// The app has gone to a page: the bar follows it, and a sheet over the old one goes.
    func follow(_ route: RouteTarget?, _ seen: Seen, leaveSaved: Bool = true) {
        heard = seen.notices
        if sheet != nil { close() }
        if leaveSaved, savedOpen { closeSaved() }
        guard let route else { return }
        if route.target != .screen || route.screen != .settings { enter([]) }
        switch route.target {
        case .home, .kidsHome: tab = .home
        case .screen:
            switch route.screen {
            case .search: tab = .search
            case .mine, .myList, .activity: tab = .mine
            case .clips: tab = .clips
            case .home, .kids, .series, .films, .genre, .new, .games, .language: tab = .home
            default: break
            }
        default: break
        }
    }
}

/// The page under a phone's floating bar has to end this far above the foot, so its last line can
/// be scrolled clear of the bar (reference: a container 84.7 high standing 24 above the foot).
let barRoom: CGFloat = PhoneTokens.barRoom

/// A page inside the settings.
enum SettingsStep: Hashable {
    case account
    case password
    case devices
    case transfer
    case addProfile
    case profile(String)
    case language(String)
    case restrictions(String)
    case lock(String)
    case icon(String)
    case spoken
    case subtitles
    case network
    case policy(String, String)
}

extension RouteTarget {
    /// The address this place is reached by, for asking for it again.
    var address: String {
        switch target {
        case .home: Address.home
        case .kidsHome: Address.kids
        case .title: titleAddress(title)
        case .screen: screen == .genre ? Address.genre + genre : Address.of(screen.word)
        default: Address.home
        }
    }

    /// A page the core reads for the app and the bar's tabs stand on. A title, the notices and the
    /// settings open over one of these and leave it as it was.
    var isGround: Bool {
        switch target {
        case .home, .kidsHome: true
        case .screen: ![.notifications, .settings, .help, .myList, .activity].contains(screen)
        default: false
        }
    }

    /// The name of the page the core reads for this place.
    var page: ScreenName {
        switch target {
        case .home: .home
        case .kidsHome: .kids
        default: screen
        }
    }

    /// Whether the floating bar stands over this page. The reference keeps it on its main pages, on
    /// a title and on the notices, and takes it away on the list, the settings and the player.
    var keepsBar: Bool {
        switch target {
        case .home, .kidsHome, .title: true
        case .screen: ![.settings, .help, .myList, .activity].contains(screen)
        default: false
        }
    }
}
