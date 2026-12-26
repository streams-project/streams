import Contract
import CoreBridge
import Foundation
import Ports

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
    // Said to the viewer, not logged: this is the only moment the host has words of its own.
    private static let coreStopped = "This app could not start. Close it and open it again."

    private let network: Network
    private let secrets: Secrets
    private let store: Store
    public let player: Player
    public let reel: Reel
    public let pictures: Pictures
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
    private var waiting: [String: (Int, String) -> Void] = [:]
    private var retrying: Set<String> = []
    private var trail: [String] = []
    private var here: String = "/"
    private var wakeWorkItem: DispatchWorkItem? = nil
    private var lastTouch: Int64 = 0
    private var restarts: Int = 0

    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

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
            self?.sendEvents([Event(id: nil, body: .network(EventNetwork(online: online)))])
        }

        player.listen { [weak self] generation, event in
            guard let self = self else { return }
            switch event {
            case .position(let pos):
                Task { @MainActor in
                    self.seen.positionMs = Int64(pos.timeMs)
                    if let dur = pos.durationMs { self.seen.lengthMs = Int64(dur) }
                }
            case .tracks(let tr):
                Task { @MainActor in
                    self.seen.audio = tr.audio
                    self.seen.text = tr.text
                }
            default:
                break
            }
            self.sendEvents([Event(id: nil, body: .driver(EventDriver(event: event, generation: Int(generation))))])
        }

        if !trimmed.isEmpty {
            queue.async {
                self.open()
            }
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
        let config = try! CoreConfig(
            app: "apple",
            class: deviceClass,
            contract: WireDate(wireVersion),
            form: form,
            mode: .local,
            os: os,
            seed: seed(),
            type: .value,
            version: version
        )
        guard NativeCore.abi() == abiVersion else {
            fatalError("this core has another ABI")
        }
        guard let cfgData = try? encoder.encode(config),
              let h = NativeCore.open(config: cfgData) else {
            fatalError("the core did not open")
        }
        self.handle = h
        sendEvents([Event(id: nil, body: .address(EventAddress(address: "/")))])
    }

    private func seed() -> String {
        var bytes = [UInt8](repeating: 0, count: 16)
        let status = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        precondition(status == errSecSuccess, "SecRandomCopyBytes failed: \(status)")
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    public func go(_ address: String) {
        queue.async {
            self.trail.append(self.here)
            self.here = address
            self.sendEvents([Event(id: nil, body: .address(EventAddress(address: address)))])
        }
    }

    public func shown(_ visible: Bool) {
        reel.hold(!visible)
        // Do not pause active Picture-in-Picture when backgrounded so playback continues seamlessly.
        let keepPlaying = !visible && player.isPictureInPictureActive
        let pause: [Event] = (visible || keepPlaying) ? [] : [Event(id: nil, body: .action(EventAction(action: .pause(ActionPause()))))]
        sendEvents(pause + [Event(id: nil, body: .visibility(EventVisibility(visible: visible)))])
    }

    public func touched() {
        let now = Int64(ProcessInfo.processInfo.systemUptime * 1000)
        if now - lastTouch < Self.touchEveryMs { return }
        lastTouch = now
        sendEvents([Event(id: nil, body: .activity(EventActivity()))])
    }

    public func swap(_ address: String) {
        queue.async {
            self.here = address
            self.sendEvents([Event(id: nil, body: .address(EventAddress(address: address)))])
        }
    }

    public func back() {
        queue.async {
            self.here = self.trail.popLast() ?? "/"
            self.sendEvents([Event(id: nil, body: .address(EventAddress(address: self.here)))])
        }
    }

    public func act(_ action: Action) {
        sendEvents([Event(id: nil, body: .action(EventAction(action: action)))])
    }

    public func ask(_ path: String, reply: @escaping (Int, String) -> Void) {
        queue.async {
            self.asks += 1
            let id = "ask-\(self.asks)"
            self.waiting[id] = reply
            let action = ActionRequest(method: .gET, path: path)
            self.sendEvents([Event(id: id, body: .action(EventAction(action: .request(action))))])
        }
    }

    public func send(_ method: String, _ path: String, _ body: String, reply: @escaping (Int, String) -> Void) {
        queue.async {
            self.asks += 1
            let id = "ask-\(self.asks)"
            self.waiting[id] = reply
            let action = ActionRequest(body: body, method: HttpMethod(rawValue: method), path: path)
            self.sendEvents([Event(id: id, body: .action(EventAction(action: .request(action))))])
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
            self.ask("/v1/notifications/count") { [weak self] status, text in
                guard let self = self, (200...299).contains(status),
                      let count = try? self.decoder.decode(NotificationCount.self, from: Data(text.utf8)) else { return }
                Task { @MainActor in
                    self.seen.unreadNotifications = count.unread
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
                let mono = Int(ProcessInfo.processInfo.systemUptime * 1000)
                let now = Int(Date().timeIntervalSince1970 * 1000)
                let input = CoreIn(
                    contract: try! WireDate(wireVersion),
                    events: batch,
                    monoMs: mono,
                    nowMs: now,
                    type: .value
                )
                guard let inData = try? self.encoder.encode(input),
                      let outData = NativeCore.step(handle: h, input: inData),
                      let out = try? self.decoder.decode(CoreOut.self, from: outData) else {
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
        for reply in pending.values { reply(0, "") }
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
        ask("/v1/strings/\(language)") { [weak self] status, text in
            guard let self = self else { return }
            // A language this server does not have falls back to English, so a screen always has words.
            if !(200...299).contains(status) && language != Self.defaultLanguage {
                Task { @MainActor in self.readWords(Self.defaultLanguage, brand) }
                return
            }
            if (200...299).contains(status),
               let read = try? self.decoder.decode(Strings.self, from: Data(text.utf8)) {
                // A right to left language's words start with a right to left mark, so a line that
                // opens with the brand's Latin name still reads right to left.
                let rtl = read.dir == .rtl
                var mapped: [String: String] = [:]
                for (key, text) in read.texts {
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
            guard let wanted = now.profiles.first(where: { $0.id == now.active })?.language else { return }
            if wanted != now.language && wanted != self.matched {
                self.matched = wanted
                self.readWords(wanted, now.brand)
            }
        }
    }

    private func apply(_ out: CoreOut) {
        if let hello = out.view?.hello {
            Task { @MainActor in
                // Before any profile, the screens speak the device's language when the server has it.
                if self.seen.words.isEmpty {
                    let device = Locale.current.language.languageCode?.identifier ?? Self.defaultLanguage
                    self.readWords(device, hello.brand.name)
                }
            }
        }
        if let view = out.view {
            if view.session?.state == .signedOut && !retrying.isEmpty {
                let expired = retrying
                retrying.removeAll()
                for id in expired {
                    waiting.removeValue(forKey: id)?(401, "")
                }
            }
            Task { @MainActor in
                if let r = view.route { self.seen.route = r }
                if let d = view.deviceSignIn { self.seen.device = d }
                if let p = view.profiles?.profiles { self.seen.profiles = p }
                if let pl = view.play {
                    self.seen.play = pl
                    if let title = self.seen.detail?.name, !title.isEmpty {
                        let subtitle = pl.episode.map { "S\($0.season) E\($0.episode)" }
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
                if let hello = view.hello {
                    self.seen.take(hello)
                }
                if let s = view.session?.profile {
                    let prev = self.seen.active
                    self.seen.active = s
                    if s != prev {
                        self.refreshNotifications()
                    }
                }
                self.matchLanguage()
            }
        }

        self.wakeWorkItem?.cancel()
        if let at = out.nextWakeMs {
            let mono = Int(ProcessInfo.processInfo.systemUptime * 1000)
            let after = max(0, min(Int64(at - mono), Self.wakeCapMs))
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
            if let n = viewEffect.notice {
                Task { @MainActor in
                    self.said(n.text.isEmpty ? self.seen.words[n.label] : n.text)
                }
            }
        case .open, .log:
            break
        case .timer, .unknown:
            eventQueue.append(Event(id: effect.id, body: .unsupported(EventUnsupported())))
        }
    }

    private func kept(_ id: String, _ effect: EffectStore) -> Event {
        let key = effect.key ?? ""
        switch effect.op {
        case .get:
            return Event(id: id, body: .storeDone(EventStoreDone(value: store.get(key))))
        case .put:
            store.put(key, effect.value ?? "")
            return Event(id: id, body: .storeDone(EventStoreDone()))
        case .delete:
            store.delete(key)
            return Event(id: id, body: .storeDone(EventStoreDone()))
        case .list:
            return Event(id: id, body: .storeDone(EventStoreDone(keys: store.keys(key))))
        default:
            return Event(id: id, body: .unsupported(EventUnsupported()))
        }
    }

    private func secret(_ id: String, _ effect: EffectSecret) -> Event {
        let name = "core:\(effect.name)"
        switch effect.op {
        case .get:
            return Event(id: id, body: .secretDone(EventSecretDone(value: secrets.get(name))))
        case .put:
            // A refused write is not a write. Saying it was done would sign the viewer out at the
            // next launch with no signal, where the core keeps the tokens in memory instead.
            guard secrets.put(name, effect.value ?? "") else {
                return Event(id: id, body: .unsupported(EventUnsupported()))
            }
            return Event(id: id, body: .secretDone(EventSecretDone()))
        case .delete:
            secrets.drop(name)
            return Event(id: id, body: .secretDone(EventSecretDone()))
        default:
            return Event(id: id, body: .unsupported(EventUnsupported()))
        }
    }

    private func http(_ id: String, _ effect: EffectHttp) {
        let call = Call(
            method: effect.method.rawValue,
            url: base + effect.path,
            headers: effect.headers ?? [:],
            body: effect.body,
            deadlineMs: Int64(effect.deadlineMs)
        )
        network.send(call) { [weak self] answer in
            guard let self = self else { return }
            switch answer {
            case .noReply(let reason):
                self.queue.async {
                    self.retrying.remove(id)
                    self.waiting.removeValue(forKey: id)?(0, "")
                }
                self.sendEvents([Event(id: id, body: .httpFailed(EventHttpFailed(reason: NoAnswerReason(rawValue: reason))))])
            case .reply(let status, let text, let etag):
                let good = (200...299).contains(status)
                let toScreen = effect.to == .screen && good
                if toScreen {
                    self.keepScreen(effect.path, text)
                }
                let carriedToken = effect.headers?.keys.contains {
                    $0.caseInsensitiveCompare("Authorization") == .orderedSame
                } ?? false
                self.queue.async {
                    if status == 401 && carriedToken && !self.retrying.contains(id) {
                        // Core answers a 401 on a token-carrying request by refreshing and
                        // re-emitting the same effect id; keep waiting until retry or sign-out.
                        self.retrying.insert(id)
                    } else {
                        self.retrying.remove(id)
                        self.waiting.removeValue(forKey: id)?(status, text)
                    }
                }
                let bodyToSend = (!toScreen && !text.isEmpty) ? text : nil
                var headersMap: [String: String]? = nil
                if let tag = etag { headersMap = ["etag": tag] }
                let done = EventHttpDone(body: bodyToSend, headers: headersMap, status: status)
                self.sendEvents([Event(id: id, body: .httpDone(done))])
            }
        }
    }

    private func keepScreen(_ path: String, _ text: String) {
        let data = Data(text.utf8)
        Task { @MainActor in
            if path.hasPrefix("/v1/nav"),
               let nav = try? self.decoder.decode(Nav.self, from: data) {
                self.seen.nav = nav.items
            } else if path.hasPrefix("/v1/screens/"),
                      let screen = try? self.decoder.decode(Screen.self, from: data) {
                self.seen.screen = screen
            } else if path.hasPrefix("/v1/notifications/count"),
                      let count = try? self.decoder.decode(NotificationCount.self, from: data) {
                self.seen.unreadNotifications = count.unread
            } else if path.contains("/titles/") && !path.contains("/seasons/"),
                      let detail = try? self.decoder.decode(TitleDetail.self, from: data) {
                self.seen.detail = detail
            }
        }
    }
}
