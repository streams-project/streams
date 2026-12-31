import AVKit
import Adapters
import Contract
import CoreHost
import Foundation
import Ports
import SurfacesVision
import SwiftUI

@main
struct VisionApp: App {
    @Environment(\.scenePhase) private var scenePhase
    private let host: CoreHost.Host

    init() {
        let server = (Bundle.main.object(forInfoDictionaryKey: "SERVER") as? String) ?? ""
        let host = CoreHost.Host(
            network: UrlNetwork(),
            secrets: KeychainSecrets(),
            store: FileStore(),
            player: AvPlayer(),
            reel: AvReel(),
            pictures: UrlPictures(),
            downloads: nil,
            deviceClass: ThisDevice.deviceClass,
            form: ThisDevice.form,
            version: ThisDevice.version,
            os: ThisDevice.os,
            server: server
        )
        self.host = host
    }

    var body: some Scene {
        WindowGroup {
            Window(shell: host, seen: host.seen) { AnyView(Cinema(picture: $0)) }
        }
        .defaultSize(width: windowWide, height: windowHigh)
        // The page has a smallest size of its own, and the window follows it.
        .windowResizability(.contentMinSize)
        .onChange(of: scenePhase) { _, phase in
            host.shown(phase == .active)
        }
    }
}

/// The system's own full player, over the film that is already playing in the window.
///
/// Only the system's player can stand in the viewer's surroundings, the cinema among them, and it
/// has the system's button for them. So they are offered here and never started: the viewer asks
/// for this player, and then for the surroundings.
private struct Cinema: UIViewControllerRepresentable {
    let picture: Any

    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let made = AVPlayerViewController()
        made.player = ((picture as? UIView)?.layer as? AVPlayerLayer)?.player
        return made
    }

    func updateUIViewController(_ controller: AVPlayerViewController, context: Context) {}

    static func dismantleUIViewController(_ controller: AVPlayerViewController, coordinator: ()) {
        // The film goes on in the window it came from.
        controller.player = nil
    }
}
