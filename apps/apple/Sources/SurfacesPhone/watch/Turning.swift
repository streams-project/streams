import SwiftUI
import UIKit

#if os(iOS)
/// Which way up the app may stand. A phone browses upright and plays sideways; a tablet stands as it
/// is held. The app's delegate answers the system with this.
@MainActor
public enum Turning {
    public private(set) static var allowed: UIInterfaceOrientationMask = isPhone ? .portrait : .all

    private static var isPhone: Bool { UIDevice.current.userInterfaceIdiom == .phone }

    /// A film starts sideways and may be turned upright. Leaving it stands the app up again.
    static func watching(_ on: Bool) {
        guard isPhone else { return }
        allowed = on ? .allButUpsideDown : .portrait
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first(where: { $0.activationState != .background }) else { return }
        for window in scene.windows { window.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations() }
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: on ? .landscape : .portrait))
    }
}
#endif

extension View {
    /// The film has the whole glass: sideways, no clock over it, and the bar at the foot out of sight.
    @ViewBuilder
    func wholeGlass(bare: Bool) -> some View {
        #if os(iOS)
        statusBarHidden(true)
            .persistentSystemOverlays(bare ? .hidden : .automatic)
            .defersSystemGestures(on: .bottom)
            .onAppear { Turning.watching(true) }
            .onDisappear { Turning.watching(false) }
        #else
        self
        #endif
    }
}
