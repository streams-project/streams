import Contract
import Ports
@_exported import SurfacesShared
import SwiftUI

/// Root view for the native macOS client. Zero UIKit dependencies.
public struct MacAppView: SwiftUI.View {
    let shell: Shell
    @State private var toastVisible = false
    /// True when the door's Get Started opened the sign-in page, which then starts on joining.
    @State private var joining = false
    /// The address typed at the door, which the page it leads to starts with.
    @State private var email = ""
    /// Kept here, so what was found is still there after a title was opened from it.
    @State private var search = MacSearch()
    /// The place of the account pages that is open, which a profile opened from them comes back to.
    @State private var place = MacPlace.account
    /// What another page sent the viewer to the page of faces for.
    @State private var sent: MacSent?
    @State private var titleTrail = MacTitleTrail()
    @State private var titleFocus = MacTitleFocus()
    @State private var closingTitle = false
    @Environment(\.accessibilityReduceMotion) private var still
    private let fillsScreen: Bool

    public init(shell: Shell, fillsScreen: Bool = false) {
        self.fillsScreen = fillsScreen
        self.shell = shell
    }

    public var body: some SwiftUI.View {
        let seen = shell.seen
        BrandFont.scale = min(max(CGFloat(Double(seen.words["language.text_scale"] ?? "") ?? 1), 0.8), 1.4)
        Speaking.digits = seen.words["language.digits"] ?? "latn"
        Speaking.code = seen.language.isEmpty ? "en" : seen.language

        let route = seen.route
        let onTitle = route?.target == .title
        let hasBrowseRoute = route?.target == .home || route?.target == .kidsHome || route?.target == .screen
        let currentScreen = hasBrowseRoute ? seen.screen : nil

        return GeometryReader { window in
            let width = onTitle ? MacTitlePresentation.width(in: window.size.width) : nil
            let background = width == nil ? nil : titleTrail.background
            ZStack(alignment: .bottom) {
                Back.ignoresSafeArea()
                routeView(seen, route: background?.route ?? route)
                    .environment(\.macTitleBackground, background)
                toast(seen)
            }
            .disabled(width != nil)
            .accessibilityHidden(width != nil)
            .overlay {
                ZStack {
                    if let width {
                        Color.black.opacity(0.7)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                            .transition(MacTitlePresentation.scrim)

                        MacTitleView(shell: shell, seen: seen, presentation: MacTitlePresentation(
                            width: width, close: closeTitle, related: openRelated
                        ))
                        .id(route?.title)
                        .transition(MacTitlePresentation.motion(in: window.size, still: still))

                        HStack(spacing: 0) {
                            MacTitleDismissArea(close: closeTitle)
                            Color.clear.frame(width: width).allowsHitTesting(false)
                            MacTitleDismissArea(close: closeTitle)
                        }
                        .transition(.identity)
                    }
                }
                .clipped()
                .animation(.default, value: width != nil)
            }
        }
        .frame(minWidth: 960, minHeight: 560)
        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
        .preferredColorScheme(.dark)
        .environment(\.macMenuTo, MacMenuTo(faces: toFaces) {
            place = .privacy
            shell.go(Address.settings)
        })
        .environment(\.macTitleFocus, titleFocus)
        .environment(\.macWindowButtons, fillsScreen ? macWindowButtonsHidden : macWindowButtonsShown)
        .onChange(of: seen.active) { _, _ in search.forget() }
        .onChange(of: currentScreen, initial: true) { _, screen in
            if hasBrowseRoute { titleTrail.keep(screen) }
        }
        .task(id: onTitle && titleTrail.background.screen == nil && !titleTrail.fromPage) {
            guard onTitle, !titleTrail.fromPage, titleTrail.background.screen == nil else { return }
            let home = seen.screen?.name == .home ? seen.screen : nil
            if let home { titleTrail.keep(home) }
            else if let read = await shell.read("/v1/screens/home", as: Screen.self), !Task.isCancelled {
                titleTrail.keep(read)
            }
        }
        .onChange(of: route, initial: true) { old, now in
            if (old?.target == .title || old?.target == .watch) && now?.target != .title && now?.target != .watch {
                titleFocus.left(restore: now == titleTrail.background.route || now?.target == .home)
                closingTitle = false
            }
            titleTrail.visit(now)
            if hasBrowseRoute { titleTrail.keep(currentScreen) }
            let stays = now?.target == .title || now?.target == .watch || now?.screen == .search
            if !stays { search.clear() }
            // The account pages start from the first place, unless a profile was opened from them.
            if now?.screen != .settings && !(now?.target == .profiles && sent != nil) { place = .account }
            if now?.target != .profiles { sent = nil }
        }
        .onChange(of: seen.notices) { _, _ in
            guard let notice = seen.macNotice, !notice.isEmpty else { return }
            withAnimation(.easeOut(duration: 0.2)) { toastVisible = true }
            Task { @MainActor in
                try? await Task.sleep(nanoseconds: 4_000_000_000)
                withAnimation(.easeIn(duration: 0.2)) { toastVisible = false }
            }
        }
    }

    private func openRelated(_ title: TitleKey) {
        guard !closingTitle, title != shell.seen.route?.title else { return }
        titleTrail.open(title)
        shell.go(macTitleAddress(title))
    }

    private func closeTitle() {
        guard !closingTitle, shell.seen.route?.target == .title else { return }
        closingTitle = true
        titleTrail.close(shell)
    }

    @ViewBuilder
    private func toast(_ seen: Seen) -> some SwiftUI.View {
        if let notice = seen.macNotice, !notice.isEmpty, toastVisible, !macSaysItself(seen) {
            HStack(spacing: 16) {
                Text(notice)
                    .line(14, 500, high: 20)
                    .foregroundStyle(.white)
                Button {
                    withAnimation(.easeIn(duration: 0.2)) { toastVisible = false }
                } label: {
                    Text(macFallbackWord(seen, "say.close", "Close"))
                        .brand(13, 500)
                        .foregroundStyle(Muted)
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
            .background(Raised, in: MacRounded(Corner.button))
            .overlay(MacRounded(Corner.button).stroke(Color.white.opacity(0.12), lineWidth: 1))
            .padding(.bottom, seen.route?.target == .watch ? 136 : 32)
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }

    private func toFaces(_ what: MacSent) {
        sent = what
        shell.go(Address.profiles)
    }

    @ViewBuilder
    private func routeView(_ seen: Seen, route: RouteTarget?) -> some SwiftUI.View {
        switch route?.target {
        case .start:
            MacDoorView(shell: shell, seen: seen, email: $email) { join in
                joining = join
                shell.go(Address.sign_in)
            }
        case .signIn:
            MacSignInView(shell: shell, seen: seen, email: $email, opens: joining ? .signUp : .password)
        case .activate:
            MacActivateView(shell: shell, seen: seen)
        case .profiles:
            MacProfilesView(shell: shell, seen: seen, sent: sent) { shell.back() }
        case .title:
            MacTitleView(shell: shell, seen: seen)
        case .watch:
            MacWatchView(shell: shell, seen: seen)
        case .notFound:
            VStack(spacing: 16) {
                Text(macFallbackWord(seen, "problem.not_found", "Page Not Found"))
                    .line(28, 700, high: 34)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .accessibilityAddTraits(.isHeader)
                Text(macFallbackWord(seen, "problem.not_found.help", "We could not find that page."))
                    .line(16, 400, high: 24)
                    .foregroundStyle(Muted)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 460)
                Button { shell.go(Address.home) } label: {
                    Text(macFallbackWord(seen, "nav.home", "Home"))
                        .brand(15, 600)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 28)
                        .frame(height: 44)
                        .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
            .padding(32)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .upgrade:
            VStack(spacing: 16) {
                Text(macFallbackWord(seen, "problem.upgrade", "Update Required"))
                    .line(28, 700, high: 34)
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.center)
                    .accessibilityAddTraits(.isHeader)
                Text(macFallbackWord(seen, "problem.upgrade.help", "Update this app to continue watching {brand}."))
                    .line(16, 400, high: 24)
                    .foregroundStyle(Muted)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 460)
            }
            .padding(32)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .screen where route?.screen == .search:
            MacSearchView(shell: shell, seen: seen, search: search)
        case .home, .kidsHome, .screen:
            MacShellScaffold(shell: shell, seen: seen, bleeds: macBleeds(route)) {
                switch route?.screen {
                case .notifications:
                    MacNotificationsView(shell: shell, seen: seen)
                case .settings:
                    MacSettingsView(shell: shell, seen: seen, place: $place, toFaces: toFaces)
                case .help:
                    MacHelpView(shell: shell, seen: seen)
                default:
                    MacBrowseView(shell: shell, seen: seen)
                }
            }
        default:
            VStack(spacing: 16) {
                Mark(64)
                ProgressView().tint(.white)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// True for the pages that say what went wrong beside the line it is about, so it is not said twice.
@MainActor func macSaysItself(_ seen: Seen) -> Bool {
    switch seen.route?.target {
    case .signIn, .activate: true
    // The player's own card gives the reason a title does not play.
    case .watch: seen.play?.state == .failed
    default: false
    }
}

/// True for the pages of rows, whose first picture runs up under the chrome.
func macBleeds(_ route: RouteTarget?) -> Bool {
    switch route?.screen {
    case .search, .notifications: false
    default: true
    }
}

func macTitlePath(_ key: TitleKey) -> String {
    key.rawValue.replacingOccurrences(of: ":", with: "/")
}

/// Core's title route uses a hyphen (`movie-123` / `tv-1399`), whereas watch and API paths use a slash.
func macTitleAddress(_ key: TitleKey) -> String {
    Address.title + key.rawValue.replacingOccurrences(of: ":", with: "-")
}

func macWatchAddress(_ key: TitleKey) -> String {
    Address.watch + macTitlePath(key)
}

func macIsSeries(_ key: TitleKey) -> Bool {
    key.rawValue.hasPrefix("tv:")
}

func macClock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

@MainActor
func macFallbackWord(_ seen: Seen, _ key: String, _ fallback: String) -> String {
    let raw = seen.say(key)
    let value = raw.isEmpty ? fallback : raw
    let brand = seen.brand
    return value.replacingOccurrences(of: "{brand}", with: brand)
}

/// A word `strings/` does not have yet: its own when it arrives, English on an English page, and
/// `elsewhere` on every other, so no page shows a language it is not in.
@MainActor
func macWordOrEnglish(_ seen: Seen, _ key: String, english: String, elsewhere: String) -> String {
    let word = seen.say(key)
    if !word.isEmpty { return word }
    return seen.language.isEmpty || seen.language.hasPrefix("en") ? english : elsewhere
}

extension Seen {
    /// Core notices can arrive already localized. Keep connection details out of the viewer UI.
    @MainActor var macNotice: String? {
        guard let message = notice, !message.isEmpty else { return nil }
        if message == words["notice.off.playback"] { return say("error.no_finder") }
        if message == words["notice.off.accounts"] || message == words["signin.off"] {
            return say("notice.off.sign_in")
        }
        if message == words["error.no_server"] || message == words["problem.offline"]
            || (!server.isEmpty && message.contains(server)) {
            return macFallbackWord(self, "problem.offline.help", "Check your connection and try again.")
        }
        return message
    }
}
