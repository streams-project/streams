#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesPhone

/// The size the viewer asked the system to set text at, and what it does to the app's own words.
@MainActor
final class TextSizeTests: XCTestCase {
    override func tearDown() async throws { BrandFont.asked = 1 }

    private func asked(at size: DynamicTypeSize) -> CGFloat {
        BrandFont.asked = 1
        let shell = AnsweringShell()
        shell.seen.words = phoneWords
        shell.seen.language = "en"
        _ = heard(Phone(shell: shell).environment(\.dynamicTypeSize, size), size: CGSize(width: 393, height: 852))
        return BrandFont.asked
    }

    func testTheAppFollowsTheSystemsTextSize() {
        XCTAssertEqual(asked(at: .large), 1, accuracy: 0.01)
        XCTAssertLessThan(asked(at: .xSmall), 1)
        XCTAssertGreaterThan(asked(at: .xxxLarge), 1.2)
        XCTAssertEqual(asked(at: .accessibility5), askedMost, accuracy: 0.01)
    }

    func testAHeadingGainsThePointsAPagesWordsDo() {
        BrandFont.asked = 1.5
        let words = BrandFont.drawn(17) - 17 * BrandFont.scale
        XCTAssertEqual(BrandFont.drawn(34) - 34 * BrandFont.scale, words, accuracy: 0.01)
        XCTAssertEqual(BrandFont.drawn(12), 18 * BrandFont.scale, accuracy: 0.01)
    }

    func testABoxGrowsWithItsWordsAndNeverShrinks() {
        BrandFont.asked = 1.5
        XCTAssertGreaterThan(grown(48), 48)
        BrandFont.asked = 0.8
        XCTAssertEqual(grown(48), 48)
    }

    func testAFilmsWordsKeepTheirOwnSize() {
        for asked in [CGFloat(0.8), 1, 1.3, askedMost] {
            BrandFont.asked = asked
            for size in [CGFloat(11), 17, 24, 40] {
                XCTAssertEqual(BrandFont.drawn(BrandFont.fixed(size)), size * BrandFont.scale, accuracy: 0.01)
            }
        }
    }

    func testAMarksWordsStopGrowing() {
        BrandFont.asked = askedMost
        XCTAssertEqual(BrandFont.drawn(capped(11)), 11 * 1.15 * BrandFont.scale, accuracy: 0.01)
        BrandFont.asked = 1
        XCTAssertEqual(capped(11), 11)
    }
}
#endif
