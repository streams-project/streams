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
    @State private var tint: AmbientRgb = .firstTint
    @State private var chipsHidden = false
    @State private var headerAlpha: CGFloat = 0
    @State private var washGone: CGFloat = 0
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
        // The page of one genre goes on being called Films or Series, and its chip names the genre (161103).
        let kind = here == .genre ? pageOfGenre(route?.genre) : [.films, .series].contains(here) ? here : nil
        let title = seen.nav.first(where: { kind != nil && $0.screen == kind })?.label ?? genre
            ?? seen.nav.first(where: { $0.screen == here })?.label ?? words["app.title"] ?? seen.brand

        GeometryReader { proxy in
            let topInset = proxy.safeAreaInsets.top
            let chips = makeChips(onHome: onHome, genre: genre, kind: kind, route: route)
            let chipsHigh = chips.isEmpty ? 0 : grown(chipRowHeight)
            let headerHigh = topBarHeight + chipsHigh

            ZStack(alignment: .top) {
                AmbientWash(rgb: tint, topInset: topInset, gone: washGone)
                    .ignoresSafeArea(edges: .top)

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
                        bell: onHome && seen.active != nil && seen.profiles.first(where: { $0.id == seen.active })?.kids != true ? { shell.go(Address.notifications) } : nil,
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
                .background(Back.opacity(Double(headerAlpha)))
                .animation(.easeInOut(duration: 0.22), value: chipsHidden)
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
        }
        .coordinateSpace(name: "homeScroll")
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
    private func moved(_ down: CGFloat) {
        let nextHeader = ambientHeaderBlack(down)
        if abs(nextHeader - headerAlpha) >= 0.02 || nextHeader == 0 || nextHeader == 1 {
            if nextHeader != headerAlpha { headerAlpha = nextHeader }
        }
        let nextGone = ambientColourGone(down)
        if abs(nextGone - washGone) >= 0.02 || nextGone == 0 || nextGone == 1 {
            if nextGone != washGone { washGone = nextGone }
        }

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

    private func makeChips(onHome: Bool, genre: String?, kind: ScreenName?, route: RouteTarget?) -> [Chip] {
        let categories = Chip(word: genre ?? seen.say("nav.categories"), chosen: false, drops: true) {
            around?.show(dims: false) { Categories(shell: shell, seen: seen, chosen: route?.genre, page: kind, onHome: onHome) }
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

/// Films or Series: which of the two holds this genre page. Nothing for one that holds both.
func pageOfGenre(_ genre: String?) -> ScreenName? {
    switch genre?.prefix(while: { $0 != "." }) {
    case "film", "kids-film": .films
    case "series", "kids-series": .series
    default: nil
    }
}

/// The genres a page offers, by name: Films its own, Series its own, any other page every one. Where a
/// name comes twice, once for films and once for series, each says which it is.
func genresOf(_ nav: [NavItem], page: ScreenName?, language: String) -> [(item: NavItem, name: String)] {
    let held = nav.filter { item in
        guard item.screen == .genre else { return false }
        let own = pageOfGenre(item.genre)
        return page == nil || own == nil || own == page
    }
    let times = Dictionary(grouping: held, by: \.label).mapValues(\.count)
    let locale = Locale(identifier: language.isEmpty ? "en" : language)
    return held.map { item in
        let own = pageOfGenre(item.genre)
        let kind = own.flatMap { own in nav.first { $0.screen == own }?.label }
        return (item, times[item.label] ?? 0 > 1 ? [item.label, kind].compactMap { $0 }.joined(separator: " · ") : item.label)
    }.sorted {
        $0.name.compare($1.name, options: [.caseInsensitive, .diacriticInsensitive], locale: locale) == .orderedAscending
    }
}

/// The list of genres: a plate hung under the status bar, over the chips it was opened from (captures
/// 161107 and 161129, and `05-mobile-app-other-screens.md` for Home).
struct Categories: View {
    let shell: Shell
    let seen: Seen
    let chosen: String?
    let page: ScreenName?
    let onHome: Bool
    @Environment(Place.self) private var place: Place?

    var body: some View {
        let genres = genresOf(seen.nav, page: page, language: seen.language)
        GeometryReader { room in
            let inset = min(onHome ? PhoneTokens.genresEdgeHome : PhoneTokens.genresEdge, max(12, room.size.width - PhoneTokens.genresWidth - 12))
            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(genres, id: \.item.id) { item, name in
                        let on = item.genre == chosen
                        Button {
                            place?.close()
                            if !on { shell.go(Address.genre + item.genre) }
                        } label: {
                            Text(name)
                                .brand(PhoneTokens.genresTextSize, on ? 700 : 400)
                                .foregroundStyle(.white)
                                .multilineTextAlignment(.leading)
                                .padding(.horizontal, PhoneTokens.genresPad)
                                .frame(maxWidth: .infinity, minHeight: PhoneTokens.genresLine, alignment: .leading)
                        }
                        .buttonStyle(Pressed())
                        .saysItsWords(on: on)
                    }
                }
                .padding(.vertical, 6)
            }
            .frame(width: min(PhoneTokens.genresWidth, max(180, room.size.width - 24)))
            .frame(maxHeight: CGFloat(genres.count) * PhoneTokens.genresLine + 12)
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
