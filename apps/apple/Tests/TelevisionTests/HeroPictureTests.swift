#if canImport(UIKit)
import Contract
import Ports
import Stand
import SwiftUI
import XCTest

@testable import SurfacesTV

/// The hero is a wider box than the still inside it, so some of the still is lost. It is lost from
/// the foot, where the words lie over it: the top is where a person's head is.
@MainActor
final class HeroPictureTests: XCTestCase {
    func testTheHeroKeepsTheTopOfItsPicture() throws {
        // A 16:9 still with a red band across its top tenth.
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let still = UIGraphicsImageRenderer(size: CGSize(width: 1600, height: 900), format: format).image { context in
            UIColor.blue.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 1600, height: 900))
            UIColor.red.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 1600, height: 90))
        }
        let shell = SettingsShell()
        shell.shown = ToldPictures(.paint(still))
        let lead = Tile.with {
            $0.title = try! TitleKey("movie:1")
            $0.name = "Dune"
            $0.images = [Contract.Image(role: .backdrop, url: "https://example.invalid/a.jpg")]
        }
        let card = ZStack(alignment: .topLeading) {
            HeroCard(shell: shell, seen: shell.seen, store: DetailStore(), lead: lead, button: -1)
        }
        .frame(width: 1920, height: 1080, alignment: .topLeading)
        .ignoresSafeArea()

        let host = UIHostingController(rootView: card)
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        host.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.6))

        let picture = UIGraphicsImageRenderer(size: window.frame.size, format: format).image { _ in
            host.view.drawHierarchy(in: window.frame, afterScreenUpdates: true)
        }
        // Past the shade on the words' side and above the one at the foot, so the still's own colour.
        let at = CGPoint(x: pageEdge + 0.9 * heroWide, y: 143 + 20)
        let (red, _, blue) = try XCTUnwrap(colour(of: picture, at: at))
        XCTAssertTrue(red > 0.5 && blue < 0.5, "the top of the still is cut off: red \(red), blue \(blue)")
        window.isHidden = true
    }

    /// The words of the hero start from the right in Arabic, so its side shade does as well.
    func testTheHeroIsShadedOnTheSideTheWordsStartFrom() throws {
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let still = UIGraphicsImageRenderer(size: CGSize(width: 1600, height: 900), format: format).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 1600, height: 900))
        }
        let shell = SettingsShell()
        shell.shown = ToldPictures(.paint(still))
        let lead = Tile.with {
            $0.title = try! TitleKey("movie:1")
            $0.name = "Dune"
            $0.images = [Contract.Image(role: .backdrop, url: "https://example.invalid/a.jpg")]
        }
        for way in [LayoutDirection.leftToRight, .rightToLeft] {
            let card = ZStack(alignment: .topLeading) {
                HeroCard(shell: shell, seen: shell.seen, store: DetailStore(), lead: lead, button: -1)
            }
            .frame(width: 1920, height: 1080, alignment: .topLeading)
            .environment(\.layoutDirection, way)
            .ignoresSafeArea()
            let host = UIHostingController(rootView: card)
            let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
            window.rootViewController = host
            window.makeKeyAndVisible()
            host.view.frame = window.frame
            host.view.layoutIfNeeded()
            RunLoop.current.run(until: Date().addingTimeInterval(0.6))
            let picture = UIGraphicsImageRenderer(size: window.frame.size, format: format).image { _ in
                host.view.drawHierarchy(in: window.frame, afterScreenUpdates: true)
            }
            window.isHidden = true
            // Just inside the card on the words' side, above the words and the shade at the foot.
            let inside = pageEdge + 60
            let at = CGPoint(x: way == .rightToLeft ? 1920 - inside : inside, y: 143 + 100)
            let (red, _, _) = try XCTUnwrap(colour(of: picture, at: at))
            XCTAssertLessThan(red, 0.5, "white is left at \(red) on the words' side, \(way)")
        }
    }

    private func colour(of picture: UIImage, at point: CGPoint) -> (CGFloat, CGFloat, CGFloat)? {
        guard let one = picture.cgImage?.cropping(to: CGRect(origin: point, size: CGSize(width: 1, height: 1))) else {
            return nil
        }
        var bytes = [UInt8](repeating: 0, count: 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return false }
            context.draw(one, in: CGRect(x: 0, y: 0, width: 1, height: 1))
            return true
        }
        return drawn ? (CGFloat(bytes[0]) / 255, CGFloat(bytes[1]) / 255, CGFloat(bytes[2]) / 255) : nil
    }
}
#endif
