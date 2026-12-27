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
        if let img = cache[want.url] {
            DispatchQueue.main.async { done(.painted(img)) }
        } else {
            DispatchQueue.main.async { done(.unpainted(reason: "missing")) }
        }
        return Stop {}
    }

    func warm(_ want: Want, done: @escaping () -> Void) { done() }

    func kept(_ want: Want) -> Ports.Picture? {
        cache[want.url].map { .painted($0) }
    }
}

private final class MacFakeShell: Shell {
    @MainActor let seen = Seen()
    let fakePlayer = MacFakePlayer()
    var player: Player { fakePlayer }
    let reel: Reel = MacFakeReel()
    let pictures: Pictures = GeneratedPictures()

    var went: [String] = []
    var actions: [Action] = []
    var askedPaths: [String] = []
    var replies: [String: Data] = [:]

    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() { went.append("back") }
    func act(_ action: Action) { actions.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        askedPaths.append(path)
        if let data = replies[path] {
            reply(200, data)
        } else {
            reply(404, Data())
        }
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(200, Data()) }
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
        window.backgroundColor = NSColor(red: 0x0B / 255.0, green: 0x0B / 255.0, blue: 0x10 / 255.0, alpha: 1.0)
        window.contentView = hosting
        window.display()
        try await Task.sleep(nanoseconds: 300_000_000)
        hosting.layoutSubtreeIfNeeded()
        try await Task.sleep(nanoseconds: 120_000_000)

        guard let rep = hosting.bitmapImageRepForCachingDisplay(in: hosting.bounds) else {
            XCTFail("Failed to allocate bitmap rep for \(name)")
            return
        }
        hosting.cacheDisplay(in: hosting.bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else {
            XCTFail("Failed to encode PNG for \(name)")
            return
        }
        let target = outDir.appendingPathComponent("\(name).png")
        try png.write(to: target)
        XCTAssertGreaterThan(png.count, 4_000, "Rendered PNG \(name) looks unexpectedly tiny")
        window.orderOut(nil)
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
            Tile(images: img("card3"), name: "Salt & Signal", title: try! TitleKey("tv:202")),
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

        // macScreenHere must reject stale screens from another tab.
        let seen = Seen()
        seen.route = RouteTarget.with {
            $0.target = .screen
            $0.screen = .films
        }
        seen.screen = Screen.with { $0.name = .home }
        XCTAssertFalse(macScreenHere(seen), "Home screen must not be shown on Films route")
        seen.screen = Screen.with { $0.name = .films }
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
}
#endif
