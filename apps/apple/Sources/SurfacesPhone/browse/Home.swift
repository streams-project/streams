import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The pages the chips offer, in the reference's order; the rest of the menu lives in the bar.
private let chipScreens: [ScreenName] = [.series, .films, .games, .new]

/// How many rows before the end of a page the next part is asked for. Netflix's web home appends
/// its next block "roughly two viewports of remaining scroll" before the end; a phone viewport is
/// about four rows of 217, so two viewports is about eight. Three is the careful end of that.
private let aheadRows = 3

/// How far down the page the billboard's colour reaches, by `artGlowStops`.
private let glowHigh: CGFloat = 760

/// The last offset seen, held outside view state: it changes on every scrolled frame, and a page
/// that re-reads its own body that often draws nothing new for the cost.
@MainActor
private final class Drift {
    var last: CGFloat = 0
}

/// A main page (Home, Series, Films, a genre): the pinned header, the billboard and the rows, laid
/// out and behaving as the reference's. The page behind the billboard takes its picture's colour and
/// scrolls away with it; the chips slide away while the page scrolls down and come back as soon as
/// it scrolls up.
struct Home: View {
    let shell: Shell
    let seen: Seen
    /// The page to draw, when it is not the one the app is on: the ground under an open title.
    var place: RouteTarget? = nil

    @Environment(Place.self) private var around: Place?
    /// The last answer for this page. The app's one screen slot keeps the page before this one
    /// until the answer lands, and holds another page while something is open over this one.
    @State private var held: Screen? = nil
    /// The page of another genre, still in the slot when this genre was asked for.
    @State private var left: Screen? = nil
    @State private var tint: Color = Back
    @State private var chipsHidden = false
    @State private var headerSolid = false
    @State private var saved = false
    @State private var story = ""
    @State private var asking = false
    @State private var drift = Drift()

    var body: some View {
        let words = seen.words
        let route = place ?? seen.route
        let here = route?.page ?? .home
        let screen = current(here) ?? held
        let sections = screen?.sections ?? []
        let lead = sections.first(where: { $0.kind == .hero })?.tiles.first
        let rows = sections.filter { rowKinds.contains($0.kind) }
        let onHome = here == .home || here == .kids
        let genre = here == .genre ? seen.nav.first(where: { $0.screen == .genre && $0.genre == route?.genre })?.label : nil
        let title = genre ?? seen.nav.first(where: { $0.screen == here })?.label ?? words["app.title"] ?? seen.brand

        GeometryReader { proxy in
            let topInset = proxy.safeAreaInsets.top
            let chips = makeChips(onHome: onHome, genre: genre, route: route)
            let chipsHigh = chips.isEmpty ? 0 : grown(chipRowHeight)
            let headerHigh = topBarHeight + chipsHigh

            ZStack(alignment: .top) {
                if screen == nil {
                    if around?.refused(seen) ?? seen.offline {
                        Problem(
                            title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                            help: seen.offline ? words["problem.offline.help"] ?? "" : "",
                            action: words["problem.retry"] ?? ""
                        ) { shell.swap(route?.address ?? Address.home) }
                    } else {
                        WaitingRows(billboard: true, says: words["say.loading"] ?? "")
                            .padding(.top, headerHigh)
                    }
                } else if lead == nil, rows.isEmpty {
                    Problem(title: words["notice.off.titles"] ?? "", action: words["problem.retry"] ?? "") {
                        shell.swap(route?.address ?? Address.home)
                    }
                } else {
                    ScrollViewReader { reader in
                        page(lead, rows, words, proxy.size)
                            .contentMargins(.top, headerHigh, for: .scrollContent)
                            .modifier(Drifted { moved($0) })
                            .onPreferenceChange(ScrollOffsetKey.self) { value in
                                // Only the reader before iOS 18 writes this; from 18 the scroll view's
                                // own geometry is read instead. The content rests below the header, so
                                // the distance scrolled is measured from there and is nought at rest.
                                guard #unavailable(iOS 18.0) else { return }
                                moved(topInset + headerHigh - value)
                            }
                            .onChange(of: around?.topAsked) { _, _ in
                                withAnimation(.easeInOut(duration: 0.35)) { reader.scrollTo("top", anchor: .top) }
                            }
                    }
                }

                VStack(spacing: 0) {
                    TopBar(
                        server: seen.server,
                        name: title,
                        back: onHome ? nil : { shell.back() },
                        bell: onHome && seen.active != nil ? { shell.go(Address.notifications) } : nil,
                        downloads: onHome && seen.active != nil && shell.downloads != nil ? { around?.openSaved() } : nil,
                        savedCount: seen.saved.count,
                        unreadCount: seen.unreadNotifications,
                        words: words
                    )
                    .padding(.top, topInset)

                    ChipRow(chips: chips, shown: chipsHidden ? 0 : 1)
                        .frame(height: chipsHidden ? 0 : chipsHigh)
                        .clipped()
                }
                .background(Back.opacity(headerSolid ? 0.97 : 0))
                .animation(.easeInOut(duration: 0.22), value: chipsHidden)
                .animation(.easeInOut(duration: 0.22), value: headerSolid)
                .ignoresSafeArea(edges: .top)
            }
            .environment(\.tileBox, tileBox(proxy.size.width))
        }
        .onAppear { held = current(here) ?? held }
        .onChange(of: seen.screen) { _, _ in
            if let now = current(here) { held = now }
        }
        .onChange(of: route?.genre) { was, now in
            guard here == .genre, was != nil, was != now else { return }
            left = seen.screen
            held = nil
        }
        .task(id: lead?.title) {
            guard let lead else { return }
            saved = false
            story = ""
            guard let detail = await shell.read("/v1/titles/\(lead.title.path)", as: TitleDetail.self) else { return }
            saved = detail.inList
            story = detail.overview
        }
    }

    /// The app's screen, when it is this page's.
    private func current(_ here: ScreenName) -> Screen? {
        guard let screen = seen.screen, screen != left else { return nil }
        // A child's home page answers to either name.
        let homes: Set<ScreenName> = [.home, .kids]
        guard screen.name == here || (homes.contains(here) && homes.contains(screen.name)) else { return nil }
        return screen
    }

    private func page(_ lead: Tile?, _ rows: [Contract.Section], _ words: [String: String], _ size: CGSize) -> some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(spacing: 0) {
                // Before iOS 18 the offset is read from the content's own geometry. The reader stands
                // outside the lazy stack: as the lazy stack's first child it is thrown away the moment
                // it scrolls out of sight, and the reading falls back to the key's nought mid scroll.
                if #unavailable(iOS 18.0) {
                    GeometryReader { geo in
                        Color.clear.preference(key: ScrollOffsetKey.self, value: geo.frame(in: .named("homeScroll")).minY)
                    }
                    .frame(height: 0)
                }

                LazyVStack(spacing: 0) {
                    if let lead {
                        Billboard(
                            shell: shell, tile: lead, words: words, page: size, saved: saved, story: story,
                            play: { playTile(shell, lead) },
                            list: {
                                saved.toggle()
                                list(shell, lead.title, saved)
                            },
                            open: { shell.go(titleAddress(lead.title)) },
                            tint: { now in withAnimation(.easeInOut(duration: 0.6)) { tint = now } }
                        )
                        .padding(.bottom, 16)
                        .id("billboard")
                    }

                    ForEach(Array(rows.enumerated()), id: \.element.id) { index, section in
                        SectionRow(
                            pictures: shell.pictures,
                            section: section,
                            words: words,
                            open: { shell.go(titleAddress($0.title)) },
                            play: { playTile(shell, $0) },
                            options: options,
                            more: { await shell.read("/v1/more/" + $0, as: More.self) }
                        )
                        .id(section.id)
                        .onAppear { if index >= rows.count - aheadRows { readMore() } }
                    }

                    Color.clear.frame(height: barRoom)
                }
                .id("top")
            }
            .background(alignment: .top) { glow }
        }
        .coordinateSpace(name: "homeScroll")
    }

    /// The billboard's own colour behind the head of the page, fading down it. It belongs to the
    /// page and leaves with it; above the page it is whole, so a pulled page shows no edge.
    private var glow: some View {
        VStack(spacing: 0) {
            tint.frame(height: 600)
            LinearGradient(
                stops: artGlowStops.map { .init(color: tint.opacity($0.strength), location: $0.at) },
                startPoint: .top, endPoint: .bottom
            )
            .frame(height: glowHigh)
        }
        .offset(y: -600 - topBarHeight - chipRowHeight - 60)
        .allowsHitTesting(false)
        .decoration()
    }

    private func options(_ tile: Tile) {
        around?.show {
            TitleOptions(shell: shell, tile: tile) {
                shell.act(.command(ActionCommand(command: .hide(CommandHide(title: tile.title)))))
                withAnimation(.easeInOut(duration: 0.25)) { seen.drop(tile.title, from: .continue) }
            }
        }
    }

    /// The page moved. `down` is how far it has been pulled up from its own top, nought at rest.
    /// Only the two things the header draws from are written, and only when they turn over, so a
    /// scrolled frame costs no re-reading of this page.
    private func moved(_ down: CGFloat) {
        let solid = down > 24
        if solid != headerSolid { headerSolid = solid }

        let step = down - drift.last
        drift.last = down
        if step > 4, down > 0, !chipsHidden {
            chipsHidden = true
        } else if step < -4 || down <= 0, chipsHidden {
            chipsHidden = false
        }
    }

    /// The next rows of this page, through the cursor the screen carries. Without this the page
    /// stops at the rows the first answer held and the rest of what the server built is unreachable.
    private func readMore() {
        guard !asking,
              let screen = seen.screen,
              let cursor = screen.hasCursor ? screen.cursor : nil,
              !cursor.isEmpty else { return }
        let name = screen.name
        asking = true
        shell.ask("/v1/more/" + cursor) { status, text in
            Task { @MainActor in
                asking = false
                guard (200...299).contains(status),
                      var screen = seen.screen,
                      screen.name == name,
                      screen.cursor == cursor,
                      let more = try? More(serializedBytes: text)
                else { return }
                screen.sections.append(contentsOf: more.sections)
                // An answer with no rows in it ends the page, whatever cursor it carries, so a
                // page that has run out cannot ask again for ever.
                if more.sections.isEmpty || !more.hasCursor { screen.clearCursor() } else { screen.cursor = more.cursor }
                seen.screen = screen
            }
        }
    }

    private func makeChips(onHome: Bool, genre: String?, route: RouteTarget?) -> [Chip] {
        let categories = Chip(word: genre ?? seen.say("nav.categories"), chosen: false, drops: true) {
            around?.show { Categories(shell: shell, seen: seen, chosen: route?.genre) }
        }
        // With no genre to offer there is no menu to open.
        let menu = seen.nav.contains { $0.screen == .genre } ? [categories] : []
        guard onHome else { return menu }
        return chipScreens.compactMap { screen in
            seen.nav.first(where: { $0.screen == screen }).map { item in
                Chip(word: item.label, chosen: false) { shell.go(Address.of(screen.word)) }
            }
        } + menu
    }
}

/// The menu of genres: a dark plate over the darkened page (reference: 260 wide at x 131.5 on a
/// 421.5 phone, rows 56 apart, 20 pt white text). On wider screens it stays under the chip row.
struct Categories: View {
    let shell: Shell
    let seen: Seen
    let chosen: String?
    @Environment(Place.self) private var place: Place?

    var body: some View {
        let locale = Locale(identifier: seen.language.isEmpty ? "en" : seen.language)
        let genres = seen.nav.filter { $0.screen == .genre }.sorted {
            $0.label.compare($1.label, options: [.caseInsensitive, .diacriticInsensitive], locale: locale) == .orderedAscending
        }
        GeometryReader { room in
            let inset = min(max(12, room.size.width - 288), 360)
            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(genres, id: \.id) { item in
                        let on = item.genre == chosen
                        Button {
                            place?.close()
                            if !on { shell.go(Address.genre + item.genre) }
                        } label: {
                            Text(item.label)
                                .brand(19, on ? 700 : 400)
                                .foregroundStyle(.white)
                                .multilineTextAlignment(.leading)
                                .padding(.horizontal, 14)
                                .frame(maxWidth: .infinity, minHeight: 56, alignment: .leading)
                                .background(on ? chosenFill : .clear)
                        }
                        .buttonStyle(Pressed())
                        .saysItsWords(on: on)
                    }
                }
                .padding(.vertical, 6)
            }
            .frame(width: min(260, max(180, room.size.width - 24)))
            .background(Raised.opacity(0.96), in: RoundedRectangle(cornerRadius: Corner.card))
            .clipShape(RoundedRectangle(cornerRadius: Corner.card))
            .padding(.leading, inset)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }
}

/// How far the page has been pulled up, from the scroll view itself. Reading it from the content's
/// own geometry does not work on 26.5, the one version this was tried on: a scrolled page reports
/// the same number it reports at rest, so the chips never left and the header never took its colour.
/// Which version it broke on was not measured, so the older reader is kept for the floor the
/// package still declares rather than on a claim about where the break began.
struct Drifted: ViewModifier {
    let moved: (CGFloat) -> Void

    func body(content: Content) -> some View {
        // tvOS is named as well as iOS because the package declares a tvOS floor too, and `*` there
        // means that floor: without it this file cannot be compiled for tvOS at all.
        if #available(iOS 18.0, tvOS 18.0, *) {
            content.onScrollGeometryChange(for: CGFloat.self) { geometry in
                geometry.contentOffset.y + geometry.contentInsets.top
            } action: { _, now in
                moved(now)
            }
        } else {
            content
        }
    }
}

private struct ScrollOffsetKey: PreferenceKey {
    static var defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = nextValue()
    }
}
