import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Letting a television in: the code it shows is typed here, or came with the address, and is said
/// yes or no to.
struct ActivateView: View {
    let shell: Shell
    let seen: Seen
    @State private var code = ""
    @State private var going: Bool?
    @State private var done = false
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        let typed = code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        StepPage(title: words["settings.pair_tv"] ?? "", backSays: words["common.back"] ?? "", back: { shell.back() }) {
            VStack(spacing: 20) {
                ZStack {
                    RoundedRectangle(cornerRadius: 10).stroke(done ? Accent : .white, lineWidth: 3).frame(width: 132, height: 78)
                    if done { Icon("icon_check", 40) } else { Mark(30) }
                }
                .padding(.bottom, 10)
                .overlay(alignment: .bottom) { Capsule().fill(done ? Accent : .white).frame(width: 46, height: 3) }
                .padding(.top, 36)
                .decoration()

                if done {
                    Text(words["common.done"] ?? "").brand(22, 700).foregroundStyle(.white)
                    LightButton(word: words["common.back"] ?? "") { shell.back() }
                } else {
                    Text(words["signin.step2"] ?? "").brand(16, 400).foregroundStyle(quietInk).multilineTextAlignment(.center)
                    Typed(name: words["signin.code"] ?? "", text: $code, wrong: wrong != nil) { decide(true, typed) }
                        .textInputAutocapitalization(.characters)
                    Wrong(word: wrong)
                    FinishButton(word: words["common.done"] ?? "", working: going == true) { decide(true, typed) }
                        .disabled(typed.isEmpty || going == false)
                    EdgedButton(word: words["common.cancel"] ?? "") { typed.isEmpty ? shell.back() : decide(false, typed) }
                        .disabled(going != nil)
                }
            }
            .frame(maxWidth: 420)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 20)
        }
        .onAppear { if code.isEmpty, let given = seen.route, given.hasCode { code = given.code } }
    }

    private func decide(_ yes: Bool, _ typed: String) {
        guard !typed.isEmpty, going == nil else { return }
        going = yes
        wrong = nil
        Task {
            let body = (try? DeviceDecision.with { $0.userCode = typed }.serializedData()) ?? Data()
            let (status, reply) = await shell.sendStatus("POST", yes ? "/v1/auth/device/approve" : "/v1/auth/device/deny", body)
            going = nil
            guard (200...299).contains(status) else { return wrong = refusal(reply, seen) }
            if yes { withAnimation(.easeOut(duration: 0.25)) { done = true } } else { shell.back() }
        }
    }
}
