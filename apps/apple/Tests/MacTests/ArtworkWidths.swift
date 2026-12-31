import AppKit
import Contract
import CoreGraphics
import Ports
import SurfacesShared
import SwiftUI
import XCTest

private final class CachedTilePicture: Pictures, @unchecked Sendable {
    let picture = NSImage(size: CGSize(width: 32, height: 18), flipped: false) { bounds in
        NSColor.red.setFill()
        NSBezierPath(rect: bounds).fill()
        return true
    }

    func kept(_ want: Want) -> Ports.Picture? {
        want.url == "fixture://art/w500/one.jpg" && want.wide == 200 ? .painted(picture) : nil
    }

    func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop { Stop {} }
    func warm(_ want: Want, done: @escaping () -> Void) { done() }
}

final class ArtworkWidths: XCTestCase {
    private func image(_ url: String, _ width: UInt32? = nil, role: ImageRole = .backdrop) -> Contract.Image {
        .with {
            $0.role = role
            $0.url = url
            if let width { $0.width = width }
        }
    }

    func testSelectsTheSmallestWidthThatCoversTheDrawnPixels() {
        let images = [image("medium", 780), image("small", 500), image("full", 1280)]
        let cases: [(CGFloat, CGFloat, String)] = [
            (100, 3, "small"), (250, 2, "small"), (250.1, 2, "medium"),
            (390, 2, "medium"), (400, 2, "full"), (840, 2, "full"),
        ]
        for (points, scale, expected) in cases {
            XCTAssertEqual(wide(images, pixels: pictureWidth(points, scale)), expected)
        }
        XCTAssertEqual(wide(images), "full")
    }

    func testKeepsRoleOrderAndTheFirstLegacyImage() {
        let poster = image("poster", 500, role: .poster)
        let first = image("first")
        let second = image("second")
        XCTAssertEqual(wide([poster, first, second], pixels: 200), "first")
        XCTAssertEqual(tall([first, poster], pixels: 200), "poster")
        XCTAssertEqual(wide([first, image("sized", 0), second], pixels: 200), "first")
        XCTAssertEqual(wide([first, image("sized", 780)], pixels: 200), "sized")
        XCTAssertNil(wide([], pixels: 200))
    }

    func testFillingTheBoxSizesTheWholeCroppedBitmap() {
        let landscape = [image("small", 500), image("medium", 780), image("full", 1280)]
        let tallBox = CGSize(width: 300, height: 480)
        let crop = PictureKind.tall.request(in: landscape, box: tallBox, scale: 1)
        XCTAssertEqual(crop?.url, "full")
        XCTAssertEqual(crop?.wide, 853)
        XCTAssertEqual(crop?.high, 480)
        XCTAssertEqual(PictureKind.wide.request(in: landscape, box: tallBox, scale: 1, fit: true)?.url, "small")

        let portrait = image("poster", 500, role: .poster)
        let wideBox = CGSize(width: 400, height: 150)
        let posterCrop = PictureKind.wide.request(in: [portrait], box: wideBox, scale: 1)
        XCTAssertEqual(posterCrop?.wide, 400)
        XCTAssertEqual(posterCrop?.high, 600)
    }

    func testSlideshowKeepsDifferentStillsAndOnlyOneSizeOfEach() {
        func still(_ name: String, _ width: UInt32) -> Contract.Image {
            image("https://art.example/w\(width)/\(name).jpg", width, role: .still)
        }
        let slides = [still("a", 1280), still("b", 780), still("a", 500), still("b", 500), still("a", 780)]
        XCTAssertEqual(pictureSequence(slides, pixels: 510), [still("a", 780).url, still("b", 780).url])
        XCTAssertEqual(pictureSequence(slides, pixels: 1400), [still("a", 1280).url, still("b", 780).url])
    }

    @MainActor
    func testExpandedCardDrawsCachedTileWhileWiderPictureIsMissing() throws {
        let images = [image("fixture://art/w1280/one.jpg", 1280), image("fixture://art/w500/one.jpg", 500)]
        let view = Art(CachedTilePicture(), images: images, box: CGSize(width: 640, height: 360),
                       fallbackBox: CGSize(width: 200, height: 112.5))
            .frame(width: 640, height: 360)
            .environment(\.displayScale, 1)
            .background(Color.black)
        let rendered = try XCTUnwrap(ImageRenderer(content: view).cgImage)
        let pixel = try XCTUnwrap(NSBitmapImageRep(cgImage: rendered).colorAt(x: 320, y: 180))
        XCTAssertGreaterThan(pixel.redComponent, 0.75)
        XCTAssertLessThan(pixel.greenComponent, 0.25)
    }
}
