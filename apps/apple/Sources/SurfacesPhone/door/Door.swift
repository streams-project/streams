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
            }
        }
        .padding(24)
    }
}

/// Email/password, email code, sign up, and password recovery.
struct SignIn: View {
    private enum Mode { case password, code, signUp, recover }

    let shell: Shell
    let seen: Seen
    @State private var mode: Mode = .password
    @State private var email = ""
    @State private var password = ""
    @State private var firstName = ""
    @State private var code = ""
    @State private var newPassword = ""
    @State private var codeSent = false
    @State private var recoverySent = false
    @State private var sending = false
    @State private var statusMessage: String?
    @State private var errorMessage: String?

    var body: some View {
        let trimmedEmail = email.trimmingCharacters(in: .whitespacesAndNewlines)
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                HStack {
                    Button {
                        if mode == .password {
                            shell.back()
                        } else {
                            switchMode(.password)
                        }
                    } label: {
                        Icon("icon_back", 22, tint: .white)
                            .frame(width: 44, height: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .says(seen.say("common.back"))
                    Spacer()
                }

                Text(heading)
                    .brand(28, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                TextField("", text: $email, prompt: Text(seen.say("signin.email")))
                    .keyboardType(.emailAddress).textContentType(.username)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
                    .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                    .foregroundStyle(.white)
                    .accessibilityLabel(seen.say("signin.email"))

                switch mode {
                case .password:
                    SecureField("", text: $password)
                        .textContentType(.password)
                        .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(seen.say("signin.password"))
                    Button {
                        shell.act(.signIn(ActionSignIn(email: trimmedEmail, password: password)))
                    } label: {
                        Text(seen.say("door.sign_in")).brand(17, 700).frame(maxWidth: .infinity, minHeight: 52)
                    }
                    .background(Color.white, in: Capsule()).foregroundStyle(Back)
                    .disabled(trimmedEmail.isEmpty || password.isEmpty)
                    .saysItsWords()

                case .code:
                    if codeSent {
                        TextField("", text: $code, prompt: Text(seen.say("signin.code")))
                            .textInputAutocapitalization(.never).autocorrectionDisabled()
                            .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(seen.say("signin.code"))
                    }
                    Button {
                        if codeSent {
                            shell.act(.signInCode(ActionSignInCode(email: trimmedEmail, code: code.trimmingCharacters(in: .whitespacesAndNewlines))))
                        } else {
                            shell.act(.sendCode(ActionSendCode(email: trimmedEmail)))
                            codeSent = true
                        }
                    } label: {
                        Text(seen.say(codeSent ? "door.sign_in" : "signin.code.send"))
                            .brand(17, 700)
                            .frame(maxWidth: .infinity, minHeight: 52)
                    }
                    .background(Color.white, in: Capsule()).foregroundStyle(Back)
                    .disabled(trimmedEmail.isEmpty || (codeSent && code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty))
                    .saysItsWords()

                case .signUp:
                    TextField("", text: $firstName, prompt: Text(seen.say("profile.name")))
                        .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(seen.say("profile.name"))
                    SecureField("", text: $password, prompt: Text(seen.say("signin.password")))
                        .textContentType(.newPassword)
                        .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(seen.say("signin.password"))
                    Button { Task { await submitSignUp(trimmedEmail) } } label: {
                        Group {
                            if sending { ProgressView().tint(Back) } else { Text(seen.say("door.join")).brand(17, 700) }
                        }
                        .frame(maxWidth: .infinity, minHeight: 52)
                    }
                    .background(Color.white, in: Capsule()).foregroundStyle(Back)
                    .disabled(sending || trimmedEmail.isEmpty || firstName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || password.isEmpty)
                    .saysItsWords()

                case .recover:
                    if recoverySent {
                        TextField("", text: $code, prompt: Text(seen.say("signin.code")))
                            .textInputAutocapitalization(.never).autocorrectionDisabled()
                            .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(seen.say("signin.code"))
                        SecureField("", text: $newPassword, prompt: Text(seen.say("signin.new_password")))
                            .textContentType(.newPassword)
                            .padding(14).background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(seen.say("signin.new_password"))
                    }
                    Button {
                        Task {
                            if recoverySent {
                                await submitRecoveryFinish(trimmedEmail)
                            } else {
                                await submitRecoveryStart(trimmedEmail)
                            }
                        }
                    } label: {
                        Group {
                            if sending {
                                ProgressView().tint(Back)
                            } else {
                                Text(seen.say(recoverySent ? "signin.reset_password" : "common.next")).brand(17, 700)
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: 52)
                    }
                    .background(Color.white, in: Capsule()).foregroundStyle(Back)
                    .disabled(sending || trimmedEmail.isEmpty || (recoverySent && (code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || newPassword.isEmpty)))
                    .saysItsWords()
                }

                if let statusMessage, !statusMessage.isEmpty {
                    Text(statusMessage).brand(14).foregroundStyle(.white)
                }
                if let errorMessage, !errorMessage.isEmpty {
                    Text(errorMessage).brand(14).foregroundStyle(Join)
                } else if let notice = seen.notice, !notice.isEmpty {
                    Text(notice).brand(14).foregroundStyle(Muted)
                }

                VStack(alignment: .leading, spacing: 10) {
                    if mode != .code {
                        Button { switchMode(.code) } label: {
                            Text(seen.say("signin.code.send")).brand(14, 600).foregroundStyle(Accent)
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                    if mode != .recover {
                        Button { switchMode(.recover) } label: {
                            Text(seen.say("signin.forgot")).brand(14, 600).foregroundStyle(Muted)
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                    if mode != .signUp {
                        Button { switchMode(.signUp) } label: {
                            Text(seen.say("door.join")).brand(14, 600).foregroundStyle(.white)
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    } else {
                        Button { switchMode(.password) } label: {
                            Text(seen.say("door.sign_in")).brand(14, 600).foregroundStyle(.white)
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                }
                .padding(.top, 8)
            }
            .padding(24)
        }
    }

    private var heading: String {
        switch mode {
        case .password, .code: return seen.say("door.sign_in")
        case .signUp: return seen.say("door.join")
        case .recover: return seen.say("signin.reset_password")
        }
    }

    private func switchMode(_ next: Mode) {
        mode = next
        errorMessage = nil
        statusMessage = nil
        codeSent = false
        recoverySent = false
    }

    private func submitSignUp(_ trimmedEmail: String) async {
        sending = true
        errorMessage = nil
        statusMessage = nil
        let body = (try? SignUp.with {
            $0.email = trimmedEmail
            $0.password = password
            $0.firstName = firstName.trimmingCharacters(in: .whitespacesAndNewlines)
            $0.lastName = ""
        }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/signup", body)
        sending = false
        if (200...299).contains(status) {
            mode = .password
            statusMessage = seen.say("signin.join_done")
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = seen.say(err.label)
        } else {
            errorMessage = seen.say("error.sign_up")
        }
    }

    private func submitRecoveryStart(_ trimmedEmail: String) async {
        sending = true
        errorMessage = nil
        statusMessage = nil
        let body = (try? RecoveryStart.with { $0.email = trimmedEmail }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/recovery/start", body)
        sending = false
        if (200...299).contains(status) {
            recoverySent = true
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = seen.say(err.label)
        } else {
            errorMessage = seen.say("error.email")
        }
    }

    private func submitRecoveryFinish(_ trimmedEmail: String) async {
        sending = true
        errorMessage = nil
        statusMessage = nil
        let body = (try? RecoveryFinish.with {
            $0.email = trimmedEmail
            $0.code = code.trimmingCharacters(in: .whitespacesAndNewlines)
            $0.newPassword = newPassword
        }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/recovery/finish", body)
        sending = false
        if (200...299).contains(status) {
            password = newPassword
            newPassword = ""
            code = ""
            recoverySent = false
            mode = .password
            statusMessage = seen.say("common.done")
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = seen.say(err.label)
        } else {
            errorMessage = seen.say("error.code")
        }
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
