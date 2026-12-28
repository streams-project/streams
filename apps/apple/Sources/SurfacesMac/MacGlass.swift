import AppKit
import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The floating navigation capsule sits between two seven-point margins.
let macChromeHeight: CGFloat = 64
/// The line the bar's own controls are centred on, and so the window's buttons beside them.
public let macChromeMiddle = macChromeHeight / 2
let macChromeRoom = macChromeHeight + 18
let macChromeControl: CGFloat = 44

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

private struct MacBackdropMaterial: NSViewRepresentable {
    func makeNSView(context: Context) -> NSVisualEffectView {
        let view = NSVisualEffectView()
        view.blendingMode = .withinWindow
        view.material = .hudWindow
        view.state = .active
        return view
    }

    func updateNSView(_ view: NSVisualEffectView, context: Context) {}
}

struct MacGlass: ViewModifier {
    @Environment(\.accessibilityReduceTransparency) private var opaque
    let corner: CGFloat
    var lit = false

    func body(content: Content) -> some SwiftUI.View {
        let shape = MacRounded(corner)
        if opaque {
            content.background(lit ? Raised : Plate, in: shape).macRim(corner)
        } else if #available(macOS 26, *) {
            content.glassEffect(.regular.tint(.black.opacity(lit ? 0.18 : 0.34)), in: shape)
        } else {
            content
                .background(Color.white.opacity(lit ? 0.16 : 0.04), in: shape)
                .background { MacBackdropMaterial().clipShape(shape).allowsHitTesting(false) }
                .macRim(corner)
                .shadow(color: .black.opacity(0.28), radius: 14, y: 4)
        }
    }
}

extension SwiftUI.View {
    func macGlass(_ corner: CGFloat, lit: Bool = false) -> some SwiftUI.View {
        modifier(MacGlass(corner: corner, lit: lit))
    }

    func macRim(_ corner: CGFloat) -> some SwiftUI.View {
        overlay {
            MacRounded(corner).strokeBorder(
                LinearGradient(colors: [.white.opacity(0.22), .white.opacity(0.04), .clear, .white.opacity(0.09)],
                               startPoint: .topLeading, endPoint: .bottomTrailing),
                lineWidth: 0.7
            ).allowsHitTesting(false)
        }
    }

    @ViewBuilder func macGlassGroup() -> some SwiftUI.View {
        if #available(macOS 26, *) {
            GlassEffectContainer(spacing: 8) { self }
        } else { self }
    }

    @ViewBuilder func macSoftEdge() -> some SwiftUI.View {
        if #available(macOS 26, *) {
            scrollEdgeEffectStyle(.soft, for: .top)
        } else { self }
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
            .background(Color.white.opacity(on ? 0.36 : hovered ? 0.14 : 0), in: shape)
            .macGlass(Corner.button, lit: on || hovered)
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
            Text(macFallbackWord(seen, "problem-offline", "You appear to be offline."))
                .brand(13, 600)
                .foregroundStyle(.white)
            Button { shell.retry() } label: {
                Text(macFallbackWord(seen, "problem.retry", "Try again"))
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
