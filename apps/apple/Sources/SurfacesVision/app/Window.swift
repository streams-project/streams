import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The root of the window: whichever screen the address names, beside the bar where it has one.
///
/// The window's ground is the brand's (`Back`), as on the televisions, by the owner's decision of
/// 2026-12-31. The system's glass is kept for what floats (`app/Surface.swift`).
///
/// Where the window goes is the viewer's: the system remembers where they put it and this file does
/// not ask for a position. That is the ordinary sense of reach -- a session here lasts a film, not a
/// minute, and the one thing certain about a comfortable place to watch from is that this code does
/// not know it. What the app owes that session is a floor under the window's size, controls at the
/// end of the window nearest a resting hand (`NavBar`), and nothing that has to be held.
public struct Window: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let cinema: FullPlayer?
    @State private var store = DetailStore()
    @State private var search = SearchState()
    @State private var opened = false
    @Environment(\.dynamicTypeSize) private var type

    /// `cinema` is the system's own full player, from the app that has it to give.
    public init(shell: Shell, seen: Seen, cinema: FullPlayer? = nil) {
        self.shell = shell
        self.seen = seen
        self.cinema = cinema
    }

    public var body: some SwiftUI.View {
        BrandFont.scale = min(max(CGFloat(Double(seen.words["language.text_scale"] ?? "") ?? 1), 0.8), 1.4)
        BrandFont.asked = asked(type)
        Speaking.digits = seen.words["language.digits"] ?? "latn"
        Speaking.code = seen.language.isEmpty ? "en" : seen.language
        return ZStack {
            Back.ignoresSafeArea()
            if keepsBar {
                let entries = entriesOf(seen.nav, seen.words)
                Tabs(entries: entries, here: entryHere(seen, entries), chosenWord: seen.say("say.chosen"), go: shell.go) {
                    ZStack {
                        Back.ignoresSafeArea()
                        screen
                    }
                }
            } else {
                screen
            }
            if !opened { Opening(ready: arrived) { opened = true }.transition(.opacity) }
        }
        // A smallest size and no largest one. Above the floor the viewer decides, and a film is the
        // reason: the screen can be as large as the room allows.
        .frame(minWidth: windowLeast.width, minHeight: windowLeast.height)
        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
        .id(BrandFont.asked)
        .onChange(of: seen.active) { _, _ in
            search = SearchState()
            store = DetailStore()
        }
    }

    /// True once there is a page to show under the opening.
    private var arrived: Bool {
        guard !seen.words.isEmpty, let target = seen.stands?.target, target != .wait else { return false }
        return switch target {
        case .home, .kidsHome: screenHere(seen) || seen.offline
        default: true
        }
    }

    /// The pages of titles and what is reached from them. The doors, the profiles and the player
    /// have the window to themselves, as on the televisions.
    private var keepsBar: Bool {
        guard !seen.nav.isEmpty else { return false }
        return switch seen.stands?.target {
        case .home, .kidsHome, .screen, .title, .notFound: true
        default: false
        }
    }

    @ViewBuilder
    private var screen: some SwiftUI.View {
        // Who is watching is asked again in place of whatever is up, which makes way for it.
        switch seen.stands?.target {
        case .wait, nil:
            Reaching(shell: shell, seen: seen)
        case .start where seen.words.isEmpty:
            Reaching(shell: shell, seen: seen)
        case .start:
            Door(shell: shell, seen: seen)
        case .signIn:
            SignIn(shell: shell, seen: seen)
        case .activate:
            Activate(shell: shell, seen: seen)
        case .profiles:
            Gate(shell: shell, seen: seen).id(seen.asksWho)
        case .watch:
            Watch(shell: shell, seen: seen, full: cinema)
                .environment(\.layoutDirection, .leftToRight)
        case .title:
            TitlePage(shell: shell, seen: seen)
        case .notFound:
            Problem(
                heading: seen.say("problem.not_found"), line: seen.say("problem.not_found.help"), word: seen.say("nav.home")
            ) { shell.go(Address.home) }
        case .upgrade:
            Problem(heading: seen.say("problem.upgrade"), line: seen.say("problem.upgrade.help"))
        case .screen where seen.route?.screen == .search:
            SearchPage(shell: shell, seen: seen, state: search)
        case .screen where seen.route?.screen == .notifications:
            Notices(shell: shell, seen: seen)
        case .screen where seen.route?.screen == .settings:
            SettingsPage(shell: shell, seen: seen)
        case .screen where seen.route?.screen == .help:
            GetHelp(shell: shell, seen: seen)
        default:
            BrowseOrProblem(shell: shell, seen: seen, store: store)
                .id("\(seen.active ?? "") \(seen.route?.target.rawValue ?? 0) \(seen.route?.screen.word ?? "") \(seen.route?.genre ?? "")")
        }
    }
}

/// How much larger or smaller than its usual size the viewer asked for text to be.
///
/// The system's own body sizes. The accessibility sizes are held at the first of them: past it a
/// window of cards has no room for its words, and the window itself can be brought closer.
func asked(_ type: DynamicTypeSize) -> CGFloat {
    let body: CGFloat = switch type {
    case .xSmall: 14
    case .small: 15
    case .medium: 16
    case .large: 17
    case .xLarge: 19
    case .xxLarge: 21
    case .xxxLarge: 23
    default: 28
    }
    return body / 17
}
