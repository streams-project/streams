#if canImport(UIKit)
import Contract
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// The rule every wide card in this family keeps: the clean picture, with the title's own
/// lettering over it or its name in text, in one place from the first frame.
@MainActor
final class CardTests: XCTestCase {
    private let box = CGSize(width: 300, height: 120)

    /// Where the ink of a view stands, in its own box: the bounds of every pixel that is not black.
    private func ink(_ view: some SwiftUI.View) -> CGRect {
        let drawer = ImageRenderer(content: view.frame(width: box.width, height: box.height).background(.black))
        drawer.scale = 1
        guard let image = drawer.cgImage, let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else { return .null }
        var found = CGRect.null
        for y in 0..<image.height {
            for x in 0..<image.width {
                let at = y * image.bytesPerRow + x * image.bitsPerPixel / 8
                if (0..<3).contains(where: { bytes[at + $0] > 90 }) {
                    found = found.union(CGRect(x: x, y: y, width: 1, height: 1))
                }
            }
        }
        return found
    }

    private func lettering(_ pictures: ToldPictures, _ images: [Contract.Image]) -> Lettering {
        Lettering(pictures: pictures, images: images, name: "Harbour", box: box, size: 18, weight: 700)
    }

    /// The name before the lettering arrives and the lettering after it both stand in the box's
    /// bottom leading corner, so nothing jumps.
    func testTheNameAndTheLetteringStandInOneCorner() {
        let url = "https://example.invalid/logo.png"
        let images = [Contract.Image(role: .logo, url: url)]
        let name = ink(lettering(ToldPictures(), images))
        XCTAssertLessThan(name.minX, 4, "the name does not start at the leading side")
        XCTAssertGreaterThan(name.maxY, box.height - 12, "the name does not stand at the foot")

        // Twice as wide as tall, so it is held by the box's height.
        let art = UIGraphicsImageRenderer(size: CGSize(width: 200, height: 100)).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 200, height: 100))
        }
        let held = ToldPictures()
        for scale in [1.0, 2.0, 3.0] { held.hold(wanted(url, box, scale), art) }
        let drawn = ink(lettering(held, images))
        XCTAssertEqual(drawn.minX, 0, accuracy: 1, "the lettering does not start at the leading side")
        XCTAssertEqual(drawn.maxY, box.height, accuracy: 1, "the lettering does not stand at the foot")
        XCTAssertEqual(drawn.width, 240, accuracy: 2, "the lettering is not fitted to its box")
    }

    /// The dark side of a hero is the side its words stand on, whichever way the language runs.
    func testTheShadeIsUnderTheWordsInBothDirections() {
        for (way, darkIsLeft) in [(LayoutDirection.leftToRight, true), (.rightToLeft, false)] {
            let drawer = ImageRenderer(
                content: SideShade().frame(width: 200, height: 100).background(.white).environment(\.layoutDirection, way)
            )
            drawer.scale = 1
            guard let image = drawer.cgImage, let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else {
                return XCTFail("the shade was not drawn")
            }
            let light = { (x: Int) in Int(bytes[10 * image.bytesPerRow + x * image.bitsPerPixel / 8 + 1]) }
            XCTAssertGreaterThan(abs(light(4) - light(195)), 100, "the shade has no dark side")
            XCTAssertEqual(light(4) < light(195), darkIsLeft, "the dark side is not under the words")
        }
        let bleed = ImageRenderer(content: SideShade(bleed: true).frame(width: 200, height: 100).background(.white))
        bleed.scale = 1
        guard let img = bleed.cgImage, let data = img.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else {
            return XCTFail("the bleed shade was not drawn")
        }
        let at = { (x: Int, y: Int) in Int(bytes[y * img.bytesPerRow + x * img.bitsPerPixel / 8 + 1]) }
        XCTAssertGreaterThan(at(150, 45), 245, "the right half of the hero picture was dulled by the shade")
        XCTAssertLessThan(at(190, 4), 160, "the top edge behind the bell is not shaded on a white picture")
    }

    /// How far a page's quiet words stand out from what is behind them, at one place of a shade
    /// drawn over a white picture: the hardest picture there is. 4.5 is the least for small words.
    private func standsOut(_ shade: some SwiftUI.View, _ size: CGSize, _ way: LayoutDirection, at places: [CGPoint]) -> [Double] {
        let drawer = ImageRenderer(
            content: shade.frame(width: size.width, height: size.height).background(.white).environment(\.layoutDirection, way)
        )
        drawer.scale = 1
        guard let image = drawer.cgImage, let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else { return [] }
        let light = { (level: Double) in level <= 0.04045 ? level / 12.92 : pow((level + 0.055) / 1.055, 2.4) }
        return places.map { place in
            let x = way == .leftToRight ? place.x : size.width - 1 - place.x
            let under = Double(bytes[Int(place.y) * image.bytesPerRow + Int(x) * image.bitsPerPixel / 8 + 1]) / 255
            return (light(0.8 + 0.2 * under) + 0.05) / (light(under) + 0.05)
        }
    }

    /// Every word of a title page can be read over a white picture, to the end of its longest line,
    /// and the far side of the picture is left alone.
    func testATitlesWordsCanBeReadOverAWhitePicture() {
        for page in [Page(1280, 760), Page(1800, 1000), Page(760, 620)] {
            let size = CGSize(width: page.width, height: page.height)
            let rows = stride(from: 0.24, through: 0.95, by: 0.05).map { $0 * page.height }
            let columns = stride(from: 0, through: 1, by: 0.1).map { page.edge + $0 * page.story }
            let places = rows.flatMap { y in columns.map { CGPoint(x: $0, y: y) } }
            for way in [LayoutDirection.leftToRight, .rightToLeft] {
                let found = standsOut(TitleShade(page: page), size, way, at: places)
                XCTAssertEqual(found.count, places.count, "the shade was not drawn")
                XCTAssertGreaterThanOrEqual(found.min() ?? 0, 4.5, "words are lost at \(page.width) pt, \(way)")
            }
            guard !page.narrow else { continue }
            let far = standsOut(TitleShade(page: page), size, .leftToRight, at: [CGPoint(x: page.width * 0.9, y: page.height * 0.35)])
            XCTAssertLessThan(far.first ?? 9, 1.1, "the far side of the picture was dulled at \(page.width) pt")
        }
    }

    /// The big numeral keeps the same digits in every language; VoiceOver and every other number
    /// keep the language's own digits.
    func testTheDrawnRankIsTheSameInEveryLanguage() {
        let beforeDigits = Speaking.digits
        let beforeCode = Speaking.code
        defer {
            Speaking.digits = beforeDigits
            Speaking.code = beforeCode
        }
        var ranked = tile("Harbour Light", "tv:101", badges: [Badge.with { $0.kind = .ranked; $0.rank = 10 }])
        ranked.percent = 45
        for digits in ["latn", "arab"] {
            Speaking.digits = digits
            XCTAssertEqual(drawnRank(ranked), "10")
        }
        Speaking.digits = "arab"
        Speaking.code = "ar"
        let arabicTen = number(10)
        XCTAssertNotEqual(arabicTen, "10", "the language's own digits are not in use, so this proves nothing")
        let spoken = tileWords(ranked, visionWords)
        XCTAssertTrue(spoken.contains(arabicTen), "VoiceOver rank did not keep the language's digits: \(spoken)")
        XCTAssertTrue(clock(1_830_000).contains(number(30)), "player time did not keep the language's digits")
        XCTAssertTrue(factsOf(aTitle(series: true), visionWords).joined(separator: " ").contains(number(2019)), "year did not keep the language's digits")
        XCTAssertTrue(bellSays(visionWords, unread: 3).contains(number(3)), "unread count did not keep the language's digits")
        XCTAssertTrue(dayWords("2026-12-29").contains(number(29)), "date did not keep the language's digits")
    }

    /// A numeral is drawn against its poster and never turned round, in either layout direction.
    func testANumeralStandsAgainstItsPoster() {
        let rect = CGRect(x: 0, y: 0, width: 90, height: 120)
        _ = BrandFont.of(10, 400)
        let left = Numeral(text: "7", atEnd: true).path(in: rect).boundingRect
        let right = Numeral(text: "7", atEnd: false).path(in: rect).boundingRect
        XCTAssertEqual(left.maxX, 88.5, accuracy: 0.6)
        XCTAssertEqual(right.minX, 1.5, accuracy: 0.6)
        XCTAssertEqual(left.width, right.width, accuracy: 0.01)
        let tenLtr = Numeral(text: "10", atEnd: true).path(in: rect).boundingRect
        let tenRtl = Numeral(text: "10", atEnd: false).path(in: rect).boundingRect
        XCTAssertGreaterThanOrEqual(tenLtr.minX, 0, "a two digit rank runs out of its room in LTR")
        XCTAssertLessThanOrEqual(tenRtl.maxX, rect.maxX, "a two digit rank runs out of its room in RTL")
        XCTAssertEqual(tenRtl.minX, 1.5, accuracy: 0.6, "an RTL numeral does not stand against its poster on the left")
        XCTAssertEqual(tenLtr.width, tenRtl.width, accuracy: 0.01)
        XCTAssertEqual(Numeral(text: "10", atEnd: false).layoutDirectionBehavior, .fixed)
    }
}
#endif
