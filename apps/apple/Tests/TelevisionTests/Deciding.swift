import XCTest

@testable import SurfacesTV

final class DecidingTests: XCTestCase {
    func testBackPutsTheControlsAwayBeforeItLeavesTheFilm() {
        XCTAssertEqual(playerBack(blocked: false, paused: false, shown: true, onBar: false), .hideControls)
        XCTAssertEqual(playerBack(blocked: false, paused: false, shown: true, onBar: true), .leave)
        XCTAssertEqual(playerBack(blocked: false, paused: false, shown: false, onBar: true), .leave)
        // Paused controls do not go away, and a failure or a question has only one way back.
        XCTAssertEqual(playerBack(blocked: false, paused: true, shown: true, onBar: false), .leave)
        XCTAssertEqual(playerBack(blocked: true, paused: false, shown: true, onBar: false), .leave)
    }

    func testAFilmThatWillNotPlayOffersTryAgainFirstAndBackBesideIt() {
        XCTAssertEqual(failedMove(.tryAgain, left: false, right: true), .leave)
        XCTAssertEqual(failedMove(.leave, left: false, right: true), .leave)
        XCTAssertEqual(failedMove(.leave, left: true, right: false), .tryAgain)
        XCTAssertEqual(failedMove(.leave, left: false, right: false), .leave)
    }

    func testALiveStreamIsNotSought() {
        XCTAssertNil(seekAim(from: 5_000, by: 10_000, length: 0, live: true))
        XCTAssertEqual(seekAim(from: 5_000, by: -10_000, length: 60_000, live: false), 0)
        XCTAssertEqual(seekAim(from: 55_000, by: 10_000, length: 60_000, live: false), 60_000)
        XCTAssertEqual(seekAim(from: 5_000, by: 10_000, length: 0, live: false), 15_000)
    }

    func testYellowIsYellowHoweverAnotherAppWroteIt() {
        for yellow in ["#ffff00", "#FFD54F", "yellow"] { XCTAssertTrue(isYellow(yellow), yellow) }
        XCTAssertFalse(isYellow("#ffffff"))
    }

    func testAPinIsCalledWrongOnlyWhenTheServerSaysItIs() {
        XCTAssertEqual([0, 403, 429, 500].map { pinRefusal($0) }, ["error.no_server", "error.pin_wrong", "error.rate_limited", "error.try_again"])
        XCTAssertEqual([0, 403].map { pinRefusal($0, wrong: "error.sign_in") }, ["error.no_server", "error.sign_in"])
    }
}
