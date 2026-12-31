import Contract
import Ports
import SurfacesShared
import SwiftUI

private let offlineWait: UInt64 = 8_000_000_000
private let lostAfter: UInt64 = 16_000_000_000

/// What went wrong, what to do about it, and the button that does it.
struct Problem: SwiftUI.View {
    let heading: String
    let line: String
    var word = ""
    var act: () -> Void = {}

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            VStack(spacing: 0) {
                Text(heading).brand(page.of(52), 700).foregroundStyle(Ink).accessibilityAddTraits(.isHeader)
                Text(line).brand(page.of(32)).foregroundStyle(Muted).padding(.top, 14)
                if !word.isEmpty { Pill(word: word, first: true, page: page, act: act).padding(.top, 30) }
            }
            .multilineTextAlignment(.center)
            .frame(maxWidth: 660)
            .padding(page.edge)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// A page of titles, or that it cannot be read: when the core says so, or after eight seconds.
struct BrowseOrProblem: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let store: DetailStore
    @State private var late = false
    @State private var tries = 0

    var body: some SwiftUI.View {
        let here = screenHere(seen)
        if (seen.offline || late) && !here {
            Problem(
                heading: seen.say("problem.offline"),
                line: seen.notice.flatMap { $0.isEmpty ? nil : $0 } ?? seen.say("problem.offline.help"),
                word: seen.say("problem.retry")
            ) {
                late = false
                tries += 1
                shell.retry()
            }
        } else {
            Browse(shell: shell, seen: seen, store: store)
                .task(id: "\(here) \(tries)") {
                    guard !here else { return }
                    try? await Task.sleep(nanoseconds: offlineWait)
                    if !Task.isCancelled { late = true }
                }
        }
    }
}

/// Waiting for the server's first answer. After sixteen seconds it says that none came, in the
/// words the app carries, because the server's own have not come either.
struct Reaching: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var lost = false
    @State private var tries = 0

    var body: some SwiftUI.View {
        ZStack {
            if lost {
                let words = BuiltInWords.of(seen.language).merging(seen.words.filter { !$0.value.isEmpty }) { _, sent in sent }
                Problem(heading: words["error.no_server"] ?? "", line: seen.server, word: words["say.try_again"] ?? words["problem.retry"] ?? "") {
                    lost = false
                    tries += 1
                    shell.retry()
                }
            } else {
                Color.clear
            }
        }
        .task(id: "\(seen.server) \(tries)") {
            try? await Task.sleep(nanoseconds: lostAfter)
            if !Task.isCancelled { lost = true }
        }
    }
}
