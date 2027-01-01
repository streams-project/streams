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
    }

    /// An empty toolbar gives the window the system's unified title bar, whose buttons stand on one
    /// line with the controls the app floats beside them.
    @MainActor static func giveToolbar(_ window: NSWindow) {
        if window.toolbar == nil { window.toolbar = NSToolbar(identifier: "cinema") }
        window.toolbar?.isVisible = true
        window.toolbarStyle = .unified
        window.titlebarSeparatorStyle = .none
    }
}

/// Own the transition for this window alone. SwiftUI may update the view before AppKit
/// changes styleMask, and AppKit may rebuild its title bar as the animation finishes.
private final class CinemaWindowProbe: NSView {
    var onChange: (Bool) -> Void = { _ in }
    private var entering = false

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        let center = NotificationCenter.default
        center.removeObserver(self)
        guard let window else { return }
        MacAppDelegate.configureCinemaWindow(window)
        entering = window.styleMask.contains(.fullScreen)
        for name in [NSWindow.willEnterFullScreenNotification, NSWindow.didEnterFullScreenNotification,
                     NSWindow.willExitFullScreenNotification, NSWindow.didExitFullScreenNotification,
                     NSWindow.didResizeNotification] {
            center.addObserver(self, selector: #selector(changed(_:)), name: name, object: window)
        }
        for button in Self.buttons(of: window) {
            button.postsFrameChangedNotifications = true
            center.addObserver(self, selector: #selector(buttonMoved), name: NSView.frameDidChangeNotification, object: button)
        }
        reconcileAfterLayout()
    }

    @objc private func changed(_ note: Notification) {
        guard let window else { return }
        switch note.name {
        case NSWindow.willEnterFullScreenNotification, NSWindow.didEnterFullScreenNotification:
            entering = true
            window.toolbar = nil
            onChange(true)
        case NSWindow.willExitFullScreenNotification, NSWindow.didExitFullScreenNotification:
            entering = false
            onChange(false)
            MacAppDelegate.giveToolbar(window)
            reconcileAfterLayout()
        default:
            guard !entering, !window.styleMask.contains(.fullScreen) else { return }
            if window.toolbar == nil { reconcileAfterLayout() }
            // A resize lays the title bar out after the first two buttons have said they moved, and the
            // last one is left where the system put it.
            DispatchQueue.main.async { [weak self] in self?.centreButtons() }
        }
    }

    private static func buttons(of window: NSWindow) -> [NSButton] {
        [.closeButton, .miniaturizeButton, .zoomButton].compactMap(window.standardWindowButton)
    }

    /// The system centres its three buttons in its own title bar, which is shorter than the bar this
    /// app floats, and puts them back there whenever it lays the title bar out again.
    @objc private func buttonMoved() { centreButtons() }

    private func centreButtons() {
        guard let window, !entering, !window.styleMask.contains(.fullScreen) else { return }
        for button in Self.buttons(of: window) {
            guard let bar = button.superview else { continue }
            let y = (bar.isFlipped ? macChromeMiddle : bar.bounds.height - macChromeMiddle) - button.frame.height / 2
            // The same place again moves nothing, which is where the notifications end.
            if abs(button.frame.origin.y - y) > 0.25 { button.setFrameOrigin(NSPoint(x: button.frame.origin.x, y: y)) }
        }
    }

    private func reconcileAfterLayout() {
        DispatchQueue.main.async { [weak self] in
            guard let self, let window = self.window, !self.entering,
                  !window.styleMask.contains(.fullScreen) else { return }
            MacAppDelegate.giveToolbar(window)
            self.onChange(false)
            self.centreButtons()
        }
    }
}

private struct CinemaWindowAccessor: NSViewRepresentable {
    @Binding var fullScreen: Bool

    func makeNSView(context: Context) -> CinemaWindowProbe {
        let probe = CinemaWindowProbe()
        probe.onChange = { fullScreen = $0 }
        return probe
    }

    func updateNSView(_ view: CinemaWindowProbe, context: Context) {}
}

private struct CinemaRoot: SwiftUI.View {
    let host: CoreHost.Host
    @State private var fullScreen = false

    var body: some SwiftUI.View {
        MacAppView(shell: host, fillsScreen: fullScreen)
            .background(CinemaWindowAccessor(fullScreen: $fullScreen))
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
            network: UrlNetwork(compactCardArt: true),
            secrets: secrets,
            store: store,
            player: avPlayer,
            reel: AvReel(),
            pictures: UrlPictures(),
            downloads: nil,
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
            CinemaRoot(host: host)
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
        switch seen.stands?.target {
        case .home, .kidsHome, .screen, .title, .watch:
            return true
        default:
            return false
        }
    }

    @MainActor
    private var helpWord: String {
        let word = seen.words["help.title"] ?? ""
        return word.isEmpty ? "Get Help" : word
    }

    @MainActor
    private var isSignedIn: Bool {
        seen.active != nil || !seen.profiles.isEmpty
    }

    @MainActor
    private var isWatching: Bool {
        seen.stands?.target == .watch
    }

    var body: some Commands {
        CommandGroup(replacing: .help) {
            Button(helpWord) { host.go(Address.help) }
        }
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
                if seen.stands?.target == .watch {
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
                guard seen.stands?.target == .watch else { return }
                let isPlaying = seen.play?.state == .playing
                host.act(isPlaying ? .pause(ActionPause()) : .unpause(ActionUnpause()))
            }
            .keyboardShortcut("p", modifiers: .command)
            .disabled(!isWatching)

            Button("Skip Back 10s") {
                guard seen.stands?.target == .watch else { return }
                host.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
            }
            .keyboardShortcut(.leftArrow, modifiers: .command)
            .disabled(!isWatching)

            Button("Skip Forward 10s") {
                guard seen.stands?.target == .watch else { return }
                let raw = Int(seen.positionMs) + 10_000
                let target = seen.lengthMs > 0 ? min(Int(seen.lengthMs), raw) : raw
                host.act(.seek(ActionSeek(toMs: target)))
            }
            .keyboardShortcut(.rightArrow, modifiers: .command)
            .disabled(!isWatching)

            Button("Stop Playback") {
                guard seen.stands?.target == .watch else { return }
                host.act(.stop(ActionStop()))
                host.back()
            }
            .keyboardShortcut(".", modifiers: .command)
            .disabled(!isWatching)
        }
    }
}
