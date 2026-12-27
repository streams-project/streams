import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The strip the floating chrome stands in, in points: as high as the system's own unified title bar,
/// so every control is on one line with the window's buttons.
let macChromeHeight: CGFloat = 52
/// Where a page without a picture under the chrome begins.
let macChromeRoom: CGFloat = 70

/// The room to leave at the physical left for the window's own three buttons, with air after them.
/// A window that fills the screen has none, and a gap left for them there reads as a mistake.
private struct MacWindowButtonsKey: EnvironmentKey {
    static let defaultValue = macWindowButtonsShown
}

let macWindowButtonsShown: CGFloat = 100
let macWindowButtonsHidden: CGFloat = 28

extension EnvironmentValues {
    var macWindowButtons: CGFloat {
        get { self[MacWindowButtonsKey.self] }
        set { self[MacWindowButtonsKey.self] = newValue }
    }
}

/// Frosted glass over whatever is behind it: the system's own material, a thin light rim and a soft
/// shadow, so a control stays legible on a bright picture without a bar behind it. The material turns
/// solid by itself when the viewer has asked their Mac for less transparency.
struct MacGlass: ViewModifier {
    let corner: CGFloat
    var lit = false

    func body(content: Content) -> some SwiftUI.View {
        let shape = MacRounded(corner)
        content
            .background(Color.white.opacity(lit ? 0.16 : 0.04), in: shape)
            .background(.ultraThinMaterial, in: shape)
            .overlay(shape.strokeBorder(Color.white.opacity(lit ? 0.34 : 0.20), lineWidth: 0.5))
            .shadow(color: .black.opacity(0.28), radius: 14, y: 4)
    }
}

extension SwiftUI.View {
    func macGlass(_ corner: CGFloat, lit: Bool = false) -> some SwiftUI.View {
        modifier(MacGlass(corner: corner, lit: lit))
    }
}

/// The fade under the floating chrome. It keeps the window's own buttons and the brand legible over a
/// picture, and has no edge of its own.
struct MacTopFade: SwiftUI.View {
    var strength: CGFloat = 0.62

    var body: some SwiftUI.View {
        LinearGradient(
            stops: [
                // Eased at both ends, so no line shows where it stops.
                .init(color: Back.opacity(strength), location: 0),
                .init(color: Back.opacity(strength * 0.86), location: 0.22),
                .init(color: Back.opacity(strength * 0.52), location: 0.46),
                .init(color: Back.opacity(strength * 0.20), location: 0.70),
                .init(color: Back.opacity(strength * 0.05), location: 0.88),
                .init(color: Back.opacity(0), location: 1),
            ],
            startPoint: .top,
            endPoint: .bottom
        )
        .frame(height: macChromeHeight + 88)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// A picture across the whole width of the window that melts into the page under it: dark enough on
/// the side the words are on, and the page's own colour before its last row of pixels.
struct MacBleed: SwiftUI.View {
    let pictures: Ports.Pictures
    let url: String?
    let size: CGSize
    let rtl: Bool

    var body: some SwiftUI.View {
        // The whole picture, held by its top: faces are up there, and what a wide window cuts off is
        // the end that fades away in any case.
        let whole = CGSize(width: size.width, height: max(size.height, (size.width * 9 / 16).rounded()))
        ZStack {
            Back
            Color.clear.overlay(alignment: .top) {
                if let url {
                    Art(pictures, url, box: whole).frame(width: whole.width, height: whole.height)
                }
            }
            LinearGradient(
                stops: [
                    .init(color: Back.opacity(0.80), location: 0),
                    .init(color: Back.opacity(0.52), location: 0.28),
                    .init(color: Back.opacity(0.12), location: 0.56),
                    .init(color: Back.opacity(0), location: 0.72),
                ],
                startPoint: rtl ? .trailing : .leading,
                endPoint: rtl ? .leading : .trailing
            )
            LinearGradient(
                stops: [
                    .init(color: Back.opacity(0), location: 0.34),
                    .init(color: Back.opacity(0.24), location: 0.54),
                    .init(color: Back.opacity(0.70), location: 0.76),
                    .init(color: Back.opacity(0.95), location: 0.92),
                    .init(color: Back, location: 1),
                ],
                startPoint: .top,
                endPoint: .bottom
            )
        }
        .frame(width: size.width, height: size.height)
        .clipped()
        .accessibilityHidden(true)
    }
}

/// A round control over a picture, light on dark. One that is on is white in its line and its fill,
/// never the brand's colour: next to a picture only the picture has colour.
struct MacDisc: ViewModifier {
    let on: Bool
    let hovered: Bool

    func body(content: Content) -> some SwiftUI.View {
        let shape = MacRounded(Corner.button)
        content
            .frame(width: 42, height: 42)
            .background(on ? Color.white.opacity(0.26) : Color(white: 0.16, opacity: hovered ? 0.88 : 0.60), in: shape)
            .overlay(shape.strokeBorder(Color.white.opacity(on || hovered ? 1 : 0.5), lineWidth: 1.5))
            .contentShape(shape)
    }
}

/// The line that says the server cannot be reached, with a way to ask again.
struct MacOfflineLine: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        HStack(spacing: 12) {
            Image(systemName: "wifi.slash")
                .foregroundStyle(.white)
                .accessibilityHidden(true)
            Text(macFallbackWord(seen, "error.offline", "You appear to be offline."))
                .brand(13, 600)
                .foregroundStyle(.white)
            Button { shell.retry() } label: {
                Text(macFallbackWord(seen, "error.try_again", "Try again"))
                    .brand(12, 700)
                    .foregroundStyle(Back)
                    .padding(.horizontal, 12)
                    .frame(height: 26)
                    .background(Color.white, in: MacRounded(Corner.button))
            }
            .buttonStyle(.plain)
            .saysItsWords()
        }
        .padding(.leading, 16)
        .padding(.trailing, 8)
        .frame(height: 42)
        .background(Join.opacity(0.92), in: MacRounded(Corner.button))
        .shadow(color: .black.opacity(0.3), radius: 12, y: 4)
    }
}
