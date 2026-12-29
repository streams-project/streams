import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The pages of signing in.
enum MacSignInPage { case password, code, phone, signUp, recover, newPassword }

/// Signing in, making an account and choosing a new password, on one open canvas.
///
/// The page hands the core what was typed and draws where the core says it stands. What to send,
/// what a refusal means and when a code may be asked for again are the core's.
struct MacSignInView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    /// Kept outside, so it is the address typed at the door and stays from page to page.
    @Binding var email: String

    @State private var page: MacSignInPage
    @State private var password = ""
    @State private var name = ""
    @State private var code = ""
    @State private var resendAt = Date.distantPast
    /// The notices said before this page asked for anything are not about it.
    @State private var heard = 0
    @FocusState private var focus: MacEntry?
    /// Where the door opened this page, so Back from there is back to the door.
    private let opened: MacSignInPage

    init(shell: Shell, seen: Seen, email: Binding<String>, opens: MacSignInPage = .password) {
        self.shell = shell
        self.seen = seen
        _email = email
        opened = opens
        _page = State(initialValue: opens)
    }

    var body: some SwiftUI.View {
        GeometryReader { geo in
            ZStack(alignment: .top) {
                Wash()
                let margin = macPageMargin(for: geo.size.width)
                if page == .phone {
                    VStack(spacing: 0) {
                        MacPhoneSignIn(shell: shell, seen: seen, compact: geo.size.height < 700) { open(.password) }
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                        MacDoorFoot(shell: shell, seen: seen, margin: margin)
                    }
                    .padding(.top, macChromeHeight)
                } else {
                    ScrollView {
                        VStack(spacing: 0) {
                            column
                                .frame(width: MacEntrance.column)
                                .padding(.top, MacEntrance.top(geo.size.height))
                                .padding(.bottom, MacEntrance.under)
                            Spacer(minLength: 0)
                            MacDoorFoot(shell: shell, seen: seen, margin: margin)
                        }
                        .frame(maxWidth: .infinity, minHeight: geo.size.height)
                    }
                    // A bar at the side would push the column off the middle of the window.
                    .scrollIndicators(.never)
                    .scrollBounceBehavior(.basedOnSize)
                }
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: (say("common.back"), goBack)) { EmptyView() }
            }
        }
        .onAppear {
            heard = seen.notices
            settleFocus()
        }
        .onChange(of: seen.account) { _, now in follow(now) }
    }

    @ViewBuilder private var column: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            switch page {
            case .password, .phone: passwordPage
            case .code: codePage
            case .signUp: signUpPage
            case .recover: recoverPage
            case .newPassword: newPasswordPage
            }
        }
    }

    // MARK: Pages

    @ViewBuilder private var passwordPage: some SwiftUI.View {
        heading("door.sign_in")
        emailField { focus = .password }.padding(.top, 26)
        passwordField("signin.password", kind: .password, submit: signIn).padding(.top, 14)
        trouble
        MacPill(word: say("door.sign_in"), busy: working(.signIn), waiting: sending, act: signIn).padding(.top, 20)
        or
        MacPill(word: say("signin.use_code"), quiet: true, busy: working(.sendCode), waiting: sending, act: sendCode)
        centred(MacWordButton(word: say("signin.forgot"), weight: 500) { open(.recover) })
        MacWordButton(lead: say("signin.new_here"), word: say("door.join")) { open(.signUp) }.padding(.top, 28)
        MacWordButton(word: say("signin.with_phone"), icon: .phone) { open(.phone) }.padding(.top, 8)
    }

    @ViewBuilder private var codePage: some SwiftUI.View {
        heading("signin.code.enter")
        sentLine
        boxes(submit: signInWithCode).padding(.top, 26)
        trouble
        MacPill(word: say("door.sign_in"), busy: working(.signInCode), waiting: sending, act: signInWithCode)
            .padding(.top, wrong == nil ? 26 : 20)
        or
        MacPill(word: say("signin.use_password"), quiet: true) { open(.password) }
        resend(.sendCode, act: sendCode)
    }

    @ViewBuilder private var signUpPage: some SwiftUI.View {
        heading("signup.title")
        lead("signup.lead")
        emailField { focus = .name }.padding(.top, 26)
        MacEntryField(label: say("profile.name"), text: $name, entry: .name, focus: $focus, kind: .name) {
            focus = .password
        }
        .padding(.top, 14)
        passwordField("signin.password", kind: .newPassword, submit: signUp).padding(.top, 14)
        passwordHint
        trouble
        MacPill(word: say("door.join"), busy: working(.signUp), waiting: sending, act: signUp).padding(.top, 20)
        MacWordButton(lead: say("signin.have_account"), word: say("door.sign_in")) { open(.password) }
            .padding(.top, 28)
    }

    @ViewBuilder private var recoverPage: some SwiftUI.View {
        heading("recover.title")
        lead("recover.lead")
        emailField(submit: startRecovery).padding(.top, 26)
        trouble
        MacPill(word: say("recover.send"), busy: working(.startRecovery), waiting: sending, act: startRecovery)
            .padding(.top, 20)
        or
        MacPill(word: say("recover.back"), quiet: true) { open(.password) }
        Text(say("recover.tv"))
            .line(15, high: 22)
            .foregroundStyle(Muted)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 30)
    }

    @ViewBuilder private var newPasswordPage: some SwiftUI.View {
        heading("recover.new")
        sentLine
        boxes { focus = .password }.padding(.top, 26)
        passwordField("signin.new_password", kind: .newPassword, submit: finishRecovery).padding(.top, 20)
        passwordHint
        trouble
        MacPill(word: say("signin.reset_password"), busy: working(.finishRecovery), waiting: sending, act: finishRecovery)
            .padding(.top, 20)
        resend(.startRecovery, act: startRecovery)
    }

    // MARK: Parts

    private func say(_ key: String) -> String { macFallbackWord(seen, key, "") }

    private func heading(_ key: String) -> some SwiftUI.View {
        MacEntranceHeading(words: say(key))
    }

    private func lead(_ key: String) -> some SwiftUI.View {
        Text(say(key))
            .line(16, high: 24)
            .foregroundStyle(Muted)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 8)
    }

    /// Where the code went, with the address standing out so a slip in it is seen.
    private var sentLine: some SwiftUI.View {
        let line = say("signin.code.sent")
            .fill("n", seen.limits.codeDigits)
            .fill("minutes", seen.limits.codeValidS / 60)
        let halves = line.components(separatedBy: "{email}")
        let address = email.trimmingCharacters(in: .whitespacesAndNewlines)
        return (Text(halves[0]).brand(16).foregroundColor(Muted)
            + Text("\u{2068}\(address)\u{2069}").brand(16, 600).foregroundColor(.white)
            + Text(halves.dropFirst().joined()).brand(16).foregroundColor(Muted))
            .line(16, high: 24)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 8)
    }

    private func emailField(submit: @escaping () -> Void) -> some SwiftUI.View {
        MacEntryField(label: say("signin.email"), text: $email, entry: .email, focus: $focus, kind: .username, submit: submit)
    }

    private func passwordField(_ key: String, kind: NSTextContentType, submit: @escaping () -> Void) -> some SwiftUI.View {
        MacPasswordField(
            label: say(key), show: say("signin.password.show"), hide: say("signin.password.hide"),
            text: $password, focus: $focus, kind: kind, submit: submit
        )
    }

    private func boxes(submit: @escaping () -> Void) -> some SwiftUI.View {
        MacCodeBoxes(label: say("signin.code"), digits: Int(seen.limits.codeDigits), code: $code, focus: $focus, submit: submit)
    }

    private var passwordHint: some SwiftUI.View {
        Text(say("signup.password.hint").fill("n", seen.limits.passwordMin))
            .line(14, high: 20)
            .foregroundStyle(Muted)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 10)
    }

    private var or: some SwiftUI.View {
        Text(say("signin.or"))
            .line(15, high: 20)
            .foregroundStyle(Muted)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
    }

    private func centred(_ content: some SwiftUI.View) -> some SwiftUI.View {
        content.frame(maxWidth: .infinity).padding(.top, 20)
    }

    /// Counts down to when another code may be asked for, then is the button that asks.
    private func resend(_ step: AccountStep, act: @escaping () -> Void) -> some SwiftUI.View {
        TimelineView(.periodic(from: .now, by: 1)) { now in
            let left = Int(resendAt.timeIntervalSince(now.date).rounded(.up))
            if left > 0 {
                centred(
                    Text(say("signin.code.resend_in").fill("time", macClock(Int64(left) * 1000)))
                        .monospacedDigit()
                        .line(16, 500, high: 24)
                        .foregroundStyle(Muted)
                )
            } else {
                centred(MacWordButton(word: say("signin.code.resend"), weight: 500, act: act).disabled(sending))
            }
        }
    }

    /// What the core said about the last thing this page asked for, when it was no.
    private var wrong: String? {
        seen.account?.state == .failed && seen.notices > heard ? seen.macNotice : nil
    }

    @ViewBuilder private var trouble: some SwiftUI.View {
        if let wrong { MacTrouble(words: wrong) }
    }

    // MARK: What the core is asked

    private var sending: Bool { seen.account?.state == .sending }

    private func working(_ step: AccountStep) -> Bool { sending && seen.account?.step == step }

    /// Asks once everything the page needs is there, and otherwise goes to the first empty line.
    private func ask(_ needs: [(MacEntry, String)], _ action: Action) {
        if let empty = needs.first(where: { $0.1.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }) {
            focus = empty.0
            return
        }
        guard !sending else { return }
        heard = seen.notices
        shell.act(action)
    }

    private func signIn() {
        ask([(.email, email), (.password, password)], .signIn(ActionSignIn(email: email, password: password)))
    }

    private func sendCode() {
        ask([(.email, email)], .sendCode(ActionSendCode(email: email)))
    }

    private func signInWithCode() {
        ask([(.code, code)], .signInCode(ActionSignInCode(email: email, code: code)))
    }

    private func signUp() {
        ask([(.email, email), (.name, name), (.password, password)],
            .signUp(ActionSignUp(email: email, password: password, name: name)))
    }

    private func startRecovery() {
        ask([(.email, email)], .startRecovery(ActionStartRecovery(email: email)))
    }

    private func finishRecovery() {
        ask([(.code, code), (.password, password)],
            .finishRecovery(ActionFinishRecovery(email: email, code: code, newPassword: password)))
    }

    /// Moves on when the core says a code is on its way.
    private func follow(_ now: AccountStepView?) {
        guard let now, now.state == .done else { return }
        switch now.step {
        case .sendCode, .startRecovery:
            resendAt = Date().addingTimeInterval(now.hasResendIn ? TimeInterval(now.resendIn) : 0)
            let next: MacSignInPage = now.step == .sendCode ? .code : .newPassword
            if page != next { open(next) }
        default:
            break
        }
    }

    private func goBack() {
        if page == opened || page == .password {
            shell.back()
        } else {
            open(page == .newPassword ? .recover : .password)
        }
    }

    private func open(_ next: MacSignInPage) {
        page = next
        password = ""
        code = ""
        heard = seen.notices
        settleFocus()
    }

    /// The first line of the page that still wants something.
    private func settleFocus() {
        let first: MacEntry? = switch page {
        case .code, .newPassword: .code
        case .phone: nil
        case .recover: .email
        case .password: email.isEmpty ? .email : .password
        case .signUp: email.isEmpty ? .email : .name
        }
        guard let first else { return focus = nil }
        // The line may not be on screen yet, and the line being left lets go of the keyboard as it
        // goes, so this asks until the page has it.
        let asked = page
        Task { @MainActor in
            for _ in 0..<10 where page == asked && focus != first {
                focus = first
                try? await Task.sleep(for: .milliseconds(40))
            }
        }
    }
}

/// What went wrong, beside the lines it is about.
struct MacTrouble: SwiftUI.View {
    let words: String
    /// The room over it, where what it stands under leaves none.
    var over: CGFloat = 14

    var body: some SwiftUI.View {
        HStack(alignment: .top, spacing: 8) {
            MacDrawn(drawing: .alert, size: 18, tint: Join).padding(.top, 2)
            Text(words).line(15, 500, high: 22).foregroundStyle(.white).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.top, over)
    }
}

/// The code a phone approves. The core asks for one when this opens and stops when it is left, by
/// whatever way it is left.
private struct MacPhoneSignIn: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let compact: Bool
    let usePassword: () -> Void

    private func ask() { shell.act(.deviceSignIn(ActionDeviceSignIn(deviceName: "Mac"))) }

    var body: some SwiftUI.View {
        let device = seen.device
        let code = device.flatMap { $0.hasUserCode ? $0.userCode : nil }
        let link = device.flatMap { $0.hasVerificationUriComplete ? $0.verificationUriComplete : nil }
        let stopped = device?.state == .denied || device?.state == .off
        let side: CGFloat = compact ? 232 : 296
        VStack(spacing: 0) {
            Text(macFallbackWord(seen, "signin.with_phone", ""))
                .tracking(44 * MacEntrance.close)
                .line(44, 700, high: 54)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
            HStack(spacing: 64) {
                Group {
                    if let link {
                        QrCode(text: link, air: 24, corner: Corner.card)
                    } else {
                        RoundedRectangle(cornerRadius: Corner.card, style: .continuous)
                            .fill(Color.white.opacity(0.08))
                            .overlay { if !stopped { ProgressView().tint(.white) } }
                    }
                }
                .frame(width: side, height: side)
                .accessibilityHidden(true)

                VStack(alignment: .leading, spacing: 0) {
                    Text(macFallbackWord(seen, "signin.phone.lead", ""))
                        .line(19, high: 28)
                        .foregroundStyle(.white)
                        .fixedSize(horizontal: false, vertical: true)
                    if let code {
                        Text(inHalves(code))
                            .line(52, 700, high: 62)
                            .foregroundStyle(.white)
                            .fixedSize()
                            .environment(\.layoutDirection, .leftToRight)
                            .padding(.top, 26)
                    } else {
                        Text(macFallbackWord(seen, device?.state == .off ? "signin.off" : stopped ? "error.code" : "signin.getting", ""))
                            .line(24, high: 32)
                            .foregroundStyle(.white)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.top, 26)
                    }
                    if stopped {
                        MacWordButton(word: macFallbackWord(seen, "problem.retry", "Try again"), act: ask).padding(.top, 18)
                    } else {
                        Text(macFallbackWord(seen, "signin.phone.mac", ""))
                            .line(16, high: 24)
                            .foregroundStyle(Muted)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.top, 18)
                    }
                }
                .frame(width: 380, alignment: .leading)
            }
            .padding(.top, compact ? 28 : 48)
            MacPill(word: macFallbackWord(seen, "signin.use_password", ""), quiet: true, act: usePassword)
                .frame(width: 280)
                .padding(.top, compact ? 28 : 56)
        }
        .onAppear(perform: ask)
        .onDisappear { shell.act(.deviceSignInStop(ActionDeviceSignInStop())) }
    }
}

/// Answering a device that shows a code: this account may sign it in, or it may not.
struct MacActivateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var code = ""
    @State private var heard = 0
    @FocusState private var focus: MacEntry?

    private func stands(_ step: AccountStep, _ state: AccountStepState) -> Bool {
        seen.account?.step == step && seen.account?.state == state
    }

    var body: some SwiftUI.View {
        let sending = seen.account?.state == .sending
        let done = stands(.approveDevice, .done) || stands(.denyDevice, .done)
        GeometryReader { geo in
            ZStack(alignment: .top) {
                Wash()
                VStack(spacing: 0) {
                    asking(sending: sending, done: done)
                        .frame(width: MacEntrance.column)
                        .padding(.top, MacEntrance.top(geo.size.height))
                    Spacer(minLength: 0)
                    MacDoorFoot(shell: shell, seen: seen, margin: macPageMargin(for: geo.size.width))
                }
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl,
                               back: (macFallbackWord(seen, "common.back", "Back"), { shell.back() })) { EmptyView() }
            }
        }
        .onAppear {
            heard = seen.notices
            focus = .code
            if code.isEmpty, let carried = seen.route.flatMap({ $0.hasCode ? $0.code : nil }) {
                code = inHalves(carried)
            }
        }
    }

    private func asking(sending: Bool, done: Bool) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            MacEntranceHeading(words: macFallbackWord(seen, "settings.pair_tv", "Sign in on TV"))
            if done {
                Text(macFallbackWord(seen, "common.done", "Done"))
                    .line(16, high: 24)
                    .foregroundStyle(Muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
                MacPill(word: macFallbackWord(seen, "nav.home", "Home")) { shell.go(Address.home) }
                    .padding(.top, 20)
            } else {
                Text(macFallbackWord(seen, "signin.step2", "Confirm this code on your phone or tablet"))
                    .line(16, high: 24)
                    .foregroundStyle(Muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
                MacEntryField(
                    label: macFallbackWord(seen, "signin.code", "Verification code"),
                    text: $code, entry: .code, focus: $focus
                ) { answer(.approveDevice(ActionApproveDevice(userCode: code))) }
                    .padding(.top, 26)
                if seen.account?.state == .failed, seen.notices > heard, let trouble = seen.macNotice {
                    MacTrouble(words: trouble)
                }
                MacPill(word: macFallbackWord(seen, "common.done", "Done"),
                        busy: stands(.approveDevice, .sending), waiting: sending) {
                    answer(.approveDevice(ActionApproveDevice(userCode: code)))
                }
                .padding(.top, 20)
                MacPill(word: macFallbackWord(seen, "common.cancel", "Cancel"), quiet: true,
                        busy: stands(.denyDevice, .sending), waiting: sending) {
                    answer(.denyDevice(ActionDenyDevice(userCode: code)))
                }
                .padding(.top, 12)
            }
        }
    }

    private func answer(_ action: Action) {
        heard = seen.notices
        shell.act(action)
    }
}
