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

/// The settings: one page over another, what is asked of the server for each, and what happens when
/// the server says no.
@MainActor
final class SettingsTests: XCTestCase {
    private let phone = CGSize(width: 393, height: 852)
    private let me = Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ibrahim")
    private let noor = Profile(hasPin: true, id: "p2", kids: false, main: false, name: "Noor")

    private func stand() -> AnsweringShell {
        let shell = AnsweringShell()
        shell.seen.words = phoneWords
        shell.seen.language = "en"
        shell.seen.profiles = [me, noor]
        shell.seen.active = "p1"
        shell.seen.route = RouteTarget(screen: .settings, target: .screen)
        return shell
    }

    private func body(_ message: any Message) -> Data { (try? message.serializedBytes()) ?? Data() }

    // MARK: - A profile with a PIN

    /// The host puts the notice into words, so looking it up as a key said "wrong PIN" to a profile
    /// that was locked and to a phone with no connection.
    func testARefusedPinSaysTheNoticesOwnWords() {
        let seen = stand().seen
        seen.notice = "Too many tries. Wait a little."
        XCTAssertEqual(pinRefusal(seen), "Too many tries. Wait a little.")
        seen.notice = nil
        XCTAssertEqual(pinRefusal(seen), seen.words["error.pin_wrong"])
    }

    func testAPinCannotBeSubmittedAgainUntilTheDelayedRefusalArrives() {
        var attempt = ProfilePinAttempt()
        XCTAssertTrue(attempt.begin(at: 5))
        XCTAssertFalse(attempt.begin(at: 5))
        XCTAssertFalse(attempt.refused(at: 5))
        XCTAssertTrue(attempt.waiting)

        XCTAssertTrue(attempt.refused(at: 6))
        XCTAssertFalse(attempt.waiting)
        XCTAssertTrue(attempt.begin(at: 6))
        XCTAssertFalse(attempt.refused(at: 6))
        XCTAssertTrue(attempt.waiting)
    }

    // MARK: - Pages over pages

    func testAPageOpenedFromElsewhereGoesStraightBackOut() {
        let place = Place()
        place.enter([.account])
        XCTAssertFalse(place.pop(), "the viewer never saw the page under this one")
        place.push(.devices)
        XCTAssertTrue(place.pop())
        XCTAssertEqual(place.steps, [.account])
    }

    func testLeavingTheSettingsForgetsWhereTheViewerWas() {
        let place = Place()
        place.enter([.account])
        place.follow(RouteTarget(target: .home), Seen())
        XCTAssertEqual(place.steps, [])
        XCTAssertEqual(place.floor, 0)
    }

    func testArrivingAtTheSettingsKeepsThePageAskedFor() {
        let place = Place()
        place.enter([.profile("p1")])
        place.follow(RouteTarget(screen: .settings, target: .screen), Seen())
        XCTAssertEqual(place.steps, [.profile("p1")])
    }

    // MARK: - What is kept

    func testASettingsRefreshDoesNotUndoANewerChoice() async {
        let shell = stand()
        let path = "/v1/profiles/me/settings"
        let initial = body(ProfileSettings.with { $0.autoplayNext = true })
        shell.answers["GET " + path] = (200, initial)
        shell.answers["PATCH " + path] = (200, Data())
        let held = Held()
        await held.readSettings(shell)

        let asked = expectation(description: "refresh began")
        var answer: ((Int, Data) -> Void)?
        shell.holdAnswer[path] = { reply in answer = reply; asked.fulfill() }
        let refresh = Task { await held.readSettings(shell) }
        await fulfillment(of: [asked], timeout: 2)
        held.change(shell, { $0.autoplayNext = false }, refused: { XCTFail("write refused") })
        answer?(200, initial)
        await refresh.value

        XCTAssertEqual(held.settings.value?.autoplayNext, false)
    }

    func testARefusedSettingGoesBackToWhatItWas() async {
        let shell = stand()
        shell.answers["GET /v1/profiles/me/settings"] = (200, body(ProfileSettings.with { $0.autoplayNext = true }))
        shell.answers["PATCH /v1/profiles/me/settings"] = (503, Data())
        let held = Held()
        await held.readSettings(shell)
        let told = expectation(description: "the viewer is told")
        held.change(shell, { $0.autoplayNext = false }, refused: { told.fulfill() })
        XCTAssertEqual(held.settings.value?.autoplayNext, false, "the switch does not move at once")
        await fulfillment(of: [told], timeout: 2)
        XCTAssertEqual(held.settings.value?.autoplayNext, true)
    }

    /// Two choices one after the other are sent in the order they were made, the second whole.
    func testChoicesAreSentInOrder() async throws {
        let shell = stand()
        shell.answers["GET /v1/profiles/me/settings"] = (200, body(ProfileSettings.with { $0.autoplayNext = true }))
        shell.answers["PATCH /v1/profiles/me/settings"] = (200, Data())
        let held = Held()
        await held.readSettings(shell)
        held.change(shell, { $0.autoplayNext = false }, refused: {})
        held.change(shell, { $0.subtitleStyle["size"] = "2" }, refused: {})
        for _ in 0..<50 where shell.sent.count < 2 { try await Task.sleep(for: .milliseconds(10)) }
        let kept = try shell.sent.map { try ProfileSettings(serializedBytes: $0.body) }
        XCTAssertEqual(kept.map(\.autoplayNext), [false, false])
        XCTAssertEqual(kept.map { $0.subtitleStyle["size"] ?? "" }, ["", "2"])
    }

    // MARK: - Who it is

    func testOnlyAnAskForThePasswordOpensThePasswordSheet() {
        let stepUp = body(ErrorBody.with { $0.code = .stepUpRequired; $0.label = "error.step_up_required" })
        let refused = body(ErrorBody.with { $0.code = .refused; $0.label = "error.main_profile" })
        XCTAssertTrue(wantsPassword(403, stepUp))
        XCTAssertFalse(wantsPassword(403, refused), "a refusal is not put right by a password")
        XCTAssertFalse(wantsPassword(401, stepUp))
    }

    func testARefusalIsSaidInTheServersReasonWhereThereAreWordsForIt() {
        let seen = Seen()
        seen.words = phoneWords
        XCTAssertEqual(refusal(body(ErrorBody.with { $0.label = "error.password" }), seen), phoneWords["error.password"])
        XCTAssertEqual(refusal(body(ErrorBody.with { $0.label = "error.never_heard_of" }), seen), phoneWords["error.try_again"])
        XCTAssertEqual(refusal(nil, seen), phoneWords["error.try_again"])
    }

    /// The change is made once the password is right, and is not asked for a second time.
    func testAChangeThatNeedsThePasswordOpensTheSheetAndSendsNothingElse() async {
        let shell = stand()
        let place = Place()
        shell.answers["PUT /v1/profiles/p2/limits"] = (403, body(ErrorBody.with { $0.code = .stepUpRequired }))
        var done = false, why: String?
        await sendAsked(shell, shell.seen, place, "PUT", "/v1/profiles/p2/limits", done: { _ in done = true }, refused: { why = $0 })
        XCTAssertNotNil(place.sheet)
        XCTAssertFalse(done)
        XCTAssertNil(why, "the viewer is told it failed before being asked")
        XCTAssertEqual(shell.sent.map(\.path), ["/v1/profiles/p2/limits"])
    }

    // MARK: - The name of a profile

    private func settle(_ done: () -> Bool) async throws {
        for _ in 0..<100 where !done() { try await Task.sleep(for: .milliseconds(10)) }
    }

    func testANameTypedIsSentOnTheWayOutWhichWaitsForTheAnswer() async throws {
        let name = ProfileName("Rose")
        var sent: [String] = [], left = 0
        name.typed = " Rosalind "
        name.close({ typed in XCTAssertEqual(left, 0, "the page left before the answer"); sent.append(typed); return nil }, "empty") { left += 1 }
        try await settle { left == 1 }
        XCTAssertEqual(sent, ["Rosalind"])
        XCTAssertEqual(left, 1)
        name.left({ sent.append($0); return nil }, "empty")
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertEqual(sent, ["Rosalind"], "a name already kept is sent again")
    }

    func testARefusedNameIsSaidAndASecondBackLeaves() async throws {
        let name = ProfileName("Rose")
        var left = 0
        name.typed = "Rosalind"
        name.close({ _ in "taken" }, "empty") { left += 1 }
        try await settle { name.wrong != nil }
        XCTAssertEqual(name.wrong, "taken")
        XCTAssertEqual(left, 0, "it left without saying the name was refused")
        name.close({ _ in "taken" }, "empty") { left += 1 }
        XCTAssertEqual(left, 1)
        name.typed = "Rosa"
        XCTAssertNil(name.wrong, "the reason stands under a name it is not about")
    }

    func testAnEmptyNameIsNeverSentAndIsSaid() {
        let name = ProfileName("Rose")
        var left = 0
        name.typed = "   "
        name.close({ _ in XCTFail("sent"); return nil }, "empty") { left += 1 }
        XCTAssertEqual(name.wrong, "empty")
        XCTAssertEqual(left, 0)
        name.close({ _ in XCTFail("sent"); return nil }, "empty") { left += 1 }
        XCTAssertEqual(left, 1)
    }

    /// Two names one after the other arrive in that order, and the way out waits for the second.
    func testALaterNameIsTheOneTheWayOutWaitsFor() async throws {
        let name = ProfileName("Rose")
        var sent: [String] = [], left = 0
        let send: ProfileName.Send = { typed in
            try? await Task.sleep(for: .milliseconds(20))
            sent.append(typed)
            return nil
        }
        name.typed = "Rosa"
        name.save(send, "empty")
        name.typed = "Rosalind"
        name.close(send, "empty") { XCTAssertEqual(sent, ["Rosa", "Rosalind"]); left += 1 }
        try await settle { left == 1 }
        XCTAssertEqual(left, 1)
    }

    func testAReplyForTheSameTextCannotFinishALaterNameSave() async throws {
        let name = ProfileName("Rose")
        let replies = (0..<3).map { _ in AsyncStream<String?>.makeStream() }
        var sent: [String] = []
        var left = 0
        let send: ProfileName.Send = { typed in
            let index = sent.count
            sent.append(typed)
            var reply = replies[index].stream.makeAsyncIterator()
            return await reply.next() ?? nil
        }
        defer { for reply in replies { reply.continuation.finish() } }

        name.typed = "Rosa"
        name.save(send, "empty")
        name.typed = "Rosalind"
        name.save(send, "empty")
        name.typed = "Rosa"
        name.close(send, "empty") { left += 1 }

        try await settle { sent.count == 1 }
        XCTAssertEqual(sent, ["Rosa"])
        replies[0].continuation.yield(nil)
        try await settle { sent.count == 2 }
        XCTAssertEqual(sent, ["Rosa", "Rosalind"])
        XCTAssertEqual(left, 0)

        replies[1].continuation.yield(nil)
        try await settle { sent.count == 3 }
        XCTAssertEqual(sent, ["Rosa", "Rosalind", "Rosa"])
        replies[2].continuation.yield("taken")
        try await settle { name.wrong != nil }
        XCTAssertEqual(name.wrong, "taken")
        XCTAssertEqual(left, 0)
    }

    // MARK: - Words

    func testAgeLimitsAreNamed() {
        Speaking.digits = "latn"
        XCTAssertEqual(AgeWords.of("18", kids: false, phoneWords).name, phoneWords["profile.age.18"])
        XCTAssertEqual(AgeWords.of("12", kids: false, phoneWords).name, phoneWords["profile.age.limit"]!.fill("age", "12"))
        XCTAssertEqual(AgeWords.of("12", kids: true, phoneWords).name, phoneWords["profile.age.kids"])
    }

    func testEveryPageOfTheSettingsSpeaks() {
        let shell = stand()
        shell.answers["GET /v1/profiles/me/settings"] = (200, body(ProfileSettings.with { $0.autoplayNext = true; $0.autoplayPreviews = false }))
        shell.answers["GET /v1/profiles/p1/limits"] = (200, body(ProfileLimits.with { $0.ageRating = "18" }))
        shell.answers["GET /v1/profiles/p2/limits"] = (200, body(ProfileLimits.with { $0.ageRating = "12" }))
        shell.answers["GET /v1/languages"] = (200, body(LanguageList.with { $0.languages = [Language.with { $0.code = "en"; $0.name = "English" }] }))
        shell.answers["GET /v1/account"] = (200, body(Account.with { $0.firstName = "Ada"; $0.email = "ada@example.test" }))
        let steps: [SettingsStep] = [
            .account, .password, .devices, .transfer, .addProfile, .profile("p1"), .profile("p2"), .language("p1"),
            .restrictions("p2"), .lock("p2"), .icon("p1"), .spoken, .subtitles, .network,
        ]
        for step in steps {
            let held = Held()
            let found = heard(
                StepView(shell: shell, seen: shell.seen, held: held, step: step, open: { _ in }, back: {}),
                size: phone, settle: 0.4
            )
            XCTAssertEqual(silent(found), [], "\(step) has a stop that says nothing")
            XCTAssertEqual(assetNames(found), [], "\(step) reads a picture's file name")
            XCTAssertTrue(words(found).contains(phoneWords["common.back"]!), "\(step) has no way back")
        }
    }

    /// The main profile cannot be taken away, so its page does not offer to.
    func testOnlyAProfileThatCanBeTakenAwayOffersIt() {
        let shell = stand()
        func offers(_ id: String) -> Bool {
            words(heard(StepView(shell: shell, seen: shell.seen, held: Held(), step: .profile(id), open: { _ in }, back: {}), size: phone, settle: 0.3))
                .contains(phoneWords["profile.delete"]!)
        }
        XCTAssertFalse(offers("p1"))
        XCTAssertTrue(offers("p2"))
    }

    /// What the server keeps from a Kids profile is not offered on one.
    func testAKidsProfileIsNotOfferedTheAccount() {
        let shell = stand()
        shell.seen.profiles = [me, Profile(hasPin: false, id: "p3", kids: true, main: false, name: "Kids")]
        shell.seen.active = "p3"
        let found = words(heard(ProfileSheet(shell: shell, seen: shell.seen), size: phone, settle: 0.3))
        XCTAssertFalse(found.contains(phoneWords["settings.account"]!), "\(found)")
        XCTAssertFalse(found.contains(phoneWords["profiles.manage"]!), "\(found)")
    }
}

/// A shell whose server answers what the test told it to, and which keeps what was sent.
@MainActor
final class AnsweringShell: Shell {
    struct Sent { let method: String, path: String, body: Data }

    let seen = Seen()
    let shown = ToldPictures()
    var answers: [String: (Int, Data)] = [:]
    var holdAnswer: [String: (@escaping (Int, Data) -> Void) -> Void] = [:]
    private(set) var sent: [Sent] = []
    private(set) var went: [String] = []
    private(set) var acted: [Action] = []
    private let still = StillPlayer()

    var pictures: Pictures { shown }
    var player: Player { still }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() {}
    func act(_ action: Action) { acted.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        if let hold = holdAnswer[path] { hold(reply); return }
        let (status, body) = answers["GET " + (path.split(separator: "?").first.map(String.init) ?? path)] ?? (0, Data())
        reply(status, body)
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        sent.append(Sent(method: method, path: path, body: body))
        let (status, answer) = answers["\(method) \(path)"] ?? (0, Data())
        reply(status, answer)
    }
    func keep(_ profile: Profile) { seen.profiles = seen.profiles.map { $0.id == profile.id ? profile : $0 } }
    func keepAll(_ profiles: [Profile]) { seen.profiles = profiles }
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

/// A player that plays nothing: the settings tell it how words should look.
final class StillPlayer: Player {
    private(set) var looks: [String] = []
    func command(_ given: DriverCommand) {}
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { UIView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) { looks.append("\(size) \(color) \(background)") }
}
#endif
