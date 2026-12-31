#if canImport(UIKit)
import Contract
import Ports
import SwiftUI
import XCTest

@testable import SurfacesTV

/// A player that plays nothing.
final class NoFilm: Player {
    func command(_ given: DriverCommand) {}
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { UIView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
}

/// A viewer says something is wrong with what is playing, without leaving it.
@MainActor
final class ReportTests: XCTestCase {
    private func open(status: Int, members: Int = 1, rtl: Bool = false) throws -> (SettingsShell, Stage) {
        Speaking.digits = "latn"
        let shell = SettingsShell()
        shell.film = NoFilm()
        shell.change = { _, _ in (status, Data()) }
        shell.seen.words = [
            "report.problem": "Report a problem", "report.sent": "Thanks", "problem-failed": "Something went wrong",
            "settings.playback": "Playback", "player.audio": "Audio", "player.subtitles": "Subtitles", "player.other": "Other",
        ]
        shell.seen.profiles = (0..<members).map { _ in Profile.with { $0.id = "p1"; $0.name = "Ada" } }
        shell.seen.rtl = rtl
        shell.seen.positionMs = 61_250
        shell.seen.lengthMs = 634_000
        shell.seen.play = PlayView(state: .paused, title: try TitleKey("tv:102"))
        shell.seen.play?.episode = EpisodeRef(episode: 3, season: 1)
        // The player keeps left to right in every language, as the app holds it.
        return (shell, Stage(Watch(shell: shell, seen: shell.seen).environment(\.layoutDirection, .leftToRight)))
    }

    /// From the bar, past the ratings, to the flag at the end of the top row.
    private func openReport(_ stage: Stage) throws {
        try stage.press(.up, .up, .right, .right, .ok)
    }

    private func says(_ stage: Stage, _ word: String) -> Bool { stage.said.contains { $0.contains(word) } }

    func testTheKindChosenIsSentWithWhereTheFilmWas() throws {
        let (shell, stage) = try open(status: 204)
        try openReport(stage)
        XCTAssertTrue(says(stage, "Report a problem"), "\(stage.said)")
        try stage.press(.down, .ok)
        stage.settle()
        XCTAssertEqual(shell.sent, ["POST /v1/reports"])
        let report = try Report(serializedBytes: shell.bodies.first ?? Data())
        XCTAssertEqual(report.code, "viewer_audio")
        XCTAssertEqual(report.detail, "title=tv:102 episode=1x3 at_ms=61250 state=paused")
        XCTAssertTrue(report.build.hasPrefix("tvos "), report.build)
        XCTAssertTrue(says(stage, "Thanks"), "\(stage.said)")
        try stage.press(.ok)
        XCTAssertFalse(says(stage, "Thanks"))
        XCTAssertEqual(shell.acted, [])
    }

    func testAReportTheServerRefusesIsNotThankedFor() throws {
        let (_, stage) = try open(status: 500)
        try openReport(stage)
        try stage.press(.ok)
        stage.settle()
        XCTAssertTrue(says(stage, "Something went wrong"), "\(stage.said)")
        XCTAssertFalse(says(stage, "Thanks"))
    }

    func testBackClosesTheReportAndStaysInThePlayerAndTheArrowsNeverSeek() throws {
        let (shell, stage) = try open(status: 204)
        try openReport(stage)
        try stage.press(.left, .right, .back)
        XCTAssertFalse(says(stage, "Other"), "the report is still open: \(stage.said)")
        XCTAssertEqual(shell.acted, [])
        XCTAssertEqual(shell.sent, [])
    }

    func testInARightToLeftLanguageTheReportIsReadThatWay() throws {
        let (_, stage) = try open(status: 204, rtl: true)
        try openReport(stage)
        let heading = try XCTUnwrap(stage.found.first { $0.label == "Report a problem" }, "\(stage.said)")
        let line = try XCTUnwrap(stage.found.first { $0.label == "Playback" }, "\(stage.said)")
        XCTAssertGreaterThan(heading.frame.midX, line.frame.midX, "the heading begins on the left")
    }

    func testAViewerWhoIsNoMemberIsOfferedNoFlag() throws {
        let (shell, stage) = try open(status: 204, members: 0)
        try openReport(stage)
        XCTAssertFalse(says(stage, "Report a problem"), "\(stage.said)")
        XCTAssertEqual(shell.sent, [])
    }
}
#endif
