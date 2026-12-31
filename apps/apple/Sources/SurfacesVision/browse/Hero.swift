import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The shade under a page's words, from the side they stand on and from the foot.
struct SideShade: SwiftUI.View {
    /// True in a narrow window, where the words run the whole width and need the shade under all of them.
    var across = false

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                stops: [.init(color: Back.opacity(0.85), location: 0), .init(color: Back.opacity(0), location: 0.62)],
                startPoint: .leading, endPoint: .trailing
            )
            // A gradient's leading point is always the left one, so the drawing is turned instead.
            .flipsForRightToLeftLayoutDirection(true)
            LinearGradient(
                stops: across
                    ? [.init(color: Back.opacity(0), location: 0), .init(color: Back.opacity(0.8), location: 0.6), .init(color: Back.opacity(0.9), location: 1)]
                    : [.init(color: Back.opacity(0), location: 0.55), .init(color: Back.opacity(0.6), location: 1)],
                startPoint: .top, endPoint: .bottom
            )
        }
        .decoration()
    }
}

/// The title a page opens on: the television's card, with its lettering, facts, story and two
/// buttons, over the clean picture.
struct Hero: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let store: DetailStore
    let tile: Tile
    let page: Page
    @State private var read: TitleDetail?

    var body: some SwiftUI.View {
        let box = page.hero
        let detail = read?.title == tile.title ? read : store.kept[tile.title]
        let words = page.narrow ? box.width - 2 * page.of(30) : min(page.of(860), box.width * 0.62)
        let shape = shapeOf(Round.panel)
        ZStack(alignment: .bottomLeading) {
            Plate
            Art(shell.pictures, images: tile.images, box: box)
            SideShade(across: page.narrow)
            VStack(alignment: .leading, spacing: page.of(16)) {
                Lettering(
                    pictures: shell.pictures, images: tile.images + (detail?.images ?? []), name: tile.name,
                    box: CGSize(width: min(page.of(600), words), height: page.of(page.narrow ? 150 : 200)), size: page.of(76)
                )
                .accessibilityAddTraits(.isHeader)
                // The room is kept while the facts and the story are read, so nothing moves.
                Facts(detail, seen.words, page: page)
                Text(detail?.overview ?? "")
                    .brand(page.of(28))
                    .lines(page.of(28), page.of(37))
                    .foregroundStyle(InkSoft)
                    .lineLimit(3, reservesSpace: detail == nil)
                    .frame(maxWidth: words, alignment: .leading)
                HStack(spacing: 16) {
                    Pill(word: seen.say("common.play"), icon: "icon_play", first: true, page: page) {
                        shell.go(tile.isSeries ? titleAddress(tile.title) : watchAddress(tile.title))
                    }
                    Pill(word: seen.say("common.more_info"), icon: "icon_info", page: page) {
                        shell.go(titleAddress(tile.title))
                    }
                }
                .padding(.top, page.of(8))
            }
            .padding(page.of(34))
        }
        .frame(width: box.width)
        .frame(minHeight: box.height)
        .overlay(alignment: .bottomTrailing) {
            if !page.narrow { TileBadges(tile, seen.words).padding(page.of(34)) }
        }
        .clipShape(shape)
        .overlay(shape.strokeBorder(Rim, lineWidth: 1).decoration())
        .padding(.horizontal, page.edge)
        .task(id: tile.title) { read = await detailOf(shell, store, tile.title) }
    }
}
