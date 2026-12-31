import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// Which section kinds this surface draws as a row of tiles. A kind it does not know falls through
/// to nothing rather than to a guess.
private let rowKinds: Set<SectionKind> = [.row, .ranked, .continue, .grid]

/// True when the screen the shell holds is the one this address asks for.
///
/// Until it is, the answer for the page the viewer has just left is still in hand, and drawing it
/// would show them the page they left. The same question the television asks in
/// `SurfacesTV/help/Problem.swift`; it is four lines about the contract and not about either
/// surface, and the two cannot share it until there is somewhere shared to put it.
@MainActor
func screenHere(_ seen: Seen) -> Bool {
    let wanted: ScreenName? = switch seen.route?.target {
    case .home: .home
    case .kidsHome: .kids
    default: seen.route.flatMap { $0.hasScreen ? $0.screen : nil }
    }
    guard let screen = seen.screen else { return false }
    return wanted == nil || screen.name == wanted
}

func emptyBrowseWord(for screen: String) -> String? {
    switch screen {
    case "games": "games.soon"
    case "mine": "mine.empty"
    default: nil
    }
}

func titleAddress(_ key: TitleKey) -> String {
    Address.title + key.rawValue.replacingOccurrences(of: ":", with: "-")
}

func watchAddress(_ key: TitleKey) -> String {
    Address.watch + key.rawValue.replacingOccurrences(of: ":", with: "/")
}

extension Tile {
    var isSeries: Bool { title.rawValue.hasPrefix("tv:") }
}

/// The rows read past the first answer, and where the next read starts.
///
/// What says the viewer is near the end is the last row but one being drawn: nothing here knows
/// where they look.
@Observable
@MainActor
final class MoreRows {
    var extra: [Contract.Section] = []
    var cursor: Cursor?
    var reading = false
    var seeded = false

    func readOn(_ shell: Shell) {
        guard let mark = cursor, !reading else { return }
        reading = true
        Task { @MainActor in await fetch(shell, mark) }
    }

    func loadMore(_ shell: Shell) async {
        guard let mark = cursor, !reading else { return }
        reading = true
        await fetch(shell, mark)
    }

    private func fetch(_ shell: Shell, _ mark: Cursor) async {
        defer { reading = false }
        let answer = await shell.read("/v1/more/" + mark)
        guard let answer, let got = try? More(serializedBytes: answer) else { return }
        extra += got.sections
        cursor = got.hasCursor ? got.cursor : nil
    }
}

/// A page of titles: the hero, then the rows, as the television orders them.
struct Browse: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let store: DetailStore
    @State private var more = MoreRows()

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            if let data = seen.screen, screenHere(seen) {
                rows(data, page)
            } else {
                Resting(shell: shell, seen: seen, page: page)
            }
        }
    }

    private func rows(_ data: Contract.Screen, _ page: Page) -> some SwiftUI.View {
        let sections = (data.sections + more.extra).filter { !$0.tiles.isEmpty }
        let rows = sections.filter { rowKinds.contains($0.kind) }
        let lead = sections.first { $0.kind == .hero }?.tiles.first
        let open: (TitleKey) -> Void = { shell.go(titleAddress($0)) }
        return ScrollView {
            LazyVStack(alignment: .leading, spacing: rowGap) {
                if let lead {
                    Hero(shell: shell, seen: seen, store: store, tile: lead, page: page)
                        .overlay(alignment: .top) { Top(shell: shell, seen: seen, page: page).padding(.top, 16) }
                        .padding(.bottom, 12 - rowGap)
                } else {
                    Top(shell: shell, seen: seen, page: page).padding(.top, 16)
                }
                if rows.isEmpty, let word = emptyBrowseWord(for: data.name.word) {
                    Text(seen.say(word))
                        .brand(page.of(30))
                        .foregroundStyle(InkSoft)
                        .frame(maxWidth: .infinity, minHeight: page.height * 0.5)
                        .padding(.horizontal, page.edge)
                }
                ForEach(Array(rows.enumerated()), id: \.offset) { index, section in
                    Group {
                        if section.kind == .grid {
                            VStack(alignment: .leading, spacing: titleGap) {
                                RowTitle(section.title, page)
                                TileGrid(pictures: shell.pictures, tiles: section.tiles, words: seen.words, page: page, open: open)
                            }
                        } else {
                            Row(pictures: shell.pictures, section: section, words: seen.words, page: page, open: open)
                        }
                    }
                    .onAppear { if index >= rows.count - 2 { more.readOn(shell) } }
                }
            }
            .padding(.bottom, page.edge)
        }
        .scrollIndicators(.hidden)
        .onAppear {
            guard !more.seeded else { return }
            more.seeded = true
            more.cursor = data.hasCursor ? data.cursor : nil
        }
    }
}

/// The shape of a page while its titles are on the way: quiet plates where they will stand.
struct Resting: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let page: Page

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 12) {
            Rectangle().fill(Plate).frame(width: page.width, height: page.hero.height)
                .overlay(alignment: .top) { Top(shell: shell, seen: seen, page: page).padding(.top, 16) }
            HStack(spacing: gutter) {
                ForEach(0..<page.across, id: \.self) { _ in
                    shapeOf(Round.card).fill(Plate).frame(width: page.tile.width, height: page.tile.height)
                }
            }
            .padding(.top, page.of(32) + titleGap)
            .padding(.horizontal, page.edge)
        }
        .frame(width: page.width, height: page.height, alignment: .topLeading)
        .clipped()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(seen.say("say.loading"))
    }
}
