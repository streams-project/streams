#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import Stand
import SurfacesShared
import SwiftUI
import SwiftProtobuf
import XCTest

@testable import SurfacesPhone

/// The ways in: what each page offers, what it sends, and that it says so in words.
@MainActor
final class SignInTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)

    private func stand(_ step: AccountStepView? = nil) -> AnsweringShell {
        let shell = AnsweringShell()
        shell.seen.words = phoneWords
        shell.seen.brand = "Sample Video"
        shell.seen.account = step
        return shell
    }

    func testSigningInOffersThePasswordACodeANewOneAndJoining() {
        let shell = stand()
        let found = heard(SignIn(shell: shell, seen: shell.seen), size: phone, settle: 0.3)
        XCTAssertEqual(silent(found), [])
        XCTAssertEqual(assetNames(found), [])
        for key in ["common.back", "door.sign_in", "signin.email", "signin.password", "signin.password.show", "signin.use_code", "signin.forgot", "door.join"] {
            XCTAssertTrue(words(found).contains(phoneWords[key]!), "\(key) is not offered: \(words(found))")
        }
    }

    /// "Get Started" and "Sign In" have one address between them, so the first says which it was.
    func testGetStartedOpensJoiningAndSaysTheRuleForAPassword() {
        let shell = stand()
        shell.seen.limits = Limits.with { $0.passwordMin = 8 }
        let place = Place()
        place.joining = true
        Speaking.digits = "latn"
        let found = heard(SignIn(shell: shell, seen: shell.seen).environment(place), size: phone, settle: 0.4)
        XCTAssertTrue(words(found).contains(phoneWords["signup.title"]!), "\(words(found))")
        XCTAssertTrue(words(found).contains(phoneWords["signup.password.hint"]!.fill("n", "8")), "\(words(found))")
        XCTAssertFalse(place.joining, "the next one to sign in would be asked to join")
    }

    func testTheDoorShowsTodaysTitlesOnlyWhenTheServerGivesThem() {
        let shell = stand()
        let bare = words(heard(Door(shell: shell, seen: shell.seen), size: phone, settle: 0.3))
        XCTAssertFalse(bare.contains(phoneWords["door.trending"]!), "\(bare)")
        XCTAssertTrue(bare.contains(phoneWords["door.join"]!))
        XCTAssertTrue(bare.contains(phoneWords["door.help"]!))

        shell.answers["GET /v1/public/trending"] = (200, (try? PublicTitles.with {
            $0.titles = [TitleDetail.with {
                $0.title = try! TitleKey("movie:12")
                $0.name = "North Road"
                $0.images = [Contract.Image.with { $0.role = .poster; $0.url = "https://pictures.example/a.jpg" }]
            }]
        }.serializedBytes()) ?? Data())
        let full = heard(Door(shell: shell, seen: shell.seen), size: phone, settle: 0.6)
        XCTAssertTrue(words(full).contains { $0.contains("North Road") }, "\(words(full))")
        XCTAssertEqual(silent(full), [])
    }

    func testATelevisionsCodeThatCameWithTheAddressIsFilledIn() {
        let shell = stand()
        shell.seen.route = RouteTarget.with { $0.target = .activate; $0.code = "ABCD-1234" }
        let found = heard(ActivateView(shell: shell, seen: shell.seen), size: phone, settle: 0.4)
        XCTAssertTrue(found.contains { $0.label == phoneWords["signin.code"] && $0.value == "ABCD-1234" }, "\(found)")
        XCTAssertEqual(silent(found), [])
    }
}
#endif
