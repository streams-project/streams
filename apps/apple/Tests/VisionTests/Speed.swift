#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// What a page costs, counted instead of timed: this module has never run on the headset, and a time
/// taken on another computer says nothing about it.
@MainActor
final class SpeedTests: XCTestCase {
    /// A Home of forty rows of twenty asks only for what stands in the window and just past it.
    func testALongHomeAsksOnlyForThePicturesNearTheWindow() {
        let shell = aBrowsingShell()
        shell.seen.screen = Contract.Screen.with {
            $0.name = .home
            $0.sections = (0..<40).map { row in
                section("r\(row)", "Row \(row)", .row, (0..<20).map { tile("T\(row).\($0)", "movie:\(1000 + row * 20 + $0)") })
            }
        }
        _ = heard(Browse(shell: shell, seen: shell.seen, store: DetailStore()), size: aWindow, settle: 1.5)
        let asked = shell.shown.asked.count
        print("a Home of 800 cards asked for", asked, "pictures")
        XCTAssertGreaterThan(asked, 8, "the page did not draw, so this proves nothing")
        XCTAssertLessThan(asked, 80, "cards far outside the window were built")
        let widths = Set(shell.shown.asked.map(\.wide))
        print("asked at", widths, "pixels wide for a card", aPage.tile.width, "points wide")
        XCTAssertTrue(
            widths.allSatisfy { $0 > 0 && CGFloat($0) <= (aPage.tile.width * UIScreen.main.scale).rounded(.up) + 1 },
            "a picture was asked for larger than it is drawn: \(widths)"
        )
    }

    /// A page that draws twice while it opens still asks the server once, and both callers receive the title.
    func testATitleAskedForTwiceAtOnceIsReadOnce() async throws {
        let shell = NoShell()
        let expected = aTitle(series: false)
        let bytes = try expected.serializedData()
        shell.askHandler = { _, reply in
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { reply(200, bytes) }
        }
        let store = DetailStore()
        async let one = detailOf(shell, store, expected.title)
        async let two = detailOf(shell, store, expected.title)
        let (first, second) = await (one, two)
        XCTAssertEqual(first?.name, expected.name)
        XCTAssertEqual(second?.name, expected.name)
        XCTAssertEqual(shell.asks, ["/v1/titles/movie/102"])
    }
}
#endif
