#if canImport(UIKit)
import Contract
import Ports
import SwiftUI
import XCTest

@testable import SurfacesTV

/// A title begun and not wanted is taken out of Continue Watching from its own page.
@MainActor
final class RemoveFromRowTests: XCTestCase {
    private func open(begun: Bool) throws -> (SettingsShell, Stage, TitleKey) {
        let shell = SettingsShell()
        shell.seen.words = ["row.continue.remove": "Remove from row"]
        let film = try TitleDetail.with {
            $0.title = try TitleKey("movie:1")
            $0.name = "Lantern Hill"
            if begun { $0.resume = Resume.with { $0.positionS = 600 } }
        }
        shell.seen.detail = film
        shell.seen.route = RouteTarget(target: .title, title: film.title)
        return (shell, Stage(TitlePage(shell: shell, seen: shell.seen)), film.title)
    }

    private func offered(_ stage: Stage) -> Bool {
        stage.said.contains { $0.contains("Remove from row") }
    }

    func testATitlePartlyWatchedCanBeRemovedFromItsRow() throws {
        let (shell, stage, title) = try open(begun: true)
        XCTAssertTrue(offered(stage), "there is no line to remove it: \(stage.said)")
        // Play, My List, then the line.
        try stage.press(.down, .down, .ok)
        let hidden = shell.acted.compactMap { action -> TitleKey? in
            guard case let .command(what)? = action.action, case let .hide(hide)? = what.command.command else { return nil }
            return hide.title
        }
        XCTAssertEqual(hidden, [title])
        stage.settle()
        XCTAssertFalse(offered(stage), "the line is still offered")
    }

    func testATitleNeverBegunOffersNoSuchLine() throws {
        let (_, stage, _) = try open(begun: false)
        XCTAssertFalse(offered(stage))
    }
}
#endif
