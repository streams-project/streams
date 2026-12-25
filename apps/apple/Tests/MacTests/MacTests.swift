import AppKit
import Contract
import Ports
import Stand
import SurfacesMac
import SwiftUI
import XCTest

private final class MacFakePlayer: Player {
    var commands: [DriverCommand] = []
    func command(_ given: DriverCommand) { commands.append(given) }
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { NSView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
}

private final class MacFakeReel: Reel {
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any { NSView() }
    func play(_ picture: Any, _ on: Bool) {}
    func release(_ picture: Any) {}
    func hold(_ still: Bool) {}
}

private final class MacFakePictures: Pictures, @unchecked Sendable {
    func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
        DispatchQueue.main.async { done(.unpainted(reason: "fixture")) }
        return Stop {}
    }
    func warm(_ want: Want, done: @escaping () -> Void) { done() }
    func kept(_ want: Want) -> Ports.Picture? { nil }
}

private final class MacFakeShell: Shell {
    @MainActor let seen = Seen()
    let player: Player = MacFakePlayer()
    let reel: Reel = MacFakeReel()
    let pictures: Pictures = MacFakePictures()

    var went: [String] = []
    var actions: [Action] = []

    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() { went.append("back") }
    func act(_ action: Action) { actions.append(action) }
    func ask(_ path: String, reply: @escaping (Int, String) -> Void) { reply(404, "{}") }
    func send(_ method: String, _ path: String, _ body: String, reply: @escaping (Int, String) -> Void) { reply(404, "{}") }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

final class MacTests: XCTestCase {
    @MainActor
    private func renderPNG<V: SwiftUI.View>(_ view: V, size: CGSize, name: String) throws {
        let outDir = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent(".notes/streams-client-readiness/evidence/apple")
        try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

        let hosting = NSHostingView(rootView: view.frame(width: size.width, height: size.height))
        hosting.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = NSColor(red: 0x0B / 255.0, green: 0x0B / 255.0, blue: 0x10 / 255.0, alpha: 1.0)
        window.contentView = hosting
        window.display()
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))
        hosting.layoutSubtreeIfNeeded()

        guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else {
            XCTFail("Failed to allocate bitmap rep for \(name)")
            return
        }
        hosting.cacheDisplay(in: hosting.bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else {
            XCTFail("Failed to encode PNG for \(name)")
            return
        }
        try png.write(to: outDir.appendingPathComponent("\(name).png"))
        window.orderOut(nil)
    }

    @MainActor
    private func fixtureWords() -> [String: String] {
        [
            "nav.home": "Home",
            "nav.series": "Series",
            "nav.films": "Films",
            "nav.my_list": "My List",
            "nav.search": "Search",
            "nav.notifications": "Notifications",
            "door.sign_in": "Sign In",
            "profiles.choose.phone": "Who's watching?",
            "profiles.manage": "Manage Profiles",
            "profiles.edit": "Manage Profiles",
            "profiles.switch": "Switch Profile",
            "profile.badge.kids": "KIDS",
            "settings.title": "Settings",
            "settings.playback": "Playback",
            "settings.devices": "Devices",
            "settings.account": "Account",
            "settings.sign_out": "Sign Out",
            "common.play": "Play",
            "title.resume": "Resume",
            "title.more_info": "More Info",
            "title.my_list": "My List",
            "title.episodes": "Episodes",
            "title.more_like": "More Like This",
            "player.back": "Back",
            "player.subtitles": "Tracks",
            "search.placeholder": "Search films and series…",
            "search.prompt": "Type a title to search.",
        ]
    }

    @MainActor
    func testMacRoutesRenderAndCaptureScreenshots() throws {
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.brand = "Streams"
        seen.server = "http://127.0.0.1:8080"
        seen.accountsRequired = false
        seen.words = fixtureWords()
        seen.language = "en"
        seen.profiles = [
            Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Alex"),
            Profile(hasPin: true, id: "p2", kids: false, main: false, name: "Maya"),
            Profile(hasPin: false, id: "p3", kids: true, main: false, name: "Kids"),
        ]
        seen.active = "p1"
        seen.unreadNotifications = 2

        // Door
        seen.route = RouteTarget(target: .start)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-door-1280x800")

        // Profiles
        seen.route = RouteTarget(target: .profiles)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-profiles-1280x800")

        // Browse wide & compact
        let heroTile = Tile(name: "Signal at Breakwater Point", percent: 42, title: try! TitleKey("movie:101"))
        let rowTiles = [
            Tile(name: "Harbor Lights", percent: 65, title: try! TitleKey("movie:102")),
            Tile(name: "North Coast", percent: 15, title: try! TitleKey("tv:201")),
            Tile(name: "Salt & Signal", title: try! TitleKey("tv:202")),
            Tile(name: "Winter Ferry", title: try! TitleKey("movie:103")),
            Tile(name: "Beacon Nine", title: try! TitleKey("movie:104")),
        ]
        seen.screen = Screen(
            name: .home,
            sections: [
                Section(id: "hero", kind: .hero, tiles: [heroTile], title: "Featured"),
                Section(id: "continue", kind: .continue, tiles: Array(rowTiles.prefix(3)), title: "Continue Watching"),
                Section(id: "trending", kind: .row, tiles: rowTiles, title: "Trending Now"),
            ],
            ttlS: 60
        )
        seen.route = RouteTarget(screen: .home, target: .home)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 900), name: "mac-browse-1440x900")
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 900, height: 640), name: "mac-browse-900x640")

        // Title Detail
        seen.detail = TitleDetail(
            age: AgeMark(label: "PG-13", tone: .yellow),
            inList: true,
            moreLikeThis: Array(rowTiles.prefix(4)),
            name: "Signal at Breakwater Point",
            overview: "A coastal radio operator uncovers a decades-old maritime broadcast echoing from an abandoned lighthouse station.",
            runtimeMin: 118,
            title: try! TitleKey("movie:101"),
            year: 2026
        )
        seen.route = RouteTarget(target: .title, title: try! TitleKey("movie:101"))
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-title-1280x800")

        // Watch overlay
        seen.positionMs = 1_420_000
        seen.lengthMs = 7_080_000
        seen.play = PlayView(state: .playing, title: try! TitleKey("movie:101"))
        seen.route = RouteTarget(target: .watch, title: try! TitleKey("movie:101"))
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-watch-1280x800")

        // Search
        seen.route = RouteTarget(screen: .search, target: .screen)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-search-1280x800")

        // Settings
        seen.route = RouteTarget(screen: .settings, target: .screen)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-settings-1280x800")

        XCTAssertEqual(seen.profiles.count, 3)
        XCTAssertEqual(seen.screen?.sections.count, 3)
    }
}
