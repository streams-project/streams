import Contract
import Ports
import SurfacesShared
import SwiftUI

/// How long after the last edit Search waits before asking `/v1/search/suggest` and `/v1/search`.
public let phoneSearchSettleMs: UInt64 = 350

private let offeredLimit = 12
private let gridColumns = 3
private let gridGap: CGFloat = 6

/// Search state kept across title visits so Back returns to the query and results as left.
@Observable
@MainActor
public final class SearchState {
    public var text: String = ""
    public var offered: [Tile] = []
    public var results: [Tile] = []
    public var suggestions: [String] = []
    public var suggestionsOpen: Bool = false
    public var searching: Bool = false
    public var searched: Bool = false
    public var loadingOffered: Bool = false
    private(set) var suggestGeneration: UInt64 = 0
    private(set) var searchGeneration: UInt64 = 0
    var activatedQuery: String? = nil
    var lastSearchedQuery: String? = nil
    var initialSuggestStarted: Bool = false

    public init() {}

    public var suggestionsShown: Bool {
        suggestionsOpen && !suggestions.isEmpty
    }

    public func nextSuggestGeneration() -> UInt64 {
        suggestGeneration &+= 1
        return suggestGeneration
    }

    public func invalidateSuggestions() {
        suggestGeneration &+= 1
    }

    public func nextSearchGeneration() -> UInt64 {
        searchGeneration &+= 1
        return searchGeneration
    }

    public func invalidateSearch() {
        searchGeneration &+= 1
    }

    public func landedSuggestions(generation: UInt64, items: [String]) {
        guard generation == suggestGeneration else { return }
        var seen = Set<String>()
        let clean = items.filter {
            let trimmed = $0.trimmingCharacters(in: .whitespacesAndNewlines)
            return !trimmed.isEmpty && seen.insert($0).inserted
        }
        suggestions = clean
        suggestionsOpen = !clean.isEmpty
    }

    public func landedResults(generation: UInt64, tiles: [Tile]) {
        guard generation == searchGeneration else { return }
        results = tiles
        searching = false
        searched = true
    }

    public func dismissSuggestions() {
        invalidateSuggestions()
        suggestionsOpen = false
    }

    public func clearSuggestions() {
        invalidateSuggestions()
        suggestions = []
        suggestionsOpen = false
        activatedQuery = nil
    }

    @discardableResult
    public func activateSuggestion(_ chosen: String) -> String {
        dismissSuggestions()
        let trimmed = chosen.trimmingCharacters(in: .whitespacesAndNewlines)
        activatedQuery = trimmed
        text = chosen
        return chosen
    }
}

private let queryAllowedCharacters = CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-_.~"))

func phoneSearchQuery(_ typed: String) -> String {
    typed.addingPercentEncoding(withAllowedCharacters: queryAllowedCharacters) ?? ""
}

func decodeSuggestions(_ text: String?) -> [String] {
    guard let text, let decoded = try? JSONDecoder().decode(Contract.Suggestions.self, from: Data(text.utf8)) else {
        return []
    }
    return decoded.items
}

func decodeSearchTiles(_ text: String?, limit: Int = .max) -> [Tile] {
    guard let text, let screen = try? JSONDecoder().decode(Contract.Screen.self, from: Data(text.utf8)) else {
        return []
    }
    var seen = Set<TitleKey>()
    return Array(screen.sections.flatMap { $0.tiles ?? [] }.filter { seen.insert($0.title).inserted }.prefix(limit))
}

private func gridCell(_ pageWide: CGFloat, edge: CGFloat) -> CGSize {
    let gaps = 2 * edge + CGFloat(gridColumns - 1) * gridGap
    let wide = (pageWide - gaps) / CGFloat(gridColumns)
    guard pageWide.isFinite, wide >= tileWide else { return CGSize(width: tileWide, height: tileHigh) }
    return CGSize(width: wide, height: wide * tileHigh / tileWide)
}

private struct Turning: ViewModifier {
    let words: String

    func body(content: Content) -> some View {
        if words.isEmpty {
            content.accessibilityHidden(true)
        } else {
            content.accessibilityLabel(words)
        }
    }
}

private extension SwiftUI.View {
    /// Sets a button's spoken label directly on the control so `accessibilityActivate()` stays attached to the `Button`.
    @ViewBuilder
    func buttonSays(_ label: String) -> some View {
        if label.isEmpty {
            self
        } else {
            accessibilityLabel(label)
        }
    }
}

private struct FieldLabel: ViewModifier {
    let words: String

    func body(content: Content) -> some View {
        if words.isEmpty {
            content
        } else {
            content.accessibilityLabel(words)
        }
    }
}

private struct ClearCross: View {
    var body: some View {
        Canvas { context, size in
            let stroke = StrokeStyle(lineWidth: 2, lineCap: .round)
            context.stroke(Path { p in
                p.move(to: CGPoint(x: 3, y: 3))
                p.addLine(to: CGPoint(x: size.width - 3, y: size.height - 3))
                p.move(to: CGPoint(x: 3, y: size.height - 3))
                p.addLine(to: CGPoint(x: size.width - 3, y: 3))
            }, with: .color(Muted), style: stroke)
        }
        .frame(width: 14, height: 14)
        .decoration()
    }
}

private struct PillFlowLayout: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxWidth = proposal.width ?? .infinity
        var x: CGFloat = 0
        var y: CGFloat = 0
        var lineHeight: CGFloat = 0
        var usedWidth: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > maxWidth {
                y += lineHeight + spacing
                x = 0
                lineHeight = 0
            }
            usedWidth = max(usedWidth, x + size.width)
            x += size.width + spacing
            lineHeight = max(lineHeight, size.height)
        }
        return CGSize(width: proposal.width ?? usedWidth, height: y + lineHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        var y = bounds.minY
        var lineHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > bounds.minX && x + size.width > bounds.maxX {
                y += lineHeight + spacing
                x = bounds.minX
                lineHeight = 0
            }
            subview.place(
                at: CGPoint(x: x, y: y),
                anchor: .topLeading,
                proposal: ProposedViewSize(size)
            )
            x += size.width + spacing
            lineHeight = max(lineHeight, size.height)
        }
    }
}

/// Tappable suggestion pills shown below the search field; laid out inline so assistive readers reach every pill.
struct SearchSuggestions: View {
    let items: [String]
    let pick: (String) -> Void

    var body: some View {
        PillFlowLayout(spacing: 8) {
            ForEach(items, id: \.self) { item in
                Button {
                    pick(item)
                } label: {
                    Text(item)
                        .brand(14, 600)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .frame(minHeight: 40)
                        .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: Corner.chip))
                        .overlay(
                            RoundedRectangle(cornerRadius: Corner.chip)
                                .stroke(Color.white.opacity(0.16), lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Three-column grid of recommended or matching titles; lifted so tests can host it outside a ScrollView.
struct SearchGrid: View {
    let pictures: Pictures
    let tiles: [Tile]
    let words: [String: String]
    let pageWide: CGFloat
    let open: (Tile) -> Void

    var body: some View {
        let edge = pageEdge(pageWide)
        let cell = gridCell(pageWide, edge: edge)
        let columns = [
            GridItem(.flexible(), spacing: gridGap),
            GridItem(.flexible(), spacing: gridGap),
            GridItem(.flexible(), spacing: gridGap),
        ]

        LazyVGrid(columns: columns, spacing: gridGap) {
            ForEach(tiles, id: \.title.rawValue) { tile in
                let shape = RoundedRectangle(cornerRadius: Corner.card)
                Button {
                    open(tile)
                } label: {
                    ZStack(alignment: .topLeading) {
                        Art(pictures, SurfacesShared.tall(tile.images), box: cell)
                            .frame(width: cell.width, height: cell.height)
                            .clipped()

                        if tile.badges?.contains(where: { $0.kind == .new }) == true {
                            Text(words["badge.new"] ?? "")
                                .brand(10, 700)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 5)
                                .padding(.vertical, 2)
                                .background(Accent, in: RoundedRectangle(cornerRadius: 4))
                                .padding(6)
                                .decoration()
                        }
                    }
                    .frame(width: cell.width, height: cell.height)
                    .background(Raised)
                    .clipShape(shape)
                }
                .buttonStyle(.plain)
                .buttonSays(tile.name)
            }
        }
        .padding(.horizontal, edge)
        .padding(.vertical, 8)
    }
}

/// Phone search screen with debounced `/v1/search/suggest` type-ahead, `/v1/search` results, and recommended fallback.
public struct SearchView: View {
    let shell: Shell
    let seen: Seen
    @Bindable var state: SearchState
    @State private var submitTask: Task<Void, Never>? = nil

    public init(shell: Shell, seen: Seen, state: SearchState) {
        self.shell = shell
        self.seen = seen
        self.state = state
    }

    private var fieldBinding: Binding<String> {
        Binding(
            get: { state.text },
            set: { next in
                if next != state.activatedQuery {
                    state.activatedQuery = nil
                }
                state.text = next
            }
        )
    }

    public var body: some View {
        let words = seen.words
        let searchLabel = words["nav.search"] ?? ""
        let trimmed = state.text.trimmingCharacters(in: .whitespacesAndNewlines)
        let isBlank = trimmed.isEmpty
        let shown = isBlank ? state.offered : state.results

        GeometryReader { geo in
            let pageWide = geo.size.width
            let edge = pageEdge(pageWide)

            ZStack(alignment: .bottom) {
                Back.ignoresSafeArea()

                VStack(spacing: 0) {
                    // Top bar with back button and header
                    HStack(spacing: 0) {
                        Button {
                            shell.back()
                        } label: {
                            Icon("icon_back", 24, tint: .white)
                                .frame(width: 48, height: 44)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .padding(.leading, 4)
                        .buttonSays(words["common.back"] ?? "")

                        if !searchLabel.isEmpty {
                            Text(searchLabel)
                                .brand(22, 700)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                                .accessibilityAddTraits(.isHeader)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.leading, 8)
                        } else {
                            Spacer()
                        }
                    }
                    .frame(height: topBarHeight)

                    // Search input field
                    HStack(spacing: 10) {
                        Icon("icon_search", 20, tint: Muted)

                        TextField("", text: fieldBinding, prompt: Text(searchLabel).foregroundColor(Muted))
                            .font(BrandFont.of(16))
                            .foregroundStyle(.white)
                            .tint(.white)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .submitLabel(.search)
                            .onSubmit {
                                submitCurrent()
                            }
                            .modifier(FieldLabel(words: searchLabel))

                        if !state.text.isEmpty {
                            Button {
                                clearQuery()
                            } label: {
                                ClearCross()
                                    .frame(width: 44, height: 44)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .buttonSays(words["say.delete"] ?? "")
                        }
                    }
                    .padding(.leading, 12)
                    .padding(.trailing, state.text.isEmpty ? 12 : 4)
                    .frame(height: 48)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                    .overlay(
                        RoundedRectangle(cornerRadius: Corner.field)
                            .stroke(Color.white.opacity(0.14), lineWidth: 1)
                    )
                    .padding(.horizontal, edge)

                    if state.suggestionsShown {
                        SearchSuggestions(items: state.suggestions) { chosen in
                            activateAndSearch(chosen)
                        }
                        .padding(.horizontal, edge)
                        .padding(.top, 12)
                    }

                    if isBlank, !state.offered.isEmpty {
                        let recommendedWord = words["search.recommended"] ?? ""
                        if !recommendedWord.isEmpty {
                            Text(recommendedWord)
                                .brand(18, 700)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                                .accessibilityAddTraits(.isHeader)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, edge)
                                .padding(.top, 16)
                                .padding(.bottom, 4)
                        }
                    } else {
                        Spacer().frame(height: 8)
                    }

                    if !isBlank && state.searching && state.results.isEmpty {
                        Spacer()
                        ProgressView()
                            .tint(Accent)
                            .modifier(Turning(words: words["say.loading"] ?? ""))
                        Spacer()
                    } else if !isBlank && state.searched && !state.searching && state.results.isEmpty {
                        Spacer()
                        VStack(spacing: 12) {
                            Icon("icon_search", 44, tint: Muted)
                            let notFound = words["error.not_found"] ?? ""
                            if !notFound.isEmpty {
                                Text(notFound)
                                    .brand(16, 400)
                                    .foregroundStyle(Muted)
                                    .multilineTextAlignment(.center)
                            }
                        }
                        .padding(.horizontal, edge)
                        Spacer()
                    } else if isBlank && state.loadingOffered && state.offered.isEmpty {
                        Spacer()
                        ProgressView()
                            .tint(Accent)
                            .modifier(Turning(words: words["say.loading"] ?? ""))
                        Spacer()
                    } else {
                        ScrollView(.vertical, showsIndicators: false) {
                            SearchGrid(
                                pictures: shell.pictures,
                                tiles: shown,
                                words: words,
                                pageWide: pageWide,
                                open: { tile in shell.go(titleAddress(tile.title)) }
                            )
                            Color.clear.frame(height: 96)
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)

                BottomBar(pictures: shell.pictures, items: makeBarItems(shell: shell, seen: seen, here: "search"))
                    .padding(.bottom, 9)
            }
        }
        .task {
            if state.offered.isEmpty {
                state.loadingOffered = true
                let answer = await shell.read("/v1/screens/home")
                state.loadingOffered = false
                state.offered = decodeSearchTiles(answer, limit: offeredLimit)
            }
        }
        .task(id: state.text) {
            await handleQueryChange()
        }
        .onDisappear {
            submitTask?.cancel()
            state.invalidateSuggestions()
            state.invalidateSearch()
        }
    }

    private func handleQueryChange() async {
        let trimmed = state.text.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            submitTask?.cancel()
            state.invalidateSearch()
            state.results = []
            state.searching = false
            state.searched = false
            state.lastSearchedQuery = nil

            if !state.initialSuggestStarted {
                state.initialSuggestStarted = true
                let suggestGen = state.nextSuggestGeneration()
                if let answer = await shell.read("/v1/search/suggest?q=") {
                    guard !Task.isCancelled else { return }
                    state.landedSuggestions(generation: suggestGen, items: decodeSuggestions(answer))
                }
            } else {
                state.clearSuggestions()
                let suggestGen = state.nextSuggestGeneration()
                try? await Task.sleep(nanoseconds: phoneSearchSettleMs * 1_000_000)
                if Task.isCancelled { return }
                if let answer = await shell.read("/v1/search/suggest?q=") {
                    guard !Task.isCancelled else { return }
                    state.landedSuggestions(generation: suggestGen, items: decodeSuggestions(answer))
                }
            }
            return
        }

        if state.activatedQuery == trimmed {
            return
        }
        if state.lastSearchedQuery == trimmed && state.searched {
            return
        }
        submitTask?.cancel()
        state.activatedQuery = nil
        state.initialSuggestStarted = true

        let suggestGen = state.nextSuggestGeneration()
        let searchGen = state.nextSearchGeneration()
        state.searching = true
        state.searched = false

        try? await Task.sleep(nanoseconds: phoneSearchSettleMs * 1_000_000)
        if Task.isCancelled { return }

        let encoded = phoneSearchQuery(trimmed)
        let suggestTask = Task { @MainActor in
            guard suggestGen == state.suggestGeneration else { return }
            let answer = await shell.read("/v1/search/suggest?q=\(encoded)")
            guard !Task.isCancelled else { return }
            state.landedSuggestions(generation: suggestGen, items: decodeSuggestions(answer))
        }
        let searchTask = Task { @MainActor in
            guard searchGen == state.searchGeneration else { return }
            let answer = await shell.read("/v1/search?q=\(encoded)")
            guard !Task.isCancelled else { return }
            state.lastSearchedQuery = trimmed
            state.landedResults(generation: searchGen, tiles: decodeSearchTiles(answer))
        }
        await withTaskCancellationHandler {
            await suggestTask.value
            await searchTask.value
        } onCancel: {
            suggestTask.cancel()
            searchTask.cancel()
        }
    }

    private func activateAndSearch(_ chosen: String) {
        state.activateSuggestion(chosen)
        let trimmed = chosen.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        runImmediateSearch(trimmed)
    }

    private func submitCurrent() {
        state.dismissSuggestions()
        let trimmed = state.text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        state.activatedQuery = trimmed
        runImmediateSearch(trimmed)
    }

    private func runImmediateSearch(_ trimmed: String) {
        submitTask?.cancel()
        let searchGen = state.nextSearchGeneration()
        state.searching = true
        state.searched = false
        state.lastSearchedQuery = trimmed
        let encoded = phoneSearchQuery(trimmed)
        submitTask = Task { @MainActor in
            let answer = await shell.read("/v1/search?q=\(encoded)")
            guard !Task.isCancelled else { return }
            state.landedResults(generation: searchGen, tiles: decodeSearchTiles(answer))
        }
    }

    private func clearQuery() {
        submitTask?.cancel()
        state.activatedQuery = nil
        state.lastSearchedQuery = nil
        state.text = ""
    }
}
