import Contract
import Observation
import Ports
import SwiftUI

private let rise: CGFloat = 810
private let riseTime = 0.32

/// How many rows this surface draws under the focused one: one, the next row's title and the top of
/// its tiles, as a row screen shows it
/// (`notes/netflix-reference/tv/00-netflix-on-the-tv-measured.md` section 6b: "next row title
/// 948-978, next row tiles from 998 with 82 px visible"). The page draws it from `focus.row + 1`
/// below, and `near` is derived from it.
let rowsBelowFocus = 1

/// How near the last row the focus has to come before the rest of the page is read: the focused row
/// and every row already drawn under it.
///
/// Derived from the band this surface draws, not from a fetch Netflix was seen to make. Reading on
/// arrival at the very last row would leave the viewer looking at an empty band below the focus while
/// the answer is in flight, so the read starts where the band ends - the smallest window that keeps a
/// row under the focus, and no prefetch beyond it.
///
/// Section 7 is not evidence for this number: it measures single steps on the profile gate, where
/// every step costs a fetch and nothing is prefetched, which says nothing about how a page of rows
/// is paged.
let readNear = rowsBelowFocus + 1

private enum Where { case top, hero, row }

private let rowKinds: Set<SectionKind> = [.row, .ranked, .continue, .grid]

private func emptyMessage(_ screen: ScreenName) -> String? {
    switch screen {
    case .mine: "mine.empty"
    case .games: "games.soon"
    default: nil
    }
}

@MainActor
private func browseScreen(_ seen: Seen) -> ScreenName {
    if seen.route?.target == .kidsHome { return .kids }
    return seen.route.flatMap { $0.hasScreen ? $0.screen : nil } ?? .home
}

/// Where the viewer is on a page of rows. It knows nothing about drawing.
@Observable
@MainActor
private final class PageFocus {
    var rows: [Contract.Section]
    var tabs: Int
    var hero: Bool
    var place: Where
    var row = 0
    var tab: Int
    /// This page's own tab.
    var active: Int
    var button = 0
    /// Which way the last row change went, so the rows slide the right way.
    var way: CGFloat = 1
    /// The rows read past the first answer, the place the next read starts from, and whether one is
    /// already out. They sit with the focus, so a page returned to keeps the rows it had reached.
    var extra: [Contract.Section] = []
    var cursor: Cursor?
    var reading = false
    /// True once every picture this page opens with has been there.
    @ObservationIgnored var looked = false
    /// True once this page's first cursor has been taken from the answer.
    var seeded = false
    /// Where each row was left, by the row's id: the place and the title on it. A row the viewer comes
    /// back to, or sees below, opens there; a fresh answer that moved the title keeps the title.
    private var columns: [String: (at: Int, title: TitleKey?)] = [:]

    init(rows: [Contract.Section], tabs: Int, active: Int, hero: Bool) {
        self.rows = rows
        self.tabs = tabs
        self.hero = hero
        self.tab = active
        self.active = active
        self.place = hero || rows.isEmpty ? (hero ? .hero : .top) : .row
    }

    private var above: Where { hero ? .hero : .top }

    func reconcile(rows: [Contract.Section], tabs: Int, active: Int, hero: Bool) {
        if self.rows != rows { self.rows = rows }
        if self.tabs != tabs { self.tabs = tabs }
        if self.hero != hero { self.hero = hero }
        if self.active != active {
            if tab == self.active { tab = active }
            self.active = active
        }
        if tab >= tabs { tab = active }
        if row >= rows.count { row = max(0, rows.count - 1) }
        if place == .row && rows.isEmpty { place = above }
        if place == .hero && !hero { place = rows.isEmpty ? .top : .row }
    }

    /// The tile a row was left on, or its first.
    func columnOf(_ index: Int) -> Int {
        guard let section = rows[safe: index], let kept = columns[section.id] else { return 0 }
        let tiles = section.tiles ?? []
        if tiles[safe: kept.at]?.title == kept.title { return kept.at }
        if let moved = tiles.firstIndex(where: { $0.title == kept.title }) { return moved }
        return min(kept.at, max(tiles.count - 1, 0))
    }

    var column: Int { columnOf(row) }

    private func keep(_ at: Int) {
        guard let section = rows[safe: row] else { return }
        columns[section.id] = (at, section.tiles[safe: at]?.title)
    }

    private var lastColumn: Int { (rows.indices.contains(row) ? rows[row].tiles.count ?? 0 : 0) - 1 }

    func press(_ word: Word) -> Bool {
        switch word {
        case .up:
            if place == .row && row > 0 { way = -1; row -= 1 }
            else if place == .row { place = above }
            else if place == .hero { place = .top }
            else { return false }
        case .down:
            if place == .top && hero { place = .hero }
            else if (place == .hero || place == .top) && !rows.isEmpty { place = .row; row = 0 }
            else if place == .row && row < rows.count - 1 { way = 1; row += 1 }
            else { return false }
        case .left:
            if place == .top, let next = barStep(tab, word, tabs: tabs) { tab = next }
            else if place == .hero { button = 0 }
            else if place == .row && column > 0 { keep(column - 1) }
            else { return false }
        case .right:
            if place == .top, let next = barStep(tab, word, tabs: tabs) { tab = next }
            else if place == .hero { button = 1 }
            else if place == .row && column < lastColumn { keep(column + 1) }
            else { return false }
        case .back:
            switch place {
            case .row: place = above
            case .hero: place = .top
            // Focus wandered along the bar without choosing: Back brings it home to this page's tab
            // first, and only then leaves the page.
            case .top:
                if tab != active { tab = active } else { return false }
            }
        case .ok:
            return false
        }
        return true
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

/// A page of rows. The parts draw, and this file only knows where the focus is.
public struct Browse: View {
    let shell: Shell
    let seen: Seen
    @State private var focus: PageFocus?
    @Environment(\.pages) private var memory
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.displayScale) private var scale
    @Environment(\.looked) private var looked
    @State private var store = DetailStore()
    @State private var reads = Reads()
    @State private var shownRow = 0
    @State private var menu = false
    @State private var loadingTab: Int?

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        if let data = seen.screen, screenHere(seen) {
            page(data)
        } else {
            // The answer for this address is still on its way. The bar stands with the tab already
            // lit and the body stays black: no tiles of the tab before, and no skeleton either.
            waiting()
        }
    }

    private func waiting() -> some View {
        let current = browseScreen(seen)
        let tabs = tabsOf(seen.nav)
        let active = tabs.firstIndex(where: { $0.screen == current }) ?? searchTab
        let person = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first
        let tab = loadingTab ?? active

        func press(_ word: Word) -> Bool {
            switch word {
            case .left, .right:
                if let next = barStep(tab, word, tabs: tabs.count) { loadingTab = next }
            case .ok:
                if tab == whoTab { menu = true }
                else if tab == searchTab { shell.go(Address.search) }
                else if tab == bellTab { shell.go(Address.notifications) }
                else if tab != active, let item = tabs[safe: tab] { shell.go(Address.of(item.screen.word)) }
            case .back:
                if loadingTab != nil && tab != active { loadingTab = nil }
                else if current != .home && current != .kids { shell.back() }
                else { return false }
            case .down, .up: break
            }
            return true
        }

        let label = switch tab {
        case whoTab: person?.name ?? seen.say("profiles.choose")
        case searchTab: seen.say("nav.search")
        case bellTab: bellSays(seen.words, unread: seen.unreadNotifications)
        default: tabs[safe: tab]?.label ?? ""
        }
        return ZStack(alignment: .topLeading) {
            Back
            // The bar a loading page draws is the bar it will have, bell and count included: the
            // two are the same view, and a count that appeared when the rows did would move under
            // the hand of a viewer already walking the bar.
            TopBar(
                pictures: shell.pictures, tabs: tabs, active: active, focus: tab,
                person: person, server: seen.server, unread: seen.unreadNotifications,
                words: seen.words
            )
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(on: !menu, says: sayBoth(label, seen.say("say.loading"))) { press($0) }
        .overlay {
            if menu { ProfileMenu(shell: shell, seen: seen, person: person) { menu = false } }
        }
    }

    private func page(_ data: Contract.Screen) -> some View {
        let current = browseScreen(seen)
        let tabs = tabsOf(seen.nav)
        let active = tabs.firstIndex(where: { $0.screen == current }) ?? searchTab
        let person = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first
        // A page is drawn from what was kept and then from the fresh answer. The focus belongs to the page.
        // Each page keeps where the viewer was for the run of the app, so coming back from a title lands
        // on the tile that opened it.
        let key = "\(seen.active ?? "") \(current.word) \(seen.route?.genre ?? "")"
        let kept = self.focus ?? (memory.pages[key] as? PageFocus)
        // The answer's own rows come first, then the rows read from its cursor.
        let read = data.sections + (kept?.extra ?? [])
        let sections = read.filter { !$0.tiles.isEmpty }
        let rows = sections.filter { rowKinds.contains($0.kind) }
        let lead = sections.first(where: { $0.kind == .hero })?.tiles.first
        let focus = kept ?? {
            let made = PageFocus(rows: rows, tabs: tabs.count, active: active, hero: lead != nil)
            memory.pages[key] = made
            return made
        }()
        focus.reconcile(rows: rows, tabs: tabs.count, active: active, hero: lead != nil)
        let inRow = focus.place == .row
        let showRow = inRow || (lead == nil && !rows.isEmpty)

        func choose() {
            if focus.place == .top && focus.tab == whoTab {
                menu = true
            } else if focus.place == .top && focus.tab == searchTab {
                shell.go(Address.search)
            } else if focus.place == .top && focus.tab == bellTab {
                // The feed. `app/Television.swift` has routed `.notifications` since the screen
                // landed; this is the line that lets a viewer reach it.
                shell.go(Address.notifications)
            } else if focus.place == .top {
                if tabs.indices.contains(focus.tab) { shell.go(Address.of(tabs[focus.tab].screen.word)) }
            } else if focus.place == .row {
                if rows.indices.contains(focus.row), let tile = rows[focus.row].tiles[safe: focus.column] {
                    shell.go(titleAddress(tile.title))
                }
            } else if let lead {
                if focus.button == 1 || lead.isSeries { shell.go(titleAddress(lead.title)) }
                else { shell.go(watchAddress(lead.title)) }
            }
        }

        func press(_ word: Word) -> Bool {
            if word == .ok { choose(); return true }
            if focus.press(word) { return true }
            // Back from the top of any page but Home goes Home. From Home it leaves the app.
            if word == .back && current != .home && current != .kids { shell.back(); return true }
            return false
        }

        // What the remote is on: a tab, the search button, who is watching, a hero button, or a
        // title in a row. This screen paints its own focus, so this is what a person using a
        // screen reader hears as they press keys (`app/Remote.swift`).
        func hereIs() -> String {
            switch focus.place {
            case .top:
                if focus.tab == whoTab { return person?.name ?? seen.say("profiles.choose") }
                if focus.tab == searchTab { return seen.say("nav.search") }
                // The count is drawn on the bell and nowhere else, so it is the whole of what this
                // stop has to say. One statement, said here and drawn in `TopBar`.
                if focus.tab == bellTab { return bellSays(seen.words, unread: seen.unreadNotifications) }
                return tabs[safe: focus.tab]?.label ?? ""
            case .hero:
                guard let lead else { return "" }
                return sayBoth(seen.say(focus.button == 1 ? "common.more_info" : "common.play"), lead.name)
            case .row:
                guard let row = rows[safe: focus.row] else { return "" }
                let label = row.tiles[safe: focus.column].map {
                    tileName($0, seen.words, ranked: row.kind == .ranked)
                }
                return sayBoth(label, row.title)
            }
        }

        let way = focus.way
        let look = Look(
            rows: rows, open: showRow ? focus.row : nil, inRow: inRow, lead: lead, scale: scale,
            columnOf: focus.columnOf, known: { store.kept[$0]?.images ?? [] }
        )
        return ZStack(alignment: .topLeading) {
            TopBar(
                pictures: shell.pictures,
                tabs: tabs, active: active, focus: focus.place == .top ? focus.tab : -1,
                person: person, server: seen.server, unread: seen.unreadNotifications, words: seen.words
            )
            if showRow {
                ZStack {
                    if rows.indices.contains(shownRow) {
                        OpenRow(
                            shell: shell, words: seen.words, store: store, section: rows[shownRow],
                            // A row sliding away keeps the tile it was left on.
                            at: focus.columnOf(shownRow), focused: inRow
                        )
                        .id(shownRow)
                        .transition(.asymmetric(
                            insertion: .offset(y: way * rise.ref).combined(with: .opacity),
                            removal: .offset(y: -way * rise.ref).combined(with: .opacity)
                        ))
                    }
                }
            } else if let lead {
                HeroCard(shell: shell, seen: seen, store: store, lead: lead, button: focus.place == .hero ? focus.button : -1)
            } else if rows.isEmpty, let empty = emptyMessage(data.name) {
                Text(seen.say(empty))
                    .brand(32)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            let below = showRow ? focus.row + rowsBelowFocus : 0
            if let next = rows[safe: below] {
                NextRow(pictures: shell.pictures, section: next, high: !showRow, words: seen.words, at: focus.columnOf(below))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(on: !menu, says: hereIs()) { press($0) }
        .overlay {
            if menu { ProfileMenu(shell: shell, seen: seen, person: person) { menu = false } }
        }
        .onAppear {
            if self.focus == nil { self.focus = focus }
            if let loadingTab {
                focus.place = .top
                focus.tab = loadingTab >= tabs.count ? active : loadingTab
                self.loadingTab = nil
            }
            shownRow = focus.row
            if !focus.seeded {
                focus.seeded = true
                focus.cursor = data.cursor
            }
            readOn(focus, rows.count)
        }
        .task(id: look) { await readAhead(look, focus) }
        .onDisappear { reads.keep([]) }
        .onChange(of: focus.row) { _, now in
            // The new direction is drawn first, then the rows move.
            DispatchQueue.main.async { withAnimation(reduceMotion ? nil : glide(riseTime)) { shownRow = now } }
            readOn(focus, rows.count)
        }
    }

    /// The pictures of this page, and then the ones one more press would show, until the remote moves.
    private func readAhead(_ look: Look, _ focus: PageFocus) async {
        reads.keep(look.now + look.next)
        if !focus.looked {
            reads.start(look.now, shell.pictures)
            // The words of the title on top, and its drawn name when only they have it.
            if let lead = look.lead, let told = await keepDetail(shell, store, lead.title),
               let mark = markWanted(lead.images + told.images, heroMark, scale) {
                await reads.wait([mark], shell.pictures)
            }
            await reads.wait(look.now, shell.pictures)
            if Task.isCancelled { return }
            focus.looked = true
            looked()
        }
        try? await Task.sleep(nanoseconds: restMs * 1_000_000)
        if Task.isCancelled { return }
        // What is on screen is never behind what may come next.
        await reads.wait(look.now, shell.pictures)
        if Task.isCancelled { return }
        reads.start(look.next, shell.pictures)
        if let below = look.below { await keepDetail(shell, store, below) }
    }

    /// The rest of the page. The server builds many more rows than one answer carries and hands back
    /// a cursor for the rest; without this read the rows past the first answer cannot be reached at
    /// all, because one row fills a television screen and the viewer walks down them one at a time.
    private func readOn(_ focus: PageFocus, _ count: Int) {
        guard focus.row >= count - readNear, let mark = focus.cursor, !focus.reading else { return }
        focus.reading = true
        Task { @MainActor in
            let answer = await shell.read("/v1/more/" + mark)
            focus.reading = false
            guard let answer,
                  let more = try? More(serializedBytes: answer) else { return }
            focus.extra += more.sections ?? []
            focus.cursor = more.cursor
        }
    }
}

/// Where the viewer was on each page of rows, for the run of the app.
@MainActor
public final class PageMemory {
    var pages: [String: AnyObject] = [:]
    public init() {}
}

private struct PagesKey: EnvironmentKey {
    @MainActor static let defaultValue = PageMemory()
}

extension EnvironmentValues {
    public var pages: PageMemory {
        get { self[PagesKey.self] }
        set { self[PagesKey.self] = newValue }
    }
}

extension Array {
    subscript(safe index: Int) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}
