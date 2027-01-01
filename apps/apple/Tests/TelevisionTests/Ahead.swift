#if canImport(UIKit)
import Contract
import Ports
import Stand
import SwiftUI
import XCTest

@testable import SurfacesTV

/// The opening waits for the first page's pictures, and the next press is read for before it comes.
@MainActor
final class AheadTests: XCTestCase {
    private var window: UIWindow?

    override func tearDown() async throws { close() }

    private func close() {
        window?.isHidden = true
        window?.rootViewController = nil
        window = nil
    }

    private func film(_ id: Int) -> Tile {
        Tile.with { tile in
            tile.title = try! TitleKey("movie:\(id)")
            tile.name = "Film \(id)"
            tile.images = [(ImageRole.backdrop, "wide"), (.poster, "tall"), (.logo, "name")].map { role, word in
                Contract.Image.with { $0.role = role; $0.url = "https://example.invalid/\(word)/\(id).jpg" }
            }
        }
    }

    private func page(hero: Bool = true) -> Contract.Screen {
        Contract.Screen.with { page in
            page.name = .home
            if hero { page.sections = [Contract.Section.with { $0.id = "top"; $0.kind = .hero; $0.tiles = [film(1)] }] }
            page.sections += (1...4).map { row in
                Contract.Section.with { section in
                    section.id = "row\(row)"
                    section.kind = .row
                    section.title = "Row \(row)"
                    section.tiles = (0..<12).map { film(row * 100 + $0) }
                }
            }
        }
    }

    private func shell(_ answer: ToldPictures.Answer, hero: Bool = true) -> SettingsShell {
        let shell = SettingsShell()
        shell.shown = ToldPictures(answer)
        shell.seen.route = RouteTarget.with { $0.target = .home; $0.screen = .home }
        shell.seen.screen = page(hero: hero)
        shell.answers["/v1/titles/movie/1"] = try! TitleDetail.with {
            $0.title = try! TitleKey("movie:1"); $0.name = "Film 1"
        }.serializedData()
        return shell
    }

    /// Each page is given a memory of its own: two alive at once on one would undo each other for ever.
    @discardableResult
    private func show<V: SwiftUI.View>(_ view: V) -> UIView {
        close()
        let host = UIHostingController(rootView: view.environment(\.pages, PageMemory()))
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        self.window = window
        return host.view
    }

    private func wait(_ seconds: TimeInterval) {
        window?.rootViewController?.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(seconds))
    }

    private func press(_ word: Word) throws {
        func remote(_ view: UIView) -> RemoteUIView? {
            (view as? RemoteUIView) ?? view.subviews.lazy.compactMap(remote).first
        }
        _ = try XCTUnwrap(remote(XCTUnwrap(window)), "the page has no remote on it").handler?(word)
        wait(0.06)
    }

    func testThePageSaysItIsWholeOnceItsPicturesAreThere() {
        let shell = shell(.paint(aPicture()))
        var said = 0
        show(Browse(shell: shell, seen: shell.seen).environment(\.looked) { MainActor.assumeIsolated { said += 1 } })
        wait(0.5)
        XCTAssertEqual(said, 1)
    }

    func testThePageSaysNothingWhileAPictureIsOnItsWay() {
        for hero in [true, false] {
            let shell = shell(.silence, hero: hero)
            var said = 0
            show(Browse(shell: shell, seen: shell.seen).environment(\.looked) { MainActor.assumeIsolated { said += 1 } })
            wait(0.5)
            XCTAssertEqual(said, 0, "hero: \(hero)")
            XCTAssertFalse(shell.shown.addresses.contains("https://example.invalid/wide/\(hero ? 100 : 200).jpg"),
                           "the next press was read for before the page itself was there")
        }
    }

    /// What is read ahead is asked for in the very boxes the page then draws, or it is read twice.
    func testAPressDownFindsEveryPictureRead() throws {
        for hero in [true, false] {
            let shell = shell(.paint(aPicture()), hero: hero)
            show(Browse(shell: shell, seen: shell.seen))
            wait(0.6)
            let before = Set(shell.shown.asked)
            let asked = shell.shown.asked.count
            // With no title on top the first row is open already, and the first press only steps onto it.
            try press(.down)
            if !hero { try press(.down) }
            XCTAssertTrue(shell.shown.asked.count > asked, "the press drew nothing new")
            // What the press after this one needs may be on its way by now: the open card of the row
            // below, and the row below that.
            let (below, last) = hero ? ("200", "/30") : ("300", "/40")
            let card = ["wide", "name"].map { "https://example.invalid/\($0)/\(below).jpg" }
            let late = Set(shell.shown.asked).subtracting(before).map(\.url).filter { !card.contains($0) && !$0.contains(last) }
            XCTAssertEqual(late.sorted(), [], "hero: \(hero)")
            wait(0.5)
            XCTAssertTrue(Set(shell.shown.addresses).isSuperset(of: card), "the next press was not read for in its turn")
            XCTAssertTrue(shell.asked.contains("/v1/titles/movie/\(hero ? 100 : 200)"), "its words were not read")
        }
    }

    func testAStepAlongARowFindsEveryPictureRead() throws {
        let shell = shell(.paint(aPicture()))
        show(Browse(shell: shell, seen: shell.seen))
        wait(0.4)
        try press(.down)
        wait(0.6)
        let before = Set(shell.shown.asked)
        try press(.right)
        // The step after this one may be on its way by now.
        let after = ["wide/102", "name/102", "tall/107"].map { "https://example.invalid/\($0).jpg" }
        XCTAssertEqual(Set(shell.shown.asked).subtracting(before).map(\.url).filter { !after.contains($0) }.sorted(), [])
    }

    func testOnePressIsReadForAndNotTwo() {
        let shell = shell(.paint(aPicture()))
        show(Browse(shell: shell, seen: shell.seen))
        wait(0.6)
        XCTAssertFalse(shell.shown.addresses.contains { $0.contains("/30") || $0.contains("/wide/2") })
    }

    /// A read the remote moved away from is stopped; one it moved onto goes on.
    func testOnlyWhatIsNoLongerWantedIsStopped() {
        let told = ToldPictures(.silence)
        let reads = Reads()
        let near = Want(url: "https://example.invalid/near.jpg", wide: 10, high: 10)
        let far = Want(url: "https://example.invalid/far.jpg", wide: 10, high: 10)
        reads.start([near, far], told)
        wait(0.05)
        reads.keep([near])
        reads.start([near], told)
        wait(0.05)
        XCTAssertEqual(told.stopped, 1)
        XCTAssertEqual(told.asked.count, 2, "a read that was going on was asked for again")
    }

    /// A picture that is not coming is asked for once by the reading ahead, not at every press.
    func testAPictureThatIsNotComingIsLeftAlone() {
        let told = ToldPictures(.refuse("gone"))
        let reads = Reads()
        let want = Want(url: "https://example.invalid/gone.jpg", wide: 10, high: 10)
        for _ in 0..<3 {
            reads.start([want], told)
            wait(0.05)
        }
        XCTAssertEqual(told.asked.count, 1)
    }

    /// The mark rests at 3.2 s and lifts from 3.8 s. A page whose pictures are late holds it, for a second.
    func testTheOpeningWaitsForThePicturesAndNotForLong() {
        let shell = shell(.silence)
        shell.seen.words = ["nav.home": "Home"]
        func lifts(_ looked: Bool) -> TimeInterval {
            let state = OpeningState()
            state.soundsOver = true
            state.looked = looked
            let began = Date()
            show(OpeningLayer(shell: shell, seen: shell.seen, state: state))
            while !state.swell && Date().timeIntervalSince(began) < 9 { wait(0.02) }
            return Date().timeIntervalSince(began)
        }
        let whole = lifts(true)
        let late = lifts(false)
        XCTAssertEqual(whole, 3.8, accuracy: 0.5)
        XCTAssertEqual(late - whole, 1, accuracy: 0.4)
    }
}
#endif
