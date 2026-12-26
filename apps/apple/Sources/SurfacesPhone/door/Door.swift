import Contract
import Ports
import SwiftUI

/// The landing for a phone that is not signed in: the brand and the ways in. P1 builds the full
/// page with today's trending titles.
struct Door: View {
    let shell: Shell
    let seen: Seen

    var body: some View {
        VStack(spacing: 24) {
            Spacer()
            // The brand's mark is the whole of this page's picture and it is decoration (`Mark`
            // marks itself): unmarked it was read out as "mark", the name of its own asset file.
            Mark(120)
            Spacer()
            VStack(spacing: 12) {
                Button { shell.go(Address.sign_in) } label: {
                    Text(seen.say("door.sign_in")).brand(17, 700).frame(maxWidth: .infinity, minHeight: 52)
                }
                .background(Color.white, in: Capsule()).foregroundStyle(Back)
                .saysItsWords()
                if !seen.accountsRequired {
                    Button { shell.go(Address.home) } label: {
                        Text(seen.say("nav.home")).brand(17, 700).frame(maxWidth: .infinity, minHeight: 52)
                    }
                    .background(Color.white.opacity(0.16), in: Capsule()).foregroundStyle(.white)
                    .saysItsWords()
                }
            }
        }
        .padding(24)
    }
}

/// Email and password. P1 adds the email code, sign up and recovery.
struct SignIn: View {
    let shell: Shell
    let seen: Seen
    @State private var email = ""
    @State private var password = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(seen.say("door.sign_in")).brand(28, 700)
                .accessibilityAddTraits(.isHeader)
            // Two fields, one of them with a placeholder drawn in English from the code and the
            // other with nothing drawn at all. The placeholder is visible text and is left alone;
            // the words a person hears come from `strings/`, which has a key for each.
            TextField("", text: $email, prompt: Text(seen.say("signin.email")))
                .keyboardType(.emailAddress).textContentType(.username)
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .accessibilityLabel(seen.say("signin.email"))
            SecureField("", text: $password)
                .textContentType(.password)
                .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .accessibilityLabel(seen.say("signin.password"))
            Button { shell.act(.signIn(ActionSignIn(email: email, password: password))) } label: {
                Text(seen.say("door.sign_in")).brand(17, 700).frame(maxWidth: .infinity, minHeight: 52)
            }
            .background(Color.white, in: Capsule()).foregroundStyle(Back)
            .saysItsWords()
            if let notice = seen.notice { Text(notice).brand(14).foregroundStyle(Muted) }
        }
        .padding(24)
    }
}

/// Approve or deny a television's device sign-in code.
struct ActivateView: View {
    let shell: Shell
    let seen: Seen
    @State private var code = ""
    @State private var sending = false
    @State private var done = false
    @State private var errorMessage: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Button { shell.back() } label: {
                    Icon("icon_back", 22, tint: .white)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .says(seen.say("common.back"))
                Spacer()
            }

            Text(seen.say("settings.pair_tv"))
                .brand(24, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            if done {
                Text(seen.say("common.done"))
                    .brand(16, 600)
                    .foregroundStyle(.white)
                Button { shell.back() } label: {
                    Text(seen.say("common.back"))
                        .brand(16, 700)
                        .frame(maxWidth: .infinity, minHeight: 48)
                }
                .background(Color.white, in: Capsule())
                .foregroundStyle(Back)
                .saysItsWords()
            } else {
                Text(seen.say("signin.step2"))
                    .brand(14, 500)
                    .foregroundStyle(Muted)

                TextField("", text: $code, prompt: Text(seen.say("signin.code")))
                    .textInputAutocapitalization(.characters)
                    .autocorrectionDisabled()
                    .padding(14)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                    .foregroundStyle(.white)
                    .accessibilityLabel(seen.say("signin.code"))

                if let errorMessage, !errorMessage.isEmpty {
                    Text(errorMessage)
                        .brand(13, 500)
                        .foregroundStyle(Join)
                }

                Button { Task { await decide("/v1/auth/device/approve") } } label: {
                    Group {
                        if sending {
                            ProgressView().tint(Back)
                        } else {
                            Text(seen.say("common.done")).brand(17, 700)
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: 50)
                }
                .background(Color.white, in: Capsule())
                .foregroundStyle(Back)
                .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .saysItsWords()

                Button { Task { await decide("/v1/auth/device/deny") } } label: {
                    Text(seen.say("common.cancel"))
                        .brand(16, 600)
                        .frame(maxWidth: .infinity, minHeight: 48)
                }
                .background(Raised, in: Capsule())
                .foregroundStyle(.white)
                .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .saysItsWords()
            }

            Spacer()
        }
        .padding(24)
        .onAppear {
            if code.isEmpty, let initial = seen.route.flatMap({ $0.hasCode ? $0.code : nil }) {
                code = initial
            }
        }
    }

    private func decide(_ path: String) async {
        let trimmed = code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        guard !trimmed.isEmpty else { return }
        sending = true
        errorMessage = nil
        let body = (try? DeviceDecision.with { $0.userCode = trimmed }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", path, body)
        sending = false
        if (200...299).contains(status) {
            done = true
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = seen.say(err.label)
        } else {
            errorMessage = seen.say("error.code")
        }
    }
}
