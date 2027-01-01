#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesPhone

/// Each address draws its own page. Until 2026-12-29 New & Popular, the viewer's own page, the list
/// and the games were all drawn as Home.
@MainActor
final class PageTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)

    private func app(_ screen: ScreenName, _ sections: [Contract.Section]?) -> (NoShell, [Heard]) {
        let (shell, seen) = homeSeen()
        seen.nav += [NavItem(id: "new", label: "New & Popular", screen: .new), NavItem(id: "games", label: "Games", screen: .games)]
        seen.route = RouteTarget(screen: screen, target: .screen)
        seen.screen = sections.map { Screen(name: screen, sections: $0, ttlS: 60) }
        return (shell, heard(Phone(shell: shell), size: phone, settle: 0.6))
    }

    func testTheViewersPageIsHeadedByTheirNameAndNotByHome() {
        let (_, found) = app(.mine, [])
        XCTAssertTrue(words(found).contains(sayBoth("Ibrahim", phoneWords["profile.settings"])), "\(words(found))")
        XCTAssertEqual(silent(found), [])
        XCTAssertEqual(assetNames(found), [])
        XCTAssertTrue(found.contains { $0.isSelected && $0.label == "My Example" }, "the bar does not say where the viewer is")
    }

    func testMineDrawsRowsInExactServerOrder() {
        let liked = phoneWords["row.liked"]!
        let list = phoneWords["row.my_list"]!
        let watching = phoneWords["row.continue_watching"]!
        let (_, found) = app(.mine, [
            section("liked", liked, .row, [tile("Harbour", "movie:14")]),
            section("my-list", list, .row, [tile("North Road", "movie:12")]),
            section("continue", watching, .continue, [tile("Signal", "tv:16", percent: 42)]),
        ])
        let likedY = found.first { $0.label == liked }?.frame.minY
        let listY = found.first { $0.label == list }?.frame.minY
        let watchingY = found.first { $0.label == watching }?.frame.minY
        XCTAssertNotNil(likedY)
        XCTAssertNotNil(listY)
        XCTAssertNotNil(watchingY)
        if let likedY, let listY, let watchingY {
            XCTAssertLessThan(likedY, listY, "liked must appear above my-list when sent first by server")
            XCTAssertLessThan(listY, watchingY, "my-list must appear above continue when sent before it by server")
        }
    }

    /// A page keeps what it drew while the next answer is on its way, but never across a switch of
    /// profile: a child would stand on a grown up's page, with its buttons.
    func testAPageOfTheProfileThatWasLeftIsNotHeldUntilTheNextOneComes() {
        func inside(_ profile: String) -> Contract.View {
            Contract.View.with {
                $0.session = SessionView.with {
                    $0.state = .signedIn
                    $0.profile = profile
                    $0.scope = "u1/\(profile)"
                }
            }
        }
        for screen in [ScreenName.home, .new, .mine] {
            let (shell, seen) = homeSeen()
            seen.take(inside("p1"))
            seen.route = RouteTarget(screen: screen, target: .screen)
            seen.screen = Screen(name: screen, sections: [section("one", "Picked", .row, [tile("Glasshouse", "tv:13")])], ttlS: 60)
            let window = UIWindow(frame: CGRect(origin: .zero, size: phone))
            window.rootViewController = UIHostingController(rootView: Phone(shell: shell))
            window.makeKeyAndVisible()
            func spoken() -> Bool {
                RunLoop.current.run(until: Date().addingTimeInterval(0.8))
                return words(heard(in: window)).contains { $0.contains("Glasshouse") }
            }
            XCTAssertTrue(spoken(), "\(screen)")
            seen.take(inside("p2"))
            XCTAssertFalse(spoken(), "\(screen) still shows the page of the one before")
            window.isHidden = true
        }
    }

    func testGamesHasAPageOfItsOwnThatSaysWhatIsThere() {
        let (_, found) = app(.games, nil)
        XCTAssertTrue(words(found).contains("Games"))
        XCTAssertTrue(words(found).contains(phoneWords["games.soon"]!), "\(words(found))")
        XCTAssertTrue(words(found).contains(phoneWords["common.back"]!))
    }

    func testNewAndPopularIsNamedAndGoesBack() {
        let (_, found) = app(.new, [section("coming", "Coming This Week", .row, [tile("Harbour", "movie:14")])])
        XCTAssertTrue(words(found).contains("New & Popular"), "\(words(found))")
        XCTAssertTrue(words(found).contains(phoneWords["common.back"]!))
        XCTAssertFalse(words(found).contains(phoneWords["nav.categories"]!), "Home's chips stand on the page")
    }

    /// The bar stands over the main pages, a title and the notices, and is taken away on the list
    /// and in the settings.
    func testTheBarStaysWhereTheReferenceKeepsIt() {
        for (screen, stays) in [(ScreenName.mine, true), (.new, true), (.games, true), (.notifications, true), (.myList, false), (.settings, false)] {
            let (_, found) = app(screen, [])
            XCTAssertEqual(words(found).contains("My Example"), stays, "\(screen): \(words(found))")
        }
    }

    /// A page the service never sent says so and offers to ask again. It was a black screen before.
    func testAPageThatWasRefusedSaysSoAndAsksAgain() {
        let (shell, seen) = homeSeen()
        seen.screen = nil
        seen.offline = true
        let found = heard(Phone(shell: shell), size: phone, settle: 0.4)
        XCTAssertTrue(words(found).contains(phoneWords["problem.offline"]!), "\(words(found))")
        XCTAssertTrue(words(found).contains(phoneWords["problem.retry"]!))
    }

    func testAPageStillOnItsWaySaysItIsLoading() {
        let (shell, seen) = homeSeen()
        seen.screen = nil
        let found = heard(Phone(shell: shell), size: phone, settle: 0.4)
        XCTAssertTrue(words(found).contains(phoneWords["say.loading"]!), "\(words(found))")
        XCTAssertFalse(words(found).contains(phoneWords["problem.retry"]!))
    }

    /// The core keeps the page before this one until the answer lands. That page is not this one.
    func testAnotherPagesRowsAreNotDrawnAsThisPages() {
        let (shell, seen) = homeSeen()
        seen.route = RouteTarget(screen: .films, target: .screen)
        let found = heard(Phone(shell: shell), size: phone, settle: 0.4)
        XCTAssertTrue(words(found).contains(phoneWords["say.loading"]!), "\(words(found))")
        XCTAssertFalse(words(found).contains("The Deep"), "Home's billboard stands on Films")
    }

    func testTheBarFollowsTheRouteAndATitleLeavesItAlone() {
        let seen = Seen()
        let place = Place()
        place.follow(RouteTarget(screen: .mine, target: .screen), seen)
        XCTAssertEqual(place.tab, .mine)
        place.follow(RouteTarget(target: .title, title: try! TitleKey("movie:1")), seen)
        XCTAssertEqual(place.tab, .mine, "a title opened from a tab stays in it")
        place.follow(RouteTarget(screen: .genre, target: .screen), seen)
        XCTAssertEqual(place.tab, .home)
    }

    /// The same notice counter tells a refusal of this page from one said before it was asked for.
    func testOnlyANoticeSaidSinceThePageWasAskedForIsItsRefusal() {
        let seen = Seen()
        seen.notices = 4
        let place = Place()
        place.follow(RouteTarget(screen: .mine, target: .screen), seen)
        XCTAssertFalse(place.refused(seen))
        seen.notices = 5
        XCTAssertTrue(place.refused(seen))
    }

    func testAPagesAddressLeadsBackToIt() {
        XCTAssertEqual(RouteTarget(screen: .new, target: .screen).address, Address.new)
        XCTAssertEqual(RouteTarget(genre: "28", screen: .genre, target: .screen).address, Address.genre + "28")
        XCTAssertEqual(RouteTarget(target: .title, title: try! TitleKey("tv:9")).address, "/title/tv-9")
        XCTAssertEqual(RouteTarget(target: .kidsHome).address, Address.kids)
    }

    /// The bar's own tab tapped again goes up its page, and a tab under a title goes back to it.
    func testATabTappedAgainGoesToTheTopOfItsPage() {
        let (shell, seen) = homeSeen()
        var tops = 0
        let bar = { makeBarItems(shell: shell, seen: seen, here: "home") { tops += 1 } }
        bar()[0].go()
        XCTAssertEqual(tops, 1)
        seen.route = RouteTarget(target: .title, title: try! TitleKey("tv:9"))
        bar()[0].go()
        XCTAssertEqual(tops, 1, "from a title the tab opens the page rather than scrolling one that is not there")
    }

    /// Dates are the viewer's: their month names, their digits, and the day the service sent
    /// whatever the clock's own zone is.
    func testADayIsWrittenInTheViewersLanguage() {
        let day = try! CalendarDay("2026-10-06")
        let was = Speaking.digits
        defer { Speaking.digits = was }
        Speaking.digits = "latn"
        XCTAssertEqual(dayWords(day, "en_GB"), "6 Oct")
        Speaking.digits = "arab"
        XCTAssertTrue(dayWords(day, "ar").contains("٦"), dayWords(day, "ar"))
    }

    /// A tablet's tiles and billboard are the store picture's: 6.2 tiles across and a card 2.16
    /// times as wide as it is tall. A phone keeps its measured sizes.
    func testATabletsTilesAndBillboardAreItsOwn() {
        XCTAssertEqual(tileBox(393), CGSize(width: tileWide, height: tileHigh))
        XCTAssertEqual((1180 - 12) / (tileBox(1180).width + 6), 6.2, accuracy: 0.4)
        XCTAssertEqual(billboardHigh(CGSize(width: 393, height: 852)), 353 / 0.712, accuracy: 0.5)
        XCTAssertEqual(billboardHigh(CGSize(width: 1180, height: 820)), 1140 / 2.16, accuracy: 0.5)
        // A short phone caps the billboard so Play and My List stay above the floating bottom bar.
        XCTAssertLessThanOrEqual(billboardHigh(CGSize(width: 375, height: 667)), 422.5)
    }

    /// The pictures drawn here are decoration: beside each stand the words that say the same.
    func testOurOwnPicturesAreNotRead() {
        for subject in ShelfArt.Subject.allCases {
            XCTAssertEqual(heard(ShelfArt(subject), size: phone), [], "\(subject)")
        }
        let shelf = heard(EmptyShelf(art: .chest, title: "My List", help: "Nothing yet", action: "Home"), size: phone)
        XCTAssertTrue(words(shelf) == ["My List", "Nothing yet", "Home"])
    }

    func testSameHeroPixelsYieldExactSharedAmbientTintSides() {
        let warm: [UInt8] = [210, 120, 45, 255, 180, 90, 30, 255, 30, 35, 50, 255, 200, 110, 40, 255]
        let harbour: [UInt8] = [24, 118, 162, 255, 32, 134, 178, 255, 15, 24, 34, 255, 20, 90, 130, 255]
        let grey: [UInt8] = [120, 120, 120, 255, 40, 40, 40, 255, 80, 80, 80, 255, 80, 80, 80, 255]
        let black: [UInt8] = [0, 0, 0, 255, 0, 0, 0, 255]

        let ws = ambientSides(pickHeroRgb(warm))
        XCTAssertEqual(ws.start.hex, "#25190f")
        XCTAssertEqual(ws.end.hex, "#493424")

        let hs = ambientSides(pickHeroRgb(harbour))
        XCTAssertEqual(hs.start.hex, "#0f1d24")
        XCTAssertEqual(hs.end.hex, "#243b47")

        let gs = ambientSides(pickHeroRgb(grey))
        XCTAssertEqual(gs.start.hex, "#1b1b1b")
        XCTAssertEqual(gs.end.hex, "#383838")

        let bs = ambientSides(pickHeroRgb(black))
        XCTAssertEqual(bs.start.hex, "#000000")
        XCTAssertEqual(bs.end.hex, "#000000")
    }

    /// The phone stands on black, as the reference's does; the Mac, the television and the site keep
    /// the other ground. Read from what is drawn: the head of a page, its foot and its middle.
    func testThePagesStandOnBlack() {
        XCTAssertEqual(levels(of: UIColor(SurfacesPhone.Back)), [0, 0, 0])
        XCTAssertEqual(levels(of: UIColor(SurfacesShared.Back)), [0x14, 0x14, 0x14])
        for screen in [ScreenName.mine, .new, .games, .myList, .settings] {
            let (shell, seen) = homeSeen()
            seen.route = RouteTarget(screen: screen, target: .screen)
            seen.screen = nil
            let drawn = picture(Phone(shell: shell), phone)
            // Beside the page's words, where nothing but the ground is drawn.
            for spot in [CGPoint(x: 200, y: 3), CGPoint(x: 2, y: 400), CGPoint(x: 2, y: 845)] {
                XCTAssertEqual(level(drawn, spot), [0, 0, 0], "\(screen) at \(spot)")
            }
        }
    }

    private func levels(of colour: UIColor) -> [Int] {
        var (r, g, b, a) = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0))
        colour.getRed(&r, green: &g, blue: &b, alpha: &a)
        return [r, g, b].map { Int(($0 * 255).rounded()) }
    }

    private func picture<V: SwiftUI.View>(_ view: V, _ size: CGSize) -> CGImage? {
        let host = UIHostingController(rootView: view)
        let window = UIWindow(frame: CGRect(origin: .zero, size: size))
        // A ground no page has, so a page that paints none is found out.
        window.backgroundColor = .magenta
        host.view.backgroundColor = .clear
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.bounds
        host.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.5))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.preferredRange = .standard
        let made = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
        }
        window.isHidden = true
        return made.cgImage
    }

    private func level(_ image: CGImage?, _ at: CGPoint) -> [Int] {
        guard let image, let one = image.cropping(to: CGRect(origin: at, size: CGSize(width: 1, height: 1))) else { return [] }
        var bytes = [UInt8](repeating: 0, count: 4)
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let ground = CGContext(data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        ground?.draw(one, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        return bytes.prefix(3).map(Int.init)
    }

    /// The server sends the genres of films and of series in one menu, and some names come for both.
    func testEachPageListsItsOwnGenresAndHomeSaysWhichItMeans() {
        let nav: [NavItem] = [
            (ScreenName.series, "", "Series"), (.films, "", "Films"), (.genre, "film.classics", "Classics"),
            (.genre, "film.action", "Action"), (.genre, "series.action", "Action"), (.genre, "kids.science-arts", "Science & Arts"),
        ].map { screen, genre, label in
            NavItem.with { $0.id = genre.isEmpty ? label : genre; $0.screen = screen; $0.label = label; if !genre.isEmpty { $0.genre = genre } }
        }
        let names = { (page: ScreenName?) in genresOf(nav, page: page, language: "en").map(\.name) }
        XCTAssertEqual(names(.films), ["Action", "Classics", "Science & Arts"])
        XCTAssertEqual(names(.series), ["Action", "Science & Arts"])
        XCTAssertEqual(names(nil), ["Action · Films", "Action · Series", "Classics", "Science & Arts"])
    }
}
#endif
