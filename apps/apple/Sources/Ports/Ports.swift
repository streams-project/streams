// The hexagon of the Apple family. The core sits in the middle, and everything it needs from a
// device goes through one of these. They name the same ports as every other family.
import Contract
import Foundation
import Observation
import SwiftProtobuf

public struct Call: Sendable {
    public let method: String
    public let url: String
    public let headers: [String: String]
    /// Bytes, in the media type the core named in `headers` (protobuf, decision 82).
    public let body: Data?
    public let deadlineMs: Int64

    public init(
        method: String,
        url: String,
        headers: [String: String],
        body: Data?,
        deadlineMs: Int64
    ) {
        self.method = method
        self.url = url
        self.headers = headers
        self.body = body
        self.deadlineMs = deadlineMs
    }
}

public enum Answer: Sendable {
    case reply(status: Int, body: Data, etag: String?)
    case noReply(reason: String)
}

public protocol Network: AnyObject, Sendable {
    func send(_ call: Call, done: @escaping @Sendable (Answer) -> Void)
    /// Says when the device gains or loses its connection.
    func watch(_ changed: @escaping @Sendable (Bool) -> Void)
}

public protocol Secrets: AnyObject, Sendable {
    func get(_ name: String) -> Data?
    /// False when the store refused the write. The caller must say so rather than pretend: a
    /// session token that was never written signs the viewer out at the next launch.
    @discardableResult
    func put(_ name: String, _ value: Data) -> Bool
    func drop(_ name: String)
}

public protocol Store: AnyObject, Sendable {
    func get(_ key: String) -> Data?
    func put(_ key: String, _ value: Data)
    func delete(_ key: String)
    func keys(_ prefix: String) -> [String]
}

public protocol Player: AnyObject {
    func command(_ given: DriverCommand)
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void)
    func picture(_ context: Any) -> Any
    func now() -> Int64
    func lift(_ share: Float)
    func wordsLook(size: Int, color: String, background: String)
    var isPictureInPictureSupported: Bool { get }
    var isPictureInPictureActive: Bool { get }
    func togglePictureInPicture()
    func updateNowPlaying(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool)
    func setRemoteHandler(_ handler: @escaping (Action) -> Void)
    func airPlayPicker() -> Any?
    func shutdown()
}

extension Player {
    public var isPictureInPictureSupported: Bool { false }
    public var isPictureInPictureActive: Bool { false }
    public func togglePictureInPicture() {}
    public func updateNowPlaying(title: String, subtitle: String?, durationMs: Int64, positionMs: Int64, isPlaying: Bool) {}
    public func setRemoteHandler(_ handler: @escaping (Action) -> Void) {}
    public func airPlayPicker() -> Any? { nil }
    public func shutdown() {}
}

public protocol Reel: AnyObject {
    /// A picture of this address. It starts still until `play` says so. `ready` runs once, when it
    /// can show and play; `ended` runs when it finishes or cannot play.
    func picture(_ context: Any, url: String, loop: Bool, ready: @escaping () -> Void, ended: @escaping () -> Void) -> Any
    /// Starts or stops one film.
    func play(_ picture: Any, _ on: Bool)
    func release(_ picture: Any)
    func hold(_ still: Bool)
}

/// One picture wanted.
///
/// The box it will fill is asked for here and not left to the layout for two reasons: the read
/// starts before the first measure instead of a frame after it, and a picture read ahead of the
/// viewer lands under the same key as the one that is drawn, so reading ahead is worth something.
/// The nearest sample size is taken, so a w342 poster is not re-encoded to fit a box exactly.
public struct Want: Sendable, Hashable {
    public let url: String
    /// The box it will fill, in pixels, or 0 for the picture's own size.
    public let wide: Int
    public let high: Int
    /// True when the caller will read the pixels back, which is what taking a tint off a billboard
    /// or the picture behind a profile gate does. It is the same word the android family's port
    /// uses; this family's adapter needs nothing of it, because every picture it hands over is
    /// already backed by pixels a caller may read (`Adapters/Pictures.swift`). It is kept so the
    /// two families name one thing one way, and so a call site says what it means to do.
    public let pixels: Bool

    public init(url: String, wide: Int = 0, high: Int = 0, pixels: Bool = false) {
        self.url = url
        self.wide = wide
        self.high = high
        self.pixels = pixels
    }
}

/// A picture, or why there is none.
public enum Picture {
    /// A picture, as an object only the surface's own toolkit understands - the bargain
    /// ``Player/picture(_:)`` already makes, and for the same reason: this file may not name a type
    /// that belongs to one device. The family's adapter documents what it hands over.
    case painted(Any)
    /// Why there is no picture. The caller draws something else; it never waits for one that is
    /// not coming.
    case unpainted(reason: String)
}

/// The right to stop one read. Letting it go stops nothing.
public struct Stop: Sendable {
    private let act: @Sendable () -> Void

    public init(_ act: @escaping @Sendable () -> Void) {
        self.act = act
    }

    public func stop() { act() }
}

/// Pictures from the network: artwork, logos, treatments and the faces of profiles.
///
/// This was the one device capability of this family with no port. The network, the secrets, the
/// store, the player and the reel are all above; pictures went from a surface straight into
/// SwiftUI's `AsyncImage`, which does its own networking, keeps its own cache and never writes the
/// word `URLSession` - so the ring check's ban on that word passed on every run while four surface
/// sites fetched from the network themselves (`notes/216`).
///
/// What is here is what the surfaces' own call sites ask for and nothing more: a url, the box it
/// will fill, whether the caller means to read the pixels back, a way to stop, a read ahead of the
/// viewer, and a look in the cache that answers in place. Drawing is not here, because drawing is
/// what a surface is for.
public protocol Pictures: AnyObject, Sendable {
    /// Reads one picture. `done` runs once, on the main queue, with a ``Picture/painted(_:)`` or a
    /// ``Picture/unpainted(reason:)``. A read that was stopped answers neither.
    func fetch(_ want: Want, done: @escaping (Picture) -> Void) -> Stop

    /// Reads a picture into the cache before anything draws it, at the size the box will ask for,
    /// so a row is already painted when the viewer reaches it.
    ///
    /// `done` runs whether the picture arrived or not, because a failed read has to stop a wait as
    /// surely as a good one.
    func warm(_ want: Want, done: @escaping () -> Void)

    /// The picture already in memory, or nothing, answered in place.
    ///
    /// Not in the android family's port, and it is here for a difference in the toolkits rather
    /// than a difference of opinion: a Compose picture reads its loader's memory cache inside the
    /// draw, while SwiftUI runs a view's `task` only after that view's first frame is on screen.
    /// Without this a row scrolled back would draw one blank frame per tile for pictures that are
    /// already in hand, which is exactly what the cache inside `Art.swift` was written to avoid.
    func kept(_ want: Want) -> Picture?
}

extension Pictures {
    /// A read ahead of the viewer that nobody is waiting on.
    public func warm(_ want: Want) { warm(want) {} }

    /// One picture, awaited. Cancelling the task that asked stops the read, and the answer is then
    /// an ``Picture/unpainted(reason:)``: a Swift continuation has to be resumed exactly once, so
    /// "answers neither" is the port's contract with ``fetch(_:done:)`` and not with this.
    public func picture(_ want: Want) async -> Picture {
        let read = PictureRead()
        return await withTaskCancellationHandler {
            await withCheckedContinuation { (continuation: CheckedContinuation<Picture, Never>) in
                read.start(continuation) { done in fetch(want, done: done) }
            }
        } onCancel: {
            read.cancel()
        }
    }
}

/// One awaited read, so it answers exactly once however the race falls: a picture that arrives
/// after the task was cancelled is dropped, and a cancellation that lands before the read began
/// stops it as soon as there is something to stop.
final class PictureRead: @unchecked Sendable {
    private let lock = NSLock()
    private var waiting: CheckedContinuation<Picture, Never>?
    private var stop: Stop?
    private var cancelled = false

    func start(
        _ continuation: CheckedContinuation<Picture, Never>,
        _ begin: (@escaping (Picture) -> Void) -> Stop
    ) {
        lock.lock()
        waiting = continuation
        lock.unlock()
        let stop = begin { [weak self] picture in self?.landed(picture) }
        lock.lock()
        let late = cancelled
        self.stop = stop
        lock.unlock()
        if late {
            stop.stop()
            landed(.unpainted(reason: "stopped"))
        }
    }

    func cancel() {
        lock.lock()
        cancelled = true
        let stop = self.stop
        lock.unlock()
        stop?.stop()
        landed(.unpainted(reason: "stopped"))
    }

    private func landed(_ picture: Picture) {
        lock.lock()
        let continuation = waiting
        waiting = nil
        lock.unlock()
        continuation?.resume(returning: picture)
    }
}

/// Identifies the route screen address and profile/scope a loaded `Screen` body belongs to.
public struct ScreenOrigin: Equatable, Sendable {
    public var path: String
    public var profile: String?
    public var scope: String?

    public init(path: String, profile: String? = nil, scope: String? = nil) {
        self.path = path
        self.profile = profile
        self.scope = scope
    }
}

extension RouteTarget {
    /// The `/v1/screens/...` path Core requests for this route, or `nil` for non-screen routes.
    public var screenPath: String? {
        let name: ScreenName? = switch target {
        case .home: .home
        case .kidsHome: .kids
        case .screen: hasScreen ? screen : nil
        default: nil
        }
        guard let name, !name.word.isEmpty else { return nil }
        let genreValue = hasGenre ? genre : ""
        return genreValue.isEmpty
            ? "/v1/screens/\(name.word)"
            : "/v1/screens/\(name.word)?genre=\(genreValue)"
    }
}

@Observable
@MainActor
public final class Seen {
    public var route: RouteTarget? = nil
    public var device: DeviceSignInView? = nil
    /// Where the last account action stands: working, done or refused.
    public var account: AccountStepView? = nil
    /// What the hello says of codes and passwords, so a screen says the numbers this service uses.
    public var limits = Limits()
    public var profiles: [Profile] = []
    public var play: PlayView? = nil
    public var screen: Screen? = nil
    /// Route screen address and profile/scope that produced `screen`.
    public var screenOrigin: ScreenOrigin? = nil
    public var nav: [NavItem] = []
    public var active: String? = nil
    /// The core's own word that who is watching is asked again. Screens read `asksWho`.
    public var gateAsks: Bool = false
    /// Opaque account/profile scope carried by the current session and HTTP effects.
    public var scope: String? = nil
    public var words: [String: String] = [:]
    public var language: String = ""
    /// True when that language runs right to left: the interface mirrors, the player never does.
    public var rtl: Bool = false
    public var detail: TitleDetail? = nil
    public var notice: String? = nil
    /// How many notices have been said in this run. The slot is app wide and a notice is one time,
    /// so a screen that acts records this count first and reads the slot as its own answer only
    /// once the count has moved. Without it a screen shows words another screen left behind.
    public var notices: Int = 0
    public var brand: String = ""
    public var server: String = ""
    /// False only when the server explicitly says visitors may browse without signing in.
    public var accountsRequired: Bool = true
    public var positionMs: Int64 = 0
    public var lengthMs: Int64 = 0
    public var audio: [Track] = []
    public var text: [Track] = []
    public var unreadNotifications: Int = 0
    public var offline: Bool = false
    /// What this device keeps for the profile in use, once the core has read its list. A device with
    /// no place to keep files never has one.
    public var downloads: DownloadsView? = nil

    public init() {}
}

extension Seen {
    /// True while the profile picker stands in place of every page: after time away, until it is
    /// answered.
    public var asksWho: Bool { gateAsks && !profiles.isEmpty }

    /// Where the app stands: at the picker while it asks, and otherwise where the core says.
    public var stands: RouteTarget? { asksWho ? RouteTarget.with { $0.target = .profiles } : route }

    /// What a server's hello says that a screen draws: whose brand this is, and whether a visitor
    /// may look round without an account.
    ///
    /// One place, so the answer the doors read is the answer the contract gives: a hello that does
    /// not say (`features.accounts_required` absent, which the contract defines as "accounts are
    /// required") leaves the door asking for an account, and only an explicit `false` opens it.
    /// Before this the line sat inline in `CoreHost/Host.swift`, which no test target can build, so
    /// nothing could break it and be seen.
    /// A hello with no `accounts_required` is the server saying nothing, and the contract's answer
    /// to that is that accounts are required: a visitor is let in only by a server that says so.
    public func take(_ hello: Hello) {
        if hello.hasBrand { brand = hello.brand.name }
        if hello.hasLimits { limits = hello.limits }
        accountsRequired = hello.features.hasAccountsRequired ? hello.features.accountsRequired : true
    }

    /// Store a screen body together with the route address and profile/scope it came from.
    public func setScreen(_ screen: Screen, origin: ScreenOrigin) {
        self.screen = screen
        self.screenOrigin = origin
    }

    /// What one step's view changes. A part the view carries replaces the old one; an absent part
    /// keeps it. Every part is read through its presence check: a protobuf message hands back a
    /// default for a part it does not carry, so a missed check would quietly replace the route
    /// with an empty one on every step (decision 82, D3). Returns the profile put in use, if any.
    @discardableResult
    public func take(_ view: View) -> String? {
        let prevActive = active
        let prevScope = scope
        if view.hasRoute { route = view.route }
        if view.hasDeviceSignIn { device = view.deviceSignIn }
        if view.hasAccount { account = view.account }
        if view.hasProfiles { profiles = view.profiles.profiles }
        if view.hasPlay { play = view.play }
        if view.hasHello { take(view.hello) }
        if view.hasDownloads { downloads = view.downloads }
        if view.hasGate { gateAsks = view.gate.ask }
        var enteredProfile: String? = nil
        if view.hasSession {
            scope = view.session.hasScope ? view.session.scope : nil
            if view.session.hasProfile {
                active = view.session.profile
                enteredProfile = view.session.profile
            } else if view.session.state != .signedIn {
                active = nil
                gateAsks = false
            }
        }
        // What the profile before was shown goes with it, and the screens wait as at a first start.
        // A page of another address goes too (including switching between two genre routes).
        if active != prevActive || scope != prevScope {
            screen = nil
            screenOrigin = nil
            detail = nil
            nav = []
            unreadNotifications = 0
        } else if view.hasRoute, let nextPath = route?.screenPath, screenOrigin?.path != nextPath {
            screen = nil
            screenOrigin = nil
        }
        return enteredProfile
    }
}

/// How long until the core asks to be stepped again, capped, or nil when it asks for no wake.
public func wakeAfter(_ out: CoreOut, nowMonoMs: Int64, capMs: Int64) -> Int64? {
    guard out.hasNextWakeMs else { return nil }
    return max(0, min(Int64(out.nextWakeMs) - nowMonoMs, capMs))
}

extension Seen {
}

public protocol Shell: AnyObject {
    @MainActor var seen: Seen { get }
    var player: Player { get }
    var reel: Reel { get }
    /// Where a surface's pictures come from.
    ///
    /// No default, and no stand-in for one. A port that is defaulted is a seam that rots: a surface
    /// compiles against it and gets refusals at run time instead of pictures. `App/Main.swift` and
    /// `PhoneApp/Main.swift` build `UrlPictures` and `CoreHost/Host.swift` carries it, so a family
    /// that forgets to plug one in fails to compile, which is where that mistake belongs. The draw
    /// sites take it by value for the same reason (`SurfacesShared/Art.swift`).
    var pictures: Pictures { get }
    /// Where files are kept, on a device that keeps any.
    var downloads: Downloads? { get }
    func retry()
    func go(_ address: String)
    func swap(_ address: String)
    func back()
    func act(_ action: Action)
    /// A read. The answer is on the core's wire, protobuf (decision 82): read it with
    /// `try T(serializedBytes:)`, or use `read(_:as:)`.
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void)
    /// A change the viewer made. `body` is a message's bytes.
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void)
    func keep(_ profile: Profile)
    func keepAll(_ profiles: [Profile])
    func speak(_ language: String?)
    func refreshNotifications()
}

extension Shell {
    public var downloads: Downloads? { nil }

    public func askStatus(_ path: String) async -> (Int, Data) {
        await withCheckedContinuation { continuation in
            ask(path) { status, body in
                continuation.resume(returning: (status, body))
            }
        }
    }

    public func sendStatus(_ method: String, _ path: String, _ body: Data = Data()) async -> (Int, Data) {
        await withCheckedContinuation { continuation in
            send(method, path, body) { status, answer in
                continuation.resume(returning: (status, answer))
            }
        }
    }

    public func read(_ path: String) async -> Data? {
        let (status, body) = await askStatus(path)
        return (200...299).contains(status) ? body : nil
    }

    /// A read, as the message it holds, or nil when the read or the message failed.
    public func read<T: SwiftProtobuf.Message>(_ path: String, as: T.Type) async -> T? {
        guard let body = await read(path) else { return nil }
        return try? T(serializedBytes: body)
    }

    public func write(_ method: String, _ path: String, _ body: Data = Data()) async -> Data? {
        let (status, answer) = await sendStatus(method, path, body)
        return (200...299).contains(status) ? answer : nil
    }
}
