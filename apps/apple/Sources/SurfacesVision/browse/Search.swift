import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

private let settleMs: UInt64 = 350

struct SearchSubmission: Equatable {
    let query: String

    init?(_ text: String) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        query = trimmed
    }

    private var encoded: String { query.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "" }
    var path: String { "/v1/search?q=\(encoded)" }
    var suggestPath: String { "/v1/search/suggest?q=\(encoded)" }
}

func recommendedSearch(_ screen: Contract.Screen?) -> (title: String?, tiles: [Tile]) {
    guard let screen,
          let section = screen.sections.first(where: { $0.id == "recommended" }) ?? screen.sections.first,
          !section.tiles.isEmpty
    else { return (nil, []) }
    let title = section.hasTitle && !section.title.isEmpty ? section.title : nil
    return (title, section.tiles)
}

/// What was typed and what came back, kept by the window so a title opened from the results and
/// closed again finds them as they were.
@Observable
@MainActor
final class SearchState {
    enum Answer: Equatable { case waiting, lost, found([Tile]) }

    var text = ""
    var offered: [Tile] = []
    var offeredTitle: String?
    var offeredLoaded = false
    private(set) var suggestions: [String] = []
    private(set) var answer = Answer.found([])
    private var answered: String?

    var asked: SearchSubmission? { SearchSubmission(text) }

    /// Starts on what is typed now. An answer to anything older is dropped when it lands.
    func begin() -> SearchSubmission? {
        guard let asked else {
            suggestions = []
            answer = .found([])
            answered = nil
            return nil
        }
        if answered != asked.query { answer = .waiting }
        return asked
    }

    func landed(_ request: SearchSubmission, tiles: [Tile]?) {
        guard request == asked else { return }
        answered = request.query
        answer = tiles.map { .found($0) } ?? .lost
    }

    func landed(_ request: SearchSubmission, suggestions items: [String]) {
        guard request == asked else { return }
        // The words already typed are no suggestion.
        suggestions = items.filter { $0.caseInsensitiveCompare(request.query) != .orderedSame }
    }
}

/// Search as the television has it: what is offered before a word is typed, then suggestions and
/// titles as the words come. The letters are the system's own keyboard, or the viewer's voice.
struct SearchPage: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @Bindable var state: SearchState

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    SearchField(text: $state.text, word: seen.say("nav.search"), clearWord: seen.say("say.delete"), page: page)
                        .padding(.horizontal, page.edge)
                    chips(page)
                    results(page)
                }
                .padding(.top, 24)
                .padding(.bottom, page.edge)
            }
            .scrollIndicators(.hidden)
        }
        .task {
            guard !state.offeredLoaded else { return }
            let read = await shell.read("/v1/screens/search").flatMap { try? Contract.Screen(serializedBytes: $0) }
            let offer = recommendedSearch(read)
            state.offeredLoaded = read != nil
            state.offered = offer.tiles
            state.offeredTitle = offer.title
        }
        .task(id: state.text) { await look() }
    }

    private func look() async {
        guard let request = state.begin() else { return }
        try? await Task.sleep(nanoseconds: settleMs * 1_000_000)
        guard !Task.isCancelled else { return }
        async let words = shell.read(request.suggestPath)
        async let titles = shell.read(request.path)
        let suggested = await words.flatMap { try? Contract.Suggestions(serializedBytes: $0) }?.items ?? []
        state.landed(request, suggestions: suggested)
        let screen = await titles.flatMap { try? Contract.Screen(serializedBytes: $0) }
        guard !Task.isCancelled else { return }
        var once = Set<TitleKey>()
        state.landed(request, tiles: screen?.sections.flatMap(\.tiles).filter { once.insert($0.title).inserted })
    }

    /// Suggestions while words are typed, and the genres while there are none.
    @ViewBuilder
    private func chips(_ page: Page) -> some SwiftUI.View {
        let genres = genresOf(seen.nav)
        let typed = state.asked != nil
        if typed ? !state.suggestions.isEmpty : !genres.isEmpty {
            ScrollView(.horizontal) {
                HStack(spacing: 12) {
                    if typed {
                        ForEach(state.suggestions, id: \.self) { word in
                            Pill(word: word, page: page) { state.text = word }
                        }
                    } else {
                        ForEach(genres, id: \.id) { genre in
                            Pill(word: genre.label, page: page) { shell.go(Address.genre + genre.genre) }
                        }
                    }
                }
                .padding(.horizontal, page.edge)
            }
            .scrollIndicators(.hidden)
            // Fade only the margins so a resting chip stays fully legible at either end.
            .mask {
                HStack(spacing: 0) {
                    LinearGradient(colors: [.clear, Ink], startPoint: .leading, endPoint: .trailing).frame(width: page.edge)
                    Ink
                    LinearGradient(colors: [Ink, .clear], startPoint: .leading, endPoint: .trailing).frame(width: page.edge)
                }
                .environment(\.layoutDirection, .leftToRight)
            }
        }
    }

    @ViewBuilder
    private func results(_ page: Page) -> some SwiftUI.View {
        let open: (TitleKey) -> Void = { shell.go(titleAddress($0)) }
        if let asked = state.asked {
            switch state.answer {
            case .found(let tiles) where !tiles.isEmpty:
                TileGrid(pictures: shell.pictures, tiles: tiles, words: seen.words, page: page, open: open)
            case .found:
                said(seen.say("search.empty").fill("query", asked.query), page)
            case .lost:
                said(seen.say("error.no_server"), page)
            case .waiting:
                said(seen.say("say.loading"), page)
            }
        } else if !state.offered.isEmpty {
            RowTitle(state.offeredTitle ?? seen.say("search.recommended"), page).padding(.top, 8)
            TileGrid(pictures: shell.pictures, tiles: state.offered, words: seen.words, page: page, open: open)
        }
    }

    private func said(_ words: String, _ page: Page) -> some SwiftUI.View {
        Text(words)
            .brand(page.of(28)).lines(page.of(28), page.of(40))
            .foregroundStyle(Muted)
            .frame(maxWidth: 700, alignment: .leading)
            .padding(.horizontal, page.edge)
            .accessibilityAddTraits(.updatesFrequently)
    }
}

struct SearchField: SwiftUI.View {
    @Binding var text: String
    let word: String
    let clearWord: String
    let page: Page

    var body: some SwiftUI.View {
        HStack(spacing: 14) {
            Icon("icon_search", 24, tint: InkSoft).decoration()
            TextField("", text: $text, prompt: Text(word).foregroundStyle(Muted))
                .font(BrandFont.of(page.of(32), 500))
                .foregroundStyle(Ink)
                .startsWithTheLanguage()
                .textFieldStyle(.plain)
                .autocorrectionDisabled()
                .submitLabel(.search)
                .accessibilityLabel(word)
                .frame(minHeight: Reach.target)
            if !text.isEmpty {
                RoundButton(icon: "icon_erase", says: clearWord, quiet: false, size: 22) { text = "" }
            }
        }
        .padding(.leading, 22)
        .padding(.trailing, text.isEmpty ? 22 : 6)
        .frame(maxWidth: 720, minHeight: Reach.target)
        .background(Quiet, in: Capsule())
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The genres of the menu, one for each name. The server sends a genre for films and again for series
/// under the same word, and two buttons with one word cannot be told apart. The first is kept, which is
/// the one the television has room to show.
func genresOf(_ nav: [NavItem]) -> [NavItem] {
    var known: Set<String> = []
    return nav.filter { $0.screen == .genre && $0.hasGenre && known.insert($0.label).inserted }
}
