#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// The pages round the titles: the door, the profiles, notifications, settings and help.
///
/// Each is read by its parts, for the reason written in `Speech.swift`: what scrolls cannot be
/// read here. Every part is held to the same three rules: it says something, it says it in words
/// and not a picture's name, and it is large enough to look at.
@MainActor
final class PagesTests: XCTestCase {
    private func hold(_ name: String, _ found: [Heard], least: Int, file: StaticString = #filePath, line: UInt = #line) {
        let controls = found.filter(\.isButton)
        XCTAssertGreaterThanOrEqual(controls.count, least, "\(name) reached a reader with too few controls", file: file, line: line)
        XCTAssertEqual(silent(found), [], "something on \(name) says nothing", file: file, line: line)
        XCTAssertEqual(assetNames(found), [], "something on \(name) reads out a picture's name", file: file, line: line)
        XCTAssertEqual(found.filter(\.isSelected).map(\.label), [], "\(name) claims to know what is looked at", file: file, line: line)
        for (index, one) in controls.enumerated() {
            XCTAssertGreaterThanOrEqual(
                min(one.frame.width, one.frame.height), Reach.target, "\(name): \(one.label) is \(one.frame.size)", file: file, line: line
            )
            for other in controls[(index + 1)...] {
                let apart = hypot(one.frame.midX - other.frame.midX, one.frame.midY - other.frame.midY)
                XCTAssertGreaterThanOrEqual(apart, Reach.between, "\(name): \(one.label) and \(other.label)", file: file, line: line)
            }
        }
    }

    // MARK: - The door and signing in

    func testTheDoorOffersTheTelevisionsThreeWays() {
        let shell = aBrowsingShell()
        let found = heardAtLeast(DoorWays(seen: shell.seen, page: aPage, help: {}, enter: {}), 3)
        hold("the door", found, least: 3)
        XCTAssertEqual(words(found), ["door.help", "door.sign_in", "door.join"].map { visionWords[$0]! })
    }

    func testTheDoorsTopSaysWhichCardIsShown() {
        let shell = aBrowsingShell()
        let first = heardAtLeast(DoorTop(seen: shell.seen, page: aPage, card: 0, titles: true, show: { _ in }, enter: {}), 2)
        let later = heardAtLeast(DoorTop(seen: shell.seen, page: aPage, card: 2, titles: true, show: { _ in }, enter: {}), 3)
        hold("the door's top", later, least: 3)
        XCTAssertEqual(saying(first, visionWords["nav.home"]!)?.value, visionWords["say.chosen"]!)
        XCTAssertEqual(saying(later, visionWords["door.trending"]!)?.value, visionWords["say.chosen"]!)
        XCTAssertNil(saying(first, visionWords["door.sign_in"]!), "the way in is on the card itself while the showreel is shown")
    }

    // MARK: - Profiles

    func testFiveProfilesFitIncludingTheAddButton() {
        for page in [Page(760, 620), Page(windowLeast.width, windowLeast.height)] {
            let size = ProfileTile.size(for: page)
            let tile = AddProfileTile(word: "Add Profile", page: page, size: size) {}
            let width = ImageRenderer(content: tile).cgImage?.width ?? 0
            XCTAssertGreaterThanOrEqual(CGFloat(width), Reach.target)
            XCTAssertLessThanOrEqual(CGFloat(width * 5) + 4 * page.of(32), page.inner)
        }
    }

    func testAProfileSaysItsNameItsLockAndItsPencil() {
        let shell = aBrowsingShell()
        var locked = person("Sam", "p2")
        locked.hasPin_p = true
        let size = ProfileTile.size(for: aPage)
        let tile = { (who: Profile, editing: Bool) in
            ProfileTile(pictures: shell.shown, person: who, server: "", words: visionWords, page: aPage, size: size, editing: editing) {}
        }
        let open = heardAtLeast(tile(person("Ibrahim", "p1"), false), 1)
        let shut = heardAtLeast(tile(locked, false), 1)
        let edit = heardAtLeast(tile(person("Ibrahim", "p1"), true), 1)
        let add = heardAtLeast(AddProfileTile(word: "Add Profile", page: aPage, size: size) {}, 1)
        hold("a profile", open, least: 1)
        hold("an add tile", add, least: 1)
        XCTAssertEqual(words(open), ["Ibrahim"])
        XCTAssertEqual(words(shut), [visionWords["say.profile_locked"]!.fill("name", "Sam")])
        XCTAssertEqual(words(edit), [visionWords["profile.edit"]! + "\nIbrahim"])
        XCTAssertEqual(words(add), ["Add Profile"])
    }

    /// A name of two lines makes its tile taller. The row of faces measures a tile by itself before it
    /// has a width, and a tile that promised one line there stood higher than the faces beside it.
    func testALongProfileNameKeepsItsFaceInLine() {
        let size = ProfileTile.size(for: aPage)
        // Drawn with no size offered, which is the question a row that scrolls sideways asks.
        let tall = { (view: AnyView) in ImageRenderer(content: view).cgImage?.height ?? 0 }
        let face = { (name: String) in
            AnyView(ProfileTile(pictures: aBrowsingShell().shown, person: person(name, "p1"), server: "", words: visionWords, page: aPage, size: size) {})
        }
        let add = { (word: String) in AnyView(AddProfileTile(word: word, page: aPage, size: size) {}) }
        XCTAssertGreaterThan(tall(add("إضافة ملف شخصي جديد")), tall(add("Add")) + 12, "the add tile measures itself as one line")
        XCTAssertGreaterThan(tall(face("Grandmother and Grandfather")), tall(face("Sam")) + 12, "a face measures its name as one line")
    }

    /// A field's prompt stands beside the picture that opens the field, in both directions.
    func testAFieldStartsWhereTheLanguageStarts() {
        for (way, atRight) in [(LayoutDirection.leftToRight, false), (.rightToLeft, true)] {
            for (name, view) in [
                ("search", AnyView(SearchField(text: .constant(""), word: "Search", clearWord: "Delete", page: aPage))),
                ("a form", AnyView(Field(text: .constant(""), word: "Email", page: aPage))),
            ] {
                let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 900, height: 200))
                window.rootViewController = UIHostingController(rootView: view.background(.black).environment(\.layoutDirection, way))
                window.rootViewController?.view.backgroundColor = .black
                window.makeKeyAndVisible()
                window.layoutIfNeeded()
                RunLoop.current.run(until: Date().addingTimeInterval(0.1))
                defer { window.isHidden = true }
                let format = UIGraphicsImageRendererFormat()
                format.scale = 1
                let picture = UIGraphicsImageRenderer(size: window.bounds.size, format: format).image { context in
                    window.layer.render(in: context.cgContext)
                }
                guard let image = picture.cgImage, let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else {
                    return XCTFail("\(name) was not drawn")
                }
                // The columns with ink in them: the prompt, and the picture before it where there is one.
                let inked = (0..<image.width).filter { x in
                    (0..<image.height).contains { y in bytes[y * image.bytesPerRow + x * image.bitsPerPixel / 8 + 1] > 110 }
                }
                guard let first = inked.first, let last = inked.last else { return XCTFail("\(name) shows no prompt") }
                XCTAssertTrue(atRight ? first > image.width / 2 : last < image.width / 2, "\(name) starts at the wrong side, \(way)")
            }
        }
    }

    func testEmptyPinPlacesAreOutlinedAndTheNextOneIsBrighter() {
        for typed in ["", "12"] {
            let pad = PinPad(count: 4, words: visionWords, page: aPage, full: { _ in }, typed: .constant(typed))
            guard let image = ImageRenderer(content: pad.background(Back)).cgImage,
                  let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else { return XCTFail("No PIN pad") }
            for index in typed.count..<4 {
                let x = image.width / 2 + (index - 2) * 68 + 28
                let rim = (0..<4).map { bytes[$0 * image.bytesPerRow + x * image.bitsPerPixel / 8 + 1] }.max()!
                XCTAssertGreaterThan(rim, 100)
                XCTAssertEqual(rim > 200, index == typed.count)
            }
        }
    }

    func testEveryKeyOfThePinPadIsBigEnoughToLookAt() {
        let pad = PinPad(count: 4, words: visionWords, page: aPage, full: { _ in }, typed: .constant("12"))
        let found = heardAtLeast(pad, 12)
        hold("the PIN pad", found, least: 11)
        XCTAssertEqual(saying(found, visionWords["say.pin"]!)?.value, "2", "the pad says how many digits are in, never which")
    }

    func testWhatTheServerSaysAboutAPinIsSaid() {
        XCTAssertEqual([0, 403, 429, 500].map(pinRefusal), ["error.no_server", "error.pin_wrong", "error.rate_limited", "error.try_again"])
    }

    func testAHelloWithoutLimitsKeepsTheUsualOnes() {
        let limits = GateLimits(nil)
        XCTAssertEqual([limits.profiles, limits.name, limits.pin], [5, 32, 4])
        let sent = GateLimits(Hello.with { $0.limits = Limits.with { $0.profilesMax = 7 } })
        XCTAssertEqual([sent.profiles, sent.name, sent.pin], [7, 32, 4])
    }

    func testThePictureWornNowIsOfferedAfterTheFirstSet() {
        let sets = AvatarSets.with {
            $0.sets = ["One", "Two"].map { name in AvatarSet.with { $0.name = name; $0.pictures = [AvatarPicture.with { $0.path = "/a" }] } }
        }
        XCTAssertEqual(pictureSets(sets, worn: "/w", history: "History").map(\.name), ["One", "History", "Two"])
        XCTAssertEqual(pictureSets(sets, worn: nil, history: "History").map(\.name), ["One", "Two"])
    }

    func testAnUnnamedProfileCardLeavesNoSilentElement() {
        let shell = aBrowsingShell()
        let unnamed = ProfileCard(
            pictures: shell.shown, person: person("+", "new"), server: "", under: "", named: false, page: aPage
        )
        let found = heard(unnamed, size: aWindow, settle: 0.4)
        XCTAssertEqual(silent(found), [], "an unnamed profile card reached a reader saying nothing")
    }

    // MARK: - Notifications

    func testANoticeIsOneStopAndSaysWhetherItIsRead() {
        let shell = aBrowsingShell()
        let line = { (unread: Bool) in
            NoticeLine(pictures: shell.shown, notice: aNotice("1", unread: unread), words: visionWords, page: aPage, act: {})
        }
        let new = heardAtLeast(line(true), 1), old = heardAtLeast(line(false), 1)
        hold("a notice", new, least: 1)
        XCTAssertEqual(new.count, 1)
        XCTAssertEqual(new.first?.value, visionWords["say.unread"]!)
        XCTAssertEqual(old.first?.value, "")
        XCTAssertTrue(new.first?.label.contains(visionWords["notification.new_season"]!) == true)
    }

    func testOpeningANoticeReadsItAndTheNewerOnes() {
        let items = ["1", "2", "3"].map { aNotice($0, unread: true) }
        XCTAssertEqual(readTo("2", items).map(\.unread), [false, false, true])
        XCTAssertEqual(readTo("9", items).map(\.unread), [true, true, true])
    }

    func testNotificationsPageOnAndDeduplicate() async throws {
        let shell = NoShell()
        let first = try Notifications.with {
            $0.items = [aNotice("1", unread: true), aNotice("2", unread: true)]
            $0.hasMore_p = true
            $0.cursor = "c2"
        }.serializedData()
        let second = try Notifications.with {
            $0.items = [aNotice("2", unread: true), aNotice("3", unread: false)]
            $0.hasMore_p = false
        }.serializedData()
        shell.replies = [
            "/v1/notifications": (200, first),
            "/v1/notifications?cursor=c2": (200, second),
        ]
        let feed = NoticeFeed()
        await feed.load(shell)
        XCTAssertEqual(feed.items.map(\.id), ["1", "2"])
        XCTAssertEqual(feed.next, "c2")
        await feed.more(shell)
        XCTAssertEqual(feed.items.map(\.id), ["1", "2", "3"])
        XCTAssertNil(feed.next)
        await feed.more(shell)
        XCTAssertEqual(shell.asks, ["/v1/notifications", "/v1/notifications?cursor=c2"])
    }

    func testBrowsePagingAppendsSectionsAndStopsWithoutACursor() async throws {
        let shell = NoShell()
        let page1 = try More.with {
            $0.sections = [section("extra-1", "More Drama", .row, [tile("Nightbus", "movie:104")])]
            $0.cursor = "m2"
        }.serializedData()
        let page2 = try More.with {
            $0.sections = [section("extra-2", "More Sci-Fi", .row, [tile("Paper Moon", "tv:106")])]
        }.serializedData()
        shell.replies = [
            "/v1/more/m1": (200, page1),
            "/v1/more/m2": (200, page2),
        ]
        let more = MoreRows()
        more.cursor = "m1"
        await more.loadMore(shell)
        XCTAssertEqual(more.extra.map(\.id), ["extra-1"])
        XCTAssertEqual(more.cursor, "m2")
        await more.loadMore(shell)
        XCTAssertEqual(more.extra.map(\.id), ["extra-1", "extra-2"])
        XCTAssertNil(more.cursor)
        await more.loadMore(shell)
        XCTAssertEqual(shell.asks, ["/v1/more/m1", "/v1/more/m2"])
    }

    // MARK: - Settings

    func testTheChosenSectionUsesTheBrightPill() {
        for chosen in [true, false] {
            let line = PickLine(word: "Playback", chosen: chosen, chosenWord: "Selected", page: aPage) {}
            let view = line.frame(width: 320).background(Back)
            guard let image = ImageRenderer(content: view).cgImage, let data = image.dataProvider?.data,
                  let bytes = CFDataGetBytePtr(data) else { return XCTFail("No section") }
            let level = bytes[image.height / 2 * image.bytesPerRow + (image.width - 24) * image.bitsPerPixel / 8 + 1]
            XCTAssertEqual(level > 220, chosen)
        }
    }

    func testEverySettingsSectionFitsInTheSmallWindow() {
        let page = Page(760, 620)
        let sections = Columns(page: page) {
            ForEach(SettingsPlace.allCases, id: \.self) { place in
                PickLine(word: visionWords[place.rawValue]!, chosen: place == .playback, chosenWord: "Selected", page: page) {}
            }
        } shown: { Text("Content") }
        let found = heard(sections, size: CGSize(width: page.width, height: 460), settle: 0.4)
        hold("sections", found, least: SettingsPlace.allCases.count)
        for button in found where button.isButton {
            XCTAssertGreaterThanOrEqual(button.frame.minX, 0, button.label)
            XCTAssertLessThanOrEqual(button.frame.maxX, page.width, button.label)
            XCTAssertLessThanOrEqual(button.frame.maxY, 220, button.label)
        }
    }

    func testTheSettingsAreTheTelevisions() {
        XCTAssertEqual(
            SettingsPlace.allCases.map(\.rawValue),
            ["playback", "languages", "subtitles", "history", "devices", "account", "about"].map { "settings." + $0 }
        )
        var kept = SettingsKept()
        kept.languages = [("en", "English"), ("ar", "العربية")].map { code, name in Language.with { $0.code = code; $0.name = name; $0.dir = .ltr } }
        kept.reading = "ar"
        kept.colour = "#ffff00"
        let rows = { settingsRows($0, kept, visionWords, language: "en") }
        XCTAssertEqual(rows(.languages).map(\.value), ["English", "العربية"])
        XCTAssertEqual(rows(.subtitles).map(\.value), ["Medium", "Yellow", "None"])
        XCTAssertEqual(rows(.playback).map(\.move), [.autoplayNext, .autoplayPreviews])
        for place in SettingsPlace.allCases {
            XCTAssertFalse(rows(place).contains { $0.label.isEmpty }, "\(place) has a row with no words")
        }
    }

    func testDevicesShowNamesWithoutProtocolWords() {
        let kept = SettingsKept(devices: [
            DeviceSession.with { $0.name = "Phone"; $0.current = true; $0.class = .phone },
            DeviceSession.with { $0.name = "Living Room TV"; $0.class = .tv },
        ])
        for here in ["This device", "هذا الجهاز"] {
            let rows = settingsRows(.devices, kept, ["settings.device_this": here], language: "en")
            XCTAssertEqual(rows.prefix(2).map(\.label), [here, "Living Room TV"])
        }
    }

    func testThisDeviceCannotBeSignedOutFromTheList() {
        var kept = SettingsKept()
        kept.devices = [("a", true), ("b", false)].map { id, here in
            DeviceSession.with { $0.id = id; $0.name = id; $0.current = here; $0.class = .tv; $0.lastSeenMs = 0 }
        }
        XCTAssertEqual(
            settingsRows(.devices, kept, visionWords, language: "en").map(\.move),
            [nil, .ask(.removeDevice("b")), .ask(.removeOthers), .pair]
        )
    }

    func testARowSaysWhatItIsAndHowItStandsApart() {
        let found = heardAtLeast(ListRow(label: "Autoplay", value: "On", page: aPage, act: {}), 1)
        hold("a row", found, least: 1)
        XCTAssertEqual(found.map { [$0.label, $0.value] }, [["Autoplay", "On"]])
    }

    func testAQuestionOffersBothAnswers() {
        let found = heardAtLeast(Asked(words: "Sure?", page: aPage, yes: "Yes", no: "No", careful: true, act: {}, leave: {}), 3)
        hold("a question", found, least: 2)
        XCTAssertEqual(words(found), ["Sure?", "Yes", "No"])
    }

    // MARK: - Help

    func testAChildAndAStrangerAreOfferedOnlyWhatTheyMayOpen() {
        XCTAssertEqual(helpPlaces(signedIn: true, kids: false), HelpPlace.allCases)
        XCTAssertFalse(helpPlaces(signedIn: true, kids: true).contains(.settings))
        XCTAssertEqual(helpPlaces(signedIn: false, kids: false), [.device, .network, .centre, .contact, .check, .reload])
    }
}

@MainActor
func aNotice(_ id: String, unread: Bool) -> NoticeItem {
    NoticeItem.with {
        $0.id = id
        $0.kind = .newSeason
        $0.unread = unread
        $0.tile = tile("Salt Road", "tv:107")
    }
}
#endif
