#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import Stand
import SwiftUI
import UIKit
import XCTest

@testable import SurfacesTV

@MainActor
final class SearchTests: XCTestCase {
    private let tv = CGSize(width: 1920, height: 1080)

    func testSettleMatchesMeasured350Ms() {
        XCTAssertEqual(searchSettleMs, 350)
    }

    func testMonotonicGenerationDropsStaleAndOutOfOrderAnswers() {
        let state = SearchState()
        let first = state.nextSuggestGeneration()
        let second = state.nextSuggestGeneration()
        let third = state.nextSuggestGeneration()
        XCTAssertEqual([first, second, third], [1, 2, 3])

        // Latest lands first.
        state.landedSuggestions(generation: third, items: ["Twin Film"])
        XCTAssertEqual(state.suggestions, ["Twin Film"])
        XCTAssertTrue(state.suggestionsShown)

        // Older answers arriving later are ignored.
        state.landedSuggestions(generation: first, items: ["T Film"])
        state.landedSuggestions(generation: second, items: ["Tw Film"])
        XCTAssertEqual(state.suggestions, ["Twin Film"])

        // An already-superseded answer arriving before the newest one is also dropped.
        let fresh = SearchState()
        let older = fresh.nextSuggestGeneration()
        let newer = fresh.nextSuggestGeneration()
        fresh.landedSuggestions(generation: older, items: ["T Film"])
        XCTAssertEqual(fresh.suggestions, [])
        XCTAssertFalse(fresh.suggestionsShown)
        fresh.landedSuggestions(generation: newer, items: ["Twin Film"])
        XCTAssertEqual(fresh.suggestions, ["Twin Film"])
        XCTAssertTrue(fresh.suggestionsShown)
    }

    func testDismissAndBlankQueryResetSuggestionsAndDropInFlightAnswers() {
        let state = SearchState()
        let active = state.nextSuggestGeneration()
        state.landedSuggestions(generation: active, items: ["Twin Film"])
        XCTAssertTrue(state.suggestionsShown)

        // In-flight answer cannot reopen a dismissed strip.
        let pendingDismiss = state.nextSuggestGeneration()
        state.zone = .suggestions
        state.dismissSuggestions()
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertEqual(state.zone, .letters)
        state.landedSuggestions(generation: pendingDismiss, items: ["Tw Film"])
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertEqual(state.suggestions, ["Twin Film"])

        // Blank query reset clears suggestions and drops any in-flight answer.
        let pendingBlank = state.nextSuggestGeneration()
        state.clearSuggestions()
        XCTAssertEqual(state.suggestions, [])
        XCTAssertFalse(state.suggestionsShown)
        state.landedSuggestions(generation: pendingBlank, items: ["T Film"])
        XCTAssertEqual(state.suggestions, [])
        XCTAssertFalse(state.suggestionsShown)

        // Empty result closes the strip.
        let emptyGen = state.nextSuggestGeneration()
        state.landedSuggestions(generation: emptyGen, items: [])
        XCTAssertFalse(state.suggestionsShown)
    }

    func testActivatingSuggestionUpdatesTextAndSuppressesInFlightReplies() {
        let state = SearchState()
        let gen = state.nextSuggestGeneration()
        state.landedSuggestions(generation: gen, items: ["Arrival", "Aliens"])
        state.zone = .suggestions
        state.suggestion = 1
        let stale = state.nextSuggestGeneration()

        let chosen = state.activateSuggestion()
        XCTAssertEqual(chosen, "Aliens")
        XCTAssertEqual(state.text, "Aliens")
        XCTAssertEqual(state.activatedQuery, "Aliens")
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertEqual(state.zone, .letters)

        // Any in-flight reply from before activation is dropped.
        state.landedSuggestions(generation: stale, items: ["Alien"])
        XCTAssertFalse(state.suggestionsShown)
    }

    func testDebouncedSuggestWiringAndRemoteActivation() throws {
        let seen = Seen()
        seen.words = tvWords
        let recommendedScreen = Screen(
            name: .search,
            sections: [
                Contract.Section(
                    id: "recommended",
                    kind: .grid,
                    tiles: [Tile(name: "Dune", title: try TitleKey("movie:1"))],
                    title: "Your Search Recommendations"
                )
            ],
            ttlS: 60
        )
        let aResults = Screen(
            name: .search,
            sections: [
                Contract.Section(
                    id: "results",
                    kind: .row,
                    tiles: [Tile(name: "Arrival", title: try TitleKey("movie:2"))],
                    title: "Results"
                )
            ],
            ttlS: 60
        )
        let aliensResults = Screen(
            name: .search,
            sections: [
                Contract.Section(
                    id: "results",
                    kind: .row,
                    tiles: [Tile(name: "Aliens", title: try TitleKey("movie:3"))],
                    title: "Results"
                )
            ],
            ttlS: 60
        )
        let answers: [String: Data] = [
            "/v1/screens/search": wire(recommendedScreen),
            "/v1/search/suggest?q=a": wire(Suggestions(items: ["Arrival", "Aliens"])),
            "/v1/search?q=a": wire(aResults),
            "/v1/search?q=Aliens": wire(aliensResults),
        ]
        let shell = SearchTellingShell(seen: seen, answers: answers)
        let state = SearchState()
        let host = hostTV(Search(shell: shell, seen: seen, state: state))
        defer { host.window.isHidden = true }

        // Press OK on 'a' (initial focus is line 1, column 0).
        let receiver = try XCTUnwrap(findRemote(host.view))
        _ = receiver.handler?(.ok)
        pumpTV(host.view, settle: 0.12)
        XCTAssertEqual(state.text, "a")
        XCTAssertFalse(
            shell.asked.contains("/v1/search/suggest?q=a"),
            "type-ahead asked before the 350ms settle elapsed: \(shell.asked)"
        )

        // Wait past 350ms settle so /v1/search/suggest and /v1/search fire.
        pumpTVUntil(host.view) {
            shell.asked.contains("/v1/search/suggest?q=a")
                && shell.asked.contains("/v1/search?q=a")
                && state.suggestionsShown
        }
        XCTAssertTrue(shell.asked.contains("/v1/search/suggest?q=a"), "missing suggest call: \(shell.asked)")
        XCTAssertTrue(shell.asked.contains("/v1/search?q=a"), "missing search call: \(shell.asked)")
        XCTAssertEqual(state.suggestions, ["Arrival", "Aliens"])
        XCTAssertTrue(state.suggestionsShown)

        let beforeNav = heard(in: host.view)
        XCTAssertTrue(words(beforeNav).contains("Arrival"))
        XCTAssertTrue(words(beforeNav).contains("Aliens"))

        // Navigate across line 1 of LetterGrid into the suggestion strip and move to "Aliens".
        for _ in 0..<7 { _ = try XCTUnwrap(findRemote(host.view)).handler?(.right) }
        pumpTV(host.view, settle: 0.12)
        XCTAssertEqual(state.zone, .suggestions)
        XCTAssertEqual(state.suggestion, 0)

        _ = try XCTUnwrap(findRemote(host.view)).handler?(.right)
        pumpTV(host.view, settle: 0.15)
        XCTAssertEqual(state.suggestion, 1)
        let onAliens = heard(in: host.view)
        XCTAssertEqual(saying(onAliens.filter(\.isButton), "Aliens")?.isSelected, true)

        // Activate "Aliens" with OK: dismisses strip, updates text, searches immediately without re-suggesting.
        _ = try XCTUnwrap(findRemote(host.view)).handler?(.ok)
        pumpTVUntil(host.view) { state.results.map(\.name) == ["Aliens"] }
        XCTAssertEqual(state.text, "Aliens")
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertTrue(shell.asked.contains("/v1/search?q=Aliens"), "missing search for activated suggestion: \(shell.asked)")
        XCTAssertFalse(shell.asked.contains("/v1/search/suggest?q=Aliens"))
        XCTAssertEqual(state.results.map(\.name), ["Aliens"])

        // Back from suggestions dismisses without leaving Search.
        state.landedSuggestions(generation: state.nextSuggestGeneration(), items: ["Aliens", "Alien"])
        state.zone = .suggestions
        pumpTV(host.view, settle: 0.12)
        _ = try XCTUnwrap(findRemote(host.view)).handler?(.back)
        pumpTV(host.view, settle: 0.12)
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertEqual(state.zone, .letters)
        XCTAssertEqual(shell.backs, 0)

        // Blank query clears suggestions and does not ask /v1/search/suggest?q=.
        state.text = ""
        pumpTV(host.view, settle: 0.45)
        XCTAssertEqual(state.suggestions, [])
        XCTAssertFalse(state.suggestionsShown)
        XCTAssertFalse(shell.asked.contains("/v1/search/suggest?q="))
    }


    private func hostTV<V: SwiftUI.View>(_ view: V) -> (window: UIWindow, view: UIView, controller: UIHostingController<V>) {
        _ = heard(EmptyView(), size: tv)
        let controller = UIHostingController(rootView: view)
        let window = UIWindow(frame: CGRect(origin: .zero, size: tv))
        window.rootViewController = controller
        window.isHidden = false
        window.makeKeyAndVisible()
        controller.view.frame = CGRect(origin: .zero, size: tv)
        pumpTV(controller.view, settle: 0.12)
        return (window, controller.view, controller)
    }

    private func pumpTV(_ view: UIView, settle: TimeInterval) {
        view.setNeedsLayout()
        view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(settle))
    }

    private func pumpTVUntil(_ view: UIView, within: TimeInterval = 2, _ ready: () -> Bool) {
        let deadline = Date().addingTimeInterval(within)
        view.setNeedsLayout()
        view.layoutIfNeeded()
        while !ready(), Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.02))
        }
        view.setNeedsLayout()
        view.layoutIfNeeded()
    }

    private func findRemote(_ view: UIView) -> RemoteUIView? {
        if let found = view as? RemoteUIView { return found }
        for sub in view.subviews {
            if let found = findRemote(sub) { return found }
        }
        return nil
    }
}

@MainActor
private final class SearchTellingShell: Shell {
    let seen: Seen
    let answers: [String: Data]
    let shown = ToldPictures()
    // `Shell.read` is a nonisolated async method, so two reads of one screen call `ask` from
    // worker threads at once while the test reads what was asked for on the main actor.
    private let lock = NSLock()
    private var askedPaths: [String] = []
    var asked: [String] { lock.withLock { askedPaths } }
    private(set) var backs = 0

    init(seen: Seen, answers: [String: Data]) {
        self.seen = seen
        self.answers = answers
    }

    var pictures: Pictures { shown }
    var player: Player { fatalError("no screen under test plays") }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) {}
    func swap(_ address: String) {}
    func back() { backs += 1 }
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
