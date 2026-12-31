#if canImport(UIKit)
import SwiftUI
import SurfacesShared
import XCTest

@testable import SurfacesTV

/// Numbers that were derived from a measurement rather than measured. Each test here states the
/// derivation and checks the number against it, so a number that was transcribed by hand cannot
/// quietly drift from the reason it has that value. Pinning a derived number to itself would prove
/// nothing.
final class NumbersTests: XCTestCase {
    /// The read of the rest of a page starts `readNear` rows from the end.
    ///
    /// Derivation (`browse/Browse.swift` and the band in
    /// `notes/netflix-reference/tv/00-netflix-on-the-tv-measured.md` section 6b, "next row title
    /// 948-978, next row tiles from 998 with 82 px visible"): a row screen always shows exactly one
    /// row under the focused one, and `Browse.swift` draws that row from `focus.row + 1`. The window
    /// has to cover the focused row and every row the viewer can already see under it, so it is
    /// one plus the number of rows drawn below the focus.
    func testTheReadWindowCoversTheRowsTheViewerCanAlreadySee() {
        XCTAssertEqual(rowsBelowFocus, 1, "the surface draws one row under the focus")
        XCTAssertEqual(readNear, rowsBelowFocus + 1, "the window is the focused row plus the rows under it")
    }

    func testThePlaceIsDrawnInTheSameFiguresInEveryLanguage() {
        let before = Speaking.digits
        defer { Speaking.digits = before }
        for digits in ["latn", "arab", "arabext"] {
            Speaking.digits = digits
            XCTAssertEqual((1...10).map(rankFigures), ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], digits)
        }
    }

    func testThePlaceIsWholeAndIsNotWrittenBackwardsRightToLeft() {
        // The gutter and the height the row gives a numeral.
        let box = CGRect(x: 0, y: 0, width: 146.ref, height: 219.ref)
        for rank in 1...10 {
            let plain = RankShape(figures: rankOutline(rank), turned: false)
            let turned = RankShape(figures: rankOutline(rank), turned: true)
            XCTAssertEqual(plain.layoutDirectionBehavior, .fixed, "the page would turn the figure over")
            let on = plain.path(in: box), off = turned.path(in: box)
            let ink = on.boundingRect, there = off.boundingRect
            XCTAssertGreaterThan(ink.minX, 0, "\(rank) is cut")
            XCTAssertEqual(ink.height, 214.ref, accuracy: 0.5, "\(rank)")
            XCTAssertEqual(there.minX, 2.5.ref, accuracy: 0.5, "\(rank)")
            XCTAssertEqual(there.width, ink.width, accuracy: 0.1, "\(rank)")
            // The same drawing further along, and not its reflection.
            let moved = on.applying(CGAffineTransform(translationX: there.minX - ink.minX, y: 0))
            XCTAssertEqual(moved.currentPoint?.x ?? -1, off.currentPoint?.x ?? -2, accuracy: 0.1, "\(rank)")
        }
    }

    /// The treatment box on a focused row card.
    ///
    /// Derivation (`browse/Rows.swift`): no measurement gives a size for the treatment on a focused
    /// still, so the box is this surface's own hero box scaled down by the width the card has against
    /// the width the hero has, in one ratio both ways so the box the treatment is fitted into keeps
    /// its shape. A box scaled by one ratio has the shape of the box it came from, which a pair of
    /// rounded numbers does not.
    func testTheTreatmentBoxKeepsTheHeroBoxShape() {
        XCTAssertEqual(openMarkScale, openWide / heroWide, "the ratio is the card's width against the hero's")
        XCTAssertEqual(openMarkWide, heroMark.width * openMarkScale, accuracy: 0.001)
        XCTAssertEqual(openMarkHigh, heroMark.height * openMarkScale, accuracy: 0.001)
        XCTAssertEqual(
            openMarkWide / openMarkHigh,
            heroMark.width / heroMark.height,
            accuracy: 0.001,
            "one ratio both ways means the scaled box has the hero box's shape"
        )
    }

    /// The hero's own width is the page less its two margins, not a number of its own.
    func testTheHeroIsThePageLessItsMargins() {
        XCTAssertEqual(heroWide, pageWide - 2 * pageEdge)
    }
}
#endif
