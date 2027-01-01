import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The `.card-told` geometry shared with the website and the desktop app.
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
    static func needsName(_ images: [Contract.Image]) -> Bool {
        macPosterOnly(images) == nil
    }

    var body: some SwiftUI.View {
        Group {
            if tile.hasCard {
                MacChosenCard(pictures: pictures, art: tile.card, title: tile.name, box: box, fallbackBox: fallbackBox)
            } else {
                unchosen
            }
        }
        .frame(width: box.width, height: box.height)
        .accessibilityHidden(true)
    }

    private var unchosen: some SwiftUI.View {
        let poster = macPosterOnly(tile) != nil
        return ZStack(alignment: .bottomLeading) {
            Raised
            Art(pictures, images: tile.images, box: box, fit: poster, fallbackBox: fallbackBox)

            if Self.needsName(tile.images) {
                let layout = MacWideCardLayout(box: box, page: page, hasBadge: hasBadge)
                LinearGradient(stops: MacWideCardLayout.shade, startPoint: .bottom, endPoint: .top)
                TitleWordmark(pictures, logoURL: nil,
                              title: tile.name, box: layout.logo, fontSize: layout.font, line: layout.line,
                              weight: MacWideCardLayout.weight, lines: MacWideCardLayout.lines,
                              stand: .bottomLeading)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    .padding(.horizontal, layout.side)
                    .padding(.bottom, layout.foot)
            }
        }
    }
}

struct MacCardRequests: Hashable {
    /// A quarter more than is drawn: a small file as wide as its box looks soft (`picture_px` on the website).
    private static let spare: CGFloat = 1.25

    let picture: Want
    let lettering: Want

    init?(_ art: CardArt, box: CGSize, scale: CGFloat) {
        let logoBox = Self.logoRect(art, in: box).size
        let letteringPixels = pictureWidth(logoBox.width * Self.spare, scale)
        let pictureURL = art.hasPicture ? Self.url(art.picture, widths: art.pictureWidths,
            standard: [500, 780, 1280], pixels: pictureWidth(box.width * Self.spare, scale)) : nil
        guard let picture = pictureURL.map({ wanted($0, box, scale) })
                    ?? PictureKind.wide.request(in: art.images, box: box, scale: scale),
              let letteringURL = (art.hasLogo ? Self.url(art.logo, widths: art.logoWidths,
                  standard: [45, 92, 154, 185, 300, 500], pixels: letteringPixels) : nil)
                    ?? logo(art.images, pixels: letteringPixels) else { return nil }
        self.picture = picture
        lettering = wanted(letteringURL, logoBox, scale)
    }

    private static func url(_ template: String, widths: [UInt32], standard: [UInt32], pixels: Int) -> String? {
        let sizes = (widths.isEmpty ? standard : widths).filter { $0 != 0 }
        guard let width = sizes.filter({ Int($0) >= pixels }).min() ?? sizes.max() else { return nil }
        return template.replacingOccurrences(of: "{width}", with: String(width))
    }

    static func logoRect(_ art: CardArt, in box: CGSize) -> CGRect {
        CGRect(x: box.width * CGFloat(art.left) / 1000, y: box.height * CGFloat(art.top) / 1000,
               width: box.width * CGFloat(art.wide) / 1000, height: box.height * CGFloat(art.high) / 1000)
    }
}

/// Paints the two decoded images in one Canvas pass, including when the hover card upgrades them.
private struct MacChosenCard: SwiftUI.View {
    let pictures: Ports.Pictures
    let art: CardArt
    let title: String
    let box: CGSize
    let fallbackBox: CGSize?
    @Environment(\.displayScale) private var scale
    @State private var settled: MacCardRequests?
    @State private var fetched: Pair?

    private struct Pair {
        let picture: SwiftUI.Image
        let lettering: SwiftUI.Image
    }

    private func kept(_ requests: MacCardRequests) -> Pair? {
        guard let picture = drawn(pictures.kept(requests.picture)),
              let lettering = drawn(pictures.kept(requests.lettering)) else { return nil }
        return Pair(picture: picture, lettering: lettering)
    }

    var body: some SwiftUI.View {
        let requests = MacCardRequests(art, box: box, scale: scale)
        let fallback = fallbackBox.flatMap { MacCardRequests(art, box: $0, scale: scale) }
        let pair = requests.flatMap(kept) ?? (settled == requests ? fetched : nil) ?? fallback.flatMap(kept)
        ZStack {
            Raised
            if let pair {
                Canvas { context, size in
                    let whole = CGRect(origin: .zero, size: size)
                    let place = MacCardRequests.logoRect(art, in: size)
                    context.draw(pair.picture, in: whole)
                    if art.white {
                        var ink = context
                        ink.clipToLayer { mask in mask.draw(pair.lettering, in: place) }
                        ink.fill(Path(place), with: .foreground)
                    } else {
                        context.draw(pair.lettering, in: place)
                    }
                }
            } else if requests == nil || settled == requests {
                Text(title).brand(14, 700).multilineTextAlignment(.center).lineLimit(2).padding(10)
            }
        }
        .environment(\.layoutDirection, .leftToRight)
        .task(id: requests) {
            guard let requests, kept(requests) == nil else { return }
            async let picture = pictures.picture(requests.picture)
            async let lettering = pictures.picture(requests.lettering)
            let pair = await (picture, lettering)
            guard !Task.isCancelled else { return }
            if let picture = drawn(pair.0), let lettering = drawn(pair.1) {
                fetched = Pair(picture: picture, lettering: lettering)
            } else {
                fetched = nil
            }
            settled = requests
        }
    }
}
