import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The viewer's own page: their face and name at the head, which opens the profile sheet, then
/// what they are watching, what they liked and what they saved. A shelf with nothing on it says
/// what will stand there.
struct Mine: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @State private var held: Screen? = nil
    @State private var scrolled = false

    /// The shelves the page always has a place for, in the reference's order.
    private let shelves: [(id: String, title: String, art: ShelfArt.Subject)] = [
        ("continue", "row.continue_watching", .clock),
        ("liked", "row.liked", .thumb),
        ("my-list", "row.my_list", .chest),
    ]

    var body: some View {
        let words = seen.words
        let screen = seen.screen?.name == .mine ? seen.screen : held

        GeometryReader { page in
            VStack(spacing: 0) {
                head
                if let screen {
                    ScrollViewReader { reader in
                        ScrollView(.vertical, showsIndicators: false) {
                            VStack(spacing: 0) {
                                Color.clear.frame(height: 10).id("top")
                                if shell.downloads != nil { SavedCard(count: seen.saved.count, words: words) { place?.openSaved() } }
                                shelf(screen.sections, words)
                                Color.clear.frame(height: barRoom)
                            }
                        }
                        .modifier(Drifted { down in
                            if (down > 4) != scrolled { scrolled = down > 4 }
                        })
                        .onChange(of: place?.topAsked) { _, _ in
                            withAnimation(.easeInOut(duration: 0.35)) { reader.scrollTo("top", anchor: .top) }
                        }
                    }
                } else if place?.refused(seen) ?? seen.offline {
                    Problem(
                        title: words[seen.offline ? "problem.offline" : "problem-failed"] ?? "",
                        help: seen.offline ? words["problem.offline.help"] ?? "" : "",
                        action: words["problem.retry"] ?? ""
                    ) { shell.swap(Address.mine) }
                } else {
                    WaitingRows(says: words["say.loading"] ?? "").padding(.top, 10)
                }
            }
            .environment(\.tileBox, tileBox(page.size.width))
        }
        .onAppear { if seen.screen?.name == .mine { held = seen.screen } }
        .onChange(of: seen.screen) { _, now in if now?.name == .mine { held = now } }
    }

    private var head: some View {
        let person = seen.profiles.first(where: { $0.id == seen.active })
        return HStack(spacing: 0) {
            Button { place?.show { ProfileSheet(shell: shell, seen: seen) } } label: {
                HStack(spacing: 8) {
                    if let person {
                        ProfileAvatar(pictures: shell.pictures, profile: person, server: seen.server, size: 32, cornerRadius: Corner.card)
                    }
                    Text(person?.name ?? seen.say("nav.mine")).brand(capped(24), 700).foregroundStyle(.white).lineLimit(1)
                    Icon("icon_caret_down", 18, tint: .white).padding(.leading, -3)
                }
                .frame(height: 44)
            }
            .buttonStyle(Pressed())
            .says(sayBoth(person?.name, seen.words["profile.settings"]))
            .padding(.leading, 12)
            Spacer(minLength: 8)
            if seen.active != nil {
                if shell.downloads != nil {
                    HeaderAction(icon: "icon_download", count: seen.saved.count, says: seen.words["downloads.title"] ?? "") { place?.openSaved() }
                }
                Bell(shell: shell, seen: seen).padding(.trailing, 4)
            }
        }
        .frame(height: topBarHeight)
        .overlay(alignment: .bottom) { hairline.frame(height: 1).opacity(scrolled ? 1 : 0) }
    }

    @ViewBuilder
    private func shelf(_ sections: [Contract.Section], _ words: [String: String]) -> some View {
        let known = Set(shelves.map(\.id))
        ForEach(shelves, id: \.id) { shelf in
            if let row = sections.first(where: { $0.id == shelf.id && !$0.tiles.isEmpty }) {
                section(row, words)
            } else {
                EmptyShelf(
                    art: shelf.art,
                    title: words[shelf.title] ?? "",
                    help: shelf.id == "my-list" ? words["mine.empty"] ?? "" : "",
                    action: shelf.id == "my-list" ? words["nav.home"] ?? "" : ""
                ) { shell.go(Address.home) }
            }
        }
        ForEach(sections.filter { !known.contains($0.id) && rowKinds.contains($0.kind) }, id: \.id) { section($0, words) }
    }

    private func section(_ row: Contract.Section, _ words: [String: String]) -> some View {
        SectionRow(
            pictures: shell.pictures,
            section: row,
            words: words,
            open: { shell.go(titleAddress($0.title)) },
            play: { playTile(shell, $0) },
            options: { tile in
                place?.show {
                    TitleOptions(shell: shell, tile: tile) {
                        shell.act(.command(ActionCommand(command: .hide(CommandHide(title: tile.title)))))
                        withAnimation(.easeInOut(duration: 0.25)) { seen.drop(tile.title, from: .continue) }
                    }
                }
            },
            seeAll: row.id == "my-list" ? { shell.go(Address.my_list) } : nil,
            shareFrom: row.id == "liked" ? seen.server : nil,
            more: { await shell.read("/v1/more/" + $0, as: More.self) }
        )
    }
}

/// The way to what this phone keeps, at the head of the viewer's own page (reference: 397.3 wide,
/// 114 high, 12.1 from the edge).
struct SavedCard: View {
    let count: Int
    let words: [String: String]
    let go: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Corner.card)
        Button(action: go) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 12) {
                    Icon("icon_download", 22, tint: .white)
                    Text(words["downloads.title"] ?? "").brand(17, 700).foregroundStyle(.white).lineLimit(1)
                    Spacer(minLength: 0)
                    if count > 0 {
                        Text(number(count)).brand(12, 700).foregroundStyle(.white).padding(.horizontal, 8).padding(.vertical, 2).background(Accent, in: Capsule())
                    }
                    Onward()
                }
                Text(words["downloads.help"] ?? "").brand(14, 400).foregroundStyle(Muted).lineLimit(2).multilineTextAlignment(.leading).padding(.leading, 34)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 14)
            .frame(maxWidth: 760)
            .background(Plate, in: shape)
            .overlay(shape.stroke(Color.white.opacity(0.14), lineWidth: 1))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
        .padding(.horizontal, 12)
        .padding(.bottom, 14)
    }
}

/// The bell with the count of notices not read yet, as every main page's bar shows it.
struct Bell: View {
    let shell: Shell
    let seen: Seen

    var body: some View {
        BellButton(unread: seen.unreadNotifications, words: seen.words) { shell.go(Address.notifications) }
    }
}
