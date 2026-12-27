import Adapters
import AppKit
import Contract
import CoreHost
import Foundation
import Ports
import SurfacesMac
import SwiftUI

final class MacAppDelegate: NSObject, NSApplicationDelegate {
    var onTerminate: (() -> Void)?
    var onLaunch: (() -> Void)?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.async {
            for window in NSApp.windows {
                Self.configureCinemaWindow(window)
            }
        }
        onLaunch?()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    func applicationWillTerminate(_ notification: Notification) {
        onTerminate?()
    }

    @MainActor static func configureCinemaWindow(_ window: NSWindow) {
        window.styleMask.insert(.fullSizeContentView)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isMovableByWindowBackground = true
        window.backgroundColor = NSColor(red: 0x0B / 255.0, green: 0x0B / 255.0, blue: 0x10 / 255.0, alpha: 1.0)
        window.hasShadow = true
        if !window.styleMask.contains(.fullScreen) { giveToolbar(window) }
        keepFullScreenClear()
    }

    /// An empty toolbar gives the window the system's unified title bar, whose buttons stand on one
    /// line with the controls the app floats beside them.
    @MainActor private static func giveToolbar(_ window: NSWindow) {
        guard window.toolbar == nil else { return }
        window.toolbar = NSToolbar(identifier: "cinema")
        window.toolbarStyle = .unified
        window.titlebarSeparatorStyle = .none
    }

    private static var watching = false

    /// In full screen a toolbar would hang as a bar over the picture, so there is none until the
    /// window is back.
    private static func keepFullScreenClear() {
        guard !watching else { return }
        watching = true
        let centre = NotificationCenter.default
        centre.addObserver(forName: NSWindow.willEnterFullScreenNotification, object: nil, queue: .main) { note in
            MainActor.assumeIsolated { (note.object as? NSWindow)?.toolbar = nil }
        }
        // As the way out begins and again at its end: a way out that is interrupted never says it ended,
        // and the window's buttons would then stand on top of the app's own mark.
        for name in [NSWindow.willExitFullScreenNotification, NSWindow.didExitFullScreenNotification] {
            centre.addObserver(forName: name, object: nil, queue: .main) { note in
                MainActor.assumeIsolated {
                    if let window = note.object as? NSWindow { giveToolbar(window) }
                }
            }
        }
    }
}

private struct CinemaWindowAccessor: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async {
            if let window = view.window {
                MacAppDelegate.configureCinemaWindow(window)
            }
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        if let window = nsView.window {
            MacAppDelegate.configureCinemaWindow(window)
        }
    }
}

@main
struct MacApp: App {
    @NSApplicationDelegateAdaptor(MacAppDelegate.self) private var appDelegate
    @Environment(\.scenePhase) private var scenePhase
    private let host: CoreHost.Host
    private let avPlayer: AvPlayer

    init() {
        let server = Self.resolveServer()
        let isolatedStateDir = Self.resolveStateDir()
        let secrets: Secrets = isolatedStateDir != nil ? EphemeralSecrets() : KeychainSecrets()
        let store: Store = isolatedStateDir.map { FileStore(directory: URL(fileURLWithPath: $0)) } ?? FileStore()
        let avPlayer = AvPlayer()
        let host = CoreHost.Host(
            network: UrlNetwork(),
            secrets: secrets,
            store: store,
            player: avPlayer,
            reel: AvReel(),
            pictures: UrlPictures(),
            deviceClass: ThisDevice.deviceClass,
            form: ThisDevice.form,
            version: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.1.0",
            os: ThisDevice.os,
            server: server
        )
        self.avPlayer = avPlayer
        self.host = host
    }

    var body: some Scene {
        WindowGroup {
            MacAppView(shell: host)
                .background(CinemaWindowAccessor())
                .ignoresSafeArea(.all, edges: .top)
                .onAppear {
                    appDelegate.onTerminate = { [host] in
                        host.shutdown()
                    }
                    #if DEBUG
                    MacJourneyDriver.startIfRequested(host: host, player: avPlayer)
                    #endif
                }
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1280, height: 760)
        .commands {
            MacAppCommands(host: host, seen: host.seen)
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
        if !BoundDeployment.server.isEmpty {
            return BoundDeployment.server
        }
        #if DEBUG
        return "http://127.0.0.1:8080"
        #else
        return ""
        #endif
    }

    private static func resolveStateDir() -> String? {
        let args = CommandLine.arguments
        if let idx = args.firstIndex(of: "--state-dir"), idx + 1 < args.count {
            return args[idx + 1]
        }
        if let env = ProcessInfo.processInfo.environment["STREAMS_STATE_DIR"], !env.isEmpty {
            return env
        }
        return nil
    }
}

private struct MacAppCommands: Commands {
    let host: CoreHost.Host
    let seen: Seen

    @MainActor
    private var canNavigate: Bool {
        switch seen.route?.target {
        case .home, .kidsHome, .screen, .title, .watch:
            return true
        default:
            return false
        }
    }

    @MainActor
    private var isSignedIn: Bool {
        seen.active != nil || !seen.profiles.isEmpty
    }

    @MainActor
    private var isWatching: Bool {
        seen.route?.target == .watch
    }

    var body: some Commands {
        CommandMenu("Navigate") {
            Button("Home") { host.go(Address.home) }
                .keyboardShortcut("1", modifiers: .command)
                .disabled(!canNavigate)
            Button("Series") { host.go(Address.series) }
                .keyboardShortcut("2", modifiers: .command)
                .disabled(!canNavigate)
            Button("Films") { host.go(Address.films) }
                .keyboardShortcut("3", modifiers: .command)
                .disabled(!canNavigate)
            Button("My Library") { host.go(Address.mine) }
                .keyboardShortcut("4", modifiers: .command)
                .disabled(!canNavigate || !isSignedIn)
            Divider()
            Button("Search") { host.go(Address.search) }
                .keyboardShortcut("f", modifiers: .command)
                .disabled(!canNavigate)
            Button("Back") {
                if seen.route?.target == .watch {
                    host.act(.stop(ActionStop()))
                }
                host.back()
            }
            .keyboardShortcut("[", modifiers: .command)
            .disabled(!canNavigate)
            Divider()
            Button("Settings") { host.go(Address.settings) }
                .keyboardShortcut(",", modifiers: .command)
                .disabled(!canNavigate)
        }

        CommandMenu("Playback") {
            Button("Play / Pause") {
                guard seen.route?.target == .watch else { return }
                let isPlaying = seen.play?.state == .playing
                host.act(isPlaying ? .pause(ActionPause()) : .unpause(ActionUnpause()))
            }
            .keyboardShortcut("p", modifiers: .command)
            .disabled(!isWatching)

            Button("Skip Back 10s") {
                guard seen.route?.target == .watch else { return }
                host.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
            }
            .keyboardShortcut(.leftArrow, modifiers: .command)
            .disabled(!isWatching)

            Button("Skip Forward 10s") {
                guard seen.route?.target == .watch else { return }
                let raw = Int(seen.positionMs) + 10_000
                let target = seen.lengthMs > 0 ? min(Int(seen.lengthMs), raw) : raw
                host.act(.seek(ActionSeek(toMs: target)))
            }
            .keyboardShortcut(.rightArrow, modifiers: .command)
            .disabled(!isWatching)

            Button("Stop Playback") {
                guard seen.route?.target == .watch else { return }
                host.act(.stop(ActionStop()))
                host.back()
            }
            .keyboardShortcut(".", modifiers: .command)
            .disabled(!isWatching)
        }
    }
}
