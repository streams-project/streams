#if canImport(UIKit)
import Contract
import Observation
import Ports
import SwiftUI
import XCTest

@testable import SurfacesTV

@Observable
private final class Walk {
    var at = 0
}

private struct Walked: SwiftUI.View {
    let shell: Shell
    let store: DetailStore
    let section: Contract.Section
    let walk: Walk

    var body: some SwiftUI.View {
        OpenRow(shell: shell, words: [:], store: store, section: section, at: walk.at)
    }
}

/// A viewer scrubbing along a row is not asking about the titles that go past.
@MainActor
final class RowReadingTests: XCTestCase {
    func testFifteenQuickStepsAskForTheTitleTheyStopOn() throws {
        let section = Contract.Section.with { section in
            section.tiles = (0..<20).map { index in
                Tile.with { $0.title = try! TitleKey("movie:\(index + 1)"); $0.name = "Title \(index)" }
            }
        }
        let shell = SettingsShell()
        let walk = Walk()
        let host = UIHostingController(rootView: Walked(shell: shell, store: DetailStore(), section: section, walk: walk))
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        func wait(_ seconds: TimeInterval) {
            host.view.layoutIfNeeded()
            RunLoop.current.run(until: Date().addingTimeInterval(seconds))
        }
        wait(0.05)

        for _ in 0..<15 {
            walk.at += 1
            wait(0.05)
        }
        wait(0.6)

        let read = shell.asked.filter { $0.hasPrefix("/v1/titles/") }
        XCTAssertTrue(read.count <= 2, "\(read.count) titles asked about: \(read)")
        XCTAssertEqual(read.last, "/v1/titles/movie/16", "the title stopped on was not asked about")
        window.isHidden = true
    }
}
#endif
