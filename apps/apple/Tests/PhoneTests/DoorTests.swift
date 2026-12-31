#if canImport(UIKit)
import Foundation
import Contract
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import UIKit
import XCTest

@testable import SurfacesPhone

@MainActor
final class DoorTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)

    func testPhoneDoorOffersSignInAndNeverShowsHomeButton() {
        let shell = PhoneDoorShell()
        shell.seen.words = phoneWords
        shell.seen.accountsRequired = true

        let found = heard(Door(shell: shell, seen: shell.seen), size: phone)
        XCTAssertEqual(silent(found), [])
        XCTAssertEqual(assetNames(found), [])
        XCTAssertTrue(
            words(found).contains(phoneWords["door.sign_in"]!),
            "Sign In is shown on Door"
        )
        XCTAssertFalse(
            words(found).contains(phoneWords["nav.home"]!),
            "nav.home must never appear on Door"
        )
    }

    func testOfflineDownloadsPillAppearsOnWaitingButNotOverDoorSignIn() {
        let shell = PhoneDoorShell(withDownloads: true)
        shell.seen.words = phoneWords
        shell.seen.active = "p1"
        shell.seen.route = RouteTarget.with { $0.target = .start }

        let onDoor = heard(Phone(shell: shell), size: phone)
        XCTAssertTrue(words(onDoor).contains(phoneWords["door.sign_in"]!))
        XCTAssertFalse(
            words(onDoor).contains(phoneWords["downloads.title"]!),
            "Downloads pill must not cover Sign In on Door"
        )

        shell.seen.route = RouteTarget.with { $0.target = .wait }
        let onWait = heard(Phone(shell: shell), size: phone)
        XCTAssertTrue(
            words(onWait).contains(phoneWords["downloads.title"]!),
            "Downloads pill stays reachable while waiting offline"
        )
    }
}

/// A hello as a server answers it, with its one feature set the way the test says: `nil` leaves
/// it unset, which the contract reads as "accounts are required".
private func aHello(accountsRequired: Bool?) throws -> Hello {
    Hello.with {
        $0.contract = VersionRange.with { $0.min = ContractDate.with { $0.ymd = 20261105 }; $0.max = ContractDate.with { $0.ymd = 20261105 } }
        $0.features = Features.with { if let accountsRequired { $0.accountsRequired = accountsRequired } }
        $0.playback = true
        $0.brand = BrandValues.with { $0.name = "Sample Video"; $0.supportEmail = "support@host.example" }
        $0.ttlS = 300
    }
}

@MainActor
private func activate<V: SwiftUI.View>(_ view: V, size: CGSize, label: String) -> Bool {
    _ = heard(view, size: size)
    let host = UIHostingController(rootView: view)
    let window = UIWindow(frame: CGRect(origin: .zero, size: size))
    window.rootViewController = host
    window.isHidden = false
    window.makeKeyAndVisible()
    host.view.frame = CGRect(origin: .zero, size: size)
    host.view.setNeedsLayout()
    host.view.layoutIfNeeded()
    RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    let target = findAccessibilityElement(in: host.view, label: label)
    let activated = target?.accessibilityActivate() ?? false
    RunLoop.current.run(until: Date().addingTimeInterval(0.05))
    window.isHidden = true
    return activated
}

@MainActor
private func findAccessibilityElement(in node: AnyObject, label: String) -> NSObject? {
    guard let obj = node as? NSObject else { return nil }
    if obj.isAccessibilityElement && obj.accessibilityLabel == label {
        return obj
    }
    if let elements = obj.accessibilityElements {
        for child in elements {
            if let found = findAccessibilityElement(in: child as AnyObject, label: label) {
                return found
            }
        }
    }
    if let view = obj as? UIView {
        for sub in view.subviews {
            if let found = findAccessibilityElement(in: sub, label: label) {
                return found
            }
        }
    }
    return nil
}

@MainActor
private final class PhoneDoorShell: Shell {
    let seen = Seen()
    let shown = ToldPictures()
    private let kept: Downloads?
    private(set) var went: [String] = []

    init(withDownloads: Bool = false) {
        self.kept = withDownloads ? Room() : nil
    }

    var downloads: Downloads? { kept }
    var pictures: Pictures { shown }
    var player: Player { fatalError("no screen under test plays") }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() {}
    func act(_ action: Action) {}
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}
#endif
