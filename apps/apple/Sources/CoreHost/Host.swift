import Contract
import CoreBridge
import Foundation
import Ports
import SwiftProtobuf

/// The events this host hands the core, built once here.
enum Events {
    static func address(_ address: String) -> Event {
        Event.with { $0.address = Event.Address.with { $0.address = address } }
    }

    static func action(_ action: Action, id: String? = nil) -> Event {
        Event.with {
            if let id { $0.id = id }
            $0.action = Event.ActionEvent.with { $0.action = action }
        }
    }

    static func unsupported(_ id: String) -> Event {
        Event.with {
            $0.id = id
            $0.unsupported = Event.Unsupported()
        }
    }
}

public enum NativeCore {
    public static func abi() -> Int {
        Int(core_abi())
    }

    public static func open(config: Data) -> OpaquePointer? {
        config.withUnsafeBytes { buf in
            guard let base = buf.bindMemory(to: UInt8.self).baseAddress else { return nil }
            return core_open(base, buf.count)
        }
    }

    public static func step(handle: OpaquePointer, input: Data) -> Data? {
        var outPtr: UnsafeMutablePointer<UInt8>? = nil
        var outLen: Int = 0
        let status = input.withUnsafeBytes { inBuf in
            core_step(handle, inBuf.bindMemory(to: UInt8.self).baseAddress, inBuf.count, &outPtr, &outLen)
        }
        guard status == CORE_OK, let ptr = outPtr else { return nil }
        let data = Data(bytes: ptr, count: outLen)
        core_free(ptr, outLen)
        return data
    }

    public static func close(handle: OpaquePointer) {
        core_close(handle)
    }
}

/// Steps the core and performs what it asks, through the ports.
public final class Host: Shell, @unchecked Sendable {
    private static let defaultLanguage = "en"
    private static let wakeCapMs: Int64 = 60_000
    private static let touchEveryMs: Int64 = 10_000
    private static let restartLimit = 3
    /// What the list of downloads may take in the store. It holds names, not files.
    private static let listBytes: UInt64 = 1_000_000
    // Said to the viewer, not logged: this is the only moment the host has words of its own.
    private static let coreStopped = "This app could not start. Close it and open it again."

    private let network: Network
    private let secrets: Secrets
    private let store: Store
    public let player: Player
    public let reel: Reel
    public let pictures: Pictures
    public let downloads: Downloads?
    private let deviceClass: DeviceClass
    private let form: Form
    private let version: String
    private let os: String

    private let queue = DispatchQueue(label: "core", qos: .userInteractive)
    @MainActor public let seen: Seen = Seen()
    private var handle: OpaquePointer? = nil
    private var base: String = ""
    private var matched: String? = nil
    private var eventQueue: [Event] = []
    private var asks: Int = 0
    private var waiting: [String: (Int, Data) -> Void] = [:]
    private var retrying: Set<String> = []
    private var currentScreenPath: String? = nil
    private var currentProfile: String? = nil
    private var currentScope: String? = nil
    private var asksWho = false
    private var activeScreenRequestId: String? = nil
    private var trail: [String] = []
    private var here: String = "/"
    private var wakeWorkItem: DispatchWorkItem? = nil
    private var lastTouch: Int64 = 0
    private var restarts: Int = 0

    private let contract = ContractDate.with { $0.ymd = UInt64(wireVersion.filter(\.isNumber))! }

    /// Nothing here has a default, `pictures` included: a port with a stand-in behind it lets an
    /// entry point ship without an adapter and fail at run time, and this one draws every screen.
    /// Three core policies key on the class, the form and the version,
    /// and one on the operating system, so an entry point that left any of them out would inherit
    /// another device's rules in silence: a phone that called itself a television was never asked
    /// who is watching after time away.
    public init(
        network: Network,
        secrets: Secrets,
        store: Store,
        player: Player,
        reel: Reel,
        pictures: Pictures,
        downloads: Downloads?,
        deviceClass: DeviceClass,
        form: Form,
        version: String,
        os: String,
        server: String
    ) {
        self.network = network
        self.secrets = secrets
        self.store = store
        self.player = player
        self.reel = reel
        self.pictures = pictures
        self.downloads = downloads
        self.deviceClass = deviceClass
        self.form = form
        self.version = version
        self.os = os

        let trimmed = server
            .trimmingCharacters(in: .whitespaces)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        self.base = trimmed
        if Thread.isMainThread {
            MainActor.assumeIsolated {
                seen.server = trimmed
            }
        } else {
            Task { @MainActor in
                self.seen.server = trimmed
            }
        }

        network.watch { [weak self] online in
            guard let self else { return }
            Task { @MainActor in
                self.seen.offline = !online
            }
            self.sendEvents([Event.with { $0.network = Event.Network.with { $0.online = online } }])
        }

        player.setRemoteHandler { [weak self] action in
            // The keys of a headset or a locked screen do not play the film on behind the picker.
            self?.queue.async { if self?.asksWho == false { self?.act(action) } }
        }

        player.listen { [weak self] generation, event in
            guard let self = self else { return }
            switch event.kind {
            case .position(let pos):
                Task { @MainActor in
                    self.seen.positionMs = Int64(pos.timeMs)
                    if pos.hasDurationMs { self.seen.lengthMs = Int64(pos.durationMs) }
                }
            case .tracks(let tr):
                Task { @MainActor in
                    self.seen.audio = tr.audio
                    self.seen.text = tr.text
                }
            default:
                break
            }
            let driver = Event.Driver.with {
                $0.generation = UInt32(truncatingIfNeeded: generation)
                $0.event = event
            }
            self.sendEvents([Event.with { $0.driver = driver }])
        }

        if !trimmed.isEmpty {
            queue.async {
                self.open()
            }
        }
    }

    deinit {
        player.shutdown()
        reel.hold(true)
        if let h = handle { NativeCore.close(handle: h) }
        handle = nil
        wakeWorkItem?.cancel()
        wakeWorkItem = nil
    }

    /// Cleanly stops playback, clears remote command targets and Now Playing, and closes the core handle.
    public func shutdown() {
        player.shutdown()
        reel.hold(true)
        queue.sync {
            self.resetCoreState()
        }
    }

    public func retry() {
        queue.async {
            self.resetCoreState()
            self.restarts = 0
            guard !self.base.isEmpty else { return }
            self.open()
        }
    }

    private func open() {
        let config = CoreConfig.with {
            $0.app = "apple"
            $0.`class` = deviceClass
            $0.contract = contract
            $0.form = form
            $0.mode = .local
            $0.os = os
            $0.seed = seed()
            $0.version = version
            // The list of downloads and nothing else. Pages and commands go as they would without it.
            if downloads != nil {
                $0.layer = .with {
                    $0.bootID = seed()
                    $0.storageBytes = Self.listBytes
                    $0.downloadsOnly = true
                }
            }
        }
        guard NativeCore.abi() == abiVersion else {
            fatalError("this core has another ABI")
        }
        guard let cfgData = try? config.serializedData(),
              let h = NativeCore.open(config: cfgData) else {
            fatalError("the core did not open")
        }
        self.handle = h
        sendEvents([Events.address("/")])
        downloads?.listen { [weak self] key, state, bytes in
            let said = Event.Transfer.with {
                $0.key = key
                $0.state = state
                if let bytes { $0.bytes = UInt64(max(0, bytes)) }
            }
            self?.sendEvents([Event.with { $0.transfer = said }])
        }
    }

    private func seed() -> String {
        var bytes = [UInt8](repeating: 0, count: 16)
        // A failed call leaves the bytes at zero, and the seed becomes this device's key.
        let status = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        precondition(status == errSecSuccess, "SecRandomCopyBytes failed: \(status)")
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    public func go(_ address: String) {
        queue.async {
            // The page already open is not somewhere to go back to: signing out leaves the address
            // where it was, and signing in opens it again.
            if self.here != address { self.trail.append(self.here) }
            self.here = address
            self.sendEvents([Events.address(address)])
        }
    }

    public func shown(_ visible: Bool) {
        reel.hold(!visible)
        // Do not pause active Picture-in-Picture when backgrounded so playback continues seamlessly.
        let keepPlaying = !visible && player.isPictureInPictureActive
        let pause: [Event] = (visible || keepPlaying) ? [] : [Events.action(Action.with { $0.pause = Action.Pause() })]
        sendEvents(pause + [Event.with { $0.visibility = Event.Visibility.with { $0.visible = visible } }])
    }

    public func touched() {
        let now = Int64(ProcessInfo.processInfo.systemUptime * 1000)
        if now - lastTouch < Self.touchEveryMs { return }
        lastTouch = now
        sendEvents([Event.with { $0.activity = Event.Activity() }])
    }

    public func swap(_ address: String) {
        queue.async {
            self.here = address
            self.sendEvents([Events.address(address)])
        }
    }

    public func back() {
        queue.async {
            self.here = self.trail.popLast() ?? "/"
            self.sendEvents([Events.address(self.here)])
        }
    }

    public func act(_ action: Action) {
        sendEvents([Events.action(action)])
    }

    public func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        request("GET", path, nil, reply)
    }

    public func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) {
        request(method, path, body, reply)
    }

    private static let methods: [String: HttpMethod] = [
        "GET": .get, "POST": .post, "PUT": .put, "PATCH": .patch, "DELETE": .delete,
    ]

    private func request(_ method: String, _ path: String, _ body: Data?, _ reply: @escaping (Int, Data) -> Void) {
        queue.async {
            self.asks += 1
            let id = "ask-\(self.asks)"
            self.waiting[id] = reply
            let prepared = Action.Request.with {
                $0.method = Self.methods[method.uppercased()] ?? .unspecified
                $0.path = path
                if let body { $0.body = body }
            }
            self.sendEvents([Events.action(Action.with { $0.request = prepared }, id: id)])
        }
    }

    /// The one place a notice is said. Every notice moves `notices`, so a screen that acted can
    /// tell the answer to its own action from words another screen left in this shared slot.
    @MainActor private func said(_ notice: String?) {
        seen.notice = notice
        seen.notices += 1
    }

    public func keep(_ profile: Profile) {
        Task { @MainActor in
            self.seen.profiles = self.seen.profiles.map { $0.id == profile.id ? profile : $0 }
        }
    }

    public func keepAll(_ profiles: [Profile]) {
        Task { @MainActor in
            self.seen.profiles = profiles
        }
    }

    public func speak(_ language: String?) {
        Task { @MainActor in
            let brand = self.seen.brand
            self.readWords(language ?? Self.defaultLanguage, brand)
        }
    }

    public func refreshNotifications() {
        Task { @MainActor in
            guard self.seen.active != nil else { return }
            self.ask("/v1/notifications/count") { [weak self] status, body in
                guard let self = self, (200...299).contains(status),
                      let count = try? NotificationCount(serializedBytes: body) else { return }
                Task { @MainActor in
                    self.seen.unreadNotifications = Int(count.unread)
                }
            }
        }
    }

    private func sendEvents(_ events: [Event]) {
        queue.async {
            guard let h = self.handle else { return }
            self.eventQueue.append(contentsOf: events)
            var rounds = 0
            repeat {
                let batch = self.eventQueue
                self.eventQueue.removeAll()
                let input = CoreIn.with {
                    $0.contract = self.contract
                    $0.events = batch
                    $0.monoMs = UInt64(ProcessInfo.processInfo.systemUptime * 1000)
                    $0.nowMs = UInt64(Date().timeIntervalSince1970 * 1000)
                }
                guard let inData = try? input.serializedData(),
                      let outData = NativeCore.step(handle: h, input: inData),
                      let out = try? CoreOut(serializedBytes: outData) else {
                    // A refused step lost its whole batch, so the core may be waiting on answers it
                    // will never get, and it keeps no timer of its own. Dropping it quietly leaves
                    // the app sitting there with nothing moving, so start the core again.
                    self.restart()
                    return
                }
                self.apply(out)
                rounds += 1
            } while !self.eventQueue.isEmpty && rounds < 64
        }
    }

    private func resetCoreState() {
        if let h = handle { NativeCore.close(handle: h) }
        handle = nil
        eventQueue.removeAll()
        wakeWorkItem?.cancel()
        wakeWorkItem = nil
        let pending = waiting
        waiting.removeAll()
        retrying.removeAll()
        currentScreenPath = nil
        currentProfile = nil
        currentScope = nil
        asksWho = false
        activeScreenRequestId = nil
        for reply in pending.values { reply(0, Data()) }
    }

    /// Opens a fresh core and gives every waiting ask its no answer, up to a few tries.
    private func restart() {
        resetCoreState()
        restarts += 1
        if restarts > Self.restartLimit {
            Task { @MainActor in self.said(Self.coreStopped) }
            return
        }
        open()
    }

    private func readWords(_ language: String, _ brand: String) {
        ask("/v1/strings/\(language)") { [weak self] status, body in
            guard let self = self else { return }
            // A language this server does not have falls back to English, so a screen always has words.
            if !(200...299).contains(status) && language != Self.defaultLanguage {
                Task { @MainActor in self.readWords(Self.defaultLanguage, brand) }
                return
            }
            if (200...299).contains(status),
               let read = try? Strings(serializedBytes: body) {
                // A right to left language's words start with a right to left mark, so a line that
                // opens with the brand's Latin name still reads right to left.
                let rtl = read.dir == .rtl
                var mapped: [String: String] = [:]
                for (key, text) in read.texts.values {
                    let mark = rtl && !key.hasPrefix("language.") ? "\u{200F}" : ""
                    mapped[key] = mark + text.replacingOccurrences(of: "{brand}", with: brand)
                }
                Task { @MainActor in
                    self.seen.words = mapped
                    self.seen.language = read.lang
                    self.seen.rtl = rtl
                }
            }
        }
    }

    private func matchLanguage() {
        Task { @MainActor in
            let now = self.seen
            guard let profile = now.profiles.first(where: { $0.id == now.active }), profile.hasLanguage else { return }
            let wanted = profile.language
            if wanted != now.language && wanted != self.matched {
                self.matched = wanted
                self.readWords(wanted, now.brand)
            }
        }
    }

    private func apply(_ out: CoreOut) {
        if out.hasView && out.view.hasHello {
            let hello = out.view.hello
            Task { @MainActor in
                // Before any profile, the screens speak the device's language when the server has it.
                if self.seen.words.isEmpty {
                    let device = Locale.current.language.languageCode?.identifier ?? Self.defaultLanguage
                    self.readWords(device, hello.brand.name)
                }
            }
        }
        if out.hasView {
            let view = out.view
            let prevPath = currentScreenPath
            let prevProfile = currentProfile
            let prevScope = currentScope
            if view.hasRoute {
                currentScreenPath = view.route.screenPath
            }
            if view.hasGate { asksWho = view.gate.ask }
            if view.hasSession {
                currentScope = view.session.hasScope ? view.session.scope : nil
                if view.session.hasProfile {
                    currentProfile = view.session.profile
                } else if view.session.state != .signedIn {
                    currentProfile = nil
                }
            }
            if currentScreenPath != prevPath || currentProfile != prevProfile || currentScope != prevScope {
                activeScreenRequestId = nil
            }
            if view.hasSession && view.session.state == .signedOut && !retrying.isEmpty {
                let expired = retrying
                retrying.removeAll()
                for id in expired {
                    waiting.removeValue(forKey: id)?(401, Data())
                }
            }
            // Dispatch on the FIFO main queue so route/session updates always land before any
            // subsequent screen body decoded on `self.queue`.
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    let prev = self.seen.active
                    if let now = self.seen.take(view), now != prev {
                        self.refreshNotifications()
                    }
                    // A kept film lies over the whole app, so it would lie over the picker too.
                    if view.hasGate, view.gate.ask { self.downloads?.stopPlaying() }
                    if view.hasPlay {
                        let pl = view.play
                        if let title = self.seen.detail?.name, !title.isEmpty {
                            let subtitle = pl.hasEpisode ? "S\(pl.episode.season) E\(pl.episode.episode)" : nil
                            let isPlaying = pl.state == .playing
                            self.player.updateNowPlaying(
                                title: title,
                                subtitle: subtitle,
                                durationMs: self.seen.lengthMs,
                                positionMs: self.seen.positionMs,
                                isPlaying: isPlaying
                            )
                        }
                    }
                    self.matchLanguage()
                }
            }
        }

        self.wakeWorkItem?.cancel()
        let mono = Int64(ProcessInfo.processInfo.systemUptime * 1000)
        if let after = wakeAfter(out, nowMonoMs: mono, capMs: Self.wakeCapMs) {
            let item = DispatchWorkItem { [weak self] in
                self?.sendEvents([])
            }
            self.wakeWorkItem = item
            queue.asyncAfter(deadline: .now() + .milliseconds(Int(after)), execute: item)
        }

        for effect in out.effects {
            perform(effect)
        }
    }

    private func perform(_ effect: Effect) {
        switch effect.body {
        case .http(let httpEffect):
            http(effect.id, httpEffect)
        case .secret(let secretEffect):
            eventQueue.append(secret(effect.id, secretEffect))
        case .store(let storeEffect):
            eventQueue.append(kept(effect.id, storeEffect))
        case .player(let playerEffect):
            player.command(playerEffect.command)
        case .view(let viewEffect):
            if viewEffect.hasNotice {
                let n = viewEffect.notice
                Task { @MainActor in
                    self.said(n.text.isEmpty ? self.seen.words[n.label] : n.text)
                }
            }
        case .open, .log:
            break
        case .transfer(let order):
            guard let downloads else { return eventQueue.append(Events.unsupported(effect.id)) }
            switch order.op {
            case .start: downloads.start(order.key, order.file)
            case .pause: downloads.pause(order.key)
            case .remove: downloads.remove(order.key)
            default: eventQueue.append(Events.unsupported(effect.id))
            }
        case .timer, .none:
            eventQueue.append(Events.unsupported(effect.id))
        }
    }

    private func storeDone(_ id: String, value: Data? = nil, keys: [String] = []) -> Event {
        Event.with {
            $0.id = id
            $0.storeDone = Event.StoreDone.with {
                if let value { $0.value = value }
                $0.keys = keys
            }
        }
    }

    private func secretDone(_ id: String, value: Data? = nil) -> Event {
        Event.with {
            $0.id = id
            $0.secretDone = Event.SecretDone.with { if let value { $0.value = value } }
        }
    }

    private func kept(_ id: String, _ effect: Effect.Store) -> Event {
        let key = effect.key
        switch effect.op {
        case .get:
            return storeDone(id, value: store.get(key))
        case .put:
            store.put(key, effect.value)
            return storeDone(id)
        case .delete:
            store.delete(key)
            return storeDone(id)
        case .list:
            return storeDone(id, keys: store.keys(key))
        default:
            return Events.unsupported(id)
        }
    }

    private func secret(_ id: String, _ effect: Effect.Secret) -> Event {
        let name = "core:\(effect.name)"
        switch effect.op {
        case .get:
            return secretDone(id, value: secrets.get(name))
        case .put:
            // A refused write is not a write. Saying it was done would sign the viewer out at the
            // next launch with no signal, where the core keeps the tokens in memory instead.
            guard secrets.put(name, effect.value) else { return Events.unsupported(id) }
            return secretDone(id)
        case .delete:
            secrets.drop(name)
            return secretDone(id)
        default:
            return Events.unsupported(id)
        }
    }

    private static let methodWords: [HttpMethod: String] = [
        .get: "GET", .post: "POST", .put: "PUT", .patch: "PATCH", .delete: "DELETE",
    ]

    private static let reasons: [String: NoAnswerReason] = [
        "offline": .offline, "timeout": .timeout, "tls": .tls, "clock_wrong": .clockWrong, "cancelled": .cancelled,
    ]

    /// The header the core names a profile in, on the routes that act for one (`PROFILE_HEADER`).
    private static let profileHeader = "client-profile"

    private func http(_ id: String, _ effect: Effect.Http) {
        let requestScope = effect.hasScope ? effect.scope : nil
        // Read after the view of the same step, so it is the profile the core asks for.
        let askedIn = currentScope
        // A read made for a profile is nobody's once another is in use. What is about the account,
        // and what became of a change, is still said to the screen that asked.
        let ofProfile = effect.method == .get && effect.headers.keys.contains {
            $0.caseInsensitiveCompare(Self.profileHeader) == .orderedSame
        }
        if effect.to == .screen,
           effect.path.hasPrefix("/v1/screens/"),
           effect.path == currentScreenPath,
           requestScope == currentScope
        {
            activeScreenRequestId = id
        }
        let call = Call(
            method: Self.methodWords[effect.method] ?? "GET",
            url: base + effect.path,
            headers: effect.headers,
            body: effect.hasBody ? effect.body : nil,
            deadlineMs: Int64(effect.deadlineMs)
        )
        network.send(call) { [weak self] answer in
            guard let self = self else { return }
            switch answer {
            case .noReply(let reason):
                self.queue.async {
                    self.retrying.remove(id)
                    self.waiting.removeValue(forKey: id)?(0, Data())
                }
                let failed = Event.HttpFailed.with { $0.reason = Self.reasons[reason] ?? .offline }
                self.sendEvents([Event.with { $0.id = id; $0.httpFailed = failed }])
            case .reply(let status, let body, let etag):
                let good = (200...299).contains(status)
                let toScreen = effect.to == .screen && good
                if toScreen {
                    self.keepScreen(id, effect.path, askedIn, body)
                }
                let carriedToken = effect.headers.keys.contains {
                    $0.caseInsensitiveCompare("Authorization") == .orderedSame
                }
                self.queue.async {
                    if status == 401 && carriedToken && !self.retrying.contains(id) {
                        // Core answers a 401 on a token-carrying request by refreshing and
                        // re-emitting the same effect id; keep waiting until retry or sign-out.
                        self.retrying.insert(id)
                    } else {
                        self.retrying.remove(id)
                        let mine = !ofProfile || askedIn == self.currentScope
                        self.waiting.removeValue(forKey: id)?(mine ? status : 0, mine ? body : Data())
                    }
                }
                let done = Event.HttpDone.with {
                    $0.status = UInt32(status)
                    if !toScreen && !body.isEmpty { $0.body = body }
                    if let etag { $0.headers = ["etag": etag] }
                }
                self.sendEvents([Event.with { $0.id = id; $0.httpDone = done }])
            }
        }
    }

    /// A page the core asked for while `scope` was in use. One that comes after another profile was
    /// entered is not theirs to see.
    private func keepScreen(_ id: String, _ path: String, _ scope: String?, _ body: Data) {
        queue.async {
            guard scope == self.currentScope else { return }
            // Decode wire messages on the host queue. The UI only applies the typed result.
            let apply: @MainActor @Sendable (Seen) -> Void
            if path.hasPrefix("/v1/nav"), let nav = try? Nav(serializedBytes: body) {
                apply = { $0.nav = nav.items }
            } else if path.hasPrefix("/v1/screens/") {
                guard id == self.activeScreenRequestId,
                      path == self.currentScreenPath,
                      let screen = try? Screen(serializedBytes: body)
                else { return }
                let origin = ScreenOrigin(path: path, profile: self.currentProfile, scope: scope)
                apply = { seen in
                    guard seen.route?.screenPath == origin.path, seen.active == origin.profile else { return }
                    seen.setScreen(screen, origin: origin)
                }
            } else if path.hasPrefix("/v1/notifications/count"),
                      let count = try? NotificationCount(serializedBytes: body) {
                apply = { $0.unreadNotifications = Int(count.unread) }
            } else if path.contains("/titles/") && !path.contains("/seasons/"),
                      let detail = try? TitleDetail(serializedBytes: body) {
                apply = { $0.detail = detail }
            } else {
                return
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard self.seen.scope == scope else { return }
                    apply(self.seen)
                }
            }
        }
    }
}
