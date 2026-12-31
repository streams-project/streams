#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// What this surface says to a person who cannot see it.
///
/// Here from the first commit rather than after one. Four defects this week were screens whose
/// controls said nothing, all found after the fact, and the two families that already have this
/// test (`TelevisionTests/Speech.swift`, `PhoneTests/Speech.swift`) were both written over screens
/// that had been silent for weeks. There was no reason for a third surface to repeat that.
///
/// **Why these read parts and not whole screens**, which is not a convenience. Measured on the iOS
/// simulator on 2026-11-14: SwiftUI builds no accessibility nodes at all for the contents of a
/// `ScrollView` hosted in an offscreen window. `heard(ScrollView { Text("inside") })` returns the
/// empty list at every size tried from 390 x 800 to 1280 x 820 and at settles up to 2 s, while
/// `heard(VStack { Text("outside") })` returns the text at once. The tree under the hosting view
/// says it is not the walker's doing: the hosting view's one element is the `HostingScrollView`
/// itself, which answers nil to `accessibilityElements` and 0 to `accessibilityElementCount()`, so
/// there is nothing under it to find whichever way a container is asked. `Tests/Heard` cannot see
/// what was never built.
///
/// So `Browse` and `TitlePage`, which scroll, reach this harness as nothing at all, and every part
/// they are built from is read here on its own instead -- which is the shape the television
/// family's own speech tests already have. ``testAWholeScrollingScreenStillCannotBeRead`` is a
/// tripwire on that limitation: the day it fails, these can go back to reading whole screens.
@MainActor
final class SpeechTests: XCTestCase {
    /// Every control on the bar says what it is, and none of them reads as a picture's file name.
    ///
    /// Two halves, two different defects with one symptom. A silent element is one nobody gave
    /// words to; an element reading `icon_search` is one UIKit gave the name of its own asset to,
    /// which is not words and is in no language. `Tests/Heard` measured this family doing the
    /// second everywhere before anything here was labelled.
    func testNothingOnTheBarOrTheTopIsSilent() {
        let shell = aBrowsingShell()
        shell.seen.unreadNotifications = 3
        let bar = heardAtLeast(aBar(), 4), top = heardAtLeast(aTop(shell), 2)
        for (name, found) in [("Bar", bar), ("Top", top)] {
            print(name, found.map { "\($0.label)|\($0.kinds)" })
            XCTAssertFalse(found.isEmpty, "\(name) reached a screen reader as nothing at all")
            XCTAssertEqual(silent(found), [], "something on \(name) is reached and says nothing")
            XCTAssertEqual(assetNames(found), [], "something on \(name) reads out a picture's file name")
        }
        XCTAssertEqual(
            words(bar), [visionWords["nav.search"]!, "Home", "Series", "Films"],
            "the bar is not read in the television's order: search, then the pages"
        )
        XCTAssertEqual(
            words(top), ["Ibrahim", visionWords["say.notifications_unread"]!.fill("n", 3)],
            "the top is not read as who is watching, then the bell with its count"
        )
    }

    /// The menu under the face offers what the television's does, in its order, and a child's
    /// profile has no way to the settings.
    func testTheFacesMenuIsTheTelevisions() {
        let one = person("Ibrahim", "p1"), other = person("Sam", "p2")
        XCTAssertEqual(menuPicks(profiles: [one, other], current: one), [.switchProfiles, .other(other), .settings, .help])
        var child = other
        child.kids = true
        XCTAssertEqual(menuPicks(profiles: [one, child], current: child), [.switchProfiles, .other(one), .help])
    }

    /// The bar keeps its place on a page it has no entry for, and a genre belongs to Search.
    func testThePageSaysWhichEntryItBelongsTo() {
        let shell = aBrowsingShell()
        let entries = entriesOf(aNav, visionWords)
        XCTAssertEqual(entryHere(shell.seen, entries), "home")
        shell.seen.route = RouteTarget(screen: .films, target: .screen)
        XCTAssertEqual(entryHere(shell.seen, entries), "films")
        shell.seen.route = RouteTarget(screen: .genre, target: .screen)
        XCTAssertEqual(entryHere(shell.seen, entries), "search")
        shell.seen.route = RouteTarget(target: .title, title: try! TitleKey("movie:102"))
        XCTAssertNil(entryHere(shell.seen, entries))
    }

    /// The hero names the title as a heading and offers two things to do about it.
    func testNothingOnTheHeroIsSilent() {
        let shell = aBrowsingShell()
        let found = heardWhenDrawn(aHero(shell), shell, pictures: 1)
        print("Hero:", found.map { "\($0.label)|\($0.kinds)" })
        XCTAssertFalse(found.isEmpty, "the hero reached a screen reader as nothing at all")
        XCTAssertEqual(silent(found), [], "something on the hero is reached and says nothing")
        XCTAssertEqual(assetNames(found), [], "something on the hero reads out a picture's file name")
        XCTAssertEqual(
            found.filter { $0.kinds.contains("header") }.map(\.label), ["Sunfall"],
            "the hero does not name its title as a heading"
        )
        XCTAssertEqual(
            found.filter(\.isButton).map(\.label),
            [visionWords["common.play"]!, visionWords["common.more_info"]!],
            "the hero's two buttons are not read as the words the strings give"
        )
    }

    /// A tile says the title's name, then what is drawn on it.
    ///
    /// The badge and the progress bar are drawn inside the tile's own control, so neither is a stop
    /// of its own; what they mean has to arrive as part of the tile's words or not at all.
    ///
    /// The expected words are built with `fill` rather than typed out, because `fill` wraps the
    /// value it inserts in the isolate characters U+2068 and U+2069, which is what keeps a number
    /// in its own direction inside a line of the other one. Typing the result out by hand drops
    /// them, and the test would then assert that this surface breaks bidirectional text.
    func testATileSaysItsNameAndWhatIsDrawnOnIt() {
        XCTAssertEqual(
            tileWords(tile("Salt Road", "tv:107", percent: 72), visionWords),
            "Salt Road\n" + visionWords["say.watched_percent"]!.fill("percent", 72),
            "a started title does not say how far through it the viewer is, in the words the strings give"
        )
        XCTAssertEqual(
            tileWords(tile("Glasshouse", "movie:105", badges: [Contract.Badge(kind: .ranked, rank: 1)]), visionWords),
            "Glasshouse\n" + visionWords["badge.ranked"]!.fill("rank", 1),
            "a ranked title does not say its place, in the words the strings give"
        )
        XCTAssertEqual(
            tileWords(tile("Nightbus", "movie:104"), visionWords), "Nightbus",
            "a plain tile says more than its name"
        )
    }

    /// A tile drawn for real is one thing a reader stops on, not four.
    ///
    /// The picture, the badge and the bar are all inside it and each would be a stop of its own if
    /// it were not marked. One tile, one stop, named by the title.
    func testATileIsOneStop() {
        let shell = aBrowsingShell()
        let found = heardWhenDrawn(aTile(shell, percent: 72), shell, pictures: 1)
        print("TileCard:", found.map { "\($0.label)|\($0.kinds)" })
        XCTAssertEqual(silent(found), [], "a tile is reached and says nothing")
        XCTAssertEqual(assetNames(found), [], "a tile reads out a picture's file name")
        XCTAssertEqual(
            found.filter(\.isButton).map(\.label),
            ["Salt Road\n" + visionWords["say.watched_percent"]!.fill("percent", 72)],
            "a tile is not read as one control carrying the title's words"
        )
        XCTAssertEqual(found.count, 1, "a tile reached a reader as more than one thing")
    }

    /// A row's title is a heading, so a reader can jump between rows instead of walking every tile
    /// of every one of them.
    ///
    /// The title is the one part of a row outside its scroller, which is why this can be asked of a
    /// real `Row` while the tiles in it have to be asked of a `TileCard`.
    func testARowTitleIsAHeading() {
        let shell = aBrowsingShell()
        let row = Row(
            pictures: shell.shown,
            section: section("picks", "Picked for You Today", .row, [tile("Nightbus", "movie:104")]),
            words: visionWords, page: aPage, open: { _ in }
        )
        let found = heardAtLeast(row, 1)
        XCTAssertEqual(
            found.filter { $0.kinds.contains("header") }.map(\.label), ["Picked for You Today"],
            "a row's title is not a heading a reader can jump to"
        )
    }

    func testEachTitleSectionRepeatsTheNameAndFacts() {
        let shell = aTitleShell(series: true)
        shell.seen.words["title.episodes"] = "Episodes"
        let title = TitlePage(shell: shell, seen: shell.seen)
        #if targetEnvironment(macCatalyst)
        let found = heard(title, size: aWindow, settle: 0.5)
        #endif
        for section in ["Episodes", "More Like This"] {
            #if !targetEnvironment(macCatalyst)
            // The offscreen phone host can only read headings outside a scroller.
            let found = heardAtLeast(title.sectionHead(shell.seen.detail!, section, aPage), 3)
            #endif
            guard let index = found.firstIndex(where: { $0.label == section && $0.kinds.contains("header") }), index >= 2 else {
                return XCTFail("Missing heading for \(section)")
            }
            XCTAssertEqual(found[index - 2].label, "Harbour Light")
            XCTAssertTrue(found[index - 1].label.contains("Thriller"))
            XCTAssertTrue(found[index - 1].label.contains("2019"))
        }
    }

    /// The buttons on a title page say what they do, and the one that changes meaning says the
    /// other thing when it means it.
    func testTheTitleMenuSaysWhatItsLinesDo() {
        let saved = heardAtLeast(aTitleMenu(saved: true), 3)
        let unsaved = heardAtLeast(aTitleMenu(saved: false), 3)
        print("TitleMenu:", unsaved.map { "\($0.label)|\($0.kinds)" })
        XCTAssertEqual(silent(unsaved), [], "a button on a title page is reached and says nothing")
        XCTAssertEqual(assetNames(unsaved), [], "a button on a title page reads out a picture's file name")
        XCTAssertEqual(
            words(unsaved),
            [
                visionWords["title.play_episode"]!.fill("n", 1),
                visionWords["title.episodes_more"]!,
                visionWords["title.more_like"]!,
                visionWords["list.add"]!,
            ],
            "the title page's buttons are not read as the words the strings give"
        )
        XCTAssertEqual(
            words(saved).last, visionWords["list.added"]!,
            "a title already on the list still offers to add it"
        )
    }

    /// The three reactions are three controls with three different words, and the chosen one says
    /// so apart from its name.
    ///
    /// Apart, because a reader says a label and a value in different places, and a state folded
    /// into the label is a state said twice. Which one is chosen is drawn as a filled picture,
    /// which is exactly the kind of thing a person listening cannot see.
    func testOnlyTheChosenReactionSaysItIsChosen() {
        let none = heardAtLeast(Reactions(words: visionWords, chosen: nil, pick: { _ in }), 3)
        let liked = heardAtLeast(Reactions(words: visionWords, chosen: .up, pick: { _ in }), 3)
        print("Reactions:", liked.map { "\($0.label)|\($0.kinds)|\($0.value)" })
        XCTAssertEqual(silent(none), [], "a reaction is reached and says nothing")
        XCTAssertEqual(assetNames(none), [], "a reaction reads out a picture's file name")
        XCTAssertEqual(
            words(none),
            [visionWords["player.down"]!, visionWords["player.up"]!, visionWords["player.love"]!],
            "the reactions are not read as the words the strings give"
        )
        XCTAssertEqual(
            none.filter { !$0.value.isEmpty }.map(\.label), [],
            "nothing was chosen and something says it was"
        )
        XCTAssertEqual(
            liked.filter { !$0.value.isEmpty }.map(\.label), [visionWords["player.up"]!],
            "the chosen reaction is not the one that says it is chosen"
        )
        XCTAssertEqual(
            saying(liked, visionWords["player.up"]!)?.value, visionWords["say.chosen"]!,
            "the chosen reaction does not say so in the words the strings give"
        )
    }

    /// Nothing claims to be selected, anywhere.
    ///
    /// This is the surface's own rule and not a tidiness check. The system moves focus by where the
    /// viewer looks and never tells the app, so the app has no idea what is selected; a control
    /// carrying the `selected` trait here would be announcing a focus it invented, and a person
    /// listening would be told they are somewhere they are not. `SurfacesShared`'s `says(_:on:)`
    /// and `saysItsWords(on:)` exist for the television and are never called in this module; this
    /// is what holds that.
    func testNothingClaimsToBeSelected() {
        let shell = aBrowsingShell()
        let parts: [(String, [Heard])] = [
            ("Top", heardAtLeast(aTop(shell), 2)),
            ("Hero", heardWhenDrawn(aHero(shell), shell, pictures: 1)),
            ("TitleMenu", heardAtLeast(aTitleMenu(saved: false), 3)),
            ("Reactions", heardAtLeast(Reactions(words: visionWords, chosen: .up, pick: { _ in }), 3)),
        ]
        for (name, found) in parts {
            XCTAssertFalse(found.isEmpty, "\(name) reached a screen reader as nothing at all")
            XCTAssertEqual(
                found.filter(\.isSelected).map(\.label), [],
                "\(name) says something is selected, on a surface that cannot know what is"
            )
        }
    }

    /// A tripwire on the limitation this whole file is shaped around, so it cannot be forgotten.
    ///
    /// The bar stands beside the scroller and is read; everything **inside** the scroller is not:
    /// the top, the hero, the rows and every tile in them. The day the second half changes, the
    /// part-by-part reads above can become whole-screen reads. The first assertion stops this
    /// passing for the wrong reason: a screen that never drew would show no tiles either.
    func testOnlyTheBarOfAScrollingScreenCanBeRead() {
        let shell = aBrowsingShell()
        let found = heard(Window(shell: shell, seen: shell.seen).padding(.leading, 120), size: aWindow, settle: 1.0)
        print("Window:", found.map(\.label))
        XCTAssertGreaterThan(
            shell.shown.asked.count, 0,
            "the screen did not draw at all, so this proves nothing about scrolling"
        )
        #if targetEnvironment(macCatalyst)
        // On a Mac a scroller's contents are read (2026-12-31), so the whole screen is held instead.
        XCTAssertEqual(silent(found), [], "something on the whole screen says nothing")
        XCTAssertEqual(assetNames(found), [], "something on the whole screen reads a file name")
        XCTAssertEqual(Array(words(found).prefix(4)), [visionWords["nav.search"]!, "Home", "Series", "Films"])
        for inside in ["Sunfall", "Harbour Light", "Picked for You Today"] {
            XCTAssertTrue(words(found).contains { $0.contains(inside) }, "\(inside) is drawn and not read")
        }
        #else
        XCTAssertEqual(
            words(found), [visionWords["nav.search"]!, "Home", "Series", "Films"],
            "the bar is not what is readable on a scrolling screen any more"
        )
        for inside in ["Sunfall", "Harbour Light", "Picked for You Today"] {
            XCTAssertFalse(
                words(found).contains { $0.contains(inside) },
                "\(inside) is inside the scroller and can now be read: the part-by-part reads "
                    + "above can become whole-screen reads"
            )
        }
        #endif
    }

    /// The player says what each press does, and says where the film is.
    ///
    /// The line between the clocks is drawn as a shape, so it is one thing a reader stops on,
    /// saying the place in words, and the play button carries the same words as its value.
    func testThePlayerSaysWhatItsPressesDoAndWhereTheFilmIs() {
        let shell = aWatchingShell()
        let playing = heardAtLeast(aWatchBar(shell), 8)
        let top = heardAtLeast(aWatchTop(shell), 3)
        print("WatchBar:", playing.map { "\($0.label)|\($0.value)" })
        print("WatchTop:", top.map { "\($0.label)|\($0.value)" })
        XCTAssertEqual(silent(playing + top), [], "something on the player says nothing")
        XCTAssertEqual(assetNames(playing + top), [], "something on the player reads a file name")
        XCTAssertNotNil(saying(top, visionWords["say.close"]!), "the player offers no Close at top-left")
        XCTAssertNotNil(saying(top, visionWords["player.audio"]!), "the player offers no Volume at top-right")
        for key in ["player.back_10", "say.pause", "player.forward_10", "player.audio_subtitles", "player.restart", "player.next", "player.speed", "player.full_screen", "say.more_options"] {
            XCTAssertNotNil(saying(playing, visionWords[key]!), "the player offers no \(key)")
        }
        let place = visionWords["say.position"]!.fill("at", "30:30").fill("length", "1:44:00")
        XCTAssertEqual(
            saying(playing, visionWords["say.pause"]!)?.value, place,
            "the player does not say how far through the film it is, in the words the strings give"
        )
        XCTAssertNotNil(saying(playing, place), "the line itself does not say where the film is")
        let paused = heardAtLeast(aWatchBar(shell, playing: false), 8)
        XCTAssertNotNil(saying(paused, visionWords["common.play"]!), "a paused film does not offer to play")
        XCTAssertNil(saying(paused, visionWords["say.pause"]!), "a paused film still offers to pause")
        let narrow = heardAtLeast(aWatchBar(shell, page: Page(760, 620)), 5)
        XCTAssertNotNil(saying(narrow, visionWords["player.audio_subtitles"]!), "narrow bar dropped audio & subtitles")
        XCTAssertNotNil(saying(narrow, visionWords["say.more_options"]!), "narrow bar dropped More menu")
        XCTAssertNil(saying(narrow, visionWords["player.restart"]!), "narrow bar did not move Start Over behind More")
    }

    /// Ten seconds either way stays inside the film.
    func testAMoveStaysInsideTheFilm() {
        XCTAssertEqual(seekAim(from: 4_000, by: -10_000, length: 60_000), 0)
        XCTAssertEqual(seekAim(from: 55_000, by: 10_000, length: 60_000), 60_000)
        XCTAssertEqual(seekAim(from: 20_000, by: 10_000, length: 60_000), 30_000)
    }

    /// The room dims only while a film is actively playing without an open panel or prompt.
    func testSurroundingsDimOnlyWhilePlaying() {
        let playing = PlayView.with { $0.state = .playing }
        let paused = PlayView.with { $0.state = .paused }
        let failed = PlayView.with { $0.state = .failed }
        let still = PlayView.with { $0.state = .playing; $0.stillAsking = true }
        XCTAssertTrue(shouldDimSurroundings(playing, panel: false))
        XCTAssertFalse(shouldDimSurroundings(playing, panel: true))
        XCTAssertFalse(shouldDimSurroundings(paused, panel: false))
        XCTAssertFalse(shouldDimSurroundings(failed, panel: false))
        XCTAssertFalse(shouldDimSurroundings(still, panel: false))
        XCTAssertFalse(shouldDimSurroundings(nil, panel: false))
    }
}
#endif
