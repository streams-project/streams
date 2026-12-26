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
                            .frame(minWidth: 160, minHeight: 46)
                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()

                    if !seen.accountsRequired {
                        Button { shell.go(Address.home) } label: {
                            Text(macFallbackWord(seen, "nav.home", "Browse Home"))
                                .brand(15, 700)
                                .foregroundStyle(.white)
                                .frame(minWidth: 160, minHeight: 46)
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                                .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                }
                Spacer()
            }
            .padding(48)
        }
    }
}

struct MacSignInView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var email = ""
    @State private var password = ""
    @State private var submitting = false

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
                            Text(macFallbackWord(seen, "player.back", "Back"))
                                .brand(13, 600)
                                .foregroundStyle(Muted)
                        }
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    Spacer()
                    Mark(28)
                }

                Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                    .brand(28, 800)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                VStack(alignment: .leading, spacing: 8) {
                    Text(macFallbackWord(seen, "signin.email", "Email"))
                        .brand(12, 600)
                        .foregroundStyle(Muted)
                    TextField("", text: $email)
                        .textFieldStyle(.plain)
                        .padding(12)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                        .foregroundStyle(.white)
                        .accessibilityLabel(macFallbackWord(seen, "signin.email", "Email"))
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
                        .onSubmit(submit)
                }

                if let notice = seen.notice, !notice.isEmpty {
                    Text(notice)
                        .brand(13, 500)
                        .foregroundStyle(Join)
                }

                Button(action: submit) {
                    Group {
                        if submitting {
                            ProgressView().tint(Back).scaleEffect(0.8)
                        } else {
                            Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                                .brand(15, 700)
                                .foregroundStyle(Back)
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: 46)
                    .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .disabled(submitting || email.trimmingCharacters(in: .whitespaces).isEmpty || password.isEmpty)
                .saysItsWords()
            }
            .padding(32)
            .frame(maxWidth: 420)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
            .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.08), lineWidth: 1))
            .shadow(color: .black.opacity(0.45), radius: 24, y: 12)
        }
    }

    private func submit() {
        guard !email.trimmingCharacters(in: .whitespaces).isEmpty, !password.isEmpty else { return }
        submitting = true
        shell.act(.signIn(ActionSignIn(email: email.trimmingCharacters(in: .whitespaces), password: password)))
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 800_000_000)
            submitting = false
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
