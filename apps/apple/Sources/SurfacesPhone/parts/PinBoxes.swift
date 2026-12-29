import SurfacesShared
import SwiftUI

/// The boxes a PIN is typed in, one for each digit. The field under them takes the digits and is
/// never seen: the boxes draw what it holds, so they are the one control here and carry its words.
struct PinBoxes: View {
    let digits: Int
    @Binding var pin: String
    var wrong = false
    let says: String
    let full: (String) -> Void
    @FocusState private var here: Bool

    var body: some View {
        HStack(spacing: 12) {
            ForEach(0..<max(1, digits), id: \.self) { at in
                RoundedRectangle(cornerRadius: Corner.field)
                    .fill(Color.white.opacity(0.08))
                    .overlay {
                        RoundedRectangle(cornerRadius: Corner.field)
                            .stroke(wrong ? Join : at == pin.count && here ? .white : Color.white.opacity(0.35), lineWidth: at == pin.count && here ? 2 : 1)
                    }
                    .overlay { if at < pin.count { Circle().fill(.white).frame(width: 12, height: 12) } }
                    .frame(maxWidth: 56, minHeight: 60, maxHeight: 60)
            }
        }
        // A PIN is read from its first digit on in every language.
        .environment(\.layoutDirection, .leftToRight)
        .background {
            TextField("", text: $pin)
                .keyboardType(.numberPad)
                .textContentType(.oneTimeCode)
                .focused($here)
                .foregroundStyle(.clear)
                .tint(.clear)
                .frame(width: 1, height: 1)
                .opacity(0.01)
                .accessibilityHidden(true)
        }
        .contentShape(Rectangle())
        .onTapGesture { here = true }
        .onAppear { here = true }
        .onChange(of: pin) { _, typed in
            let kept = String(typed.filter(\.isNumber).prefix(digits))
            guard kept == typed else { return pin = kept }
            if kept.count == digits { full(kept) }
        }
        .says(says)
        .accessibilityValue(number(pin.count))
        .accessibilityAction { here = true }
    }
}
