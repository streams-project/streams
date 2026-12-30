import Contract
import Ports
import SurfacesShared
import SwiftUI

/// How long after the last edit Search waits before asking `/v1/search/suggest` and `/v1/search`.
public let phoneSearchSettleMs: UInt64 = 350

private let gridGap: CGFloat = 6

/// Search state kept across title visits so Back returns to the query and results as left.
@Observable
@MainActor
public final class SearchState {
    public var text: String = ""
    public var offeredTitle: String = ""
    public var offered: [Tile] = []
    public var results: [Tile] = []
    public var suggestions: [String] = []
    public var suggestionsOpen: Bool = false
    public var searching: Bool = false
    public var searched: Bool = false
    /// The last search never came back: that is not the same as finding nothing.
    public var failed: Bool = false
    public var loadingOffered: Bool = false
    public var loadedOffered: Bool = false
    var loadedLanguage: String? = nil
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

    public func landedResults(generation: UInt64, tiles: [Tile], failed: Bool = false) {
        guard generation == searchGeneration else { return }
        results = tiles
        self.failed = failed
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

func decodeSuggestions(_ text: Data?) -> [String] {
    guard let text, let decoded = try? Contract.Suggestions(serializedBytes: text) else {
        return []
    }
    return decoded.items
}

func decodeSearchTiles(_ text: Data?, limit: Int = .max) -> [Tile] {
    guard let text, let screen = try? Contract.Screen(serializedBytes: text) else {
        return []
    }
    var seen = Set<TitleKey>()
    return Array(screen.sections.flatMap { $0.tiles }.filter { seen.insert($0.title).inserted }.prefix(limit))
}

/// How many tiles a row of results holds: three on a phone, on a tablet as many as keep the tile the
/// size its rows draw it.
private func gridColumns(_ pageWide: CGFloat) -> Int {
    guard pageWide.isFinite, pageWide >= 600 else { return 3 }
    return max(4, Int(((pageWide - 24 + gridGap) / (tileBox(pageWide).width + gridGap)).rounded()))
}

private func gridCell(_ pageWide: CGFloat) -> CGSize {
    let columns = CGFloat(gridColumns(pageWide))
    let wide = (pageWide - 24 - (columns - 1) * gridGap) / columns
    guard pageWide.isFinite, wide > 0 else { return CGSize(width: tileWide, height: tileHigh) }
    return CGSize(width: wide, height: wide * tileHigh / tileWide)
}

/// What the words typed so far may be about, one tap from being searched: as many as one line holds.
/// Not a line that slides, because a reader reaches nothing inside one until it is on a screen.
struct SearchSuggestions: View {
    let items: [String]
    let pick: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: PhoneTokens.searchChipGap) {
                ForEach(items, id: \.self) { item in SearchSuggestion(word: item) { pick(item) } }
            }
            .padding(.horizontal, PhoneTokens.rowEdge)
        }
        .padding(.top, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// One of them.
struct SearchSuggestion: View {
    let word: String
    let pick: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Corner.chip)
        Button(action: pick) {
            Text(word)
                .brand(PhoneTokens.searchChipTextSize, 500)
                .foregroundStyle(.white)
                .lineLimit(1)
                .padding(.horizontal, PhoneTokens.searchChipPadX)
                .frame(height: grown(PhoneTokens.searchChipHeight))
                .background(Color.white.opacity(0.08), in: shape)
                .overlay(shape.strokeBorder(Color.white.opacity(0.14), lineWidth: 1))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// The titles found, as tall tiles; lifted so tests can host it outside a ScrollView.
struct SearchGrid: View {
    let pictures: Pictures
    let tiles: [Tile]
    let words: [String: String]
    let pageWide: CGFloat
    let open: (Tile) -> Void

    var body: some View {
        let columns = Array(repeating: GridItem(.flexible(), spacing: gridGap), count: gridColumns(pageWide))
        LazyVGrid(columns: columns, spacing: gridGap) {
            ForEach(tiles, id: \.title.rawValue) { tile in
                TileCard(pictures: pictures, tile: tile, rank: tile.badges.first { $0.hasRank }.map { Int($0.rank) }, words: words) { open(tile) }
            }
        }
        .environment(\.tileBox, gridCell(pageWide))
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }
}

/// Phone search screen with debounced `/v1/search/suggest` type-ahead, `/v1/search` results, and server-driven `/v1/screens/search` recommendations.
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
        let isBlank = state.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty

        GeometryReader { geo in
            VStack(spacing: 0) {
                field(words)
                if state.suggestionsShown {
                    SearchSuggestions(items: state.suggestions, pick: activateAndSearch)
                }
                if isBlank {
                    offered(words)
                } else if state.results.isEmpty, state.searched, !state.searching {
                    if state.failed { refused(words) { submitCurrent() } } else { nothing(words) }
                } else if state.results.isEmpty {
                    WaitingGrid(pageWide: geo.size.width, says: words["say.loading"] ?? "")
                } else {
                    ScrollView(.vertical, showsIndicators: false) {
                        SearchGrid(pictures: shell.pictures, tiles: state.results, words: words, pageWide: geo.size.width) {
                            shell.go(titleAddress($0.title))
                        }
                        Color.clear.frame(height: barRoom)
                    }
                    .scrollDismissesKeyboard(.immediately)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .task(id: seen.language) {
            if (!state.loadedOffered && state.offered.isEmpty) || (state.loadedLanguage != nil && state.loadedLanguage != seen.language) {
                await readOffered()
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

    /// One bar with the way back, the field and a cross once there are words to clear (reference:
    /// 51.9 high across the page, the field from 48.4).
    private func field(_ words: [String: String]) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                Button { shell.back() } label: { Icon("icon_back", PhoneTokens.topBarIcon, tint: .white).frame(width: PhoneTokens.topBarBox, height: PhoneTokens.topBarBox) }
                    .buttonStyle(Pressed())
                    .padding(.leading, PhoneTokens.searchBarEdge)
                    .says(words["common.back"] ?? "")
                Icon("icon_search", PhoneTokens.searchIconSize, tint: Muted)
                    .padding(.leading, 2)
                    .padding(.trailing, PhoneTokens.searchIconGap)
                    .decoration()
                ZStack(alignment: .leading) {
                    if state.text.isEmpty {
                        Text(words["nav.search"] ?? "")
                            .font(BrandFont.of(capped(PhoneTokens.searchFieldSize, to: 1.4)))
                            .foregroundStyle(Muted)
                            .lineLimit(1)
                            .allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                    TextField("", text: fieldBinding)
                        .font(BrandFont.of(capped(PhoneTokens.searchFieldSize, to: 1.4)))
                        .multilineTextAlignment(.leading)
                        .foregroundStyle(.white)
                        .tint(.white)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .submitLabel(.search)
                        .onSubmit { submitCurrent() }
                        .accessibilityLabel(words["nav.search"] ?? "")
                        .frame(maxHeight: .infinity)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                if !state.text.isEmpty {
                    Button(action: clearQuery) {
                        CrossShape()
                            .stroke(.white, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                            .frame(width: 14, height: 14)
                            .frame(width: PhoneTokens.topBarBox, height: PhoneTokens.topBarBox)
                    }
                    .buttonStyle(Pressed())
                    .padding(.trailing, PhoneTokens.searchBarEdge)
                    .says(words["say.delete"] ?? "")
                }
            }
            .frame(height: PhoneTokens.searchBarHeight)
            .background(Plate.ignoresSafeArea(edges: .horizontal))
            Color.white.opacity(0.08).frame(height: 1)
        }
    }

    /// Before anything is typed: titles to open or play, one a line.
    @ViewBuilder
    private func offered(_ words: [String: String]) -> some View {
        if state.offered.isEmpty {
            if state.loadingOffered || !state.loadedOffered {
                WaitingLines(says: words["say.loading"] ?? "")
            } else if state.failed {
                refused(words) { Task { await readOffered() } }
            } else {
                Color.clear
            }
        } else {
            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 0) {
                    if !state.offeredTitle.isEmpty {
                        Text(state.offeredTitle)
                            .brand(PhoneTokens.searchHeadingSize, 700)
                            .foregroundStyle(.white)
                            .accessibilityAddTraits(.isHeader)
                            .frame(maxWidth: .infinity, minHeight: PhoneTokens.searchHeadingHeight, alignment: .leading)
                            .padding(.horizontal, PhoneTokens.rowEdge)
                            .padding(.top, PhoneTokens.searchHeadingTop)
                            .padding(.bottom, PhoneTokens.searchHeadingBottom)
                    }
                    LazyVStack(spacing: PhoneTokens.searchRowGap) {
                        ForEach(state.offered, id: \.title.rawValue) { TitleLine(shell: shell, tile: $0, words: words) }
                        Color.clear.frame(height: barRoom)
                    }
                }
                .frame(maxWidth: 720)
                .frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.immediately)
        }
    }

    private func nothing(_ words: [String: String]) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            ShelfArt(.glass, size: 72)
            Text((words["search.empty"] ?? "").fill("query", state.text.trimmingCharacters(in: .whitespacesAndNewlines)))
                .brand(17, 400)
                .lineSpacing(5)
                .foregroundStyle(.white)
        }
        .frame(maxWidth: 560, alignment: .leading)
        .padding(.horizontal, 24)
        .padding(.top, 48)
        .frame(maxWidth: .infinity)
    }

    private func refused(_ words: [String: String], _ again: @escaping () -> Void) -> some View {
        Problem(
            title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
            help: seen.offline ? words["problem.offline.help"] ?? "" : "",
            action: words["problem.retry"] ?? "", go: again
        )
    }

    private func readOffered() async {
        state.loadingOffered = true
        state.failed = false
        let (status, body) = await shell.askStatus("/v1/screens/search")
        guard !Task.isCancelled else {
            state.loadingOffered = false
            return
        }
        state.loadingOffered = false
        state.loadedOffered = true
        state.loadedLanguage = seen.language
        if (200...299).contains(status), let screen = try? Contract.Screen(serializedBytes: body) {
            let section = screen.sections.first { $0.id == "recommended" } ?? screen.sections.first
            state.offeredTitle = section?.hasTitle == true ? section!.title : ""
            state.offered = decodeSearchTiles(body)
            state.failed = false
        } else if status == 404 {
            // An older server has no search screen: stay honestly empty rather than reading Home
            // or showing a failure.
            state.offeredTitle = ""
            state.offered = []
            state.failed = false
        } else {
            state.offeredTitle = ""
            state.offered = []
            state.failed = true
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
            state.landedResults(generation: searchGen, tiles: decodeSearchTiles(answer), failed: answer == nil)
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
            state.landedResults(generation: searchGen, tiles: decodeSearchTiles(answer), failed: answer == nil)
        }
    }

    private func clearQuery() {
        submitTask?.cancel()
        state.activatedQuery = nil
        state.lastSearchedQuery = nil
        state.text = ""
    }
}

/// The results before they arrive: flat plates where the tiles will stand.
private struct WaitingGrid: View {
    let pageWide: CGFloat
    let says: String

    var body: some View {
        let cell = gridCell(pageWide)
        GeometryReader { page in
            VStack(spacing: gridGap) {
                ForEach(0..<Int((page.size.height / cell.height).rounded(.up)), id: \.self) { _ in
                    HStack(spacing: gridGap) {
                        ForEach(0..<gridColumns(pageWide), id: \.self) { _ in
                            RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: cell.width, height: cell.height)
                        }
                    }
                }
            }
            .padding(.top, 8)
            .frame(width: page.size.width, height: page.size.height, alignment: .top)
            .clipped()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(says)
    }
}
