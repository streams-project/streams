import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Signing in: with an address and a password here, or by confirming a code on a phone.
///
/// The television leads with the phone and a picture for its camera. A phone's camera cannot see
/// this window, which is only in the viewer's eyes, so the picture is left out: the code stands
/// beside the address to open, and typing comes first because a keyboard is at hand.
struct SignIn: SwiftUI.View {
    enum Way { case here, phone }

    let shell: Shell
    let seen: Seen
    @State private var way = Way.here
    @State private var email = ""
    @State private var password = ""

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            ZStack(alignment: .top) {
                Wash().ignoresSafeArea().decoration()
                ScrollView {
                    VStack(spacing: 24) {
                        HStack(spacing: 16) {
                            RoundButton(icon: "icon_back", says: seen.say("common.back"), act: shell.back)
                            BrandLine(name: seen.brand, page: page)
                            Spacer(minLength: 0)
                        }
                        Text(seen.say("signin.choose")).brand(page.of(56), 700).foregroundStyle(Ink)
                            .multilineTextAlignment(.center)
                            .accessibilityAddTraits(.isHeader)
                        ways(page)
                        Group {
                            if way == .here { form(page) } else { PhoneCode(seen: seen, page: page) }
                        }
                        .frame(maxWidth: 560)
                        .padding(.top, 8)
                    }
                    .padding(.horizontal, page.edge)
                    .padding(.vertical, 24)
                }
                .scrollIndicators(.hidden)
            }
        }
        .onChange(of: way, initial: true) { _, now in
            shell.act(now == .phone ? .deviceSignIn(ActionDeviceSignIn(deviceName: deviceName)) : .deviceSignInStop(ActionDeviceSignInStop()))
        }
        .onDisappear { shell.act(.deviceSignInStop(ActionDeviceSignInStop())) }
    }

    private var deviceName: String {
        #if canImport(UIKit)
        UIDevice.current.model
        #else
        ""
        #endif
    }

    private func ways(_ page: Page) -> some SwiftUI.View {
        HStack(spacing: 4) {
            ForEach([(Way.here, "signin.password"), (Way.phone, "signin.phone")], id: \.1) { each, key in
                PickLine(word: seen.say(key), chosen: each == way, chosenWord: seen.say("say.chosen"), page: page) { way = each }.fixedSize()
            }
        }
        .padding(6)
        .background(Quiet, in: Capsule())
    }

    private func form(_ page: Page) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            Field(text: $email, word: seen.say("signin.email"), page: page)
                #if canImport(UIKit)
                .textContentType(.username).keyboardType(.emailAddress).textInputAutocapitalization(.never)
                #endif
            Field(text: $password, word: seen.say("signin.password"), hidden: true, page: page, done: enter)
                #if canImport(UIKit)
                .textContentType(.password)
                #endif
            if let notice = seen.notice, !notice.isEmpty {
                Text(notice).brand(page.of(28), 600).foregroundStyle(Ink).fixedSize(horizontal: false, vertical: true)
            }
            HStack(alignment: .center, spacing: 20) {
                Pill(word: seen.say("door.sign_in"), first: true, page: page, act: enter)
                    .disabled(email.isEmpty || password.isEmpty)
                Text(seen.say("recover.on_phone")).brand(page.of(26)).foregroundStyle(Muted).fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 6)
        }
    }

    private func enter() {
        let who = email.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !who.isEmpty, !password.isEmpty else { return }
        shell.act(.signIn(ActionSignIn(email: who, password: password)))
        password = ""
    }
}

/// The code to confirm on a phone and where to confirm it.
struct PhoneCode: SwiftUI.View {
    let seen: Seen
    let page: Page

    var body: some SwiftUI.View {
        let device = seen.device
        let waiting = device?.state == .waiting && device?.userCode.isEmpty == false
        VStack(spacing: 16) {
            if waiting, let device {
                Text(seen.say("signin.step2")).brand(page.of(32)).foregroundStyle(Ink)
                Text(device.verificationUri).brand(page.of(36), 700).foregroundStyle(Ink).textSelection(.enabled)
                Text(inHalves(device.userCode)).brand(page.of(112), 800).tracking(4).foregroundStyle(Ink)
                    .lineLimit(1).minimumScaleFactor(0.6)
                Text(seen.say("signin.phone.tv_here")).brand(page.of(28)).foregroundStyle(Muted)
            } else {
                Text(seen.say(device?.state == .off ? "signin.off" : device?.state == .denied ? "error.device_decided" : "signin.getting"))
                    .brand(page.of(36), 700).foregroundStyle(Ink)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, minHeight: 220)
    }
}

/// Lets a television in: the code it shows is typed here, or came with the address.
struct Activate: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var code = ""
    @State private var sending = false
    @State private var done = false
    @State private var refused: String?

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            VStack(alignment: .leading, spacing: 24) {
                PageHead(title: seen.say("settings.pair_tv"), backWord: seen.say("common.back"), page: page, back: shell.back)
                VStack(alignment: .leading, spacing: 14) {
                    if done {
                        Text(seen.say("common.done")).brand(page.of(36), 700).foregroundStyle(Ink)
                    } else {
                        Field(text: $code, word: seen.say("signin.code"), page: page) { decide("approve") }
                            #if canImport(UIKit)
                            .textInputAutocapitalization(.characters)
                            #endif
                        if let refused { Text(refused).brand(page.of(28), 600).foregroundStyle(Ink) }
                        HStack(spacing: 16) {
                            Pill(word: seen.say("door.sign_in"), first: true, page: page) { decide("approve") }
                            Pill(word: seen.say("common.cancel"), page: page) { decide("deny") }
                        }
                        .disabled(sending || trimmed.isEmpty)
                    }
                }
                .frame(maxWidth: 560, alignment: .leading)
                .padding(.horizontal, page.edge)
                Spacer(minLength: 0)
            }
        }
        .onAppear {
            if code.isEmpty, let route = seen.route, route.hasCode { code = route.code }
        }
    }

    private var trimmed: String { code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased() }

    private func decide(_ how: String) {
        guard !sending, !trimmed.isEmpty else { return }
        sending = true
        refused = nil
        Task {
            let body = (try? DeviceDecision.with { $0.userCode = trimmed }.serializedData()) ?? Data()
            let (status, reply) = await shell.sendStatus("POST", "/v1/auth/device/" + how, body)
            sending = false
            if (200...299).contains(status) { done = true } else {
                let said = (try? ErrorBody(serializedBytes: reply)).map { seen.say($0.label) } ?? ""
                refused = said.isEmpty ? seen.say("error.code") : said
            }
        }
    }
}
