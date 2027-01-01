#if canImport(UIKit)
import Contract
import Ports
import SwiftUI
import XCTest

@testable import SurfacesTV

/// Another episode is chosen from the player, over the one that is playing.
@MainActor
final class PlayerEpisodesTests: XCTestCase {
    private func open(rtl: Bool = false) throws -> (SettingsShell, Stage) {
        Speaking.digits = "latn"
        let shell = SettingsShell()
        shell.film = NoFilm()
        shell.seen.words = [
            "title.episodes": "Episodes", "title.episode": "Episode {n}",
            "title.season.number": "Season {n}", "title.episodes.count": "{n} episodes",
        ]
        shell.seen.rtl = rtl
        shell.seen.positionMs = 61_250
        shell.seen.lengthMs = 634_000
        shell.seen.play = PlayView(state: .playing, title: try TitleKey("tv:102"))
        shell.seen.play?.episode = EpisodeRef(episode: 1, season: 1)
        let key = try TitleKey("tv:102")
        shell.seen.detail = TitleDetail.with {
            $0.title = key
            $0.name = "Lantern Hill"
            $0.seasons = [SeasonSummary.with { $0.number = 1; $0.episodeCount = 2 }]
        }
        let season = Season.with {
            $0.episodes = [
                Episode.with { $0.number = 1; $0.name = "The Door" },
                Episode.with { $0.number = 2; $0.name = "The Stair" },
            ]
        }
        shell.answers["/v1/titles/tv/102/seasons/1"] = try season.serializedBytes()
        // The player keeps left to right in every language, as the app holds it.
        let stage = Stage(Watch(shell: shell, seen: shell.seen).environment(\.layoutDirection, .leftToRight))
        return (shell, stage)
    }

    /// From the bar to the top row, past Back and Start Over to Episodes.
    private func browse(_ stage: Stage) throws {
        try stage.press(.up, .right, .right, .ok)
        stage.settle()
    }

    private func says(_ stage: Stage, _ word: String) -> Bool { stage.said.contains { $0.contains(word) } }

    func testAnotherEpisodeTakesThePlaceOfTheOnePlaying() throws {
        let (shell, stage) = try open()
        try browse(stage)
        XCTAssertEqual(shell.acted, [.pause(ActionPause())])
        XCTAssertTrue(says(stage, "The Stair"), "the episodes are not shown: \(stage.said)")
        try stage.press(.down, .ok)
        XCTAssertEqual(shell.swapped, ["/watch/tv/102/1/2"])
        XCTAssertEqual(shell.went, [])
    }

    func testBackReturnsToTheFilmAndPlaysItOn() throws {
        let (shell, stage) = try open()
        try browse(stage)
        try stage.press(.back)
        XCTAssertFalse(says(stage, "The Stair"), "the episodes are still shown: \(stage.said)")
        XCTAssertEqual(shell.acted, [.pause(ActionPause()), .unpause(ActionUnpause())])
        XCTAssertEqual(shell.swapped, [])
    }

    func testTheEpisodeAlreadyPlayingIsGoneBackToAndNotStartedAgain() throws {
        let (shell, stage) = try open()
        try browse(stage)
        try stage.press(.ok)
        XCTAssertFalse(says(stage, "The Stair"), "the episodes are still shown: \(stage.said)")
        XCTAssertEqual(shell.acted, [.pause(ActionPause()), .unpause(ActionUnpause())])
        XCTAssertEqual(shell.swapped, [])
    }

    func testInARightToLeftLanguageTheEpisodesAreReadThatWay() throws {
        let (shell, stage) = try open(rtl: true)
        try browse(stage)
        // Right is towards the start of the line, where the seasons are; Down stays among them.
        try stage.press(.right, .down, .ok)
        XCTAssertEqual(shell.swapped, [])
        XCTAssertTrue(says(stage, "The Stair"), "\(stage.said)")
    }
}
#endif
