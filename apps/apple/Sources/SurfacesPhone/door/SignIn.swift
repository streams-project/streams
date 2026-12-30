import Contract
import Ports
import SwiftProtobuf
import SurfacesShared
import SwiftUI

/// Signing in with a password or a code sent by mail, joining, and choosing a new password. No
/// reference was captured for it; its lines are the settings' own, in one column.
struct SignIn: View {
    enum Way { case password, code, join, recover }

    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @State private var way: Way = .password
    @State private var email = ""
    @State private var password = ""
    @State private var name = ""
    @State private var code = ""
    @State private var fresh = ""
    /// The mail with the new password's code has been asked for.
    @State private var recovering = false
    /// The mail with the code to sign in by has gone out.
    @State private var mailed = false
    @State private var working = false
    @State private var good: String?
    @State private var wrong: String?
    /// How many notices had been said when the core was last asked. Only a later one is its answer.
    @State private var before: Int?
    /// When another code may be asked for.
    @State private var again: Date?

    var body: some View {
        let words = seen.words
        let step = seen.account
        // The core signs people in and says how far it has got. Joining and a new password are
        // asked for from here.
        let busy = working || step?.state == .sending
        let sent = way == .code && mailed

        VStack(spacing: 0) {
            ZStack {
                HStack {
                    Button(action: back) { Icon("icon_back", 24).frame(width: 48, height: 48) }
                        .buttonStyle(Pressed())
                        .says(words["common.back"] ?? "")
                    Spacer()
                    Button { shell.go(Address.help) } label: {
                        Text(words["door.help"] ?? "").brand(15, 700).foregroundStyle(.white).padding(.horizontal, 12).frame(minHeight: 44)
                    }
                    .buttonStyle(Pressed())
                    .saysItsWords()
                }
                .padding(.horizontal, 4)
                Mark(32)
            }
            .frame(height: topBarHeight)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 16) {
                    Text(heading(words))
                        .brand(30, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)
                        .padding(.top, 28)
                    if let lead = lead(words, sent) { Text(lead).brand(16, 400).foregroundStyle(quietInk).lineSpacing(3) }
                    if let good, !good.isEmpty {
                        Text(good)
                            .brand(15, 500)
                            .foregroundStyle(.white)
                            .padding(14)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Raised, in: RoundedRectangle(cornerRadius: Corner.card))
                    }

                    if way == .join { Typed(name: words["profile.name"] ?? "", text: $name, kind: .name) }
                    if !sent && !recovering {
                        Typed(name: words["signin.email"] ?? "", text: $email, kind: .username, keys: .emailAddress, wrong: wrong != nil && way != .join)
                    }
                    if sent || recovering {
                        Typed(name: words["signin.code"] ?? "", text: $code, kind: .oneTimeCode, keys: .numberPad, wrong: wrong != nil)
                    }
                    if way == .password || way == .join { secret(words["signin.password"], $password, new: way == .join) }
                    if recovering { secret(words["signin.new_password"], $fresh, new: true) }
                    if way == .join || recovering, seen.limits.passwordMin > 0 {
                        Text((words["signup.password.hint"] ?? "").fill("n", number(seen.limits.passwordMin))).brand(13, 400).foregroundStyle(quietInk)
                    }
                    Wrong(word: wrong)

                    main(words, sent, busy)
                    others(words, sent, busy)
                }
                .frame(maxWidth: 420)
                .frame(maxWidth: .infinity)
                .padding(.horizontal, 20)
                .padding(.bottom, 32)
                .animation(.easeOut(duration: 0.2), value: way)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .background(Back.ignoresSafeArea())
        .onAppear {
            if place?.joining == true { way = .join }
            place?.joining = false
        }
        .onChange(of: seen.notices) { _, now in
            guard let before, now > before else { return }
            // The notice comes in the viewer's words, or as the key to them.
            let said = seen.notice ?? ""
            wrong = said.isEmpty ? seen.words["error.try_again"] : seen.words[said] ?? said
            self.before = nil
        }
        .onChange(of: step) { _, now in
            guard now?.step == .sendCode, now?.state == .done else { return }
            mailed = true
            again = Date().addingTimeInterval(Double(now?.resendIn ?? 0))
        }
    }

    private func heading(_ words: [String: String]) -> String {
        switch way {
        case .password, .code: words["door.sign_in"] ?? ""
        case .join: words["signup.title"] ?? ""
        case .recover: words["recover.title"] ?? ""
        }
    }

    private func lead(_ words: [String: String], _ sent: Bool) -> String? {
        switch way {
        case .password: return nil
        case .join: return (words["signup.lead"] ?? "").fill("brand", seen.brand)
        case .recover where !recovering: return words["recover.lead"]
        case .code where !sent: return nil
        case .code, .recover:
            let minutes = max(1, Int(seen.account?.expiresIn ?? 0) > 0 ? Int(seen.account?.expiresIn ?? 0) / 60 : Int(seen.limits.codeValidS) / 60)
            return (words["signin.code.sent"] ?? "")
                .fill("n", number(seen.limits.codeDigits)).fill("email", address).fill("minutes", number(minutes))
        }
    }

    private func secret(_ name: String?, _ text: Binding<String>, new: Bool) -> some View {
        Secret(name: name ?? "", show: seen.words["signin.password.show"] ?? "", hide: seen.words["signin.password.hide"] ?? "", text: text, new: new, wrong: wrong != nil, submit: send)
    }

    @ViewBuilder
    private func main(_ words: [String: String], _ sent: Bool, _ busy: Bool) -> some View {
        let word: String? = switch way {
        case .password: words["door.sign_in"]
        case .code: words[sent ? "door.sign_in" : "signin.code.send"]
        case .join: words["door.join"]
        case .recover: words[recovering ? "signin.reset_password" : "recover.send"]
        }
        FinishButton(word: word ?? "", working: busy, go: send)
            .disabled(!ready(sent))
            .padding(.top, 4)
    }

    /// The other ways, under the main one.
    @ViewBuilder
    private func others(_ words: [String: String], _ sent: Bool, _ busy: Bool) -> some View {
        VStack(spacing: 8) {
            switch way {
            case .password:
                Text(words["signin.or"] ?? "").brand(14, 500).foregroundStyle(quietInk).padding(.vertical, 4)
                wideWay(words["signin.use_code"]) { turn(.code) }
                word(words["signin.forgot"]) { turn(.recover) }
                HStack(spacing: 6) {
                    Text((words["signin.new_here"] ?? "").fill("brand", seen.brand)).brand(15, 400).foregroundStyle(quietInk)
                    word(words["door.join"]) { turn(.join) }
                }
            case .code:
                if sent { resend(words) }
                Text(words["signin.or"] ?? "").brand(14, 500).foregroundStyle(quietInk).padding(.vertical, 4)
                wideWay(words["signin.use_password"]) { turn(.password) }
            case .join:
                HStack(spacing: 6) {
                    Text(words["signin.have_account"] ?? "").brand(15, 400).foregroundStyle(quietInk)
                    word(words["door.sign_in"]) { turn(.password) }
                }
            case .recover:
                word(words["recover.back"]) { turn(.password) }
            }
        }
        .frame(maxWidth: .infinity)
        .disabled(busy)
    }

    /// Asking for another code, once the server will send one.
    private func resend(_ words: [String: String]) -> some View {
        TimelineView(.periodic(from: .now, by: 1)) { now in
            let left = Int((again ?? .distantPast).timeIntervalSince(now.date).rounded(.up))
            if left > 0 {
                Text((words["signin.code.resend_in"] ?? "").fill("time", phoneClock(Int64(left) * 1000)))
                    .brand(15, 500).foregroundStyle(quietInk).frame(minHeight: 44)
            } else {
                word(words["signin.code.resend"]) { ask(.sendCode(ActionSendCode(email: address))) }
            }
        }
    }

    private func wideWay(_ word: String?, _ go: @escaping () -> Void) -> some View {
        Button(action: go) {
            Text(word ?? "")
                .brand(16, 700)
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity, minHeight: 48)
                .background(Color.white.opacity(0.14), in: RoundedRectangle(cornerRadius: min(Corner.button, 24)))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }

    private func word(_ word: String?, _ go: @escaping () -> Void) -> some View {
        Button(action: go) {
            Text(word ?? "").brand(15, 700).foregroundStyle(.white).frame(minHeight: 44)
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }

    private var address: String { email.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var digits: String { code.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func ready(_ sent: Bool) -> Bool {
        guard address.contains("@") else { return false }
        return switch way {
        case .password: !password.isEmpty
        case .code: !sent || !digits.isEmpty
        case .join: !password.isEmpty && !name.trimmingCharacters(in: .whitespaces).isEmpty
        case .recover: !recovering || (!digits.isEmpty && !fresh.isEmpty)
        }
    }

    private func turn(_ to: Way) {
        way = to
        wrong = nil
        good = nil
        code = ""
        fresh = ""
        password = ""
        before = nil
        recovering = false
        mailed = false
    }

    private func back() {
        if way == .password { shell.back() } else { turn(.password) }
    }

    private func ask(_ action: Action) {
        wrong = nil
        good = nil
        before = seen.notices
        shell.act(action)
    }

    private func send() {
        guard !working else { return }
        switch way {
        case .password: ask(.signIn(ActionSignIn(email: address, password: password)))
        case .code:
            if mailed {
                ask(.signInCode(ActionSignInCode(email: address, code: digits)))
            } else {
                ask(.sendCode(ActionSendCode(email: address)))
            }
        case .join:
            guard longEnough(password) else { return }
            post("/v1/auth/signup", SignUp.with {
                $0.email = address
                $0.password = password
                $0.firstName = name.trimmingCharacters(in: .whitespacesAndNewlines)
                $0.lastName = ""
            }) {
                turn(.password)
                good = seen.words["signin.join_done"]
            }
        case .recover:
            if recovering {
                guard longEnough(fresh) else { return }
                post("/v1/auth/recovery/finish", RecoveryFinish.with { $0.email = address; $0.code = digits; $0.newPassword = fresh }) {
                    let chosen = fresh
                    turn(.password)
                    password = chosen
                }
            } else {
                post("/v1/auth/recovery/start", RecoveryStart.with { $0.email = address }) { recovering = true }
            }
        }
    }

    private func longEnough(_ typed: String) -> Bool {
        if typed.count >= Int(seen.limits.passwordMin) { return true }
        wrong = seen.words["error.password"]
        return false
    }

    private func post(_ path: String, _ message: some SwiftProtobuf.Message, done: @escaping () -> Void) {
        working = true
        wrong = nil
        Task {
            let (status, reply) = await shell.sendStatus("POST", path, (try? message.serializedData()) ?? Data())
            working = false
            if (200...299).contains(status) { done() } else { wrong = refusal(reply, seen) }
        }
    }
}

/// A line for a password, with a way to see what was typed.
private struct Secret: View {
    let name: String
    let show: String
    let hide: String
    @Binding var text: String
    let new: Bool
    let wrong: Bool
    let submit: () -> Void
    @State private var open = false

    var body: some View {
        Typed(name: name, text: $text, hidden: !open, kind: new ? .newPassword : .password, wrong: wrong, submit: submit)
            .overlay(alignment: .trailing) {
                Button { open.toggle() } label: {
                    Eye(open: open).frame(width: 24, height: 24).frame(width: 52, height: 52)
                }
                .buttonStyle(Pressed())
                .says(open ? hide : show)
            }
    }
}

/// An eye, crossed out while what is typed is hidden.
private struct Eye: View {
    let open: Bool

    var body: some View {
        Canvas { context, room in
            let s = room.width / 24
            var lid = Path()
            lid.move(to: CGPoint(x: 2 * s, y: 12 * s))
            lid.addQuadCurve(to: CGPoint(x: 22 * s, y: 12 * s), control: CGPoint(x: 12 * s, y: 0.5 * s))
            lid.addQuadCurve(to: CGPoint(x: 2 * s, y: 12 * s), control: CGPoint(x: 12 * s, y: 23.5 * s))
            let line = StrokeStyle(lineWidth: 1.8 * s, lineCap: .round, lineJoin: .round)
            context.stroke(lid, with: .color(.white), style: line)
            context.stroke(Path(ellipseIn: CGRect(x: 8.8 * s, y: 8.8 * s, width: 6.4 * s, height: 6.4 * s)), with: .color(.white), style: line)
            if !open {
                var cross = Path()
                cross.move(to: CGPoint(x: 4 * s, y: 20.5 * s))
                cross.addLine(to: CGPoint(x: 20 * s, y: 3.5 * s))
                context.stroke(cross, with: .color(.white), style: line)
            }
        }
        .decoration()
    }
}
