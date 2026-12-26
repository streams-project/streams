import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacDoorView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                colors: [Color(red: 0x0F / 255.0, green: 0x1A / 255.0, blue: 0x35 / 255.0), Back],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            .ignoresSafeArea()

            VStack(spacing: 28) {
                Spacer()
                VStack(spacing: 14) {
                    Mark(88)
                    if !seen.brand.isEmpty {
                        Text(seen.brand)
                            .brand(40, 800)
                            .foregroundStyle(.white)
                    }
                    if !seen.server.isEmpty {
                        Text(seen.server)
                            .brand(13, 500)
                            .foregroundStyle(Muted)
                    }
                }

                HStack(spacing: 14) {
                    Button { shell.go(Address.sign_in) } label: {
                        Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                            .brand(15, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 24)
                            .frame(minWidth: 150, minHeight: 46)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()

                    Button { shell.go(Address.help) } label: {
                        Text(macFallbackWord(seen, "door.help", "Get Help"))
                            .brand(15, 600)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 20)
                            .frame(minHeight: 46)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                            .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
                Spacer()
            }
            .padding(48)
        }
    }
}

struct MacSignInView: SwiftUI.View {
    private enum Mode {
        case password
        case code
        case signUp
        case recover
    }

    let shell: Shell
    let seen: Seen

    @State private var mode: Mode = .password
    @State private var email = ""
    @State private var password = ""
    @State private var firstName = ""
    @State private var lastName = ""
    @State private var code = ""
    @State private var newPassword = ""
    @State private var codeSent = false
    @State private var recoverySent = false
    @State private var submitting = false
    @State private var statusMessage: String?
    @State private var errorMessage: String?
    @State private var noticeBaseline = 0

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                colors: [Color(red: 0x0D / 255.0, green: 0x15 / 255.0, blue: 0x2A / 255.0), Back],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()

            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    HStack {
                        Button {
                            if mode == .password {
                                shell.back()
                            } else {
                                switchMode(.password)
                            }
                        } label: {
                            HStack(spacing: 6) {
                                Icon("icon_back", 16, tint: Muted)
                                Text(macFallbackWord(seen, "common.back", "Back"))
                                    .brand(13, 600)
                                    .foregroundStyle(Muted)
                            }
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                        Spacer()
                        Mark(28)
                    }

                    Text(heading)
                        .brand(26, 800)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)

                    VStack(alignment: .leading, spacing: 8) {
                        Text(macFallbackWord(seen, "signin.email", "Email address"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        TextField("", text: $email)
                            .textFieldStyle(.plain)
                            .padding(12)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(macFallbackWord(seen, "signin.email", "Email address"))
                    }

                    switch mode {
                    case .password:
                        passwordFields
                    case .code:
                        codeFields
                    case .signUp:
                        signUpFields
                    case .recover:
                        recoverFields
                    }

                    if let statusMessage, !statusMessage.isEmpty {
                        Text(statusMessage)
                            .brand(13, 500)
                            .foregroundStyle(.white.opacity(0.9))
                    }

                    if let err = activeError, !err.isEmpty {
                        Text(err)
                            .brand(13, 500)
                            .foregroundStyle(Join)
                    }

                    primaryActionButton

                    modeLinks
                }
                .padding(32)
                .frame(maxWidth: 440)
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
                .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.08), lineWidth: 1))
                .shadow(color: .black.opacity(0.45), radius: 24, y: 12)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 32)
            }
        }
        .onAppear {
            noticeBaseline = seen.notices
        }
    }

    private var heading: String {
        switch mode {
        case .password, .code:
            return macFallbackWord(seen, "door.sign_in", "Sign In")
        case .signUp:
            return macFallbackWord(seen, "door.join", "Get Started")
        case .recover:
            return macFallbackWord(seen, "signin.reset_password", "Reset password")
        }
    }

    private var activeError: String? {
        if let errorMessage, !errorMessage.isEmpty { return errorMessage }
        if seen.notices > noticeBaseline, let notice = seen.notice, !notice.isEmpty {
            return notice
        }
        return nil
    }

    private var trimmedEmail: String {
        email.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var passwordFields: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            Text(macFallbackWord(seen, "signin.password", "Password"))
                .brand(12, 600)
                .foregroundStyle(Muted)
            SecureField("", text: $password)
                .textFieldStyle(.plain)
                .padding(12)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
                .accessibilityLabel(macFallbackWord(seen, "signin.password", "Password"))
                .onSubmit(submitPassword)
        }
    }

    private var codeFields: some SwiftUI.View {
        Group {
            if codeSent {
                VStack(alignment: .leading, spacing: 8) {
                    Text(macFallbackWord(seen, "signin.code", "Verification code"))
                        .brand(12, 600)
                        .foregroundStyle(Muted)
                    TextField("", text: $code)
                        .textFieldStyle(.plain)
                        .padding(12)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(macFallbackWord(seen, "signin.code", "Verification code"))
                        .onSubmit(submitCodeVerify)
                }
            }
        }
    }

    private var signUpFields: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 8) {
                Text(macFallbackWord(seen, "profile.name", "Name"))
                    .brand(12, 600)
                    .foregroundStyle(Muted)
                TextField("", text: $firstName)
                    .textFieldStyle(.plain)
                    .padding(12)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                    .foregroundStyle(.white)
                    .accessibilityLabel(macFallbackWord(seen, "profile.name", "Name"))
            }

            VStack(alignment: .leading, spacing: 8) {
                Text(macFallbackWord(seen, "signin.password", "Password"))
                    .brand(12, 600)
                    .foregroundStyle(Muted)
                SecureField("", text: $password)
                    .textFieldStyle(.plain)
                    .padding(12)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                    .foregroundStyle(.white)
                    .accessibilityLabel(macFallbackWord(seen, "signin.password", "Password"))
                    .onSubmit { Task { await submitSignUp() } }
            }
        }
    }

    private var recoverFields: some SwiftUI.View {
        Group {
            if recoverySent {
                VStack(alignment: .leading, spacing: 14) {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(macFallbackWord(seen, "signin.code", "Verification code"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        TextField("", text: $code)
                            .textFieldStyle(.plain)
                            .padding(12)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(macFallbackWord(seen, "signin.code", "Verification code"))
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        Text(macFallbackWord(seen, "signin.new_password", "New password"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        SecureField("", text: $newPassword)
                            .textFieldStyle(.plain)
                            .padding(12)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                            .foregroundStyle(.white)
                            .accessibilityLabel(macFallbackWord(seen, "signin.new_password", "New password"))
                            .onSubmit { Task { await submitRecoveryFinish() } }
                    }
                }
            }
        }
    }

    private var primaryActionButton: some SwiftUI.View {
        let label: String
        let disabled: Bool
        switch mode {
        case .password:
            label = macFallbackWord(seen, "door.sign_in", "Sign In")
            disabled = submitting || trimmedEmail.isEmpty || password.isEmpty
        case .code:
            label = codeSent
                ? macFallbackWord(seen, "door.sign_in", "Sign In")
                : macFallbackWord(seen, "signin.code.send", "Email me a sign-in code")
            disabled = submitting || trimmedEmail.isEmpty || (codeSent && code.trimmingCharacters(in: .whitespaces).isEmpty)
        case .signUp:
            label = macFallbackWord(seen, "door.join", "Get Started")
            disabled = submitting || trimmedEmail.isEmpty || firstName.trimmingCharacters(in: .whitespaces).isEmpty || password.isEmpty
        case .recover:
            label = recoverySent
                ? macFallbackWord(seen, "signin.reset_password", "Reset password")
                : macFallbackWord(seen, "common.next", "Next")
            disabled = submitting || trimmedEmail.isEmpty || (recoverySent && (code.trimmingCharacters(in: .whitespaces).isEmpty || newPassword.isEmpty))
        }

        return Button {
            switch mode {
            case .password:
                submitPassword()
            case .code:
                if codeSent { submitCodeVerify() } else { submitCodeSend() }
            case .signUp:
                Task { await submitSignUp() }
            case .recover:
                if recoverySent {
                    Task { await submitRecoveryFinish() }
                } else {
                    Task { await submitRecoveryStart() }
                }
            }
        } label: {
            Group {
                if submitting {
                    ProgressView().tint(Back).scaleEffect(0.8)
                } else {
                    Text(label)
                        .brand(15, 700)
                        .foregroundStyle(Back)
                }
            }
            .frame(maxWidth: .infinity, minHeight: 46)
            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
        }
        .buttonStyle(.plain)
        .disabled(disabled)
        .saysItsWords()
    }

    private var modeLinks: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 10) {
            Divider().overlay(Color.white.opacity(0.08))
            HStack(spacing: 16) {
                if mode != .code {
                    Button { switchMode(.code) } label: {
                        Text(macFallbackWord(seen, "signin.code.send", "Email me a sign-in code"))
                            .brand(13, 600)
                            .foregroundStyle(Accent)
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
                Spacer(minLength: 8)
                if mode != .signUp {
                    Button { switchMode(.signUp) } label: {
                        Text(macFallbackWord(seen, "door.join", "Get Started"))
                            .brand(13, 600)
                            .foregroundStyle(.white)
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                } else {
                    Button { switchMode(.password) } label: {
                        Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                            .brand(13, 600)
                            .foregroundStyle(.white)
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
            }
            if mode != .recover {
                Button { switchMode(.recover) } label: {
                    Text(macFallbackWord(seen, "signin.forgot", "Forgot password?"))
                        .brand(13, 500)
                        .foregroundStyle(Muted)
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
    }

    private func switchMode(_ next: Mode) {
        mode = next
        errorMessage = nil
        statusMessage = nil
        codeSent = false
        recoverySent = false
        noticeBaseline = seen.notices
    }

    private func submitPassword() {
        guard !trimmedEmail.isEmpty, !password.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        noticeBaseline = seen.notices
        submitting = true
        shell.act(.signIn(ActionSignIn(email: trimmedEmail, password: password)))
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 800_000_000)
            submitting = false
        }
    }

    private func submitCodeSend() {
        guard !trimmedEmail.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        noticeBaseline = seen.notices
        submitting = true
        shell.act(.sendCode(ActionSendCode(email: trimmedEmail)))
        codeSent = true
        submitting = false
    }

    private func submitCodeVerify() {
        let trimmedCode = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedEmail.isEmpty, !trimmedCode.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        noticeBaseline = seen.notices
        submitting = true
        shell.act(.signInCode(ActionSignInCode(email: trimmedEmail, code: trimmedCode)))
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 800_000_000)
            submitting = false
        }
    }

    private func submitSignUp() async {
        let trimmedName = firstName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedEmail.isEmpty, !trimmedName.isEmpty, !password.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        submitting = true
        let body = (try? SignUp.with {
            $0.email = trimmedEmail
            $0.password = password
            $0.firstName = trimmedName
            $0.lastName = lastName.trimmingCharacters(in: .whitespacesAndNewlines)
        }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/signup", body)
        submitting = false
        if (200...299).contains(status) {
            mode = .password
            statusMessage = macFallbackWord(
                seen,
                "signin.join_done",
                "Sign in with the password you chose. If that address already has an account, we have emailed it."
            )
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = macFallbackWord(seen, err.label, "That did not work. If you already joined, sign in instead.")
        } else {
            errorMessage = macFallbackWord(seen, "error.sign_up", "That did not work. If you already joined, sign in instead.")
        }
    }

    private func submitRecoveryStart() async {
        guard !trimmedEmail.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        submitting = true
        let body = (try? RecoveryStart.with { $0.email = trimmedEmail }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/recovery/start", body)
        submitting = false
        if (200...299).contains(status) {
            recoverySent = true
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = macFallbackWord(seen, err.label, "That email address does not look right.")
        } else {
            errorMessage = macFallbackWord(seen, "error.email", "That email address does not look right.")
        }
    }

    private func submitRecoveryFinish() async {
        let trimmedCode = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedEmail.isEmpty, !trimmedCode.isEmpty, !newPassword.isEmpty else { return }
        errorMessage = nil
        statusMessage = nil
        submitting = true
        let body = (try? RecoveryFinish.with {
            $0.email = trimmedEmail
            $0.code = trimmedCode
            $0.newPassword = newPassword
        }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/recovery/finish", body)
        submitting = false
        if (200...299).contains(status) {
            password = newPassword
            newPassword = ""
            code = ""
            recoverySent = false
            mode = .password
            statusMessage = macFallbackWord(seen, "common.done", "Done")
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = macFallbackWord(seen, err.label, "That code is not right, or it has expired.")
        } else {
            errorMessage = macFallbackWord(seen, "error.code", "That code is not right, or it has expired.")
        }
    }
}

struct MacActivateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var code = ""
    @State private var sending = false
    @State private var done = false
    @State private var errorMessage: String?

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                colors: [Color(red: 0x0D / 255.0, green: 0x15 / 255.0, blue: 0x2A / 255.0), Back],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()

            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    Button { shell.back() } label: {
                        HStack(spacing: 6) {
                            Icon("icon_back", 16, tint: Muted)
                            Text(macFallbackWord(seen, "common.back", "Back"))
                                .brand(13, 600)
                                .foregroundStyle(Muted)
                        }
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    Spacer()
                    Mark(28)
                }

                Text(macFallbackWord(seen, "settings.pair_tv", "Sign in on TV"))
                    .brand(24, 800)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                if done {
                    Text(macFallbackWord(seen, "common.done", "Done"))
                        .brand(15, 600)
                        .foregroundStyle(.white)
                    Button { shell.back() } label: {
                        Text(macFallbackWord(seen, "common.back", "Back"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .frame(maxWidth: .infinity, minHeight: 42)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                } else {
                    Text(macFallbackWord(seen, "signin.step2", "Confirm this code on your phone or tablet"))
                        .brand(14, 500)
                        .foregroundStyle(Muted)

                    TextField("", text: $code)
                        .textFieldStyle(.plain)
                        .padding(12)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(macFallbackWord(seen, "signin.code", "Verification code"))
                        .onSubmit { Task { await decide("/v1/auth/device/approve") } }

                    if let errorMessage, !errorMessage.isEmpty {
                        Text(errorMessage)
                            .brand(13, 500)
                            .foregroundStyle(Join)
                    }

                    HStack(spacing: 12) {
                        Button { Task { await decide("/v1/auth/device/approve") } } label: {
                            Group {
                                if sending {
                                    ProgressView().tint(Back).scaleEffect(0.8)
                                } else {
                                    Text(macFallbackWord(seen, "common.done", "Done"))
                                        .brand(14, 700)
                                        .foregroundStyle(Back)
                                }
                            }
                            .frame(maxWidth: .infinity, minHeight: 42)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                        .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                        Button { Task { await decide("/v1/auth/device/deny") } } label: {
                            Text(macFallbackWord(seen, "common.cancel", "Cancel"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                                .frame(maxWidth: .infinity, minHeight: 42)
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                        .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
            .padding(32)
            .frame(maxWidth: 420)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
            .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.08), lineWidth: 1))
        }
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
            errorMessage = macFallbackWord(seen, err.label, "That code is not right, or it has expired.")
        } else {
            errorMessage = macFallbackWord(seen, "error.code", "That code is not right, or it has expired.")
        }
    }
}
