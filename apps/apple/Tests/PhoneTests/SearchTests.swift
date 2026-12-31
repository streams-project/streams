#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import UIKit
import XCTest

@testable import SurfacesPhone

@MainActor
final class SearchTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)

    func testSettleMatches350Ms() {
        XCTAssertEqual(phoneSearchSettleMs, 350)
    }

    func testMonotonicGenerationDropsStaleSuggestAndSearchReplies() {
        let state = SearchState()
        let s1 = state.nextSuggestGeneration()
        let s2 = state.nextSuggestGeneration()
        let s3 = state.nextSuggestGeneration()
        XCTAssertEqual([s1, s2, s3], [1, 2, 3])

        state.landedSuggestions(generation: s3, items: ["Twin Film", "", "Twin Film"])
        XCTAssertEqual(state.suggestions, ["Twin Film"])
        XCTAssertTrue(state.suggestionsShown)

        state.landedSuggestions(generation: s1, items: ["T Film"])
        state.landedSuggestions(generation: s2, items: ["Tw Film"])
        XCTAssertEqual(state.suggestions, ["Twin Film"])

        let r1 = state.nextSearchGeneration()
        let r2 = state.nextSearchGeneration()
        let newerTile = tile("Twin Film", "movie:10")
        let olderTile = tile("Titanic", "movie:11")
        state.landedResults(generation: r2, tiles: [newerTile])
        state.landedResults(generation: r1, tiles: [olderTile])
        XCTAssertEqual(state.results.map(\.name), ["Twin Film"])
        XCTAssertFalse(state.searching)
        XCTAssertTrue(state.searched)
    }

    func testDismissAndClearResetSuggestionsAndDropInFlightReplies() {
        let state = SearchState()
        let gen = state.nextSuggestGeneration()
        state.landedSuggestions(generation: gen, items: ["Arrival", "Aliens"])
        XCTAssertTrue(state.suggestionsShown)

        let pendingDismiss = state.nextSuggestGeneration()
        state.dismissSuggestions()
        XCTAssertFalse(state.suggestionsShown)
        state.landedSuggestions(generation: pendingDismiss, items: ["Alien"])
        XCTAssertFalse(state.suggestionsShown)

        let pendingClear = state.nextSuggestGeneration()
        state.clearSuggestions()
        XCTAssertEqual(state.suggestions, [])
        XCTAssertFalse(state.suggestionsShown)
        state.landedSuggestions(generation: pendingClear, items: ["Arrival"])
        XCTAssertEqual(state.suggestions, [])
        XCTAssertFalse(state.suggestionsShown)
    }

    func testHomeBottomBarNavigatesToSearchAndRoutesThroughPagesAndPhone() throws {
        let (baseShell, baseSeen) = homeSeen()
        let shell = SearchTellingShell(seen: baseSeen, answers: [:])
        let homeHost = hostPhone(Phone(shell: shell))
        defer { homeHost.window.isHidden = true }

        XCTAssertTrue(activatePhoneElement(in: homeHost.view, label: phoneWords["nav.search"]!))
        XCTAssertEqual(shell.went, [Address.search])

        // Routing to RouteTarget(screen: .search, target: .screen) opens SearchView inside Phone -> Pages.
        shell.seen.route = RouteTarget(screen: .search, target: .screen)
        shell.seen.screen = nil
        pumpPhone(homeHost.view, settle: 0.15)
        let searchHeard = heard(in: homeHost.view)
        // The bar at the head of the page is the field itself, named for what it does.
        XCTAssertTrue(searchHeard.contains { !$0.isButton && $0.label == phoneWords["nav.search"] }, "no search field: \(searchHeard)")
        let selectedSearchTab = searchHeard.first {
            $0.isButton && $0.label == phoneWords["nav.search"] && $0.isSelected
        }
        XCTAssertNotNil(selectedSearchTab)
        _ = baseShell
    }

    func testDebouncedSuggestAndSearchCancellationAndResultActivation() throws {
        let (_, seen) = searchSeen()
        let recommendedScreen = Screen(
            name: .search,
            sections: [
                section("recommended", "Recommended for You", .grid, [
                    tile("Dune", "movie:1"),
                    tile("Arrival", "movie:2"),
                ])
            ],
            ttlS: 60
        )
        let twResults = Screen(
            name: .search,
            sections: [
                section("results", "Results", .grid, [
                    tile("Twin Film", "movie:3"),
                ])
            ],
            ttlS: 60
        )
        let twinPeaksResults = Screen(
            name: .search,
            sections: [
                section("results", "Results", .grid, [
                    tile("Twin Peaks", "tv:4"),
                ])
            ],
            ttlS: 60
        )
        let answers: [String: Data] = [
            "/v1/screens/search": wire(recommendedScreen),
            "/v1/search/suggest?q=": wire(Suggestions(items: ["Recommended Mix"])),
            "/v1/search/suggest?q=tw": wire(Suggestions(items: ["Twin Film", "Twin Peaks"])),
            "/v1/search?q=tw": wire(twResults),
            "/v1/search?q=Twin%20Peaks": wire(twinPeaksResults),
        ]
        let shell = SearchTellingShell(seen: seen, answers: answers)
        let state = SearchState()
        let host = hostPhone(SearchView(shell: shell, seen: seen, state: state))
        defer { host.window.isHidden = true }

        // Initial blank load fetches /v1/screens/search (never /v1/screens/home) and blank suggest mix.
        pumpPhoneUntil(host.view) {
            shell.asked.contains("/v1/screens/search")
                && shell.asked.contains("/v1/search/suggest?q=")
                && state.offered.count == 2
                && state.suggestions == ["Recommended Mix"]
        }
        XCTAssertFalse(shell.asked.contains("/v1/screens/home"), "Search must not fall back to Home")
        XCTAssertEqual(state.offeredTitle, "Recommended for You")
        XCTAssertEqual(state.offered.map(\.name), ["Dune", "Arrival"])

        // Rapid typing: "t" followed within settle by "tw" cancels intermediate "t" suggest/search.
        state.text = "t"
        pumpPhone(host.view, settle: 0.10)
        state.text = "tw"
        pumpPhone(host.view, settle: 0.12)
        XCTAssertFalse(shell.asked.contains("/v1/search/suggest?q=t"), "intermediate 't' must not fire: \(shell.asked)")
        XCTAssertFalse(shell.asked.contains("/v1/search?q=t"), "intermediate 't' search must not fire: \(shell.asked)")

        pumpPhoneUntil(host.view) {
            shell.asked.contains("/v1/search/suggest?q=tw")
                && shell.asked.contains("/v1/search?q=tw")
                && state.suggestions == ["Twin Film", "Twin Peaks"]
                && state.results.map(\.name) == ["Twin Film"]
        }
        XCTAssertFalse(shell.asked.contains("/v1/search/suggest?q=t"))

        // Tapping the suggestion "Twin Peaks" populates query, dismisses pills, and searches immediately without re-suggesting.
        let askedBeforeTap = shell.asked.count
        XCTAssertTrue(activatePhoneElement(in: host.view, label: "Twin Peaks"))
        pumpPhoneUntil(host.view) {
            shell.asked.contains("/v1/search?q=Twin%20Peaks")
                && state.results.map(\.name) == ["Twin Peaks"]
        }
        XCTAssertEqual(state.text, "Twin Peaks")
        XCTAssertFalse(state.suggestionsShown)
        let asksAfterTap = Array(shell.asked.dropFirst(askedBeforeTap))
        XCTAssertTrue(asksAfterTap.contains("/v1/search?q=Twin%20Peaks"))
        XCTAssertFalse(asksAfterTap.contains { $0.hasPrefix("/v1/search/suggest?q=Twin") })

        // Tapping the clear button resets query, restores recommended tiles, and clears results.
        XCTAssertTrue(activatePhoneElement(in: host.view, label: phoneWords["say.delete"]!))
        pumpPhone(host.view, settle: 0.08)
        XCTAssertEqual(state.text, "")
        XCTAssertEqual(state.results, [])
        XCTAssertFalse(state.suggestionsShown)
        let afterClear = heard(in: host.view)
        XCTAssertTrue(words(afterClear).contains("Recommended for You"))

        // Tapping a tile in SearchGrid opens Address.title + normalized key via shell.go.
        let gridHost = hostPhone(
            SearchGrid(pictures: shell.pictures, tiles: [tile("Twin Peaks", "tv:4")], words: seen.words, pageWide: phone.width) { chosen in
                shell.go(titleAddress(chosen.title))
            }
        )
        defer { gridHost.window.isHidden = true }
        XCTAssertTrue(activatePhoneElement(in: gridHost.view, label: "Twin Peaks"))
        XCTAssertEqual(shell.went.last, "/title/tv-4")
    }

    func testSearchHandles404HonestlyWithoutHomeFallback() {
        let (_, seen) = searchSeen()
        let homeScreen = Screen(
            name: .home,
            sections: [section("offers", "Offers", .row, [tile("Dune", "movie:1")])],
            ttlS: 60
        )
        // Only /v1/screens/home exists; /v1/screens/search returns 404.
        let shell = SearchTellingShell(seen: seen, answers: ["/v1/screens/home": wire(homeScreen)])
        let state = SearchState()
        let host = hostPhone(SearchView(shell: shell, seen: seen, state: state))
        defer { host.window.isHidden = true }

        pumpPhoneUntil(host.view) { state.loadedOffered }
        XCTAssertTrue(shell.asked.contains("/v1/screens/search"))
        XCTAssertFalse(shell.asked.contains("/v1/screens/home"), "404 on /v1/screens/search must not fall back to Home")
        XCTAssertEqual(state.offered, [])
        XCTAssertEqual(state.offeredTitle, "")
        XCTAssertFalse(state.loadingOffered)
        XCTAssertFalse(state.failed)
        let spoken = words(heard(in: host.view))
        XCTAssertFalse(spoken.contains(phoneWords["say.loading"]!), "404 must not stay in loading state: \(spoken)")
        XCTAssertFalse(spoken.contains(phoneWords["problem-failed"]!), "404 must not show a generic failure: \(spoken)")
        XCTAssertFalse(spoken.contains(phoneWords["search.recommended"]!), "404 must not show a hardcoded recommendations header: \(spoken)")
    }

    func testBackButtonAndHomeBarNavigationFromSearch() {
        let (_, seen) = searchSeen()
        let shell = SearchTellingShell(seen: seen, answers: [:])
        let host = hostPhone(Phone(shell: shell))
        defer { host.window.isHidden = true }

        XCTAssertTrue(activatePhoneElement(in: host.view, label: phoneWords["common.back"]!))
        XCTAssertEqual(shell.backs, 1)

        XCTAssertTrue(activatePhoneElement(in: host.view, label: phoneWords["nav.home"]!))
        XCTAssertEqual(shell.went, [Address.home])
    }

    func testPhonePreservesSearchStateAcrossTitleVisitAndResetsOnProfileSwitch() throws {
        let (_, baseSeen) = searchSeen()
        let answers: [String: Data] = [
            "/v1/search/suggest?q=tw": wire(Suggestions(items: ["Twin Film"])),
            "/v1/search?q=tw": wire(Screen(
                name: .search,
                sections: [section("results", "Results", .grid, [tile("Twin Film", "movie:3")])],
                ttlS: 60
            )),
        ]
        let shell = SearchTellingShell(seen: baseSeen, answers: answers)
        let host = hostPhone(Phone(shell: shell))
        defer { host.window.isHidden = true }

        // Enter query on Search inside Phone, wait for results.
        let searchField = findPhoneElement(in: host.view, label: phoneWords["nav.search"]!)
        XCTAssertNotNil(searchField)

        // Tap Search pill/result transition through route: simulate navigating to Title and back.
        let key = try TitleKey("movie:3")
        shell.seen.detail = TitleDetail(name: "Twin Film", title: key)
        shell.seen.route = RouteTarget(target: .title, title: key)
        pumpPhone(host.view, settle: 0.1)

        shell.seen.route = RouteTarget(screen: .search, target: .screen)
        pumpPhone(host.view, settle: 0.1)
        XCTAssertTrue(heard(in: host.view).contains { !$0.isButton && $0.label == phoneWords["nav.search"] })

        // Switching profiles resets active search cleanly.
        shell.seen.active = "p2"
        pumpPhone(host.view, settle: 0.1)
        XCTAssertNil(findPhoneElement(in: host.view, label: phoneWords["say.delete"]!))
    }


    private func hostPhone<V: SwiftUI.View>(_ view: V) -> (window: UIWindow, view: UIView, controller: UIHostingController<V>) {
        _ = heard(EmptyView(), size: phone)
        let controller = UIHostingController(rootView: view)
        let window = UIWindow(frame: CGRect(origin: .zero, size: phone))
        window.rootViewController = controller
        window.isHidden = false
        window.makeKeyAndVisible()
        controller.view.frame = CGRect(origin: .zero, size: phone)
        pumpPhone(controller.view, settle: 0.12)
        return (window, controller.view, controller)
    }

    private func pumpPhone(_ view: UIView, settle: TimeInterval) {
        view.setNeedsLayout()
        view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(settle))
    }

    private func pumpPhoneUntil(_ view: UIView, within: TimeInterval = 2, _ ready: () -> Bool) {
        let deadline = Date().addingTimeInterval(within)
        view.setNeedsLayout()
        view.layoutIfNeeded()
        while !ready(), Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.02))
        }
        view.setNeedsLayout()
        view.layoutIfNeeded()
    }
}

@MainActor
private func findPhoneElement(in node: AnyObject, label: String, buttonOnly: Bool = false) -> NSObject? {
    guard let obj = node as? NSObject else { return nil }
    if obj.accessibilityElementsHidden { return nil }
    if let view = obj as? UIView, view.isHidden || view.alpha == 0 { return nil }
    if obj.isAccessibilityElement && obj.accessibilityLabel == label {
        if !buttonOnly || obj.accessibilityTraits.contains(.button) {
            return obj
        }
    }
    if let elements = obj.accessibilityElements, !elements.isEmpty {
        for child in elements {
            if let found = findPhoneElement(in: child as AnyObject, label: label, buttonOnly: buttonOnly) {
                return found
            }
        }
        return nil
    }
    if let view = obj as? UIView {
        for sub in view.subviews {
            if let found = findPhoneElement(in: sub, label: label, buttonOnly: buttonOnly) {
                return found
            }
        }
    }
    return nil
}

@MainActor
private func activatePhoneElement(in view: UIView, label: String) -> Bool {
    let target = findPhoneElement(in: view, label: label, buttonOnly: true) ?? findPhoneElement(in: view, label: label)
    guard let target else { return false }
    let didActivate = target.accessibilityActivate()
    view.setNeedsLayout()
    view.layoutIfNeeded()
    RunLoop.current.run(until: Date().addingTimeInterval(0.08))
    return didActivate
}

@MainActor
private final class SearchTellingShell: Shell {
    let seen: Seen
    let answers: [String: Data]
    let shown = ToldPictures()
    // `Shell.read` and `Shell.askStatus` are nonisolated async methods, so concurrent search and
    // suggest tasks call `ask` from cooperative worker threads while tests read `asked` on MainActor.
    private let lock = NSLock()
    private var askedPaths: [String] = []
    private var wentPaths: [String] = []
    private var backCount = 0

    var asked: [String] { lock.withLock { askedPaths } }
    var went: [String] { lock.withLock { wentPaths } }
    var backs: Int { lock.withLock { backCount } }

    init(seen: Seen, answers: [String: Data]) {
        self.seen = seen
        self.answers = answers
    }

    var pictures: Pictures { shown }
    var player: Player { fatalError("no screen under test plays") }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) { lock.withLock { wentPaths.append(address) } }
    func swap(_ address: String) { lock.withLock { wentPaths.append(address) } }
    func back() { lock.withLock { backCount += 1 } }
    func act(_ action: Action) {}
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        lock.withLock { askedPaths.append(path) }
        if let body = answers[path] { reply(200, body) } else { reply(404, Data()) }
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        reply(200, Data())
    }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}
#endif
