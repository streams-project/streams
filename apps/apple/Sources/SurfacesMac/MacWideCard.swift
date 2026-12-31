import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The `.card-told` geometry shared by the Streams website and desktop apps.
struct MacWideCardLayout {
    static let inset: CGFloat = 0.05
    static let badgeInset: CGFloat = 36
    static let logoWidth: CGFloat = 0.60
    static let logoHeight: CGFloat = 0.34
    static let fontShare: CGFloat = 0.011
    static let minimumFont: CGFloat = 13
    static let maximumFont: CGFloat = 18
    static let lineRatio: CGFloat = 1.2
    static let weight = 700
    static let lines = 2
    static let shade: [Gradient.Stop] = [
        .init(color: Back.opacity(0.80), location: 0),
        .init(color: Back.opacity(0.60), location: 0.1667),
        .init(color: Back.opacity(0.20), location: 0.3333),
        .init(color: Back.opacity(0), location: 0.5),
    ]

    let side: CGFloat
    let foot: CGFloat
    let logo: CGSize
    let font: CGFloat

    init(box: CGSize, page: CGFloat, hasBadge: Bool) {
        side = box.width * Self.inset
        foot = hasBadge && page >= 960 ? Self.badgeInset : side
        logo = CGSize(width: max(0, box.width - 2 * side) * Self.logoWidth,
                      height: max(0, box.height - foot) * Self.logoHeight)
        font = min(Self.maximumFont, max(Self.minimumFont, page * Self.fontShare))
    }

    var line: CGFloat { font * Self.lineRatio }
}

/// The artwork and lettering together, shared by resting browse cards and their expanded picture.
struct MacWideCard: SwiftUI.View {
    let pictures: Ports.Pictures
    let tile: Tile
    let box: CGSize
    let page: CGFloat
    var hasBadge = false
    var fallbackBox: CGSize? = nil
    @Environment(\.displayScale) private var scale

    static func needsName(_ images: [Contract.Image]) -> Bool {
        !images.contains { $0.role == .card } && macPosterOnly(images) == nil
    }

    var body: some SwiftUI.View {
        let embedded = tile.images.contains { $0.role == .card }
        let poster = !embedded && macPosterOnly(tile) != nil
        return ZStack(alignment: .bottomLeading) {
            Raised
            Art(pictures, images: tile.images, box: box, kind: .titledCard, fit: poster, fallbackBox: fallbackBox)

            if Self.needsName(tile.images) {
                let layout = MacWideCardLayout(box: box, page: page, hasBadge: hasBadge)
                let fallback = fallbackBox.flatMap { source in
                    let sourceHasBadge = tile.badges.contains { $0.kind == .new }
                    let old = MacWideCardLayout(box: source, page: page, hasBadge: sourceHasBadge).logo
                    return logo(tile.images, pixels: pictureWidth(old.width, scale)).map { wanted($0, old, scale) }
                }
                LinearGradient(stops: MacWideCardLayout.shade, startPoint: .bottom, endPoint: .top)
                TitleWordmark(pictures, logoURL: logo(tile.images, pixels: pictureWidth(layout.logo.width, scale)),
                              title: tile.name, box: layout.logo, fontSize: layout.font, line: layout.line,
                              weight: MacWideCardLayout.weight, lines: MacWideCardLayout.lines,
                              stand: .bottomLeading, fallback: fallback)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    .padding(.horizontal, layout.side)
                    .padding(.bottom, layout.foot)
            }
        }
        .frame(width: box.width, height: box.height)
        .accessibilityHidden(true)
    }
}
