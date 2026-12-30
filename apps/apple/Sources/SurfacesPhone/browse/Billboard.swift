import Contract
import Ports
import SurfacesShared
import SwiftUI
import UIKit

/// The card's distance from each side of the page (reference: 20).
public let cardSide: CGFloat = PhoneTokens.billboardSide

/// The billboard: a tall card of a title's picture with its logo, a line of tags and two buttons
/// (reference: 381.7 x 536.2 pt, logo about 70 percent wide within 108 pt, tags 14 pt with the kind in
/// bold, two 48 pt buttons 16 pt apart, 16 pt in, 13.7 pt from the bottom). On a tablet the card is
/// wide, with the logo, the story and two narrow buttons at its start, as the reference's store
/// picture shows. Our brand rounds the card and both buttons from brand.json. `tint` gets the
/// picture's own colour, for the page behind.
struct Billboard: View {
    let shell: Shell
    let tile: Tile
    let words: [String: String]
    let page: CGSize
    let saved: Bool
    var story: String = ""
    let play: () -> Void
    let list: () -> Void
    let open: () -> Void
    let tint: (AmbientRgb) -> Void

    var body: some View {
        let wide = max(0, page.width - 2 * cardSide)
        let high = billboardHigh(page)
        let broad = page.width >= 600
        let shape = RoundedRectangle(cornerRadius: Corner.panel)
        // A tall card has a tall picture with no words on it when the catalogue holds one, because
        // the title's own logo is drawn over it.
        let bare = tile.images.first { $0.role == .art }?.url
        let picture = broad ? SurfacesShared.wide(tile.images) : (bare ?? tall(tile.images))

        ZStack(alignment: broad ? .bottomLeading : .bottom) {
            if let picture {
                Art(shell.pictures, picture, box: CGSize(width: wide, height: high))
                    .frame(width: wide, height: high)
            }
            LinearGradient(
                stops: [
                    .init(color: .black.opacity(0), location: 0.36),
                    .init(color: .black.opacity(0.09), location: 0.48),
                    .init(color: .black.opacity(0.28), location: 0.58),
                    .init(color: .black.opacity(0.56), location: 0.69),
                    .init(color: .black.opacity(0.77), location: 0.80),
                    .init(color: .black.opacity(0.88), location: 0.90),
                    .init(color: .black.opacity(0.92), location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            )
            if broad {
                LinearGradient(colors: [.black.opacity(0.6), .black.opacity(0)], startPoint: .leading, endPoint: .init(x: 0.6, y: 0.5))
            }

            VStack(alignment: broad ? .leading : .center, spacing: 0) {
                name(wide, broad)
                if broad {
                    if !story.isEmpty {
                        Text(story)
                            .brand(16, 400)
                            .foregroundStyle(.white)
                            .lineLimit(3)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: 440, alignment: .leading)
                            .padding(.top, 12)
                    }
                } else {
                    Tags(tile: tile, words: words).padding(.top, 16)
                }
                HStack(spacing: broad ? 10 : PhoneTokens.billboardButtonGap) {
                    WideButton(word: words["common.play"] ?? "", icon: "icon_play", fill: .white, ink: Back, go: play)
                    WideButton(
                        word: words["list.add"] ?? "",
                        icon: saved ? "icon_check" : "icon_plus",
                        fill: Color(red: 0x3A / 255.0, green: 0x3F / 255.0, blue: 0x47 / 255.0).opacity(0.9),
                        ink: .white,
                        go: list
                    )
                        .accessibilityAddTraits(saved ? [.isSelected] : [])
                }
                .frame(maxWidth: broad ? 320 : .infinity)
                .padding(.top, PhoneTokens.billboardTagsGap)
            }
            .padding(.horizontal, broad ? 28 : PhoneTokens.billboardPadX)
            .padding(.bottom, broad ? 24 : PhoneTokens.billboardPadBottom)
        }
        .frame(width: wide, height: high)
        .background(Plate)
        .clipShape(shape)
        .overlay(shape.strokeBorder(Color.white.opacity(0.24), lineWidth: 1))
        .contentShape(shape)
        .onTapGesture(perform: open)
        // The whole card opens the title as well as its two buttons, and that tap is the one
        // affordance here a person listening cannot find: `children: .contain` leaves the two
        // buttons and the tag line reachable on their own while giving the card itself a name.
        .accessibilityElement(children: .contain)
        .accessibilityLabel(tile.name)
        .padding(.horizontal, cardSide)
        .task(id: picture) {
            guard let picture else { return }
            // `pixels: true` says what this is for: the glow is read out of the artwork's own
            // pixels. It asks for a small box of its own, because one colour over the whole
            // picture needs no more than this.
            if case .painted(let held) = await shell.pictures.picture(wanted(picture, CGSize(width: 32, height: 48), 1, pixels: true)),
               let pixels = (held as? UIImage)?.cgImage.flatMap(artGlowPixels) {
                tint(pickHeroRgb(pixels))
            }
        }
    }

    /// The title's own treatment is a picture of its name, so it carries the words. Where the
    /// catalogue has none the name is drawn as text.
    @ViewBuilder
    private func name(_ wide: CGFloat, _ broad: Bool) -> some View {
        let box = broad ? CGSize(width: min(wide * 0.42, 440), height: 130) : CGSize(width: wide * 0.705, height: 107.7)
        if let address = logo(tile.images) {
            // A treatment that cannot be drawn leaves the name in words, never nothing.
            TitleWordmark(shell.pictures, logoURL: address, title: tile.name, box: box, fontSize: broad ? 40 : 34, stand: broad ? .bottomLeading : .center)
                .multilineTextAlignment(broad ? .leading : .center)
        } else {
            Text(tile.name)
                .brand(broad ? 40 : 34, 800)
                .foregroundStyle(.white)
                .multilineTextAlignment(broad ? .leading : .center)
                .lineLimit(2)
                .minimumScaleFactor(0.6)
        }
    }
}

/// The line of tags: the title's kind in bold, then its tags, each apart by a dot.
private struct Tags: View {
    let tile: Tile
    let words: [String: String]

    var body: some View {
        let kind = words[tile.isSeries ? "title.kind.series" : "title.kind.film"] ?? ""
        let extra = tile.tags.prefix(4).map { "  \u{2022}  " + $0 }.joined()
        let tagInk = Color(red: 0xD4 / 255.0, green: 0xD4 / 255.0, blue: 0xD1 / 255.0)
        (Text(kind).font(BrandFont.of(PhoneTokens.billboardTagsSize, 700)).foregroundColor(.white)
            + Text(extra).font(BrandFont.of(PhoneTokens.billboardTagsSize, 400)).foregroundColor(tagInk))
            .lineLimit(1)
            .truncationMode(.tail)
            .frame(minHeight: 21)
    }
}

/// One of the billboard's two buttons: 48 pt high, cornered by brand.json `button_radius`.
struct WideButton: View {
    let word: String
    let icon: String
    let fill: Color
    let ink: Color
    var high: CGFloat = 48
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            HStack(spacing: 8) {
                Icon(icon, 22, tint: ink)
                Text(word)
                    .brand(16, 700)
                    .foregroundStyle(ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
            }
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, minHeight: high)
            .background(fill, in: RoundedRectangle(cornerRadius: min(Corner.button, high / 2)))
        }
        .buttonStyle(Pressed())
        // The word is drawn in the button, so the button gathers it rather than being given a
        // second copy from a key of its own. The icon beside it repeats the word.
        .saysItsWords()
    }
}
