#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesPhone

/// Who is watching, asked again after time away: over whatever is up, and no way round it.
@MainActor
final class IdlePickerTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)
    private var window: UIWindow!

    private func gate(_ ask: Bool) -> Contract.View {
        Contract.View.with { $0.gate = Contract.GateView.with { $0.ask = ask } }
    }

    private func put<V: SwiftUI.View>(_ view: V) {
        window = UIWindow(frame: CGRect(origin: .zero, size: phone))
        window.rootViewController = UIHostingController(rootView: view)
        window.makeKeyAndVisible()
    }

    override func tearDown() async throws { await MainActor.run { window?.isHidden = true } }

    private func said() -> [String] {
        RunLoop.current.run(until: Date().addingTimeInterval(0.8))
        return words(heard(in: window))
    }

    private func two(_ seen: Seen) {
        var bo = Profile(hasPin: true, id: "p2", kids: false, main: false, name: "Bo")
        bo.hasPin_p = true
        seen.profiles.append(bo)
    }

    private var who: String { phoneWords["profiles.choose.phone"]! }

    func testThePickerStandsInPlaceOfThePageUntilItIsAnswered() {
        let (shell, seen) = homeSeen()
        two(seen)
        put(Phone(shell: shell))
        XCTAssertTrue(said().contains { $0.contains("Glasshouse") }, "the page is up first")

        seen.take(gate(true))
        let asked = said()
        XCTAssertTrue(asked.contains(who), "\(asked)")
        XCTAssertTrue(asked.contains { $0.contains("Bo") })
        XCTAssertFalse(asked.contains { $0.contains("Glasshouse") || $0.contains("My Example") }, "the page or its bar is still there to be read: \(asked)")

        seen.take(Contract.View())
        XCTAssertTrue(said().contains(who), "a view that says nothing of it changes nothing")

        seen.take(gate(false))
        let back = said()
        XCTAssertFalse(back.contains(who))
        XCTAssertTrue(back.contains { $0.contains("Glasshouse") }, "the page that was up is back")
    }

    /// A title has a way back and the page it was opened from lies under it; a sheet lies over both.
    func testNothingOfATitleItsSheetOrTheSavedFilmsIsLeft() {
        let (shell, seen) = titleSeen()
        seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ibrahim")]
        two(seen)
        let place = Place()
        put(Phone(shell: shell, place: place))
        XCTAssertTrue(said().contains(phoneWords["common.back"]!))
        place.show { Text("A sheet of the title") }
        place.openSaved()
        XCTAssertTrue(said().contains("A sheet of the title"))

        seen.take(gate(true))
        let asked = said()
        XCTAssertTrue(asked.contains(who), "\(asked)")
        XCTAssertFalse(asked.contains(phoneWords["common.back"]!), "a way back past it: \(asked)")
        XCTAssertFalse(asked.contains("A sheet of the title"))
        XCTAssertNil(place.sheet)
        XCTAssertFalse(place.savedOpen)
        seen.take(gate(false))
        XCTAssertFalse(said().contains("A sheet of the title"), "it does not come back either")
    }

    func testAPinThatWasBeingTypedIsDroppedWhenItAsks() {
        let (shell, seen) = homeSeen()
        two(seen)
        seen.route = RouteTarget(target: .profiles)
        let place = Place()
        put(Phone(shell: shell, place: place))
        XCTAssertTrue(said().contains(who))
        place.show { Text("The PIN of Bo") }
        XCTAssertTrue(said().contains("The PIN of Bo"))
        seen.take(gate(true))
        let asked = said()
        XCTAssertTrue(asked.contains(who))
        XCTAssertFalse(asked.contains("The PIN of Bo"))
    }
}
#endif
