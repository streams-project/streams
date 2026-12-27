import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The way in for someone who is not signed in: today's titles behind one headline and one button.
///
/// Every way on is here once. Signing in is at the top, joining is the button, help is the quiet
/// line under it.
struct MacDoorView: SwiftUI.View {
    @Environment(\.macWindowButtons) private var windowButtons
    let shell: Shell
    let seen: Seen
    /// Opens the sign-in page: true to join, false to sign in.
    let enter: (_ joining: Bool) -> Void

    @State private var hoveredCta: String?
    /// Pictures that have really arrived, in the order the titles came. A picture that never comes
    /// has no cell, so the wall has no empty frames in it.
    @State private var wall: [SwiftUI.Image] = []
    @Environment(\.displayScale) private var scale

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)
            let leadingPad: CGFloat = seen.rtl ? margin : max(margin, windowButtons)
            let trailingPad: CGFloat = seen.rtl ? max(margin, windowButtons) : margin
            let compact = geo.size.width < 920

            ZStack {
                MacDoorBackdrop(wall: wall, size: geo.size)

                VStack(spacing: 0) {
                    HStack(spacing: 10) {
                        Mark(28)
                        if !seen.brand.isEmpty {
                            Text(seen.brand)
                                .brand(20, 800)
                                .foregroundStyle(.white)
                        }
                        Spacer()
                        Button { enter(false) } label: {
                            Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                                .brand(14, 700)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 20)
                                .frame(height: 36)
                                .background(
                                    Color.white.opacity(hoveredCta == "top_signin" ? 0.26 : 0.16),
                                    in: MacRounded(Corner.button)
                                )
                                .overlay(
                                    MacRounded(Corner.button)
                                        .stroke(Color.white.opacity(0.30), lineWidth: 1)
                                )
                        }
                        .buttonStyle(.plain)
                        .onHover { hoveredCta = $0 ? "top_signin" : (hoveredCta == "top_signin" ? nil : hoveredCta) }
                        .saysItsWords()
                        .accessibilityIdentifier("door.sign_in")
                    }
                    .padding(.leading, leadingPad)
                    .padding(.trailing, trailingPad)
                    .frame(height: macChromeHeight)

                    Spacer()

                    VStack(spacing: compact ? 26 : 34) {
                        Text(macFallbackWord(seen, "door.watch", "Join to Watch"))
                            .brand(compact ? 52 : 76, 800)
                            .tracking(compact ? -1.2 : -2.2)
                            .foregroundStyle(.white)
                            .multilineTextAlignment(.center)
                            .lineLimit(2)
                            .minimumScaleFactor(0.6)
                            .shadow(color: .black.opacity(0.55), radius: 22, y: 4)
                            .accessibilityAddTraits(.isHeader)

                        VStack(spacing: 16) {
                            Button { enter(true) } label: {
                                Text(macFallbackWord(seen, "door.join", "Get Started"))
                                    .brand(18, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 44)
                                    .frame(minWidth: 220, minHeight: 56)
                                    .background(
                                        Accent,
                                        in: MacRounded(Corner.button)
                                    )
                                    .brightness(hoveredCta == "primary" ? 0.08 : 0)
                                    .shadow(color: Accent.opacity(hoveredCta == "primary" ? 0.55 : 0.35), radius: 22, y: 6)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.defaultAction)
                            .onHover { hoveredCta = $0 ? "primary" : (hoveredCta == "primary" ? nil : hoveredCta) }
                            .saysItsWords()
                            .accessibilityIdentifier("door.join")

                            Button { shell.go(Address.help) } label: {
                                Text(macFallbackWord(seen, "door.help", "Get Help"))
                                    .brand(14, 500)
                                    .underline(hoveredCta == "help")
                                    .foregroundStyle(.white.opacity(hoveredCta == "help" ? 1.0 : 0.78))
                                    .padding(.horizontal, 12)
                                    .frame(height: 32)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .onHover { hoveredCta = $0 ? "help" : (hoveredCta == "help" ? nil : hoveredCta) }
                            .saysItsWords()
                            .accessibilityIdentifier("door.help")
                        }
                    }
                    .padding(.horizontal, margin)

                    Spacer()
                    Spacer().frame(height: 44)
                }
            }
        }
        .task { await hangWall() }
    }

    /// Today's titles, which the server offers a visitor when its owner has set a visitor tier. With
    /// none, or with no pictures, the backdrop stands on its own.
    private func hangWall() async {
        guard wall.isEmpty,
              let raw = await shell.read("/v1/public/trending"),
              let titles = try? PublicTitles(serializedBytes: raw).titles else { return }
        let wants = macDoorPictures(titles).map { wanted($0, MacDoorBackdrop.cell, scale) }
        // Started together, then taken in order.
        for want in wants { shell.pictures.warm(want) {} }
        var arrived: [SwiftUI.Image] = []
        for want in wants {
            guard !Task.isCancelled else { return }
            let answer = await shell.pictures.picture(want)
            if let picture = drawn(answer) { arrived.append(picture) }
        }
        // All at once, so the wall never fills in one square at a time.
        guard arrived.count >= MacDoorBackdrop.fewest else { return }
        withAnimation(.easeOut(duration: 0.5)) { wall = arrived }
    }
}

/// The wide pictures of these titles, one from each title before a second from any, each once.
func macDoorPictures(_ titles: [TitleDetail], limit: Int = 24) -> [String] {
    let each = titles.map { title in
        title.images.filter { $0.role == .backdrop || $0.role == .still }.map(\.url)
    }
    var met = Set<String>()
    var found: [String] = []
    for turn in 0..<(each.map(\.count).max() ?? 0) {
        for urls in each where turn < urls.count && !urls[turn].isEmpty && met.insert(urls[turn]).inserted {
            found.append(urls[turn])
        }
    }
    return Array(found.prefix(limit))
}

/// What stands behind the door: a leaning wall of pictures under a light that keeps the middle dark
/// enough to read on, or, with no pictures, that light alone. It never draws a frame with nothing in it.
struct MacDoorBackdrop: SwiftUI.View {
    /// One picture's box, in points.
    static let cell = CGSize(width: 304, height: 171)
    /// Fewer than this repeat too plainly to be a wall.
    static let fewest = 5
    private static let gap: CGFloat = 14

    let wall: [SwiftUI.Image]
    let size: CGSize

    var body: some SwiftUI.View {
        ZStack {
            Back
            if wall.isEmpty {
                stageLight
            } else {
                pictures
                    .transition(.opacity)
                shade
            }
        }
        .frame(width: size.width, height: size.height)
        .clipped()
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }

    private var pictures: some SwiftUI.View {
        // Leaning by 8 degrees uncovers the corners, so the wall is hung past every edge.
        let columns = Int((size.width * 1.3 / (Self.cell.width + Self.gap)).rounded(.up)) + 1
        let rows = Int((size.height * 1.6 / (Self.cell.height + Self.gap)).rounded(.up)) + 1
        return HStack(spacing: Self.gap) {
            ForEach(0..<columns, id: \.self) { column in
                VStack(spacing: Self.gap) {
                    ForEach(0..<rows, id: \.self) { row in
                        wall[(column * rows + row) % wall.count]
                            .resizable()
                            .scaledToFill()
                            .frame(width: Self.cell.width, height: Self.cell.height)
                            .clipShape(RoundedRectangle(cornerRadius: Corner.card, style: .continuous))
                    }
                }
                .offset(y: column.isMultiple(of: 2) ? -Self.cell.height / 4 : Self.cell.height / 4)
            }
        }
        .rotationEffect(.degrees(-8))
        .frame(width: size.width, height: size.height)
    }

    private var shade: some SwiftUI.View {
        ZStack {
            Color.black.opacity(0.24)
            LinearGradient(
                stops: [
                    .init(color: Back.opacity(0.88), location: 0.0),
                    .init(color: Back.opacity(0.10), location: 0.30),
                    .init(color: Back.opacity(0.10), location: 0.62),
                    .init(color: Back.opacity(0.94), location: 1.0),
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            EllipticalGradient(
                stops: [
                    .init(color: Color.black.opacity(0.74), location: 0.0),
                    .init(color: Color.black.opacity(0.50), location: 0.45),
                    .init(color: Color.clear, location: 1.0),
                ],
                center: .center,
                startRadiusFraction: 0,
                endRadiusFraction: 0.52
            )
        }
    }

    /// A dark hall with the screen's light low in it, in the brand's own two colours.
    private var stageLight: some SwiftUI.View {
        ZStack {
            LinearGradient(
                stops: [
                    .init(color: Back, location: 0.0),
                    .init(color: Plate, location: 0.55),
                    .init(color: Back, location: 1.0),
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            EllipticalGradient(
                stops: [
                    .init(color: Accent.opacity(0.46), location: 0.0),
                    .init(color: Accent.opacity(0.16), location: 0.45),
                    .init(color: Color.clear, location: 1.0),
                ],
                center: UnitPoint(x: 0.5, y: 1.06),
                startRadiusFraction: 0,
                endRadiusFraction: 0.78
            )
            EllipticalGradient(
                colors: [Join.opacity(0.20), Color.clear],
                center: UnitPoint(x: 0.14, y: 1.02),
                startRadiusFraction: 0,
                endRadiusFraction: 0.42
            )
            EllipticalGradient(
                colors: [Accent.opacity(0.20), Color.clear],
                center: UnitPoint(x: 0.88, y: -0.04),
                startRadiusFraction: 0,
                endRadiusFraction: 0.46
            )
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

    @State private var mode: Mode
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
    /// Where the door opened this page, so Back from there is back to the door.
    private let opened: Mode

    init(shell: Shell, seen: Seen, joining: Bool = false) {
        self.shell = shell
        self.seen = seen
        opened = joining ? .signUp : .password
        _mode = State(initialValue: joining ? .signUp : .password)
    }

    var body: some SwiftUI.View {
        ZStack {
            LinearGradient(
                colors: [Color(red: 0x0C / 255.0, green: 0x13 / 255.0, blue: 0x26 / 255.0), Back],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()

            RadialGradient(
                colors: [Accent.opacity(0.16), Color.clear],
                center: UnitPoint(x: 0.5, y: 0.15),
                startRadius: 10,
                endRadius: 520
            )
            .ignoresSafeArea()

            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    HStack {
                        Button {
                            if mode == .password || mode == opened {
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
                        .keyboardShortcut(.escape, modifiers: [])
                        .saysItsWords()
                        Spacer()
                        Mark(26)
                    }

                    Text(heading)
                        .brand(28, 800)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)

                    VStack(alignment: .leading, spacing: 7) {
                        Text(macFallbackWord(seen, "signin.email", "Email address"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        TextField("", text: $email)
                            .textFieldStyle(.plain)
                            .padding(.horizontal, 14)
                            .frame(height: 44)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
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
                            .foregroundStyle(.white.opacity(0.92))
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
                .background(Plate.opacity(0.94), in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: Corner.panel, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
                .shadow(color: .black.opacity(0.55), radius: 28, y: 14)
                .frame(maxWidth: .infinity)
                .padding(.top, 76)
                .padding(.bottom, 40)
            }
            .scrollContentBackground(.hidden)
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
        VStack(alignment: .leading, spacing: 7) {
            Text(macFallbackWord(seen, "signin.password", "Password"))
                .brand(12, 600)
                .foregroundStyle(Muted)
            SecureField("", text: $password)
                .textFieldStyle(.plain)
                .padding(.horizontal, 14)
                .frame(height: 44)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
                .foregroundStyle(.white)
                .accessibilityLabel(macFallbackWord(seen, "signin.password", "Password"))
                .onSubmit(submitPassword)
        }
    }

    private var codeFields: some SwiftUI.View {
        Group {
            if codeSent {
                VStack(alignment: .leading, spacing: 7) {
                    Text(macFallbackWord(seen, "signin.code", "Verification code"))
                        .brand(12, 600)
                        .foregroundStyle(Muted)
                    TextField("", text: $code)
                        .textFieldStyle(.plain)
                        .padding(.horizontal, 14)
                        .frame(height: 44)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
                        .foregroundStyle(.white)
                        .accessibilityLabel(macFallbackWord(seen, "signin.code", "Verification code"))
                        .onSubmit(submitCodeVerify)
                }
            }
        }
    }

    private var signUpFields: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 7) {
                Text(macFallbackWord(seen, "profile.name", "Name"))
                    .brand(12, 600)
                    .foregroundStyle(Muted)
                TextField("", text: $firstName)
                    .textFieldStyle(.plain)
                    .padding(.horizontal, 14)
                    .frame(height: 44)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
                    .foregroundStyle(.white)
                    .accessibilityLabel(macFallbackWord(seen, "profile.name", "Name"))
            }

            VStack(alignment: .leading, spacing: 7) {
                Text(macFallbackWord(seen, "signin.password", "Password"))
                    .brand(12, 600)
                    .foregroundStyle(Muted)
                SecureField("", text: $password)
                    .textFieldStyle(.plain)
                    .padding(.horizontal, 14)
                    .frame(height: 44)
                    .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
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
                    VStack(alignment: .leading, spacing: 7) {
                        Text(macFallbackWord(seen, "signin.code", "Verification code"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        TextField("", text: $code)
                            .textFieldStyle(.plain)
                            .padding(.horizontal, 14)
                            .frame(height: 44)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
                            .foregroundStyle(.white)
                            .accessibilityLabel(macFallbackWord(seen, "signin.code", "Verification code"))
                    }
                    VStack(alignment: .leading, spacing: 7) {
                        Text(macFallbackWord(seen, "signin.new_password", "New password"))
                            .brand(12, 600)
                            .foregroundStyle(Muted)
                        SecureField("", text: $newPassword)
                            .textFieldStyle(.plain)
                            .padding(.horizontal, 14)
                            .frame(height: 44)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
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
                    ProgressView().tint(.white).scaleEffect(0.8)
                } else {
                    Text(label)
                        .brand(15, 700)
                        .foregroundStyle(.white)
                }
            }
            .frame(maxWidth: .infinity, minHeight: 46)
            .background(
                disabled ? Accent.opacity(0.38) : Accent,
                in: MacRounded(Corner.button)
            )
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
                colors: [Color(red: 0x0C / 255.0, green: 0x13 / 255.0, blue: 0x26 / 255.0), Back],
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
                    Mark(26)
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
                            .background(Color.white, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                } else {
                    Text(macFallbackWord(seen, "signin.step2", "Confirm this code on your phone or tablet"))
                        .brand(14, 500)
                        .foregroundStyle(Muted)

                    TextField("", text: $code)
                        .textFieldStyle(.plain)
                        .padding(.horizontal, 14)
                        .frame(height: 44)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous))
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
                            .background(Color.white, in: MacRounded(Corner.button))
                        }
                        .buttonStyle(.plain)
                        .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                        Button { Task { await decide("/v1/auth/device/deny") } } label: {
                            Text(macFallbackWord(seen, "common.cancel", "Cancel"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                                .frame(maxWidth: .infinity, minHeight: 42)
                                .background(Raised, in: MacRounded(Corner.button))
                        }
                        .buttonStyle(.plain)
                        .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
            .padding(32)
            .frame(maxWidth: 420)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Corner.panel, style: .continuous).stroke(Color.white.opacity(0.10), lineWidth: 1))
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
