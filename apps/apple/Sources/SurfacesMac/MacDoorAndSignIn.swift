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
