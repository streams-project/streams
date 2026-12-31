import AVFoundation
#if canImport(AVKit)
import AVKit
#endif
import CoreMedia
import Contract
import CryptoKit
import Foundation
import MediaPlayer
import Network
import Ports
import Security
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// What this build and this device are. One place reads it, because three core policies key on
/// exactly these fields: the client version floor, the per class start deadline and how long a
/// profile may be left before the gate asks again. A device that calls itself a television is
/// never asked who is watching.
public enum ThisDevice {
    /// From the build target, not from the device: one binary is one operating system.
    public static var os: String {
        #if os(tvOS)
        return "tvos"
        #elseif os(visionOS)
        return "visionos"
        #elseif os(macOS)
        return "macos"
        #else
        return "ios"
        #endif
    }

    public static var deviceClass: DeviceClass {
        #if os(macOS)
        return .desktop
        #elseif canImport(UIKit)
        switch UIDevice.current.userInterfaceIdiom {
        case .phone: return .phone
        case .pad: return .tablet
        case .tv: return .tv
        // A headset or a Mac running this app is held at arm's length on a big picture, and it is
        // nobody's television, so it takes the desktop rules rather than the television's.
        default: return .desktop
        }
        #else
        return .desktop
        #endif
    }

    public static var form: Form {
        #if os(macOS)
        return .desktop
        #elseif canImport(UIKit)
        switch UIDevice.current.userInterfaceIdiom {
        case .phone: return .phone
        case .pad: return .tablet
        case .tv: return .tv
        default: return .desktop
        }
        #else
        return .desktop
        #endif
    }

    /// The version this build was stamped with. A build with none cannot be told apart from an old
    /// one, and the server's version floor would read it as 0, so the build is wrong, not the run.
    public static var version: String {
        guard let text = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String,
              !text.isEmpty else {
            fatalError("this bundle has no CFBundleShortVersionString")
        }
        return text
    }
}

/// The network port, using URLSession and NWPathMonitor. It carries the contract, which is text;
/// pictures have a port of their own (`Pictures.swift`), because a picture is bytes with a cache, a
/// decode and a size behind it and none of that belongs to a surface either.
public final class UrlNetwork: Network, @unchecked Sendable {
    private let session: URLSession
    private let compactCardArt: Bool
    private let monitor = NWPathMonitor()
    private let monitorQueue = DispatchQueue(label: "network.monitor")
    private var isOnline: Bool = true

    public init(compactCardArt: Bool = false) {
        self.compactCardArt = compactCardArt
        let config = URLSessionConfiguration.default
        self.session = URLSession(configuration: config)
    }

    deinit {
        monitor.cancel()
        session.invalidateAndCancel()
    }

    public func watch(_ changed: @escaping @Sendable (Bool) -> Void) {
        monitor.pathUpdateHandler = { path in
            let online = path.status == .satisfied
            changed(online)
        }
        monitor.start(queue: monitorQueue)
    }

    public func send(_ call: Call, done: @escaping @Sendable (Answer) -> Void) {
        guard let url = URL(string: call.url) else {
            done(.noReply(reason: "bad_url"))
            return
        }

        var request = URLRequest(url: url)
        request.httpMethod = call.method
        request.timeoutInterval = Double(call.deadlineMs) / 1000.0
        for (key, value) in call.headers {
            request.setValue(value, forHTTPHeaderField: key)
        }
        let cardPath = url.path.hasPrefix("/v1/screens/")
            || url.path.hasPrefix("/v1/more/")
            || url.path == "/v1/search"
            || (url.path.hasPrefix("/v1/titles/") && !url.path.contains("/seasons/"))
        if compactCardArt && cardPath {
            request.setValue("compact", forHTTPHeaderField: "client-card-art")
        }
        // The media type is the core's, in `call.headers`: this host's handle sends protobuf.
        request.httpBody = call.body

        let task = session.dataTask(with: request) { data, response, error in
            if let error = error as? URLError {
                if error.code == .timedOut {
                    done(.noReply(reason: "timeout"))
                } else {
                    done(.noReply(reason: "offline"))
                }
                return
            }

            guard let http = response as? HTTPURLResponse else {
                done(.noReply(reason: "no_response"))
                return
            }

            let etag = http.value(forHTTPHeaderField: "etag")
            done(.reply(status: http.statusCode, body: data ?? Data(), etag: etag))
        }
        task.resume()
    }

}

/// The secrets port, using the system Keychain.
public final class KeychainSecrets: Secrets, @unchecked Sendable {
    private let service: String

    public init(service: String = "streams.secrets") {
        self.service = service
    }

    /// The bytes as kept. An item an earlier build wrote as text reads back as its UTF-8 bytes,
    /// which is what the core reads a JSON session from (decision 82).
    public func get(_ name: String) -> Data? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: name,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        guard status == errSecSuccess, let data = item as? Data else { return nil }
        return data
    }

    public func put(_ name: String, _ value: Data) -> Bool {
        let data = value
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: name,
        ]
        // This device only, and only while it is unlocked: a session token belongs to the device
        // the viewer signed in on, and must not ride a backup or a transfer onto another one. It is
        // set on the update as well, so an item written by an older build is moved over too.
        let update: [String: Any] = [
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        ]
        let status = SecItemUpdate(query as CFDictionary, update as CFDictionary)
        if status != errSecItemNotFound {
            return status == errSecSuccess
        }
        var attributes = query
        attributes[kSecValueData as String] = data
        attributes[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        return SecItemAdd(attributes as CFDictionary, nil) == errSecSuccess
    }

    public func drop(_ name: String) {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: name,
        ]
        SecItemDelete(query as CFDictionary)
    }
}

/// In-memory secrets port for isolated sessions so test/sandbox launches never touch the system Keychain.
public final class EphemeralSecrets: Secrets, @unchecked Sendable {
    private let lock = NSLock()
    private var values: [String: Data] = [:]

    public init() {}

    public func get(_ name: String) -> Data? {
        lock.lock(); defer { lock.unlock() }
        return values[name]
    }

    @discardableResult
    public func put(_ name: String, _ value: Data) -> Bool {
        lock.lock(); defer { lock.unlock() }
        values[name] = value
        return true
    }

    public func drop(_ name: String) {
        lock.lock(); defer { lock.unlock() }
        values.removeValue(forKey: name)
    }
}

/// The store port, as one file per key in Application Support (or an explicit isolated directory).
public final class FileStore: Store, @unchecked Sendable {
    private let folder: URL
    private let partExtension = ".part"

    public init(directory: URL? = nil) {
        if let directory {
            self.folder = directory
        } else {
            let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
            #if os(macOS)
            let namespace = Bundle.main.bundleIdentifier ?? "streams.mac"
            self.folder = base.appendingPathComponent(namespace, isDirectory: true).appendingPathComponent("store", isDirectory: true)
            #else
            self.folder = base.appendingPathComponent("store", isDirectory: true)
            #endif
        }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    private func fileOf(_ key: String) -> URL {
        let digest = SHA256.hash(data: Data(key.utf8))
        let hex = digest.map { String(format: "%02x", $0) }.joined()
        return folder.appendingPathComponent(hex)
    }

    /// The bytes after the key's line. A value an earlier build wrote reads back as its UTF-8 bytes.
    public func get(_ key: String) -> Data? {
        guard let content = try? Data(contentsOf: fileOf(key)),
              let newline = content.firstIndex(of: UInt8(ascii: "\n")) else { return nil }
        return Data(content[content.index(after: newline)...])
    }

    public func put(_ key: String, _ value: Data) {
        let file = fileOf(key)
        let part = folder.appendingPathComponent(file.lastPathComponent + partExtension)
        let payload = Data("\(key)\n".utf8) + value
        guard (try? payload.write(to: part, options: .atomic)) != nil else { return }
        _ = try? FileManager.default.removeItem(at: file)
        _ = try? FileManager.default.moveItem(at: part, to: file)
    }

    public func delete(_ key: String) {
        let file = fileOf(key)
        try? FileManager.default.removeItem(at: file)
    }

    public func keys(_ prefix: String) -> [String] {
        guard let items = try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil) else {
            return []
        }
        var found: [String] = []
        for item in items where !item.lastPathComponent.hasSuffix(partExtension) {
            // The key's line alone, as bytes: the value after it may be protobuf, which is no text.
            guard let content = try? Data(contentsOf: item) else { continue }
            let line = content.prefix(while: { $0 != UInt8(ascii: "\n") })
            guard let firstLine = String(data: Data(line), encoding: .utf8) else { continue }
            if firstLine.hasPrefix(prefix) {
                found.append(firstLine)
            }
        }
        return found
    }
}

/// The driver's events, as contract.v1 messages (decision 82).
private func driverEvent(_ kind: DriverEvent.OneOf_Kind) -> DriverEvent {
    DriverEvent.with { $0.kind = kind }
}

private func driverPosition(timeMs: Int, durationMs: Int?) -> DriverEvent {
    driverEvent(.position(.with {
        $0.timeMs = UInt64(max(0, timeMs))
        if let durationMs { $0.durationMs = UInt64(max(0, durationMs)) }
    }))
}

private func driverFailed(_ kind: ErrorClass) -> DriverEvent {
    driverEvent(.error(.with { $0.`class` = kind }))
}

/// Subtitle sizes against the system's own, for size 0, 1 and 2.
private let wordSizes: [Double] = [80, 100, 130]
/// Where the subtitle line sits, as a share of the picture from the top, when nothing covers it.
private let wordsHome: Double = 88

/// The player port on AVFoundation. It reports facts, and the core picks every next step.
public final class AvPlayer: Player, @unchecked Sendable {
    private let engine = AVPlayer()
    private var report: (Int64, DriverEvent) -> Void = { _, _ in }
    private var generation: Int64 = 0
    private var firstFrame = false
    private var screen: PlayerScreen?
    private var watching: [NSKeyValueObservation] = []
    private var itemWatching: [NSKeyValueObservation] = []
    private var itemNotes: [NSObjectProtocol] = []
    private var tick: Any?
    private var audioGroup: AVMediaSelectionGroup?
    private var textGroup: AVMediaSelectionGroup?
    private var look = (size: 1, color: "#ffffff", background: "none")
    private var lifted: Float = 0
    private var remoteHandler: ((Action) -> Void)?
    private var remoteTargets: [(MPRemoteCommand, Any)] = []
    private var sessionNotes: [NSObjectProtocol] = []
    private var isShutDown = false
    private var wasPlayingBeforeInterruption = false
    private var nowPlayingTitle: String = ""
    private var nowPlayingSubtitle: String?
    #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
    private var pipController: AVPictureInPictureController?
    private var pipDelegate: PipObserver?
    #endif

    public init() {
        configureAudioSession()
        installRemoteCommands()
        tick = engine.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 1), queue: .main) { [weak self] time in
            guard let self, self.engine.timeControlStatus == .playing else { return }
            let length = self.engine.currentItem?.duration.seconds ?? .nan
            let durationMs = length.isFinite ? Int(length * 1000) : nil
            let timeMs = Int(time.seconds * 1000)
            self.report(self.generation, driverPosition(
                timeMs: timeMs,
                durationMs: durationMs
            ))
            if !self.nowPlayingTitle.isEmpty {
                self.updateNowPlaying(
                    title: self.nowPlayingTitle,
                    subtitle: self.nowPlayingSubtitle,
                    durationMs: Int64(durationMs ?? 0),
                    positionMs: Int64(timeMs),
                    isPlaying: true
                )
            }
        }
        watching.append(engine.observe(\.timeControlStatus) { [weak self] player, _ in
            DispatchQueue.main.async {
                guard let self else { return }
                switch player.timeControlStatus {
                case .waitingToPlayAtSpecifiedRate where player.reasonForWaitingToPlay == .toMinimizeStalls:
                    self.report(self.generation, driverEvent(.stalled(.init())))
                case .playing where self.screen == nil:
                    // With no picture on screen, playing is the first sign that it works.
                    self.saw()
                default: break
                }
            }
        })
    }

    deinit {
        tearDownSynchronously()
    }

    public var activeRemoteTargetCount: Int {
        remoteTargets.count
    }

    public func shutdown() {
        if Thread.isMainThread {
            tearDownSynchronously()
        } else {
            DispatchQueue.main.sync {
                self.tearDownSynchronously()
            }
        }
    }

    private func tearDownSynchronously() {
        guard !isShutDown else { return }
        isShutDown = true
        remoteHandler = nil
        for (command, token) in remoteTargets {
            command.removeTarget(token)
        }
        remoteTargets.removeAll()
        if let tick {
            engine.removeTimeObserver(tick)
            self.tick = nil
        }
        watching.removeAll()
        forget()
        sessionNotes.forEach(NotificationCenter.default.removeObserver)
        sessionNotes.removeAll()
        screen?.ready = nil
        screen?.screen.player = nil
        screen = nil
        #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
        pipController = nil
        pipDelegate = nil
        #endif
        engine.pause()
        engine.defaultRate = 1.0
        engine.replaceCurrentItem(with: nil)
        clearNowPlaying()
    }

    public func setRemoteHandler(_ handler: @escaping (Action) -> Void) {
        self.remoteHandler = handler
    }

    public func airPlayPicker() -> Any? {
        #if canImport(AVKit) && canImport(UIKit) && !os(visionOS)
        let picker = AVRoutePickerView()
        picker.activeTintColor = .white
        picker.tintColor = .white
        return picker
        #else
        return nil
        #endif
    }

    public var isPictureInPictureSupported: Bool {
        #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
        return AVPictureInPictureController.isPictureInPictureSupported()
        #else
        return false
        #endif
    }

    public var isPictureInPictureActive: Bool {
        #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
        return pipController?.isPictureInPictureActive ?? false
        #else
        return false
        #endif
    }

    public func togglePictureInPicture() {
        #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
        DispatchQueue.main.async {
            guard let pip = self.pipController else { return }
            if pip.isPictureInPictureActive {
                pip.stopPictureInPicture()
            } else if pip.isPictureInPicturePossible {
                pip.startPictureInPicture()
            }
        }
        #endif
    }

    public var currentRate: Float {
        engine.timeControlStatus == .playing ? engine.rate : engine.defaultRate
    }

    public func updateNowPlaying(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool) {
        self.nowPlayingTitle = title
        self.nowPlayingSubtitle = subtitle
        let activeRate = engine.rate > 0 ? Double(engine.rate) : Double(engine.defaultRate > 0 ? engine.defaultRate : 1.0)
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: title,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(max(0, positionMs)) / 1000.0,
            MPNowPlayingInfoPropertyPlaybackRate: isPlaying ? activeRate : 0.0,
        ]
        if let subtitle, !subtitle.isEmpty {
            info[MPMediaItemPropertyAlbumTitle] = subtitle
        }
        if durationMs > 0 {
            info[MPMediaItemPropertyPlaybackDuration] = Double(durationMs) / 1000.0
        }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    private func clearNowPlaying() {
        nowPlayingTitle = ""
        nowPlayingSubtitle = nil
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    }

    private func configureAudioSession() {
        #if os(iOS) || os(tvOS) || os(visionOS)
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .moviePlayback)
        sessionNotes.append(NotificationCenter.default.addObserver(
            forName: AVAudioSession.interruptionNotification, object: session, queue: .main
        ) { [weak self] note in
            guard let self,
                  let info = note.userInfo,
                  let rawType = info[AVAudioSessionInterruptionTypeKey] as? UInt,
                  let type = AVAudioSession.InterruptionType(rawValue: rawType) else { return }
            switch type {
            case .began:
                self.wasPlayingBeforeInterruption = self.engine.timeControlStatus == .playing
                self.engine.pause()
            case .ended:
                let rawOpts = info[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
                let opts = AVAudioSession.InterruptionOptions(rawValue: rawOpts)
                if self.wasPlayingBeforeInterruption && opts.contains(.shouldResume) {
                    self.engine.play()
                }
                self.wasPlayingBeforeInterruption = false
            @unknown default:
                break
            }
        })
        sessionNotes.append(NotificationCenter.default.addObserver(
            forName: AVAudioSession.routeChangeNotification, object: session, queue: .main
        ) { [weak self] note in
            guard let self,
                  let info = note.userInfo,
                  let rawReason = info[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  let reason = AVAudioSession.RouteChangeReason(rawValue: rawReason) else { return }
            if reason == .oldDeviceUnavailable {
                self.engine.pause()
            }
        })
        #endif
    }

    private func installRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()
        center.playCommand.isEnabled = true
        center.pauseCommand.isEnabled = true
        center.togglePlayPauseCommand.isEnabled = true
        center.changePlaybackPositionCommand.isEnabled = true
        center.skipForwardCommand.isEnabled = true
        center.skipForwardCommand.preferredIntervals = [10]
        center.skipBackwardCommand.isEnabled = true
        center.skipBackwardCommand.preferredIntervals = [10]

        remoteTargets.append((center.playCommand, center.playCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            if let handler = self.remoteHandler {
                handler(.unpause(ActionUnpause()))
            } else {
                self.engine.play()
            }
            return .success
        }))
        remoteTargets.append((center.pauseCommand, center.pauseCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            if let handler = self.remoteHandler {
                handler(.pause(ActionPause()))
            } else {
                self.engine.pause()
            }
            return .success
        }))
        remoteTargets.append((center.togglePlayPauseCommand, center.togglePlayPauseCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            if self.engine.timeControlStatus == .playing {
                if let handler = self.remoteHandler { handler(.pause(ActionPause())) } else { self.engine.pause() }
            } else {
                if let handler = self.remoteHandler { handler(.unpause(ActionUnpause())) } else { self.engine.play() }
            }
            return .success
        }))
        remoteTargets.append((center.changePlaybackPositionCommand, center.changePlaybackPositionCommand.addTarget { [weak self] event in
            guard let self, let event = event as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            let targetMs = Int(max(0, event.positionTime) * 1000)
            if let handler = self.remoteHandler {
                handler(.seek(ActionSeek(toMs: targetMs)))
            } else {
                self.command(.seek(DriverCommandSeek(toMs: targetMs)))
            }
            return .success
        }))
        remoteTargets.append((center.skipForwardCommand, center.skipForwardCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            let targetMs = Int(self.now() + 10_000)
            if let handler = self.remoteHandler {
                handler(.seek(ActionSeek(toMs: targetMs)))
            } else {
                self.command(.seek(DriverCommandSeek(toMs: targetMs)))
            }
            return .success
        }))
        remoteTargets.append((center.skipBackwardCommand, center.skipBackwardCommand.addTarget { [weak self] _ in
            guard let self else { return .commandFailed }
            let targetMs = Int(max(0, self.now() - 10_000))
            if let handler = self.remoteHandler {
                handler(.seek(ActionSeek(toMs: targetMs)))
            } else {
                self.command(.seek(DriverCommandSeek(toMs: targetMs)))
            }
            return .success
        }))
    }

    private func landed() {
        let at = engine.currentTime().seconds
        let length = engine.currentItem?.duration.seconds ?? .nan
        guard at.isFinite else { return }
        report(generation, driverPosition(timeMs: Int(at * 1000), durationMs: length.isFinite ? Int(length * 1000) : nil))
    }

    private func saw() {
        guard !firstFrame else { return }
        firstFrame = true
        report(generation, driverEvent(.firstFrame(.init())))
    }

    public func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {
        self.report = report
    }

    public func picture(_ context: Any) -> Any {
        let view = PlayerScreen()
        view.screen.player = engine
        view.screen.videoGravity = .resizeAspect
        view.ready = view.screen.observe(\.isReadyForDisplay) { [weak self] layer, _ in
            if layer.isReadyForDisplay { DispatchQueue.main.async { self?.saw() } }
        }
        #if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
        if AVPictureInPictureController.isPictureInPictureSupported() {
            let controller = AVPictureInPictureController(playerLayer: view.screen)
            let delegate = PipObserver()
            controller?.delegate = delegate
            self.pipController = controller
            self.pipDelegate = delegate
        }
        #endif
        screen = view
        return view
    }

    public func now() -> Int64 {
        let seconds = engine.currentTime().seconds
        return seconds.isFinite ? Int64(seconds * 1000) : 0
    }

    public func lift(_ share: Float) {
        DispatchQueue.main.async {
            self.lifted = share
            self.dress()
        }
    }

    public func wordsLook(size: Int, color: String, background: String) {
        DispatchQueue.main.async {
            self.look = (size, color, background)
            self.dress()
        }
    }

    /// The subtitles the system draws, in the look the viewer chose and above anything covering them.
    private func dress() {
        guard let item = engine.currentItem else { return }
        var marks: [String: Any] = [
            kCMTextMarkupAttribute_RelativeFontSize as String: wordSizes[min(max(look.size, 0), wordSizes.count - 1)],
            kCMTextMarkupAttribute_OrthogonalLinePositionPercentageRelativeToWritingDirection as String:
                max(10, wordsHome - Double(lifted) * 100),
        ]
        if let ink = argb(look.color) { marks[kCMTextMarkupAttribute_ForegroundColorARGB as String] = ink }
        marks[kCMTextMarkupAttribute_CharacterBackgroundColorARGB as String] = argb(look.background) ?? [0, 0, 0, 0]
        item.textStyleRules = AVTextStyleRule(textMarkupAttributes: marks).map { [$0] }
    }

    public func command(_ given: DriverCommand) {
        DispatchQueue.main.async {
            guard let op = given.op else { return }
            switch op {
            case .open(let open): self.open(open)
            case .play: self.engine.play()
            case .pause: self.engine.pause()
            case .seek(let seek):
                let near = CMTime(value: 1, timescale: 4)
                self.engine.seek(to: CMTime(value: Int64(seek.toMs), timescale: 1000), toleranceBefore: near, toleranceAfter: near) { _ in
                    // A paused picture reports no time, so a finished seek says where it landed.
                    DispatchQueue.main.async { self.landed() }
                }
            case .volume(let volume): self.engine.volume = Float(volume.percent) / 100
            case .rate(let rate):
                let nextRate = max(0.25, min(Float(rate.percent) / 100, 4.0))
                self.engine.defaultRate = nextRate
                if self.engine.timeControlStatus == .playing { self.engine.rate = nextRate }
                if !self.nowPlayingTitle.isEmpty {
                    let length = self.engine.currentItem?.duration.seconds ?? .nan
                    let durationMs = length.isFinite ? Int64(length * 1000) : 0
                    self.updateNowPlaying(
                        title: self.nowPlayingTitle,
                        subtitle: self.nowPlayingSubtitle,
                        durationMs: durationMs,
                        positionMs: self.now(),
                        isPlaying: self.engine.timeControlStatus == .playing
                    )
                }
            case .selectAudio(let audio): self.choose(self.audioGroup, audio.track)
            case .selectText(let text): self.choose(self.textGroup, text.hasTrack ? text.track : nil)
            case .close:
                self.engine.pause()
                self.engine.defaultRate = 1.0
                self.forget()
                self.clearNowPlaying()
                self.engine.replaceCurrentItem(with: nil)
            }
        }
    }

    private func forget() {
        itemWatching = []
        itemNotes.forEach(NotificationCenter.default.removeObserver)
        itemNotes = []
        audioGroup = nil
        textGroup = nil
    }

    private func open(_ given: DriverCommand.Open) {
        forget()
        // Core starts each new title at 1.0x and omits DriverCommand.rate when rate == 100%, so
        // reset defaultRate here; failover at a custom speed follows .open with .rate.
        engine.defaultRate = 1.0
        generation = Int64(given.generation)
        firstFrame = false
        guard let address = URL(string: given.url) else {
            report(generation, driverFailed(.network))
            return
        }
        let headers = given.headers.values
        let options: [String: Any] = headers.isEmpty ? [:] : ["AVURLAssetHTTPHeaderFieldsKey": headers]
        let item = AVPlayerItem(asset: AVURLAsset(url: address, options: options))
        if given.hasMaxBitrate { item.preferredPeakBitRate = Double(given.maxBitrate) }
        if given.hasMaxHeight {
            let tall = Double(given.maxHeight)
            item.preferredMaximumResolution = CGSize(width: tall * 16 / 9, height: tall)
        }
        let run = generation
        itemWatching.append(item.observe(\.status) { [weak self] item, _ in
            DispatchQueue.main.async {
                guard let self, run == self.generation else { return }
                switch item.status {
                case .readyToPlay: Task { await self.readTracks(item, run) }
                case .failed: self.report(run, driverFailed(Self.kind(of: item.error)))
                default: break
                }
            }
        })
        itemNotes.append(NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main
        ) { [weak self] _ in self?.report(run, driverEvent(.ended(.init()))) })
        itemNotes.append(NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime, object: item, queue: .main
        ) { [weak self] note in
            let error = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? Error
            self?.report(run, driverFailed(Self.kind(of: error)))
        })
        #if os(iOS) || os(tvOS) || os(visionOS)
        try? AVAudioSession.sharedInstance().setActive(true)
        #endif
        engine.replaceCurrentItem(with: item)
        dress()
        if given.startAtMs > 0 {
            engine.seek(to: CMTime(value: Int64(given.startAtMs), timescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero)
        }
        engine.play()
    }

    private static func kind(of error: Error?) -> ErrorClass {
        guard let error = error as NSError? else { return .network }
        if error.domain == NSURLErrorDomain { return .network }
        switch AVError.Code(rawValue: error.code) {
        case .decodeFailed, .decoderNotFound, .decoderTemporarilyUnavailable: return .decode
        case .fileFormatNotRecognized, .failedToParse: return .format
        default: return .network
        }
    }

    /// Sound and subtitle tracks from the title's own choices. A track's id is its place in its
    /// group, so it holds only for this title.
    private func readTracks(_ item: AVPlayerItem, _ run: Int64) async {
        let asset = await MainActor.run { item.asset }
        let audible = try? await asset.loadMediaSelectionGroup(for: .audible)
        let legible = try? await asset.loadMediaSelectionGroup(for: .legible)
        await MainActor.run {
            guard run == self.generation else { return }
            self.audioGroup = audible
            self.textGroup = legible
            self.tell(item)
        }
    }

    private func tell(_ item: AVPlayerItem) {
        func listed(_ group: AVMediaSelectionGroup?, _ name: String) -> [Track] {
            guard let group else { return [] }
            let chosen = item.currentMediaSelection.selectedMediaOption(in: group)
            return group.options.enumerated().map { index, option in
                Track.with {
                    $0.id = "\(name):\(index)"
                    $0.label = option.displayName
                    if let lang = option.extendedLanguageTag ?? option.locale?.identifier { $0.lang = lang }
                    $0.selected = option == chosen
                }
            }
        }
        let tracks = DriverEvent.Tracks.with {
            $0.audio = listed(audioGroup, "audio")
            $0.text = listed(textGroup, "text")
        }
        report(generation, driverEvent(.tracks(tracks)))
    }

    private func choose(_ group: AVMediaSelectionGroup?, _ id: String?) {
        guard let group, let item = engine.currentItem else { return }
        let option = id.flatMap { $0.split(separator: ":").last.flatMap { Int($0) } }.flatMap { group.options[safe: $0] }
        item.select(option, in: group)
        tell(item)
    }
}

/// The picture of what plays.
#if canImport(UIKit)
public final class PlayerScreen: UIView {
    public override class var layerClass: AnyClass { AVPlayerLayer.self }
    var screen: AVPlayerLayer { layer as! AVPlayerLayer }
    var ready: NSKeyValueObservation?
}
#elseif canImport(AppKit)
public final class PlayerScreen: NSView {
    let screen = AVPlayerLayer()
    var ready: NSKeyValueObservation?

    public override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer = screen
        screen.videoGravity = .resizeAspect
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        wantsLayer = true
        layer = screen
        screen.videoGravity = .resizeAspect
    }
}
#endif

#if canImport(AVKit) && (os(iOS) || os(tvOS) || os(macOS) || os(visionOS))
private final class PipObserver: NSObject, AVPictureInPictureControllerDelegate {}
#endif

private extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}

/// A colour as the text markup wants it: alpha, red, green and blue from 0 to 1. Nothing for none.
private func argb(_ text: String) -> [Double]? {
    let words: [String: [Double]] = ["white": [1, 1, 1, 1], "black": [1, 0, 0, 0], "yellow": [1, 1, 1, 0]]
    if let named = words[text.lowercased()] { return named }
    guard text.hasPrefix("#"), text.count == 7, let value = Int(text.dropFirst(), radix: 16) else { return nil }
    return [1, Double((value >> 16) & 0xFF) / 255, Double((value >> 8) & 0xFF) / 255, Double(value & 0xFF) / 255]
}

/// Brand films and sounds, each on its own engine so it can be handed back as soon as it is off screen.
public final class AvReel: Reel {
    private var playing: [ReelView] = []
    private var still = false

    public init() {}

    public func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any {
        let view = ReelView()
        guard let address = URL(string: url) else {
            DispatchQueue.main.async(execute: ended)
            return view
        }
        let item = AVPlayerItem(url: address)
        let engine = AVQueuePlayer()
        if loop {
            view.looper = AVPlayerLooper(player: engine, templateItem: item)
        } else {
            engine.insert(item, after: nil)
            view.watch.append(NotificationCenter.default.addObserver(
                forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main
            ) { _ in ended() })
        }
        view.watch.append(NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime, object: nil, queue: .main
        ) { note in
            if let failed = note.object as? AVPlayerItem, failed.asset === item.asset { ended() }
        })
        var told = false
        view.status = engine.observe(\.currentItem?.status, options: [.initial, .new]) { player, _ in
            let status = player.currentItem?.status
            DispatchQueue.main.async {
                if status == .readyToPlay && !told {
                    told = true
                    ready()
                } else if status == .failed {
                    ended()
                }
            }
        }
        view.screen.player = engine
        view.screen.videoGravity = .resizeAspectFill
        playing.append(view)
        return view
    }

    public func play(_ picture: Any, _ on: Bool) {
        guard let view = picture as? ReelView else { return }
        view.wanted = on
        if on && !still { view.screen.player?.play() } else { view.screen.player?.pause() }
    }

    public func release(_ picture: Any) {
        guard let view = picture as? ReelView else { return }
        playing.removeAll { $0 === view }
        view.screen.player?.pause()
        view.looper?.disableLooping()
        view.looper = nil
        view.watch.forEach(NotificationCenter.default.removeObserver)
        view.watch = []
        view.status = nil
        view.screen.player = nil
    }

    public func hold(_ still: Bool) {
        self.still = still
        for view in playing {
            if view.wanted && !still { view.screen.player?.play() } else { view.screen.player?.pause() }
        }
    }
}

/// A film's picture. Until the first frame, what is behind it shows through.
#if canImport(UIKit)
public final class ReelView: UIView {
    public override class var layerClass: AnyClass { AVPlayerLayer.self }
    var screen: AVPlayerLayer { layer as! AVPlayerLayer }
    var looper: AVPlayerLooper?
    var watch: [NSObjectProtocol] = []
    var status: NSKeyValueObservation?
    var wanted = false
}
#elseif canImport(AppKit)
public final class ReelView: NSView {
    let screen = AVPlayerLayer()
    var looper: AVPlayerLooper?
    var watch: [NSObjectProtocol] = []
    var status: NSKeyValueObservation?
    var wanted = false

    public override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        layer = screen
        screen.videoGravity = .resizeAspectFill
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        wantsLayer = true
        layer = screen
        screen.videoGravity = .resizeAspectFill
    }
}
#endif
