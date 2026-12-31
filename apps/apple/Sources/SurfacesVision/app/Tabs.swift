import Contract
import Ports
import SurfacesShared
import SwiftUI

/// One entry of the bar beside the window.
struct Entry: Equatable, Identifiable {
    let id: String
    let word: String
    /// The system's own symbol. The system draws this bar, so its symbols are used in it and not
    /// the brand's, which are drawn for a page.
    let symbol: String
    let address: String
}

/// The pages the server put in the menu. Genres are found through Search, as on the televisions.
func tabsOf(_ nav: [NavItem]) -> [NavItem] {
    Array(nav.filter { $0.screen != .genre }.prefix(6))
}

private func symbolOf(_ screen: ScreenName) -> String {
    switch screen {
    case .home, .kids: "house"
    case .series: "tv"
    case .films: "film"
    case .new: "sparkles"
    case .games: "gamecontroller"
    case .mine: "bookmark"
    default: "square.grid.2x2"
    }
}

/// The television bar's entries between the face and the bell, in its order: Search first, then
/// the pages. The face and the bell stand on the page itself (`browse/Top.swift`).
func entriesOf(_ nav: [NavItem], _ words: [String: String]) -> [Entry] {
    let search = Entry(id: "search", word: words["nav.search"] ?? "", symbol: "magnifyingglass", address: Address.search)
    return [search] + tabsOf(nav).map {
        Entry(id: $0.screen.word, word: $0.label, symbol: symbolOf($0.screen), address: Address.of($0.screen.word))
    }
}

/// Which entry an address belongs to, or nil for a page the bar has no entry for.
@MainActor
func entryHere(_ seen: Seen, _ entries: [Entry]) -> String? {
    let screen: ScreenName? = switch seen.route?.target {
    case .home: .home
    case .kidsHome: .kids
    default: seen.route.flatMap { $0.hasScreen ? $0.screen : nil }
    }
    guard let word = screen?.word else { return nil }
    if entries.contains(where: { $0.id == word }) { return word }
    // A genre was reached from Search, and a kids' home is still the home entry.
    if screen == .genre { return "search" }
    if screen == .kids || screen == .home { return entries.first { ["home", "kids"].contains($0.id) }?.id }
    return nil
}

/// The window's pages beside their bar.
///
/// On the device this is the system's own tab view, whose bar stands outside the window's leading
/// side and opens to show the words when it is looked at. That opening is the system's: an app is
/// never told where the viewer looks. Everywhere else this module compiles, a column of the same
/// entries is drawn in the same place, so the pictures and tests made on a Mac have them. It is a
/// stand-in and proves nothing about the real bar.
struct Tabs<Content: SwiftUI.View>: SwiftUI.View {
    let entries: [Entry]
    let here: String?
    /// The word the stand-in says for the chosen place. The system's own bar says it by itself.
    var chosenWord = ""
    let go: (String) -> Void
    @ViewBuilder let content: () -> Content
    @State private var last = "home"

    var body: some SwiftUI.View {
        let chosen = here ?? last
        host(chosen)
            .onChange(of: here, initial: true) { _, now in if let now { last = now } }
    }

    #if os(visionOS)
    private func host(_ chosen: String) -> some SwiftUI.View {
        TabView(selection: Binding(get: { chosen }, set: { pick($0) })) {
            ForEach(entries) { entry in
                // Only the chosen entry has a page, so the others cost nothing.
                ZStack { if entry.id == chosen { content() } }
                    .tabItem { Label(entry.word, systemImage: entry.symbol) }
                    .tag(entry.id)
            }
        }
    }
    #else
    private func host(_ chosen: String) -> some SwiftUI.View {
        content().overlay(alignment: .leading) {
            TabColumn(entries: entries, chosen: chosen, here: chosenWord, go: pick)
                .fixedSize()
                .offset(x: -(TabColumn.wide + 20))
        }
    }
    #endif

    private func pick(_ id: String) {
        if let entry = entries.first(where: { $0.id == id }) { go(entry.address) }
    }
}

/// The stand-in for the system's bar. Never compiled for the device's own window.
struct TabColumn: SwiftUI.View {
    static let wide: CGFloat = 76
    let entries: [Entry]
    let chosen: String
    /// The word for the place the viewer is in, from `strings/`.
    let here: String
    let go: (String) -> Void

    var body: some SwiftUI.View {
        VStack(spacing: 4) {
            ForEach(entries) { entry in
                Button { go(entry.id) } label: {
                    SwiftUI.Image(systemName: entry.symbol)
                        .font(.system(size: 20, weight: .medium))
                        .foregroundStyle(Ink)
                        .frame(width: Reach.target, height: Reach.target)
                        .background(entry.id == chosen ? Quiet : .clear, in: Circle())
                }
                .buttonStyle(.plain)
                .reachable(says: entry.word, state: entry.id == chosen ? here : "", corner: Reach.target / 2)
            }
        }
        .padding(8)
        .glass(TabColumn.wide / 2)
    }
}
