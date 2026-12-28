import AppKit
import SurfacesShared
import SwiftUI

/// The parts the pages of signing in are made of. They stand on the page itself, with no box
/// around them.
enum MacEntrance {
    static let column: CGFloat = 440
    static let fieldHeight: CGFloat = 64
    static let pillHeight: CGFloat = 56
}

enum MacEntry: Hashable { case email, name, password, code }

/// The line round a field: thin and quiet, and solid white while the field is in use.
private struct MacEntryFrame: ViewModifier {
    let on: Bool

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Corner.field, style: .continuous)
        content
            .background(Back.opacity(0.62), in: shape)
            .overlay(shape.strokeBorder(Color.white.opacity(on ? 1 : 0.34), lineWidth: on ? 2 : 1))
    }
}

/// One line to type in. Its name stands in it and moves up out of the way of what is typed.
struct MacEntryField: View {
    let label: String
    @Binding var text: String
    let entry: MacEntry
    @FocusState.Binding var focus: MacEntry?
    var kind: NSTextContentType?
    let submit: () -> Void

    var body: some View {
        MacEntryLine(label: label, filled: !text.isEmpty, on: focus == entry) {
            TextField("", text: $text)
                .textFieldStyle(.plain)
                .multilineTextAlignment(.leading)
                .font(BrandFont.of(17))
                .foregroundStyle(.white)
                .tint(.white)
                .textContentType(kind)
                .autocorrectionDisabled()
                .focused($focus, equals: entry)
                .onSubmit(submit)
                .accessibilityLabel(label)
        }
        .onTapGesture { focus = entry }
    }
}

/// A password, hidden until the eye beside it is pressed.
struct MacPasswordField: View {
    let label: String
    let show: String
    let hide: String
    @Binding var text: String
    @FocusState.Binding var focus: MacEntry?
    let kind: NSTextContentType
    let submit: () -> Void
    @State private var open = false

    var body: some View {
        MacEntryLine(label: label, filled: !text.isEmpty, on: focus == .password) {
            HStack(spacing: 12) {
                Group {
                    if open {
                        TextField("", text: $text)
                    } else {
                        SecureField("", text: $text)
                    }
                }
                .textFieldStyle(.plain)
                .multilineTextAlignment(.leading)
                .font(BrandFont.of(17))
                .foregroundStyle(.white)
                .tint(.white)
                .textContentType(kind)
                .autocorrectionDisabled()
                .focused($focus, equals: .password)
                .onSubmit(submit)
                .accessibilityLabel(label)
                Color.clear.frame(width: 24)
            }
        }
        .onTapGesture { focus = .password }
        .overlay(alignment: .trailing) {
            Button {
                open.toggle()
                focus = .password
            } label: {
                Image(systemName: open ? "eye.slash" : "eye")
                    .font(.system(size: 16, weight: .medium))
                    .foregroundStyle(Muted)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .says(open ? hide : show)
            .padding(.trailing, 6)
        }
    }
}

private struct MacEntryLine<Input: View>: View {
    let label: String
    let filled: Bool
    let on: Bool
    @ViewBuilder let input: Input

    var body: some View {
        let raised = filled || on
        ZStack(alignment: .leading) {
            Text(label)
                .brand(raised ? 12 : 17, raised ? 500 : 400)
                .foregroundStyle(raised ? Muted : Color.white.opacity(0.72))
                .lineLimit(1)
                .offset(y: raised ? -11 : 0)
                .accessibilityHidden(true)
                .allowsHitTesting(false)
            input.offset(y: raised ? 9 : 0)
        }
        .padding(.horizontal, 16)
        .frame(maxWidth: .infinity)
        .frame(height: MacEntrance.fieldHeight)
        .contentShape(Rectangle())
        .modifier(MacEntryFrame(on: on))
        .animation(.easeOut(duration: 0.12), value: raised)
    }
}

/// A box for each digit of a code, over one real field, so pasting and AutoFill put in all of them.
struct MacCodeBoxes: View {
    let label: String
    let digits: Int
    @Binding var code: String
    @FocusState.Binding var focus: MacEntry?
    /// A PIN shows that a digit is there and not which.
    var secret = false
    let submit: () -> Void

    var body: some View {
        let typed = Array(code)
        ZStack {
            Group {
                if secret {
                    SecureField("", text: $code)
                } else {
                    TextField("", text: $code).textContentType(.oneTimeCode)
                }
            }
                .textFieldStyle(.plain)
                .font(.system(size: 30))
                .foregroundStyle(.clear)
                .tint(.clear)
                // A secure field draws its own caret whatever its tint; the boxes draw the only one seen.
                .opacity(0.01)
                .focused($focus, equals: .code)
                .onSubmit(submit)
                .onChange(of: code) { _, next in
                    let kept = String(next.filter(\.isNumber).prefix(digits))
                    if kept != next { code = kept }
                }
                .accessibilityLabel(label)
            HStack(spacing: 12) {
                ForEach(0..<digits, id: \.self) { place in
                    box(place < typed.count ? (secret ? "\u{2022}" : String(typed[place])) : nil,
                        on: focus == .code && place == min(typed.count, digits - 1))
                }
            }
            .contentShape(Rectangle())
            .onTapGesture { focus = .code }
            .accessibilityHidden(true)
        }
        .frame(height: 84)
        // A number is written from left to right on a page of either direction.
        .environment(\.layoutDirection, .leftToRight)
    }

    private func box(_ digit: String?, on: Bool) -> some View {
        ZStack {
            if let digit {
                Text(digit).brand(32, 600).monospacedDigit().foregroundStyle(.white)
            } else if on {
                Rectangle().fill(.white).frame(width: 2, height: 30)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .modifier(MacEntryFrame(on: on))
    }
}

/// A whole-width button: the one thing a page is for, or the quiet other way.
struct MacPill: View {
    let word: String
    var quiet = false
    var busy = false
    /// Nothing can be pressed while an answer is on its way.
    var waiting = false
    let act: () -> Void
    @State private var hovered = false

    var body: some View {
        Button(action: act) {
            ZStack {
                Text(word)
                    .brand(17, 600)
                    .foregroundStyle(.white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
                    .padding(.horizontal, 20)
                    .opacity(busy ? 0 : 1)
                if busy { ProgressView().controlSize(.small).tint(.white) }
            }
            .frame(maxWidth: .infinity)
            .frame(height: MacEntrance.pillHeight)
            .background(quiet ? Color.white.opacity(hovered ? 0.20 : 0.14) : Accent, in: MacRounded(Corner.button))
            .brightness(!quiet && hovered ? 0.06 : 0)
            .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .disabled(waiting)
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// Words that can be pressed, after words that explain them when there are any.
struct MacWordButton: View {
    var lead: String?
    let word: String
    var icon: String?
    var weight = 600
    let act: () -> Void
    @State private var hovered = false

    var body: some View {
        Button(action: act) {
            HStack(spacing: 9) {
                if let icon {
                    Image(systemName: icon)
                        .font(.system(size: 17, weight: .medium))
                        .foregroundStyle(.white)
                        .frame(width: 16)
                        .accessibilityHidden(true)
                }
                (Text(lead.map { "\($0) " } ?? "").brand(16).foregroundColor(Muted)
                    + Text(word).brand(16, weight).foregroundColor(.white).underline(hovered))
                    .multilineTextAlignment(.leading)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// The row at the top of a page of signing in: Back, and whose service this is.
struct MacEntranceBar<End: View>: View {
    @Environment(\.macWindowButtons) private var windowButtons
    let brand: String
    let rtl: Bool
    let back: (word: String, act: () -> Void)?
    @ViewBuilder let end: End

    var body: some View {
        HStack(spacing: 14) {
            if let back {
                Button(action: back.act) {
                    Icon("icon_back", 15, tint: .white)
                        .frame(width: 32, height: 32)
                        .background(Color.white.opacity(0.10), in: MacRounded(Corner.button))
                        .contentShape(MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.escape, modifiers: [])
                .says(back.word)
            }
            HStack(spacing: 8) {
                Mark(26)
                Text(brand).brand(20, 800).foregroundStyle(.white).lineLimit(1)
            }
            Spacer(minLength: 0)
            end
        }
        .padding(.leading, rtl ? 28 : windowButtons)
        .padding(.trailing, rtl ? windowButtons : 28)
        .frame(height: macChromeHeight)
    }
}
