import Contract
import XCTest

@testable import SurfacesTV

final class LibraryStateTests: XCTestCase {
    func testRankComesFromARankBadge() throws {
        let title = try TitleKey("movie:42")
        var tile = Tile.with { $0.title = title; $0.name = "Test title" }
        XCTAssertNil(rankOf(tile))
        tile.badges = [.with { $0.kind = .new; $0.rank = 9 }]
        XCTAssertNil(rankOf(tile))
        tile.badges.append(.with { $0.kind = .ranked; $0.rank = 4 })
        XCTAssertEqual(rankOf(tile), 4)
    }

    func testBarOnlyWalksControlsThatArePresent() {
        XCTAssertEqual(barStep(searchTab, .left, tabs: 0), whoTab)
        XCTAssertEqual(barStep(searchTab, .right, tabs: 0), bellTab)
        XCTAssertEqual(barStep(bellTab, .left, tabs: 0), searchTab)
        XCTAssertNil(barStep(bellTab, .right, tabs: 0))
        XCTAssertEqual(barStep(searchTab, .right, tabs: 6), 0)
        XCTAssertEqual(barStep(5, .right, tabs: 6), bellTab)
        XCTAssertEqual(barStep(bellTab, .left, tabs: 6), 5)
        XCTAssertNil(barStep(5, .right, tabs: 6, bell: false))
        XCTAssertNil(barStep(searchTab, .right, tabs: 0, bell: false))
    }

    func testPairingNeedsAWaitingStateWithACode() {
        var view = DeviceSignInView.with { $0.state = .waiting }
        XCTAssertNil(pairingCode(view))
        view.userCode = ""
        XCTAssertNil(pairingCode(view))
        view.userCode = "DEMO12"
        XCTAssertEqual(pairingCode(view), "DEMO12")
        view.state = .expired
        XCTAssertNil(pairingCode(view))
    }

    @MainActor
    func testSearchResultsBelongToTheQueryThatProducedThem() async throws {
        let state = SearchState()
        let title = try TitleKey("movie:42")
        let tile = Tile.with { $0.title = title; $0.name = "Test title" }
        state.text = "one"
        let first = state.nextSearchGeneration()
        state.landedResults(generation: first, tiles: [tile])
        XCTAssertEqual(state.visibleResults, [tile])

        state.text = "two"
        XCTAssertEqual(state.visibleResults, [])
        let second = state.nextSearchGeneration()
        state.landedResults(generation: first, tiles: [tile])
        XCTAssertFalse(state.querySettled)

        state.landedResults(generation: second, tiles: [])
        XCTAssertTrue(state.querySettled)
        XCTAssertFalse(state.requestFailed)
        XCTAssertEqual(state.visibleResults, [])

        let retry = state.nextSearchGeneration()
        state.landedResults(generation: retry, tiles: nil)
        XCTAssertTrue(state.querySettled)
        XCTAssertTrue(state.requestFailed)
    }
}
