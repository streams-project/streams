#if os(macOS)
import AppKit
import Contract
import Ports
import Stand
@testable import SurfacesMac
import SurfacesShared
import SwiftProtobuf
import SwiftUI
import XCTest

private final class MacFakePlayer: Player {
    var commands: [DriverCommand] = []
    var isPipSupported = true
    var currentMs: Int64 = 0
    var lastLift: Float = 0
    var lastWordsLook: (size: Int, color: String, background: String)?

    func command(_ given: DriverCommand) { commands.append(given) }
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { NSView() }
    func now() -> Int64 { currentMs }
    func lift(_ share: Float) { lastLift = share }
    func wordsLook(size: Int, color: String, background: String) { lastWordsLook = (size, color, background) }
    var isPictureInPictureSupported: Bool { isPipSupported }
}

private final class MacFakeReel: Reel {
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any { NSView() }
    func play(_ picture: Any, _ on: Bool) {}
    func release(_ picture: Any) {}
    func hold(_ still: Bool) {}
}

private final class GeneratedPictures: Pictures, @unchecked Sendable {
    private var cache: [String: NSImage] = [:]
    /// Every picture a page has asked for, in order.
    private(set) var asked: [String] = []

    init() {
        cache["fixture://hero"] = Self.makeArt(
            size: CGSize(width: 1280, height: 720),
            top: NSColor(red: 0.08, green: 0.22, blue: 0.48, alpha: 1),
            bottom: NSColor(red: 0.04, green: 0.07, blue: 0.14, alpha: 1),
            accent: NSColor(red: 0.25, green: 0.56, blue: 1.0, alpha: 0.55)
        )
        let palettes: [(String, NSColor, NSColor, NSColor)] = [
            ("card1", NSColor(red: 0.14, green: 0.28, blue: 0.42, alpha: 1), NSColor(red: 0.05, green: 0.09, blue: 0.15, alpha: 1), NSColor(red: 0.96, green: 0.65, blue: 0.22, alpha: 0.65)),
            ("card2", NSColor(red: 0.26, green: 0.14, blue: 0.36, alpha: 1), NSColor(red: 0.08, green: 0.05, blue: 0.12, alpha: 1), NSColor(red: 0.45, green: 0.72, blue: 1.0, alpha: 0.6)),
            ("card3", NSColor(red: 0.10, green: 0.32, blue: 0.28, alpha: 1), NSColor(red: 0.04, green: 0.10, blue: 0.10, alpha: 1), NSColor(red: 0.32, green: 0.88, blue: 0.68, alpha: 0.55)),
            ("card4", NSColor(red: 0.36, green: 0.16, blue: 0.16, alpha: 1), NSColor(red: 0.10, green: 0.05, blue: 0.06, alpha: 1), NSColor(red: 0.95, green: 0.38, blue: 0.30, alpha: 0.6)),
            ("card5", NSColor(red: 0.22, green: 0.24, blue: 0.38, alpha: 1), NSColor(red: 0.06, green: 0.07, blue: 0.12, alpha: 1), NSColor(red: 0.88, green: 0.82, blue: 0.42, alpha: 0.55)),
        ]
        for (name, top, bottom, accent) in palettes {
            cache["fixture://\(name)"] = Self.makeArt(
                size: CGSize(width: 640, height: 360),
                top: top,
                bottom: bottom,
                accent: accent
            )
        }
        // Pages rendered to be looked at can stand on real pictures: a folder of them, in name order.
        if let folder = ProcessInfo.processInfo.environment["STREAMS_APPLE_STILLS_DIR"] {
            let files = ((try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []).filter { $0.hasSuffix(".jpg") }.sorted()
            for (name, file) in zip(["hero"] + palettes.map(\.0), files) {
                if let image = NSImage(contentsOfFile: folder + "/" + file) { cache["fixture://\(name)"] = image }
            }
        }
    }

    private static func makeArt(size: CGSize, top: NSColor, bottom: NSColor, accent: NSColor) -> NSImage {
        let img = NSImage(size: size)
        img.lockFocus()
        let bounds = NSRect(origin: .zero, size: size)
        NSGradient(starting: bottom, ending: top)?.draw(in: bounds, angle: 65)
        accent.setFill()
        let orb = NSBezierPath(ovalIn: NSRect(
            x: size.width * 0.52,
            y: size.height * 0.22,
            width: size.width * 0.42,
            height: size.width * 0.42
        ))
        orb.fill()
        NSColor.white.withAlphaComponent(0.14).setFill()
        let ridge = NSBezierPath()
        ridge.move(to: NSPoint(x: 0, y: 0))
        ridge.line(to: NSPoint(x: size.width * 0.35, y: size.height * 0.38))
        ridge.line(to: NSPoint(x: size.width * 0.68, y: size.height * 0.18))
        ridge.line(to: NSPoint(x: size.width, y: size.height * 0.48))
        ridge.line(to: NSPoint(x: size.width, y: 0))
        ridge.close()
        ridge.fill()
        img.unlockFocus()
        return img
    }

    func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
        asked.append(want.url)
        if let img = cache[want.url] {
            DispatchQueue.main.async { done(.painted(img)) }
        } else {
            DispatchQueue.main.async { done(.unpainted(reason: "missing")) }
        }
        return Stop {}
    }

    func warm(_ want: Want, done: @escaping () -> Void) { done() }

    func kept(_ want: Want) -> Ports.Picture? {
        asked.append(want.url)
        return cache[want.url].map { .painted($0) }
    }
}

private final class MacFakeShell: Shell {
    @MainActor let seen = Seen()
    let fakePlayer = MacFakePlayer()
    var player: Player { fakePlayer }
    let reel: Reel = MacFakeReel()
    let shown = GeneratedPictures()
    var pictures: Pictures { shown }

    var went: [String] = []
    var actions: [Action] = []
    /// A page asks for several things at once, each from a thread of its own.
    private let asking = NSLock()
    private var everyPath: [String] = []
    var askedPaths: [String] { asking.withLock { everyPath } }
    var replies: [String: Data] = [:]
    /// Paths whose answers wait until `release`, as a slow link's do.
    var slow: Set<String> = []
    private var held: [String: (Int, Data) -> Void] = [:]

    func isWaiting(_ path: String) -> Bool { held[path] != nil }
    func release(_ path: String) { held.removeValue(forKey: path)?(200, replies[path] ?? Data()) }

    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() { went.append("back") }
    func act(_ action: Action) { actions.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        asking.withLock { everyPath.append(path) }
        if slow.contains(path) {
            held[path] = reply
        } else if let data = replies[path] {
            reply(200, data)
        } else {
            reply(404, Data())
        }
    }
    var sent: [String] = []
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        sent.append("\(method) \(path)")
        reply(200, Data())
    }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

final class MacTests: XCTestCase {
    private static func repoRoot() -> URL {
        URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent() // MacTests
            .deletingLastPathComponent() // Tests
            .deletingLastPathComponent() // apple
            .deletingLastPathComponent() // apps
            .deletingLastPathComponent() // repo root
    }

    private static func evidenceDir() -> URL {
        if let env = ProcessInfo.processInfo.environment["STREAMS_APPLE_EVIDENCE_DIR"], !env.isEmpty {
            return URL(fileURLWithPath: env, isDirectory: true)
        }
        return repoRoot().appendingPathComponent(".tmp/dec26-apple-evidence", isDirectory: true)
    }

    private static func loadStrings(_ lang: String) throws -> [String: String] {
        let url = repoRoot().appendingPathComponent("strings/\(lang).json")
        let data = try Data(contentsOf: url)
        return try JSONDecoder().decode([String: String].self, from: data)
    }

    @MainActor
    private func renderPNG<V: SwiftUI.View>(_ view: V, size: CGSize, name: String) async throws {
        let outDir = Self.evidenceDir()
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
        window.backgroundColor = NSColor(red: 0x14 / 255.0, green: 0x14 / 255.0, blue: 0x14 / 255.0, alpha: 1.0)
        window.contentView = hosting
        // Native glass is composited by WindowServer, outside cacheDisplay's bitmap.
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        window.display()
        try await Task.sleep(nanoseconds: 300_000_000)
        hosting.layoutSubtreeIfNeeded()
        try await Task.sleep(nanoseconds: 120_000_000)

        let image = try XCTUnwrap(CGWindowListCreateImage(
            .null, .optionIncludingWindow, CGWindowID(window.windowNumber), [.boundsIgnoreFraming, .bestResolution]
        ), "Cannot capture \(name)")
        let rep = NSBitmapImageRep(cgImage: image)
        let samples = stride(from: 0, to: rep.pixelsHigh, by: 24).flatMap { y in
            stride(from: 0, to: rep.pixelsWide, by: 24).compactMap { x in
                rep.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB)?.brightnessComponent
            }
        }
        XCTAssertGreaterThan((samples.max() ?? 0) - (samples.min() ?? 0), 0.1, "Blank render: \(name)")
        guard let png = rep.representation(using: .png, properties: [:]) else {
            XCTFail("Failed to encode PNG for \(name)")
            return
        }
        let target = outDir.appendingPathComponent("\(name).png")
        try png.write(to: target)
        XCTAssertGreaterThan(png.count, 4_000, "Rendered PNG \(name) looks unexpectedly tiny")
    }

    private func img(_ name: String, role: ImageRole = .backdrop) -> [Contract.Image] {
        [Contract.Image(role: role, url: "fixture://\(name)")]
    }

    @MainActor
    func testMacProductRoutesRealArtRtlBreakpointsAndWatchSubtitles() async throws {
        let enWords = try Self.loadStrings("en")
        let arWords = try Self.loadStrings("ar")
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.brand = "Example"
        seen.server = "http://127.0.0.1:8080"
        seen.accountsRequired = false
        seen.words = enWords
        seen.language = "en"
        seen.rtl = false
        seen.profiles = [
            Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Alex"),
            Profile(hasPin: true, id: "p2", kids: false, main: false, name: "Maya"),
            Profile(hasPin: false, id: "p3", kids: true, main: false, name: "Kids"),
        ]
        seen.active = "p1"
        seen.unreadNotifications = 2

        let heroTile = Tile(images: img("hero"), name: "Signal at Breakwater Point", percent: 42, title: try! TitleKey("movie:101"))
        let rowTiles = [
            Tile(images: img("card1"), name: "Harbor Lights", percent: 65, title: try! TitleKey("movie:102")),
            Tile(images: img("card2"), name: "North Coast", percent: 15, title: try! TitleKey("tv:201")),
            Tile(images: img("card3"), name: "Salt & Signal", percent: 82, title: try! TitleKey("tv:202")),
            Tile(images: img("card4"), name: "Winter Ferry", title: try! TitleKey("movie:103")),
            Tile(images: img("card5"), name: "Beacon Nine", title: try! TitleKey("movie:104")),
        ]
        seen.screen = Screen(
            name: .home,
            sections: [
                Contract.Section(id: "hero", kind: .hero, tiles: [heroTile], title: "Featured"),
                Contract.Section(id: "continue", kind: .continue, tiles: Array(rowTiles.prefix(3)), title: "Continue Watching"),
                Contract.Section(id: "trending", kind: .row, tiles: rowTiles, title: "Trending Now"),
            ],
            ttlS: 60
        )

        // 1. Home across 16:9, 16:10 wide, and compact 820x560 breakpoints with real decoded artwork
        seen.route = RouteTarget(screen: .home, target: .home)
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-home-16x9-1280x720")
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 900), name: "mac-home-16x10-1440x900")
        // Tall enough for the bars under Continue Watching, which the window above ends short of.
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 1240), name: "mac-home-tall-1440x1240")
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 820, height: 560), name: "mac-home-compact-820x560")

        // 2. Title Detail with real artwork, fixed My List wording, episodes, 16:9 More Like This
        let sampleSeason = Season(
            episodes: [
                Episode(images: img("card1"), name: "Low Tide Broadcast", number: 1, overview: "A faint carrier signal breaks through the storm.", percent: 100, runtimeMin: 44),
                Episode(images: img("card2"), name: "The Breakwater Log", number: 2, overview: "Harbor records reveal an unlisted transmitter.", percent: 38, runtimeMin: 48),
            ],
            number: 1
        )
        shell.replies["/v1/titles/tv/201/seasons/1"] = wire(sampleSeason)
        seen.detail = TitleDetail(
            age: AgeMark.with { $0.label = "PG-13"; $0.tone = .yellow },
            images: img("hero"),
            inList: true,
            moreLikeThis: Array(rowTiles.prefix(4)),
            name: "Signal at Breakwater Point",
            overview: "A coastal radio operator uncovers a decades-old maritime broadcast echoing from an abandoned lighthouse station.",
            rating: .up,
            runtimeMin: 48,
            seasons: [SeasonSummary(episodeCount: 8, number: 1), SeasonSummary(episodeCount: 8, number: 2)],
            title: try! TitleKey("tv:201"),
            year: 2026
        )
        seen.route = RouteTarget(target: .title, title: try! TitleKey("tv:201"))
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-title-1280x720")

        // 3. Watch OSD with active styled sidecar subtitle cue, 1.5x speed, 14 subtitle languages, Skip Intro & Next Episode
        let prefs = ProfileSettings.with {
            $0.autoplayNext = true
            $0.autoplayPreviews = false
            $0.subtitleStyle = ["size": "2", "color": "#ffd54f", "background": "black"]
        }
        shell.replies["/v1/profiles/me/settings"] = wire(prefs)
        let subBody = SubtitleBody.with {
            $0.cues = [
                Cue.with { $0.startMs = 40_000; $0.endMs = 50_000; $0.text = "The northern beacon has gone silent." },
                Cue.with { $0.startMs = 42_000; $0.endMs = 48_000; $0.text = "Switch to emergency channel nine." },
            ]
        }
        shell.replies["/v1/subtitles/sub-en-1"] = wire(subBody)
        let arSubBody = SubtitleBody.with {
            $0.cues = [
                Cue.with { $0.startMs = 40_000; $0.endMs = 50_000; $0.text = "توقفت المنارة الشمالية عن الإرسال." },
            ]
        }
        shell.replies["/v1/subtitles/sub-ar-1"] = wire(arSubBody)

        let manyLanguages = [
            ("en", "English"), ("es", "Spanish"), ("fr", "French"), ("de", "German"),
            ("it", "Italian"), ("pt", "Portuguese"), ("ar", "Arabic"), ("he", "Hebrew"),
            ("ja", "Japanese"), ("ko", "Korean"), ("zh", "Chinese"), ("hi", "Hindi"),
            ("tr", "Turkish"), ("pl", "Polish"),
        ].map { code, label in
            SubtitleLanguage.with {
                $0.lang = code
                $0.label = label
                $0.files = code == "en"
                    ? [SubtitleFile.with { $0.id = "sub-en-1" }, SubtitleFile.with { $0.id = "sub-en-2" }]
                    : [SubtitleFile.with { $0.id = "sub-\(code)-1" }]
            }
        }

        seen.positionMs = 45_000
        seen.lengthMs = 2_880_000
        shell.fakePlayer.currentMs = 45_000
        seen.audio = [
            Track(id: "audio:0", label: "English (Stereo)", lang: "en", selected: true),
            Track(id: "audio:1", label: "Spanish", lang: "es", selected: false),
        ]
        seen.text = [Track(id: "text:0", label: "English CC", lang: "en", selected: false)]
        seen.play = PlayView(
            activeSubtitleFile: "sub-en-1",
            episode: EpisodeRef(episode: 2, season: 1),
            nextEpisode: EpisodeRef(episode: 3, season: 1),
            ratePercent: 150,
            state: .playing,
            subtitles: SubtitleList.with { $0.languages = manyLanguages },
            title: try! TitleKey("tv:201"),
            windows: [TimeWindow(endMs: 90_000, kind: .intro, seekToMs: 90_000, startMs: 10_000)]
        )
        seen.route = RouteTarget(target: .watch, title: try! TitleKey("tv:201"))
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-watch-subtitles-1280x720")
        XCTAssertTrue(
            shell.askedPaths.contains("/v1/subtitles/sub-en-1"),
            "SidecarSubtitleOverlay must actually fetch /v1/subtitles/{fileId} on mount (regression guard for empty-Group .task bug)"
        )
        XCTAssertEqual(shell.fakePlayer.lastWordsLook?.size, 2, "MacWatchView must apply ProfileSettings subtitle size to player.wordsLook")
        XCTAssertEqual(shell.fakePlayer.lastWordsLook?.color, "#ffd54f")

        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 820, height: 560), name: "mac-watch-compact-820x560")

        // Arabic RTL sidecar subtitle rendered cleanly inside LTR Watch surface
        seen.play?.activeSubtitleFile = "sub-ar-1"
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-watch-ar-subtitles-1280x720")
        XCTAssertTrue(shell.askedPaths.contains("/v1/subtitles/sub-ar-1"))

        // Render scrollable 14-language tracksPopover directly to confirm bounded scroll container & no clipping
        seen.play?.activeSubtitleFile = "sub-en-1"
        try await renderPNG(
            MacWatchView(shell: shell, seen: seen).tracksPopover.padding(12).background(Back),
            size: CGSize(width: 500, height: 340),
            name: "mac-watch-tracks-14langs"
        )

        // Watch failed error-recovery state
        seen.play?.state = .failed
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-watch-failed-1280x720")

        // 4. Settings signed-in vs accounts-off visitor
        let devList = DeviceList.with {
            $0.devices = [
                DeviceSession.with {
                    $0.`class` = .desktop
                    $0.current = true
                    $0.id = "d1"
                    $0.lastSeenMs = 1_700_000_000_000
                    $0.name = "MacBook Pro"
                },
                DeviceSession.with {
                    $0.`class` = .tv
                    $0.current = false
                    $0.id = "d2"
                    $0.lastSeenMs = 1_699_900_000_000
                    $0.name = "Living Room Apple TV"
                },
            ]
        }
        let acct = Account.with {
            $0.email = "viewer@example.invalid"
            $0.firstName = "Alex"
            $0.id = "u1"
            $0.lastName = "Rivera"
        }
        shell.replies["/v1/devices"] = wire(devList)
        shell.replies["/v1/account"] = wire(acct)
        seen.route = RouteTarget(screen: .settings, target: .screen)
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-settings-signedin-1280x720")

        // Visitor Settings (accounts off, signed out)
        let visitorShell = MacFakeShell()
        visitorShell.seen.brand = "Example"
        visitorShell.seen.server = "http://127.0.0.1:8080"
        visitorShell.seen.accountsRequired = false
        visitorShell.seen.words = enWords
        visitorShell.seen.language = "en"
        visitorShell.seen.route = RouteTarget(screen: .settings, target: .screen)
        try await renderPNG(MacAppView(shell: visitorShell), size: CGSize(width: 1280, height: 720), name: "mac-settings-visitor-1280x720")

        // 5. Accounts-ON Door & Sign-In flows
        let authShell = MacFakeShell()
        authShell.seen.brand = "Example"
        authShell.seen.server = "http://127.0.0.1:8080"
        authShell.seen.accountsRequired = true
        authShell.seen.words = enWords
        authShell.seen.language = "en"
        authShell.seen.route = RouteTarget(target: .start)
        try await renderPNG(MacAppView(shell: authShell), size: CGSize(width: 1280, height: 720), name: "mac-door-1280x720")
        authShell.seen.route = RouteTarget(target: .signIn)
        try await renderPNG(MacAppView(shell: authShell), size: CGSize(width: 1280, height: 720), name: "mac-signin-1280x720")

        // 6. Arabic RTL Home using real strings/ar.json (text_scale=1.15, Arabic digits)
        seen.words = arWords
        seen.language = "ar"
        seen.rtl = true
        seen.route = RouteTarget(screen: .home, target: .home)
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 720), name: "mac-home-rtl-ar-1280x720")

        // 7. Long-string stress test at compact width
        seen.words = enWords
        seen.language = "en"
        seen.rtl = false
        let longHero = Tile(
            images: img("hero"),
            name: "The Extraordinarily Long Maritime Signal Broadcast Across the Northern Breakwater Station",
            percent: 78,
            title: try! TitleKey("movie:999")
        )
        let longRow = [
            Tile(images: img("card1"), name: "A Very Long Documentary Title About Coastal Radio Engineering", percent: 50, title: try! TitleKey("movie:998")),
            Tile(images: img("card2"), name: "Unusually Lengthy Drama Series Season Two Finale Special", percent: 25, title: try! TitleKey("tv:997")),
            Tile(images: img("card3"), name: "Short Title", title: try! TitleKey("movie:996")),
        ]
        seen.screen = Screen(
            name: .home,
            sections: [
                Contract.Section(id: "hero", kind: .hero, tiles: [longHero], title: "Featured"),
                Contract.Section(id: "long", kind: .row, tiles: longRow, title: "Recently Added Documentaries and Independent International Feature Films"),
            ],
            ttlS: 60
        )
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 900, height: 640), name: "mac-home-longstrings-900x640")

        XCTAssertEqual(seen.profiles.count, 3)
    }

    func testSidecarCueOverlappingStyleRtlAndWatchOffers() throws {
        XCTAssertEqual(
            playbackRates.map(playbackRateLabel),
            ["0.5x", "0.75x", "1.0x", "1.25x", "1.5x", "2.0x"]
        )

        // Overlapping cues: cue 1 covers 1000..5000 while cue 2 covers 2000..3000.
        // At 3500, binary search on endMs would drop cue 1; linear active-cue scan keeps it.
        let overlapping = [
            Cue.with { $0.startMs = 1_000; $0.endMs = 5_000; $0.text = "First speaker" },
            Cue.with { $0.startMs = 2_000; $0.endMs = 3_000; $0.text = "Second speaker" },
            Cue.with { $0.startMs = 8_000; $0.endMs = 9_500; $0.text = "Third line" },
        ]
        XCTAssertNil(activeCueText(in: [], at: 1_500))
        XCTAssertNil(activeCueText(in: overlapping, at: -100))
        XCTAssertNil(activeCueText(in: overlapping, at: 999))
        XCTAssertEqual(activeCueText(in: overlapping, at: 1_500), "First speaker")
        XCTAssertEqual(activeCueText(in: overlapping, at: 2_500), "First speaker\nSecond speaker")
        XCTAssertEqual(activeCueText(in: overlapping, at: 3_500), "First speaker")
        XCTAssertNil(activeCueText(in: overlapping, at: 5_001))
        XCTAssertEqual(activeCueText(in: overlapping, at: 8_500), "Third line")

        // Subtitle style config parsing & scaling
        let largeYellow = SubtitleStyleConfig(from: ["size": "2", "color": "#ffd54f", "background": "black"])
        XCTAssertEqual(largeYellow.sizeIndex, 2)
        XCTAssertEqual(largeYellow.fontScale, 1.3)
        XCTAssertTrue(largeYellow.hasSolidBackground)

        let smallDefault = SubtitleStyleConfig(from: ["size": "0"])
        XCTAssertEqual(smallDefault.fontScale, 0.8)
        XCTAssertFalse(smallDefault.hasSolidBackground)

        // RTL language detection for sidecar subtitles inside LTR player
        XCTAssertTrue(isSubtitleLanguageRTL("ar"))
        XCTAssertTrue(isSubtitleLanguageRTL("ar-SA"))
        XCTAssertTrue(isSubtitleLanguageRTL("he"))
        XCTAssertTrue(isSubtitleLanguageRTL("fa"))
        XCTAssertTrue(isSubtitleLanguageRTL("ur"))
        XCTAssertFalse(isSubtitleLanguageRTL("en"))
        XCTAssertFalse(isSubtitleLanguageRTL(nil))

        // Mac Watch skip/credits offers
        let play = PlayView(
            episode: EpisodeRef(episode: 2, season: 1),
            nextEpisode: EpisodeRef(episode: 3, season: 1),
            ratePercent: 125,
            state: .playing,
            title: try TitleKey("tv:42"),
            windows: [
                TimeWindow(endMs: 25_000, kind: .recap, startMs: 5_000),
                TimeWindow(endMs: 90_000, kind: .intro, seekToMs: 92_000, startMs: 30_000),
                TimeWindow(endMs: 1_260_000, kind: .credits, startMs: 1_200_000),
            ]
        )
        XCTAssertNil(activeMacWatchOffer(play: play, positionMs: 4_000))
        XCTAssertEqual(activeMacWatchOffer(play: play, positionMs: 10_000), .skipRecap(25_000))
        XCTAssertEqual(activeMacWatchOffer(play: play, positionMs: 45_000), .skipIntro(92_000))
        XCTAssertEqual(activeMacWatchOffer(play: play, positionMs: 1_210_000), .nextEpisode("/watch/tv/42/1/3"))

        var failedPlay = play
        failedPlay.state = .failed
        XCTAssertNil(activeMacWatchOffer(play: failedPlay, positionMs: 45_000))
    }

    @MainActor
    func testMacAddressFormattingScreenMatchAndTrackFormatting() throws {
        // Core expects hyphen for /title/{kind}-{id} and slash for /watch/{kind}/{id}.
        let film = try TitleKey("movie:123")
        let series = try TitleKey("tv:456")
        XCTAssertEqual(macTitleAddress(film), "/title/movie-123")
        XCTAssertEqual(macTitleAddress(series), "/title/tv-456")
        XCTAssertEqual(macWatchAddress(film), "/watch/movie/123")
        XCTAssertEqual(macWatchAddress(series), "/watch/tv/456")

        // macScreenHere must reject stale screens from another tab, genre, or profile.
        let seen = Seen()
        seen.route = RouteTarget.with {
            $0.target = .screen
            $0.screen = .films
        }
        seen.screen = Screen.with { $0.name = .home }
        XCTAssertFalse(macScreenHere(seen), "Home screen must not be shown on Films route")
        seen.screen = Screen.with { $0.name = .films }
        XCTAssertTrue(macScreenHere(seen))

        seen.active = "p1"
        seen.route = RouteTarget.with {
            $0.target = .screen
            $0.screen = .genre
            $0.genre = "35"
        }
        seen.setScreen(
            Screen.with { $0.name = .genre },
            origin: ScreenOrigin(path: "/v1/screens/genre?genre=18", profile: "p1")
        )
        XCTAssertFalse(macScreenHere(seen), "Drama body must not match Comedy route")
        seen.setScreen(
            Screen.with { $0.name = .genre },
            origin: ScreenOrigin(path: "/v1/screens/genre?genre=35", profile: "p2")
        )
        XCTAssertFalse(macScreenHere(seen), "Another profile's body must not match active profile")
        seen.setScreen(
            Screen.with { $0.name = .genre },
            origin: ScreenOrigin(path: "/v1/screens/genre?genre=35", profile: "p1")
        )
        XCTAssertTrue(macScreenHere(seen))

        // Track deduplication prefers selected track per language and localizes language codes.
        let t1 = Track.with { $0.id = "audio:0"; $0.lang = "en"; $0.label = "English Stereo"; $0.selected = false }
        let t2 = Track.with { $0.id = "audio:1"; $0.lang = "en"; $0.label = "English 5.1"; $0.selected = true }
        let t3 = Track.with { $0.id = "audio:2"; $0.lang = "es"; $0.label = "Spanish"; $0.selected = false }
        let tUnd = Track.with { $0.id = "audio:3"; $0.lang = "und"; $0.label = "Original Track"; $0.selected = false }
        let deduped = macUniqueTracks([t1, t2, t3])
        XCTAssertEqual(deduped.map(\.id), ["audio:1", "audio:2"])
        XCTAssertEqual(macTrackName(t2, "en"), "English")
        XCTAssertEqual(macTrackName(t3, "en"), "Spanish")
        XCTAssertEqual(macTrackName(tUnd, "en"), "Original Track")

        let unnamed = Track.with { $0.id = "audio:4"; $0.lang = "und"; $0.label = " Unknown " }
        XCTAssertEqual(macTrackName(unnamed, "en"), "Original")
        XCTAssertEqual(macTrackName(unnamed, "ar", fallback: "الصوت"), "الصوت")

        let hello = Hello.with { $0.limits.profilesMax = 3 }
        XCTAssertTrue(macCanAddProfile(count: 2, hello: hello))
        XCTAssertFalse(macCanAddProfile(count: 3, hello: hello))
        XCTAssertFalse(macCanAddProfile(count: 5, hello: nil))

        // Relative /avatars/... paths must resolve against seen.server for UrlPictures.
        XCTAssertEqual(
            resolveAvatarURL("/avatars/orange.webp", server: "http://127.0.0.1:18084/"),
            "http://127.0.0.1:18084/avatars/orange.webp"
        )
        XCTAssertEqual(
            resolveAvatarURL("https://cdn.example/a.webp", server: "http://127.0.0.1:18084"),
            "https://cdn.example/a.webp"
        )
        XCTAssertNil(resolveAvatarURL("", server: "http://127.0.0.1:18084"))
    }

    // MARK: Maturity ticket

    private func contrast(_ a: UInt32, _ b: UInt32) -> Double {
        func light(_ rgb: UInt32) -> Double {
            let parts = [16, 8, 0].map { shift -> Double in
                let share = Double((rgb >> UInt32(shift)) & 0xFF) / 255
                return share <= 0.04045 ? share / 12.92 : pow((share + 0.055) / 1.055, 2.4)
            }
            return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]
        }
        let (one, two) = (light(a), light(b))
        return (max(one, two) + 0.05) / (min(one, two) + 0.05)
    }

    private func mark(_ label: String, _ tone: AgeTone = .unspecified) -> AgeMark {
        AgeMark.with { $0.label = label; $0.tone = tone }
    }

    func testEveryTicketColourReadsAndTheServersToneWins() {
        XCTAssertEqual(AgeInk.allCases.count, 8)
        XCTAssertEqual(Set(AgeInk.allCases.map(\.fill)).count, 8, "two tones share one colour")
        for tone in AgeInk.allCases {
            XCTAssertGreaterThanOrEqual(contrast(tone.fill, tone.ink), 4.5, "\(tone) cannot be read")
        }

        let tones: [(AgeTone, AgeInk)] = [
            (.green, .green), (.yellow, .yellow), (.orange, .orange), (.pink, .pink),
            (.red, .red), (.darkRed, .darkRed), (.blue, .blue), (.grey, .grey),
        ]
        for (tone, ink) in tones {
            // A label that would be another colour on its own, so only the tone can give the answer.
            XCTAssertEqual(AgeInk.of(mark(ink == .green ? "18" : "U", tone)), ink)
        }

        let labels: [(String, AgeInk)] = [
            ("U", .green), ("All", .green), ("TV-Y7", .yellow), ("8+", .yellow),
            ("PG-13", .orange), ("12+", .orange), ("15", .pink), ("15+", .pink),
            ("TV-MA", .red), ("18+", .red), ("NC-17", .darkRed), ("R18", .blue),
            ("NR", .grey), ("FSK 16", .grey), ("", .grey),
        ]
        for (label, ink) in labels { XCTAssertEqual(AgeInk.of(mark(label)), ink, label) }

        // Exact Catalogue A five-tier colors matching Web (`age.rs`) and Desktop (`main.rs`).
        let catalogueA: [(String, UInt32, UInt32)] = [
            ("All", 0x00A826, 0x0B0B0C),
            ("8+", 0xF5A800, 0x0B0B0C),
            ("12+", 0xF05A1A, 0x0B0B0C),
            ("15+", 0xEB287F, 0x0B0B0C),
            ("18+", 0xDC1420, 0xFFFFFF),
        ]
        for (label, fill, fg) in catalogueA {
            let pair = AgeInk.of(mark(label))
            XCTAssertEqual(pair.fill, fill, "\(label) fill")
            XCTAssertEqual(pair.ink, fg, "\(label) ink")
        }
    }

    @MainActor
    private func drawnTicket(_ label: String, rtl: Bool, size: CGFloat = 20) throws -> NSBitmapImageRep {
        let renderer = ImageRenderer(
            content: AgeTicket(mark(label, .orange), size: size)
                .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
        )
        renderer.scale = 2
        return NSBitmapImageRep(cgImage: try XCTUnwrap(renderer.cgImage))
    }

    @MainActor
    func testTicketIsNotchedOnBothSidesAndReadsLeftToRightEverywhere() throws {
        let ticket = try drawnTicket("12+", rtl: false)
        let (wide, high) = (ticket.pixelsWide, ticket.pixelsHigh)
        let em = 20 * BrandFont.scale
        XCTAssertEqual(CGFloat(high) / 2, em * 1.7, accuracy: 1)
        XCTAssertGreaterThanOrEqual(CGFloat(wide) / 2, em * 2.4 - 1)

        func alpha(_ x: Int, _ y: Int) -> CGFloat { ticket.colorAt(x: x, y: y)?.alphaComponent ?? -1 }
        for x in [3, wide - 4] {
            XCTAssertLessThan(alpha(x, high / 2), 0.05, "what is behind the ticket does not show through its notch")
            XCTAssertGreaterThan(alpha(x, high / 5), 0.95)
            XCTAssertGreaterThan(alpha(x, high * 4 / 5), 0.95)
        }
        // Drawn into a plain sRGB page, because a colour read off a bitmap is given in another space.
        let page = try XCTUnwrap(CGContext(
            data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4,
            space: try XCTUnwrap(CGColorSpace(name: CGColorSpace.sRGB)), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        page.draw(try XCTUnwrap(ticket.cgImage), in: CGRect(x: 0, y: 0, width: wide, height: high))
        let bytes = try XCTUnwrap(page.data).assumingMemoryBound(to: UInt8.self)
        let spot = (high / 5) * wide * 4 + 14 * 4
        for (at, wanted) in [0xF0, 0x5A, 0x1A].enumerated() {
            XCTAssertEqual(Int(bytes[spot + at]), wanted, accuracy: 2, "the ticket is not the colour it was given")
        }
        XCTAssertEqual(AgeTicket.notchOf(11), 0, "a notch too small to read is still cut")
        XCTAssertEqual(AgeTicket.notchOf(20), 5.6, accuracy: 0.001)

        let other = try drawnTicket("12+", rtl: true)
        XCTAssertEqual(ticket.tiffRepresentation, other.tiffRepresentation, "the ticket is turned round on a page that runs right to left")
        XCTAssertNotEqual(ticket.tiffRepresentation, try drawnTicket("+12", rtl: false).tiffRepresentation)
    }

    func testTheTicketOverPlaybackIsTheRatingOfWhatIsPlaying() throws {
        let playing = try TitleKey("tv:201")
        let play = PlayView.with { $0.title = playing }
        let own = TitleDetail.with { $0.title = playing; $0.age = mark("15", .pink) }
        var other = own
        other.title = try TitleKey("tv:999")
        var bare = own
        bare.clearAge()

        XCTAssertEqual(macAgeMark(own, playing: play)?.label, "15")
        XCTAssertNil(macAgeMark(other, playing: play), "the rating of a title that is not playing")
        XCTAssertNil(macAgeMark(bare, playing: play))
        XCTAssertNil(macAgeMark(own, playing: nil))

        // Before TitleDetail arrives, an active ageCard window still yields a ticket without
        // borrowing another title's rating.
        var playWithCard = play
        playWithCard.windows = [TimeWindow.with {
            $0.kind = .ageCard
            $0.startMs = 0
            $0.endMs = 5_000
            $0.text = "16+"
        }]
        XCTAssertEqual(macAgeMark(nil, playing: playWithCard, positionMs: 1_000)?.label, "16+")
        XCTAssertEqual(macAgeMark(other, playing: playWithCard, positionMs: 1_000)?.label, "16+")
        XCTAssertEqual(macAgeMark(own, playing: playWithCard, positionMs: 1_000)?.tone, .pink)
        XCTAssertNil(macAgeMark(nil, playing: playWithCard, positionMs: 5_000))
    }

    // MARK: Pages

    @MainActor
    private func hosted<V: SwiftUI.View>(_ view: V, _ size: CGSize) -> NSWindow {
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: .darkAqua)
        window.contentView = NSHostingView(rootView: view.frame(width: size.width, height: size.height))
        window.display()
        return window
    }

    @MainActor
    private func until(_ seconds: Double = 3, _ met: () -> Bool) async throws -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while Date() < end {
            if met() { return true }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        return met()
    }

    /// Two series share a season 1. The first one's answer arrives after the viewer has opened the
    /// second, while the page is on "season 1" of both.
    @MainActor
    func testALateSeasonOfTheTitleBeforeIsNotDrawnUnderTheNext() async throws {
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.words = try Self.loadStrings("en")
        seen.language = "en"
        let (first, second) = (try TitleKey("tv:1"), try TitleKey("tv:2"))
        let (firstPath, secondPath) = ("/v1/titles/tv/1/seasons/1", "/v1/titles/tv/2/seasons/1")
        func season(_ picture: String) -> Data {
            wire(Season(episodes: [Episode(images: img(picture, role: .still), name: picture, number: 1)], number: 1))
        }
        func detail(_ title: TitleKey) -> TitleDetail {
            TitleDetail(name: title.rawValue, seasons: [SeasonSummary(episodeCount: 1, number: 1)], title: title)
        }
        shell.replies = [firstPath: season("late"), secondPath: season("own")]
        shell.slow = [firstPath, secondPath]

        seen.route = RouteTarget(target: .title, title: first)
        seen.detail = detail(first)
        let window = hosted(MacTitleView(shell: shell, seen: seen), CGSize(width: 1280, height: 1400))
        defer { window.orderOut(nil) }
        let firstAsked = try await until { shell.isWaiting(firstPath) }
        XCTAssertTrue(firstAsked)

        seen.route = RouteTarget(target: .title, title: second)
        seen.detail = detail(second)
        let secondAsked = try await until { shell.isWaiting(secondPath) }
        XCTAssertTrue(secondAsked)

        shell.release(firstPath)
        try await Task.sleep(nanoseconds: 400_000_000)
        XCTAssertFalse(shell.shown.asked.contains("fixture://late"), "the last title's episodes were drawn under this one")

        shell.release(secondPath)
        let drew = try await until { shell.shown.asked.contains("fixture://own") }
        XCTAssertTrue(drew, "this title's own episodes were never drawn, so the check above means nothing")
        XCTAssertFalse(shell.shown.asked.contains("fixture://late"))
    }

    @MainActor
    func testAnEmptySearchShowsWhatTheServerRecommends() async throws {
        let shell = MacFakeShell()
        shell.seen.words = try Self.loadStrings("en")
        shell.seen.language = "en"
        func page(_ name: ScreenName, _ cards: ClosedRange<Int>) throws -> Screen {
            let tiles = try cards.map { card in
                Tile(images: img("card\(card)"), name: "Film \(card)", tags: ["Drama"], title: try TitleKey("movie:\(card)"))
            }
            return Screen(name: name, sections: [Contract.Section(id: "recommended", kind: .grid, tiles: tiles, title: "Recommended")], ttlS: 60)
        }
        shell.replies["/v1/screens/search"] = wire(try page(.search, 1...5))
        shell.replies["/v1/screens/home"] = wire(try page(.home, 6...6))
        try await renderPNG(MacSearchView(shell: shell, seen: shell.seen, search: MacSearch()).background(Back), size: CGSize(width: 1280, height: 720), name: "mac-search-recommended-1280x720")
        for card in 1...5 {
            XCTAssertTrue(shell.shown.asked.contains("fixture://card\(card)"), "card \(card) was never drawn")
        }
        XCTAssertFalse(shell.shown.asked.contains("fixture://card6"), "a title was borrowed from Home")
    }

    /// A visitor at the sign-in pages, with the numbers this service gives.
    @MainActor
    private func visitor(_ language: String = "en", at target: Target = .signIn) throws -> MacFakeShell {
        let shell = MacFakeShell()
        shell.seen.brand = "Cinema"
        shell.seen.accountsRequired = true
        shell.seen.words = try Self.loadStrings(language)
        shell.seen.language = language
        shell.seen.rtl = language == "ar"
        shell.seen.limits = Limits.with { $0.codeDigits = 4; $0.codeValidS = 900; $0.passwordMin = 8 }
        shell.seen.route = RouteTarget(target: target)
        return shell
    }

    @MainActor
    private func signIn(_ shell: MacFakeShell, _ page: MacSignInPage, email: String = "ada@example.com") -> some SwiftUI.View {
        MacSignInView(shell: shell, seen: shell.seen, email: .constant(email), opens: page)
            .environment(\.layoutDirection, shell.seen.rtl ? .rightToLeft : .leftToRight)
            .preferredColorScheme(.dark)
    }

    /// Stands a page in a window of its own while `check` runs, then takes it away.
    @MainActor
    private func standing<V: SwiftUI.View>(_ view: V, _ check: (NSView) async throws -> Void) async throws {
        let hosting = NSHostingView(rootView: view.frame(width: 1280, height: 800))
        hosting.frame = NSRect(x: 0, y: 0, width: 1280, height: 800)
        let window = NSWindow(contentRect: hosting.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = hosting
        window.orderBack(nil)
        try await Task.sleep(nanoseconds: 200_000_000)
        try await check(hosting)
        window.contentView = nil
        window.orderOut(nil)
        try await Task.sleep(nanoseconds: 100_000_000)
    }

    /// What each line to type in tells the system it is for, which is what AutoFill reads.
    @MainActor
    private func kinds(_ view: NSView) -> [NSTextContentType] {
        ((view as? NSTextField)?.contentType.map { [$0] } ?? []) + view.subviews.flatMap(kinds)
    }

    @MainActor
    private func step(_ step: AccountStep, _ state: AccountStepState, resendIn: UInt32? = nil) -> AccountStepView {
        .with {
            $0.step = step
            $0.state = state
            if let resendIn { $0.resendIn = resendIn }
        }
    }

    /// The arrow climbs one page at a time, and only the first page leaves the profile.
    func testTheArrowOfAProfileGoesUpOnePageAtATime() {
        XCTAssertNil(MacProfilePage.all.up)
        XCTAssertEqual(MacProfilePage.icon.up, .edit)
        for page in [MacProfilePage.edit, .language, .password, .pin, .pinAgain] {
            XCTAssertEqual(page.up, .all, "\(page)")
        }
    }

    func testAProfileSaveSendsWhatWasChangedAndNothingElse() throws {
        var ada = Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ada")
        ada.avatar = "/avatars/orange.webp"
        XCTAssertNil(macProfileChange(ada, name: " Ada ", avatar: ada.avatar))
        XCTAssertNil(macProfileChange(ada, name: "Ada", avatar: ""))
        let named = try XCTUnwrap(macProfileChange(ada, name: " Grace ", avatar: ada.avatar))
        XCTAssertEqual(named.name, "Grace")
        XCTAssertFalse(named.hasAvatar || named.hasKids || named.hasLanguage)
        let dressed = try XCTUnwrap(macProfileChange(ada, name: "Ada", avatar: "/avatars/sky.webp"))
        XCTAssertEqual(dressed.avatar, "/avatars/sky.webp")
        XCTAssertFalse(dressed.hasName)
    }

    /// A pencil opens that profile's own page, which reads what it draws and changes nothing.
    @MainActor
    func testAProfileHasAPageOfItsOwn() async throws {
        let pages: [(MacProfilePage, String)] = [
            (.all, "all"), (.edit, "edit"), (.icon, "icon"), (.language, "language"), (.password, "password"), (.pin, "pin"),
        ]
        for (language, size) in [("en", CGSize(width: 1440, height: 900)), ("ar", CGSize(width: 1440, height: 900)),
                                 ("de", CGSize(width: 820, height: 640))] {
            for (page, name) in pages where language == "en" || page == .all {
                let shell = try visitor(language)
                var leo = Profile(hasPin: false, id: "p2", kids: false, main: false, name: "Leo")
                leo.avatar = "/avatars/violet.webp"
                leo.language = "de"
                shell.seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ada"), leo]
                shell.replies["/v1/profiles/p2/limits"] = try ProfileLimits.with { $0.ageRating = "18" }.serializedData()
                shell.replies["/v1/languages"] = try LanguageList.with { list in
                    list.languages = [("en", "English"), ("de", "Deutsch"), ("ar", "العربية")].map { code, name in
                        Language.with { $0.code = code; $0.name = name }
                    }
                }.serializedData()
                shell.replies["/v1/profiles/p2/avatars"] = try AvatarSets.with { all in
                    all.sets = [AvatarSet.with { set in
                        set.name = "Fuzzy"
                        set.pictures = ["orange", "sky", "violet", "lime"].map { look in
                            AvatarPicture.with { $0.name = look; $0.path = "/avatars/\(look).webp" }
                        }
                    }]
                }.serializedData()
                let view = MacProfileSettings(shell: shell, seen: shell.seen, person: leo, leave: {}, page: page)
                    .environment(\.layoutDirection, shell.seen.rtl ? .rightToLeft : .leftToRight)
                try await renderPNG(view, size: size, name: "profile-\(name)-\(language)-\(Int(size.width))")
                XCTAssertEqual(Set(shell.askedPaths), ["/v1/profiles/p2/avatars", "/v1/profiles/p2/limits", "/v1/languages"])
                XCTAssertEqual(shell.sent, [], "opening \(name) changed something")
            }
        }
    }

    @MainActor
    func testEverySignInPageIsDrawn() async throws {
        let pages: [(MacSignInPage, String)] = [
            (.password, "password"), (.code, "code"), (.phone, "phone"),
            (.signUp, "sign-up"), (.recover, "recover"), (.newPassword, "new-password"),
        ]
        for (language, size) in [("en", CGSize(width: 1440, height: 900)), ("en", CGSize(width: 820, height: 560)),
                                 ("ar", CGSize(width: 1440, height: 900)), ("de", CGSize(width: 1440, height: 900))] {
            for (page, name) in pages {
                let shell = try visitor(language)
                shell.seen.device = .with {
                    $0.state = .waiting
                    $0.userCode = "KTRWHMXB"
                    $0.verificationUriComplete = "https://streams.example/activate?code=KTRWHMXB"
                }
                try await renderPNG(signIn(shell, page), size: size, name: "sign-in-\(name)-\(language)-\(Int(size.width))")
            }
        }
        let shell = try visitor()
        shell.seen.account = step(.signIn, .failed)
        shell.seen.notice = shell.seen.say("error.sign_in")
        let view = signIn(shell, .password)
        Task { @MainActor in
            try await Task.sleep(nanoseconds: 150_000_000)
            shell.seen.notices += 1
        }
        try await renderPNG(view, size: CGSize(width: 1440, height: 900), name: "sign-in-refused-en-1440")
    }

    @MainActor
    func testOnlyThePhonePageAsksForAPhoneCodeAndLeavingItStops() async throws {
        for page in [MacSignInPage.password, .code, .signUp, .recover, .newPassword] {
            let shell = try visitor()
            try await standing(signIn(shell, page)) { _ in }
            XCTAssertEqual(shell.actions, [], "\(page) asked the core for something before a press")
        }
        let shell = try visitor()
        try await standing(signIn(shell, .phone)) { _ in
            XCTAssertEqual(shell.actions, [.deviceSignIn(ActionDeviceSignIn(deviceName: "Mac"))])
        }
        XCTAssertEqual(shell.actions.last, .deviceSignInStop(ActionDeviceSignInStop()))
        XCTAssertEqual(shell.actions.count, 2)
    }

    @MainActor
    func testAPageMovesOnOnlyWhenTheCoreSaysACodeIsOnItsWay() async throws {
        for (opens, asks, lands) in [
            (MacSignInPage.password, AccountStep.sendCode, [NSTextContentType.oneTimeCode]),
            (.recover, .startRecovery, [.oneTimeCode, .newPassword]),
        ] {
            let shell = try visitor()
            try await standing(signIn(shell, opens)) { page in
                let before = kinds(page)
                XCTAssertFalse(before.contains(.oneTimeCode))
                for state in [AccountStepState.sending, .failed] {
                    shell.seen.account = step(asks, state)
                    try await Task.sleep(nanoseconds: 150_000_000)
                    XCTAssertEqual(kinds(page), before, "\(asks) \(state) turned the page")
                }
                shell.seen.account = step(asks, .done, resendIn: 30)
                try await Task.sleep(nanoseconds: 250_000_000)
                XCTAssertEqual(kinds(page), lands)
            }
        }
    }

    @MainActor
    func testEveryLineSaysWhatItIsForSoAutoFillCanHelp() async throws {
        for (page, wanted) in [
            (MacSignInPage.password, [NSTextContentType.username, .password]),
            (.code, [.oneTimeCode]),
            (.signUp, [.username, .name, .newPassword]),
            (.recover, [.username]),
            (.newPassword, [.oneTimeCode, .newPassword]),
        ] {
            try await standing(signIn(try visitor(), page)) { XCTAssertEqual(kinds($0), wanted, "\(page)") }
        }
    }

    @MainActor
    func testACodeIsReadInHalvesAndNoPageOfSigningInSaysServer() throws {
        XCTAssertEqual(inHalves("KTRWHMXB"), "KTRW\u{00A0}HMXB")
        XCTAssertEqual(inHalves("KTRW-HMXB"), "KTRW\u{00A0}HMXB")
        XCTAssertEqual(inHalves("1234"), "1234")
        XCTAssertEqual(inHalves(""), "")
        let words = try Self.loadStrings("en")
        for (key, word) in words where ["door.", "signin.", "signup.", "recover.", "profiles."].contains(where: key.hasPrefix) {
            XCTAssertFalse(word.lowercased().contains("server"), "\(key): \(word)")
        }
    }

    @MainActor
    func testTheDoorHangsOnlyPicturesThatArrive() async throws {
        func title(_ key: String, _ urls: [(ImageRole, String)]) throws -> TitleDetail {
            TitleDetail(images: urls.map { Contract.Image(role: $0.0, url: $0.1) }, name: key, title: try TitleKey(key))
        }
        let titles = [
            try title("tv:1", [(.poster, "p"), (.backdrop, "fixture://card1"), (.still, "fixture://card2")]),
            try title("movie:2", [(.backdrop, "fixture://card3"), (.backdrop, "fixture://card1")]),
            try title("movie:3", [(.logo, "l")]),
            try title("movie:4", [(.backdrop, "fixture://card4")]),
            try title("movie:5", [(.backdrop, "fixture://card5"), (.still, "fixture://gone")]),
        ]
        XCTAssertEqual(
            macDoorPictures(titles),
            ["card1", "card3", "card4", "card5", "card2", "gone"].map { "fixture://\($0)" },
            "one from each title before a second from any, no poster, none twice"
        )
        XCTAssertEqual(macDoorPictures(titles, limit: 3).count, 3)

        for language in ["en", "ar"] {
            let shell = MacFakeShell()
            shell.seen.brand = "Example"
            shell.seen.accountsRequired = true
            shell.seen.words = try Self.loadStrings(language)
            shell.seen.language = language
            shell.seen.rtl = language == "ar"
            shell.seen.route = RouteTarget(target: .start)
            shell.replies["/v1/public/trending"] = wire(PublicTitles.with { $0.titles = titles })
            try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 900), name: "mac-door-wall-\(language)-1440x900")
            XCTAssertTrue(shell.shown.asked.contains("fixture://card5"))
        }
    }

    /// The same examples `apps/web/src/surfaces/glow.rs` is held to; the desktop painter carries this rule word for word.
    func testAPictureLightsThePageQuietly() throws {
        for (colour, want) in [([0.6, 0.4, 0.2], [71, 57, 44]), ([0.1, 0.2, 0.8], [54, 58, 86]), ([0.5, 0.5, 0.5], [60, 60, 60]),
                               ([0.05, 0.02, 0.01], [28, 23, 21]), ([0, 0, 0], [0, 0, 0])] {
            let got = artGlowLit(colour)
            XCTAssertEqual([got.red, got.green, got.blue], want, "\(colour)")
        }
        let blue: [UInt8] = [0, 0, 255, 255], grey: [UInt8] = [200, 200, 200, 255]
        let mostlyGrey = try XCTUnwrap(artGlow(Array(repeatElement(blue, count: 3).joined()) + Array(repeatElement(grey, count: 9).joined())))
        XCTAssertGreaterThan(mostlyGrey.blue, mostlyGrey.red, "the one colour in a grey picture is the one it lends")
        let plain = try XCTUnwrap(artGlow(grey))
        XCTAssertEqual(plain.red, plain.blue)
        XCTAssertNil(artGlow([]))
    }

    @MainActor
    func testBrowseHeroKeepsBothTicketNotches() throws {
        for scale: CGFloat in [0.8, 1, 1.12, 1.4] {
            let size = MacBrowseLayout.heroTicketSize(for: scale)
            XCTAssertGreaterThanOrEqual(size, AgeTicket.notchFrom)
            XCTAssertGreaterThan(AgeTicket.notchOf(size * scale), 0)
        }

        let size = MacBrowseLayout.heroTicketSize(for: BrandFont.scale)
        let ticket = try drawnTicket("12", rtl: false, size: size)
        for x in [3, ticket.pixelsWide - 4] {
            let middle = try XCTUnwrap(ticket.colorAt(x: x, y: ticket.pixelsHigh / 2))
            let shoulder = try XCTUnwrap(ticket.colorAt(x: x, y: ticket.pixelsHigh / 5))
            XCTAssertLessThan(middle.alphaComponent, 0.05)
            XCTAssertGreaterThan(shoulder.alphaComponent, 0.95)
        }
    }

    @MainActor
    func testBrowseIsLaidOutAsTheWebIs() throws {
        for (page, count) in [(CGSize(width: 1920, height: 1080), 7.0), (CGSize(width: 1600, height: 900), 6.0),
                              (CGSize(width: 1440, height: 900), 5.0), (CGSize(width: 1280, height: 720), 5.0),
                              (CGSize(width: 960, height: 560), 4.0)] {
            let layout = MacBrowseLayout(page: page)
            let span = count * layout.tile.width + (count - 1) * layout.gap
            XCTAssertEqual(span, layout.hero.width, accuracy: 0.01)
            XCTAssertEqual(span + 2 * layout.margin, page.width, accuracy: 0.01)
            XCTAssertEqual(layout.tile.height / layout.tile.width, 0.5614, accuracy: 0.0001)
            // The next tile shows in the margin, and the first row is announced under the hero.
            XCTAssertGreaterThan(layout.margin, layout.gap)
            if layout.heroMost > 360 {
                let row = macChromeHeight + layout.heroTop + layout.hero.height + layout.heroFoot
                XCTAssertLessThanOrEqual(row + layout.rowName.high + 78, page.height + 0.01)
            }
        }

        // The numbers are the style sheet's own.
        let css = try String(contentsOf: Self.repoRoot().appendingPathComponent("apps/web/style.css"), encoding: .utf8)
        for (page, edge, across) in [(960.0, 36.0, 4), (1280.0, 48.0, 5), (1600.0, 60.0, 6), (1920.0, 60.0, 7)] {
            let layout = MacBrowseLayout(page: CGSize(width: page, height: 1000))
            XCTAssertEqual(layout.margin, edge)
            XCTAssertEqual(layout.across, across)
            XCTAssertTrue(css.contains("@media (min-width: \(Int(page))px) { :root { --tile-across: \(across); } }"))
        }
        for said in ["@media (min-width: 600px) { :root { --edge: 36px; } }", "@media (min-width: 1280px) { :root { --edge: 48px; } }",
                     "@media (min-width: 1600px) { :root { --edge: 60px; } }", "aspect-ratio: 1616 / 741", "aspect-ratio: 1 / 0.5614",
                     "--over-picture: rgb(128 128 128 / 40%)", "--over-picture-strong: rgb(128 128 128 / 60%)",
                     "--hero-top: 6px; --hero-foot: 26px; --hero-in: 36px; --row-name: 23px",
                     "--hero-top: 8px; --hero-foot: 36px; --row-name: 30.5px"] {
            XCTAssertTrue(css.contains(said), said)
        }
    }

    /// A search has its own number of titles across and its own line of suggestions, as the web has.
    @MainActor
    func testSearchIsLaidOutAsTheWebIs() throws {
        let css = try String(contentsOf: Self.repoRoot().appendingPathComponent("apps/web/style.css"), encoding: .utf8)
        for wide: CGFloat in [960, 1280, 1920] {
            let found = MacBrowseLayout(page: CGSize(width: wide, height: 1000)).found
            XCTAssertTrue(css.contains("@media (min-width: \(Int(wide))px) { :root { --found-across: \(found.across); --found-between: \(Int(found.between))px; } }"))
        }
        XCTAssertEqual(MacBrowseLayout(page: CGSize(width: 1722, height: 1000)).found.across, 5)
        XCTAssertEqual(macTurned([0...200, 216...416], wide: 332, on: true), 1)
        XCTAssertNil(macTurned([0...200], wide: 332, on: true))
        XCTAssertEqual(macTurned([-300 ... -100, -84 ... 116, 132...332], wide: 332, on: false), 1)
    }

    /// The capsule stands in the middle, gives way to what is beside it, and squeezes last.
    func testTheCapsuleKeepsClearOfBothEnds() {
        let words: [CGFloat] = [44, 46, 38, 106, 50, 86]
        let roomy = MacCapsule(words: words, wide: 1440, from: 237, to: 1200)
        XCTAssertEqual(roomy.left + (roomy.wides.reduce(0, +) + 22) / 2, 720, accuracy: 0.01)
        XCTAssertEqual(roomy.wides, words.map { $0 + 40 })
        let tight = MacCapsule(words: words, wide: 960, from: 237, to: 790)
        XCTAssertEqual(tight.left, 237)
        XCTAssertEqual(tight.wides, words.map { $0 + 20 })
        let none = MacCapsule(words: words, wide: 960, from: 237, to: 600)
        XCTAssertEqual(none.left, 237)
        XCTAssertEqual(none.wides.reduce(0, +) + 22, 363, accuracy: 0.01)
    }

    @MainActor
    func testTheCapsuleKeepsOnlyPrimaryTabsWhenGenresArePresent() {
        let seen = Seen()
        let primary: [(String, ScreenName, String)] = [
            ("home", .home, "Home"),
            ("series", .series, "Series"),
            ("films", .films, "Films"),
            ("new", .new, "New & Popular"),
            ("games", .games, "Games"),
            ("mine", .mine, "Mine"),
        ]
        var items: [NavItem] = primary.map { id, screen, label in
            NavItem.with { $0.id = id; $0.screen = screen; $0.label = label }
        }
        for idx in 0..<30 {
            items.append(NavItem.with {
                $0.id = "film.g\(idx)"
                $0.screen = .genre
                $0.genre = "film.g\(idx)"
                $0.label = "Genre \(idx)"
            })
        }
        seen.nav = items
        XCTAssertEqual(macBarTabs(seen.nav).count, 6)
        let capsule = MacCapsule(seen, wide: 1440, from: 237, to: 1200)
        XCTAssertEqual(capsule.wides.count, 6)
        XCTAssertGreaterThan(capsule.wides[0], 70)
    }

    func testFilmsAndSeriesEachListTheirOwnGenres() {
        let nav: [NavItem] = [
            (ScreenName.films, "", "Films"), (.series, "", "Series"),
            (.genre, "film.action", "Action"), (.genre, "series.action", "Action"), (.genre, "kids.science-arts", "Science & Arts"),
        ].map { screen, genre, label in
            NavItem.with { $0.id = genre; $0.screen = screen; $0.label = label; if !genre.isEmpty { $0.genre = genre } }
        }
        XCTAssertEqual(macGenres(nav, of: .films).map(\.genre), ["film.action", "kids.science-arts"])
        XCTAssertEqual(macGenres(nav, of: .series).map(\.genre), ["series.action", "kids.science-arts"])
        XCTAssertEqual(macGenres(nav, of: .genre), [])
        XCTAssertEqual(macOver(nav, screen: .genre, genre: "series.action")?.label, "Action")
        XCTAssertEqual(macOver(nav, screen: .films, genre: "")?.label, "Films")
        XCTAssertNil(macOver(nav, screen: .home, genre: ""))
        // The strip comes out of the hero in a short window, and never below its least.
        let page = CGSize(width: 1440, height: 800)
        let (bare, under) = (MacBrowseLayout(page: page), MacBrowseLayout(page: page, head: MacBrowseLayout.headHigh))
        XCTAssertEqual(under.hero.height, max(360, bare.heroMost - 52), accuracy: 0.01)
    }

    @MainActor
    func testTheMenuHoldsWhatTheWebsDoes() throws {
        func words(_ signedIn: Bool, kids: Bool = false, mayMove: Bool = true) -> [String] {
            MacMenuItem.shown(signedIn: signedIn, kids: kids, mayMove: mayMove).map(\.word)
        }
        XCTAssertEqual(words(true), ["profiles.manage", "settings.transfer", "menu.settings", "menu.help", "menu.sign_out"])
        XCTAssertEqual(words(true, mayMove: false), ["profiles.manage", "menu.settings", "menu.help", "menu.sign_out"])
        // A child has no way to the account from here, and a visitor nothing that needs one.
        XCTAssertEqual(words(true, kids: true), ["menu.switch", "menu.help", "menu.sign_out"])
        XCTAssertEqual(words(false), ["menu.settings", "menu.help"])
        let book = try Self.loadStrings("en")
        for item in MacMenuItem.allCases { XCTAssertNotNil(book[item.word]) }
    }

    @MainActor
    func testHeroShowsItsOwnTitlesMetadata() async throws {
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.words = try Self.loadStrings("en")
        seen.language = "en"
        // Digits are one setting for the whole app, and a page drawn before this one may have been Arabic.
        Speaking.code = "en"
        Speaking.digits = "latn"
        let key = try TitleKey("tv:7")
        let tile = Tile(images: img("hero"), name: "Harbor", tags: ["Drama"], title: key)
        XCTAssertEqual(macHeroFacts(tile, nil, seen), [seen.say("title.kind.series"), "Drama"])
        let detail = TitleDetail(
            age: mark("15", .pink), name: "Harbor", overview: String(repeating: "A long story about a harbor. ", count: 12),
            seasons: [SeasonSummary(episodeCount: 8, number: 1), SeasonSummary(episodeCount: 8, number: 2)], title: key, year: 2026
        )
        let facts = macHeroFacts(tile, detail, seen).map { $0.filter { !"\u{2068}\u{2069}".contains($0) } }
        XCTAssertEqual(facts, [seen.say("title.kind.series"), "Drama", "2026", "2 Seasons"])

        seen.brand = "Example"
        seen.accountsRequired = false
        seen.route = RouteTarget(screen: .home, target: .home)
        seen.screen = Screen(name: .home, sections: [Contract.Section(id: "h", kind: .hero, tiles: [tile], title: "")], ttlS: 60)
        shell.replies["/v1/titles/tv/7"] = wire(detail)
        try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 900), name: "mac-home-hero-metadata-1440x900")
        XCTAssertTrue(shell.askedPaths.contains("/v1/titles/tv/7"))
    }

    // MARK: Settings and shapes

    func testADeviceIsNeverCalledATelevisionOnAMac() throws {
        func device(_ name: String, _ kind: DeviceClass, current: Bool, seen: UInt64 = 1_700_000_000_000) -> DeviceSession {
            DeviceSession.with { $0.name = name; $0.`class` = kind; $0.current = current; $0.lastSeenMs = seen }
        }
        XCTAssertEqual(macDeviceName(device("apple", .desktop, current: true)), "Mac")
        XCTAssertEqual(macDeviceName(device("", .desktop, current: true)), "Mac")
        XCTAssertEqual(macDeviceName(device("MacBook Pro", .desktop, current: true)), "MacBook Pro")
        XCTAssertEqual(macDeviceName(device("apple", .phone, current: false)), "iPhone")
        XCTAssertEqual(macDeviceName(device("apple", .tablet, current: false)), "iPad")
        XCTAssertEqual(macDeviceName(device("apple", .tv, current: false)), "Apple TV")
        XCTAssertEqual(macDeviceName(device("apple", .desktop, current: false)), "Apple", "a Mac and a Vision sign in as the same class")
        for raw in ["web", "desktop", "android", "tv", "DESKTOP", "Web", ""] {
            XCTAssertEqual(
                macDeviceName(device(raw, .desktop, current: false), fallback: "Device"),
                "Device",
                "raw app code \(raw) must not leak into device list"
            )
            XCTAssertEqual(
                macDeviceName(device(raw, .desktop, current: false), fallback: "جهاز"),
                "جهاز",
                "fallback must honor viewer language for \(raw)"
            )
        }
        XCTAssertEqual(macDeviceName(device("Chrome · macOS", .desktop, current: false), fallback: "Device"), "Chrome · macOS")

        let folder = Self.repoRoot().appendingPathComponent("strings")
        let languages = try FileManager.default.contentsOfDirectory(atPath: folder.path).filter { $0.hasSuffix(".json") }.map { String($0.dropLast(5)) }
        XCTAssertGreaterThanOrEqual(languages.count, 18)
        for language in languages {
            guard let tv = try? Self.loadStrings(language)["settings.device_current"] else { continue }
            let mine = device("apple", .desktop, current: true)
            XCTAssertNotEqual(macDeviceName(mine), tv, language)
            XCTAssertNotEqual(macDeviceLine(mine, language: language), tv, language)
        }
        XCTAssertTrue(macDeviceLine(device("x", .tv, current: false), language: "en").contains("2023"))
        XCTAssertEqual(macDeviceLine(device("x", .tv, current: false, seen: 0), language: "en"), "")
    }

    func testNotificationAndComingDatesFormatReadably() {
        let savedDigits = Speaking.digits
        defer { Speaking.digits = savedDigits }

        Speaking.digits = "latn"
        XCTAssertEqual(macFormatDay("2026-12-29", language: "en"), "29 December 2026")
        XCTAssertEqual(macFormatDay("2027-01-27", language: "en"), "27 January 2027")
        XCTAssertEqual(macFormatDay("2027-01-27", language: "fr"), "27 janvier 2027")
        XCTAssertFalse(macFormatDay("2027-01-27", language: "en").contains("2027-01-27"))

        var utc = Calendar(identifier: .gregorian)
        utc.timeZone = TimeZone(identifier: "UTC")!
        let today = utc.date(from: DateComponents(year: 2026, month: 12, day: 29))!
        XCTAssertEqual(macComingDay("2027-01-14", language: "en", today: today), "14 January")
        XCTAssertEqual(macComingDay("2027-11-29", language: "en", today: today), "29 November")
        XCTAssertEqual(macComingDay("2027-11-30", language: "en", today: today), "30 November 2027")
        XCTAssertEqual(macComingDay("2028-01-14", language: "en", today: today), "14 January 2028")

        let seen = DeviceSession.with { $0.name = "x"; $0.`class` = .tv; $0.current = false; $0.lastSeenMs = 1_798_545_600_000 }
        XCTAssertEqual(macDeviceLine(seen, language: "en"), "29 December 2026")

        Speaking.digits = "arab"
        let ar = macFormatDay("2027-01-27", language: "ar")
        XCTAssertTrue(ar.contains("٢٧") && ar.contains("٢٠٢٧"), "got \(ar)")
        XCTAssertFalse(ar.contains("2027-01-27"))

        // Unreadable days draw as nothing, never raw ISO strings.
        Speaking.digits = "latn"
        XCTAssertEqual(macFormatDay("2027-02-29", language: "en"), "")
        XCTAssertEqual(macFormatDay("not-a-date", language: "en"), "")
        XCTAssertEqual(macFormatDay("", language: "en"), "")
        XCTAssertEqual(macComingDay("2027-13-01", language: "en", today: today), "")
    }

    func testTitleCastAndMakersUseLocalizedTemplates() throws {
        XCTAssertEqual(macMakersKey(for: try TitleKey("movie:100")), "title.directed_by")
        XCTAssertEqual(macMakersKey(for: try TitleKey("tv:117")), "title.created_by")

        XCTAssertEqual(
            macCreditLine("Starring: {names}", names: ["Player 0", " ", "Player 5"]),
            MacCreditLine(prefix: "Starring: ", names: "Player 0, Player 5", suffix: "")
        )
        XCTAssertEqual(
            macCreditLine("主演：{names}", names: ["A"]),
            MacCreditLine(prefix: "主演：", names: "A", suffix: "")
        )
        XCTAssertEqual(
            macCreditLine("بطولة: {names}", names: ["A"]),
            MacCreditLine(prefix: "بطولة: ", names: "A", suffix: "")
        )
        XCTAssertNil(macCreditLine("Starring: {names}", names: []))
        XCTAssertNil(macCreditLine("Starring: {names}", names: ["   "]))

        let en = try Self.loadStrings("en")
        for key in ["title.starring", "title.directed_by", "title.created_by"] {
            XCTAssertTrue(en[key]?.contains("{names}") == true, "missing {names} in \(key)")
        }
    }

    func testDefaultAvatarMatchesWebAndDesktopOrder() {
        let p0 = Profile.with { $0.id = "id-0"; $0.name = "Nora"; $0.avatar = "/avatars/sky.webp" }
        let p1 = Profile.with { $0.id = "id-1"; $0.name = "Milo"; $0.kids = true; $0.avatar = "/avatars/lime.webp" }
        let p2 = Profile.with { $0.id = "id-2"; $0.name = "Sam"; $0.avatar = "default" }
        let p3 = Profile.with { $0.id = "id-3"; $0.name = "Kid"; $0.kids = true }
        let all = [p0, p1, p2, p3]

        // Explicit server paths are kept untouched.
        XCTAssertEqual(macResolvedAvatarProfile(p0, in: all).avatar, "/avatars/sky.webp")
        XCTAssertEqual(macResolvedAvatarProfile(p1, in: all).avatar, "/avatars/lime.webp")
        // Adult at index 2 ("default") resolves to sky (blue), matching Web and Desktop.
        XCTAssertEqual(macResolvedAvatarProfile(p2, in: all).avatar, "/avatars/sky.webp")
        // Kids profile at index 3 resolves to kids[3 % 4] = leaf, matching Web and Desktop.
        XCTAssertEqual(macResolvedAvatarProfile(p3, in: all).avatar, "/avatars/leaf.webp")
    }

    func testNotificationsScrollViewHidesScrollIndicators() throws {
        let src = try String(
            contentsOf: Self.repoRoot().appendingPathComponent("apps/apple/Sources/SurfacesMac/MacNotifications.swift"),
            encoding: .utf8
        )
        XCTAssertTrue(src.contains(".scrollIndicators(.never)"), "MacNotifications must hide scrollbars to match Web and Desktop")
    }

    func testBellUnreadCountUsesAccentColor() throws {
        XCTAssertEqual(macBellBadgeColor, Accent)
        let webCss = try String(
            contentsOf: Self.repoRoot().appendingPathComponent("apps/web/style.css"),
            encoding: .utf8
        )
        XCTAssertTrue(webCss.contains("background: var(--accent); color: var(--accent-text);"))
    }

    @MainActor
    func testWordmarksStandAtLeadingFootOfTheirBox() async throws {
        for file in ["MacBrowse.swift", "MacTitle.swift", "MacPeek.swift"] {
            let src = try String(
                contentsOf: Self.repoRoot().appendingPathComponent("apps/apple/Sources/SurfacesMac/\(file)"),
                encoding: .utf8
            )
            XCTAssertTrue(src.contains("stand: .bottomLeading"), "\(file) must bottom-align TitleWordmark to match Web and Desktop")
        }

        // Verify a 420x132 wordmark inside the 1440x900 hero box (419.76 x 143) sits at the exact
        // foot of the box (16 pt above factsLine), not vertically centered 5.5 pt higher.
        final class LogoPictures: Pictures, @unchecked Sendable {
            let img: NSImage
            init() {
                let size = CGSize(width: 420, height: 132)
                let i = NSImage(size: size)
                i.lockFocus()
                NSColor.clear.setFill()
                NSRect(origin: .zero, size: size).fill()
                NSColor.white.setFill()
                // Solid white bar at y=40..70 from top (AppKit bottom-up y=62..92)
                NSRect(x: 28, y: 132 - 70, width: 200, height: 30).fill()
                i.unlockFocus()
                img = i
            }
            func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
                DispatchQueue.main.async { done(.painted(self.img)) }
                return Stop {}
            }
            func warm(_ want: Want, done: @escaping () -> Void) { done() }
            func kept(_ want: Want) -> Ports.Picture? { .painted(img) }
        }
        let pics = LogoPictures()
        let view = ZStack(alignment: .bottomLeading) {
            Back
            VStack(alignment: .leading, spacing: 0) {
                TitleWordmark(
                    pics,
                    logoURL: "fixture://logo",
                    title: "Test",
                    box: CGSize(width: 419.76, height: 143),
                    fontSize: 56,
                    line: 66,
                    stand: .bottomLeading
                )
                Color.red.frame(width: 100, height: 24).padding(.top, 16)
            }
            .padding(36)
        }
        .frame(width: 500, height: 400)
        let renderer = ImageRenderer(content: view)
        renderer.scale = 2
        let rep = NSBitmapImageRep(cgImage: try XCTUnwrap(renderer.cgImage))
        // Bottom of VStack is at 400 - 36 = 364; red bar is 340..364; gap 16 -> wordmark foot = 324.
        // 420x132 scaled to width 419.76 is 131.92 tall -> top = 324 - 131.92 = 192.08.
        // White bar (y=40..70 inside 132) -> 232.08..262.08 pt -> 464..524 px!
        var topWhitePx: Int?
        var botWhitePx: Int?
        for py in 0..<rep.pixelsHigh {
            if let c = rep.colorAt(x: 200, y: py)?.usingColorSpace(.deviceRGB),
               c.redComponent > 0.9 && c.greenComponent > 0.9 && c.blueComponent > 0.9 {
                if topWhitePx == nil { topWhitePx = py }
                botWhitePx = py
            }
        }
        let topPt = Double(try XCTUnwrap(topWhitePx)) / 2.0
        let botPt = Double(try XCTUnwrap(botWhitePx)) / 2.0
        XCTAssertEqual(topPt, 232.0, accuracy: 1.5, "wordmark must sit at foot of 143pt box, got \(topPt)..\(botPt)")
        XCTAssertEqual(botPt, 262.0, accuracy: 1.5, "wordmark must sit at foot of 143pt box, got \(topPt)..\(botPt)")
    }

    @MainActor
    func testHoverCardOpensDismissesAndMatchesGeometry() async throws {
        let size = CGSize(width: 1440, height: 900)
        let tileWide: CGFloat = 262.4
        let tileHigh: CGFloat = tileWide * 0.5614
        let tileX: CGFloat = 48 + tileWide + 8
        let tileFoot: CGFloat = 425 + tileHigh
        let place = MacPeekSize.place(x: tileX, wide: tileWide, foot: tileFoot, window: size)
        XCTAssertEqual(place.card.width, tileWide * 1.5, accuracy: 0.01)
        XCTAssertEqual(place.card.height, place.card.width * 9 / 16 + 166, accuracy: 0.01)
        XCTAssertGreaterThanOrEqual(place.card.minX, 48)
        XCTAssertLessThanOrEqual(place.card.maxX, size.width - 48)
        XCTAssertGreaterThanOrEqual(place.card.minY, 8)
        XCTAssertLessThanOrEqual(place.card.maxY, size.height - 8)

        let tile = Tile(images: img("card2"), name: "Second Show", percent: 65, tags: ["Sci-Fi"], title: try TitleKey("tv:11"))
        let peek = MacPeek()
        peek.window = size
        peek.picture = CGRect(x: tileX, y: 425, width: tileWide, height: tileHigh)
        peek.over(tile, at: CGPoint(x: tileX + tileWide / 2, y: 425 + tileHigh / 2), ranked: false, rtl: false, remove: {})
        XCTAssertTrue(peek.cards.isEmpty, "hover card waits 400ms before opening")
        try await Task.sleep(nanoseconds: 480_000_000)
        XCTAssertEqual(peek.cards.count, 1, "hover card opens after resting on a tile")
        XCTAssertEqual(peek.cards.first?.tile.title, tile.title)

        // Moving outside the card dismisses it cleanly.
        peek.moved(CGPoint(x: 4, y: 4))
        XCTAssertEqual(peek.cards.first?.leaving, true)
        try await Task.sleep(nanoseconds: 320_000_000)
        XCTAssertTrue(peek.cards.isEmpty, "hover card clears after leave animation")

        // Narrow windows below 960pt do not open hover cards.
        peek.window = CGSize(width: 900, height: 900)
        peek.over(tile, at: CGPoint(x: tileX + 20, y: 450), ranked: false, rtl: false, remove: nil)
        try await Task.sleep(nanoseconds: 480_000_000)
        XCTAssertTrue(peek.cards.isEmpty)
    }

    @MainActor
    func testGamesScreenFetchesAndRendersNoticeCards() async throws {
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.brand = "Bramble"
        seen.words = try Self.loadStrings("en")
        seen.language = "en"
        seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Nora")]
        seen.active = "p1"
        seen.route = RouteTarget(screen: .games, target: .screen)
        shell.replies["/v1/screens/games"] = wire(Screen.with {
            $0.name = .games
            $0.ttlS = 60
            $0.sections = [
                Contract.Section.with {
                    $0.id = "game.paddle"
                    $0.kind = .notice
                    $0.notice = Notice.with {
                        $0.label = "games.paddle"
                        $0.text = "Paddle"
                        $0.actionLabel = "Play"
                        $0.actionAddress = "/games/paddle"
                    }
                },
                Contract.Section.with {
                    $0.id = "game.plasma"
                    $0.kind = .notice
                    $0.notice = Notice.with {
                        $0.label = "games.plasma"
                        $0.text = "Plasma"
                        $0.actionLabel = "Play"
                        $0.actionAddress = "/games/plasma"
                    }
                },
            ]
        })

        let window = hosted(MacAppView(shell: shell), CGSize(width: 1440, height: 900))
        defer { window.orderOut(nil) }
        let fetched = try await until { shell.askedPaths.contains("/v1/screens/games") }
        XCTAssertTrue(fetched, "MacBrowseView must fetch /v1/screens/games directly")
    }

    @MainActor
    func testAQuestionThatNamesATelevisionIsAskedInItsOtherFormWhereThereIsOne() throws {
        let seen = Seen()
        seen.words = try Self.loadStrings("en")
        let label = "settings.sign_out_everywhere.ask"
        seen.words[label + "_here"] = nil
        XCTAssertEqual(macAsked(seen, label), seen.words[label])
        seen.words[label + "_here"] = "Sign out here?"
        XCTAssertEqual(macAsked(seen, label), "Sign out here?")
    }

    @MainActor
    func testPlayerReportCarriesTitleEpisodePositionAndStateAndOffersOnFailure() async throws {
        let play = PlayView.with {
            $0.title = TitleKey(kind: .tv, id: 102)
            $0.episode = EpisodeRef.with { $0.season = 1; $0.episode = 3 }
            $0.state = .failed
        }
        let report = MacTroubleKind.playback.report(about: .play(play, positionMs: 42_000))
        XCTAssertEqual(report.code, "viewer_playback")
        XCTAssertTrue(report.build.hasPrefix("mac "))
        XCTAssertEqual(report.detail, "title=tv:102 episode=1x3 at_ms=42000 state=failed")

        let moviePlay = PlayView.with {
            $0.title = TitleKey(kind: .movie, id: 125)
            $0.state = .playing
        }
        let movieReport = MacTroubleKind.sound.report(about: .play(moviePlay, positionMs: 12_500))
        XCTAssertEqual(movieReport.detail, "title=movie:125 at_ms=12500 state=playing")

        let shell = MacFakeShell()
        shell.seen.words = try Self.loadStrings("en")
        shell.seen.route = RouteTarget.with { $0.target = .watch }
        shell.seen.play = play
        XCTAssertFalse(MacTroubleKind.offered(shell.seen), "signed-out viewer must not see Report a problem")

        let outRenderer = ImageRenderer(content: MacWatchView(shell: shell, seen: shell.seen).failedOverlay(play: play))
        let outImg = try XCTUnwrap(outRenderer.nsImage)

        shell.seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Nora")]
        XCTAssertTrue(MacTroubleKind.offered(shell.seen))

        let inRenderer = ImageRenderer(content: MacWatchView(shell: shell, seen: shell.seen).failedOverlay(play: play))
        let inImg = try XCTUnwrap(inRenderer.nsImage)

        XCTAssertGreaterThan(
            inImg.size.height,
            outImg.size.height + 24,
            "signed-in failed watch card must render the Report a problem row below Back / Try Again"
        )
        XCTAssertNotEqual(inImg.tiffRepresentation, outImg.tiffRepresentation)
    }

    @MainActor
    func testArabicWatchKeepsFilmTimeLeftToRightAndTextPanelsRightToLeft() throws {
        // 1. Brand lockup never mirrors in RTL.
        let ltrLockup = try XCTUnwrap(
            ImageRenderer(content: Lockup(36).environment(\.layoutDirection, .leftToRight)).nsImage?.tiffRepresentation
        )
        let rtlLockup = try XCTUnwrap(
            ImageRenderer(content: Lockup(36).environment(\.layoutDirection, .rightToLeft)).nsImage?.tiffRepresentation
        )
        XCTAssertEqual(ltrLockup, rtlLockup, "brand lockup must never mirror in RTL")

        // 2. Arabic Watch scrubber stays left-to-right (accent blue fill in left quarter at 20%).
        let shell = MacFakeShell()
        let arWords = try Self.loadStrings("ar")
        shell.seen.words = arWords
        shell.seen.language = "ar"
        shell.seen.rtl = true
        shell.seen.positionMs = 20_000
        shell.seen.lengthMs = 100_000
        shell.seen.play = PlayView.with {
            $0.title = TitleKey(kind: .tv, id: 201)
            $0.episode = EpisodeRef.with { $0.season = 1; $0.episode = 2 }
            $0.state = .playing
        }
        shell.seen.route = RouteTarget(target: .watch, title: TitleKey(kind: .tv, id: 201))

        let watchView = MacWatchView(shell: shell, seen: shell.seen)
            .frame(width: 1000, height: 600)
            .environment(\.layoutDirection, .rightToLeft)
        let watchRenderer = ImageRenderer(content: watchView)
        watchRenderer.scale = 1
        let watchCG = try XCTUnwrap(watchRenderer.cgImage)
        let watchBmp = NSBitmapImageRep(cgImage: watchCG)
        var minBlueX = Int.max
        var maxBlueX = -1
        for y in 500..<560 {
            for x in 0..<1000 {
                guard let c = watchBmp.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { continue }
                if c.blueComponent > 0.7 && c.redComponent < 0.35 {
                    minBlueX = min(minBlueX, x)
                    maxBlueX = max(maxBlueX, x)
                }
            }
        }
        XCTAssertLessThan(minBlueX, 80, "Arabic scrubber fill must start near physical left (minBlueX=\(minBlueX))")
        XCTAssertLessThan(maxBlueX, 320, "Arabic scrubber 20% fill must end in left third (maxBlueX=\(maxBlueX))")

        // 3. Text panels over Watch (e.g. failedOverlay inside MacWatchView) stay right-to-left:
        //    the solid white "Try Again" button is trailing, so in RTL it must sit left of centre.
        shell.seen.play?.state = .failed
        let failedWatch = MacWatchView(shell: shell, seen: shell.seen)
            .frame(width: 900, height: 500)
            .environment(\.layoutDirection, .rightToLeft)
        let failedRenderer = ImageRenderer(content: failedWatch)
        failedRenderer.scale = 1
        let failedCG = try XCTUnwrap(failedRenderer.cgImage)
        let failedBmp = NSBitmapImageRep(cgImage: failedCG)
        var whiteXs: [Int] = []
        for y in 230..<310 {
            for x in 200..<700 {
                guard let c = failedBmp.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { continue }
                if c.redComponent > 0.9 && c.greenComponent > 0.9 && c.blueComponent > 0.9 {
                    whiteXs.append(x)
                }
            }
        }
        XCTAssertFalse(whiteXs.isEmpty, "failed overlay must draw the white primary button")
        let whiteCenter = Double(whiteXs.reduce(0, +)) / Double(whiteXs.count)
        XCTAssertLessThan(
            whiteCenter,
            450.0,
            "in Arabic, the trailing primary button inside MacWatchView's failed text panel must sit left of centre (whiteCenter=\(whiteCenter))"
        )
    }

    func testMacLoudnessReturnsToWhereTheSliderLastRested() {
        var sound = MacLoudness()
        sound.slide(to: 60)
        sound.rest()
        for level in [40, 12, 1, 0] { sound.slide(to: level) }
        sound.rest()
        XCTAssertEqual(sound.level, 0)
        sound.flip()
        XCTAssertEqual(sound.level, 60)
        sound.flip()
        XCTAssertEqual(sound.level, 0)
        sound.flip()
        XCTAssertEqual(sound.level, 60)
    }

    @MainActor
    func testMacWatchUnmuteAfterSlidingToZeroIsHeard() throws {
        let shell = MacFakeShell()
        shell.seen.words = try Self.loadStrings("en")
        shell.seen.language = "en"
        shell.seen.rtl = false
        shell.seen.lengthMs = 120_000
        shell.seen.positionMs = 10_000
        shell.seen.play = PlayView.with {
            $0.title = TitleKey(kind: .movie, id: 101)
            $0.state = .playing
        }
        shell.seen.route = RouteTarget(target: .watch, title: TitleKey(kind: .movie, id: 101))

        let size = CGSize(width: 1200, height: 700)
        let hosting = NSHostingView(rootView: MacWatchView(shell: shell, seen: shell.seen).frame(width: size.width, height: size.height))
        hosting.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.contentView = hosting
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        window.display()
        RunLoop.current.run(until: Date().addingTimeInterval(0.25))
        hosting.layoutSubtreeIfNeeded()

        func volumeLevels() -> [UInt32] {
            shell.fakePlayer.commands.compactMap {
                if case .volume(let v) = $0.op { return v.percent }
                return nil
            }
        }

        // Opening a film must tell the shared player the volume shown.
        XCTAssertEqual(volumeLevels().last, 100, "opening a film must send initial volume to player")

        // Pull the real NSSlider down to zero, then click the speaker button directly beside it.
        func findSlider(in view: NSView) -> NSSlider? {
            if let slider = view as? NSSlider { return slider }
            for sub in view.subviews {
                if let found = findSlider(in: sub) { return found }
            }
            return nil
        }

        let slider = try XCTUnwrap(findSlider(in: hosting), "volume NSSlider must exist at 1200pt width")
        slider.doubleValue = 0
        _ = slider.sendAction(slider.action, to: slider.target)
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        XCTAssertEqual(volumeLevels().last, 0, "sliding to zero must silence the player")

        let sliderInWindow = slider.convert(slider.bounds, to: nil)
        let spot = NSPoint(x: sliderInWindow.minX - 24, y: sliderInWindow.midY)
        for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            let event = try XCTUnwrap(NSEvent.mouseEvent(
                with: kind, location: spot, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1
            ))
            window.sendEvent(event)
        }
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))
        XCTAssertGreaterThan(volumeLevels().last ?? 0, 0, "Unmute after pulling volume to zero must restore audible volume")
        XCTAssertEqual(volumeLevels().last, 100)
        XCTAssertEqual(slider.doubleValue, slider.maxValue, accuracy: 0.01)
    }

    /// Who is watching, asked again after time away: in place of whatever is up, and no way round it.
    @MainActor
    func testThePickerStandsInPlaceOfThePageAfterTimeAway() throws {
        NSApplication.shared.accessibilitySetValue(
            true, forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        func call(_ obj: NSObject, _ name: String) -> Any? {
            let sel = Selector(name)
            return obj.responds(to: sel) ? obj.perform(sel)?.takeUnretainedValue() : nil
        }
        let shell = MacFakeShell()
        let seen = shell.seen
        seen.words = try Self.loadStrings("en")
        seen.language = "en"
        seen.active = "p1"
        seen.profiles = ["p1": "Ada", "p2": "Bo"].sorted { $0.key < $1.key }.map { id, name in
            Profile.with { $0.id = id; $0.name = name; $0.hasPin_p = id == "p2" }
        }
        seen.route = RouteTarget(screen: .search, target: .screen)
        let size = CGSize(width: 1200, height: 700)
        let hosting = NSHostingView(rootView: MacAppView(shell: shell).frame(width: size.width, height: size.height))
        hosting.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: hosting.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = hosting
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        func said() -> [String] {
            RunLoop.current.run(until: Date().addingTimeInterval(0.4))
            hosting.layoutSubtreeIfNeeded()
            var visited = Set<ObjectIdentifier>()
            var out: [String] = []
            func walk(_ obj: NSObject) {
                guard visited.insert(ObjectIdentifier(obj)).inserted else { return }
                for name in ["accessibilityLabel", "accessibilityTitle", "accessibilityValue"] {
                    if let text = call(obj, name) as? String, !text.isEmpty { out.append(text) }
                }
                for kid in call(obj, "accessibilityChildren") as? [NSObject] ?? [] { walk(kid) }
            }
            walk(hosting)
            return out
        }
        func gate(_ ask: Bool) -> Contract.View { .with { $0.gate = .with { $0.ask = ask } } }
        let who = macFallbackWord(seen, "profiles.who", "Who's watching?")
        let page = said()
        XCTAssertFalse(page.contains(who))

        seen.take(gate(true))
        let asked = said()
        XCTAssertTrue(asked.contains(who), "\(asked)")
        XCTAssertTrue(asked.contains { $0.contains("Bo") })
        let left = page.filter { !$0.contains("Ada") && asked.contains($0) && $0 != seen.brand }
        XCTAssertEqual(left, [], "something of the page is still there to be read")
        XCTAssertEqual(shell.went, [])

        seen.take(Contract.View())
        XCTAssertTrue(said().contains(who), "a view that says nothing of it changes nothing")
        seen.take(gate(false))
        XCTAssertEqual(said().filter { $0 == who }, [])
    }

    @MainActor
    func testMacWatchScrubberVolumeSpokenNamesAndModalAccessibility() throws {
        // SwiftUI builds AccessibilityNode children on macOS only once an assistive client listens.
        NSApplication.shared.accessibilitySetValue(
            true,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )

        func callAX(_ obj: NSObject, _ selectorName: String) -> Any? {
            let sel = Selector(selectorName)
            guard obj.responds(to: sel) else { return nil }
            return obj.perform(sel)?.takeUnretainedValue()
        }

        func gatherAX(_ root: NSObject) -> [NSObject] {
            var visited = Set<ObjectIdentifier>()
            var out: [NSObject] = []
            func walk(_ obj: NSObject) {
                guard visited.insert(ObjectIdentifier(obj)).inserted else { return }
                out.append(obj)
                if let kids = callAX(obj, "accessibilityChildren") as? [NSObject] {
                    for kid in kids { walk(kid) }
                }
            }
            walk(root)
            return out
        }

        let shell = MacFakeShell()
        let enWords = try Self.loadStrings("en")
        shell.seen.words = enWords
        shell.seen.language = "en"
        shell.seen.rtl = false
        shell.seen.lengthMs = 120_000
        shell.seen.positionMs = 30_000
        shell.seen.play = PlayView.with {
            $0.title = TitleKey(kind: .movie, id: 101)
            $0.state = .playing
        }
        shell.seen.route = RouteTarget(target: .watch, title: TitleKey(kind: .movie, id: 101))

        let size = CGSize(width: 1200, height: 700)
        let hosting = NSHostingView(rootView: MacWatchView(shell: shell, seen: shell.seen).frame(width: size.width, height: size.height))
        hosting.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.contentView = hosting
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        window.display()
        RunLoop.current.run(until: Date().addingTimeInterval(0.25))
        hosting.layoutSubtreeIfNeeded()

        let nodes = gatherAX(hosting)
        // 1. Volume slider must have a spoken name ("Audio") and value description ("100%").
        let volumeSlider = nodes.first { obj in
            let role = (callAX(obj, "accessibilityRole") as? String) ?? ""
            let label = (callAX(obj, "accessibilityLabel") as? String) ?? ""
            let title = (callAX(obj, "accessibilityTitle") as? String) ?? ""
            return role == NSAccessibility.Role.slider.rawValue
                && (label == enWords["player.audio"] || title == enWords["player.audio"])
        }
        let volumeEl = try XCTUnwrap(volumeSlider, "volume Slider must expose spoken label \(enWords["player.audio"] ?? "")")
        XCTAssertEqual(callAX(volumeEl, "accessibilityValueDescription") as? String, "100%")

        // 2. Scrubber must be exposed to VoiceOver as a slider with position value and 10s increment/decrement.
        let scrubber = nodes.first { (callAX($0, "accessibilityIdentifier") as? String) == "watch.scrubber" }
        let scrubberEl = try XCTUnwrap(scrubber, "cinemaScrubber must expose an accessible watch.scrubber element")
        XCTAssertEqual(callAX(scrubberEl, "accessibilityRole") as? String, NSAccessibility.Role.slider.rawValue)
        let valueStr = (callAX(scrubberEl, "accessibilityValueDescription") as? String)
            ?? (callAX(scrubberEl, "accessibilityValue") as? String)
            ?? ""
        XCTAssertTrue(
            valueStr.contains("0:30") && valueStr.contains("2:00"),
            "scrubber value must announce current and total time (got \(valueStr))"
        )
        _ = scrubberEl.perform(Selector(("accessibilityPerformIncrement")))
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        XCTAssertTrue(
            shell.actions.contains(.seek(ActionSeek(toMs: 40_000))),
            "incrementing scrubber must seek forward 10s to 40_000 (actions=\(shell.actions))"
        )
        _ = scrubberEl.perform(Selector(("accessibilityPerformDecrement")))
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        XCTAssertTrue(
            shell.actions.contains(.seek(ActionSeek(toMs: 20_000))),
            "decrementing scrubber must seek back 10s to 20_000 (actions=\(shell.actions))"
        )

        // 3. Opening the speed popover must hide background transport controls from VoiceOver.
        let speedButton = try XCTUnwrap(
            nodes.first { (callAX($0, "accessibilityIdentifier") as? String) == "watch.speed" },
            "watch.speed button must be exposed"
        )
        _ = speedButton.perform(Selector(("accessibilityPerformPress")))
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))
        let modalNodes = gatherAX(hosting)
        let modalIds = Set(modalNodes.compactMap { callAX($0, "accessibilityIdentifier") as? String })
        XCTAssertFalse(modalIds.contains("watch.scrubber"), "speed popover must hide scrubber from accessibility")
        XCTAssertFalse(modalIds.contains("watch.play_pause"), "speed popover must hide play/pause from accessibility")
        let speedLabels = Set(modalNodes.compactMap { callAX($0, "accessibilityLabel") as? String })
        XCTAssertTrue(speedLabels.contains("1.5×") || speedLabels.contains("1.5x"), "speed popover options must be exposed (got \(speedLabels))")

        // 4. Opening the MacBar profile menu must hide background navigation from VoiceOver.
        let barShell = MacFakeShell()
        barShell.seen.words = enWords
        barShell.seen.language = "en"
        barShell.seen.nav = [
            NavItem.with { $0.id = "home"; $0.screen = .home; $0.label = "Home" },
            NavItem.with { $0.id = "films"; $0.screen = .films; $0.label = "Films" },
        ]
        barShell.seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Alex")]
        barShell.seen.active = "p1"
        barShell.seen.route = RouteTarget(screen: .home, target: .home)
        let barHost = NSHostingView(
            rootView: MacShellScaffold(shell: barShell, seen: barShell.seen) { Color.clear }
                .frame(width: 1200, height: 700)
        )
        barHost.frame = NSRect(origin: .zero, size: size)
        let barWindow = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        barWindow.contentView = barHost
        barWindow.orderBack(nil)
        defer { barWindow.orderOut(nil) }
        barWindow.display()
        RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        let barBefore = gatherAX(barHost)
        let profilesButton = try XCTUnwrap(
            barBefore.first { (callAX($0, "accessibilityIdentifier") as? String) == "nav.profiles" },
            "nav.profiles must be exposed"
        )
        _ = profilesButton.perform(Selector(("accessibilityPerformPress")))
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))
        let barOpenIds = Set(gatherAX(barHost).compactMap { callAX($0, "accessibilityIdentifier") as? String })
        XCTAssertFalse(barOpenIds.contains("nav.home"), "open profile menu must hide nav tabs from accessibility")
        XCTAssertTrue(barOpenIds.contains("menu.settings"), "open profile menu must expose menu items (got \(barOpenIds))")
    }

    @MainActor
    func testMacHelpPolicyDateWatchSubtitlesLabelAndProfileAgeKeys() async throws {
        NSApplication.shared.accessibilitySetValue(
            true,
            forAttribute: NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        )
        func callAX(_ obj: NSObject, _ selectorName: String) -> Any? {
            let sel = Selector(selectorName)
            guard obj.responds(to: sel) else { return nil }
            return obj.perform(sel)?.takeUnretainedValue()
        }
        func gatherAX(_ root: NSObject) -> [NSObject] {
            var visited = Set<ObjectIdentifier>()
            var out: [NSObject] = []
            func walk(_ obj: NSObject) {
                guard visited.insert(ObjectIdentifier(obj)).inserted else { return }
                out.append(obj)
                if let kids = callAX(obj, "accessibilityChildren") as? [NSObject] {
                    for kid in kids { walk(kid) }
                }
            }
            walk(root)
            return out
        }

        let enWords = try Self.loadStrings("en")
        let arWords = try Self.loadStrings("ar")

        // Proof that AP5's claim about MacProfileSettings (profile.age.kids / profile.age.18) is FALSE:
        // those keys exist in both strings/en.json and strings/ar.json (while profile.age.all does not).
        for key in ["profile.age.18", "profile.age.18.help", "profile.age.kids", "profile.age.kids.help", "profile.age.limit", "profile.age.limit.help"] {
            XCTAssertNotNil(enWords[key], "en missing \(key)")
            XCTAssertNotNil(arWords[key], "ar missing \(key)")
        }
        XCTAssertNil(enWords["profile.age.all"])

        // AP6: MacHelpView must format HelpPolicy.updated instead of rendering raw ISO "2026-12-01".
        Speaking.code = "en"
        Speaking.digits = "latn"
        let shell = MacFakeShell()
        shell.seen.words = enWords
        shell.seen.language = "en"
        shell.replies["/v1/help?lang=en"] = try HelpHome.with {
            $0.policies = [Contract.HelpPolicyLink.with { $0.id = "privacy"; $0.title = "Privacy Policy" }]
        }.serializedData()
        shell.replies["/v1/help/policies/privacy?lang=en"] = try HelpPolicy.with {
            $0.id = "privacy"
            $0.title = "Privacy Policy"
            $0.updated = "2026-12-01"
        }.serializedData()

        let size = CGSize(width: 1000, height: 700)
        let host = NSHostingView(rootView: MacHelpView(shell: shell, seen: shell.seen).frame(width: size.width, height: size.height))
        host.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        window.orderBack(nil)
        defer { window.orderOut(nil) }
        window.display()
        let loadedHome = try await until {
            gatherAX(host).contains { (callAX($0, "accessibilityLabel") as? String) == "Privacy Policy" }
        }
        XCTAssertTrue(loadedHome, "HelpHome policy row must load")
        let policyBtn = try XCTUnwrap(
            gatherAX(host).first { (callAX($0, "accessibilityLabel") as? String) == "Privacy Policy" }
        )
        _ = policyBtn.perform(Selector(("accessibilityPerformPress")))
        let loadedPolicy = try await until {
            let texts = gatherAX(host).compactMap {
                (callAX($0, "accessibilityValue") as? String) ?? (callAX($0, "accessibilityLabel") as? String)
            }
            return shell.askedPaths.contains("/v1/help/policies/privacy?lang=en")
                && texts.contains("Privacy Policy")
                && !texts.contains("Loading")
        }
        XCTAssertTrue(loadedPolicy)
        let policyTexts = gatherAX(host).compactMap {
            (callAX($0, "accessibilityValue") as? String) ?? (callAX($0, "accessibilityLabel") as? String)
        }
        XCTAssertTrue(policyTexts.contains("1 December 2026"), "Help policy must format updated date readably (got \(policyTexts))")
        XCTAssertFalse(policyTexts.contains("2026-12-01"), "Help policy must never draw raw ISO date")

        // AP4: MacWatch subtitles button uses player.audio_subtitles.
        let watchShell = MacFakeShell()
        watchShell.seen.words = arWords
        watchShell.seen.language = "ar"
        watchShell.seen.rtl = true
        watchShell.seen.play = PlayView.with {
            $0.title = TitleKey(kind: .movie, id: 101)
            $0.state = .playing
        }
        let wHost = NSHostingView(rootView: MacWatchView(shell: watchShell, seen: watchShell.seen).frame(width: 1200, height: 700))
        wHost.frame = NSRect(origin: .zero, size: CGSize(width: 1200, height: 700))
        let wWin = NSWindow(contentRect: NSRect(origin: .zero, size: CGSize(width: 1200, height: 700)), styleMask: [.borderless], backing: .buffered, defer: false)
        wWin.contentView = wHost
        wWin.orderBack(nil)
        defer { wWin.orderOut(nil) }
        wWin.display()
        RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        let subBtn = try XCTUnwrap(
            gatherAX(wHost).first { (callAX($0, "accessibilityIdentifier") as? String) == "watch.subtitles" }
        )
        XCTAssertEqual(callAX(subBtn, "accessibilityLabel") as? String, arWords["player.audio_subtitles"])
    }

    @MainActor
    func testRowAndPageLoadMoreThresholdsAndDeduplication() async throws {
        // Two-window prefetch rule for vertical page scroll.
        XCTAssertFalse(macShouldLoadMoreRows(contentHeight: 5000, scrolledDown: 0, viewportHeight: 900))
        XCTAssertTrue(macShouldLoadMoreRows(contentHeight: 5000, scrolledDown: 2300, viewportHeight: 900))
        XCTAssertTrue(macShouldLoadMoreRows(contentHeight: 1500, scrolledDown: 0, viewportHeight: 900))

        // Two-window prefetch rule for horizontal row paging (across = 5 -> <= 10 left triggers).
        XCTAssertFalse(macShouldLoadMoreTiles(total: 16, first: 0, across: 5))
        XCTAssertTrue(macShouldLoadMoreTiles(total: 15, first: 0, across: 5))
        XCTAssertTrue(macShouldLoadMoreTiles(total: 20, first: 5, across: 5))

        // Deduplication preserves existing order and drops duplicate titles.
        let existing = (1...3).map { id in
            Tile.with { $0.title = TitleKey(kind: .movie, id: UInt64(id)); $0.name = "M\(id)" }
        }
        let incoming = (2...5).map { id in
            Tile.with { $0.title = TitleKey(kind: .movie, id: UInt64(id)); $0.name = "M\(id)" }
        }
        let unique = macMergeUniqueTiles(existing, with: incoming)
        XCTAssertEqual(unique.map(\.title.id), [4, 5])

        // MacRow requests /v1/more/{cursor} when near the tail of a row.
        let shell = MacFakeShell()
        shell.seen.words = try Self.loadStrings("en")
        let initialTiles = (1...12).map { id in
            Tile.with { $0.title = TitleKey(kind: .movie, id: UInt64(id)); $0.name = "Film \(id)" }
        }
        let section = Contract.Section.with {
            $0.id = "new_here"
            $0.kind = .row
            $0.title = "New Here"
            $0.tiles = initialTiles
            $0.cursor = "row_tail_1"
        }
        shell.replies["/v1/more/row_tail_1"] = try More.with {
            $0.tiles = (11...16).map { id in
                Tile.with { $0.title = TitleKey(kind: .movie, id: UInt64(id)); $0.name = "Film \(id)" }
            }
        }.serializedData()

        let layout = MacBrowseLayout(page: CGSize(width: 1440, height: 900))
        let window = hosted(MacRow(shell: shell, seen: shell.seen, section: section, layout: layout), CGSize(width: 1440, height: 240))
        defer { window.orderOut(nil) }
        let fetched = try await until { shell.askedPaths.contains("/v1/more/row_tail_1") }
        XCTAssertTrue(fetched, "MacRow must fetch /v1/more/{cursor} when within 2 pages of row end")
    }

    @MainActor
    func testNoticeOfflineCopyUsesTransportStatusZeroAndPosterOnlyFits() throws {
        XCTAssertEqual(macNoticeErrorKey(status: 0, offline: false), "problem.offline.help")
        XCTAssertEqual(macNoticeErrorKey(status: 500, offline: true), "problem.offline.help")
        XCTAssertEqual(macNoticeErrorKey(status: 500, offline: false), "problem-failed")

        let posterOnly = [Contract.Image.with { $0.role = .poster; $0.url = "/img/p.jpg" }]
        XCTAssertEqual(macPosterOnly(posterOnly), "/img/p.jpg")
        let withBackdrop = posterOnly + [Contract.Image.with { $0.role = .backdrop; $0.url = "/img/b.jpg" }]
        XCTAssertNil(macPosterOnly(withBackdrop))
    }

    @MainActor
    func testASwitchTurnsWhenItIsClicked() async throws {
        final class Held: ObservableObject { @Published var on = false }
        struct Row: SwiftUI.View {
            @ObservedObject var held: Held
            var body: some SwiftUI.View { Toggle("Autoplay", isOn: $held.on).toggleStyle(MacSwitchStyle()) }
        }
        let held = Held()
        let window = hosted(Row(held: held), CGSize(width: 300, height: 40))
        defer { window.orderOut(nil) }
        window.orderFrontRegardless()
        try await Task.sleep(nanoseconds: 200_000_000)
        // On the switch itself, at the far end from its label.
        let spot = NSPoint(x: 280, y: 20)
        for turn in [true, false] {
            for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
                let event = try XCTUnwrap(NSEvent.mouseEvent(
                    with: kind, location: spot, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1
                ))
                window.sendEvent(event)
            }
            let turned = try await until { held.on == turn }
            XCTAssertTrue(turned, "a click did not turn the switch \(turn ? "on" : "off")")
        }
    }

    func testAFullyRoundEndIsAHalfCircleAndASmallerCornerIsKept() {
        let box = CGRect(x: 0, y: 0, width: 200, height: 40)
        XCTAssertEqual(MacRounded(999).path(in: box), Path(roundedRect: box, cornerRadius: 20, style: .circular))
        XCTAssertEqual(MacRounded(8).path(in: box), Path(roundedRect: box, cornerRadius: 8, style: .circular), "the web's round")
        XCTAssertTrue(MacRounded(8).inset(by: 30).path(in: box).isEmpty)
    }

    @MainActor
    func testHelpUsesTheCurrentLanguageAndKeepsSearchTermsInOneParameter() async throws {
        XCTAssertEqual(MacHelpPage.results("A&B + ?").path(language: "ar"),
                       "/v1/help/search?q=A%26B%20%2B%20%3F&lang=ar")
        XCTAssertEqual(MacHelpPage.article("profile-pin").path(language: "en"), "/v1/help/articles/profile-pin?lang=en")
        XCTAssertEqual(MacHelpPage.policy("privacy").path(language: ""), "/v1/help/policies/privacy")
        let shell = MacFakeShell()
        shell.seen.language = "ar"
        let path = "/v1/help?lang=ar"
        shell.replies[path] = try HelpHome.with {
            $0.popular = [Contract.HelpLink.with { $0.title = "Subtitles"; $0.slug = "subtitles" }]
        }.serializedData()
        let window = hosted(MacHelpView(shell: shell, seen: shell.seen), CGSize(width: 900, height: 600))
        defer { window.orderOut(nil) }
        let requested = try await until { shell.askedPaths.contains(path) }
        XCTAssertTrue(requested)
    }

    func testAHelpLinkOpensItsPageAndFoldedPartsShareACard() {
        XCTAssertEqual(MacHelpView.leads("/help/article/sources")?.host, "article")
        XCTAssertEqual(MacHelpView.leads("/help/article/sources")?.lastPathComponent, "sources")
        XCTAssertEqual(MacHelpView.leads("/help/legal/privacy")?.host, "legal")
        XCTAssertEqual(MacHelpView.leads("/help/contact"), MacHelpView.leads("/help"))
        XCTAssertEqual(MacHelpView.leads("mailto:help@example.com")?.scheme, "mailto")
        XCTAssertNil(MacHelpView.leads("/.well-known/security.txt"))
        XCTAssertNil(MacHelpView.leads("javascript:alert(1)"))
        let parts = [false, true, true, false, true].map { folded in HelpSection.with { $0.folded = folded } }
        XCTAssertEqual(MacHelpView.runs(parts), [[0], [1, 2], [3], [4]])
    }

    func testAViewerHasOnlyTheirOwnPlacesOfTheAccountPages() {
        XCTAssertEqual(MacPlace.shown(signedIn: true, kids: false), MacPlace.allCases)
        XCTAssertEqual(MacPlace.shown(signedIn: true, kids: true), [.playback, .languages, .subtitles, .privacy])
        XCTAssertEqual(MacPlace.shown(signedIn: false, kids: false), [.languages])
    }

    /// The four kinds are the website's, and a report names the title and nobody.
    @MainActor
    func testAReportNamesTheTitleAndNobody() throws {
        let web = try String(contentsOf: Self.repoRoot().appendingPathComponent("apps/web/src/surfaces/report.rs"), encoding: .utf8)
        let words = try Self.loadStrings("en")
        for kind in MacTroubleKind.allCases {
            XCTAssertTrue(web.contains("\"\(kind.rawValue)\"") && web.contains("\"\(kind.word)\""), kind.word)
            XCTAssertNotNil(words[kind.word])
        }
        let sent = MacTroubleKind.sound.report(about: try TitleKey("tv:102"))
        XCTAssertEqual(sent.code, "viewer_audio")
        XCTAssertEqual(sent.detail, "title=tv:102 surface=title")
        XCTAssertTrue(sent.build.hasPrefix("mac ") && sent.build.count <= 80)
    }

    /// Five faces stand in one row of the smallest window, and wrap where they do not.
    func testTheFacesStandWhereTheWebsDo() throws {
        let sheet = try String(contentsOf: Self.repoRoot().appendingPathComponent("apps/web/style.css"), encoding: .utf8)
        for said in ["overflow-y: auto; padding: 88px var(--edge) 56px;", "clamp(28px, 6vw, 48px)", "gap: 24px 32px; margin-top: 44px; }",
                     "justify-items: center; gap: 14px; width: 152px;", ".person { width: 120px; }", ".people { gap: 24px 18px; margin-top: 32px; }"] {
            XCTAssertTrue(sheet.contains(said), said)
        }
        let wide = MacGateStand(width: 1440, count: 5)
        XCTAssertEqual([wide.side, wide.gap, wide.first, wide.heading], [152, 32, 44, 48])
        XCTAssertEqual(wide.rows(5), [0..<5])
        XCTAssertEqual(MacGateStand(width: 960, count: 5).rows(5), [0..<5])
        XCTAssertEqual(MacGateStand(width: 700, count: 5).rows(5), [0..<4, 4..<5])
        XCTAssertEqual(MacGateStand(width: 1440, count: 1).rows(1), [0..<1])
    }

    /// The style sheet is the one place these are decided.
    func testTheAccountPagesStandWhereTheWebsDo() throws {
        let sheet = try String(contentsOf: Self.repoRoot().appendingPathComponent("apps/web/style.css"), encoding: .utf8)
        XCTAssertTrue(sheet.contains("--block: min(100% - 2 * var(--edge), max(77.5vw, 1000px), 1350px)"))
        XCTAssertTrue(sheet.contains("grid-template-columns: 27.5% minmax(0, 1fr); column-gap: 32px;"))
        XCTAssertEqual(MacAccount.block(960), 888, accuracy: 0.01)
        XCTAssertEqual(MacAccount.block(1440), 1116, accuracy: 0.01)
        XCTAssertEqual(MacAccount.block(1920), 1350, accuracy: 0.01)
    }

    func testAProfileMovesOnlyWhereTheServerWouldLetIt() {
        func one(_ id: String, main: Bool) -> Profile { Profile(hasPin: false, id: id, kids: false, main: main, name: id) }
        XCTAssertEqual(macMayMove([one("a", main: true), one("b", main: false)]).map(\.id), ["b"])
        XCTAssertTrue(macMayMove([one("b", main: false)]).isEmpty, "the only profile stays")
        XCTAssertEqual(macPlausibleEmail(" a@b.c "), "a@b.c")
        for wrong in ["", "a", "@b", "a@", "a@b@c", "a b@c"] { XCTAssertNil(macPlausibleEmail(wrong), wrong) }
    }

    func testACopyOfTheAccountIsKeptBesideAnEarlierOne() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        XCTAssertTrue(macKeepFile("copy.json", Data("one".utf8), in: folder))
        XCTAssertTrue(macKeepFile("copy.json", Data("two".utf8), in: folder))
        XCTAssertEqual(try String(contentsOf: folder.appendingPathComponent("copy.json"), encoding: .utf8), "one")
        XCTAssertEqual(try String(contentsOf: folder.appendingPathComponent("copy-2.json"), encoding: .utf8), "two")
        XCTAssertFalse(macKeepFile("copy.json", Data(), in: folder.appendingPathComponent("missing")))
        XCTAssertEqual(macDay(Date(timeIntervalSince1970: 0)), "1970-01-01")
    }

    /// Nobody is asked for a password to change a language: the devices are asked for when their place
    /// is opened and not before.
    @MainActor
    func testTheDevicesAreAskedForWhenTheirPlaceIsOpened() async throws {
        for (place, asks) in [(MacPlace.languages, false), (.devices, true)] {
            let shell = MacFakeShell()
            shell.seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Alex")]
            shell.seen.active = "p1"
            let window = hosted(MacSettingsView(shell: shell, seen: shell.seen, place: .constant(place)), CGSize(width: 1000, height: 700))
            defer { window.orderOut(nil) }
            let read = try await until { shell.askedPaths.contains("/v1/languages") && (!asks || shell.askedPaths.contains("/v1/devices")) }
            XCTAssertTrue(read)
            XCTAssertEqual(shell.askedPaths.contains("/v1/devices"), asks)
        }
    }

    @MainActor
    func testViewerCopyKeepsEditorialDescriptionsAndOmitsConnectionDetails() throws {
        var title = TitleDetail.with {
            $0.name = "Harbor"
            $0.overview = "An invented story about Harbor that only exists for tests of this server."
        }
        XCTAssertEqual(title.macSynopsis, "An invented story about Harbor.")
        title.overview = "A server in a seaside restaurant opens a letter."
        XCTAssertEqual(title.macSynopsis, title.overview)
        let seen = Seen()
        seen.words = try Self.loadStrings("ar")
        seen.server = "https://example.invalid"
        seen.notice = "Cannot reach \(seen.server)"
        XCTAssertEqual(seen.macNotice, seen.words["problem.offline.help"])
        seen.notice = seen.words["error.no_server"]
        XCTAssertEqual(seen.macNotice, seen.words["problem.offline.help"])
        seen.notice = seen.words["error.password"]
        XCTAssertEqual(seen.macNotice, seen.notice)
    }

    /// Sheets to look at: every ticket on light and dark, and pages taller than a window.
    @MainActor
    func testRenderTicketsTallTitleAndDevices() async throws {
        let marks: [(String, AgeTone)] = [
            ("U", .green), ("PG", .yellow), ("12+", .orange), ("PG-13", .orange), ("15", .pink),
            ("18", .red), ("TV-MA", .red), ("NC-17", .darkRed), ("R18", .blue), ("NR", .grey),
        ]
        func row(_ size: CGFloat) -> some SwiftUI.View {
            HStack(spacing: 14) { ForEach(marks, id: \.0) { AgeTicket(self.mark($0.0, $0.1), size: size) } }
        }
        try await renderPNG(
            VStack(spacing: 0) {
                VStack(spacing: 18) { row(22); row(13); row(11) }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(LinearGradient(colors: [.yellow.opacity(0.4), .cyan], startPoint: .leading, endPoint: .trailing))
                VStack(spacing: 18) { row(22); row(13); row(11) }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Back)
            },
            size: CGSize(width: 1000, height: 360), name: "mac-every-ticket"
        )

        for language in ["en", "ar"] {
            let shell = MacFakeShell()
            let seen = shell.seen
            seen.brand = "Example"
            seen.accountsRequired = true
            seen.words = try Self.loadStrings(language)
            seen.language = language
            seen.rtl = language == "ar"
            seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Alex")]
            seen.active = "p1"
            let key = try TitleKey("tv:5")
            shell.replies["/v1/titles/tv/5/seasons/1"] = wire(Season(
                episodes: (1...4).map { (each: Int) in
                    Episode(images: img("card\(each)"), name: "Low Tide \(each)", number: each, overview: "A keeper finds a light that should not be lit, and a boat that nobody reported missing.", runtimeMin: 44)
                },
                number: 1
            ))
            seen.detail = TitleDetail(
                age: mark("15", .pink), genres: ["Drama", "Mystery"], images: img("hero"), name: "Signal at Breakwater Point",
                overview: "A coastal radio operator uncovers a decades-old maritime broadcast.",
                seasons: [SeasonSummary(episodeCount: 4, number: 1), SeasonSummary(episodeCount: 8, number: 2)], title: key, year: 2026
            )
            seen.route = RouteTarget(target: .title, title: key)
            try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 1300), name: "mac-title-tall-\(language)-1280x1300")

            shell.replies["/v1/devices"] = wire(DeviceList.with {
                $0.devices = [
                    DeviceSession.with { $0.id = "a"; $0.name = "apple"; $0.`class` = .desktop; $0.current = true },
                    DeviceSession.with { $0.id = "b"; $0.name = "apple"; $0.`class` = .phone; $0.lastSeenMs = 1_760_000_000_000 },
                    DeviceSession.with { $0.id = "c"; $0.name = "Living Room"; $0.`class` = .tv; $0.lastSeenMs = 1_700_000_000_000 },
                ]
            })
            seen.route = RouteTarget(screen: .settings, target: .screen)
            try await renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 1100), name: "mac-settings-\(language)-1280x1100")
            for place in MacPlace.allCases {
                let page = MacShellScaffold(shell: shell, seen: seen, bleeds: true) {
                    MacSettingsView(shell: shell, seen: seen, place: .constant(place))
                }
                .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
                try await renderPNG(page, size: CGSize(width: 1280, height: 1100), name: "mac-settings-\(place)-\(language)-1280x1100")
            }
        }
    }
}
#endif
