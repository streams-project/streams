import Adapters
import Contract
import CoreHost
import Foundation
import MediaPlayer
import Ports
import SwiftProtobuf
import XCTest

private final class FakeNetwork: Network, @unchecked Sendable {
    private let lock = NSLock()
    var calls: [Call] = []
    var responder: (Call) -> Answer
    private let hold: (Call, @escaping @Sendable (Answer) -> Void) -> Bool

    init(
        hold: @escaping (Call, @escaping @Sendable (Answer) -> Void) -> Bool = { _, _ in false },
        responder: @escaping (Call) -> Answer
    ) {
        self.hold = hold
        self.responder = responder
    }

    func send(_ call: Call, done: @escaping @Sendable (Answer) -> Void) {
        lock.lock()
        calls.append(call)
        if hold(call, done) {
            lock.unlock()
            return
        }
        let answer = responder(call)
        lock.unlock()
        DispatchQueue.global().async { done(answer) }
    }

    func watch(_ changed: @escaping @Sendable (Bool) -> Void) {
        changed(true)
    }
}

private final class MemorySecrets: Secrets, @unchecked Sendable {
    private let lock = NSLock()
    private var values: [String: Data] = [:]
    var failWrites = false

    func get(_ name: String) -> Data? {
        lock.lock(); defer { lock.unlock() }
        return values[name]
    }

    @discardableResult
    func put(_ name: String, _ value: Data) -> Bool {
        lock.lock(); defer { lock.unlock() }
        if failWrites { return false }
        values[name] = value
        return true
    }

    func drop(_ name: String) {
        lock.lock(); defer { lock.unlock() }
        values.removeValue(forKey: name)
    }
}

private final class MemoryStore: Store, @unchecked Sendable {
    private let lock = NSLock()
    private var values: [String: Data] = [:]

    func get(_ key: String) -> Data? {
        lock.lock(); defer { lock.unlock() }
        return values[key]
    }

    func put(_ key: String, _ value: Data) {
        lock.lock(); defer { lock.unlock() }
        values[key] = value
    }

    func delete(_ key: String) {
        lock.lock(); defer { lock.unlock() }
        values.removeValue(forKey: key)
    }

    func keys(_ prefix: String) -> [String] {
        lock.lock(); defer { lock.unlock() }
        return values.keys.filter { $0.hasPrefix(prefix) }.sorted()
    }
}

private final class RecordingPlayer: Player {
    var commands: [DriverCommand] = []
    var isPipActive = false
    var isPipSupported = true
    var shutdownCalls = 0
    var nowPlayingUpdates: [(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool)] = []
    private var listener: ((Int64, DriverEvent) -> Void)?
    private(set) var remoteHandler: ((Action) -> Void)?

    func shutdown() {
        shutdownCalls += 1
        remoteHandler = nil
    }

    func command(_ given: DriverCommand) {
        commands.append(given)
    }

    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {
        listener = report
    }

    func emit(_ generation: Int64, _ event: DriverEvent) {
        listener?(generation, event)
    }

    func setRemoteHandler(_ handler: @escaping (Action) -> Void) {
        remoteHandler = handler
    }

    func picture(_ context: Any) -> Any { NSObject() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
    var isPictureInPictureSupported: Bool { isPipSupported }
    var isPictureInPictureActive: Bool { isPipActive }

    func updateNowPlaying(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool) {
        nowPlayingUpdates.append((title, subtitle, durationMs, positionMs, isPlaying))
    }
}

private final class NullReel: Reel {
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any { NSObject() }
    func play(_ picture: Any, _ on: Bool) {}
    func release(_ picture: Any) {}
    func hold(_ still: Bool) {}
}

private final class NullPictures: Pictures, @unchecked Sendable {
    func fetch(_ want: Want, done: @escaping (Ports.Picture) -> Void) -> Stop {
        DispatchQueue.main.async { done(.unpainted(reason: "test")) }
        return Stop {}
    }
    func warm(_ want: Want, done: @escaping () -> Void) { done() }
    func kept(_ want: Want) -> Ports.Picture? { nil }
}

private func makeHelloFixture(accountsRequired: Bool?) throws -> (bytes: Data, decoded: Hello) {
    let ymd = UInt64(wireVersion.filter(\.isNumber))!
    let hello = Hello.with {
        $0.contract = VersionRange.with {
            $0.min = ContractDate.with { $0.ymd = ymd }
            $0.max = ContractDate.with { $0.ymd = ymd }
        }
        $0.features = Features.with {
            if let accountsRequired { $0.accountsRequired = accountsRequired }
        }
        $0.limits = Limits.with {
            $0.profilesMax = 5
            $0.profileNameMax = 24
            $0.pinDigits = 4
            $0.passwordMin = 8
            $0.stepUpS = 300
            $0.phoneDigitsMin = 7
            $0.phoneDigitsMax = 15
            $0.blockedTitleMax = 64
            $0.blockedTitlesMax = 50
            $0.nameMax = 64
            $0.handleMin = 3
            $0.handleMax = 24
            $0.codeDigits = 6
            $0.codeValidS = 300
            $0.commandBatchMax = 50
        }
        $0.playback = true
        $0.brand = BrandValues.with {
            $0.name = "Example"
            $0.supportEmail = "support@example.test"
        }
        $0.ttlS = 60
    }
    return (try hello.serializedData(), hello)
}

private func makeStringsBytes(_ texts: [String: String]) throws -> Data {
    try Strings.with {
        $0.lang = "en"
        $0.dir = .ltr
        $0.texts = TextMap.with { $0.values = texts }
    }.serializedData()
}

final class HostTests: XCTestCase {
    func testNativeCoreExportsAbi2() {
        XCTAssertEqual(NativeCore.abi(), 2)
        XCTAssertEqual(NativeCore.abi(), abiVersion)
    }

    func testThisDeviceOsMatchesPlatform() {
        #if os(tvOS)
        XCTAssertEqual(ThisDevice.os, "tvos")
        #elseif os(visionOS)
        XCTAssertEqual(ThisDevice.os, "visionos")
        #elseif os(macOS)
        XCTAssertEqual(ThisDevice.os, "macos")
        XCTAssertEqual(ThisDevice.deviceClass, .desktop)
        XCTAssertEqual(ThisDevice.form, .desktop)
        #else
        XCTAssertEqual(ThisDevice.os, "ios")
        #endif
    }

    @MainActor
    func testHostStartsAndExchangesHelloAndStringsWithRealCore() async throws {
        let (helloBytes, expectedHello) = try makeHelloFixture(accountsRequired: false)
        let stringsBytes = try makeStringsBytes(["common.play": "Play", "home.title": "Home"])
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, body: helloBytes, etag: nil)
            }
            if call.url.contains("/v1/strings/") {
                return .reply(status: 200, body: stringsBytes, etag: nil)
            }
            return .reply(status: 404, body: Data(), etag: nil)
        }
        let secrets = MemorySecrets()
        let store = MemoryStore()
        let player = RecordingPlayer()
        let host = Host(
            network: network,
            secrets: secrets,
            store: store,
            player: player,
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:8080"
        )

        var sawHello = false
        for _ in 0..<60 {
            if host.seen.brand == expectedHello.brand.name && host.seen.accountsRequired == false {
                sawHello = true
                break
            }
            try await Task.sleep(nanoseconds: 50_000_000)
        }

        XCTAssertTrue(sawHello, "Expected real Rust core to parse /v1/hello and update Seen.brand/accountsRequired; got brand='\(host.seen.brand)', accountsRequired=\(host.seen.accountsRequired), calls=\(network.calls.map(\.url))")
        XCTAssertNotNil(host.seen.route)
        XCTAssertFalse(network.calls.isEmpty)
        XCTAssertTrue(network.calls.contains(where: { $0.url.hasSuffix("/v1/hello") }))

        // Verify backgrounding while PiP is active does not emit a pause command.
        player.isPipActive = true
        let pauseCountBefore = player.commands.filter { if case .pause = $0.op { return true }; return false }.count
        host.shown(false)
        try await Task.sleep(nanoseconds: 100_000_000)
        let pauseCountAfterPip = player.commands.filter { if case .pause = $0.op { return true }; return false }.count
        XCTAssertEqual(pauseCountBefore, pauseCountAfterPip, "Host.shown(false) must not pause while PiP is active")
    }

    @MainActor
    func testSeenTakeDefaultsAccountsRequiredToTrueWhenAbsent() throws {
        let seen = Seen()
        let (_, hello) = try makeHelloFixture(accountsRequired: nil)
        seen.take(hello)
        XCTAssertEqual(seen.brand, hello.brand.name)
        XCTAssertTrue(seen.accountsRequired)
        // What a page of signing in says about codes and passwords is the server's answer.
        var strict = hello
        strict.limits = Limits.with { $0.codeDigits = 6; $0.passwordMin = 11 }
        seen.take(strict)
        XCTAssertEqual(seen.limits.codeDigits, 6)
        XCTAssertEqual(seen.limits.passwordMin, 11)
    }

    @MainActor
    func testStartupLatencyAndRealAvPlayerPlaybackAndErrorRecovery() async throws {
        let (helloBytes, expectedHello) = try makeHelloFixture(accountsRequired: false)
        let stringsBytes = try makeStringsBytes(["common.play": "Play", "nav.home": "Home"])
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, body: helloBytes, etag: nil) }
            if call.url.contains("/v1/strings/") { return .reply(status: 200, body: stringsBytes, etag: nil) }
            return .reply(status: 404, body: Data(), etag: nil)
        }
        let start = Date()
        let host = Host(
            network: network,
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: RecordingPlayer(),
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:1"
        )
        for _ in 0..<80 {
            if host.seen.brand == expectedHello.brand.name && !host.seen.words.isEmpty { break }
            try await Task.sleep(nanoseconds: 10_000_000)
        }
        let startupMs = Int(Date().timeIntervalSince(start) * 1000)
        print("METRICS core_startup_hello_strings_ms=\(startupMs)")
        XCTAssertEqual(host.seen.brand, expectedHello.brand.name)
        XCTAssertEqual(host.seen.words["common.play"], "Play")

        let mp4Path = "/tmp/streams-apple-e2e/sample.mp4"
        guard FileManager.default.fileExists(atPath: mp4Path) else {
            throw XCTSkip("Local fixture \(mp4Path) missing")
        }

        let av = AvPlayer()
        var events: [DriverEvent] = []
        var firstFrameMs: Int?
        var sawTracks: DriverEvent.Tracks?
        var sawPosition = false
        var sawError = false
        let openStart = Date()

        av.listen { gen, ev in
            events.append(ev)
            switch ev.kind {
            case .firstFrame:
                if gen == 1 && firstFrameMs == nil {
                    firstFrameMs = Int(Date().timeIntervalSince(openStart) * 1000)
                }
            case .tracks(let t):
                if gen == 1 { sawTracks = t }
            case .position(let p):
                if gen == 1 && p.timeMs > 0 { sawPosition = true }
            case .error:
                if gen == 2 { sawError = true }
            default: break
            }
        }

        av.command(DriverCommand.with {
            $0.open = DriverCommand.Open.with {
                $0.generation = 1
                $0.headers = Headers()
                $0.startAtMs = 0
                $0.url = "file://\(mp4Path)"
            }
        })

        for _ in 0..<100 {
            if firstFrameMs != nil && sawTracks != nil && sawPosition { break }
            try await Task.sleep(nanoseconds: 50_000_000)
        }
        print("METRICS avplayer_mp4 first_frame_ms=\(firstFrameMs ?? -1) audio_tracks=\(sawTracks?.audio.count ?? -1) text_tracks=\(sawTracks?.text.count ?? -1) saw_position=\(sawPosition)")
        XCTAssertNotNil(firstFrameMs, "Expected .firstFrame from real AvPlayer on sample.mp4")
        XCTAssertNotNil(sawTracks, "Expected .tracks from real AvPlayer on sample.mp4")

        // Seek + pause + close
        av.command(.seek(DriverCommandSeek(toMs: 2000)))
        try await Task.sleep(nanoseconds: 400_000_000)
        let afterSeek = av.now()
        print("METRICS avplayer_mp4_after_seek_ms=\(afterSeek)")
        XCTAssertGreaterThanOrEqual(afterSeek, 1500)

        av.command(.pause(DriverCommandPause()))
        if let textTrack = sawTracks?.text.first {
            av.command(DriverCommand.with {
                $0.selectText = DriverCommand.SelectText.with { $0.track = textTrack.id }
            })
        }
        av.command(DriverCommand.with { $0.close = DriverCommand.Close() })

        // Error recovery check on missing file (generation 2)
        av.command(DriverCommand.with {
            $0.open = DriverCommand.Open.with {
                $0.generation = 2
                $0.headers = Headers()
                $0.startAtMs = 0
                $0.url = "file:///tmp/streams-apple-e2e/does-not-exist.mp4"
            }
        })
        for _ in 0..<60 {
            if sawError { break }
            try await Task.sleep(nanoseconds: 50_000_000)
        }
        print("METRICS avplayer_missing_file_error_reported=\(sawError)")
        XCTAssertTrue(sawError, "Expected .error event from AvPlayer on missing media")
        av.command(DriverCommand.with { $0.close = DriverCommand.Close() })
    }

    @MainActor
    func testActionRequestWaitsForCoreTokenRefreshOn401AndResolvesOnRetry() async throws {
        let (helloBytes, _) = try makeHelloFixture(accountsRequired: true)
        let stringsBytes = try makeStringsBytes(["common.play": "Play"])
        let oldSignedInBytes = try SignedIn.with {
            $0.accessToken = "old-access"
            $0.refreshToken = "refresh-1"
            $0.expiresIn = 900
            $0.userID = "u1"
            $0.email = "ada@example.test"
        }.serializedData()
        let freshSignedInBytes = try SignedIn.with {
            $0.accessToken = "fresh-access"
            $0.refreshToken = "refresh-2"
            $0.expiresIn = 900
            $0.userID = "u1"
            $0.email = "ada@example.test"
        }.serializedData()
        let emptyProfilesBytes = try ProfileList().serializedData()
        let unauthorizedBytes = try ErrorBody.with {
            $0.code = .unauthorized
            $0.label = "error.unauthorized"
            $0.build = "test"
        }.serializedData()
        let expectedDevices = DeviceList.with {
            $0.devices = [
                DeviceSession.with {
                    $0.id = "dev-1"
                    $0.name = "MacBook Pro"
                    $0.`class` = .desktop
                    $0.lastSeenMs = 1_700_000_000_000
                    $0.current = true
                }
            ]
        }
        let expectedDevicesBytes = try expectedDevices.serializedData()

        let lock = NSLock()
        var devicesCalls = 0
        var refreshCalls = 0
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, body: helloBytes, etag: nil)
            }
            if call.url.contains("/v1/strings/") {
                return .reply(status: 200, body: stringsBytes, etag: nil)
            }
            if call.url.hasSuffix("/v1/auth/password") {
                return .reply(status: 200, body: oldSignedInBytes, etag: nil)
            }
            if call.url.hasSuffix("/v1/profiles") {
                return .reply(status: 200, body: emptyProfilesBytes, etag: nil)
            }
            if call.url.hasSuffix("/v1/auth/refresh") {
                lock.lock(); refreshCalls += 1; lock.unlock()
                return .reply(status: 200, body: freshSignedInBytes, etag: nil)
            }
            if call.url.hasSuffix("/v1/devices") {
                lock.lock()
                devicesCalls += 1
                let n = devicesCalls
                lock.unlock()
                if n == 1 {
                    XCTAssertEqual(call.headers["Authorization"], "Bearer old-access")
                    return .reply(status: 401, body: unauthorizedBytes, etag: nil)
                }
                XCTAssertEqual(call.headers["Authorization"], "Bearer fresh-access")
                return .reply(status: 200, body: expectedDevicesBytes, etag: nil)
            }
            return .reply(status: 404, body: Data(), etag: nil)
        }

        let host = Host(
            network: network,
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: RecordingPlayer(),
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:8080"
        )

        // Wait for /v1/hello before signing in.
        for _ in 0..<60 {
            if !host.seen.brand.isEmpty { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        host.act(.signIn(ActionSignIn(email: "ada@example.test", password: "correct horse battery")))
        for _ in 0..<60 {
            if network.calls.contains(where: { $0.url.hasSuffix("/v1/profiles") }) { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }

        let body = await host.read("/v1/devices")
        XCTAssertEqual(body, expectedDevicesBytes, "Expected Host.read to wait for Core's 401 token refresh and return the retried 200 body")
        let decoded = try body.map { try DeviceList(serializedBytes: $0) }
        XCTAssertEqual(decoded, expectedDevices)
        let (finalDevices, finalRefreshes) = lock.withLock { (devicesCalls, refreshCalls) }
        XCTAssertEqual(finalDevices, 2)
        XCTAssertEqual(finalRefreshes, 1)
    }

    @MainActor
    func testActionSetRateAndSidecarSubtitlesThroughRealCore() async throws {
        let (helloBytes, _) = try makeHelloFixture(accountsRequired: false)
        let stringsBytes = try makeStringsBytes(["common.play": "Play", "player.speed": "Playback speed"])
        let playAnswerBytes = try PlayAnswer.with {
            $0.playID = "play-1"
            $0.startAtMs = 0
            $0.dropped = 0
            $0.more = false
            $0.attempts = [
                Attempt.with {
                    $0.id = "att-1"
                    $0.url = "http://127.0.0.1:8080/stream.m3u8"
                    $0.kind = .hls
                    $0.group = "g1"
                    $0.headers = Headers()
                    $0.verified = true
                }
            ]
        }.serializedData()
        let subtitleListBytes = try SubtitleList.with {
            $0.languages = [
                SubtitleLanguage.with {
                    $0.lang = "en"
                    $0.label = "English"
                    $0.files = [
                        SubtitleFile.with { $0.id = "sub-en-1" },
                        SubtitleFile.with { $0.id = "sub-en-2" },
                    ]
                },
                SubtitleLanguage.with {
                    $0.lang = "es"
                    $0.label = "Spanish"
                    $0.files = [
                        SubtitleFile.with { $0.id = "sub-es-1" },
                    ]
                },
            ]
        }.serializedData()

        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, body: helloBytes, etag: nil)
            }
            if call.url.contains("/v1/strings/") {
                return .reply(status: 200, body: stringsBytes, etag: nil)
            }
            if call.url.hasSuffix("/v1/play") {
                return .reply(status: 200, body: playAnswerBytes, etag: nil)
            }
            if call.url.contains("/v1/subtitles") {
                return .reply(status: 200, body: subtitleListBytes, etag: nil)
            }
            return .reply(status: 404, body: Data(), etag: nil)
        }

        let player = RecordingPlayer()
        let host = Host(
            network: network,
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: player,
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:8080"
        )

        // Wait for /v1/hello before starting playback.
        for _ in 0..<80 {
            if !host.seen.brand.isEmpty { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertFalse(host.seen.brand.isEmpty)

        host.act(.play(ActionPlay(title: try TitleKey("movie:550"))))

        // Wait for Core to open the attempt and load /v1/subtitles.
        for _ in 0..<100 {
            let opened = player.commands.contains { if case .open = $0.op { return true }; return false }
            if opened && host.seen.play?.hasSubtitles == true { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertTrue(player.commands.contains { if case .open = $0.op { return true }; return false })
        XCTAssertEqual(host.seen.play?.subtitles.languages.count, 2)

        // 1. SetRate(150) updates PlayView.ratePercent and emits DriverCommand.rate(150).
        host.act(.setRate(ActionSetRate(percent: 150)))
        for _ in 0..<60 {
            if host.seen.play?.ratePercent == 150 { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.hasRatePercent, true)
        XCTAssertEqual(host.seen.play?.ratePercent, 150)
        XCTAssertTrue(player.commands.contains {
            if case .rate(let r) = $0.op { return r.percent == 150 }
            return false
        })

        // 2. SetRate(999) clamps to 400 in Core.
        host.act(.setRate(ActionSetRate(percent: 999)))
        for _ in 0..<60 {
            if host.seen.play?.ratePercent == 400 { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.ratePercent, 400)
        XCTAssertTrue(player.commands.contains {
            if case .rate(let r) = $0.op { return r.percent == 400 }
            return false
        })

        // 3. SetRate(100) clears PlayView.ratePercent (absent when 100) and emits DriverCommand.rate(100).
        host.act(.setRate(ActionSetRate(percent: 100)))
        for _ in 0..<60 {
            if host.seen.play?.hasRatePercent == false { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.hasRatePercent, false)
        XCTAssertTrue(player.commands.contains {
            if case .rate(let r) = $0.op { return r.percent == 100 }
            return false
        })

        // 4. SelectText with sidecar file id selects sidecar and disables embedded driver text.
        host.act(.selectText(ActionSelectText(track: "sub-en-1")))
        for _ in 0..<60 {
            if host.seen.play?.activeSubtitleFile == "sub-en-1" { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.activeSubtitleFile, "sub-en-1")
        XCTAssertTrue(player.commands.contains {
            if case .selectText(let t) = $0.op { return !t.hasTrack }
            return false
        })

        // 5. NextSubtitleFile cycles to second file in active language, then wraps back.
        host.act(.nextSubtitleFile(ActionNextSubtitleFile()))
        for _ in 0..<60 {
            if host.seen.play?.activeSubtitleFile == "sub-en-2" { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.activeSubtitleFile, "sub-en-2")

        host.act(.nextSubtitleFile(ActionNextSubtitleFile()))
        for _ in 0..<60 {
            if host.seen.play?.activeSubtitleFile == "sub-en-1" { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.activeSubtitleFile, "sub-en-1")

        // 6. SelectText(nil) clears activeSubtitleFile.
        host.act(.selectText(ActionSelectText(track: nil)))
        for _ in 0..<60 {
            if host.seen.play?.hasActiveSubtitleFile == false { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(host.seen.play?.hasActiveSubtitleFile, false)

        // 7. ActionStop emits DriverCommand.close so leaving Watch stops audio.
        host.act(.stop(ActionStop()))
        for _ in 0..<60 {
            if player.commands.contains(where: { if case .close = $0.op { return true }; return false }) { break }
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertTrue(player.commands.contains { if case .close = $0.op { return true }; return false })
    }

    @MainActor
    func testLateGenreAnswerCannotReplaceTheGenreOnScreen() async throws {
        let (hello, _) = try makeHelloFixture(accountsRequired: false)
        let strings = try makeStringsBytes(["common.play": "Play"])
        let home = try Screen.with { $0.name = .home; $0.ttlS = 60 }.serializedData()
        func body(_ name: String) throws -> Data {
            try Screen.with {
                $0.name = .genre
                $0.ttlS = 60
                $0.sections = [Section.with { $0.id = name }]
            }.serializedData()
        }
        let lock = NSLock()
        var answers: [String: @Sendable (Answer) -> Void] = [:]
        let drama = expectation(description: "Drama requested")
        let comedy = expectation(description: "Comedy requested")
        let network = FakeNetwork(hold: { call, done in
            guard call.url.contains("/v1/screens/genre?genre="),
                  let genre = call.url.components(separatedBy: "/v1/screens/genre?genre=").last,
                  genre == "18" || genre == "35" else { return false }
            lock.withLock { answers[genre] = done }
            (genre == "18" ? drama : comedy).fulfill()
            return true
        }) { call in
            if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, body: hello, etag: nil) }
            if call.url.contains("/v1/strings/") { return .reply(status: 200, body: strings, etag: nil) }
            if call.url.hasSuffix("/v1/nav") { return .reply(status: 200, body: Data(), etag: nil) }
            if call.url.hasSuffix("/v1/screens/home") { return .reply(status: 200, body: home, etag: nil) }
            return .reply(status: 404, body: Data(), etag: nil)
        }
        let host = Host(
            network: network, secrets: MemorySecrets(), store: MemoryStore(),
            player: RecordingPlayer(), reel: NullReel(), pictures: NullPictures(),
            downloads: nil, deviceClass: .desktop, form: .desktop, version: "0.1.0",
            os: ThisDevice.os, server: "http://127.0.0.1:8080"
        )
        defer { host.shutdown() }
        func waitUntil(_ condition: () -> Bool) async throws {
            for _ in 0..<80 {
                if condition() { return }
                try await Task.sleep(for: .milliseconds(25))
            }
            XCTFail("Expected the Mac host to apply the page change")
        }
        try await waitUntil { host.seen.screen?.name == .home }
        host.go("/browse/genre/18")
        await fulfillment(of: [drama], timeout: 2)
        host.go("/browse/genre/35")
        await fulfillment(of: [comedy], timeout: 2)
        try await waitUntil { host.seen.route?.genre == "35" }
        let beforeAnswer = host.seen.screen

        let new = lock.withLock { answers.removeValue(forKey: "35") }
        try XCTUnwrap(new)(.reply(status: 200, body: body("comedy"), etag: nil))
        try await waitUntil { host.seen.screen?.sections.first?.id == "comedy" }
        let old = lock.withLock { answers.removeValue(forKey: "18") }
        try XCTUnwrap(old)(.reply(status: 200, body: body("drama"), etag: nil))
        await withCheckedContinuation { done in
            host.ask("/v1/strings/en") { _, _ in done.resume() }
        }
        await Task.yield()

        XCTAssertEqual(host.seen.route?.genre, "35")
        XCTAssertEqual(host.seen.screen?.sections.first?.id, "comedy", "late Drama rows replaced Comedy")
        XCTAssertNil(beforeAnswer, "the old page stayed loaded while Comedy was waiting")
    }

    private func inside(_ profile: String) -> View {
        View.with {
            $0.session = SessionView.with {
                $0.state = .signedIn
                $0.profile = profile
                $0.scope = "u1/\(profile)"
            }
        }
    }

    @MainActor
    func testNothingOfTheProfileThatWasLeftStaysOnScreen() {
        let seen = Seen()
        seen.take(inside("p1"))
        seen.setScreen(Screen.with { $0.name = .home }, origin: ScreenOrigin(path: "/v1/screens/home", profile: "p1", scope: "u1/p1"))
        seen.nav = [NavItem.with { $0.label = "Games" }]
        seen.detail = TitleDetail.with { $0.name = "For a grown up" }
        seen.unreadNotifications = 3
        seen.take(inside("p1"))
        XCTAssertNotNil(seen.screen, "the same profile said again")
        XCTAssertNotNil(seen.detail)
        XCTAssertEqual(seen.nav.count, 1)
        seen.take(inside("p2"))
        XCTAssertNil(seen.screen)
        XCTAssertNil(seen.detail)
        XCTAssertEqual(seen.nav.count, 0)
        XCTAssertEqual(seen.unreadNotifications, 0)
    }

    @MainActor
    func testWhoIsWatchingIsAskedUntilTheCoreSaysItIsAnswered() {
        func gate(_ ask: Bool) -> View { .with { $0.gate = .with { $0.ask = ask } } }
        let seen = Seen()
        seen.route = RouteTarget.with { $0.target = .watch }
        seen.take(inside("p1"))
        seen.take(gate(true))
        XCTAssertFalse(seen.asksWho, "there is nobody to choose yet")
        seen.profiles = [Profile.with { $0.id = "p1" }]
        XCTAssertTrue(seen.asksWho)
        XCTAssertEqual(seen.stands?.target, .profiles)
        XCTAssertEqual(seen.route?.target, .watch, "where the core says is kept")
        seen.take(View())
        seen.take(inside("p1"))
        XCTAssertTrue(seen.asksWho, "a view that says nothing of it changes nothing")
        seen.take(gate(false))
        XCTAssertFalse(seen.asksWho)
        XCTAssertEqual(seen.stands?.target, .watch)
        seen.take(gate(true))
        seen.take(View.with { $0.session = .with { $0.state = .signedOut } })
        XCTAssertFalse(seen.asksWho)
    }

    /// A title, the menu and a screen's own read, all asked for in one profile and answered in the next.
    @MainActor
    func testWhatOneProfileAskedForIsNotShownToTheNext() async throws {
        let (hello, _) = try makeHelloFixture(accountsRequired: true)
        let strings = try makeStringsBytes(["common.play": "Play"])
        let tokens = try SignedIn.with {
            $0.userID = "u1"
            $0.email = "a@b.example"
            $0.accessToken = "a"
            $0.refreshToken = "r"
            $0.expiresIn = 3600
        }.serializedData()
        func entered(_ id: String) throws -> Data {
            try ProfileEntered.with {
                $0.home = .home
                $0.profile = Profile.with {
                    $0.id = id
                    $0.name = id
                    $0.kids = false
                    $0.main = true
                    $0.hasPin_p = false
                }
            }.serializedData()
        }
        let (one, two) = (try entered("p1"), try entered("p2"))
        let title = try TitleDetail.with { $0.name = "For a grown up" }.serializedData()
        let menu = try Nav.with { $0.items = [NavItem.with { $0.label = "Games" }] }.serializedData()
        let lock = NSLock()
        var held: [(String, @Sendable (Answer) -> Void)] = []
        let network = FakeNetwork(hold: { call, done in
            let path = call.url.replacingOccurrences(of: "http://127.0.0.1:8080", with: "")
            guard ["/v1/titles/movie/7", "/v1/titles/movie/8", "/v1/nav", "/v1/devices"].contains(path) else { return false }
            lock.withLock { held.append((path, done)) }
            return true
        }) { call in
            if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, body: hello, etag: nil) }
            if call.url.contains("/v1/strings/") { return .reply(status: 200, body: strings, etag: nil) }
            if call.url.hasSuffix("/v1/auth/password") { return .reply(status: 200, body: tokens, etag: nil) }
            if call.url.hasSuffix("/p1/enter") { return .reply(status: 200, body: one, etag: nil) }
            if call.url.hasSuffix("/p2/enter") { return .reply(status: 200, body: two, etag: nil) }
            return .reply(status: 404, body: Data(), etag: nil)
        }
        let host = Host(
            network: network, secrets: MemorySecrets(), store: MemoryStore(),
            player: RecordingPlayer(), reel: NullReel(), pictures: NullPictures(),
            downloads: nil, deviceClass: .desktop, form: .desktop, version: "0.1.0",
            os: ThisDevice.os, server: "http://127.0.0.1:8080"
        )
        defer { host.shutdown() }
        func waitUntil(_ what: String, _ condition: () -> Bool) async throws {
            for _ in 0..<80 {
                if condition() { return }
                try await Task.sleep(for: .milliseconds(25))
            }
            XCTFail("never: \(what)")
        }
        func asked(_ path: String) -> Bool { lock.withLock { held.contains { $0.0 == path } } }

        try await waitUntil("the door") { host.seen.route?.target == .start }
        host.act(Action.with { $0.signIn = .with { $0.email = "a@b.example"; $0.password = "x" } })
        try await waitUntil("signed in") { host.seen.route?.target == .profiles }
        host.act(Action.with { $0.enterProfile = .with { $0.profile = "p1" } })
        try await waitUntil("in the first") { host.seen.scope == "u1/p1" && asked("/v1/nav") }
        host.go("/title/movie-7")
        try await waitUntil("its title") { asked("/v1/titles/movie/7") }
        var said: [String: Int] = [:]
        host.ask("/v1/titles/movie/8") { status, _ in DispatchQueue.main.async { said["title"] = status } }
        host.ask("/v1/devices") { status, _ in DispatchQueue.main.async { said["devices"] = status } }
        try await waitUntil("its own read") { asked("/v1/titles/movie/8") && asked("/v1/devices") }

        let late = lock.withLock { let all = held; held = []; return all }
        host.act(Action.with { $0.enterProfile = .with { $0.profile = "p2" } })
        try await waitUntil("in the second") { host.seen.scope == "u1/p2" }
        for (path, done) in late {
            done(.reply(status: 200, body: path == "/v1/nav" ? menu : title, etag: nil))
        }
        try await waitUntil("both told") { said.count == 2 }
        XCTAssertNil(host.seen.detail, "a title of the profile before")
        XCTAssertEqual(host.seen.nav.count, 0, "the menu of the profile before")
        XCTAssertEqual(said["title"], 0, "told what the profile before may see")
        XCTAssertEqual(said["devices"], 200, "of the account")
    }

    @MainActor
    func testAccountsOffSkipsDoorAndAccountsOnShowsDoorAndHostWiresRemoteHandler() async throws {
        let (helloOff, _) = try makeHelloFixture(accountsRequired: false)
        let (helloOn, _) = try makeHelloFixture(accountsRequired: true)
        let stringsBytes = try makeStringsBytes(["common.play": "Play"])
        let navBytes = try Nav.with {
            $0.items = [NavItem(id: "home", label: "Home", screen: .home)]
        }.serializedData()
        let homeBytes = try Screen.with {
            $0.name = .home
            $0.ttlS = 60
        }.serializedData()

        let playerOff = RecordingPlayer()
        let hostOff = Host(
            network: FakeNetwork { call in
                if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, body: helloOff, etag: nil) }
                if call.url.contains("/v1/strings/") { return .reply(status: 200, body: stringsBytes, etag: nil) }
                if call.url.hasSuffix("/v1/nav") { return .reply(status: 200, body: navBytes, etag: nil) }
                if call.url.hasSuffix("/v1/screens/home") { return .reply(status: 200, body: homeBytes, etag: nil) }
                return .reply(status: 404, body: Data(), etag: nil)
            },
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: playerOff,
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:8080"
        )
        for _ in 0..<80 {
            if hostOff.seen.route?.target == .home && hostOff.seen.screen != nil { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertEqual(hostOff.seen.route?.target, .home, "accounts_required=false must route straight to Home, never Door")
        XCTAssertNotNil(hostOff.seen.screen, "accounts_required=false must load Home screen")
        XCTAssertNotNil(playerOff.remoteHandler, "Host.init must wire player.setRemoteHandler for all Apple platforms")

        let hostOn = Host(
            network: FakeNetwork { call in
                if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, body: helloOn, etag: nil) }
                if call.url.contains("/v1/strings/") { return .reply(status: 200, body: stringsBytes, etag: nil) }
                return .reply(status: 404, body: Data(), etag: nil)
            },
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: RecordingPlayer(),
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "0.1.0",
            os: ThisDevice.os,
            server: "http://127.0.0.1:8080"
        )
        for _ in 0..<80 {
            if hostOn.seen.route?.target == .start { break }
            try await Task.sleep(nanoseconds: 25_000_000)
        }
        XCTAssertEqual(hostOn.seen.route?.target, .start, "accounts_required=true must route to Door (.start)")
    }

    @MainActor
    func testRealAvPlayerRateActualPositionAndResetAcrossTitles() async throws {
        let mp4Path = "/tmp/streams-apple-e2e/sample.mp4"
        guard FileManager.default.fileExists(atPath: mp4Path) else {
            throw XCTSkip("Local fixture \(mp4Path) missing")
        }

        let av = AvPlayer()
        defer { av.shutdown() }

        func open(_ generation: UInt32) async -> Bool {
            let ready = XCTestExpectation(description: "first frame for generation \(generation)")
            let start = DispatchTime.now().uptimeNanoseconds
            av.listen { run, event in
                if run == Int64(generation), case .firstFrame = event.kind {
                    let elapsed = (DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
                    print("METRICS avplayer_first_frame_ms=\(elapsed) generation=\(generation)")
                    ready.fulfill()
                }
            }
            av.command(DriverCommand.with {
                $0.open = DriverCommand.Open.with {
                    $0.generation = generation
                    $0.headers = Headers()
                    $0.startAtMs = 0
                    $0.url = "file://\(mp4Path)"
                }
            })
            // Use the core's default start deadline. A cold audio device can take longer than
            // three seconds to come up, and there is no playback rate to measure before it does.
            let result = await XCTWaiter.fulfillment(of: [ready], timeout: 15)
            XCTAssertEqual(result, .completed, "Expected generation \(generation) to start")
            return result == .completed
        }
        guard await open(1) else { return }

        // Change speed to 2.0x and measure real position advancement over 600ms wall clock.
        av.command(DriverCommand.with { $0.rate = DriverCommand.Rate.with { $0.percent = 200 } })
        try await Task.sleep(nanoseconds: 100_000_000)
        XCTAssertEqual(av.currentRate, 2.0, accuracy: 0.05)
        let posBeforeFast = av.now()
        try await Task.sleep(nanoseconds: 600_000_000)
        let posAfterFast = av.now()
        let deltaFast = posAfterFast - posBeforeFast
        print("METRICS avplayer_2x_delta_ms_in_600ms=\(deltaFast)")
        XCTAssertGreaterThanOrEqual(deltaFast, 850, "2.0x playback over 600ms wall time should advance >= 850ms of media")

        // Change speed to 0.5x and verify AvPlayer honors sub-1.0x speed.
        av.command(DriverCommand.with { $0.rate = DriverCommand.Rate.with { $0.percent = 50 } })
        try await Task.sleep(nanoseconds: 100_000_000)
        XCTAssertEqual(av.currentRate, 0.5, accuracy: 0.05)

        // Close and open a brand new title without sending .rate -> must reset to 1.0x, not inherit 0.5x!
        av.command(DriverCommand.with { $0.close = DriverCommand.Close() })
        guard await open(2) else { return }
        XCTAssertEqual(av.currentRate, 1.0, accuracy: 0.05, "Opening a new title must reset AVPlayer rate to 1.0x")
        av.command(DriverCommand.with { $0.close = DriverCommand.Close() })
        av.shutdown()
        XCTAssertEqual(av.activeRemoteTargetCount, 0)
    }

    func testAvPlayerShutdownClearsRemoteTargetsAndNowPlaying() {
        let av = AvPlayer()
        XCTAssertEqual(av.activeRemoteTargetCount, 6, "AvPlayer should register 6 MPRemoteCommandCenter targets")
        av.updateNowPlaying(title: "Test Film", subtitle: nil, durationMs: 60_000, positionMs: 5_000, isPlaying: true)
        XCTAssertNotNil(MPNowPlayingInfoCenter.default().nowPlayingInfo)

        av.shutdown()
        XCTAssertEqual(av.activeRemoteTargetCount, 0, "shutdown() must remove all MPRemoteCommandCenter targets")
        XCTAssertNil(MPNowPlayingInfoCenter.default().nowPlayingInfo, "shutdown() must clear Now Playing metadata")

        // Repeated shutdown must remain idempotent and safe.
        av.shutdown()
        XCTAssertEqual(av.activeRemoteTargetCount, 0)
    }

    func testHostShutdownCleansUpPlayerAndCoreAndIsolatesStorage() async throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent("streams-host-test-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let store = FileStore(directory: tempDir)
        store.put("k1", Data("hello".utf8))
        XCTAssertEqual(store.get("k1"), Data("hello".utf8))
        XCTAssertEqual(store.keys("k"), ["k1"])

        let secrets = EphemeralSecrets()
        XCTAssertTrue(secrets.put("s1", Data("secret".utf8)))
        XCTAssertEqual(secrets.get("s1"), Data("secret".utf8))
        secrets.drop("s1")
        XCTAssertNil(secrets.get("s1"))

        let hello = try makeHelloFixture(accountsRequired: false).bytes
        let net = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, body: hello, etag: nil)
            }
            return .reply(status: 404, body: Data(), etag: nil)
        }
        let player = RecordingPlayer()
        let host = Host(
            network: net,
            secrets: secrets,
            store: store,
            player: player,
            reel: NullReel(),
            pictures: NullPictures(),
            downloads: nil,
            deviceClass: .desktop,
            form: .desktop,
            version: "1.0.0",
            os: "macos",
            server: "http://127.0.0.1:19999"
        )
        try await Task.sleep(nanoseconds: 150_000_000)
        XCTAssertNotNil(player.remoteHandler)

        host.shutdown()
        XCTAssertEqual(player.shutdownCalls, 1)
        XCTAssertNil(player.remoteHandler)
        // Idempotent second shutdown must not crash.
        host.shutdown()
    }
}
