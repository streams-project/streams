import Contract
import Observation
import Ports
import SwiftUI

private let settle: UInt64 = 350
let searchSettleMs = settle
private let genreCount = 6

enum Zone { case top, letters, genres, suggestions, results }

/// Monotonic generation guard for type-ahead suggestion requests.
struct SuggestRace: Equatable {
    private(set) var sent: UInt64 = 0

    mutating func next() -> UInt64 {
        sent &+= 1
        return sent
    }

    func wanted(_ reply: UInt64) -> Bool {
        reply == sent
    }
}

/// What a search holds. It outlives the page, so Back from a title finds it as it was left.
@Observable
@MainActor
public final class SearchState {
    var text = ""
    var offered: [Tile] = []
    var offeredTitle: String? = nil
    var offeredLoaded = false
    var results: [Tile] = []
    var suggestions: [String] = []
    var suggestionsOpen = false
    var zone = Zone.letters
    var place = LetterPlace()
    var tab = searchTab
    var genre = 0
    var result = 0
    var suggestion = 0
    /// True while the keyboard shows English letters in place of the profile language's own.
    var english = false
    /// True while the keyboard shows digits in place of letters.
    var digits = false
    private(set) var suggestRace = SuggestRace()
    private(set) var searchGeneration: UInt64 = 0
    private var requestedQuery: String?
    private var answeredQuery: String?
    private(set) var requestFailed = false
    var activatedQuery: String? = nil

    public init() {}

    var query: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }
    var querySettled: Bool { answeredQuery == query }
    var visibleResults: [Tile] { querySettled && !requestFailed ? results : [] }
    var suggestionsShown: Bool { suggestionsOpen && !suggestions.isEmpty }

    func nextSuggestGeneration() -> UInt64 {
        suggestRace.next()
    }

    func nextSearchGeneration() -> UInt64 {
        searchGeneration &+= 1
        requestedQuery = query
        return searchGeneration
    }

    func landedSuggestions(generation: UInt64, items: [String]) {
        guard suggestRace.wanted(generation) else { return }
        suggestion = 0
        suggestions = items
        suggestionsOpen = !items.isEmpty
        if zone == .suggestions && items.isEmpty {
            zone = .letters
        }
    }

    func landedResults(generation: UInt64, tiles: [Tile]?) {
        guard generation == searchGeneration, requestedQuery == query else { return }
        let sameQuery = querySettled
        let focused = sameQuery ? results[safe: result]?.title : nil
        answeredQuery = query
        requestFailed = tiles == nil
        results = tiles ?? []
        result = focused.flatMap { title in results.firstIndex { $0.title == title } } ?? 0
        if results.isEmpty && zone == .results { zone = .letters }
    }

    /// Close suggestions and advance the generation so in-flight responses cannot reopen them.
    func dismissSuggestions() {
        _ = suggestRace.next()
        suggestionsOpen = false
        suggestion = 0
        if zone == .suggestions {
            zone = .letters
        }
    }

    /// Clear suggestions for a blank query and advance the generation so stale answers drop.
    func clearSuggestions() {
        _ = suggestRace.next()
        suggestions = []
        suggestionsOpen = false
        suggestion = 0
        activatedQuery = nil
        if zone == .suggestions {
            zone = .letters
        }
    }

    @discardableResult
    func activateSuggestion(at index: Int? = nil) -> String? {
        let chosenIndex = index ?? suggestion
        guard let chosen = suggestions[safe: chosenIndex] else { return nil }
        dismissSuggestions()
        activatedQuery = chosen.trimmingCharacters(in: .whitespacesAndNewlines)
        text = chosen
        result = 0
        zone = visibleResults.isEmpty ? .letters : .results
        return chosen
    }
}

func searchQuery(_ typed: String) -> String {
    typed.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
}

func suggestionsOf(_ text: Data?) -> [String] {
    guard let text, let decoded = try? Contract.Suggestions(serializedBytes: text) else {
        return []
    }
    return decoded.items
}

func recommendedOf(_ text: Data?) -> (title: String?, tiles: [Tile]) {
    guard let text, let screen = try? Contract.Screen(serializedBytes: text),
          let section = screen.sections.first(where: { $0.id == "recommended" }) ?? screen.sections.first,
          !section.tiles.isEmpty
    else { return (nil, []) }
    let title = section.hasTitle && !section.title.isEmpty ? section.title : nil
    return (title, section.tiles)
}

private func tilesOf(_ text: Data?, _ limit: Int) -> [Tile]? {
    guard let text, let screen = try? Contract.Screen(serializedBytes: text) else { return nil }
    var seen = Set<TitleKey>()
    return Array(screen.sections.flatMap(\.tiles).filter { seen.insert($0.title).inserted }.prefix(limit))
}

private struct SuggestionStrip: View {
    let items: [String]
    let focus: Int

    var body: some View {
        let start = focus > 2 ? min(focus - 2, max(0, items.count - 4)) : 0
        HStack(spacing: 12.ref) {
            ForEach(Array(items.dropFirst(start).prefix(4).enumerated()), id: \.offset) { offset, item in
                let index = start + offset
                let on = index == focus
                Text(item)
                    .brand(24, 600)
                    .foregroundStyle(on ? Back : .white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .padding(.horizontal, 22.ref)
                    .frame(maxWidth: 360.ref)
                    .frame(height: 48.ref)
                    .background(on ? Color.white : Color.white.opacity(0.16), in: Capsule())
                    .saysItsWords(on: on)
            }
        }
        .frame(width: 1280.ref, height: 50.ref, alignment: .leading)
        .clipped()
    }
}

/// Search: letters and genres on the left, posters on the right.
public struct Search: View {
    let shell: Shell
    let seen: Seen
    let state: SearchState
    @State private var showProfiles = false

    public init(shell: Shell, seen: Seen, state: SearchState) {
        self.shell = shell
        self.seen = seen
        self.state = state
    }

    public var body: some View {
        let tabs = tabsOf(seen.nav)
        let genres = Array(seen.nav.filter { $0.screen == .genre }.prefix(genreCount))
        // The profile language's letters (search.letters), when it has its own; the globe switches to English.
        let own = String((seen.words["search.letters"] ?? "").filter { !$0.isWhitespace && $0 != "\u{200F}" })
        let hasOwn = !own.isEmpty && own != englishLetters
        let english = !hasOwn || state.english
        let alphabet = english ? englishLetters : own
        // English letters and digits in a right to left screen fill their lines from the left.
        let keys = LetterKeys(
            state.digits ? digitKeys : alphabet,
            globe: hasOwn,
            mirrored: (english || state.digits) && seen.rtl,
            switchWord: state.digits ? String(alphabet.prefix(3)) : number("123")
        )
        let person = seen.profiles.first { $0.id == seen.active } ?? seen.profiles.first
        let shown = state.query.isEmpty ? state.offered : state.visibleResults

        func press(_ word: Word) -> Bool {
            switch state.zone {
            case .top:
                switch word {
                case .left, .right:
                    if let next = barStep(state.tab, word, tabs: tabs.count, bell: false) { state.tab = next }
                case .down: state.zone = .letters
                case .ok:
                    if state.tab == whoTab { showProfiles = true }
                    else if state.tab == searchTab { state.zone = .letters }
                    else if let tab = tabs[safe: state.tab] { shell.go(Address.of(tab.screen.word)) }
                // From the bar Back returns to the letters first; from the letters it leaves.
                case .back:
                    state.tab = searchTab
                    state.zone = .letters
                case .up: break
                }
            case .letters:
                switch word {
                case .ok:
                    switch state.place.top(keys) {
                    case .globe:
                        state.english.toggle()
                        state.digits = false
                    case .digits:
                        state.digits.toggle()
                    default:
                        state.text = state.place.press(state.text, keys)
                    }
                case .back: shell.back()
                default:
                    if let next = state.place.move(word, keys) {
                        state.place = next
                    } else if word == .up {
                        state.zone = .top
                    } else if word == .down && !genres.isEmpty {
                        state.zone = .genres
                    } else if word == .right {
                        if state.suggestionsShown && (state.place.line <= 1 || shown.isEmpty) {
                            state.zone = .suggestions
                            state.suggestion = min(state.suggestion, max(0, state.suggestions.count - 1))
                        } else if !shown.isEmpty {
                            state.zone = .results
                        }
                    }
                }
            case .genres:
                switch word {
                case .up: if state.genre > 0 { state.genre -= 1 } else { state.zone = .letters }
                case .down: if state.genre < genres.count - 1 { state.genre += 1 }
                case .right: if !shown.isEmpty { state.zone = .results }
                case .ok: if let id = genres[safe: state.genre]?.genre { shell.go(Address.genre + id) }
                case .back: shell.back()
                case .left: break
                }
            case .suggestions:
                switch word {
                case .left:
                    if state.suggestion > 0 { state.suggestion -= 1 } else { state.zone = .letters }
                case .right:
                    if state.suggestion < state.suggestions.count - 1 { state.suggestion += 1 }
                case .up:
                    state.zone = .top
                case .down:
                    if !shown.isEmpty { state.zone = .results }
                case .ok:
                    _ = state.activateSuggestion()
                case .back:
                    state.dismissSuggestions()
                }
            case .results:
                if word == .ok {
                    if let tile = shown[safe: state.result] { shell.go(titleAddress(tile.title)) }
                } else if word == .back {
                    state.zone = .letters
                } else if word == .left && state.result % postersAcross == 0 {
                    state.zone = .letters
                } else if word == .up && state.result < postersAcross {
                    state.zone = state.suggestionsShown ? .suggestions : .top
                    state.suggestion = min(state.suggestion, max(0, state.suggestions.count - 1))
                } else {
                    state.result = gridMove(state.result, word, shown.count - 1)
                }
            }
            return true
        }

        // What the remote is on: a tab, a key of the grid, a genre, a suggestion, or a poster.
        func hereIs() -> String {
            switch state.zone {
            case .top:
                if state.tab == searchTab { return seen.say("nav.search") }
                if state.tab == whoTab { return person?.name ?? seen.say("profiles.choose") }
                return tabs[safe: state.tab]?.label ?? ""
            case .letters:
                switch state.place.top(keys) {
                case .space: return seen.say("say.space")
                case .delete: return seen.say("say.delete")
                case .globe: return seen.say("say.letters")
                case .digits: return keys.switchWord
                case nil: return keys.at(state.place.line, state.place.column).map { number($0) } ?? ""
                }
            case .genres:
                return genres[safe: state.genre]?.label ?? ""
            case .suggestions:
                return state.suggestions[safe: state.suggestion] ?? ""
            case .results:
                return shown[safe: state.result]?.name ?? ""
            }
        }

        return ZStack(alignment: .topLeading) {
            PosterGrid(
                pictures: shell.pictures,
                tiles: shown,
                focus: state.zone == .results ? state.result : -1,
                left: 566,
                top: state.suggestionsShown ? 288 : 232,
                words: seen.words
            )
            TopBar(
                pictures: shell.pictures,
                tabs: tabs, active: searchTab, focus: state.zone == .top ? state.tab : -1,
                person: person, server: seen.server, bell: false, words: seen.words
            )
            LetterGrid(focus: state.zone == .letters ? state.place : nil, keys: keys, words: seen.words)
                .offset(x: pageEdge.ref, y: 160.ref)
            Menu(lines: genres.map { MenuLine(word: $0.label) }, focus: state.zone == .genres ? state.genre : -1, width: 440)
                // The genres sit under the grid, however many lines its letters take.
                .offset(x: (pageEdge - menuWords).ref, y: CGFloat(160 + keys.high + 14).ref)
            // Either what has been typed so far (with a search icon, as on the reference), or the
            // server's heading for its untyped recommendations.
            HStack(spacing: 14.ref) {
                if !state.query.isEmpty {
                    Icon("icon_search", 32, tint: .white)
                }
                Text(
                    state.query.isEmpty
                        ? (state.offered.isEmpty ? "" : (state.offeredTitle ?? seen.say("search.recommended")))
                        : state.text
                )
                .brand(40).foregroundStyle(.white).lineLimit(1)
            }
            .frame(width: 1280.ref, alignment: .leading)
            .offset(x: 566.ref, y: 150.ref)
            if state.suggestionsShown {
                SuggestionStrip(items: state.suggestions, focus: state.zone == .suggestions ? state.suggestion : -1)
                    .offset(x: 566.ref, y: 214.ref)
            }
            if !state.query.isEmpty && shown.isEmpty {
                let key = state.querySettled
                    ? (state.requestFailed ? "error.no_server" : "search.empty")
                    : "say.loading"
                Text(seen.say(key).fill("query", state.query))
                    .brand(28)
                    .lines(28, 38)
                    .foregroundStyle(Muted)
                    .frame(width: 1000.ref, alignment: .leading)
                    .offset(x: 566.ref, y: state.suggestionsShown ? 288.ref : 232.ref)
                    .accessibilityAddTraits(.updatesFrequently)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(on: !showProfiles, says: hereIs()) { press($0) }
        .overlay {
            if showProfiles { ProfileMenu(shell: shell, seen: seen, person: person) { showProfiles = false } }
        }
        .task {
            guard !state.offeredLoaded else { return }
            state.offeredLoaded = true
            let recommended = recommendedOf(await shell.read("/v1/screens/search"))
            state.offeredTitle = recommended.title
            state.offered = recommended.tiles
        }
        .task(id: state.text) {
            let typed = state.query
            guard !typed.isEmpty else {
                _ = state.nextSearchGeneration()
                state.results = []
                state.result = 0
                state.clearSuggestions()
                return
            }
            let query = searchQuery(typed)
            if state.activatedQuery == typed {
                let searchGen = state.nextSearchGeneration()
                let answer = await shell.read("/v1/search?q=\(query)")
                guard !Task.isCancelled else { return }
                state.landedResults(generation: searchGen, tiles: tilesOf(answer, .max))
                if !state.results.isEmpty && state.zone == .letters {
                    state.zone = .results
                }
                return
            }
            state.activatedQuery = nil
            let suggestGen = state.nextSuggestGeneration()
            let searchGen = state.nextSearchGeneration()
            try? await Task.sleep(nanoseconds: settle * 1_000_000)
            if Task.isCancelled { return }
            let suggestTask = Task { @MainActor in
                guard state.suggestRace.wanted(suggestGen) else { return }
                let answer = await shell.read("/v1/search/suggest?q=\(query)")
                guard !Task.isCancelled else { return }
                state.landedSuggestions(generation: suggestGen, items: suggestionsOf(answer))
            }
            let searchTask = Task { @MainActor in
                let answer = await shell.read("/v1/search?q=\(query)")
                guard !Task.isCancelled else { return }
                state.landedResults(generation: searchGen, tiles: tilesOf(answer, .max))
            }
            await withTaskCancellationHandler {
                await suggestTask.value
                await searchTask.value
            } onCancel: {
                suggestTask.cancel()
                searchTask.cancel()
            }
        }
    }
}
