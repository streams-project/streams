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

/// New & Popular: one list, the pill of the section in view, and what a title still to come offers.
@MainActor
final class NewPageTests: XCTestCase {
    func testComingDateClampsAtTheEndOfFebruary() throws {
        let today = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-03-31T12:00:00Z"))
        XCTAssertEqual(dayWords(try CalendarDay("2027-02-29"), "en", "dMMMM", today: today), "")
        XCTAssertEqual(dayWords(try CalendarDay("2027-02-28"), "en", "dMMMM", today: today), "28 February")
        XCTAssertEqual(dayWords(try CalendarDay("2027-03-01"), "en", "dMMMM", today: today), "1 March 2027")
    }

    private let phone = CGSize(width: 393, height: 852)

    private var sections: [Contract.Section] {
        [
            section("coming-soon", "Coming Soon", .row, [tile("Harbour", "movie:1"), tile("Orbit", "movie:2"), tile("Caves", "movie:3")]),
            section("watching", "Everyone's Watching", .row, [tile("Vault", "movie:4"), tile("Winter", "movie:5")]),
            section("chart", "Top 10 Films Today", .ranked, [tile("Bridge", "movie:6")]),
        ]
    }

    private func page(_ answers: [String: Data] = [:]) -> [Heard] {
        let (shell, seen) = homeSeen()
        shell.answers = answers
        seen.route = RouteTarget(screen: .new, target: .screen)
        seen.screen = Screen(name: .new, sections: sections, ttlS: 60)
        return heard(NewPage(shell: shell, seen: seen), size: phone, settle: 1)
    }

    func testThePageIsOneListAndOnlyTheFirstSectionGoesWithoutItsName() {
        let lines = newLines(sections)
        XCTAssertEqual(lines.map { $0.tile?.name ?? $0.section.id }, ["Harbour", "Orbit", "Caves", "watching", "Vault", "Winter", "chart", "Bridge"])
        XCTAssertEqual(lines.last?.place, 1)
        XCTAssertNil(lines.first?.place, "a title outside a chart has no place in one")
        XCTAssertEqual(Set(lines.map(\.id)).count, lines.count)
    }

    func testATitleTwiceInASectionIsDrawnOnce() {
        let twice = section("coming", "Coming", .row, [tile("Harbour", "movie:1"), tile("Harbour", "movie:1")])
        XCTAssertEqual(newLines([twice]).count, 1)
    }

    func testThePillLitIsTheOneOfTheTopmostLineOrTheLastAtTheEnd() {
        let lines = newLines(sections)
        XCTAssertEqual(litSection(lines, top: nil, atEnd: false), "coming-soon")
        XCTAssertEqual(litSection(lines, top: lines[2].id, atEnd: false), "coming-soon")
        XCTAssertEqual(litSection(lines, top: lines[3].id, atEnd: false), "watching")
        XCTAssertEqual(litSection(lines, top: lines[5].id, atEnd: true), "chart")
        XCTAssertNil(litSection([], top: nil, atEnd: false))
    }

    /// Until 2026-12-30 the second pill was lit on opening: a line of the list made below the fold
    /// lit its section's pill, whether or not the viewer could see it.
    func testThePageOpensOnItsFirstPill() {
        let found = page()
        XCTAssertEqual(found.filter(\.isSelected).map(\.label), ["Coming Soon"], "\(words(found))")
    }

    func testATitleStillToComeOffersAReminderAndNeverPlay() throws {
        let coming = try TitleDetail.with {
            $0.title = try TitleKey("movie:1")
            $0.name = "Harbour"
            $0.availableFrom = CalendarDay.with { $0.ymd = 20_270_112 }
        }.serializedData()
        let found = page(["/v1/titles/movie/1": coming])
        XCTAssertTrue(words(found).contains(phoneWords["remind.me"]!), "\(words(found))")
        XCTAssertFalse(words(found).contains(phoneWords["common.play"]!), "a title nobody can play yet, or nobody knows about, offers Play")
        XCTAssertEqual(silent(found), [])
    }
}
#endif
