#if canImport(UIKit)
import Heard
import SurfacesShared
import SwiftUI
import UIKit
import XCTest

@testable import SurfacesVision

/// The player's volume, pressed as a viewer presses it and heard as the device's player hears it.
@MainActor
final class VolumeTests: XCTestCase {
    /// The whole player in a window, with a way to press what is on it.
    @MainActor
    private final class Room {
        let shell: NoShell
        private let window: UIWindow

        init(_ shell: NoShell) {
            self.shell = shell
            window = UIWindow(frame: CGRect(origin: .zero, size: aWindow))
            window.rootViewController = UIHostingController(rootView: Watch(shell: shell, seen: shell.seen))
            window.makeKeyAndVisible()
            turn()
        }

        func turn(_ seconds: Double = 0.3) {
            window.layoutIfNeeded()
            RunLoop.current.run(until: Date().addingTimeInterval(seconds))
        }

        func close() { window.isHidden = true; window.rootViewController = nil }

        private func gather(_ node: AnyObject, _ found: inout [NSObject]) {
            guard let node = node as? NSObject, !node.accessibilityElementsHidden else { return }
            if node.isAccessibilityElement { return found.append(node) }
            if let inside = node.accessibilityElements, !inside.isEmpty { return inside.forEach { gather($0 as AnyObject, &found) } }
            (node as? UIView)?.subviews.forEach { gather($0, &found) }
        }

        /// The one thing said with these words, a button or the line that slides.
        func thing(_ key: String, button: Bool) -> NSObject? {
            _ = heard(in: window)
            var found: [NSObject] = []
            gather(window, &found)
            return found.first { $0.accessibilityLabel == visionWords[key]! && $0.accessibilityTraits.contains(.button) == button }
        }
    }

    private func open(_ shell: NoShell) -> Room { Room(shell) }

    func testOpeningAFilmTellsThePlayerTheLevelShown() {
        let shell = aWatchingShell()
        let room = open(shell)
        defer { room.close() }
        XCTAssertEqual(room.thing("player.audio", button: false)?.accessibilityValue, "100%")
        XCTAssertEqual(shell.played.levels, [100], "the player keeps whatever the last film left it at")
    }

    /// The levels a line passes on its way to zero are not the one to come back to.
    func testUnmuteComesBackToWhereTheLineLastRested() {
        var sound = Loudness()
        sound.slide(to: 60)
        sound.rest()
        for level in [40, 12, 1, 0] { sound.slide(to: level) }
        sound.rest()
        XCTAssertEqual(sound.level, 0)
        sound.flip()
        XCTAssertEqual(sound.level, 60)
        sound.flip()
        XCTAssertEqual(sound.level, 0)
        sound.flip()
        XCTAssertEqual(sound.level, 60)
    }

    func testUnmuteAfterSlidingToZeroIsHeard() {
        let shell = aWatchingShell()
        let room = open(shell)
        defer { room.close() }
        for _ in 0..<10 {
            room.thing("player.audio", button: false)?.accessibilityDecrement()
            room.turn(0.05)
        }
        XCTAssertEqual(shell.played.levels.last, 0, "the line did not reach zero, so this proves nothing")
        guard let speaker = room.thing("player.unmute", button: true) else { return XCTFail("a silent film offers no Unmute") }
        _ = speaker.accessibilityActivate()
        room.turn()
        XCTAssertGreaterThan(shell.played.levels.last ?? 0, 0, "Unmute left the film silent")
        XCTAssertEqual(
            room.thing("player.audio", button: false)?.accessibilityValue, "\(shell.played.levels.last ?? -1)%",
            "the level shown is not the level the player was told"
        )
        XCTAssertNil(room.thing("player.unmute", button: true), "a film that can be heard still offers Unmute")
    }
}
#endif
