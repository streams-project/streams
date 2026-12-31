import Contract
import Ports
import SwiftProtobuf
import SwiftUI

private enum LockStep { case password, first, second }

private func json<T: SwiftProtobuf.Message>(_ value: T) -> Data {
    (try? value.serializedData()) ?? Data()
}

/// A password check first, then choosing and confirming a PIN, or clearing the one there is.
struct EditLock: View {
    let shell: Shell
    let seen: Seen
    let person: Profile
    let pinDigits: Int
    let finish: (Profile?) -> Void
    @State private var keys = KeyboardState("")
    @State private var step = LockStep.password
    /// Why the last thing asked for did not happen, as a key of `strings/`.
    @State private var refused: String?
    @State private var mismatch = false
    @State private var firstPin = ""
    @State private var busy = false
    @State private var digits: [Int] = []
    @State private var at = 0

    private func savePin(_ pin: String?) {
        if busy { return }
        busy = true
        Task {
            let (status, _) = await shell.sendStatus("PUT", "/v1/profiles/\(person.id)/pin", json(PinSet.with { if let pin { $0.pin = pin } }))
            guard (200...299).contains(status) else {
                refused = pinRefusal(status, wrong: "error.try_again")
                busy = false
                return
            }
            let hasPin = pin != nil
            let read = await shell.read("/v1/profiles")
                .flatMap { try? ProfileList(serializedBytes: $0).profiles }
            let updated = read ?? seen.profiles.map { profile in
                var changed = profile
                if profile.id == person.id { changed.hasPin_p = hasPin }
                return changed
            }
            shell.keepAll(updated)
            var fallback = person
            fallback.hasPin_p = hasPin
            finish(updated.first { $0.id == person.id } ?? fallback)
        }
    }

    private func confirmPassword(_ password: String) {
        if busy { return }
        busy = true
        Task {
            let (status, _) = await shell.sendStatus("POST", "/v1/auth/confirm", json(Confirm.with { $0.password = password }))
            // The password is done with, whatever the answer was.
            keys.text = ""
            busy = false
            if !(200...299).contains(status) {
                refused = pinRefusal(status, wrong: "error.sign_in")
            } else if person.hasPin_p {
                savePin(nil)
            } else {
                refused = nil
                begin(.first)
            }
        }
    }

    private func begin(_ next: LockStep) {
        step = next
        digits = Array(repeating: 0, count: max(1, pinDigits))
        at = 0
    }

    var body: some View {
        switch step {
        case .password:
            let cancel = seen.say("common.cancel")
            let next = seen.say("common.next")
            ZStack(alignment: .topLeading) {
                PageHead(
                    title: seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"),
                    help: seen.say("profile.lock.password.help")
                )
                Keyboard(state: keys, cancel: cancel, done: next, words: seen.words)
                    .offset(x: subEdge.ref, y: 302.ref)
                ProfileCard(pictures: shell.pictures, person: person, server: seen.server, name: {
                    // The password as it is typed, drawn and heard as bullets: the characters are
                    // not read out, and the count still tells a person their presses are landing.
                    HStack(spacing: 3.ref) {
                        CardName(name: String(repeating: "•", count: keys.text.count))
                        Rectangle().fill(.white).frame(width: 3.ref, height: 44.ref)
                    }
                }, under: refused.map { seen.say($0) })
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            // The keyboard says which of its keys the remote is on; it is the part that knows.
            .remote(says: sayBoth(refused.map { seen.say($0) }, keys.hereIs(cancel, next, seen.words))) { word in
                keys.press(word, cancel, next) { chosen in
                    guard let chosen else {
                        keys.text = ""
                        return finish(nil)
                    }
                    if chosen.isEmpty {
                        refused = "error.sign_in"
                    } else {
                        keys.text = ""
                        confirmPassword(chosen)
                    }
                }
            }
        case .first, .second:
            let count = max(1, pinDigits)
            let said = mismatch ? "profile.lock.mismatch" : refused
            let shown = digits.count == count ? digits : Array(repeating: 0, count: count)
            ZStack(alignment: .topLeading) {
                PageHead(
                    title: seen.say("profile.lock"),
                    help: seen.say(step == .first ? "profile.lock.pin.help" : "profile.lock.confirm.help")
                )
                VStack(spacing: 0) {
                    // The face is decoration: the name under it says whose profile this is.
                    Face(shell.pictures, person, faceLarge, seen.server)
                    Spacer().frame(height: 24.ref)
                    Text(person.name).brand(56, 800).foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)
                    Spacer().frame(height: 40.ref)
                    PinBoxes(digits: shown, at: at)
                    if let said {
                        Spacer().frame(height: 28.ref)
                        Text(seen.say(said)).brand(30).foregroundStyle(Muted)
                    }
                }
                .padding(.top, 240.ref)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            // What the remote is on: one of the digit boxes. The page says what it is asking for as
            // well, because a row of figures does not explain itself, and a mismatch is said over
            // the top of it - a viewer whose two PINs did not match hears why they are back at the
            // first box instead of being returned to it in silence.
            .remote(
                says: said.map { seen.say($0) }
                    ?? sayBoth(seen.say("say.pin"), shown[safe: at].map { number($0) })
            ) { word in
                if digits.count != count { digits = Array(repeating: 0, count: count) }
                switch word {
                case .left: if at > 0 { at -= 1 }
                case .right: if at < count - 1 { at += 1 }
                case .up: digits[at] = (digits[at] + 1) % 10; mismatch = false; refused = nil
                case .down: digits[at] = (digits[at] + 9) % 10; mismatch = false; refused = nil
                case .ok:
                    let entered = digits.map(String.init).joined()
                    if step == .first {
                        firstPin = entered
                        mismatch = false
                        refused = nil
                        begin(.second)
                    } else if entered != firstPin {
                        firstPin = ""
                        mismatch = true
                        begin(.first)
                    } else {
                        savePin(entered)
                    }
                case .back: finish(nil)
                }
                return true
            }
        }
    }
}
