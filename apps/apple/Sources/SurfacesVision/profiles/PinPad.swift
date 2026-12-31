import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftUI

func pinRefusal(_ status: Int) -> String {
    switch status {
    case 0: "error.no_server"
    case 403: "error.pin_wrong"
    case 429: "error.rate_limited"
    default: "error.try_again"
    }
}

/// The digits of a PIN and the keys that fill them.
///
/// The television turns each digit with its arrows. Keys to look at are quicker here, and the
/// digits are drawn as dots: a window can be mirrored to a screen others see.
struct PinPad: SwiftUI.View {
    let count: Int
    let words: [String: String]
    let page: Page
    let full: (String) -> Void
    @Binding var typed: String

    var body: some SwiftUI.View {
        VStack(spacing: 18) {
            HStack(spacing: 12) {
                ForEach(0..<count, id: \.self) { at in
                    ZStack {
                        shapeOf(Round.field).fill(Raised)
                            .overlay {
                                let next = at == typed.count
                                shapeOf(Round.field).strokeBorder(next ? Ink : Muted, lineWidth: next ? 2 : 1)
                            }
                        if at < typed.count { Circle().fill(Ink).frame(width: 14, height: 14) }
                    }
                    .frame(width: 56, height: 56)
                }
            }
            .accessibilityElement()
            .accessibilityLabel(words["say.pin"] ?? "")
            .accessibilityValue(number(typed.count))
            VStack(spacing: 8) {
                ForEach([[1, 2, 3], [4, 5, 6], [7, 8, 9]], id: \.self) { row in
                    HStack(spacing: 8) { ForEach(row, id: \.self) { key($0) } }
                }
                HStack(spacing: 8) {
                    Color.clear.frame(width: 72, height: Reach.target)
                    key(0)
                    RoundButton(icon: "icon_erase", says: words["say.delete"] ?? "", quiet: false) { if !typed.isEmpty { typed.removeLast() } }
                        .frame(width: 72)
                }
            }
            // A keypad reads one way in every language.
            .environment(\.layoutDirection, .leftToRight)
        }
    }

    private func key(_ digit: Int) -> some SwiftUI.View {
        Button {
            guard typed.count < count else { return }
            typed.append(String(digit))
            if typed.count == count { full(typed) }
        } label: {
            Text(number(digit)).brand(24, 700).foregroundStyle(Ink)
                .frame(width: 72, height: Reach.target)
                .background(Quiet, in: shapeOf(Round.field))
        }
        .buttonStyle(.plain)
        .reachable(says: number(digit), corner: Round.field)
    }
}

/// The page that asks for a profile's PIN. The PIN goes to the server and is never kept.
struct PinPage: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let person: Profile
    let count: Int
    let page: Page
    let unlocked: (String) -> Void
    let leave: () -> Void
    @State private var typed = ""
    @State private var refused: String?
    @State private var busy = false

    var body: some SwiftUI.View {
        let short = page.height < 680
        let face: CGFloat = short ? 92 : 124
        ZStack(alignment: .topLeading) {
            ScrollView {
                VStack(spacing: short ? 12 : 18) {
                    Spacer(minLength: short ? 8 : 36)
                    ProfileAvatar(pictures: shell.pictures, profile: person, server: seen.server, size: face, cornerRadius: Round.face(face))
                    Text(person.name).brand(page.of(46), 700).foregroundStyle(Ink).accessibilityAddTraits(.isHeader)
                    Text(refused ?? seen.say("profile.pin.enter")).brand(page.of(28)).foregroundStyle(refused == nil ? Muted : Ink)
                        .multilineTextAlignment(.center)
                    PinPad(count: count, words: seen.words, page: page, full: check, typed: $typed)
                        .disabled(busy)
                    Spacer(minLength: short ? 8 : 36)
                }
                .padding(.horizontal, page.edge)
                .frame(minHeight: page.height)
                .frame(maxWidth: .infinity)
            }
            .scrollIndicators(.hidden)
            RoundButton(icon: "icon_back", says: seen.say("common.back"), act: leave)
                .padding(.leading, page.edge)
                .padding(.top, 24)
        }
    }

    private func check(_ pin: String) {
        guard !busy else { return }
        busy = true
        Task {
            let body = (try? ProfileEnter.with { $0.pin = pin }.serializedData()) ?? Data()
            let (status, _) = await shell.sendStatus("POST", "/v1/profiles/\(person.id)/enter", body)
            busy = false
            typed = ""
            if (200...299).contains(status) { unlocked(pin) } else { refused = seen.say(pinRefusal(status)) }
        }
    }
}
