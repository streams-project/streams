#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesTV

/// Who is watching, asked again after time away: over whatever is up, and no way round it.
@MainActor
final class IdlePickerTests: XCTestCase {
    private let tv = CGSize(width: 1920, height: 1080)

    private func gate(_ ask: Bool) -> Contract.View {
        Contract.View.with { $0.gate = Contract.GateView.with { $0.ask = ask } }
    }

    func testThePickerStandsInPlaceOfThePageAndBackStaysOnIt() throws {
        let shell = AskedShell()
        let seen = shell.seen
        seen.words = tvWords
        seen.active = "p1"
        seen.profiles = [person("Ada", "p1"), person("Bo", "p2", hasPin: true)]
        let film = try TitleKey("movie:7")
        seen.route = RouteTarget(target: .title, title: film)
        seen.detail = TitleDetail.with { $0.title = film; $0.name = "North Road"; $0.overview = "A road." }
        let window = UIWindow(frame: CGRect(origin: .zero, size: tv))
        window.rootViewController = UIHostingController(rootView: Television(shell: shell))
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        func said() -> [String] {
            RunLoop.current.run(until: Date().addingTimeInterval(0.4))
            return words(heard(in: window))
        }
        func press(_ word: Word) throws {
            let receiver = try XCTUnwrap(receiver(window), "nothing hears the remote")
            _ = receiver.handler?(word)
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
        // The screens are not read before the opening has played.
        let end = Date().addingTimeInterval(20)
        while said().isEmpty, Date() < end {}
        XCTAssertFalse(said().isEmpty, "the page never came")
        XCTAssertFalse(said().contains { $0.contains("Ada") })
        XCTAssertFalse(shell.asks.contains("/v1/hello"), "the picker is not up yet")

        seen.take(gate(true))
        XCTAssertTrue(said().contains { $0.contains("Ada") }, "\(said())")
        XCTAssertFalse(said().contains { $0.contains("North Road") })

        try press(.back)
        try press(.down)
        XCTAssertTrue(said().contains { $0.contains("Bo") })
        try press(.ok)
        try press(.back)
        try press(.back)
        XCTAssertEqual(shell.went, [], "Back went past the picker")
        XCTAssertEqual(shell.acted.count, 0)
        seen.take(Contract.View())
        XCTAssertTrue(said().contains { $0.contains("Bo") || $0.contains("Ada") })

        seen.take(gate(false))
        XCTAssertFalse(said().contains { $0.contains("Ada") }, "the page that was up is back: \(said())")
    }

    private func receiver(_ view: UIView) -> RemoteUIView? {
        (view as? RemoteUIView) ?? view.subviews.lazy.compactMap { self.receiver($0) }.first
    }
}

@MainActor
private final class AskedShell: Shell {
    let seen = Seen()
    let shown = ToldPictures(.refuse("no test here draws pictures"))
    private(set) var went: [String] = []
    private(set) var asks: [String] = []
    private(set) var acted: [Action] = []
    var pictures: Pictures { shown }
    var player: Player { fatalError("no screen under test plays") }
    private let still = StillReel()
    var reel: Reel { still }
    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() { went.append("back") }
    func act(_ action: Action) { acted.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        asks.append(path)
        reply(0, Data())
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

private final class StillReel: Reel {
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any { UIView() }
    func play(_ picture: Any, _ on: Bool) {}
    func release(_ picture: Any) {}
    func hold(_ still: Bool) {}
}
#endif
