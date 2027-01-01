#if canImport(UIKit)
import SwiftUI
import XCTest

@testable import SurfacesTV

/// The words of a title page lie on the picture, so their side of it is shaded however bright it is.
@MainActor
final class TitleShadeTests: XCTestCase {
    func testTheCastLineHasShadeBehindIt() throws {
        let bright = try behindTheCast(.leftToRight)
        XCTAssertLessThan(bright, 90, "white is left at \(bright) of 255 behind the words")
    }

    func testTheShadeIsOnTheRightInARightToLeftLanguage() throws {
        let bright = try behindTheCast(.rightToLeft)
        XCTAssertLessThan(bright, 90, "white is left at \(bright) of 255 behind the words")
    }

    /// Near the edge the words start from the shade is at its darkest. Read in the middle of the page
    /// a shade on the wrong side passes too, so this one is read close to the edge.
    func testTheShadeStartsFromTheEdgeTheWordsStartFromInBothDirections() throws {
        for way in [LayoutDirection.leftToRight, .rightToLeft] {
            let bright = try brightness(way, fromStart: 100)
            XCTAssertLessThan(bright, 40, "white is left at \(bright) of 255 by the words' edge, \(way)")
        }
    }

    /// How bright a white picture is left where the line naming the cast ends, on the 1920 x 1080 page.
    private func behindTheCast(_ way: LayoutDirection) throws -> Int {
        try brightness(way, fromStart: 892)
    }

    private func brightness(_ way: LayoutDirection, fromStart: CGFloat) throws -> Int {
        let size = CGSize(width: 1920, height: 1080)
        let page = ZStack {
            Color.white
            TitleShade()
        }
        .environment(\.layoutDirection, way)
        .ignoresSafeArea()
        let host = UIHostingController(rootView: page)
        let window = UIWindow(frame: CGRect(origin: .zero, size: size))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        host.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let drawn = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            host.view.drawHierarchy(in: window.frame, afterScreenUpdates: true)
        }
        window.isHidden = true
        let x = way == .rightToLeft ? size.width - 1 - fromStart : fromStart
        let one = try XCTUnwrap(drawn.cgImage?.cropping(to: CGRect(x: x, y: 420, width: 1, height: 1)))
        var bytes = [UInt8](repeating: 0, count: 4)
        bytes.withUnsafeMutableBytes { buffer in
            CGContext(
                data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            )?.draw(one, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        }
        return Int(bytes[0])
    }
}
#endif
