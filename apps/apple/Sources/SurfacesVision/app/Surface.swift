import SurfacesShared
import SwiftUI

/// What things in the window are drawn on.
///
/// The window's ground is the brand's own (`Back`), as on the televisions, by the owner's decision
/// of 2026-12-31. The system's glass is kept for what floats over a page or beside the window:
/// the tab bar, menus, sheets and the player's controls.
///
/// So the ink on a page is white, as on the televisions. It is not the system's own ink, which
/// follows the glass behind it and has none here.
public let Ink = Color.white
public let InkSoft = Color.white.opacity(0.8)

/// A button at rest that is not the first one, and the tray round a field. The television's.
public let Quiet = Color.white.opacity(0.16)

/// The thin line round a card that stands on the ground.
public let Rim = Color.white.opacity(0.28)

extension SwiftUI.View {
    /// Glass on the platform that has it, and a raised plate where this module is only compiled.
    @ViewBuilder
    public func glass(_ corner: CGFloat) -> some SwiftUI.View {
        #if os(visionOS)
        glassBackgroundEffect(in: .rect(cornerRadius: corner))
        #else
        background(Raised, in: RoundedRectangle(cornerRadius: corner, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: corner, style: .continuous).stroke(Quiet, lineWidth: 1))
        #endif
    }

    /// System glass capsule for floating bars and pills.
    @ViewBuilder
    public func glassCapsule() -> some SwiftUI.View {
        #if os(visionOS)
        glassBackgroundEffect(in: .capsule)
        #else
        background(Raised.opacity(0.92), in: Capsule())
            .overlay(Capsule().stroke(Quiet, lineWidth: 1))
        #endif
    }

    /// System glass circle for floating round controls.
    @ViewBuilder
    public func glassCircle() -> some SwiftUI.View {
        #if os(visionOS)
        glassBackgroundEffect(in: .circle)
        #else
        background(Raised.opacity(0.92), in: Circle())
            .overlay(Circle().stroke(Quiet, lineWidth: 1))
        #endif
    }

    /// Brings a thing off the page towards the viewer, for the few that float.
    @ViewBuilder
    public func forward(_ depth: CGFloat) -> some SwiftUI.View {
        #if os(visionOS)
        offset(z: depth)
        #else
        self
        #endif
    }
}

public enum Depth {
    public static let panel: CGFloat = 16
    public static let controls: CGFloat = 24
}
