#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import Stand
import SwiftUI
import XCTest

@testable import SurfacesTV

/// A `Shell` whose reads can be held back and whose changes answer what a test says.
@MainActor
final class SettingsShell: Shell {
    let seen = Seen()
    var shown = ToldPictures()
    var pictures: Pictures { shown }
    var answers: [String: Data] = [:]
    var holding: Set<String> = []
    private var held: [String: (Int, Data) -> Void] = [:]
    /// What each change is answered with.
    var change: (String, String) -> (Int, Data) = { _, _ in (200, Data()) }
    private(set) var sent: [String] = []
    /// What went with each of them.
    private(set) var bodies: [Data] = []
    /// A player, for the one screen here that draws a film.
    var film: Player?
    private(set) var acted: [Action] = []
    // `Shell.read` is a nonisolated async method, so two reads of one screen call `ask` from
    // worker threads at once while the test reads what was asked for on the main actor.
    private let lock = NSLock()
    private var askedPaths: [String] = []
    var asked: [String] { lock.withLock { askedPaths } }

    /// The values of the settings the screen asked to keep, in order.
    var kept: [String] {
        acted.compactMap { action in
            guard case let .command(what)? = action.action, case let .setting(setting)? = what.command.command else { return nil }
            return setting.value
        }
    }

    var player: Player { film ?? { fatalError("no screen under test plays") }() }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    /// The pages gone to, and the ones that took another's place.
    private(set) var went: [String] = []
    private(set) var swapped: [String] = []
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { swapped.append(address) }
    func back() {}
    func act(_ action: Action) { acted.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        let waits = lock.withLock { () -> Bool in
            askedPaths.append(path)
            guard holding.contains(path) else { return false }
            held[path] = reply
            return true
        }
        if waits { return }
        if let body = answers[path] { reply(200, body) } else { reply(404, Data()) }
    }
    func answer(_ path: String, _ body: Data) {
        let reply = lock.withLock { () -> ((Int, Data) -> Void)? in
            holding.remove(path)
            return held.removeValue(forKey: path)
        }
        reply?(200, body)
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        sent.append("\(method) \(path)")
        bodies.append(body)
        let (status, body) = change(method, path)
        reply(status, body)
    }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

/// A screen held in a window while a test presses the remote on it and answers its reads.
@MainActor
final class Stage {
    private let host: UIViewController
    private let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 1920, height: 1080))

    init<V: SwiftUI.View>(_ view: V) {
        host = UIHostingController(rootView: view)
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = window.frame
        settle()
    }

    func settle() {
        host.view.setNeedsLayout()
        host.view.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.2))
    }

    func press(_ words: Word...) throws {
        for word in words {
            // A change of page reaches the receivers on the next pass, after the words do.
            settle()
            let receiver = try XCTUnwrap(remote(in: host.view), "the screen has no remote on it")
            _ = receiver.handler?(word)
            settle()
        }
    }

    var said: [String] { heard(in: host.view).map(\.label) }
    var found: [Heard] { heard(in: host.view) }

    /// The receiver that takes the keys: a page drawn over another has its own, and the one under it lets go.
    private func remote(in view: UIView) -> RemoteUIView? {
        if let found = view as? RemoteUIView, found.on { return found }
        return view.subviews.lazy.compactMap { self.remote(in: $0) }.first
    }
}

@MainActor
final class SettingsScreenTests: XCTestCase {
    func testASettingChosenWhileTheSettingsAreBeingReadStands() throws {
        let shell = SettingsShell()
        let path = "/v1/profiles/me/settings"
        shell.holding = [path]
        let stage = Stage(Settings(shell: shell, seen: shell.seen))
        try stage.press(.right, .ok)

        let read = ProfileSettings.with { $0.autoplayNext = true; $0.autoplayPreviews = false }
        shell.answer(path, try read.serializedData())
        stage.settle()
        // Press it again, then the untouched line under it: each sends the opposite of what it shows.
        try stage.press(.ok, .down, .ok)

        XCTAssertEqual(shell.kept, ["false", "true", "true"])
    }

    private func signOut(all: Bool) throws {
        let shell = SettingsShell()
        shell.seen.words = [
            "settings.confirm_identity": "Confirm your password to continue",
            "error.no_server": "Cannot reach the server",
        ]
        shell.answers["/v1/devices"] = try DeviceList.with { list in
            list.devices = [DeviceSession.with { $0.id = "d1"; $0.name = "Den" }]
        }.serializedData()
        var proved = false
        let needed = try ErrorBody.with { $0.code = .stepUpRequired }.serializedData()
        shell.change = { _, path in
            if path == "/v1/auth/confirm" { proved = true }
            return proved ? (200, Data()) : (403, needed)
        }
        let stage = Stage(Settings(shell: shell, seen: shell.seen))
        // Devices is the fifth section; "sign out all others" is the line under the one device.
        try stage.press(.down, .down, .down, .down, .right)
        if all { try stage.press(.down) }
        try stage.press(.ok, .up, .ok)

        XCTAssertTrue(stage.said.contains { $0.contains("Confirm your password to continue") }, "\(stage.said)")
        XCTAssertFalse(stage.said.contains { $0.contains("Cannot reach the server") }, "\(stage.said)")
        // One letter, then Next, the right hand pill under the letters.
        try stage.press(.ok, .down, .down, .down, .down, .down, .right, .ok)

        let removal = all ? "DELETE /v1/devices" : "DELETE /v1/devices?id=d1"
        XCTAssertEqual(shell.sent, [removal, "POST /v1/auth/confirm", removal])
    }

    func testADeviceThatNeedsThePasswordFirstAsksForItAndIsThenSignedOut() throws { try signOut(all: false) }

    func testSigningOutTheOtherDevicesAsksForThePasswordFirst() throws { try signOut(all: true) }
}
#endif
