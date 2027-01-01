#if canImport(UIKit)
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import XCTest

@testable import SurfacesVision

/// Who is watching, asked again after time away: over whatever is up, and no way round it.
///
/// What scrolls cannot be read here (`Speech.swift`), and the picker's faces scroll. So it is known
/// by its own read of the limits, by what is no longer there, and by there being no way back.
@MainActor
final class IdlePickerTests: XCTestCase {

    private func gate(_ ask: Bool) -> Contract.View {
        Contract.View.with { $0.gate = Contract.GateView.with { $0.ask = ask } }
    }

    func testThePickerStandsInPlaceOfThePageAndOffersNoWayBack() {
        let shell = aTitleShell()
        let seen = shell.seen
        seen.active = "p1"
        seen.profiles = [person("Ibrahim", "p1"), person("Sam", "p2")]
        seen.nav = aNav
        seen.words["common.back"] = "Back"
        let window = UIWindow(frame: CGRect(origin: .zero, size: aWindow))
        window.rootViewController = UIHostingController(rootView: SurfacesVision.Window(shell: shell, seen: seen))
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        func said() -> [String] {
            RunLoop.current.run(until: Date().addingTimeInterval(1.5))
            return words(heard(in: window))
        }
        let pickers = { shell.asks.filter { $0 == "/v1/hello" }.count }
        XCTAssertTrue(said().contains("Films"), "the bar stands beside the title: \(said())")
        XCTAssertEqual(pickers(), 0)

        seen.take(gate(true))
        let asked = said()
        let first = pickers()
        XCTAssertGreaterThan(first, 0, "the picker is not up")
        XCTAssertFalse(asked.contains("Films"), "the bar is still there: \(asked)")
        XCTAssertFalse(asked.contains("Back"), "a way back past it: \(asked)")

        seen.take(Contract.View())
        XCTAssertFalse(said().contains("Films"))
        XCTAssertEqual(pickers(), first, "the same picker, not a new one")

        seen.take(gate(false))
        XCTAssertTrue(said().contains("Films"), "the page that was up is back")

        // At the picker already, with its own way back, it is another once it asks.
        seen.route = RouteTarget(target: .profiles)
        XCTAssertTrue(said().contains("Back"))
        let second = pickers()
        XCTAssertGreaterThan(second, first)
        seen.take(gate(true))
        XCTAssertFalse(said().contains("Back"))
        XCTAssertGreaterThan(pickers(), second, "what was typed in the one before would still be there")
    }
}
#endif
