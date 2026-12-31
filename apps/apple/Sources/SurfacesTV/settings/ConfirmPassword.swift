import Contract
import Ports
import SwiftUI

/// Whether an answer was only that the password has to be given first.
func wantsPassword(_ status: Int, _ body: Data) -> Bool {
    status == 403 && (try? ErrorBody(serializedBytes: body))?.code == .stepUpRequired
}

/// The account's password, asked before another device is signed out: a television paired by a code
/// has not yet shown who is holding it. Drawn as the password step of a profile's lock is.
struct ConfirmPassword: View {
    let shell: Shell
    let seen: Seen
    /// True once the server took the password, false when the viewer left.
    let done: (Bool) -> Void
    @State private var keys = KeyboardState("")
    /// Why the password was not taken, as a key of `strings/`.
    @State private var refused: String?
    @State private var busy = false

    private func confirm(_ password: String) {
        if busy { return }
        busy = true
        Task {
            let body = (try? Confirm.with { $0.password = password }.serializedData()) ?? Data()
            let (status, _) = await shell.sendStatus("POST", "/v1/auth/confirm", body)
            busy = false
            if (200...299).contains(status) {
                done(true)
            } else {
                refused = pinRefusal(status, wrong: "error.sign_in")
            }
        }
    }

    var body: some View {
        let cancel = seen.say("common.cancel")
        let next = seen.say("common.next")
        let person = seen.profiles.first { $0.id == seen.active } ?? Profile()
        ZStack(alignment: .topLeading) {
            Back
            PageHead(title: seen.say("settings.devices"), help: seen.say("settings.confirm_identity"))
            Keyboard(state: keys, cancel: cancel, done: next, words: seen.words)
                .offset(x: subEdge.ref, y: 302.ref)
            ProfileCard(pictures: shell.pictures, person: person, server: seen.server, name: {
                HStack(spacing: 3.ref) {
                    CardName(name: String(repeating: "•", count: keys.text.count))
                    Rectangle().fill(.white).frame(width: 3.ref, height: 44.ref)
                }
            }, under: refused.map { seen.say($0) })
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(says: sayBoth(refused.map { seen.say($0) }, keys.hereIs(cancel, next, seen.words))) { word in
            keys.press(word, cancel, next) { chosen in
                guard let chosen else { return done(false) }
                // The password is done with once it is sent, whatever the answer is.
                keys.text = ""
                if chosen.isEmpty {
                    refused = "error.sign_in"
                } else {
                    confirm(chosen)
                }
            }
        }
    }
}
