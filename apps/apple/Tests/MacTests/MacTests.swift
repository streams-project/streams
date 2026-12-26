import AppKit
import Contract
import Ports
import Stand
import SurfacesMac
import SwiftProtobuf
import SwiftUI
import XCTest

private final class MacFakePlayer: Player {
    var commands: [DriverCommand] = []
    var isPipSupported = true
    func command(_ given: DriverCommand) { commands.append(given) }
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { NSView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
    var isPictureInPictureSupported: Bool { isPipSupported }
}

private final class MacFakeReel: Reel {
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any { NSView() }
    func play(_ picture: Any, _ on: Bool) {}
    func release(_ picture: Any) {}
    func hold(_ still: Bool) {}
}

private final class PreloadedPictures: Pictures, @unchecked Sendable {
    private var cache: [String: NSImage] = [:]

    init(directory: String) {
        let fm = FileManager.default
        if let files = try? fm.contentsOfDirectory(atPath: directory) {
            for file in files where file.hasSuffix(".png") {
                let path = "\(directory)/\(file)"
                if let img = NSImage(contentsOfFile: path) {
                    cache["file://\(path)"] = img
                }
            }
        }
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
    let player: Player = MacFakePlayer()
    let reel: Reel = MacFakeReel()
    let pictures: Pictures

    var went: [String] = []
    var actions: [Action] = []
    var replies: [String: Data] = [:]

    init(artDir: String) {
        self.pictures = PreloadedPictures(directory: artDir)
    }

    func retry() {}
    func go(_ address: String) { went.append(address) }
    func swap(_ address: String) { went.append(address) }
    func back() { went.append("back") }
    func act(_ action: Action) { actions.append(action) }
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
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

    private static func loadStrings(_ lang: String) throws -> [String: String] {
        let url = repoRoot().appendingPathComponent("strings/\(lang).json")
        let data = try Data(contentsOf: url)
        return try JSONDecoder().decode([String: String].self, from: data)
    }

    @MainActor
    private func renderPNG<V: SwiftUI.View>(_ view: V, size: CGSize, name: String) throws {
        let outDir = Self.repoRoot().appendingPathComponent(".notes/streams-client-readiness/evidence/apple-v2")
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
        RunLoop.current.run(until: Date().addingTimeInterval(0.45))
        hosting.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))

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

    private func img(_ name: String, role: ImageRole = .backdrop) -> [Contract.Image] {
        [Contract.Image(role: role, url: "file:///tmp/streams-apple-e2e/art/\(name).png")]
    }

    @MainActor
    func testMacProductRoutesRealArtRtlAndLongStrings() throws {
        let enWords = try Self.loadStrings("en")
        let arWords = try Self.loadStrings("ar")
        let shell = MacFakeShell(artDir: "/tmp/streams-apple-e2e/art")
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

        // 1. Wide & compact Home with real decoded artwork
        seen.route = RouteTarget(screen: .home, target: .home)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1440, height: 900), name: "mac-home-1440x900")
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 860, height: 600), name: "mac-home-860x600")

        // 2. Title Detail with real artwork, reactions, episodes, More Like This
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
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-title-1280x800")

        // 3. Watch overlay with Skip Intro + Next Episode + Volume + Tracks + PiP
        seen.positionMs = 45_000
        seen.lengthMs = 2_880_000
        seen.audio = [Track(id: "audio:0", label: "English (Stereo)", lang: "en", selected: true)]
        seen.text = [Track(id: "text:0", label: "English", lang: "en", selected: true)]
        seen.play = PlayView(
            episode: EpisodeRef(episode: 2, season: 1),
            nextEpisode: EpisodeRef(episode: 3, season: 1),
            state: .playing,
            title: try! TitleKey("tv:201"),
            windows: [TimeWindow(endMs: 90_000, kind: .intro, seekToMs: 90_000, startMs: 10_000)]
        )
        seen.route = RouteTarget(target: .watch, title: try! TitleKey("tv:201"))
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-watch-skip-1280x800")

        // 4. Notifications feed with unread/read items
        let noticeItems = [
            NoticeItem(date: try! CalendarDay("2026-12-24"), id: "n1", kind: .newEpisode, tile: rowTiles[1], unread: true),
            NoticeItem(date: try! CalendarDay("2026-12-20"), id: "n2", kind: .newArrival, tile: rowTiles[0], unread: false),
        ]
        let feed = Notifications(cursor: nil, hasMore: false, items: noticeItems)
        shell.replies["/v1/notifications"] = wire(feed)
        seen.route = RouteTarget(screen: .notifications, target: .screen)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-notifications-1280x800")

        // 5. Settings with subtitle styling, devices, account
        let prefs = ProfileSettings.with {
            $0.autoplayNext = true
            $0.autoplayPreviews = false
            $0.subtitleStyle = ["size": "1", "color": "#ffd54f", "background": "black"]
        }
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
        shell.replies["/v1/profiles/me/settings"] = wire(prefs)
        shell.replies["/v1/devices"] = wire(devList)
        shell.replies["/v1/account"] = wire(acct)
        seen.route = RouteTarget(screen: .settings, target: .screen)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-settings-1280x800")

        // 6. Arabic RTL Home using real strings/ar.json
        seen.words = arWords
        seen.language = "ar"
        seen.rtl = true
        seen.route = RouteTarget(screen: .home, target: .home)
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 1280, height: 800), name: "mac-home-rtl-ar-1280x800")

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
        try renderPNG(MacAppView(shell: shell), size: CGSize(width: 900, height: 640), name: "mac-home-longstrings-900x640")

        XCTAssertEqual(seen.profiles.count, 3)
    }

    func testSidecarCueLookupAndPlaybackRateHelpers() throws {
        XCTAssertEqual(
            playbackRates.map(playbackRateLabel),
            ["0.5x", "0.75x", "1.0x", "1.25x", "1.5x", "2.0x"]
        )

        let cues = [
            Cue.with { $0.startMs = 1_000; $0.endMs = 2_500; $0.text = "First line" },
            Cue.with { $0.startMs = 4_000; $0.endMs = 6_000; $0.text = "Second line" },
            Cue.with { $0.startMs = 8_000; $0.endMs = 9_500; $0.text = "Third line" },
        ]
        XCTAssertNil(activeCueText(in: [], at: 1_500))
        XCTAssertNil(activeCueText(in: cues, at: -100))
        XCTAssertNil(activeCueText(in: cues, at: 999))
        XCTAssertEqual(activeCueText(in: cues, at: 1_000), "First line")
        XCTAssertEqual(activeCueText(in: cues, at: 1_750), "First line")
        XCTAssertEqual(activeCueText(in: cues, at: 2_500), "First line")
        XCTAssertNil(activeCueText(in: cues, at: 2_501))
        XCTAssertNil(activeCueText(in: cues, at: 3_999))
        XCTAssertEqual(activeCueText(in: cues, at: 4_000), "Second line")
        XCTAssertEqual(activeCueText(in: cues, at: 6_000), "Second line")
        XCTAssertEqual(activeCueText(in: cues, at: 8_500), "Third line")
        XCTAssertNil(activeCueText(in: cues, at: 9_501))

        let subs = SubtitleList.with {
            $0.languages = [
                SubtitleLanguage.with {
                    $0.lang = "en"
                    $0.label = "English"
                    $0.files = [
                        SubtitleFile.with { $0.id = "en-1" },
                        SubtitleFile.with { $0.id = "en-2" },
                    ]
                },
                SubtitleLanguage.with {
                    $0.lang = "fr"
                    $0.label = "French"
                    $0.files = [SubtitleFile.with { $0.id = "fr-1" }]
                },
            ]
        }

        let playMulti = PlayView(
            activeSubtitleFile: "en-1",
            ratePercent: 125,
            state: .playing,
            subtitles: subs,
            title: try TitleKey("movie:101")
        )
        XCTAssertEqual(currentRatePercent(for: playMulti), 125)
        XCTAssertEqual(sidecarLanguages(for: playMulti).count, 2)
        XCTAssertEqual(activeSidecarFileId(for: playMulti), "en-1")
        XCTAssertTrue(activeSidecarHasMultipleFiles(for: playMulti))

        let playSingle = PlayView(
            activeSubtitleFile: "fr-1",
            state: .playing,
            subtitles: subs,
            title: try TitleKey("movie:101")
        )
        XCTAssertEqual(currentRatePercent(for: playSingle), 100)
        XCTAssertEqual(activeSidecarFileId(for: playSingle), "fr-1")
        XCTAssertFalse(activeSidecarHasMultipleFiles(for: playSingle))
    }
}
