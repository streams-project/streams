import Contract
import Ports
import SurfacesShared
import SwiftUI

/// One line of New & Popular: the name of a section, or a card.
struct NewLine: Identifiable {
    let id: String
    let section: Contract.Section
    /// The title of a card, and where it stands in its section. A line without one is a name.
    var tile: Tile? = nil
    var at = 0

    /// Its place in a chart: the server's, or where it stands. Nothing outside a chart.
    var place: Int? {
        guard section.kind == .ranked, let tile else { return nil }
        return tile.badges.first(where: { $0.hasRank }).map { Int($0.rank) } ?? at + 1
    }
}

/// The page as one list, every section after the one before. The first has no name: its pill is lit
/// straight above it.
func newLines(_ sections: [Contract.Section]) -> [NewLine] {
    sections.enumerated().flatMap { index, section -> [NewLine] in
        var held: Set<TitleKey> = []
        let cards = section.tiles.filter { held.insert($0.title).inserted }.enumerated().map { at, tile in
            NewLine(id: "\(section.id)|\(tile.title.path)", section: section, tile: tile, at: at)
        }
        return index == 0 ? cards : [NewLine(id: section.id, section: section)] + cards
    }
}

/// Whose pill is lit: the section the topmost line in view belongs to. At the end of the list it is
/// the last one, which may be too short ever to reach the top.
func litSection(_ lines: [NewLine], top: String?, atEnd: Bool) -> String? {
    (atEnd ? lines.last : lines.first { $0.id == top } ?? lines.first)?.section.id
}

/// New & Popular: a line of pills, one for each of the page's sections, over one long list of wide
/// cards. A tapped pill goes to its section, and the pill of the section in view is lit
/// (reference: pills 36 high, 8.5 apart; cards the page wide less 12 a side).
struct NewPage: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @State private var held: Screen? = nil
    /// The line at the top of the list, kept by the list itself. A line that only comes into being
    /// below the fold says nothing about where the viewer is.
    @State private var top: String?
    @State private var atEnd = false
    /// A tapped pill stays lit until the viewer moves the list by hand: what passes by on the way to
    /// its section lights nothing.
    @State private var tapped: String?

    var body: some View {
        let words = seen.words
        let screen = seen.screen?.name == .new ? seen.screen : held
        let sections = (screen?.sections ?? []).filter { rowKinds.contains($0.kind) && !$0.tiles.isEmpty }
        let name = seen.nav.first(where: { $0.screen == .new })?.label ?? words["nav.new"] ?? ""

        VStack(spacing: 0) {
            PlainBar(title: name, backSays: words["common.back"] ?? "") { shell.back() }
            if screen == nil {
                if place?.refused(seen) ?? seen.offline {
                    Problem(
                        title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                        help: seen.offline ? words["problem.offline.help"] ?? "" : "",
                        action: words["problem.retry"] ?? ""
                    ) { shell.swap(Address.new) }
                } else {
                    WaitingCards(says: words["say.loading"] ?? "")
                }
            } else if sections.isEmpty {
                Problem(title: words["notice.off.titles"] ?? "", action: words["problem.retry"] ?? "", art: .calendar) { shell.swap(Address.new) }
            } else {
                let lines = newLines(sections)
                pills(sections, lines, lit: tapped ?? litSection(lines, top: top, atEnd: atEnd))
                cards(lines, words)
                    .onChange(of: place?.topAsked) { _, _ in go(to: nil, lines.first) }
            }
        }
        .onAppear { if seen.screen?.name == .new { held = seen.screen } }
        .onChange(of: seen.screen) { _, now in if now?.name == .new { held = now } }
    }

    private func go(to section: String?, _ line: NewLine?) {
        tapped = section
        withAnimation(.easeInOut(duration: 0.35)) { top = line?.id }
    }

    private func pills(_ sections: [Contract.Section], _ lines: [NewLine], lit: String?) -> some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8.5) {
                    ForEach(sections, id: \.id) { section in
                        let on = section.id == lit
                        let high = grown(36)
                        let radius = min(Corner.button, high / 2)
                        Button { go(to: section.id, lines.first { $0.section.id == section.id }) } label: {
                            HStack(spacing: 6) {
                                ShelfArt(art(section), size: 21)
                                Text(section.title).brand(15, 700).foregroundStyle(on ? Back : .white).lineLimit(1)
                            }
                            .padding(.horizontal, 12)
                            .frame(height: high)
                            .background(on ? .white : .clear, in: RoundedRectangle(cornerRadius: radius))
                            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(.white.opacity(on ? 0 : 0.4), lineWidth: 1))
                            .frame(minHeight: 44)
                        }
                        .buttonStyle(Pressed())
                        .saysItsWords(on: on)
                        .id(section.id)
                    }
                }
                .padding(.horizontal, 12)
            }
            .frame(height: grown(52))
            .onChange(of: lit) { _, now in
                withAnimation(.easeInOut(duration: 0.25)) { reader.scrollTo(now, anchor: .center) }
            }
        }
    }

    /// A chart has a flame, titles still to come a calendar, the rest a spark. Read from what the
    /// section is, never from its words.
    private func art(_ section: Contract.Section) -> ShelfArt.Subject {
        section.kind == .ranked ? .flame : section.id.contains("coming") || section.id.contains("wait") ? .calendar : .spark
    }

    private func cards(_ lines: [NewLine], _ words: [String: String]) -> some View {
        ScrollView(.vertical, showsIndicators: false) {
            LazyVStack(alignment: .leading, spacing: 17) {
                ForEach(lines) { line in
                    if let tile = line.tile {
                        NewCard(shell: shell, tile: tile, words: words, language: seen.language, place: line.place)
                    } else {
                        Text(line.section.title)
                            .brand(22, 700)
                            .foregroundStyle(.white)
                            .accessibilityAddTraits(.isHeader)
                            .padding(.horizontal, 12)
                            .padding(.top, 6)
                    }
                }
            }
            .scrollTargetLayout()
            .onGeometryChange(for: Bool.self) { list in
                let whole = list.frame(in: .scrollView)
                return whole.minY < 0 && whole.maxY + barRoom <= (list.bounds(of: .scrollView)?.height ?? 0) + 1
            } action: { atEnd = $0 }
            .padding(.top, 8)
            .padding(.bottom, barRoom)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .scrollPosition(id: $top, anchor: .top)
        .modifier(MovedByHand { tapped = nil })
    }
}

/// Runs when the viewer takes hold of a list, and not when the page moves it.
private struct MovedByHand: ViewModifier {
    let then: () -> Void

    func body(content: Content) -> some View {
        if #available(iOS 18.0, tvOS 18.0, *) {
            content.onScrollPhaseChange { _, now in if now == .interacting { then() } }
        } else {
            content.simultaneousGesture(DragGesture(minimumDistance: 8).onChanged { _ in then() })
        }
    }
}

/// One title of the page: its wide picture with its age, its name, the day it comes or its place
/// today, what it is about, and what can be done now. What can be done waits for the title's details,
/// its room kept: until they are here nobody knows whether it can be played yet.
private struct NewCard: View {
    let shell: Shell
    let tile: Tile
    let words: [String: String]
    let language: String
    let place: Int?

    @State private var detail: TitleDetail? = nil
    @State private var saved = false
    @State private var reminded = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Corner.panel)
        let coming = detail?.hasAvailableFrom == true ? detail?.availableFrom : nil
        VStack(alignment: .leading, spacing: 0) {
            Color.clear
                .aspectRatio(16 / 9, contentMode: .fit)
                .overlay {
                    GeometryReader { art in
                        Art(shell.pictures, wide(tile.images) ?? tall(tile.images), box: art.size)
                    }
                }
                .background(Plate)
                .clipped()
                .overlay(alignment: .topTrailing) {
                    if let detail, detail.hasAge { AgeTicket(detail.age, size: 10.6).padding(8) }
                }

            VStack(alignment: .leading, spacing: 8) {
                if let logo = logo(tile.images) {
                    TitleWordmark(shell.pictures, logoURL: logo, title: tile.name, box: CGSize(width: 200, height: 58), fontSize: 24, stand: .leading)
                        .multilineTextAlignment(.leading)
                } else {
                    Text(tile.name).brand(24, 800).foregroundStyle(.white).lineLimit(2)
                }
                if let line { Text(line).brand(18, 700).foregroundStyle(.white).fixedSize(horizontal: false, vertical: true) }
                if let detail, !detail.overview.isEmpty {
                    Text(detail.overview).brand(16, 400).foregroundStyle(quietInk).lineSpacing(4).lineLimit(3).multilineTextAlignment(.leading)
                }
                HStack(spacing: 10) {
                    if let coming {
                        act(reminded ? "icon_check" : "icon_bell", words[reminded ? "remind.set" : "remind.me"], light: !reminded) {
                            reminded.toggle()
                            remind(shell, tile.title, tile.name, coming, reminded)
                        }
                    } else if detail != nil {
                        act("icon_play", words["common.play"], light: true) { playTile(shell, tile) }
                        act(saved ? "icon_check" : "icon_plus", words[saved ? "list.added" : "list.add"], light: false) {
                            saved.toggle()
                            list(shell, tile.title, saved)
                        }
                    }
                }
                .frame(minHeight: grown(48))
                .padding(.top, 6)
            }
            .padding(12)
            .padding(.bottom, 4)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Back)
        .clipShape(shape)
        .overlay(shape.strokeBorder(.white.opacity(0.28), lineWidth: 1))
        .contentShape(shape)
        .onTapGesture { shell.go(titleAddress(tile.title)) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(tile.name)
        .accessibilityAction { shell.go(titleAddress(tile.title)) }
        .padding(.horizontal, 12)
        .task {
            guard detail == nil, let read = await shell.read("/v1/titles/\(tile.title.path)", as: TitleDetail.self) else { return }
            saved = read.inList
            reminded = read.reminderSet
            withAnimation(.easeOut(duration: 0.2)) { detail = read }
        }
    }

    private var line: String? {
        if let detail, detail.hasAvailableFrom {
            let day = dayWords(detail.availableFrom, language, "dMMMM")
            guard !day.isEmpty else { return nil }
            return (words[tile.isSeries && detail.seasons.count > 1 ? "gate.seasons_coming" : "gate.coming"] ?? "").fill("date", day)
        }
        return place.map { (words[tile.isSeries ? "gate.ranked.series" : "gate.ranked.films"] ?? "").fill("rank", $0) }
    }

    private func act(_ icon: String, _ word: String?, light: Bool, _ go: @escaping () -> Void) -> some View {
        let high = grown(48)
        return Button(action: go) {
            HStack(spacing: 8) {
                Icon(icon, 22, tint: light ? Back : .white)
                Text(word ?? "").brand(16, 700).foregroundStyle(light ? Back : .white).lineLimit(1)
            }
            .padding(.horizontal, 17)
            .frame(minHeight: high)
            .background(light ? .white : .white.opacity(0.16), in: RoundedRectangle(cornerRadius: min(Corner.button, high / 2)))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}

/// The cards before the page arrives.
private struct WaitingCards: View {
    let says: String

    var body: some View {
        GeometryReader { page in
            let wide = min(page.size.width, 640) - 24
            VStack(alignment: .leading, spacing: 17) {
                HStack(spacing: 8.5) {
                    ForEach(0..<3, id: \.self) { _ in RoundedRectangle(cornerRadius: min(Corner.button, 18)).fill(Plate).frame(width: 140, height: 36) }
                }
                .padding(.vertical, 4)
                ForEach(0..<3, id: \.self) { _ in
                    RoundedRectangle(cornerRadius: Corner.panel).fill(Plate).frame(width: wide, height: wide * 9 / 16 + 190)
                }
            }
            .frame(width: wide, alignment: .leading)
            .frame(width: page.size.width, height: page.size.height, alignment: .top)
            .clipped()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(says)
    }
}
