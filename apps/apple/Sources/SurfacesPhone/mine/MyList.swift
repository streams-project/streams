import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Everything the viewer saved, one title a line, with a way to play each and a way to take titles
/// out (reference: pictures 140 x 79 at a pitch of 87.5, names from 159, a ringed triangle at the
/// end; taking out turns the bar to the brand's colour and the triangles to bins).
struct MyList: View {
    let shell: Shell
    let seen: Seen

    @State private var editing = false
    @State private var kinds: Set<TitleKind> = []

    var body: some View {
        let words = seen.words
        TitleLines(
            shell: shell, seen: seen, page: .myList, title: words["row.my_list"] ?? "",
            shows: { kinds.isEmpty || kinds.contains($0.title.kind) },
            editing: editing,
            remove: { tile in
                list(shell, tile.title, false)
                withAnimation(.easeInOut(duration: 0.25)) { seen.drop(tile.title, from: .grid) }
            },
            end: { any in
                if any || editing {
                    Button { withAnimation(.easeOut(duration: 0.2)) { editing.toggle() } } label: {
                        Group {
                            if editing { Text(words["common.done"] ?? "").brand(17, 700).foregroundStyle(.white) } else { Icon("icon_pencil", 24) }
                        }
                        .padding(.horizontal, 10)
                        .frame(minWidth: 48, minHeight: 48)
                    }
                    .buttonStyle(Pressed())
                    .modifier(EditSays(word: words["profiles.edit"] ?? "", drawn: editing))
                }
            },
            head: {
                HStack(spacing: 6) {
                    pill(words["nav.series"], .tv)
                    pill(words["nav.films"], .movie)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
            },
            empty: {
                Problem(title: words["row.my_list"] ?? "", help: words["mine.empty"] ?? "", action: words["nav.home"] ?? "", art: .chest) {
                    shell.go(Address.home)
                }
            }
        )
    }

    private func pill(_ word: String?, _ kind: TitleKind) -> some View {
        let on = kinds.contains(kind)
        let high = grown(32)
        let radius = min(Corner.button, high / 2)
        return Button {
            withAnimation(.easeOut(duration: 0.2)) { if on { kinds.remove(kind) } else { kinds.insert(kind) } }
        } label: {
            Text(word ?? "")
                .brand(15, 700)
                .foregroundStyle(on ? Back : quietInk)
                .padding(.horizontal, 12)
                .frame(height: high)
                .background(on ? .white : .clear, in: RoundedRectangle(cornerRadius: radius))
                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(.white.opacity(on ? 0 : 0.4), lineWidth: 1))
                .frame(minHeight: 44)
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: on)
    }
}

private struct EditSays: ViewModifier {
    let word: String
    let drawn: Bool

    @ViewBuilder
    func body(content: Content) -> some View {
        if drawn { content.saysItsWords() } else { content.says(word) }
    }
}

/// What the viewer has watched, in the same lines, under the settings.
struct Viewed: View {
    let shell: Shell
    let seen: Seen

    var body: some View {
        TitleLines(
            shell: shell, seen: seen, page: .activity, title: seen.say("settings.history"),
            shows: { _ in true }, editing: false,
            remove: { _ in },
            end: { _ in EmptyView() },
            head: { EmptyView() },
            empty: { Problem(title: seen.say("settings.history"), help: seen.say("mine.empty"), art: .clock) }
        )
    }
}

/// A page of titles as lines, reading on as its end comes near.
private struct TitleLines<End: View, Head: View, Empty: View>: View {
    let shell: Shell
    let seen: Seen
    let page: ScreenName
    let title: String
    let shows: (Tile) -> Bool
    let editing: Bool
    let remove: (Tile) -> Void
    @ViewBuilder let end: (Bool) -> End
    @ViewBuilder let head: () -> Head
    @ViewBuilder let empty: () -> Empty

    @Environment(Place.self) private var place: Place?
    @State private var gained: [Tile] = []
    @State private var next: String? = nil
    @State private var asking = false

    var body: some View {
        let words = seen.words
        let screen = seen.screen?.name == page ? seen.screen : nil
        let row = screen?.sections.first { $0.kind == .grid || $0.kind == .row }
        let all = (row?.tiles ?? []) + gained
        let tiles = all.filter(shows)

        VStack(spacing: 0) {
            PlainBar(title: title, backSays: words["common.back"] ?? "", back: { shell.back() }) { end(!all.isEmpty) }
                .background { (editing ? Accent : Color.clear).ignoresSafeArea(edges: .top) }

            if screen == nil {
                if place?.refused(seen) ?? seen.offline {
                    Problem(
                        title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                        help: seen.offline ? words["problem.offline.help"] ?? "" : "",
                        action: words["problem.retry"] ?? ""
                    ) { shell.swap(Address.of(page.word)) }
                } else {
                    WaitingLines(says: words["say.loading"] ?? "")
                }
            } else if all.isEmpty {
                empty()
            } else {
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 8.5) {
                        head()
                        ForEach(Array(tiles.enumerated()), id: \.element.title.rawValue) { index, tile in
                            TitleLine(shell: shell, tile: tile, words: words, editing: editing, remove: {
                                gained.removeAll { $0.title == tile.title }
                                remove(tile)
                            })
                            .onAppear { if index >= tiles.count - 6 { readMore(row) } }
                        }
                    }
                    .padding(.bottom, 32)
                    .frame(maxWidth: 720)
                    .frame(maxWidth: .infinity)
                }
                // Lines a filter took away may have been all there was on the page.
                .onChange(of: tiles.count) { _, now in if now < 8 { readMore(row) } }
            }
        }
    }

    private func readMore(_ row: Contract.Section?) {
        guard !asking, let cursor = next ?? (row?.hasCursor == true ? row?.cursor : nil), !cursor.isEmpty else { return }
        asking = true
        Task {
            let part = await shell.read("/v1/more/" + cursor, as: More.self)
            asking = false
            gained += part?.tiles ?? []
            next = (part?.tiles.isEmpty ?? true) || part?.hasCursor != true ? "" : part?.cursor
        }
    }
}

/// One title on a line: its wide picture and name open it, the ringed triangle plays it.
struct TitleLine: View {
    let shell: Shell
    let tile: Tile
    let words: [String: String]
    var editing = false
    var remove: () -> Void = {}
    var opened: () -> Void = {}

    var body: some View {
        HStack(spacing: 0) {
            Button {
                opened()
                shell.go(titleAddress(tile.title))
            } label: {
                HStack(spacing: PhoneTokens.searchThumbGap) {
                    Art(shell.pictures, wide(tile.images) ?? tall(tile.images), box: CGSize(width: PhoneTokens.searchThumbWidth, height: PhoneTokens.searchRowHeight))
                        .frame(width: PhoneTokens.searchThumbWidth, height: PhoneTokens.searchRowHeight)
                        .background(Plate)
                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                        .overlay(alignment: .topLeading) {
                            if tile.badges.contains(where: { $0.hasRank }) { TopTen(words: words["badge.top_10"] ?? "") }
                        }
                    Text(tile.name)
                        .brand(PhoneTokens.searchTitleSize, 600)
                        .foregroundStyle(.white)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(Pressed())
            .says(tile.name)

            if editing {
                Button(action: remove) { Bin().frame(width: PhoneTokens.searchPlayBox, height: PhoneTokens.searchPlayBox) }
                    .buttonStyle(Pressed())
                    .says(sayBoth(words["say.delete"], tile.name))
            } else {
                Button { playTile(shell, tile) } label: {
                    PlayDisc(size: PhoneTokens.searchPlayRing, iconSize: PhoneTokens.searchPlayIcon)
                        .frame(width: PhoneTokens.searchPlayBox, height: PhoneTokens.searchPlayBox)
                }
                .buttonStyle(Pressed())
                .says(sayBoth(words["common.play"], tile.name))
            }
        }
        .padding(.horizontal, PhoneTokens.rowEdge)
        .frame(height: PhoneTokens.searchRowHeight)
    }
}

/// A bin, for taking a title off a list.
struct Bin: View {
    var ink: Color = .white
    var size: CGFloat = 20

    var body: some View {
        Canvas { context, room in
            let s = room.width / 20
            var path = Path()
            path.move(to: CGPoint(x: 2.5 * s, y: 5 * s))
            path.addLine(to: CGPoint(x: 17.5 * s, y: 5 * s))
            path.move(to: CGPoint(x: 7 * s, y: 5 * s))
            path.addLine(to: CGPoint(x: 7.6 * s, y: 2.2 * s))
            path.addLine(to: CGPoint(x: 12.4 * s, y: 2.2 * s))
            path.addLine(to: CGPoint(x: 13 * s, y: 5 * s))
            path.move(to: CGPoint(x: 4.2 * s, y: 5 * s))
            path.addLine(to: CGPoint(x: 5.2 * s, y: 18 * s))
            path.addLine(to: CGPoint(x: 14.8 * s, y: 18 * s))
            path.addLine(to: CGPoint(x: 15.8 * s, y: 5 * s))
            path.move(to: CGPoint(x: 8.3 * s, y: 8.5 * s))
            path.addLine(to: CGPoint(x: 8.5 * s, y: 14.5 * s))
            path.move(to: CGPoint(x: 11.7 * s, y: 8.5 * s))
            path.addLine(to: CGPoint(x: 11.5 * s, y: 14.5 * s))
            context.stroke(path, with: .color(ink), style: StrokeStyle(lineWidth: 1.6 * s, lineCap: .round, lineJoin: .round))
        }
        .frame(width: size, height: size)
        .decoration()
    }
}

/// The lines before their titles arrive.
struct WaitingLines: View {
    let says: String

    var body: some View {
        GeometryReader { page in
            VStack(alignment: .leading, spacing: 8.5) {
                ForEach(0..<Int((page.size.height / 87).rounded(.up)), id: \.self) { _ in
                    HStack(spacing: 9) {
                        RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: 140, height: 79)
                        RoundedRectangle(cornerRadius: Corner.card).fill(Plate).frame(width: 130, height: 16)
                    }
                }
            }
            .padding(.leading, 12)
            .padding(.top, 10)
            .frame(width: page.size.width, height: page.size.height, alignment: .topLeading)
            .clipped()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(says)
    }
}
