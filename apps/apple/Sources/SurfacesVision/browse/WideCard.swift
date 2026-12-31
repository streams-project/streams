import Contract
import Ports
import SurfacesShared
import SwiftUI

/// A title's own lettering, or its name in text, in one box that is there from the first frame.
///
/// Both stand in the same corner of the box. The box never changes size, so the lettering
/// takes the name's place when it arrives and nothing on the page moves.
struct Lettering: SwiftUI.View {
    let pictures: Pictures
    let images: [Contract.Image]
    let name: String
    let box: CGSize
    let size: CGFloat
    var weight = 800
    var place = Alignment.bottomLeading

    var body: some SwiftUI.View {
        TitleWordmark(
            pictures, logoURL: logo(images), title: name, box: box, fontSize: size,
            line: (size * 1.1).rounded(), weight: weight, lines: 2, stand: place
        )
        .frame(width: box.width, height: box.height, alignment: place)
    }
}

/// Where the parts of a wide card stand. The shares are the ones every app of this family uses.
struct WideCardLayout {
    static let inset: CGFloat = 0.05
    static let shade: [Gradient.Stop] = [
        .init(color: Back.opacity(0.80), location: 0),
        .init(color: Back.opacity(0.60), location: 0.1667),
        .init(color: Back.opacity(0.20), location: 0.3333),
        .init(color: Back.opacity(0), location: 0.5),
    ]

    /// Where the lettering stands on a card. Not settled: the place is to come with each title from
    /// the server (owner, 2026-12-31), and this is the one line to change when it does.
    static let place = Alignment.bottomLeading

    let side: CGFloat
    let logo: CGSize
    let font: CGFloat

    init(_ box: CGSize) {
        side = (box.width * Self.inset).rounded()
        logo = CGSize(width: (box.width - 2 * side) * 0.60, height: (box.height - 2 * side) * 0.40)
        // Grows with the viewer's own text size, up to two lines of the box it stands in.
        font = min(min(max(box.width * 0.06, 15), 20) * max(BrandFont.asked, 1), max(logo.height / 2.2, 15))
    }
}

/// A card whose own picture carries no wide scene has only a poster, which already says its name.
private func posterOnly(_ images: [Contract.Image]) -> Bool {
    !images.contains { [.backdrop, .still].contains($0.role) } && images.contains { $0.role == .poster }
}

/// The clean wide picture with the lettering over it.
struct WideCard: SwiftUI.View {
    let pictures: Pictures
    let tile: Tile
    let words: [String: String]
    let box: CGSize

    var body: some SwiftUI.View {
        let layout = WideCardLayout(box)
        let poster = posterOnly(tile.images)
        ZStack(alignment: WideCardLayout.place) {
            Raised
            Art(pictures, images: tile.images, box: box, fit: poster)
            if !poster {
                LinearGradient(stops: WideCardLayout.shade, startPoint: .bottom, endPoint: .top)
                Lettering(
                    pictures: pictures, images: tile.images, name: tile.name, box: layout.logo,
                    size: BrandFont.fixed(layout.font), weight: 700, place: WideCardLayout.place
                )
                .padding(layout.side)
            }
        }
        .frame(width: box.width, height: box.height)
        .overlay(alignment: .bottomTrailing) { TileBadges(tile, words).padding(layout.side) }
        .overlay(alignment: .bottom) {
            if tile.hasPercent, tile.percent > 0 { WatchedBar(percent: tile.percent) }
        }
        .clipShape(shapeOf(Round.card))
        .decoration()
    }
}

struct WatchedBar: SwiftUI.View {
    let percent: UInt32
    var high: CGFloat = 5

    var body: some SwiftUI.View {
        GeometryReader { space in
            Rectangle().fill(Accent).frame(width: space.size.width * CGFloat(min(percent, 100)) / 100)
        }
        .frame(height: high)
        .background(Color.white.opacity(0.3))
        .decoration()
    }
}
