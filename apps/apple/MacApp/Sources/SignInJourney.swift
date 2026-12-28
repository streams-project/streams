#if DEBUG
import AppKit
import Contract
import CoreHost
import Foundation
import Ports

/// The whole of signing in, walked in the running app by typing and clicking: joining, a wrong
/// password, a code from the mail, a phone, and a new password.
///
/// `--journey-mode signin --journey-mail <file>`, where the file holds the newest code the local
/// mailbox took. The spots clicked are those of a 1440 by 900 window.
extension MacJourneyDriver {
    private enum Spot {
        static let doorSignIn = CGPoint(x: 1369, y: 32)
        static let doorEmail = CGPoint(x: 600, y: 526)
        static let doorJoin = CGPoint(x: 914, y: 526)
        static let useCode = CGPoint(x: 720, y: 508)
        static let forgot = CGPoint(x: 720, y: 567)
        static let manage = CGPoint(x: 720, y: 640)
        static let face: CGFloat = 470
        static let firstRow = CGPoint(x: 720, y: 220)
        static let secondRow = CGPoint(x: 720, y: 308)
        static let profileName = CGPoint(x: 700, y: 354)
        static let withPhone = CGPoint(x: 596, y: 649)
        static let phoneUsePassword = CGPoint(x: 720, y: 687)
    }

    static func signInJourney(
        host: CoreHost.Host,
        window: NSWindow,
        outDir: URL,
        log: @escaping (String) -> Void,
        check: (String, Any) -> Void,
        fail: (String) -> Void
    ) async {
        let seen = host.seen
        let email = "ada@example.com"
        let mail = value(for: "--journey-mail", in: CommandLine.arguments).map { URL(fileURLWithPath: $0) }
        let first = UUID().uuidString, second = UUID().uuidString

        func shot(_ name: String) { capture(window, to: outDir.appendingPathComponent("\(name).png"), log: log) }
        func press(_ spot: CGPoint) async { click(window, x: spot.x, fromTop: spot.y); await settle(0.5) }
        func type(_ text: String) async {
            guard let editor = window.firstResponder as? NSTextView else { return fail("Nothing to type \(text.count) letters into") }
            editor.insertText(text, replacementRange: editor.selectedRange())
            await settle(0.25)
        }
        func enter() async {
            sendKey(window: window, chars: "\r", keyCode: 36, modifiers: [])
            await settle(0.3)
        }
        func expect(_ name: String, _ within: TimeInterval = 10, _ holds: @escaping () -> Bool) async {
            let held = await waitUntil(timeout: within, predicate: holds)
            check(name, held)
            if !held { fail("\(name): route=\(seen.route?.target.word ?? "nil") step=\(String(describing: seen.account)) notice=\(seen.notice ?? "")") }
            await settle(0.6)
        }
        /// Everything is found by where it stands, as a hand would.
        func profilePages(people: Int) async {
            await press(Spot.manage)
            shot("08c-manage")
            let before = seen.profiles
            await press(CGPoint(x: 720 - 184 * CGFloat(people + 1) / 2 + 184 * 2.5, y: Spot.face))
            await settle(1.2)
            shot("08d-profile-settings")
            check("a pencil changes nothing", seen.profiles == before)
            await press(Spot.firstRow)
            shot("08e-edit-profile")
            await press(Spot.profileName)
            await type("n")
            await enter()
            await expect("a profile is renamed on its own page") { seen.profiles.contains { $0.name == "Leon" } }
            await press(Spot.secondRow)
            await settle(0.4)
            await type(first)
            shot("08h-lock-password")
            await enter()
            await settle(1.2)
            await type("2468")
            shot("08i-lock-pin")
            await enter()
            await settle(0.4)
            await type("2468")
            await enter()
            await expect("a PIN is kept") { seen.profiles.contains { $0.name == "Leon" && $0.hasPin_p } }
            shot("08d-profile-settings-locked")
            sendKey(window: window, chars: "\u{1b}", keyCode: 53, modifiers: [])
            await settle(0.5)
            shot("08c-manage-back")
            await press(Spot.manage)
        }
        /// The code of the letter just sent. Taken away first, so an older one is never typed.
        func code() async -> String {
            guard let mail else { fail("No --journey-mail"); return "" }
            _ = await waitUntil(timeout: 10) { FileManager.default.fileExists(atPath: mail.path) }
            let code = (try? String(contentsOf: mail, encoding: .utf8)) ?? ""
            try? FileManager.default.removeItem(at: mail)
            check("a code of \(seen.limits.codeDigits) digits came", code.count == Int(seen.limits.codeDigits))
            return code
        }
        func signOut() async {
            host.act(.signOut(ActionSignOut(everywhere: false)))
            await expect("signed out to the door") { seen.route?.target == .start }
        }

        if let mail { try? FileManager.default.removeItem(at: mail) }
        resize(window, width: 1440, height: 900)
        await expect("the door opens", 15) { seen.route?.target == .start && !seen.words.isEmpty }
        await settle(3)
        shot("01-door")

        // Joining, with the address typed at the door.
        await press(Spot.doorEmail)
        await type(email)
        await press(Spot.doorJoin)
        await expect("get started opens the sign-in pages") { seen.route?.target == .signIn }
        await type("Ada")
        await enter()
        await type(first)
        shot("05-create-account")
        check("no phone code before it is asked for", seen.device?.hasUserCode != true)
        await enter()
        await expect("a new account signs in by itself") { seen.route?.target == .profiles && !seen.profiles.isEmpty }

        // A home with more than one person in it. The account comes with Ada and Kids.
        var home = seen.profiles
        for name in ["Grace", "Leo"] {
            let asked = (try? ProfileCreate.with { $0.name = name }.serializedData()) ?? Data()
            if let made = await host.write("POST", "/v1/profiles", asked).flatMap({ try? Profile(serializedBytes: $0) }) {
                home.insert(made, at: home.firstIndex { $0.kids } ?? home.endIndex)
            } else { fail("No profile for \(name)") }
        }
        for (at, avatar) in ["orange", "sky", "violet", "lime"].enumerated() where at < home.count {
            let look = (try? ProfileUpdate.with { $0.avatar = "/avatars/\(avatar).webp" }.serializedData()) ?? Data()
            if let kept = await host.write("PATCH", "/v1/profiles/\(home[at].id)", look).flatMap({ try? Profile(serializedBytes: $0) }) { home[at] = kept }
        }
        host.keepAll(home)
        check("four people live here", home.count == 4)
        await settle(1.5)
        shot("08-whos-watching")

        // A pencil opens that profile's own page. Nothing is changed over the faces.
        await profilePages(people: home.count)

        // A password that is wrong, said beside the line it is about.
        await signOut()
        await press(Spot.doorSignIn)
        await expect("sign in opens") { seen.route?.target == .signIn }
        await type(UUID().uuidString)
        shot("02-sign-in")
        await enter()
        await expect("a wrong password is refused") { seen.account?.state == .failed }
        shot("02b-sign-in-refused")
        host.back()
        await expect("back to the door") { seen.route?.target == .start }

        // A code from the mail.
        await press(Spot.doorSignIn)
        await press(Spot.useCode)
        await expect("a code is sent") { seen.account?.step == .sendCode && seen.account?.state == .done }
        let signInCode = await code()
        shot("03-email-code-empty")
        await type(signInCode)
        shot("03-email-code")
        await enter()
        await expect("the code signs in") { seen.route?.target == .profiles }

        // A phone. The code is asked for by opening the page, and dropped by leaving it.
        await signOut()
        await press(Spot.doorSignIn)
        await press(Spot.withPhone)
        await expect("the phone page has a code") { seen.device?.hasUserCode == true }
        shot("04-phone")
        await press(Spot.phoneUsePassword)
        await expect("leaving the phone page stops it") { seen.device?.state == .idle }

        // A new password.
        await press(Spot.forgot)
        shot("06-forgot-password")
        await enter()
        await expect("a reset code is sent") { seen.account?.step == .startRecovery && seen.account?.state == .done }
        await type(await code())
        await enter()
        await type(second)
        shot("07-new-password")
        await enter()
        await expect("a new password signs in by itself") { seen.route?.target == .profiles }

        // Signing in by phone, when something outside approves the code shown.
        if CommandLine.arguments.contains("--journey-approve") {
            await signOut()
            await press(Spot.doorSignIn)
            await press(Spot.withPhone)
            await expect("the phone page has a new code") { seen.device?.hasUserCode == true }
            try? "\(seen.device?.userCode ?? "") \(second)".write(to: outDir.appendingPathComponent("approve.txt"), atomically: true, encoding: .utf8)
            await expect("an approved phone signs this Mac in by itself", 30) { seen.route?.target == .profiles }
            try? FileManager.default.removeItem(at: outDir.appendingPathComponent("approve.txt"))
        }

        // Home: the window's buttons on the bar's own line, and the bell's count in front.
        if let ada = seen.profiles.first(where: { $0.name == "Ada" }) {
            host.act(.enterProfile(ActionEnterProfile(profile: ada.id)))
            await expect("home opens", 15) { seen.route?.target == .home && seen.screen != nil }
            seen.unreadNotifications = 3
            await settle(3)
            shot("09-home-bar")
        }
        let middles = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window.standardWindowButton($0) }.map { button in
            window.frame.height - button.convert(button.bounds, to: nil).midY
        }
        check("window_button_middles", middles.map { Double($0) })
        if middles.contains(where: { abs($0 - 32) > 0.6 }) { fail("The window's buttons are not on the bar's line: \(middles)") }
    }
}
#endif
