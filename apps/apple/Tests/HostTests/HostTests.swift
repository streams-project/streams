import Adapters
import Contract
import CoreHost
import Foundation
import Ports
import XCTest

private final class FakeNetwork: Network, @unchecked Sendable {
    private let lock = NSLock()
    var calls: [Call] = []
    var responder: (Call) -> Answer

    init(responder: @escaping (Call) -> Answer) {
        self.responder = responder
    }

    func send(_ call: Call, done: @escaping @Sendable (Answer) -> Void) {
        lock.lock()
        calls.append(call)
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
    private var values: [String: String] = [:]
    var failWrites = false

    func get(_ name: String) -> String? {
        lock.lock(); defer { lock.unlock() }
        return values[name]
    }

    @discardableResult
    func put(_ name: String, _ value: String) -> Bool {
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
    private var values: [String: String] = [:]

    func get(_ key: String) -> String? {
        lock.lock(); defer { lock.unlock() }
        return values[key]
    }

    func put(_ key: String, _ value: String) {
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
    var nowPlayingUpdates: [(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool)] = []
    private var listener: ((Int64, DriverEvent) -> Void)?

    func command(_ given: DriverCommand) {
        commands.append(given)
    }

    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {
        listener = report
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

private func loadHelloFixture(accountsRequired: Bool?) throws -> (jsonString: String, decoded: Hello) {
    let repoRoot = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // HostTests
        .deletingLastPathComponent() // Tests
        .deletingLastPathComponent() // apple
        .deletingLastPathComponent() // apps
        .deletingLastPathComponent() // repo root
    let fixtureURL = repoRoot.appendingPathComponent("platform/contract/fixtures/2026-11-05/valid/Hello.basic.json")
    var json = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: fixtureURL)) as? [String: Any])
    var features = (json["features"] as? [String: Any]) ?? [:]
    if let accountsRequired {
        features["accounts_required"] = accountsRequired
    } else {
        features.removeValue(forKey: "accounts_required")
    }
    json["features"] = features
    let data = try JSONSerialization.data(withJSONObject: json)
    let decoded = try JSONDecoder().decode(Hello.self, from: data)
    return (String(decoding: data, as: UTF8.self), decoded)
}

final class HostTests: XCTestCase {
    func testNativeCoreExportsAbi1() {
        XCTAssertEqual(NativeCore.abi(), 1)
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
        let (helloJSON, expectedHello) = try loadHelloFixture(accountsRequired: false)
        let stringsJSON = """
        {
          "lang": "en",
          "dir": "ltr",
          "texts": {"common.play": "Play", "home.title": "Home"}
        }
        """
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, text: helloJSON, etag: nil)
            }
            if call.url.contains("/v1/strings/") {
                return .reply(status: 200, text: stringsJSON, etag: nil)
            }
            return .reply(status: 404, text: "{}", etag: nil)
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
        let pauseCountBefore = player.commands.filter { if case .pause = $0 { return true }; return false }.count
        host.shown(false)
        try await Task.sleep(nanoseconds: 100_000_000)
        let pauseCountAfterPip = player.commands.filter { if case .pause = $0 { return true }; return false }.count
        XCTAssertEqual(pauseCountBefore, pauseCountAfterPip, "Host.shown(false) must not pause while PiP is active")
    }

    @MainActor
    func testSeenTakeDefaultsAccountsRequiredToTrueWhenAbsent() throws {
        let seen = Seen()
        let (_, hello) = try loadHelloFixture(accountsRequired: nil)
        seen.take(hello)
        XCTAssertEqual(seen.brand, hello.brand.name)
        XCTAssertTrue(seen.accountsRequired)
    }

    @MainActor
    func testStartupLatencyAndRealAvPlayerPlaybackAndErrorRecovery() async throws {
        let (helloJSON, expectedHello) = try loadHelloFixture(accountsRequired: false)
        let stringsJSON = """
        {"lang":"en","dir":"ltr","texts":{"common.play":"Play","nav.home":"Home"}}
        """
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") { return .reply(status: 200, text: helloJSON, etag: nil) }
            if call.url.contains("/v1/strings/") { return .reply(status: 200, text: stringsJSON, etag: nil) }
            return .reply(status: 404, text: "{}", etag: nil)
        }
        let start = Date()
        let host = Host(
            network: network,
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: RecordingPlayer(),
            reel: NullReel(),
            pictures: NullPictures(),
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
        var sawTracks: DriverEventTracks?
        var sawPosition = false
        var sawError = false
        let openStart = Date()

        av.listen { gen, ev in
            events.append(ev)
            switch ev {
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

        av.command(.open(DriverCommandOpen(
            generation: 1,
            headers: [:],
            startAtMs: 0,
            url: "file://\(mp4Path)"
        )))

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
            av.command(.selectText(DriverCommandSelectText(track: textTrack.id)))
        }
        av.command(.close(DriverCommandClose()))

        // Error recovery check on missing file (generation 2)
        av.command(.open(DriverCommandOpen(
            generation: 2,
            headers: [:],
            startAtMs: 0,
            url: "file:///tmp/streams-apple-e2e/does-not-exist.mp4"
        )))
        for _ in 0..<60 {
            if sawError { break }
            try await Task.sleep(nanoseconds: 50_000_000)
        }
        print("METRICS avplayer_missing_file_error_reported=\(sawError)")
        XCTAssertTrue(sawError, "Expected .error event from AvPlayer on missing media")
        av.command(.close(DriverCommandClose()))
    }

    @MainActor
    func testActionRequestWaitsForCoreTokenRefreshOn401AndResolvesOnRetry() async throws {
        let (helloJSON, _) = try loadHelloFixture(accountsRequired: true)
        let stringsJSON = """
        {"lang":"en","dir":"ltr","texts":{"common.play":"Play"}}
        """
        let lock = NSLock()
        var devicesCalls = 0
        var refreshCalls = 0
        let network = FakeNetwork { call in
            if call.url.hasSuffix("/v1/hello") {
                return .reply(status: 200, text: helloJSON, etag: nil)
            }
            if call.url.contains("/v1/strings/") {
                return .reply(status: 200, text: stringsJSON, etag: nil)
            }
            if call.url.hasSuffix("/v1/auth/password") {
                return .reply(
                    status: 200,
                    text: #"{"access_token":"old-access","refresh_token":"refresh-1","expires_in":900,"user_id":"u1","email":"ada@example.test"}"#,
                    etag: nil
                )
            }
            if call.url.hasSuffix("/v1/profiles") {
                return .reply(status: 200, text: #"{"profiles":[]}"#, etag: nil)
            }
            if call.url.hasSuffix("/v1/auth/refresh") {
                lock.lock(); refreshCalls += 1; lock.unlock()
                return .reply(
                    status: 200,
                    text: #"{"access_token":"fresh-access","refresh_token":"refresh-2","expires_in":900,"user_id":"u1","email":"ada@example.test"}"#,
                    etag: nil
                )
            }
            if call.url.hasSuffix("/v1/devices") {
                lock.lock()
                devicesCalls += 1
                let n = devicesCalls
                lock.unlock()
                if n == 1 {
                    XCTAssertEqual(call.headers["Authorization"], "Bearer old-access")
                    return .reply(status: 401, text: #"{"code":"unauthorized","label":"error.unauthorized"}"#, etag: nil)
                }
                XCTAssertEqual(call.headers["Authorization"], "Bearer fresh-access")
                return .reply(status: 200, text: #"{"devices":[]}"#, etag: nil)
            }
            return .reply(status: 404, text: "{}", etag: nil)
        }

        let host = Host(
            network: network,
            secrets: MemorySecrets(),
            store: MemoryStore(),
            player: RecordingPlayer(),
            reel: NullReel(),
            pictures: NullPictures(),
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
        XCTAssertEqual(body, #"{"devices":[]}"#, "Expected Host.read to wait for Core's 401 token refresh and return the retried 200 body")
        let (finalDevices, finalRefreshes) = lock.withLock { (devicesCalls, refreshCalls) }
        XCTAssertEqual(finalDevices, 2)
        XCTAssertEqual(finalRefreshes, 1)
    }
}
