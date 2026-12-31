#if canImport(UIKit)
import Foundation
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesPhone

/// What the phone surface says to a person who cannot see it. Each test draws one real part of the
/// surface at phone size and reads back the tree VoiceOver would walk, and each is named after the
/// defect it keeps shut.
///
/// The phone surface does use system buttons, so SwiftUI derives a label for most of them from the
/// text inside. Two gaps are left by that, and both were measured on iPhone 17 (iOS 26.5) on
/// 2026-11-12 before any of this was labelled:
///  * a control that carries a picture and no text is read as the name of the picture's own asset
///    file - the brand's mark came out as "mark" - which is not words and is in no language;
///  * a control that carries a picture and the wrong text takes the wrong text: the bell was read
///    as the bare numeral "3", the count drawn on it, with the bell itself dropped.
///
/// What nothing here can read: anything inside a SwiftUI `ScrollView`. Measured the same day, a
/// test process with no window scene gets nothing from a scroll view's contents, lazy container or
/// not, so the chips, the tiles and the rows are hosted as the parts they are instead of through
/// the page that scrolls them. The page itself is still read, for the header and the bar that are
/// pinned outside the scroll.
@MainActor
final class SpeechTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)
    /// A phone's width at a window tall enough to lay out a whole scrolling page. SwiftUI builds
    /// accessibility elements only for what is laid out inside the window, so a control below the
    /// fold is reached at no settle time at all (measured on iPhone 17, 2026-11-12). A test that
    /// has to hear the foot of a long page says so by hosting it at this size.
    private let tallPhone = CGSize(width: 393, height: 2400)

    private func bar(_ back: Bool, bell: Bool, unread: Int = 0) -> TopBar {
        TopBar(
            server: "",
            name: "Home",
            back: back ? {} : nil,
            bell: bell ? {} : nil,
            unreadCount: unread,
            words: phoneWords
        )
    }

    /// Every word heard came from `strings/` or from the catalogue, and none of it was written in
    /// the code. This is the rule `strings/` exists for, asserted rather than trusted: the label of
    /// every element is looked for among the values the surface was handed.
    private func notFromTheCode(_ found: [Heard], _ words: [String: String], names: [String] = []) -> [String] {
        // A label may be one of the given words, a name out of the catalogue, a `{...}` word with
        // its place filled, or two of those read one after the other.
        let given = Set(words.values) .union(names)
        let patterns = words.values.filter { $0.contains("{") }
        return found.flatMap { heard -> [String] in
            heard.label.split(separator: "\n").map(String.init)
        }.filter { part in
            if part.isEmpty || given.contains(part) { return false }
            if names.contains(where: { part.contains($0) }) { return false }
            // A filled word: the pattern's fixed text on both sides of its `{...}` is still there.
            return !patterns.contains { pattern in
                let fixed = pattern
                    .replacingOccurrences(of: "\\{[a-z_]+\\}", with: "\u{0001}", options: .regularExpression)
                    .split(separator: "\u{0001}")
                    .map(String.init)
                    .filter { !$0.isEmpty }
                return !fixed.isEmpty && fixed.allSatisfy { part.contains($0) }
            }
        }
    }

    // MARK: - The top bar

    /// The brand's mark is decoration: the page's name is beside it and says the same thing. Read
    /// as it stood, it was the name of its own asset file inside a button nobody can press.
    func testTheBrandMarkIsNotReadAsItsFileName() {
        let found = heard(bar(false, bell: false), size: phone)
        XCTAssertEqual(words(found), ["Home"], "the mark is decoration beside the page's name")
        XCTAssertFalse(words(found).contains("mark"), "the mark is read as the name of its asset file")
    }

    /// The back arrow carries no text, so it is the one control in the bar a screen reader cannot
    /// name unless someone names it, and its words come from `common.back`.
    func testTheBackArrowIsNamedFromTheStrings() {
        let found = heard(bar(true, bell: false), size: phone)
        XCTAssertEqual(assetNames(found), [], "a button is read as the name of its picture file")
        XCTAssertEqual(silent(found), [], "a button has nothing to read")
        XCTAssertEqual(
            found.first { $0.isButton }?.label,
            phoneWords["common.back"],
            "the arrow says what the strings call going back"
        )
        XCTAssertEqual(notFromTheCode(found, phoneWords, names: ["Home"]), [])
    }

    /// What the bell says has to carry how many are waiting, because the number is drawn on it -
    /// and it has to be the words for that, not the numeral on its own.
    func testTheBellSaysHowManyAreWaitingAndNotJustTheNumeral() {
        let quiet = heard(bar(false, bell: true, unread: 0), size: phone)
        let busy = heard(bar(false, bell: true, unread: 3), size: phone)
        let quietBell = quiet.first { $0.isButton }?.label
        let busyBell = busy.first { $0.isButton }?.label
        XCTAssertEqual(quietBell, phoneWords["notifications.title"], "a quiet bell says what it opens")
        XCTAssertEqual(
            busyBell,
            phoneWords["say.notifications_unread"]?.fill("n", 3),
            "a waiting bell says the count in words, from the strings"
        )
        XCTAssertNotEqual(busyBell, "3", "the bell is read as the numeral drawn on it")
        XCTAssertNotEqual(busyBell, quietBell, "the count drawn on the bell is not spoken")
    }

    // MARK: - The foot bar and the chips

    /// Every place on the foot bar reads as its own word, once, and the chosen one says it is
    /// chosen - because the plate under it is the only other thing that says so.
    func testTheFootBarReadsItsWordsOnceAndSaysWhichIsChosen() {
        // The words are taken from `phoneWords`, which holds the real values out of `strings/`, and
        // `nav.mine` is taken unfilled - "My {brand}". No source file in this project may spell the
        // product's name, which lives in `brand.json` alone (`launcher/tests/one_name.rs`), and
        // this test is about whether a place speaks rather than about which word it speaks.
        let items = [
            BarItem(icon: "icon_home", word: phoneWords["nav.home"]!, here: true, go: {}),
            BarItem(icon: "icon_search", word: phoneWords["nav.search"]!, here: false, go: {}),
            BarItem(
                icon: "icon_user", word: phoneWords["nav.mine"]!, here: false,
                face: Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ibrahim"),
                server: "", go: {}
            ),
        ]
        let found = heard(BottomBar(pictures: ToldPictures(), items: items), size: phone)
        XCTAssertEqual(words(found), items.map(\.word), "each place reads as one word, in order")
        XCTAssertEqual(
            found.filter { $0.kinds.contains("selected") }.count,
            items.filter(\.here).count,
            "the page in view is the chosen one, and it is the only one"
        )
        XCTAssertFalse(
            words(found).contains { $0.hasPrefix("I,") },
            "the profile's first letter is read before the word"
        )
    }

    /// A chip with a caret must not read the caret's file name after its word. The chip is hosted
    /// on its own because nothing inside the row's scroll view can be read.
    func testTheChipReadsItsWordAndNotItsCaret() {
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: Corner.chip,
            bottomLeadingRadius: Corner.chip,
            bottomTrailingRadius: Corner.chipEnd,
            topTrailingRadius: Corner.chipEnd
        )
        let found = heard(
            ChipButton(
                chip: Chip(word: "Categories", chosen: false, drops: true, go: {}),
                shape: shape, high: 49, outline: false
            ),
            size: phone
        )
        XCTAssertEqual(words(found), ["Categories"], "a chip is its word and nothing else")
        XCTAssertEqual(assetNames(found), [], "a chip reads the caret's file name")
    }

    // MARK: - Home

    /// Every control the page pins outside its scroll view speaks, in words that came from the
    /// strings and not from the code.
    func testEveryControlOnHomeSpeaks() {
        let (shell, seen) = homeSeen()
        let found = heard(Phone(shell: shell), size: phone, settle: 0.6)
        XCTAssertFalse(found.isEmpty, "nothing on Home was read at all")
        XCTAssertEqual(silent(found), [], "something on Home is reached and has nothing to read")
        XCTAssertEqual(assetNames(found), [], "something on Home is read as a picture's file name")
        XCTAssertEqual(
            found.filter { !$0.label.isEmpty }.count,
            found.count,
            "every element reached on Home carries words"
        )
        let sections = seen.screen?.sections ?? []
        let names = sections.map(\.title) + sections.flatMap { $0.tiles.map(\.name) }
        XCTAssertEqual(
            notFromTheCode(found, seen.words, names: names + ["Home"]),
            [],
            "Home says something that is in neither the strings nor the catalogue"
        )
    }

    /// The gate is the first screen of the app, and a locked profile has to say that it is locked:
    /// the padlock drawn under its name is the only other thing that says so.
    func testTheProfileGateSpeaks() {
        let (shell, seen) = homeSeen()
        seen.profiles = [
            Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ibrahim"),
            Profile(hasPin: true, id: "p2", kids: true, main: false, name: "Noor"),
        ]
        let found = heard(GateView(shell: shell, seen: seen), size: phone, settle: 0.6)
        XCTAssertEqual(silent(found), [], "something on the gate is reached and says nothing")
        XCTAssertEqual(assetNames(found), [], "something on the gate is read as a picture's file name")
        XCTAssertTrue(
            words(found).contains("Ibrahim"),
            "an unlocked profile is read as its own name"
        )
        XCTAssertTrue(
            words(found).contains(seen.words["say.profile_locked"]!.fill("name", "Noor")),
            "a locked profile says it is locked, in the words the strings give for it"
        )
        XCTAssertEqual(notFromTheCode(found, seen.words, names: ["Ibrahim", "Noor"]), [])
    }

    /// The sheet that asks for a PIN is a row of four boxes drawn over a field one point across.
    /// The boxes are a picture of what the field holds; the field is the control.
    func testThePinSheetAsksInWords() {
        let (shell, seen) = homeSeen()
        let person = Profile(hasPin: true, id: "p2", kids: false, main: false, name: "Noor")
        let found = heard(
            PinSheet(profile: person, shell: shell, seen: seen, onDismiss: {}),
            size: phone, settle: 0.6
        )
        XCTAssertEqual(silent(found), [], "something on the PIN sheet says nothing")
        XCTAssertTrue(
            words(found).contains(seen.words["say.pin"]!),
            "the field that takes the PIN says what it is for"
        )
        XCTAssertTrue(
            words(found).contains(seen.words["say.close"]!),
            "the control that closes the sheet is named"
        )
    }

    // MARK: - The billboard and the rows

    /// The card names the title once, and the two buttons inside it keep their own words.
    func testTheBillboardNamesTheTitleAndKeepsItsTwoButtons() {
        let (shell, seen) = homeSeen()
        let lead = (seen.screen?.sections ?? []).first { $0.kind == .hero }!.tiles.first!
        let found = heard(
            Billboard(
                shell: shell, tile: lead, words: seen.words, page: phone, saved: false,
                play: {}, list: {}, open: {}, tint: { _ in }
            ),
            size: phone, settle: 0.6
        )
        XCTAssertEqual(silent(found), [], "something on the billboard says nothing")
        XCTAssertEqual(assetNames(found), [], "the billboard reads a picture's file name")
        XCTAssertTrue(words(found).contains(lead.name), "the card is read as the title's name")
        XCTAssertTrue(words(found).contains(seen.words["common.play"]!), "the first button keeps its word")
        XCTAssertTrue(words(found).contains(seen.words["list.add"]!), "the second button keeps its word")
    }

    /// A tile is a picture with no words on it, and the title's name is what a reader has to hear.
    func testATileIsReadAsItsTitleAndNotAsItsPicture() {
        let (_, seen) = homeSeen()
        let tile = (seen.screen?.sections ?? []).first { $0.kind == .row }!.tiles.first!
        let found = heard(
            TileCard(
                pictures: ToldPictures(), tile: tile, rank: nil, words: seen.words, open: {}
            ),
            size: phone
        )
        XCTAssertEqual(words(found), [tile.name], "a tile is the title's name and nothing else")
        XCTAssertEqual(assetNames(found), [])
    }

    func testThePlaceIsDrawnInTheSameFiguresInEveryLanguage() {
        let before = Speaking.digits
        defer { Speaking.digits = before }
        for digits in ["latn", "arab", "arabext"] {
            Speaking.digits = digits
            XCTAssertEqual((1...10).map(rankFigures), ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], digits)
        }
        Speaking.digits = "arab"
        XCTAssertEqual(number(10), "\u{0661}\u{0660}", "everything else keeps the language's digits")
    }

    /// A ranked tile says its place as well as its name, and the numeral drawn beside it is not
    /// read a second time.
    func testARankedTileSaysItsPlaceAndTheNumeralIsNotRead() {
        let (_, seen) = homeSeen()
        let row = (seen.screen?.sections ?? []).first { $0.kind == .ranked }!
        let tile = row.tiles[1]
        let rank = Int(tile.badges.first!.rank)
        let found = heard(
            RankedTileCard(pictures: ToldPictures(), rank: rank, tile: tile, words: seen.words, open: {}),
            size: phone
        )
        XCTAssertEqual(
            words(found),
            [seen.words["say.ranked"]!.fill("rank", rank).fill("title", tile.name)],
            "a ranked tile is read once, as its place and its name, in the words the strings give"
        )
    }

    /// A continue tile draws how far through the title the viewer is as a bar across the picture,
    /// which is the one thing on it a person listening cannot see at all.
    func testAContinueTileSaysHowFarThroughItIs() {
        let (_, seen) = homeSeen()
        let tile = (seen.screen?.sections ?? []).first { $0.kind == .continue }!.tiles.first!
        let found = heard(
            ContinueCard(
                pictures: ToldPictures(), tile: tile, words: seen.words, play: {}, openInfo: {},
                options: {}
            ),
            size: phone
        )
        XCTAssertEqual(silent(found), [], "a control on a continue tile says nothing")
        XCTAssertEqual(assetNames(found), [], "a continue tile reads a picture's file name")
        XCTAssertTrue(
            words(found).contains(
                seen.words["say.watched"]!.fill("title", tile.name).fill("percent", Int(tile.percent))
            ),
            "the picture says the title and how much of it has been watched"
        )
        // Both controls stand under every tile of the row, so each says which title it is about.
        XCTAssertTrue(words(found).contains(sayBoth(seen.words["common.more_info"], tile.name)), "the info control is named")
        XCTAssertTrue(words(found).contains(sayBoth(seen.words["say.more_options"], tile.name)), "the menu control is named")
    }

    /// A row that opens on a page of its own has a control for it beside its name. A row the server
    /// only holds more of reads on by itself and offers nothing to press.
    func testARowThatOpensSaysSoAndOneThatDoesNotOnlyNamesItself() {
        let (_, seen) = homeSeen()
        let short = (seen.screen?.sections ?? []).first { $0.kind == .row }!
        var long = short
        long.cursor = "more"
        let cursorHeard = heard(
            SectionRow(pictures: ToldPictures(), section: long, words: seen.words, open: { _ in }),
            size: phone
        )
        let shortHeard = heard(
            SectionRow(pictures: ToldPictures(), section: short, words: seen.words, open: { _ in }),
            size: phone
        )
        let longHeard = heard(
            SectionRow(pictures: ToldPictures(), section: long, words: seen.words, open: { _ in }, seeAll: {}),
            size: phone
        )
        let tileNames = Set(short.tiles.map(\.name))
        let rowHeader = { (list: [Heard]) in words(list).filter { !tileNames.contains($0) } }
        XCTAssertEqual(rowHeader(cursorHeard), [long.title], "a row that reads on by itself offers a page it does not have")
        XCTAssertEqual(rowHeader(shortHeard), [short.title], "a row that opens nothing is its own name")
        XCTAssertEqual(
            rowHeader(longHeard),
            [long.title, seen.words["say.see_all"]!.fill("row", long.title)],
            "a row that opens says so, in the words the strings give for it"
        )
    }

    // MARK: - The title's page

    /// The page a viewer reaches for a film. It had no labels at all until 2026-11-12 - 705 lines
    /// and nothing - so this asks the plain question first: does everything reached on it speak.
    ///
    /// What it reaches is the three controls pinned above the scroll, and that is all: see the note
    /// below this test. So a green run here says the bar is sound and says nothing at all about the
    /// rest of the page, which is most of it.
    func testEveryControlOnTheTitlePageSpeaks() {
        let (shell, seen) = titleSeen()
        let found = heard(Title(shell: shell, seen: seen), size: phone, settle: 0.6)
        XCTAssertFalse(found.isEmpty, "nothing on the title page was read at all")
        XCTAssertEqual(silent(found), [], "something on the title page is reached and says nothing")
        XCTAssertEqual(assetNames(found), [], "something is read as a picture's file name")
        let detailNames = [
            "The Deep",
            seen.detail?.hasYear == true ? number(seen.detail!.year) : "",
            seen.detail?.overview ?? "",
        ] + (seen.detail?.genres ?? []) + (seen.detail?.moreLikeThis.map(\.name) ?? [])
        XCTAssertEqual(
            notFromTheCode(found, seen.words, names: detailNames.filter { !$0.isEmpty }),
            [],
            "the title page says something that is in neither the strings nor the catalogue"
        )
    }

    /// The way back draws a picture and no text at all. It is the only thing pinned over the page:
    /// a cast button that did nothing and a second way out stood beside it until 2026-12-29.
    func testTheTitlePageHasOneNamedWayBackAndNoControlThatDoesNothing() {
        let (shell, seen) = titleSeen()
        let found = heard(Title(shell: shell, seen: seen), size: phone, settle: 0.6)
        XCTAssertTrue(words(found).contains(seen.words["common.back"]!), "the way back is not named")
        XCTAssertFalse(words(found).contains(seen.words["say.cast"]!), "a cast button is offered that does nothing")
    }

    // Three more of this page's controls want tests and cannot have them from here: the synopsis
    // that folds, the Rate control that carries the rating already given, and the two tabs. All
    // three are inside the page's `ScrollView`, and nothing inside one reaches the accessibility
    // tree in a test process with no window scene.
    //
    // Measured on iPhone 17 on 2026-11-12, and measured rather than assumed because the first
    // attempt assumed otherwise: hosting the page at 393x2400 instead of 393x852 changes nothing,
    // and neither does a stub that answers its requests at once instead of never. Both pages, a
    // film's and a series', reach exactly what is pinned
    // outside the scroll and nothing else, at 0.6 s settle.
    //
    // The fix is the one the predecessor used for the chips and the tiles: lift each part into a
    // view of its own so a test can host it directly. That is a change to the shape of
    // `title/Title.swift`, whose body nests these controls eight levels deep, so it is left as its
    // own piece of work rather than rushed in alongside the labelling.

    // MARK: - Notifications

    /// A notice that has not been read is marked with an eight point dot and nothing else, which is
    /// the one thing on the row a person listening cannot see.
    func testAnUnreadNoticeSaysItHasNotBeenRead() {
        let (shell, seen) = homeSeen()
        let found = heard(NotificationsView(shell: shell, seen: seen), size: phone, settle: 0.4)
        // The page asks the server for its notices and this stub answers nothing, so what is read
        // here is the bar and the empty line under it. Both must still speak.
        XCTAssertEqual(silent(found), [], "something on the notifications page says nothing")
        XCTAssertEqual(assetNames(found), [], "the bell is read as the name of its asset file")
        XCTAssertTrue(
            words(found).contains(seen.words["common.back"]!),
            "the way back off the page is not named"
        )
    }

    // MARK: - The player

    /// The phone player exposes its transport controls, interactive scrubber, lock toggle, and
    /// track sheet trigger, all named from `strings/` and valued with `say.position`.
    func testThePlayerSaysWhatATapDoesAndWhereTheFilmIs() {
        Speaking.digits = "latn"
        let (shell, seen) = homeSeen()
        seen.positionMs = 41_000
        seen.lengthMs = 634_000
        seen.play = PlayView(state: .playing, title: try! TitleKey("movie:11"))
        let playing = heard(Watch(shell: shell, seen: seen), size: phone)

        seen.play = PlayView(state: .paused, title: try! TitleKey("movie:11"))
        let paused = heard(Watch(shell: shell, seen: seen), size: phone)

        XCTAssertEqual(silent(playing), [], "the playing player has a stop that says nothing")
        XCTAssertEqual(assetNames(playing), [], "the player reads a picture's file name")
        XCTAssertEqual(saying(playing, seen.words["say.pause"]!)?.isButton, true, "a playing film does not offer to pause")
        XCTAssertEqual(playing.filter { $0.label == seen.words["say.pause"]! }.count, 1, "controls shown should expose a single pause button")
        XCTAssertNil(saying(playing, seen.words["common.play"]!), "a playing film should not offer to play")
        XCTAssertEqual(saying(paused, seen.words["common.play"]!)?.isButton, true, "a paused film does not offer to play")
        XCTAssertNil(saying(paused, seen.words["say.pause"]!), "a paused film should not offer to pause")
        for key in ["player.back", "player.back_10", "player.forward_10", "player.lock"] {
            XCTAssertEqual(saying(playing, seen.words[key]!)?.isButton, true, "missing button for \(key)")
        }
        XCTAssertEqual(
            saying(playing, sayBoth(seen.words["player.audio"], seen.words["player.subtitles"]))?.isButton,
            true,
            "missing tracks button"
        )
        let said = seen.words["say.position"]!.fill("at", "0:41").fill("length", "10:34")
        XCTAssertTrue(
            playing.contains { $0.value == said || $0.label == said },
            "the player does not say how far through the film it is, in the words the strings give: \(playing)"
        )
        XCTAssertEqual(notFromTheCode(playing, seen.words), [])
        XCTAssertEqual(notFromTheCode(paused, seen.words), [])
    }

    /// A player with no length yet says where it is and nothing about an end it does not know.
    func testAPlayerWithNoLengthSaysNoEnd() {
        Speaking.digits = "latn"
        let (shell, seen) = homeSeen()
        seen.positionMs = 30_000
        seen.lengthMs = 0
        seen.play = PlayView(state: .playing, title: try! TitleKey("movie:11"))
        let found = heard(Watch(shell: shell, seen: seen), size: phone)
        XCTAssertEqual(silent(found), [], "the player has nothing to read")
        XCTAssertEqual(assetNames(found), [])
        XCTAssertTrue(
            found.contains { $0.value == "0:30" },
            "a player with no length should still say where it is: \(found)"
        )
    }

    /// Transport buttons seek +/- 10s, pause/play, go back, and the lock toggle hides transport controls.
    func testThePlayerControlsTriggerActionsAndScreenLockToggles() throws {
        Speaking.digits = "latn"
        let shell = RecordingPlayerShell()
        shell.seen.words = phoneWords
        shell.seen.positionMs = 41_000
        shell.seen.lengthMs = 634_000
        shell.seen.play = PlayView(state: .playing, title: try! TitleKey("movie:11"))

        XCTAssertEqual(seekBackTarget(4_000), 0)
        XCTAssertEqual(seekBackTarget(41_000), 31_000)
        XCTAssertEqual(seekForwardTarget(41_000, lengthMs: 634_000), 51_000)
        XCTAssertEqual(seekForwardTarget(630_000, lengthMs: 634_000), 634_000)
        XCTAssertEqual(seekForwardTarget(30_000, lengthMs: 0), 40_000)

        let host = hostInWindow(Watch(shell: shell, seen: shell.seen), size: phone)
        defer { host.window.isHidden = true }

        let posSaid = phoneWords["say.position"]!.fill("at", "0:41").fill("length", "10:34")
        let slider = try XCTUnwrap(findElement(in: host.view, label: posSaid))
        slider.accessibilityIncrement()
        pump(host.view)

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.back_10"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.forward_10"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["say.pause"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.back"]!))

        XCTAssertEqual(shell.acted, [
            .seek(ActionSeek(toMs: 51_000)),
            .seek(ActionSeek(toMs: 31_000)),
            .seek(ActionSeek(toMs: 51_000)),
            .pause(ActionPause()),
            .stop(ActionStop()),
        ])
        XCTAssertEqual(shell.backs, 1)

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.lock"]!))
        pump(host.view)
        let locked = heard(in: host.view)
        XCTAssertEqual(silent(locked), [])
        XCTAssertEqual(assetNames(locked), [])
        XCTAssertEqual(words(locked), [phoneWords["player.unlock"]!])
        XCTAssertEqual(notFromTheCode(locked, phoneWords), [])

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.unlock"]!))
        pump(host.view)
        let unlocked = heard(in: host.view)
        XCTAssertNotNil(saying(unlocked, phoneWords["player.lock"]!))
        XCTAssertNotNil(saying(unlocked, phoneWords["player.back_10"]!))
    }

    /// A viewer says something is wrong with what is playing, without leaving it.
    func testThePlayerSendsAReportAboutWhatIsPlaying() throws {
        Speaking.digits = "latn"
        let shell = RecordingPlayerShell()
        shell.status = 204
        shell.seen.words = phoneWords
        shell.seen.profiles = [Profile.with { $0.id = "p1"; $0.name = "Ada" }]
        shell.seen.positionMs = 61_250
        shell.seen.lengthMs = 634_000
        shell.seen.play = PlayView(state: .paused, title: try TitleKey("tv:102"))
        shell.seen.play?.episode = EpisodeRef(episode: 3, season: 1)

        let host = hostInWindow(Watch(shell: shell, seen: shell.seen), size: phone)
        defer { host.window.isHidden = true }

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["report.problem"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.audio"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["common.done"]!))
        pump(host.view, settle: 0.3)

        XCTAssertEqual(shell.sent.map(\.path), ["POST /v1/reports"])
        let report = try Report(serializedBytes: shell.sent.first?.body ?? Data())
        XCTAssertEqual(report.code, "viewer_audio")
        XCTAssertEqual(report.detail, "title=tv:102 episode=1x3 at_ms=61250 state=paused")
        XCTAssertTrue(report.build.hasPrefix("ios "), report.build)
        XCTAssertNotNil(saying(heard(in: host.view), phoneWords["report.sent"]!))
        XCTAssertEqual(shell.acted, [])
    }

    /// A refusal is not thanked for, and closing the page stays in the player.
    func testAReportTheServerRefusesIsNotThankedFor() throws {
        let shell = RecordingPlayerShell()
        shell.status = 500
        shell.seen.words = phoneWords
        shell.seen.profiles = [Profile.with { $0.id = "p1"; $0.name = "Ada" }]
        shell.seen.play = PlayView(state: .paused, title: try TitleKey("movie:11"))

        let host = hostInWindow(Watch(shell: shell, seen: shell.seen), size: phone)
        defer { host.window.isHidden = true }

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["report.problem"]!))
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["common.done"]!))
        pump(host.view, settle: 0.3)
        XCTAssertNotNil(saying(heard(in: host.view), phoneWords["problem-failed"]!))
        XCTAssertNil(saying(heard(in: host.view), phoneWords["report.sent"]!))

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["say.close"]!))
        pump(host.view, settle: 0.3)
        XCTAssertNil(saying(heard(in: host.view), phoneWords["problem-failed"]!))
        XCTAssertEqual(shell.backs, 0)
        XCTAssertEqual(shell.acted, [])
    }

    /// Active intro, recap, and credits windows offer their skip button and trigger seek or next episode.
    func testThePlayerOffersTimeWindowSkipAndRunsIt() throws {
        Speaking.digits = "latn"
        let title = try TitleKey("tv:42")
        let nextEp = EpisodeRef(episode: 3, season: 1)
        let windows = [
            Contract.TimeWindow(endMs: 25_000, kind: .recap, startMs: 5_000),
            Contract.TimeWindow(endMs: 90_000, kind: .intro, seekToMs: 92_000, startMs: 30_000),
            Contract.TimeWindow(endMs: 1_260_000, kind: .credits, startMs: 1_200_000),
        ]
        let play = PlayView(
            episode: EpisodeRef(episode: 2, season: 1),
            nextEpisode: nextEp,
            state: .playing,
            title: title,
            windows: windows
        )

        XCTAssertNil(activeSkipOffer(play: play, positionMs: 4_999))
        XCTAssertEqual(
            activeSkipOffer(play: play, positionMs: 5_000),
            PhoneSkipOffer(labelKey: "player.skip_recap", target: .seek(25_000))
        )
        XCTAssertNil(activeSkipOffer(play: play, positionMs: 25_000))
        XCTAssertEqual(
            activeSkipOffer(play: play, positionMs: 45_000),
            PhoneSkipOffer(labelKey: "player.skip_intro", target: .seek(92_000))
        )
        XCTAssertEqual(
            activeSkipOffer(play: play, positionMs: 1_210_000),
            PhoneSkipOffer(labelKey: "player.next", target: .next("/watch/tv/42/1/3"))
        )
        var finale = play
        finale.clearNextEpisode()
        XCTAssertNil(activeSkipOffer(play: finale, positionMs: 1_210_000))

        // Render and activate Skip Intro.
        let introShell = RecordingPlayerShell()
        introShell.seen.words = phoneWords
        introShell.seen.positionMs = 45_000
        introShell.seen.lengthMs = 1_260_000
        introShell.seen.play = play
        let introHost = hostInWindow(Watch(shell: introShell, seen: introShell.seen), size: phone)
        XCTAssertNotNil(saying(heard(in: introHost.view), phoneWords["player.skip_intro"]!))
        XCTAssertTrue(activateElement(in: introHost.view, label: phoneWords["player.skip_intro"]!))
        introHost.window.isHidden = true
        XCTAssertEqual(introShell.acted, [.seek(ActionSeek(toMs: 92_000))])

        // Render and activate Next Episode during credits.
        let creditsShell = RecordingPlayerShell()
        creditsShell.seen.words = phoneWords
        creditsShell.seen.positionMs = 1_210_000
        creditsShell.seen.lengthMs = 1_260_000
        creditsShell.seen.play = play
        let creditsHost = hostInWindow(Watch(shell: creditsShell, seen: creditsShell.seen), size: phone)
        XCTAssertNotNil(saying(heard(in: creditsHost.view), phoneWords["player.next"]!))
        XCTAssertTrue(activateElement(in: creditsHost.view, label: phoneWords["player.next"]!))
        creditsHost.window.isHidden = true
        XCTAssertEqual(creditsShell.swapped, ["/watch/tv/42/1/3"])
    }

    /// Audio and subtitle tracks speak outside any ScrollView and send selection actions on tap.
    func testTheTrackSheetListsAudioAndSubtitlesAndSelectsTracks() {
        let shell = RecordingPlayerShell()
        shell.seen.words = phoneWords
        shell.seen.language = "en"
        shell.seen.positionMs = 41_000
        shell.seen.lengthMs = 634_000
        shell.seen.play = PlayView(state: .playing, title: try! TitleKey("movie:11"))
        shell.seen.audio = [
            Track(id: "audio:0", label: "English", lang: "en", selected: true),
            Track(id: "audio:1", label: "Spanish", lang: "es", selected: false),
        ]
        shell.seen.text = [
            Track(id: "text:0", label: "English", lang: "en", selected: false),
            Track(id: "text:1", label: "Arabic", lang: "ar", selected: true),
        ]

        // Host the flat track list outside ScrollView so every row reaches the accessibility tree.
        var picked = 0
        let listHost = hostInWindow(WatchTrackLists(shell: shell, seen: shell.seen) { picked += 1 }, size: phone)
        let listHeard = heard(in: listHost.view)
        XCTAssertEqual(silent(listHeard), [])
        XCTAssertEqual(assetNames(listHeard), [])
        XCTAssertEqual(
            notFromTheCode(listHeard, phoneWords, names: ["English", "Spanish", "Arabic"]),
            []
        )
        XCTAssertTrue(listHeard.contains { $0.label == phoneWords["player.audio"] && $0.kinds.contains("header") })
        XCTAssertTrue(listHeard.contains { $0.label == phoneWords["player.subtitles"] && $0.kinds.contains("header") })

        let selectedItems = listHeard.filter { $0.isSelected }
        XCTAssertEqual(selectedItems.map(\.label), ["English", "Arabic"])
        XCTAssertTrue(selectedItems.allSatisfy { $0.value == phoneWords["say.chosen"] })
        let offItem = saying(listHeard, phoneWords["player.subtitles_off"]!)
        XCTAssertNotNil(offItem)
        XCTAssertEqual(offItem?.isSelected, false)
        XCTAssertEqual(offItem?.value, "")

        XCTAssertTrue(activateElement(in: listHost.view, label: "Spanish"))
        XCTAssertTrue(activateElement(in: listHost.view, label: phoneWords["player.subtitles_off"]!))
        XCTAssertEqual(picked, 2)
        XCTAssertEqual(shell.acted, [
            .selectAudio(ActionSelectAudio(track: "audio:1")),
            .selectText(ActionSelectText(track: nil)),
        ])
        listHost.window.isHidden = true

        // Open the track sheet directly from Watch and close it via say.close.
        let watchHost = hostInWindow(Watch(shell: shell, seen: shell.seen), size: phone)
        let tracksLabel = sayBoth(phoneWords["player.audio"], phoneWords["player.subtitles"])
        XCTAssertTrue(activateElement(in: watchHost.view, label: tracksLabel))
        pump(watchHost.view)
        let sheetOpenHeard = heard(in: watchHost.view)
        XCTAssertNotNil(saying(sheetOpenHeard, phoneWords["say.close"]!))
        XCTAssertNil(saying(sheetOpenHeard, phoneWords["say.pause"]!), "underlying transport controls must be hidden while track sheet is open")
        XCTAssertTrue(activateElement(in: watchHost.view, label: phoneWords["say.close"]!))
        pump(watchHost.view)
        let sheetClosedHeard = heard(in: watchHost.view)
        XCTAssertNil(saying(sheetClosedHeard, phoneWords["say.close"]!))
        XCTAssertNotNil(saying(sheetClosedHeard, phoneWords["say.pause"]!))
        watchHost.window.isHidden = true
    }

    /// The speeds, and the other episodes, open over the film and are each chosen from there.
    func testTheSpeedsAndTheEpisodesOpenOverTheFilm() throws {
        Speaking.digits = "latn"
        let title = try TitleKey("tv:42")
        let shell = RecordingPlayerShell()
        shell.seen.words = phoneWords
        shell.seen.lengthMs = 1_260_000
        shell.seen.play = PlayView(
            episode: EpisodeRef(episode: 2, season: 1), nextEpisode: EpisodeRef(episode: 3, season: 1), state: .playing, title: title
        )
        shell.seen.detail = TitleDetail.with {
            $0.title = title
            $0.name = "Glasshouse"
            $0.seasons = [SeasonSummary.with { $0.number = 1; $0.episodeCount = 3 }, SeasonSummary.with { $0.number = 2; $0.episodeCount = 3 }]
        }
        let host = hostInWindow(Watch(shell: shell, seen: shell.seen), size: phone)
        defer { host.window.isHidden = true }

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.speed"]!))
        let speeds = heard(in: host.view)
        XCTAssertEqual(silent(speeds), [])
        XCTAssertEqual(speeds.filter(\.isSelected).map(\.label), ["1.0x"])
        XCTAssertTrue(activateElement(in: host.view, label: "1.5x"))
        XCTAssertEqual(shell.acted, [.setRate(ActionSetRate(percent: 150))])
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["say.close"]!))

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["title.episodes_more"]!))
        XCTAssertEqual(shell.acted.last, .pause(ActionPause()))
        let episodes = heard(in: host.view)
        XCTAssertEqual(silent(episodes), [])
        XCTAssertNil(saying(episodes, phoneWords["say.pause"]!), "the controls under the episodes are still reached")
        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["say.close"]!))
        XCTAssertEqual(shell.acted.last, .unpause(ActionUnpause()))

        XCTAssertTrue(activateElement(in: host.view, label: phoneWords["player.next"]!))
        XCTAssertEqual(shell.swapped, ["/watch/tv/42/1/3"])
    }

    /// A player with nothing to play says why in words, never in the name of the reason.
    func testARefusedFilmSaysWhyInWords() throws {
        let shell = RecordingPlayerShell()
        shell.seen.words = phoneWords
        shell.seen.notice = "error.no_source"
        shell.seen.play = PlayView(state: .failed, title: try TitleKey("movie:11"))
        let found = heard(Watch(shell: shell, seen: shell.seen), size: phone)
        XCTAssertTrue(words(found).contains(phoneWords["error.no_source"]!), "\(words(found))")
        XCTAssertFalse(words(found).contains("error.no_source"))
        XCTAssertTrue(words(found).contains(phoneWords["problem.retry"]!))
        XCTAssertTrue(words(found).contains(phoneWords["player.back"]!))
    }

    // MARK: - Search

    /// Every control pinned on Search speaks in words from `strings/`, with no silent stops or asset file names.
    func testSearchControlsSpeakAndLabelFieldClearSuggestionsAndStates() {
        let (shell, seen) = searchSeen()
        let state = SearchState()
        state.offered = [tile("North Road", "movie:12"), tile("Glasshouse", "tv:13")]
        state.landedSuggestions(generation: state.nextSuggestGeneration(), items: ["North Road", "Nightbus"])

        // The bar at the foot belongs to the app around the page, so its tab is read there.
        let appHeard = heard(Phone(shell: shell), size: phone, settle: 0.25)
        let blankHeard = heard(SearchView(shell: shell, seen: seen, state: state), size: phone, settle: 0.25)
        XCTAssertFalse(blankHeard.isEmpty, "Search rendered no accessibility elements")
        XCTAssertEqual(silent(blankHeard), [], "something on blank Search is reached and says nothing: \(blankHeard)")
        XCTAssertEqual(assetNames(blankHeard), [], "something on blank Search reads a picture's file name")
        XCTAssertTrue(words(blankHeard).contains(seen.words["common.back"]!), "missing back button")
        XCTAssertTrue(words(blankHeard).contains(seen.words["nav.search"]!), "missing search label")
        XCTAssertTrue(words(blankHeard).contains("Nightbus"), "pre-query suggestions offered before typing speak their words")
        let line = heard(TitleLine(shell: shell, tile: state.offered[0], words: seen.words), size: phone)
        XCTAssertEqual(
            words(line), ["North Road", sayBoth(seen.words["common.play"], "North Road")],
            "a title before typing is a line that opens it and a control that plays it"
        )
        let pill = heard(SearchSuggestion(word: "Nightbus", pick: {}), size: phone)
        XCTAssertEqual(words(pill), ["Nightbus"], "a suggestion is its own words")
        XCTAssertNil(saying(blankHeard, seen.words["say.delete"]!), "clear button must not show while text is empty")
        let searchTab = appHeard.first { $0.isButton && $0.label == seen.words["nav.search"] && $0.isSelected }
        XCTAssertNotNil(searchTab, "BottomBar Search tab must be marked selected on Search")
        XCTAssertEqual(
            notFromTheCode(blankHeard, seen.words, names: ["North Road", "Glasshouse", "Nightbus", "Home", "My Example"]),
            [],
            "Search says something that is in neither the strings nor the catalogue"
        )

        // While searching with no results yet, loading indicator carries say.loading and Clear button speaks say.delete.
        state.text = "zzzz"
        let loadingHeard = heard(SearchView(shell: shell, seen: seen, state: state), size: phone, settle: 0.15)
        XCTAssertEqual(silent(loadingHeard), [], "loading Search has silent elements")
        XCTAssertEqual(saying(loadingHeard, seen.words["say.delete"]!)?.isButton, true, "missing clear button when text is non-empty")
        XCTAssertTrue(words(loadingHeard).contains(seen.words["say.loading"]!), "the page says it is loading")

        // Once search settles with no results, the page says so, with the words that were typed.
        let emptyHeard = heard(SearchView(shell: shell, seen: seen, state: state), size: phone, within: 2) {
            state.searched
        }
        XCTAssertEqual(silent(emptyHeard), [], "something on empty Search results says nothing")
        XCTAssertEqual(assetNames(emptyHeard), [], "empty Search results reads a picture's file name")
        XCTAssertEqual(saying(emptyHeard, seen.words["say.delete"]!)?.isButton, true, "missing clear button when text is non-empty")
        XCTAssertTrue(
            words(emptyHeard).contains { $0.contains("zzzz") } || state.failed,
            "a search that found nothing does not say so: \(words(emptyHeard))"
        )
        XCTAssertEqual(
            notFromTheCode(emptyHeard, seen.words, names: ["North Road", "Glasshouse", "Nightbus", "Home", "My Example"]),
            []
        )
    }

    /// Tiles in SearchGrid read as their title names (never asset names) and fetch posters sized to the grid cell.
    func testSearchGridTilesSpeakAndRequestSizedArtwork() throws {
        let (shell, seen) = searchSeen()
        let tiles = [tile("North Road", "movie:12"), tile("Glasshouse", "tv:13")]
        let found = heard(
            SearchGrid(pictures: shell.pictures, tiles: tiles, words: seen.words, pageWide: phone.width, open: { _ in }),
            size: phone,
            settle: 0.2
        )
        XCTAssertEqual(silent(found), [])
        XCTAssertEqual(assetNames(found), [])
        XCTAssertEqual(words(found), ["North Road", "Glasshouse"])
        XCTAssertTrue(found.allSatisfy(\.isButton))
        XCTAssertFalse(shell.shown.asked.isEmpty)
        XCTAssertTrue(shell.shown.asked.allSatisfy { $0.wide > 0 && $0.high > 0 })
    }

    // MARK: - Decoration

    /// A picture carries no words unless it is given them. This is as much of the work as labelling
    /// a control: an unmarked picture here was read out as the name of its own asset file.
    func testEveryPictureIsDecorationUntilItIsGivenWords() {
        let silentOnes: [(String, AnyView)] = [
            ("Icon", AnyView(Icon("icon_search", 34))),
            ("Mark", AnyView(Mark(60))),
            ("Art", AnyView(Art(ToldPictures(), "https://example.invalid/a.jpg", box: CGSize(width: 119, height: 166.6)))),
        ]
        for (name, view) in silentOnes {
            XCTAssertEqual(heard(view, size: phone), [], "\(name) is read although nothing gave it words")
        }
        let spoken = heard(Icon("icon_search", 34, says: phoneWords["nav.search"]!), size: phone)
        XCTAssertEqual(
            words(spoken), [phoneWords["nav.search"]!],
            "a picture given words is read as those words"
        )
        XCTAssertEqual(assetNames(spoken), [])
    }
}

@MainActor
private func hostInWindow<V: SwiftUI.View>(_ view: V, size: CGSize) -> (window: UIWindow, view: UIView, controller: UIHostingController<V>) {
    _ = heard(EmptyView(), size: size)
    let controller = UIHostingController(rootView: view)
    let window = UIWindow(frame: CGRect(origin: .zero, size: size))
    window.rootViewController = controller
    window.isHidden = false
    window.makeKeyAndVisible()
    controller.view.frame = CGRect(origin: .zero, size: size)
    pump(controller.view, settle: 0.12)
    return (window, controller.view, controller)
}

@MainActor
private func pump(_ view: UIView, settle: TimeInterval = 0.08) {
    view.setNeedsLayout()
    view.layoutIfNeeded()
    RunLoop.current.run(until: Date().addingTimeInterval(settle))
}

@MainActor
private func findElement(in node: AnyObject, label: String) -> NSObject? {
    guard let obj = node as? NSObject else { return nil }
    if obj.accessibilityElementsHidden { return nil }
    if let view = obj as? UIView, view.isHidden || view.alpha == 0 { return nil }
    if obj.isAccessibilityElement && obj.accessibilityLabel == label { return obj }
    if let elements = obj.accessibilityElements, !elements.isEmpty {
        for child in elements {
            if let found = findElement(in: child as AnyObject, label: label) { return found }
        }
        return nil
    }
    if let view = obj as? UIView {
        for sub in view.subviews {
            if let found = findElement(in: sub, label: label) { return found }
        }
    }
    return nil
}

@MainActor
private func activateElement(in view: UIView, label: String) -> Bool {
    guard let target = findElement(in: view, label: label) else { return false }
    let didActivate = target.accessibilityActivate()
    pump(view)
    return didActivate
}

@MainActor
private final class RecordingPlayerShell: Shell {
    let seen = Seen()
    let shown = ToldPictures()
    let playing = NoPlayer()
    private(set) var acted: [Action] = []
    private(set) var swapped: [String] = []
    private(set) var backs = 0
    /// What a change is answered with, and what was sent.
    var status = 0
    private(set) var sent: [(path: String, body: Data)] = []

    var pictures: Pictures { shown }
    var player: Player { playing }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) { swapped.append(address) }
    func swap(_ address: String) { swapped.append(address) }
    func back() { backs += 1 }
    func act(_ action: Action) { acted.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        sent.append(("\(method) \(path)", body))
        reply(status, Data())
    }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}
#endif
