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

    /// A numeral is drawn against its poster and never turned round.
    func testANumeralStandsAgainstItsPoster() {
        let rect = CGRect(x: 0, y: 0, width: 90, height: 120)
        _ = BrandFont.of(10, 400)
        let left = Numeral(text: "7", atEnd: true).path(in: rect).boundingRect
        let right = Numeral(text: "7", atEnd: false).path(in: rect).boundingRect
        XCTAssertEqual(left.maxX, 88.5, accuracy: 0.6)
        XCTAssertEqual(right.minX, 1.5, accuracy: 0.6)
        XCTAssertEqual(left.width, right.width, accuracy: 0.01)
        let ten = Numeral(text: "10", atEnd: true).path(in: rect).boundingRect
        XCTAssertGreaterThanOrEqual(ten.minX, 0, "a two digit rank runs out of its room")
    }
}
#endif
