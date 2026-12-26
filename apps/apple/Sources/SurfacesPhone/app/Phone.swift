import Contract
import Ports
import SwiftUI

/// The root of the phone and tablet app: the language's direction, digits, plural forms and text
/// size, then the page the core routes to. Pages here are the M1 skeleton;
public struct Phone: View {
    let shell: Shell
    @State private var search = SearchState()

    public init(shell: Shell) {
        self.shell = shell
    }

    public var body: some View {
        let seen = shell.seen
        BrandFont.scale = min(max(CGFloat(Double(seen.words["language.text_scale"] ?? "") ?? 1), 0.8), 1.4)
        Speaking.digits = seen.words["language.digits"] ?? "latn"
        Speaking.code = seen.language.isEmpty ? "en" : seen.language
        return ZStack {
            Back.ignoresSafeArea()
            page(seen)
        }
        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
        .preferredColorScheme(.dark)
        .onChange(of: seen.active) { _, _ in
            search = SearchState()
        }
    }

    @ViewBuilder
    private func page(_ seen: Seen) -> some View {
        let target = seen.route?.target
        if target == .start {
            Door(shell: shell, seen: seen)
        } else if target == .signIn {
            SignIn(shell: shell, seen: seen)
        } else if target == .activate {
            ActivateView(shell: shell, seen: seen)
        } else if target == .profiles {
            GateView(shell: shell, seen: seen)
        } else if target == .title {
            Title(shell: shell, seen: seen)
        } else if target == .screen && seen.route?.screen == .notifications {
            NotificationsView(shell: shell, seen: seen)
        } else if target == .screen && seen.route?.screen == .settings {
            SettingsView(shell: shell, seen: seen)
        } else if target == .screen && seen.route?.screen == .help {
            HelpView(shell: shell, seen: seen)
        } else if target == .watch {
            Watch(shell: shell, seen: seen)
        } else if target == .notFound {
            VStack(spacing: 16) {
                Text(seen.say("problem.not_found"))
                    .brand(24, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
                Text(seen.say("problem.not_found.help"))
                    .brand(15, 400)
                    .foregroundStyle(Muted)
                    .multilineTextAlignment(.center)
                Button { shell.go(Address.home) } label: {
                    Text(seen.say("nav.home"))
                        .brand(15, 700)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 24)
                        .frame(height: 44)
                        .background(Color.white, in: Capsule())
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
            .padding(24)
        } else if target == .upgrade {
            VStack(spacing: 14) {
                Mark(64)
                Text(seen.say("problem.upgrade"))
                    .brand(24, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
                Text(seen.say("problem.upgrade.help"))
                    .brand(15, 400)
                    .foregroundStyle(Muted)
                    .multilineTextAlignment(.center)
            }
            .padding(24)
        } else if target == .home || target == .kidsHome || target == .screen {
            Pages(shell: shell, seen: seen, search: search)
        } else {
            ProgressView().tint(.white)
        }
    }
}
