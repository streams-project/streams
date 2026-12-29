import Contract
import Ports
import SwiftUI
import UIKit

private enum Way { case phone, remote }
private enum Ask { case email, password }

/// Where the two steps of the phone way stand, and the line they start on.
private let firstStep: CGFloat = 326
private let secondStep: CGFloat = 1057
private let stepsTop: CGFloat = 448
/// The code to scan, as big as reading it across a room asks for.
private let codeHigh: CGFloat = 400
private let codeTop: CGFloat = 568

private struct Pills: View {
    let seen: Seen
    let way: Way
    let on: Bool

    var body: some View {
        HStack(spacing: 0) {
            ForEach([(Way.phone, "signin.phone"), (Way.remote, "signin.remote")], id: \.1) { each, key in
                let here = each == way
                Text(seen.say(key))
                    .brand(30, 600)
                    .foregroundStyle(here && on ? Back : .white)
                    .frame(width: 270.ref, height: 64.ref)
                    .background(here && on ? Color.white : here ? Color.white.opacity(0.3) : .clear, in: Capsule())
                    // Each pill draws its own word. Three plates mean two things here: white is
                    // where the remote is, dim is the way already chosen, and once the remote has
                    // moved down into the keyboard only the dim one is left.
                    .saysItsWords(on: here && on)
                    .accessibilityValue(here && !on ? seen.say("say.chosen") : "")
            }
        }
        .padding(6.ref)
        .background(Color.white.opacity(0.12), in: Capsule())
        .frame(maxWidth: .infinity)
        .padding(.top, 250.ref)
    }
}

private struct Step: View {
    let index: Int
    let left: CGFloat

    var body: some View {
        Text(number(index))
            .brand(26, 700)
            .foregroundStyle(.white)
            .frame(width: 52.ref, height: 52.ref)
            .background(Color.white.opacity(0.16), in: Circle())
            // A numeral in a circle beside the words of the step it counts. Decoration: the order is
            // the order a reader meets the two steps in, so a bare "1" and "2" add a stop each and
            // say nothing the reading order has not already said.
            .decoration()
            .offset(x: (left - 76).ref, y: stepsTop.ref)
    }
}

func pairingCode(_ device: DeviceSignInView?) -> String? {
    guard let device, device.state == .waiting, !device.userCode.isEmpty else { return nil }
    return device.userCode
}

/// The code a phone approves. The core keeps it alive, so this only draws it.
private struct UsePhone: View {
    let seen: Seen

    var body: some View {
        let device = seen.device
        let code = pairingCode(device)
        let pendingWord = switch device?.state {
        case .off: "signin.off"
        case .denied: "error.device_decided"
        default: "signin.getting"
        }
        ZStack(alignment: .topLeading) {
            Step(index: 1, left: firstStep)
            Text(seen.say("signin.step1"))
                .brand(32).lines(32, 42).foregroundStyle(.white)
                .frame(width: 580.ref, alignment: .leading)
                .offset(x: firstStep.ref, y: (stepsTop + 5).ref)
            if code != nil, let link = device?.verificationUriComplete, !link.isEmpty {
                // Drawn for a camera, and a reader cannot read it. Decoration: the code beside it
                // is what a person listening needs, and it is said.
                QrCode(text: link, air: 38.ref, corner: Round.field.ref).frame(width: codeHigh.ref, height: codeHigh.ref)
                    .decoration()
                    .offset(x: firstStep.ref, y: codeTop.ref)
            }
            Step(index: 2, left: secondStep)
            Text(seen.say("signin.step2"))
                .brand(32).lines(32, 42).foregroundStyle(.white)
                .frame(width: 700.ref, alignment: .leading)
                .offset(x: secondStep.ref, y: (stepsTop + 5).ref)
            VStack(alignment: .leading, spacing: 28.ref) {
                Text(code.map(inHalves) ?? seen.say(pendingWord))
                    .brand(code != nil ? 112 : 36, 800)
                    .tracking(code != nil ? 6 : 0)
                    .foregroundStyle(.white)
                    .lineLimit(code != nil ? 1 : 2)
                    .minimumScaleFactor(0.7)
                if code != nil {
                    Text(seen.say("signin.phone.tv")).brand(28).foregroundStyle(Muted)
                }
            }
            .frame(width: 780.ref, height: codeHigh.ref, alignment: .leading)
            .offset(x: secondStep.ref, y: codeTop.ref)
        }
    }
}

/// What has been typed, under the keyboard that types it.
///
/// The box shows its own name while it is empty and the text once there is some, so read as it
/// stands it says one or the other and never both: a person who has typed four letters of an email
/// address can no longer find out that it is the email address. So the name is the label and the
/// text is the value, which is also the order a reader says them in.
///
/// A password is drawn as bullets and is heard as bullets. That is deliberate: the characters are
/// not read out, which is what every platform does with a password field, and the count still tells
/// the person their presses are landing.
private struct Field: View {
    let label: String
    let value: String
    let hidden: Bool

    var body: some View {
        let shape = shapeOf(Round.field)
        let shown = hidden ? String(repeating: "•", count: value.count) : value
        Text(value.isEmpty ? label : shown)
            .brand(32)
            .foregroundStyle(value.isEmpty ? Muted : .white)
            .lineLimit(1)
            .padding(.horizontal, 26.ref)
            .frame(width: 800.ref, height: 88.ref, alignment: .leading)
            .background(Back.opacity(0.62), in: shape)
            .overlay(shape.stroke(Color.white, lineWidth: 3.ref))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label)
            .accessibilityValue(shown)
            .offset(x: 960.ref, y: 448.ref)
    }
}

/// Choose how to sign in: a phone and a code, or the remote and a keyboard.
public struct SignIn: View {
    let shell: Shell
    let seen: Seen
    @State private var way = Way.phone
    @State private var onPills = true
    @State private var ask = Ask.email
    @State private var email = ""
    @State private var keys = KeyboardState("")

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let back = seen.say("common.back")
        let next = seen.say("common.next")

        func finish(_ text: String?) {
            if text == nil && ask == .password {
                ask = .email
                keys.text = email
            } else if text == nil {
                onPills = true
            } else if ask == .email {
                email = text!.trimmingCharacters(in: .whitespaces)
                ask = .password
                keys.text = ""
            } else {
                shell.act(.signIn(ActionSignIn(email: email, password: text!)))
                keys.text = ""
            }
        }

        func press(_ word: Word) -> Bool {
            if !onPills {
                if !keys.press(word, back, next, finish) { onPills = true }
                return true
            }
            switch word {
            // Left past Use Phone, and Back, return to the page the viewer came from.
            case .left: if way == .phone { shell.back() } else { way = .phone }
            case .right: way = .remote
            case .down, .ok: if way == .remote { onPills = false }
            case .back: shell.back()
            case .up: break
            }
            return true
        }

        // What the remote is on: one of the two ways to sign in, or a key of the keyboard once it
        // has gone down into it. The keyboard works out its own answer, because it is the part that
        // knows which of its sixty keys the remote is on.
        let hereIs = onPills
            ? seen.say(way == .phone ? "signin.phone" : "signin.remote")
            : keys.hereIs(back, next, seen.words)

        return ZStack(alignment: .topLeading) {
            Wash()
            BrandLockup(high: 48).offset(x: pageEdge.ref, y: 64.ref)
            Text(seen.say("signin.choose"))
                .brand(56, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)
                .frame(maxWidth: .infinity)
                .padding(.top, 150.ref)
            Pills(seen: seen, way: way, on: onPills)
            if way == .phone {
                UsePhone(seen: seen)
            } else {
                Keyboard(state: keys, cancel: back, done: next, words: seen.words)
                    .offset(x: 160.ref, y: 418.ref)
                Field(label: seen.say(ask == .email ? "signin.email" : "signin.password"), value: keys.text, hidden: ask == .password)
                VStack(alignment: .leading, spacing: 20.ref) {
                    if let notice = seen.notice { Text(notice).brand(28).foregroundStyle(.white) }
                    // A new password is not something to type with a remote.
                    Text(seen.say("recover.on_phone")).brand(28).foregroundStyle(Muted)
                }
                .frame(width: 800.ref, alignment: .leading)
                .offset(x: 960.ref, y: 564.ref)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(says: hereIs) { press($0) }
        // A code is asked for by the page that shows it, and dropped when that page goes.
        .onChange(of: way, initial: true) { _, now in
            if now == .phone {
                shell.act(.deviceSignIn(ActionDeviceSignIn(deviceName: UIDevice.current.model)))
            } else {
                shell.act(.deviceSignInStop(ActionDeviceSignInStop()))
            }
        }
        .onDisappear { shell.act(.deviceSignInStop(ActionDeviceSignInStop())) }
    }
}
