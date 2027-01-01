import Contract
import Ports
import SwiftUI

public struct Television: View {
    public let shell: Shell

    @State private var opening = OpeningState()
    @State private var memory = PageMemory()
    @State private var search = SearchState()
    // Whether this run has been past the profile chooser, so Back there returns rather than leaves.
    @State private var inside = false

    public init(shell: Shell) {
        self.shell = shell
    }

    public var body: some View {
        let seen = shell.seen
        // A language may ask for larger text (Arabic letters read small beside Latin at one size).
        BrandFont.scale = min(max(CGFloat(Double(seen.words["language.text_scale"] ?? "") ?? 1), 0.8), 1.4)
        Speaking.digits = seen.words["language.digits"] ?? "latn"
        Speaking.code = seen.language.isEmpty ? "en" : seen.language
        return ZStack {
            Back
            // Under the opening the first screen is built and loading, and drawn once the first stage is over.
            screens(seen)
                .opacity(opening.shown || opening.opened ? 1 : 0)
                .environment(\.covered, !opening.opened)
                .environment(\.pages, memory)
                .environment(\.looked) { opening.looked = true }
                // A right to left language mirrors every screen; the player keeps its own way (Watch).
                .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
            OpeningLayer(shell: shell, seen: seen, state: opening)
        }
        .frame(width: 1920.ref, height: 1080.ref, alignment: .topLeading)
        .ignoresSafeArea()
        .onChange(of: seen.route?.target) { _, target in
            if let target, ![.wait, .profiles, .start, .signIn].contains(target) { inside = true }
        }
        .onChange(of: seen.active) { _, _ in search = SearchState() }
    }

    @ViewBuilder
    private func screens(_ seen: Seen) -> some View {
        ZStack {
            // Who is watching is asked again in place of whatever is up, which makes way for it.
            if let target = seen.stands?.target {
                switch target {
                case .start where seen.words.isEmpty:
                    Reaching(shell: shell, seen: seen)
                case .start:
                    Door(shell: shell, seen: seen, state: opening)
                case .signIn:
                    SignIn(shell: shell, seen: seen)
                case .profiles:
                    // A PIN half typed in the picker of before goes with it, and Back has nowhere to go.
                    Profiles(shell: shell, seen: seen, fromInside: inside && !seen.asksWho).id(seen.asksWho)
                case .title:
                    TitlePage(shell: shell, seen: seen)
                case .watch:
                    // The player keeps left to right in every language: its timeline and seek keys follow
                    // the film, not the reading direction.
                    Watch(shell: shell, seen: seen).environment(\.layoutDirection, .leftToRight)
                case .screen where seen.route?.screen == .settings:
                    Settings(shell: shell, seen: seen)
                case .screen where seen.route?.screen == .search:
                    Search(shell: shell, seen: seen, state: search)
                case .screen where seen.route?.screen == .help:
                    GetHelp(shell: shell, seen: seen)
                case .screen where seen.route?.screen == .notifications:
                    Notices(shell: shell, seen: seen)
                case .notFound:
                    NotFoundProblem(shell: shell, seen: seen)
                case .upgrade:
                    UpgradeProblem(seen: seen)
                case .home, .kidsHome, .screen:
                    BrowseOrProblem(shell: shell, seen: seen)
                        .id("\(seen.active ?? "") \(seen.route?.target.rawValue ?? 0) \(seen.route?.screen.word ?? "") \(seen.route?.genre ?? "")")
                case .wait:
                    Reaching(shell: shell, seen: seen)
                default:
                    BrowseOrProblem(shell: shell, seen: seen)
                }
            } else {
                Reaching(shell: shell, seen: seen)
            }
        }
    }
}
