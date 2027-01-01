import AppKit
import Contract
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest
@testable import SurfacesMac

private final class WideCardPictures: Pictures, @unchecked Sendable {
    private let lock = NSLock()
    private var reads: [Want] = []
    private let cached: [String: NSImage]
    var wants: [Want] { lock.withLock { reads } }

    init(cached: [String: NSImage] = [:]) { self.cached = cached }

    func kept(_ want: Want) -> Ports.Picture? {
        cached[want.url].map { .painted($0) }
    }
    func warm(_ want: Want, done: @escaping () -> Void) { done() }
    func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
        lock.withLock { reads.append(want) }
        DispatchQueue.main.async { done(.unpainted(reason: "fixture")) }
        return Stop {}
    }
}

final class MacWideCards: XCTestCase {
    @MainActor
    func testTheFirstFrameDrawsBothCachedLayersOrNeither() throws {
        let box = CGSize(width: 128, height: 72)
        var art = CardArt()
        art.picture = "file:///w{width}/backdrop"
        art.logo = "file:///w{width}/logo"
        art.left = 500
        art.top = 300
        art.wide = 250
        art.high = 400
        var tile = Tile(name: "", title: TitleKey(kind: .movie, id: 12))
        tile.card = art
        let requests = try XCTUnwrap(MacCardRequests(art, box: box, scale: 1))
        func swatch(_ ink: NSColor) -> NSImage {
            NSImage(size: CGSize(width: 12, height: 12), flipped: false) { rect in
                ink.setFill()
                rect.fill()
                return true
            }
        }
        let red = swatch(.red)
        let green = swatch(.green)
        for (cached, expected) in [([requests.picture.url: red, requests.lettering.url: green], 2),
                                   ([requests.picture.url: red], 0),
                                   ([requests.lettering.url: green], 0)] {
            let pictures = WideCardPictures(cached: cached)
            let renderer = ImageRenderer(content: MacWideCard(pictures: pictures, tile: tile, box: box, page: 1440)
                .environment(\.displayScale, 1))
            renderer.scale = 1
            let frame = NSBitmapImageRep(cgImage: try XCTUnwrap(renderer.cgImage))
            let backdrop = try XCTUnwrap(frame.colorAt(x: 16, y: 36)?.usingColorSpace(NSColorSpace.deviceRGB))
            let logo = try XCTUnwrap(frame.colorAt(x: 80, y: 36)?.usingColorSpace(NSColorSpace.deviceRGB))
            let layers = (backdrop.redComponent > 0.75 ? 1 : 0) + (logo.greenComponent > 0.75 ? 1 : 0)
            XCTAssertEqual(layers, expected)
            if expected == 2 {
                XCTAssertTrue(pictures.wants.isEmpty, "Cached layers should draw on the first frame without fetching")
            }
        }
    }

    func testCompactCardArtResolvesStandardAndCustomWidths() throws {
        var art = CardArt()
        art.picture = "https://images.example/w{width}/clean.jpg"
        art.logo = "https://images.example/w{width}/mark.png"
        art.left = 100
        art.top = 200
        art.wide = 300
        art.high = 200

        let box = CGSize(width: 263, height: 148)
        let normal = try XCTUnwrap(MacCardRequests(art, box: box, scale: 1))
        XCTAssertEqual(normal.picture.url, "https://images.example/w500/clean.jpg")
        XCTAssertEqual(normal.lettering.url, "https://images.example/w154/mark.png")

        let retina = try XCTUnwrap(MacCardRequests(art, box: box, scale: 2))
        XCTAssertEqual(retina.picture.url, "https://images.example/w780/clean.jpg")
        XCTAssertEqual(retina.lettering.url, "https://images.example/w300/mark.png")

        art.pictureWidths = [780, 1280]
        art.logoWidths = [154, 300]
        let custom = try XCTUnwrap(MacCardRequests(art, box: box, scale: 1))
        XCTAssertEqual(custom.picture.url, "https://images.example/w780/clean.jpg")
        XCTAssertEqual(custom.lettering.url, "https://images.example/w154/mark.png")
    }

    func testAWideCardTakesTheCleanPictureAtItsOwnWidth() throws {
        let images = [
            Contract.Image(role: .poster, url: "poster"),
            Contract.Image(role: .still, url: "still"),
            Contract.Image(role: .backdrop, url: "backdrop", width: 1280),
            Contract.Image(role: .backdrop, url: "backdrop780", width: 780),
            Contract.Image(role: .backdrop, url: "backdrop500", width: 500),
        ]
        let box = CGSize(width: 263, height: 263 * 9 / 16)
        XCTAssertEqual(PictureKind.wide.request(in: images, box: box, scale: 1)?.url, "backdrop500")
        XCTAssertEqual(PictureKind.wide.request(in: images, box: box, scale: 2)?.url, "backdrop780")
        XCTAssertEqual(PictureKind.wide.url(in: images, pixels: 2000), "backdrop")
        XCTAssertEqual(PictureKind.wide.url(in: Array(images.prefix(3))), "backdrop")
        XCTAssertEqual(PictureKind.wide.url(in: Array(images.prefix(2))), "still")
        XCTAssertEqual(PictureKind.wide.url(in: Array(images.prefix(1))), "poster")
        XCTAssertEqual(wide(images), "backdrop")
        XCTAssertEqual(tall(images), "poster")

        let future = Contract.Image(role: .UNRECOGNIZED(99), url: "future")
        let decoded = try Contract.Image(serializedBytes: future.serializedData())
        XCTAssertEqual(decoded.role, .UNRECOGNIZED(99))
        XCTAssertEqual(wide([decoded, images[2]]), "backdrop")
        XCTAssertEqual(wide([Contract.Image(role: .UNRECOGNIZED(7), url: "legacy-unknown"), images[2]]), "backdrop")
    }

    @MainActor
    func testAPosterSkipsTheOverlayAndAnUnchosenWideCardUsesTheName() async throws {
        let backdrop = Contract.Image(role: .backdrop, url: "backdrop")
        let logo = Contract.Image(role: .logo, url: "logo")
        let poster = Contract.Image(role: .poster, url: "poster")
        let box = CGSize(width: 256, height: 144)
        for (images, wanted, name) in [
            ([poster, logo], Set(["poster"]), false),
            ([backdrop, logo], Set(["backdrop"]), true),
            ([backdrop], Set(["backdrop"]), true),
        ] {
            XCTAssertEqual(MacWideCard.needsName(images), name)
            let pictures = WideCardPictures()
            let tile = Tile(images: images, name: "Bright Title", title: TitleKey(kind: .movie, id: 12))
            let view = NSHostingView(rootView: MacWideCard(pictures: pictures, tile: tile, box: box, page: 1440))
            let bounds = CGRect(origin: .zero, size: box)
            let window = NSWindow(contentRect: bounds, styleMask: [.borderless], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = view
            window.orderBack(nil)
            window.display()
            defer { window.orderOut(nil) }
            for _ in 0..<40 {
                if Set(pictures.wants.map(\.url)) == wanted { break }
                try await Task.sleep(for: .milliseconds(20))
            }
            try await Task.sleep(for: .milliseconds(80))
            XCTAssertEqual(Set(pictures.wants.map(\.url)), wanted)
            XCTAssertEqual(pictures.wants.count, wanted.count)
            let frame = try XCTUnwrap(CGWindowListCreateImage(.null, .optionIncludingWindow,
                                                              CGWindowID(window.windowNumber), .boundsIgnoreFraming))
            let bitmap = NSBitmapImageRep(cgImage: frame)
            let bright = (0..<bitmap.pixelsHigh).contains { y in
                (0..<bitmap.pixelsWide / 2).contains { x in
                    (bitmap.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB)?.brightnessComponent ?? 0) > 0.75
                }
            }
            XCTAssertEqual(bright, name, "lettering after the picture port answers for \(wanted)")
        }
    }

    func testWideCardGeometryMatchesTheWebsiteStylesheet() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let css = try String(contentsOf: root.appendingPathComponent("apps/web/style.css"), encoding: .utf8)
        let start = try XCTUnwrap(css.range(of: ".card-told {")).lowerBound
        let end = try XCTUnwrap(css.range(of: ".hero-img {")).lowerBound
        let card = css[start..<end]
        let layout = MacWideCardLayout(box: CGSize(width: 200, height: 112.5), page: 1440, hasBadge: false)
        XCTAssertEqual(layout.side, 10)
        XCTAssertEqual(layout.foot, 10)
        XCTAssertEqual(layout.logo.width, 108)
        XCTAssertEqual(layout.logo.height, 34.85, accuracy: 0.001)
        XCTAssertEqual(layout.font, 15.84, accuracy: 0.001)
        XCTAssertEqual(layout.line, 19.008, accuracy: 0.001)
        let inset = Int(MacWideCardLayout.inset * 100)
        XCTAssertTrue(card.contains("padding: 0 \(inset)% \(inset)%"))
        XCTAssertTrue(card.contains("padding-bottom: \(Int(MacWideCardLayout.badgeInset))px"))
        let vw = String(format: "%.1f", MacWideCardLayout.fontShare * 100)
        XCTAssertTrue(card.contains("font-size: clamp(\(Int(MacWideCardLayout.minimumFont))px, \(vw)vw, \(Int(MacWideCardLayout.maximumFont))px); font-weight: \(MacWideCardLayout.weight); line-height: \(MacWideCardLayout.lineRatio)"))
        XCTAssertTrue(card.contains("-webkit-line-clamp: \(MacWideCardLayout.lines)"))
        XCTAssertEqual(MacWideCardLayout.shade.map(\.location), [0, 0.1667, 0.3333, 0.5])
        XCTAssertTrue(card.contains("/ 80%), rgb(from var(--background) r g b / 60%) 16.67%, rgb(from var(--background) r g b / 20%) 33.33%, transparent 50%"))
    }

    func testChosenLetteringUsesItsPhysicalBoxAndTheSmallestFillingWidth() throws {
        var art = CardArt()
        art.images = [
            Contract.Image(role: .backdrop, url: "picture", width: 780),
            Contract.Image(role: .logo, url: "small", width: 92),
            Contract.Image(role: .logo, url: "medium", width: 185),
            Contract.Image(role: .logo, url: "large", width: 500),
        ]
        art.left = 600
        art.top = 55
        art.wide = 300
        art.high = 200
        let box = CGSize(width: 256, height: 144)
        XCTAssertEqual(MacCardRequests.logoRect(art, in: box).minX, 153.6, accuracy: 0.001)
        XCTAssertEqual(MacCardRequests.logoRect(art, in: box).minY, 7.92, accuracy: 0.001)
        XCTAssertEqual(try XCTUnwrap(MacCardRequests(art, box: box, scale: 1)).lettering.url, "medium")
        XCTAssertEqual(try XCTUnwrap(MacCardRequests(art, box: box, scale: 2)).lettering.url, "large")
    }
}
