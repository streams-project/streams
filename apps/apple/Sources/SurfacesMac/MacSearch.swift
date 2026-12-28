import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacSearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var query = ""
    @State private var suggestions: [String] = []
    @State private var results: [Tile] = []
    @State private var searching = false
    @State private var failed = false
    @State private var task: Task<Void, Never>?
    /// What the page offers before anyone has typed: titles from this profile's own home.
    @State private var offered: [Tile] = []
    @State private var offering = true
    @State private var offerFailed = false
    @FocusState private var typing: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var expanded = false

    var body: some SwiftUI.View {
        MacShellScaffold(shell: shell, seen: seen, searchField: AnyView(field)) {
            resultsPage
        }
        .onAppear {
            typing = true
            withAnimation(reduceMotion ? nil : .snappy(duration: 0.28)) { expanded = true }
        }
        .onDisappear { task?.cancel() }
    }

    private var resultsPage: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)

            VStack(alignment: .leading, spacing: 0) {
                if !suggestions.isEmpty {
                    suggestionRow(margin: margin)
                        .padding(.top, 16)
                }

                if query.isEmpty {
                    if !offered.isEmpty {
                        grid(offered, heading: macFallbackWord(seen, "search.recommended", "Recommended"), width: geo.size.width, margin: margin)
                    } else if offering {
                        waiting
                    } else if offerFailed {
                        noServer { Task { await readOffered() } }
                    } else {
                        Spacer(minLength: 0)
                    }
                } else if searching {
                    waiting
                } else if failed {
                    noServer { Task { await runSearch(query) } }
                } else if results.isEmpty {
                    Text(macFallbackWord(seen, "error.not_found", "No matching titles."))
                        .brand(15, 500)
                        .foregroundStyle(Muted)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    grid(results, heading: nil, width: geo.size.width, margin: margin)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .task { await readOffered() }
    }

    private var field: some SwiftUI.View {
        let shape = MacRounded(Corner.button)
        return HStack(spacing: 12) {
            Icon("icon_search", 18, tint: typing ? .white : Muted)
            TextField(macFallbackWord(seen, "nav.search", "Search"), text: $query)
                .textFieldStyle(.plain)
                .font(BrandFont.of(16, 500))
                .foregroundStyle(.white)
                .focused($typing)
                .onChange(of: query) { _, next in scheduleSearch(next) }
                .onSubmit { Task { await runSearch(query) } }
            if !query.isEmpty {
                Button {
                    query = ""
                } label: {
                    Text(macFallbackWord(seen, "common.cancel", "Clear")).brand(13, 600).foregroundStyle(Muted)
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.escape, modifiers: [])
            }
        }
        .padding(.horizontal, expanded ? 16 : (macChromeControl - 18) / 2)
        .frame(width: expanded ? 340 : macChromeControl, height: macChromeControl, alignment: .leading)
        .clipShape(shape)
        .macGlass(Corner.button, lit: typing)
        .contentShape(shape)
        .onTapGesture { typing = true }
    }

    private func suggestionRow(margin: CGFloat) -> some SwiftUI.View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(suggestions, id: \.self) { term in
                    Button {
                        query = term
                        Task { await runSearch(term) }
                    } label: {
                        Text(term)
                            .brand(13, 600)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 14)
                            .frame(height: 32)
                            .background(Plate, in: MacRounded(Corner.chipEnd))
                            .macRim(Corner.chipEnd)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, margin)
        }
    }

    private var waiting: some SwiftUI.View {
        ProgressView().tint(.white).frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func noServer(_ again: @escaping () -> Void) -> some SwiftUI.View {
        VStack(spacing: 12) {
            Text(macFallbackWord(seen, "problem.offline.help", "Search failed.")).brand(15, 500).foregroundStyle(Muted)
            Button(action: again) {
                Text(macFallbackWord(seen, "problem.retry", "Try again"))
                    .brand(14, 700)
                    .foregroundStyle(Back)
                    .padding(.horizontal, 18)
                    .frame(height: 36)
                    .background(Color.white, in: MacRounded(Corner.button))
            }
            .buttonStyle(.plain)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// As many columns as a row on the home page has, so a title is one size on both.
    private func grid(_ tiles: [Tile], heading: String?, width: CGFloat, margin: CGFloat) -> some SwiftUI.View {
        let count = width >= 1400 ? 5 : (width >= 1040 ? 4 : 3)
        let gap: CGFloat = 18
        let wide = max(120, ((width - margin * 2 - gap * CGFloat(count - 1)) / CGFloat(count)).rounded(.down))
        let box = CGSize(width: wide, height: (wide * 9 / 16).rounded())
        return ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                if let heading {
                    Text(heading)
                        .brand(width >= 1280 ? 22 : 19, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)
                }
                LazyVGrid(
                    columns: Array(repeating: GridItem(.fixed(wide), spacing: gap, alignment: .top), count: count),
                    alignment: .leading,
                    spacing: gap
                ) {
                    ForEach(tiles, id: \.title.rawValue) { tile in
                        Button { shell.go(macTitleAddress(tile.title)) } label: {
                            MacTitleCard(pictures: shell.pictures, tile: tile, box: box)
                        }
                        .buttonStyle(MacCardStyle())
                        .says(tile.name)
                    }
                }
            }
            .padding(.horizontal, margin)
            .padding(.top, 26)
            .padding(.bottom, 40)
        }
        .scrollContentBackground(.hidden)
    }

    /// The same read the phone's search makes: the core loads no page for this route, and the last
    /// page still in hand may be the viewer's own list, or another profile's.
    private func readOffered() async {
        guard offered.isEmpty else { return }
        offering = true
        offerFailed = false
        let raw = await shell.read("/v1/screens/home")
        let page = raw.flatMap { try? Screen(serializedBytes: $0) }
        offered = page.map { macOffered($0) } ?? []
        offerFailed = page == nil
        offering = false
    }

    private func scheduleSearch(_ text: String) {
        task?.cancel()
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else {
            suggestions = []
            results = []
            searching = false
            failed = false
            return
        }
        task = Task {
            try? await Task.sleep(nanoseconds: 250_000_000)
            guard !Task.isCancelled else { return }
            await runSearch(trimmed)
        }
    }

    private func runSearch(_ text: String) async {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard !trimmed.isEmpty else { return }
        searching = true
        failed = false
        let encoded = trimmed.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? trimmed
        async let suggestReq = shell.read("/v1/search/suggest?q=\(encoded)")
        async let searchReq = shell.read("/v1/search?q=\(encoded)")
        let (suggestRaw, searchRaw) = await (suggestReq, searchReq)
        // An answer for words that are no longer in the field says nothing about this page.
        guard query.trimmingCharacters(in: .whitespaces) == trimmed else { return }
        if let suggestRaw, let parsed = try? Suggestions(serializedBytes: suggestRaw) {
            suggestions = parsed.items
        }
        if let searchRaw, let page = try? Screen(serializedBytes: searchRaw) {
            results = page.sections.flatMap(\.tiles)
        } else {
            failed = searchRaw == nil
        }
        searching = false
    }
}

/// Titles to offer from a page of rows: each once, in the page's order, without the row of what is
/// already being watched.
func macOffered(_ page: Screen, limit: Int = 24) -> [Tile] {
    var met = Set<String>()
    let tiles = page.sections.filter { $0.kind != .continue }.flatMap(\.tiles)
    return Array(tiles.filter { met.insert($0.title.rawValue).inserted }.prefix(limit))
}

/// Search and related titles share the same 16:9 artwork and inset title treatment.
struct MacTitleCard: SwiftUI.View {
    let pictures: Ports.Pictures
    let tile: Tile
    let box: CGSize

    var body: some SwiftUI.View {
        ZStack {
            Plate
            if let url = wide(tile.images) ?? tall(tile.images) {
                Art(pictures, url, box: box)
                    .frame(width: box.width, height: box.height)
            }
            MacTileCaption(name: tile.name)
        }
        .frame(width: box.width, height: box.height)
        .clipShape(MacRounded(Corner.card))
        .modifier(MacCardRing())
    }
}

/// The title stays inside the picture, even when the catalogue has no artwork.
struct MacTileCaption: SwiftUI.View {
    let name: String

    var body: some SwiftUI.View {
        LinearGradient(colors: [.clear, .black.opacity(0.80)], startPoint: .center, endPoint: .bottom)
            .overlay(alignment: .bottomLeading) {
                Text(name)
                    .brand(15, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.84)
                    .shadow(color: .black.opacity(0.7), radius: 3)
                    .padding(.horizontal, 12)
                    .padding(.bottom, 11)
            }
            .allowsHitTesting(false)
    }
}

private struct MacCardLit: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    fileprivate var macCardLit: Bool {
        get { self[MacCardLit.self] }
        set { self[MacCardLit.self] = newValue }
    }
}

/// The ring on a card's picture while the pointer or the keyboard is on the card.
private struct MacCardRing: ViewModifier {
    @Environment(\.macCardLit) private var lit

    func body(content: Content) -> some SwiftUI.View {
        content.overlay(
            RoundedRectangle(cornerRadius: Corner.card, style: .continuous)
                .strokeBorder(lit ? Color.white : Color.clear, lineWidth: 2)
        )
    }
}

/// A card under the pointer, or under the keyboard's focus, stands on a plate of its own.
struct MacCardStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        Lit(configuration: configuration)
    }

    private struct Lit: SwiftUI.View {
        let configuration: Configuration
        @State private var hovered = false
        @Environment(\.isFocused) private var focused

        var body: some SwiftUI.View {
            let lit = hovered || focused
            configuration.label
                .environment(\.macCardLit, lit)
                .background {
                    RoundedRectangle(cornerRadius: Corner.panel, style: .continuous)
                        .fill(Color.white.opacity(lit ? 0.08 : 0))
                        .padding(-8)
                }
                .opacity(configuration.isPressed ? 0.8 : 1)
                .contentShape(Rectangle())
                .onHover { hovered = $0 }
                .animation(.easeOut(duration: 0.14), value: lit)
        }
    }
}
