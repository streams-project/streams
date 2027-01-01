#if canImport(UIKit)
import Contract
import SwiftUI
import XCTest

@testable import SurfacesTV

/// An episode partly watched says so on its still, inside the ring the card in focus is drawn with.
@MainActor
final class WatchedLineTests: XCTestCase {
    func testAnEpisodePartlyWatchedDrawsHowFar() throws {
        let watched = Episode.with {
            $0.number = 1
            $0.name = "Low Tide"
            $0.percent = 65
        }
        let shell = SettingsShell()
        let card = EpisodeCard(pictures: shell.pictures, episode: watched, label: "Episode 1", runtime: nil, on: true)
            .frame(width: 1920, height: 1080, alignment: .topLeading)
            .environment(\.layoutDirection, .leftToRight)
            .ignoresSafeArea()
        let host = UIHostingController(rootView: card)
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        host.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let drawn = UIGraphicsImageRenderer(size: window.frame.size, format: format).image { _ in
            host.view.drawHierarchy(in: window.frame, afterScreenUpdates: true)
        }
        window.isHidden = true
        // The still starts at 775 and is 261 high. Thirteen above its foot is well inside the ring.
        let one = try XCTUnwrap(drawn.cgImage?.cropping(to: CGRect(x: 775 + 40, y: 261 - 13, width: 1, height: 1)))
        var bytes = [UInt8](repeating: 0, count: 4)
        bytes.withUnsafeMutableBytes { buffer in
            CGContext(
                data: buffer.baseAddress, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            )?.draw(one, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        }
        XCTAssertTrue(bytes[2] > 200 && bytes[0] < 100, "red \(bytes[0]), blue \(bytes[2]) where the watched line should be")
    }
}
#endif
