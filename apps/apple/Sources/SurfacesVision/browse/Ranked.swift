import Contract
import CoreText
import Ports
import SurfacesShared
import SwiftUI

func rankOf(_ tile: Tile) -> Int? {
    tile.badges.first { $0.kind == .ranked && $0.hasRank && $0.rank > 0 }.map { Int($0.rank) }
}

/// The digits drawn beside a poster: 1 to 10 in the same shapes in every language, by the owner's
/// decision of 2026-12-31. What is said aloud, and every other number, keeps the language's digits.
func drawnRank(_ tile: Tile) -> String { rankOf(tile).map { String($0) } ?? "" }

func withoutRank(_ tile: Tile) -> Tile {
    var plain = tile
    plain.badges = tile.badges.filter { $0.kind != .ranked }
    return plain
}

/// A Top 10 card: the outlined numeral, then the poster, in one wide card's width.
struct RankedCard: SwiftUI.View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    let page: Page
    @Environment(\.layoutDirection) private var direction

    var body: some SwiftUI.View {
        let poster = page.poster
        HStack(alignment: .top, spacing: 6) {
            Numeral(text: drawnRank(tile), atEnd: direction == .leftToRight)
                .stroke(.white.opacity(0.5), lineWidth: max(2, page.of(5)))
                .frame(height: (poster.height * 219 / 504).rounded())
            PosterCard(pictures: pictures, tile: withoutRank(tile), words: words, box: poster)
        }
        .frame(width: page.tile.width, height: poster.height)
        .decoration()
    }
}

struct PosterCard: SwiftUI.View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    let box: CGSize

    var body: some SwiftUI.View {
        ZStack(alignment: .bottomLeading) {
            Raised
            Art(pictures, images: tile.images, box: box, kind: .tall)
            TileBadges(tile, words).padding(10)
        }
        .frame(width: box.width, height: box.height)
        .overlay(alignment: .bottom) {
            if tile.hasPercent, tile.percent > 0 { WatchedBar(percent: tile.percent) }
        }
        .clipShape(shapeOf(Round.card))
        .decoration()
    }
}

/// The digits of a rank as a line, standing against the poster's side at the top of their box.
struct Numeral: Shape {
    let text: String
    /// True where the poster stands at the box's right.
    var atEnd = true
    /// Digits read the same way in every language, so the shape is never turned round.
    var layoutDirectionBehavior: LayoutDirectionBehavior { .fixed }

    func path(in rect: CGRect) -> Path {
        // The face draws a 4 as two crossing shapes; joined, only the outer line is stroked.
        let drawn = BrandFont.outline(text, 100, 400).path.normalized(using: .winding)
        let ink = drawn.boundingBox
        guard !text.isEmpty, ink.width > 0, ink.height > 0, rect.width > 4, rect.height > 4 else { return Path() }
        let line: CGFloat = 3
        let grow = min((rect.height - line) / ink.height, (rect.width - line) / ink.width)
        var turn = CGAffineTransform(scaleX: grow, y: -grow)
        let sized = ink.applying(turn)
        turn = turn.concatenating(CGAffineTransform(
            translationX: atEnd ? rect.maxX - line / 2 - sized.maxX : rect.minX + line / 2 - sized.minX, y: rect.minY + line / 2 - sized.minY
        ))
        return Path(drawn.copy(using: &turn) ?? CGMutablePath())
    }
}
