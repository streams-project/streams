import AppKit
import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// How long after the last key Search asks: the web's `SETTLE_MS` (`search.rs`), the television's.
let macSearchSettle: Duration = .milliseconds(350)

/// What the search page holds. It outlives the page, which is taken down when a title is opened from it.
@MainActor @Observable
final class MacSearch {
    var query = ""
    private(set) var suggestions: [String] = []
    /// Nothing yet, or what was found for `asked`.
    private(set) var found: [Tile]?
    private(set) var asked = ""
    /// What the page offers before anyone has typed: the server's recommended titles.
    private(set) var offered: [Tile] = []
    private(set) var failed = false
    /// How far down the page is, so it comes back where it was.
    @ObservationIgnored var down: CGFloat = 0
    @ObservationIgnored private var settling: Task<Void, Never>?
    /// The number of the newest ask, so an older answer never lands on a newer one.
    @ObservationIgnored private var round = 0

    init() {}

    func clear() {
        settling?.cancel()
        round += 1
        query = ""
        asked = ""
        suggestions = []
        found = nil
        failed = false
    }

    /// Another viewer's search starts with nothing of the last one's.
    func forget() {
        clear()
        offered = []
    }

    /// Ask once the typing has stopped. An empty field is the page as it was opened, and waits for nothing.
    func typed(_ shell: Shell) {
        settling?.cancel()
        guard !query.trimmingCharacters(in: .whitespaces).isEmpty else {
            let kept = query
            clear()
            query = kept
            return
        }
        settling = Task {
            try? await Task.sleep(for: macSearchSettle)
            guard !Task.isCancelled else { return }
            await find(shell)
        }
    }

    func take(_ words: String, _ shell: Shell) {
        query = words
        findNow(shell)
    }

    func findNow(_ shell: Shell) {
        settling?.cancel()
        settling = Task { await find(shell) }
    }

    private func find(_ shell: Shell) async {
        let words = query.trimmingCharacters(in: .whitespaces)
        guard !words.isEmpty, !(words == asked && found != nil) else { return }
        round += 1
        let mine = round
        failed = false
        var plain = CharacterSet.urlQueryAllowed
        plain.remove(charactersIn: "&+=?#")
        let q = words.addingPercentEncoding(withAllowedCharacters: plain) ?? words
        async let names = shell.read("/v1/search/suggest?q=\(q)")
        async let titles = shell.read("/v1/search?q=\(q)")
        let (namesRaw, titlesRaw) = await (names, titles)
        guard round == mine else { return }
        suggestions = namesRaw.flatMap { try? Suggestions(serializedBytes: $0) }?.items ?? []
        // What was found stays when an answer does not come.
        if let page = titlesRaw.flatMap({ try? Screen(serializedBytes: $0) }) {
            asked = words
            found = page.sections.flatMap(\.tiles)
        } else {
            failed = true
        }
    }

    /// The core loads no page for this route, and the last page still in hand may be the viewer's own
    /// list, or another profile's.
    func offer(_ shell: Shell) async {
        failed = false
        let raw = await shell.read("/v1/screens/search")
        guard let page = raw.flatMap({ try? Screen(serializedBytes: $0) }) else {
            failed = offered.isEmpty
            return
        }
        offered = page.sections.flatMap(\.tiles)
    }
}

/// Search: a field in the bar, one line of suggestions while words are typed, and a grid of titles.
/// The web in a wide window (`style.css`, "Search in a wide window") and the desktop
/// window (`search.rs`) draw the same page, number for number.
struct MacSearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @Bindable var search: MacSearch
    @FocusState private var typing: Bool
    @FocusState private var focusedTile: TitleKey?
    @State private var focusPage = UUID()
    @Environment(\.macTitleFocus) private var titleFocus

    /// How far down the page was when it was last left.
    @State private var left: CGFloat = 0

    private static let page = "search"
    private static let (start, kept) = ("search.start", "search.kept")

    var body: some SwiftUI.View {
        MacShellScaffold(shell: shell, seen: seen, bleeds: true, searchField: AnyView(field)) {
            GeometryReader { geo in results(MacBrowseLayout(page: geo.size)) }
        }
        .onAppear {
            typing = true
            guard !search.query.isEmpty else { return }
            // Words already there are gone on with, and not selected to be typed over.
            Task {
                guard let field = NSApp.keyWindow?.firstResponder as? NSTextView else { return }
                field.setSelectedRange(NSRange(location: (field.string as NSString).length, length: 0))
            }
        }
        .task { await search.offer(shell) }
        .onChange(of: titleFocus?.returning) { _, target in
            if let target, target.page == focusPage { focusedTile = target.title }
        }
    }

    private func results(_ layout: MacBrowseLayout) -> some SwiftUI.View {
        let nothing = search.found?.isEmpty == true
        return ScrollViewReader { reader in
            scroller(nothing, layout)
                .onAppear {
                    left = search.down
                    guard left > 0 else { return }
                    Task { reader.scrollTo(Self.kept, anchor: .top) }
                }
                // What was found for other words is read from its top.
                .onChange(of: search.asked) { _, _ in reader.scrollTo(Self.start, anchor: .top) }
        }
    }

    private func scroller(_ nothing: Bool, _ layout: MacBrowseLayout) -> some SwiftUI.View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let found = search.found {
                    if !search.suggestions.isEmpty { MacNames(seen: seen, names: search.suggestions) { search.take($0, shell) }
                            .id(search.suggestions)
                            .padding(.horizontal, layout.margin)
                            .padding(.bottom, 24) }
                    if nothing {
                        nothingFound.padding(.top, search.suggestions.isEmpty ? 72 : 0)
                    } else {
                        grid(found, layout)
                    }
                } else if !search.offered.isEmpty {
                    Text(macFallbackWord(seen, "search.recommended", "Recommended"))
                        .brand(layout.rowName.size, 500)
                        .foregroundStyle(.white)
                        .frame(height: layout.rowName.high)
                        .padding(.horizontal, layout.margin)
                        .padding(.bottom, 18)
                        .accessibilityAddTraits(.isHeader)
                    grid(search.offered, layout)
                } else if search.failed {
                    noServer {
                        if search.query.isEmpty {
                            Task { await search.offer(shell) }
                        } else {
                            search.findNow(shell)
                        }
                    }
                }
            }
            .padding(.top, 112)
            .padding(.bottom, 40)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(alignment: .top) {
                GeometryReader { inner in
                    let down = -inner.frame(in: .named(Self.page)).minY
                    Color.clear
                        .preference(key: MacScrolled.self, value: down > 8)
                        .onChange(of: down) { _, now in search.down = max(0, now) }
                }
                .id(Self.start)
            }
            .background(alignment: .top) {
                VStack(spacing: 0) {
                    Color.clear.frame(height: left)
                    Color.clear.frame(height: 1).id(Self.kept)
                }
            }
        }
        .coordinateSpace(.named(Self.page))
        .scrollIndicators(.never)
        .scrollContentBackground(.hidden)
    }

    private var field: some SwiftUI.View {
        let shape = MacRounded(Corner.button)
        return HStack(spacing: 8) {
            Icon("icon_search", 24, tint: typing ? .white : Muted)
            ZStack(alignment: .leading) {
                if search.query.isEmpty {
                    Text(macFallbackWord(seen, "nav.search", "Search"))
                        .font(BrandFont.of(16, 400))
                        .foregroundStyle(Muted)
                        .lineLimit(1)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
                TextField("", text: $search.query)
                    .textFieldStyle(.plain)
                    .multilineTextAlignment(.leading)
                    .font(BrandFont.of(16, 400))
                    .foregroundStyle(.white)
                    .tint(.white)
                    .focused($typing)
                    .onChange(of: search.query) { _, _ in search.typed(shell) }
                    .onSubmit { search.findNow(shell) }
                    .accessibilityLabel(macFallbackWord(seen, "nav.search", "Search"))
            }
            if !search.query.isEmpty {
                Button {
                    search.clear()
                    typing = true
                } label: {
                    MacCross().fill(Back).frame(width: 16, height: 16).frame(width: 24, height: 24)
                        .background(Color.white.opacity(0.2), in: Circle())
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.escape, modifiers: [])
                .says(macFallbackWord(seen, "common.cancel", "Cancel"))
            }
        }
        .padding(.horizontal, 16)
        .frame(width: 400, height: 56, alignment: .leading)
        .clipShape(shape)
        .macGlass(Corner.button, lit: typing)
        .contentShape(shape)
        .onTapGesture { typing = true }
    }

    private var nothingFound: some SwiftUI.View {
        let said = macFallbackWord(seen, "search.empty", "").fill("query", search.asked)
        let lines = said.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(lines.enumerated()), id: \.offset) { at, line in
                let item = line.hasPrefix("- ")
                Text(item ? String(line.dropFirst(2)) : line)
                    .line(16, 400, high: 20)
                    .foregroundStyle(.white)
                    .padding(.leading, item ? 40 : 0)
                    .overlay(alignment: .topLeading) {
                        if item { Circle().fill(.white).frame(width: 6, height: 6).offset(x: 25, y: 8) }
                    }
                    .padding(.top, at > 0 && !(item && lines[at - 1].hasPrefix("- ")) ? 16 : 0)
            }
        }
        .frame(width: 437, alignment: .leading)
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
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
        .frame(maxWidth: .infinity)
        .padding(.top, 64)
    }

    private func grid(_ tiles: [Tile], _ layout: MacBrowseLayout) -> some SwiftUI.View {
        LazyVGrid(
            columns: Array(repeating: GridItem(.fixed(layout.found.tile.width), spacing: layout.gap, alignment: .top), count: layout.found.across),
            alignment: .leading,
            spacing: layout.found.between
        ) {
            ForEach(tiles, id: \.title.rawValue) { tile in
                let open = {
                    titleFocus?.opened(tile.title, on: focusPage)
                    shell.go(macTitleAddress(tile.title))
                }
                Button(action: open) {
                    MacTitleCard(pictures: shell.pictures, tile: tile, box: layout.found.tile)
                }
                .buttonStyle(MacCardStyle())
                .focused($focusedTile, equals: tile.title)
                .modifier(MacPeeks(tile: tile, box: layout.found.tile, open: open))
                .says(tile.name)
            }
        }
        .padding(.horizontal, layout.margin)
    }
}

/// Which suggestion an arrow brings to the start of the line: the first one cut at the far end going
/// on, and going back the furthest one that still leaves the one before the start whole. `boxes` are
/// their two ends, from the start of the line as it stands. The web's `turned` (`search.rs`).
func macTurned(_ boxes: [ClosedRange<CGFloat>], wide: CGFloat, on: Bool) -> Int? {
    if on { return boxes.firstIndex { $0.upperBound > wide + 1 && $0.lowerBound > 1 } }
    guard let last = boxes.lastIndex(where: { $0.lowerBound < -1 }) else { return nil }
    return boxes.firstIndex { boxes[last].upperBound - $0.lowerBound <= wide }.map { min($0, last) }
}

private struct MacNameBoxes: PreferenceKey {
    static let defaultValue: [Int: CGRect] = [:]
    static func reduce(value: inout [Int: CGRect], nextValue: () -> [Int: CGRect]) { value.merge(nextValue()) { $1 } }
}

/// The line of suggestions, between the page's margins. Where it goes on past one of them it fades,
/// and an arrow stands there.
private struct MacNames: SwiftUI.View {
    let seen: Seen
    let names: [String]
    let take: (String) -> Void

    @State private var boxes: [ClosedRange<CGFloat>] = []
    @State private var wide: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var still

    private static let line = "names"

    var body: some SwiftUI.View {
        ScrollViewReader { reader in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 16) {
                    ForEach(Array(names.enumerated()), id: \.offset) { at, name in
                        MacSuggestion(name: name) { take(name) }
                            .id(at)
                            .background {
                                GeometryReader { geo in
                                    Color.clear.preference(key: MacNameBoxes.self, value: [at: geo.frame(in: .named(Self.line))])
                                }
                            }
                    }
                }
            }
            .scrollIndicators(.never)
            .coordinateSpace(.named(Self.line))
            .onPreferenceChange(MacNameBoxes.self) { [$boxes, seen, names, wide] frames in
                $boxes.wrappedValue = names.indices.compactMap { at in
                    guard let box = frames[at] else { return nil }
                    return seen.rtl ? (wide - box.maxX)...(wide - box.minX) : box.minX...box.maxX
                }
            }
            .background {
                GeometryReader { geo in
                    Color.clear.onAppear { wide = geo.size.width }.onChange(of: geo.size.width) { _, now in wide = now }
                }
            }
            .overlay(alignment: .leading) {
                if let first = boxes.first, first.lowerBound < -1 { step(false, reader) }
            }
            .overlay(alignment: .trailing) {
                if let last = boxes.last, wide > 0, last.upperBound > wide + 1 { step(true, reader) }
            }
        }
    }

    private func step(_ on: Bool, _ reader: ScrollViewProxy) -> some SwiftUI.View {
        ZStack(alignment: on ? .trailing : .leading) {
            LinearGradient(stops: macEased(Back, from: 1), startPoint: on ? .trailing : .leading, endPoint: on ? .leading : .trailing)
                .frame(width: 64, height: 48)
                .allowsHitTesting(false)
            Button {
                guard let first = macTurned(boxes, wide: wide, on: on) else { return }
                withAnimation(still ? nil : .easeInOut(duration: 0.4)) { reader.scrollTo(first, anchor: .leading) }
            } label: {
                Text(on ? "›" : "‹")
                    .brand(28, 400)
                    .foregroundStyle(.white)
                    .flipsForRightToLeftLayoutDirection(true)
                    .frame(width: 40, height: 40)
                    .background(Back, in: Circle())
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .padding(.horizontal, 4)
            .says(macFallbackWord(seen, on ? "common.next" : "common.back", ""))
        }
    }
}

/// One suggestion in the line of them.
private struct MacSuggestion: SwiftUI.View {
    let name: String
    let action: () -> Void
    @State private var lit = false

    var body: some SwiftUI.View {
        Button(action: action) {
            Text(name)
                .brand(16, 500)
                .foregroundStyle(.white.opacity(lit ? 1 : 0.8))
                .padding(.horizontal, 24)
                .frame(height: 48)
                .background(Color.white.opacity(lit ? 0.2 : 0.1), in: MacRounded(Corner.chip))
        }
        .buttonStyle(.plain)
        .onHover { lit = $0 }
        .saysItsWords()
    }
}

/// Two strokes crossing: the web's `CROSS` (`icons.rs`), on its own 24 squares.
struct MacCross: Shape {
    func path(in rect: CGRect) -> Path {
        let points: [(CGFloat, CGFloat)] = [
            (19, 6.41), (17.59, 5), (12, 10.59), (6.41, 5), (5, 6.41), (10.59, 12),
            (5, 17.59), (6.41, 19), (12, 13.41), (17.59, 19), (19, 17.59), (13.41, 12),
        ]
        var path = Path()
        path.addLines(points.map { CGPoint(x: rect.minX + $0.0 / 24 * rect.width, y: rect.minY + $0.1 / 24 * rect.height) })
        path.closeSubpath()
        return path
    }
}

/// A title found by name: its picture, with the name in the foot of it.
struct MacTitleCard: SwiftUI.View {
    let pictures: Ports.Pictures
    let tile: Tile
    let box: CGSize

    var body: some SwiftUI.View {
        ZStack {
            Raised
            if wide(tile.images) != nil {
                Art(pictures, images: tile.images, box: box, fit: macPosterOnly(tile) != nil)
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
        LinearGradient(stops: macEased(Back, from: 0.80, to: 0.5), startPoint: .bottom, endPoint: .top)
            .overlay(alignment: .bottomLeading) {
                Text(name)
                    .brand(15, 700)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .frame(height: 18)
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
            MacRounded(Corner.card + 4).strokeBorder(Color.white.opacity(lit ? 1 : 0), lineWidth: 2).padding(-4)
        )
    }
}

/// A card under the pointer, or under the keyboard's focus, grows and wears a ring, as a row's do.
struct MacCardStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        Lit(configuration: configuration)
    }

    private struct Lit: SwiftUI.View {
        let configuration: Configuration
        @State private var hovered = false
        @Environment(\.isFocused) private var focused
        @Environment(\.accessibilityReduceMotion) private var still

        var body: some SwiftUI.View {
            let lit = hovered || focused
            configuration.label
                .environment(\.macCardLit, lit)
                .scaleEffect(lit && !still ? 1.03 : 1)
                .contentShape(Rectangle())
                .onHover { hovered = $0 }
                .zIndex(lit ? 1 : 0)
                .animation(still ? nil : .easeOut(duration: 0.16), value: lit)
        }
    }
}
