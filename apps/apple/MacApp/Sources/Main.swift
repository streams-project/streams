import Adapters
import Contract
import CoreHost
import Foundation
import Ports
import SurfacesMac
import SwiftUI

@main
struct StreamsMacApp: App {
    @Environment(\.scenePhase) private var scenePhase
    private let host: CoreHost.Host

    init() {
        let server = Self.resolveServer()
        let host = CoreHost.Host(
            network: UrlNetwork(),
            secrets: KeychainSecrets(),
            store: FileStore(),
            player: AvPlayer(),
            reel: AvReel(),
            pictures: UrlPictures(),
            deviceClass: ThisDevice.deviceClass,
            form: ThisDevice.form,
            version: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.1.0",
            os: ThisDevice.os,
            server: server
        )
        host.player.setRemoteHandler { action in
            host.act(action)
        }
        self.host = host
    }

    var body: some Scene {
        WindowGroup("Streams") {
            MacAppView(shell: host)
        }
        .defaultSize(width: 1280, height: 800)
        .commands {
            CommandMenu("Playback") {
                Button("Play / Pause") {
                    let isPlaying = host.seen.play?.state == .playing
                    host.act(isPlaying ? .pause(ActionPause()) : .unpause(ActionUnpause()))
                }
                .keyboardShortcut(.space, modifiers: [])

                Button("Skip Back 10s") {
                    host.act(.seek(ActionSeek(toMs: max(0, Int(host.seen.positionMs) - 10_000))))
                }
                .keyboardShortcut(.leftArrow, modifiers: .command)

                Button("Skip Forward 10s") {
                    host.act(.seek(ActionSeek(toMs: Int(host.seen.positionMs) + 10_000)))
                }
                .keyboardShortcut(.rightArrow, modifiers: .command)
            }
        }
        .onChange(of: scenePhase) { _, phase in
            host.shown(phase == .active)
        }
    }

    private static func resolveServer() -> String {
        let args = CommandLine.arguments
        if let idx = args.firstIndex(of: "--server"), idx + 1 < args.count {
            return args[idx + 1]
        }
        if let env = ProcessInfo.processInfo.environment["STREAMS_SERVER"], !env.isEmpty {
            return env
        }
        if let plist = Bundle.main.object(forInfoDictionaryKey: "SERVER") as? String, !plist.isEmpty {
            return plist
        }
        return "http://127.0.0.1:8080"
    }
}
