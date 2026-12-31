#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// Whether a viewer could actually look at the things on these screens.
///
/// This is the test the other two surfaces have no equivalent of, because neither has the problem.
/// On a television the app knows what is focused and draws an outline around it; on a phone a
/// finger lands where it is put. Here the system aims at whatever the eye is pointing at, the app
/// is never told where that is, and a target slightly too small does not fail visibly -- it fails
/// as the viewer looking at a thing and nothing happening. So "big enough" is not a detail of
/// styling, it is the only guarantee this surface can give, and it is read off the frames the
/// layout really produced rather than argued from the code.
///
/// Every size here comes from the accessibility tree, which is the only place a test can ask a
/// laid-out SwiftUI view what size it came out -- the reason `Tests/Heard` carries a frame at all.
/// That those frames are the control's and not its ink is itself something that had to be made
/// true: see the `accessibility` content shape in `app/Reach.swift`.
@MainActor
final class ReachTests: XCTestCase {
    /// Every control of a part, measured, with the count asserted first.
    ///
    /// The count comes first deliberately. A part that reached a reader as nothing at all would
    /// satisfy "every control is big enough" with no controls, which is exactly how a harness
    /// passes while proving nothing: a fix committed this week passed only because its harness
    /// reported a zero status-bar inset. So too few controls fails here, by name, before anything
    /// is measured.
    private func check(_ name: String, _ found: [Heard], least: Int) {
        let controls = found.filter(\.isButton)
        XCTAssertGreaterThanOrEqual(
            controls.count, least,
            "\(name) reached a reader with \(controls.count) controls, so measuring them proves nothing"
        )
        for control in controls {
            print("\(name) control:", control.label, control.frame.size)
            XCTAssertGreaterThanOrEqual(
                min(control.frame.width, control.frame.height), Reach.target,
                "\(name): \(control.label.replacingOccurrences(of: "\n", with: " ")) came out "
                    + "\(control.frame.size), under the minimum"
            )
        }
    }

    func testEveryControlOnTheBarAndTheTopIsBigEnoughToLookAt() {
        check("Bar", heardAtLeast(aBar(), 4), least: 4)
        check("Top", heardAtLeast(aTop(aBrowsingShell()), 2), least: 2)
    }

    func testEveryControlOnTheHeroIsBigEnoughToLookAt() {
        let shell = aBrowsingShell()
        let found = heardWhenDrawn(aHero(shell), shell, pictures: 1)
        check("Hero", found, least: 2)
        XCTAssertGreaterThanOrEqual(saying(found, "Play")?.frame.width ?? 0, 130)
        XCTAssertGreaterThanOrEqual(saying(found, "More Info")?.frame.width ?? 0, 180)
    }

    /// The title page's buttons and its three reactions. The reactions are where the small controls
    /// are: pictures with no words on them, which is the shape a target is most often too small in.
    func testEveryControlOnTheTitlePagePartsIsBigEnoughToLookAt() {
        check("TitleMenu", heardAtLeast(aTitleMenu(saved: false), 3), least: 3)
        check(
            "Reactions",
            heardAtLeast(Reactions(words: visionWords, chosen: .up, pick: { _ in }), 3),
            least: 3
        )
    }

    /// No two controls sit closer together than the guidance allows between their centres.
    ///
    /// Stated as its own test although the size rule implies it, because the implication holds only
    /// while both neighbours really are at least the minimum across -- which is the other test, and
    /// which a later change could break in one place without breaking the other. A gaze that cannot
    /// separate two targets lands on whichever the system guesses, and the viewer cannot correct it.
    func testNoTwoControlsAreCloserThanTheGuidanceAllows() {
        let parts: [(String, [Heard])] = [
            ("Bar", heardAtLeast(aBar(), 4)),
            ("TitleMenu", heardAtLeast(aTitleMenu(saved: false), 3)),
            ("Reactions", heardAtLeast(Reactions(words: visionWords, chosen: nil, pick: { _ in }), 3)),
        ]
        for (name, found) in parts {
            let controls = found.filter(\.isButton)
            XCTAssertGreaterThanOrEqual(controls.count, 3, "\(name): too few controls to measure anything")
            for (index, one) in controls.enumerated() {
                for other in controls[(index + 1)...] {
                    let apart = hypot(one.frame.midX - other.frame.midX, one.frame.midY - other.frame.midY)
                    XCTAssertGreaterThanOrEqual(
                        apart, Reach.between,
                        "\(name): \(one.label) and \(other.label) have their centres \(apart) pt apart"
                    )
                }
            }
        }
    }

    /// A control given a word too short to fill the minimum on its own is grown until it does.
    ///
    /// The minimum is set on the layout and not on the hit area alone, which is the decision in
    /// `Reach.swift` worth holding: the system draws its highlight over the shape the view hands
    /// it, so an invisible margin would light up as part of the control. Asked of a single letter,
    /// which is the smallest a word can be, and of both ways a control can get its words.
    func testAControlTooSmallForItsWordsIsGrown() {
        var cases: [(String, [Heard])] = [
            ("gathered", heardAtLeast(Text("A").reachable(), 1)),
            ("button", heardAtLeast(Button {} label: { Icon("icon_play", 18) }.buttonStyle(.plain).reachable(says: "Play"), 1)),
        ]
        #if !targetEnvironment(macCatalyst)
        // On a Mac a picture that is not a control reaches a reader as nothing (2026-12-31), so the
        // bare one is asked of the simulator only; the button above is how the app draws it.
        cases.append(("labelled", heardAtLeast(Icon("icon_play", 18).reachable(says: "Play"), 1)))
        #endif
        for (name, found) in cases {
            XCTAssertEqual(found.count, 1, "\(name): one control should read as one thing")
            guard let box = found.first?.frame else { return XCTFail("\(name): no control at all") }
            XCTAssertGreaterThanOrEqual(box.width, Reach.target, "\(name): left \(box.width) pt wide")
            XCTAssertGreaterThanOrEqual(box.height, Reach.target, "\(name): left \(box.height) pt tall")
        }
    }

    /// A tile is at least twice the minimum tall, which is where ``Reach/tileFloor`` comes from,
    /// and is exactly the width the window rule says it should be.
    ///
    /// Asked of the tile the layout really produces at this surface's own window size rather than
    /// of the constant, so `Sizes.swift`'s arithmetic and `Rows.swift`'s drawing have to agree.
    func testATileClearsTwiceTheMinimumAndMatchesTheRule() {
        let shell = aBrowsingShell()
        let found = heardWhenDrawn(aTile(shell), shell, pictures: 1)
        guard let drawn = found.first(where: \.isButton) else {
            return XCTFail("no tile a reader can reach")
        }
        XCTAssertGreaterThanOrEqual(
            drawn.frame.height, 2.5 * Reach.target - 1,
            "a tile came out \(drawn.frame.height) pt tall, under the floor its own width is derived from"
        )
        XCTAssertEqual(drawn.frame.width, aPage.tile.width, accuracy: 1, "the tile is not as wide as the window's rule")
        XCTAssertEqual(
            drawn.frame.height, aPage.tile.height, accuracy: 1,
            "the tile is not exactly its picture: the lettering stands on it, and nothing stands under it"
        )
    }

    /// The thumbs and the white Play line under them are two things and look like two.
    func testTheThumbsStandClearOfPlay() {
        let shell = aTitleShell(series: true)
        let found = heardAtLeast(TitleActions(
            data: shell.seen.detail!, words: visionWords, playing: "Play", rating: .up, saved: false, reminded: false, page: aPage,
            rate: { _ in }, play: {}, episodes: {}, more: {}, list: {}, remind: {}
        ), 5)
        guard let thumb = saying(found, visionWords["player.up"]!), let play = saying(found, "Play") else { return XCTFail("the parts are not there") }
        XCTAssertGreaterThanOrEqual(play.frame.minY - thumb.frame.maxY, 8, "the chosen thumb touches Play")
    }

    func testAllSpeedsFitAboveDoneInTheNarrowPlayer() {
        let shell = aWatchingShell()
        shell.seen.words["common.done"] = "Done"
        shell.seen.words["player.subtitles"] = "Subtitles"
        shell.seen.rtl = true
        let panel = TrackPanel(shell: shell, seen: shell.seen, page: Page(760, 620), close: {})
        let found = heard(panel, size: CGSize(width: 760, height: 620), settle: 0.4)
        guard let done = saying(found, "Done"), let speeds = saying(found, "Playback speed"),
              let subtitles = saying(found, "Subtitles") else { return XCTFail("Missing panel words") }
        XCTAssertLessThan(speeds.frame.midX, subtitles.frame.midX, "The columns should follow the language")
        XCTAssertGreaterThanOrEqual(done.frame.minY - speeds.frame.maxY, Reach.target * CGFloat(playbackRates.count) + 8)
        #if targetEnvironment(macCatalyst)
        // Only the Mac host exposes the rows inside a scroller.
        for speed in playbackRates {
            let label = number(playbackRateLabel(speed))
            guard let line = saying(found, label) else { return XCTFail("Missing speed \(label)") }
            XCTAssertLessThanOrEqual(line.frame.maxY, done.frame.minY)
        }
        #endif
    }

    /// Every control on the player bar and top controls clears the minimum, and none stands on
    /// another, at both standard and narrow window sizes.
    func testEveryControlOnThePlayerIsBigEnoughToLookAt() {
        let shell = aWatchingShell()
        for (name, size, page, least) in [
            ("WatchBar", aWindow, aPage, 8),
            ("WatchBar narrow", CGSize(width: 760, height: 620), Page(760, 620), 5),
        ] {
            let bar = aWatchBar(shell, page: page)
            var found: [Heard] = []
            for settle in [0.1, 0.4, 1.2, 3.0] {
                found = heard(bar, size: size, settle: settle)
                if found.count >= least { break }
            }
            check(name, found, least: least)
            let controls = found.filter(\.isButton)
            for (index, one) in controls.enumerated() {
                for other in controls[(index + 1)...] {
                    let apart = hypot(one.frame.midX - other.frame.midX, one.frame.midY - other.frame.midY)
                    XCTAssertGreaterThanOrEqual(apart, Reach.between, "\(name): \(one.label) and \(other.label) are \(apart) pt apart")
                }
            }
        }
        let top = heardAtLeast(aWatchTop(shell), 2)
        check("WatchTop", top, least: 2)
    }
}
#endif
