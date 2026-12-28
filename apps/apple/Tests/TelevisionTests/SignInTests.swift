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

/// Signing in on a television: by a phone, or by the remote.
@MainActor
final class SignInTests: XCTestCase {
    private let tv = CGSize(width: 1920, height: 1080)

    /// A code is asked for by the page that shows one, dropped when the viewer turns to the remote,
    /// and dropped when the page goes.
    func testOnlyThePhoneWayKeepsACodeAlive() throws {
        let shell = SignInShell()
        try stand(SignIn(shell: shell, seen: shell.seen), "tv-signin-phone") { press in
            XCTAssertEqual(shell.asked, ["sign in"])
            press(.right)
            XCTAssertEqual(shell.asked, ["sign in", "stop"])
            press(.left)
            XCTAssertEqual(shell.asked, ["sign in", "stop", "sign in"])
        }
        XCTAssertEqual(shell.asked.last, "stop")
    }

    /// A code is read out in halves, and no page of signing in names an address.
    func testTheCodeIsInHalvesAndNoAddressIsShown() throws {
        let shell = SignInShell()
        let heard = try stand(SignIn(shell: shell, seen: shell.seen), nil) { _ in }
        let said = heard.map { "\($0.label) \($0.value)" }.joined(separator: "\n")
        XCTAssertTrue(said.contains("VQLN\u{00A0}GJFD"), said)
        XCTAssertFalse(said.contains("example"), said)
    }

    /// A new password is a phone's work: the remote's page says so.
    func testTheRemoteWaySendsAForgottenPasswordToAPhone() throws {
        let shell = SignInShell()
        let heard = try stand(SignIn(shell: shell, seen: shell.seen), "tv-signin-remote", after: [.right, .down]) { _ in }
        XCTAssertTrue(heard.contains { $0.label == words["recover.on_phone"] })
    }

    private let words = SignInShell.words

    @discardableResult
    private func stand(_ page: SignIn, _ name: String?, after presses: [Word] = [], _ check: ((Word) -> Void) -> Void) throws -> [Heard] {
        let host = UIHostingController(rootView: page)
        let window = UIWindow(frame: CGRect(origin: .zero, size: tv))
        window.rootViewController = host
        window.makeKeyAndVisible()
        host.view.frame = CGRect(origin: .zero, size: tv)
        func settle() {
            host.view.setNeedsLayout()
            host.view.layoutIfNeeded()
            RunLoop.current.run(until: Date().addingTimeInterval(0.15))
        }
        func press(_ word: Word) {
            _ = remoteOf(host.view)?.handler?(word)
            settle()
        }
        settle()
        XCTAssertNotNil(remoteOf(host.view), "the page has no remote receiver")
        presses.forEach(press)
        let found = heard(in: host.view)
        if let name, let folder = ProcessInfo.processInfo.environment["STREAMS_APPLE_EVIDENCE_DIR"] {
            let picture = UIGraphicsImageRenderer(size: tv).image { _ in
                host.view.drawHierarchy(in: CGRect(origin: .zero, size: tv), afterScreenUpdates: true)
            }
            try picture.pngData()?.write(to: URL(fileURLWithPath: folder).appendingPathComponent("\(name).png"))
        }
        check(press)
        window.rootViewController = nil
        window.isHidden = true
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        return found
    }

    private func remoteOf(_ view: UIView) -> RemoteUIView? {
        (view as? RemoteUIView) ?? view.subviews.lazy.compactMap { self.remoteOf($0) }.first
    }
}

@MainActor
private final class SignInShell: Shell {
    static let words = [
        "common.back": "Back", "common.next": "Next",
        "recover.on_phone": "Forgot your password? Reset it on your phone, then come back here.",
        "signin.choose": "Choose how to sign in", "signin.email": "Email address",
        "signin.getting": "Getting a code...", "signin.off": "Phone sign-in is not available right now.",
        "signin.password": "Password", "signin.phone": "Use Phone", "signin.remote": "Use Remote",
        "signin.phone.tv": "This TV signs in by itself once you confirm.",
        "signin.step1": "Point your phone or tablet's camera at this code",
        "signin.step2": "Confirm this code on your phone or tablet",
    ]
    let seen = Seen()
    private(set) var asked: [String] = []

    init() {
        seen.words = Self.words
        seen.device = .with {
            $0.state = .waiting
            $0.userCode = "VQLNGJFD"
            $0.verificationUri = "https://streams.example/activate"
            $0.verificationUriComplete = "https://streams.example/activate?code=VQLNGJFD"
        }
    }

    var pictures: Pictures { ToldPictures() }
    var player: Player { fatalError("no screen under test plays") }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) {}
    func swap(_ address: String) {}
    func back() {}
    func act(_ action: Action) {
        asked.append(action == .deviceSignInStop(ActionDeviceSignInStop()) ? "stop" : "sign in")
    }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}
#endif
