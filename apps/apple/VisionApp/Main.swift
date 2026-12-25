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
            deviceClass: ThisDevice.deviceClass,
            form: ThisDevice.form,
            version: ThisDevice.version,
            os: ThisDevice.os,
            server: server
        )
        host.player.setRemoteHandler { action in
            host.act(action)
        }
        self.host = host
    }

    var body: some Scene {
        WindowGroup {
            Window(shell: host, seen: host.seen)
        }
        .defaultSize(width: 1280, height: 760)
        .onChange(of: scenePhase) { _, phase in
            host.shown(phase == .active)
        }
    }
}
