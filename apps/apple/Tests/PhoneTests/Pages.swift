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
        XCTAssertEqual(words(shelf), ["My List", "Nothing yet", "Home"])
    }
}
#endif
