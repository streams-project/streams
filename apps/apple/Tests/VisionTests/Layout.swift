#if canImport(UIKit)
import CoreGraphics
import XCTest

@testable import SurfacesVision

/// The rules the window's layout keeps at every width a viewer can drag it to.
final class LayoutTests: XCTestCase {
    private let pages = stride(from: windowLeast.width, through: 3000, by: 1).map { Page($0) }

    func testTilesAndGuttersFillTheContentBoxExactly() {
        for page in pages {
            let filled = CGFloat(page.across) * page.tile.width + CGFloat(page.across - 1) * gutter + 2 * page.edge
            XCTAssertEqual(filled, page.width, accuracy: 0.001, "at \(page.width) pt the row fills \(filled) pt")
        }
    }

    func testATileIsNeverTooSmallToLookAt() {
        for page in pages {
            XCTAssertGreaterThanOrEqual(page.tile.width, Reach.tileFloor, "at \(page.width) pt")
        }
    }

    /// One more card would be under the floor, so the row never leaves room for one.
    func testARowHoldsAsManyTilesAsFit() {
        for page in pages {
            let count = CGFloat(page.across + 1)
            XCTAssertLessThan((page.inner - (count - 1) * gutter) / count, Reach.tileFloor, "at \(page.width) pt")
        }
    }

    func testAWiderWindowNeverShowsMuchLess() {
        var last = 1
        for page in pages {
            // The edges grow with the window, so only the count is held, not each card.
            XCTAssertGreaterThanOrEqual(page.across, last, "the window grew to \(page.width) pt and a row lost a card")
            last = page.across
        }
    }

    func testATileIsSixteenByNine() {
        for page in pages {
            XCTAssertEqual(page.tile.width / page.tile.height, 16.0 / 9.0, accuracy: 0.02, "at \(page.width) pt")
        }
    }

    func testTheWindowOpensOnFourCards() {
        XCTAssertEqual(Page(windowWide).across, 4)
        XCTAssertEqual(Page(windowLeast.width).across, 2, "the smallest window no longer shows two cards")
    }

    /// The numeral and the poster together are one card wide, so a Top 10 row keeps the columns.
    func testARankedPosterLeavesRoomForItsNumeral() {
        for page in pages {
            XCTAssertGreaterThanOrEqual(page.tile.width - page.poster.width, 80, "at \(page.width) pt")
            XCTAssertEqual(page.poster.width / page.poster.height, 2.0 / 3.0, accuracy: 0.02)
        }
    }

    /// The hero fills the top edge-to-edge and leaves the first row's cards clearly visible at opening size.
    func testTheHeroLeavesTheNextRowInSight() {
        let page = Page(windowWide, windowHigh)
        XCTAssertEqual(page.hero.width, page.width, "the hero does not bleed to both window edges")
        let rowBottom = page.hero.height + 12 + (page.of(32) * 1.3).rounded() + titleGap + page.tile.height
        XCTAssertLessThanOrEqual(rowBottom, page.height - 24, "the first row's cards do not show clearly under the hero")
    }

    func testHomeKeepsTheWideStoryAndTheNextHeadingClear() {
        let page = Page(windowWide, windowHigh)
        XCTAssertGreaterThanOrEqual(page.heroStory, 570, "The synopsis should fit across the shaded side")
        let heading = page.of(32) * 1.2
        let next = page.hero.height + 12 + heading + titleGap + page.tile.height + rowGap
        XCTAssertTrue(next >= page.height || next + heading <= page.height, "Only part of the next heading fits")
    }

    /// The lettering has one box, whatever arrives in it, and it stays inside the card.
    func testTheLetteringBoxStaysInsideTheCard() {
        for page in pages {
            let layout = WideCardLayout(page.tile)
            XCTAssertLessThan(layout.logo.width + 2 * layout.side, page.tile.width)
            XCTAssertLessThan(layout.logo.height + 2 * layout.side, page.tile.height)
        }
    }
}
#endif
