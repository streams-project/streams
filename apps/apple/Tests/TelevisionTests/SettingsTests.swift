#if canImport(UIKit)
import Contract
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
    let shown = ToldPictures()
    var pictures: Pictures { shown }
    var answers: [String: Data] = [:]
    var holding: Set<String> = []
    private var held: [String: (Int, Data) -> Void] = [:]
    /// What each change is answered with.
    var change: (String, String) -> (Int, Data) = { _, _ in (200, Data()) }
    private(set) var sent: [String] = []
    private(set) var acted: [Action] = []

    /// The values of the settings the screen asked to keep, in order.
    var kept: [String] {
        acted.compactMap { action in
            guard case let .command(what)? = action.action, case let .setting(setting)? = what.command.command else { return nil }
            return setting.value
        }
    }

    var player: Player { fatalError("no screen under test plays") }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) {}
    func swap(_ address: String) {}
    func back() {}
    func act(_ action: Action) { acted.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        if holding.contains(path) { held[path] = reply; return }
        if let body = answers[path] { reply(200, body) } else { reply(404, Data()) }
    }
    func answer(_ path: String, _ body: Data) {
        holding.remove(path)
        held.removeValue(forKey: path)?(200, body)
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        sent.append("\(method) \(path)")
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
            let receiver = try XCTUnwrap(remote(in: host.view), "the screen has no remote on it")
            _ = receiver.handler?(word)
            settle()
        }
    }

    var said: [String] { heard(in: host.view).map(\.label) }

    private func remote(in view: UIView) -> RemoteUIView? {
        if let found = view as? RemoteUIView { return found }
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
}
#endif
