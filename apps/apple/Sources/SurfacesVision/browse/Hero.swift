import Contract
import Ports
import SurfacesShared
import SwiftUI

/// How dark the ground is from the side words start on to where their longest line ends, and how it
/// clears after that. Quiet words over a white picture need 0.68 of it to be read, so it is never
/// under that while there is still a word.
func underWords(to end: CGFloat, clear: Double = 0) -> [Gradient.Stop] {
    let last = min(max(end, 0.1), 0.98)
    return [
        .init(color: Back.opacity(0.92), location: 0),
        .init(color: Back.opacity(0.70), location: last),
        .init(color: Back.opacity(clear), location: min(last + 0.26, 1)),
    ]
}

/// The shade under a page's words, from the side they stand on, from the top, and fading into
/// the page ground at the foot.
struct SideShade: SwiftUI.View {
    /// True in a narrow window, where the words run the whole width and need the shade under all of them.
    var across = false
    /// True when the picture bleeds to the top of the window and fades seamlessly into `Back`.
    var bleed = false
    /// Where the longest line of the words ends, as a share of the width.
    var words: CGFloat = 0.5

    var body: some SwiftUI.View {
        ZStack {
            if bleed {
                // Under the face, the bell and the mark, which stand at one height in every window.
                VStack(spacing: 0) {
                    LinearGradient(
                        stops: [
                            .init(color: Back.opacity(0.66), location: 0),
                            .init(color: Back.opacity(0.52), location: 0.5),
                            .init(color: Back.opacity(0), location: 1),
                        ],
                        startPoint: .top, endPoint: .bottom
                    )
                    .frame(height: 132)
                    Spacer(minLength: 0)
                }
            }
            LinearGradient(
                stops: bleed
                    ? [.init(color: Back.opacity(0.84), location: 0), .init(color: Back.opacity(0.52), location: 0.28), .init(color: Back.opacity(0), location: 0.50)]
                    : [.init(color: Back.opacity(0.88), location: 0), .init(color: Back.opacity(0), location: 0.64)],
                startPoint: .leading, endPoint: .trailing
            )
            // A gradient's leading point is always the left one, so the drawing is turned instead.
            .flipsForRightToLeftLayoutDirection(true)
            if bleed, !across {
                // The small words are in the lower half; above them the large lettering needs less,
                // and the picture keeps its light.
                LinearGradient(stops: underWords(to: words), startPoint: .leading, endPoint: .trailing)
                    .flipsForRightToLeftLayoutDirection(true)
                    .mask(LinearGradient(
                        stops: [.init(color: .clear, location: 0.34), .init(color: .black, location: 0.56)],
                        startPoint: .top, endPoint: .bottom
                    ))
            }
            LinearGradient(
                stops: bleed
                    ? [
                        .init(color: Back.opacity(0), location: across ? 0.22 : 0.66), .init(color: Back.opacity(across ? 0.72 : 0), location: across ? 0.54 : 0.66),
                        .init(color: Back.opacity(0.78), location: 0.88), .init(color: Back, location: 1),
                    ]
                    : across
                        ? [.init(color: Back.opacity(0), location: 0), .init(color: Back.opacity(0.8), location: 0.6), .init(color: Back.opacity(0.9), location: 1)]
                        : [.init(color: Back.opacity(0), location: 0.55), .init(color: Back.opacity(0.6), location: 1)],
                startPoint: .top, endPoint: .bottom
            )
        }
        .decoration()
    }
}

/// The hero's picture and the shade over it, with nothing written on them yet.
struct HeroGround: SwiftUI.View {
    let pictures: Pictures
    let images: [Contract.Image]
    let page: Page
    @Environment(\.displayScale) private var scale

    var body: some SwiftUI.View {
        let box = page.hero
        ZStack {
            Plate
            Art(pictures, wide(images, pixels: pictureWidth(box.width, scale)), box: box, hold: 0)
            SideShade(across: page.narrow, bleed: true, words: (page.edge + page.heroStory) / max(page.width, 1))
        }
    }
}

/// The title a page opens on: full-bleed across the top of the window, fading into `Back` at the
/// foot, with its lettering, facts, story and two buttons at lower leading.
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
        let words = page.heroStory
        ZStack(alignment: .bottomLeading) {
            HeroGround(pictures: shell.pictures, images: tile.images, page: page)
            VStack(alignment: .leading, spacing: page.of(14)) {
                Lettering(
                    pictures: shell.pictures, images: tile.images + (detail?.images ?? []), name: tile.name,
                    box: CGSize(width: min(page.of(580), words), height: page.of(page.narrow ? 128 : 172)), size: page.of(72)
                )
                .accessibilityAddTraits(.isHeader)
                // The room is kept while the facts and the story are read, so nothing moves.
                Facts(detail, seen.words, page: page)
                Text(detail?.overview ?? "")
                    .brand(page.of(28))
                    .lines(page.of(28), page.of(37))
                    .foregroundStyle(InkSoft)
                    .lineLimit(page.narrow ? 3 : 4, reservesSpace: detail == nil)
                    .frame(maxWidth: words, alignment: .leading)
                HStack(spacing: 16) {
                    Pill(word: seen.say("common.play"), icon: "icon_play", first: true, compact: !page.narrow, page: page) {
                        shell.go(tile.isSeries ? titleAddress(tile.title) : watchAddress(tile.title))
                    }
                    Pill(word: seen.say("common.more_info"), icon: "icon_info", compact: !page.narrow, page: page) {
                        shell.go(titleAddress(tile.title))
                    }
                }
                .padding(.top, page.of(6))
            }
            .padding(.horizontal, page.edge)
            .padding(.top, 16 + Reach.target + 16)
            .padding(.bottom, page.of(32))
        }
        .frame(width: box.width)
        .frame(minHeight: box.height)
        .clipped()
        .overlay(alignment: .bottomTrailing) {
            if !page.narrow {
                TileBadges(tile, seen.words)
                    .padding(.horizontal, page.edge)
                    .padding(.bottom, page.of(32))
            }
        }
        .task(id: tile.title) { read = await detailOf(shell, store, tile.title) }
    }
}
