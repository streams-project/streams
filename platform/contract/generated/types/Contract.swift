// Generated from the contract. Do not edit.

import Foundation

public let wireVersion = "2026-11-05"
public let abiVersion = 2

/// Every address the apps open.
public enum Address {
    public static let start = "/"
    public static let home = "/browse"
    public static let kids = "/kids"
    public static let series = "/browse/genre/83"
    public static let films = "/browse/genre/34399"
    public static let new = "/latest"
    public static let games = "/games"
    public static let my_list = "/browse/my-list"
    public static let mine = "/mine"
    public static let language = "/browse/original-audio"
    public static let search = "/search"
    public static let notifications = "/notifications"
    public static let activity = "/settings/viewed"
    public static let clips = "/clips"
    public static let help = "/help"
    public static let settings = "/settings"
    public static let profiles = "/profiles"
    public static let sign_in = "/login"
    public static let activate = "/activate"
    public static let genre = "/browse/genre/"
    public static let title = "/title/"
    public static let watch = "/watch/"

    /// Where a tab lives, by the screen's word.
    public static func of(_ screen: String) -> String {
        switch screen {
        case "home": return "/browse"
        case "kids": return "/kids"
        case "series": return "/browse/genre/83"
        case "films": return "/browse/genre/34399"
        case "new": return "/latest"
        case "games": return "/games"
        case "my-list": return "/browse/my-list"
        case "mine": return "/mine"
        case "language": return "/browse/original-audio"
        case "search": return "/search"
        case "notifications": return "/notifications"
        case "activity": return "/settings/viewed"
        case "clips": return "/clips"
        case "help": return "/help"
        case "settings": return "/settings"
        default: return home
        }
    }
}

/// A value the contract refuses, named by its type.
public enum ContractError: Error { case refused(String) }

public struct Account: Codable, Equatable, Sendable {
    public var email: String
    public var firstName: String
    public var id: String
    public var lastName: String
    public var phone: String?

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case firstName = "first_name"
        case id = "id"
        case lastName = "last_name"
        case phone = "phone"
    }

    public init(email: String, firstName: String, id: String, lastName: String, phone: String? = nil) {
        self.email = email
        self.firstName = firstName
        self.id = id
        self.lastName = lastName
        self.phone = phone
    }
}

/// Everything held about an account, in plain JSON.
public struct AccountExport: Codable, Equatable, Sendable {
    public var account: Account
    public var devices: [DeviceSession]
    public var profiles: [Profile]

    enum CodingKeys: String, CodingKey {
        case account = "account"
        case devices = "devices"
        case profiles = "profiles"
    }

    public init(account: Account, devices: [DeviceSession], profiles: [Profile]) {
        self.account = account
        self.devices = devices
        self.profiles = profiles
    }
}

/// Which account action `View.account` speaks of. Each word is an `Action` of the same name.
public struct AccountStep: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let signIn = AccountStep(rawValue: "sign_in")
    public static let sendCode = AccountStep(rawValue: "send_code")
    public static let signInCode = AccountStep(rawValue: "sign_in_code")
    public static let signUp = AccountStep(rawValue: "sign_up")
    public static let startRecovery = AccountStep(rawValue: "start_recovery")
    public static let finishRecovery = AccountStep(rawValue: "finish_recovery")
    public static let confirm = AccountStep(rawValue: "confirm")
    public static let approveDevice = AccountStep(rawValue: "approve_device")
    public static let denyDevice = AccountStep(rawValue: "deny_device")
}

/// Where that action stands.
public struct AccountStepState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let sending = AccountStepState(rawValue: "sending")
    public static let done = AccountStepState(rawValue: "done")
    public static let idle = AccountStepState(rawValue: "idle")
    public static let failed = AccountStepState(rawValue: "failed")
}

/// Where the last account action stands, so a screen can show that it is working and move on when it is done.
public struct AccountStepView: Codable, Equatable, Sendable {
    /// Seconds the code that was sent lives, or the proof that was given holds.
    public var expiresIn: Int?
    /// Seconds until another code may be asked for, counted from when it reached this view.
    public var resendIn: Int?
    public var state: AccountStepState
    public var step: AccountStep

    enum CodingKeys: String, CodingKey {
        case expiresIn = "expires_in"
        case resendIn = "resend_in"
        case state = "state"
        case step = "step"
    }

    public init(expiresIn: Int? = nil, resendIn: Int? = nil, state: AccountStepState, step: AccountStep) {
        self.expiresIn = expiresIn
        self.resendIn = resendIn
        self.state = state
        self.step = step
    }
}

public struct AccountUpdate: Codable, Equatable, Sendable {
    public var firstName: String?
    public var lastName: String?

    enum CodingKeys: String, CodingKey {
        case firstName = "first_name"
        case lastName = "last_name"
    }

    public init(firstName: String? = nil, lastName: String? = nil) {
        self.firstName = firstName
        self.lastName = lastName
    }
}

/// What a screen asks for.
public struct ActionSignIn: Codable, Equatable, Sendable {
    public var email: String
    public var password: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case password = "password"
    }

    public init(email: String, password: String) {
        self.email = email
        self.password = password
    }
}

public struct ActionSendCode: Codable, Equatable, Sendable {
    public var email: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
    }

    public init(email: String) {
        self.email = email
    }
}

/// The code as it was typed. The core drops spaces and hyphens, here and in every other action that carries one.
public struct ActionSignInCode: Codable, Equatable, Sendable {
    public var code: String
    public var email: String

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case email = "email"
    }

    public init(code: String, email: String) {
        self.code = code
        self.email = email
    }
}

/// Make an account and sign in to it. `name` is the whole name in one field.
public struct ActionSignUp: Codable, Equatable, Sendable {
    public var email: String
    public var name: String
    public var password: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case name = "name"
        case password = "password"
    }

    public init(email: String, name: String, password: String) {
        self.email = email
        self.name = name
        self.password = password
    }
}

/// Ask for a code that sets a new password.
public struct ActionStartRecovery: Codable, Equatable, Sendable {
    public var email: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
    }

    public init(email: String) {
        self.email = email
    }
}

/// Set the new password with that code, and sign in with it.
public struct ActionFinishRecovery: Codable, Equatable, Sendable {
    public var code: String
    public var email: String
    public var newPassword: String

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case email = "email"
        case newPassword = "new_password"
    }

    public init(code: String, email: String, newPassword: String) {
        self.code = code
        self.email = email
        self.newPassword = newPassword
    }
}

/// Prove it is the account holder, with either one, before a change that asks for it.
public struct ActionConfirm: Codable, Equatable, Sendable {
    public var code: String?
    public var password: String?

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case password = "password"
    }

    public init(code: String? = nil, password: String? = nil) {
        self.code = code
        self.password = password
    }
}

/// Let the device that shows this code sign in to this account.
public struct ActionApproveDevice: Codable, Equatable, Sendable {
    public var userCode: String

    enum CodingKeys: String, CodingKey {
        case userCode = "user_code"
    }

    public init(userCode: String) {
        self.userCode = userCode
    }
}

public struct ActionDenyDevice: Codable, Equatable, Sendable {
    public var userCode: String

    enum CodingKeys: String, CodingKey {
        case userCode = "user_code"
    }

    public init(userCode: String) {
        self.userCode = userCode
    }
}

/// Start device sign in. The core asks for a code, polls and renews it, and the screen draws `View.device_sign_in`. While a code is live this changes nothing.
public struct ActionDeviceSignIn: Codable, Equatable, Sendable {
    public var deviceName: String

    enum CodingKeys: String, CodingKey {
        case deviceName = "device_name"
    }

    public init(deviceName: String) {
        self.deviceName = deviceName
    }
}

public struct ActionDeviceSignInStop: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct ActionSignOut: Codable, Equatable, Sendable {
    public var everywhere: Bool

    enum CodingKeys: String, CodingKey {
        case everywhere = "everywhere"
    }

    public init(everywhere: Bool) {
        self.everywhere = everywhere
    }
}

public struct ActionEnterProfile: Codable, Equatable, Sendable {
    public var pin: String?
    public var profile: String

    enum CodingKeys: String, CodingKey {
        case pin = "pin"
        case profile = "profile"
    }

    public init(pin: String? = nil, profile: String) {
        self.pin = pin
        self.profile = profile
    }
}

public struct ActionPlay: Codable, Equatable, Sendable {
    public var episode: EpisodeRef?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case title = "title"
    }

    public init(episode: EpisodeRef? = nil, title: TitleKey) {
        self.episode = episode
        self.title = title
    }
}

public struct ActionPause: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct ActionUnpause: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct ActionSeek: Codable, Equatable, Sendable {
    public var toMs: Int

    enum CodingKeys: String, CodingKey {
        case toMs = "to_ms"
    }

    public init(toMs: Int) {
        self.toMs = toMs
    }
}

public struct ActionSelectAudio: Codable, Equatable, Sendable {
    public var track: String

    enum CodingKeys: String, CodingKey {
        case track = "track"
    }

    public init(track: String) {
        self.track = track
    }
}

public struct ActionSelectText: Codable, Equatable, Sendable {
    public var track: String?

    enum CodingKeys: String, CodingKey {
        case track = "track"
    }

    public init(track: String? = nil) {
        self.track = track
    }
}

public struct ActionNextSubtitleFile: Codable, Equatable, Sendable {

    public init() {
    }
}

/// Set playback speed as a percentage of normal speed (e.g. 100 = 1.0x, 150 = 1.5x).
public struct ActionSetRate: Codable, Equatable, Sendable {
    public var percent: Int

    enum CodingKeys: String, CodingKey {
        case percent = "percent"
    }

    public init(percent: Int) {
        self.percent = percent
    }
}

public struct ActionStop: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct ActionCommand: Codable, Equatable, Sendable {
    public var command: Command

    enum CodingKeys: String, CodingKey {
        case command = "command"
    }

    public init(command: Command) {
        self.command = command
    }
}

/// Send a prepared request with this session's token. The http effect takes the id of this event and its class is always plain, so whoever prepared it gets the answer under that id. Tokens stay in the core.
public struct ActionRequest: Codable, Equatable, Sendable {
    public var body: String?
    public var method: HttpMethod
    public var path: String

    enum CodingKeys: String, CodingKey {
        case body = "body"
        case method = "method"
        case path = "path"
    }

    public init(body: String? = nil, method: HttpMethod, path: String) {
        self.body = body
        self.method = method
        self.path = path
    }
}

/// Something asked of one download. `card` comes with an `add`.
public struct ActionDownload: Codable, Equatable, Sendable {
    public var card: DownloadCard?
    public var episode: EpisodeRef?
    public var op: DownloadOp
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case card = "card"
        case episode = "episode"
        case op = "op"
        case title = "title"
    }

    public init(card: DownloadCard? = nil, episode: EpisodeRef? = nil, op: DownloadOp, title: TitleKey) {
        self.card = card
        self.episode = episode
        self.op = op
        self.title = title
    }
}

/// Whether downloads move over Wi-Fi alone. True until the viewer says otherwise.
public struct ActionDownloadsWifiOnly: Codable, Equatable, Sendable {
    public var on: Bool

    enum CodingKeys: String, CodingKey {
        case on = "on"
    }

    public init(on: Bool) {
        self.on = on
    }
}

public enum Action: Codable, Equatable, Sendable {
    case signIn(ActionSignIn)
    case sendCode(ActionSendCode)
    case signInCode(ActionSignInCode)
    case signUp(ActionSignUp)
    case startRecovery(ActionStartRecovery)
    case finishRecovery(ActionFinishRecovery)
    case confirm(ActionConfirm)
    case approveDevice(ActionApproveDevice)
    case denyDevice(ActionDenyDevice)
    case deviceSignIn(ActionDeviceSignIn)
    case deviceSignInStop(ActionDeviceSignInStop)
    case signOut(ActionSignOut)
    case enterProfile(ActionEnterProfile)
    case play(ActionPlay)
    case pause(ActionPause)
    case unpause(ActionUnpause)
    case seek(ActionSeek)
    case selectAudio(ActionSelectAudio)
    case selectText(ActionSelectText)
    case nextSubtitleFile(ActionNextSubtitleFile)
    case setRate(ActionSetRate)
    case stop(ActionStop)
    case command(ActionCommand)
    case request(ActionRequest)
    case download(ActionDownload)
    case downloadsWifiOnly(ActionDownloadsWifiOnly)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "action" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "sign_in": self = .signIn(try ActionSignIn(from: decoder))
        case "send_code": self = .sendCode(try ActionSendCode(from: decoder))
        case "sign_in_code": self = .signInCode(try ActionSignInCode(from: decoder))
        case "sign_up": self = .signUp(try ActionSignUp(from: decoder))
        case "start_recovery": self = .startRecovery(try ActionStartRecovery(from: decoder))
        case "finish_recovery": self = .finishRecovery(try ActionFinishRecovery(from: decoder))
        case "confirm": self = .confirm(try ActionConfirm(from: decoder))
        case "approve_device": self = .approveDevice(try ActionApproveDevice(from: decoder))
        case "deny_device": self = .denyDevice(try ActionDenyDevice(from: decoder))
        case "device_sign_in": self = .deviceSignIn(try ActionDeviceSignIn(from: decoder))
        case "device_sign_in_stop": self = .deviceSignInStop(try ActionDeviceSignInStop(from: decoder))
        case "sign_out": self = .signOut(try ActionSignOut(from: decoder))
        case "enter_profile": self = .enterProfile(try ActionEnterProfile(from: decoder))
        case "play": self = .play(try ActionPlay(from: decoder))
        case "pause": self = .pause(try ActionPause(from: decoder))
        case "unpause": self = .unpause(try ActionUnpause(from: decoder))
        case "seek": self = .seek(try ActionSeek(from: decoder))
        case "select_audio": self = .selectAudio(try ActionSelectAudio(from: decoder))
        case "select_text": self = .selectText(try ActionSelectText(from: decoder))
        case "next_subtitle_file": self = .nextSubtitleFile(try ActionNextSubtitleFile(from: decoder))
        case "set_rate": self = .setRate(try ActionSetRate(from: decoder))
        case "stop": self = .stop(try ActionStop(from: decoder))
        case "command": self = .command(try ActionCommand(from: decoder))
        case "request": self = .request(try ActionRequest(from: decoder))
        case "download": self = .download(try ActionDownload(from: decoder))
        case "downloads_wifi_only": self = .downloadsWifiOnly(try ActionDownloadsWifiOnly(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .signIn(let value):
            try tagged.encode("sign_in", forKey: .tag)
            try value.encode(to: encoder)
        case .sendCode(let value):
            try tagged.encode("send_code", forKey: .tag)
            try value.encode(to: encoder)
        case .signInCode(let value):
            try tagged.encode("sign_in_code", forKey: .tag)
            try value.encode(to: encoder)
        case .signUp(let value):
            try tagged.encode("sign_up", forKey: .tag)
            try value.encode(to: encoder)
        case .startRecovery(let value):
            try tagged.encode("start_recovery", forKey: .tag)
            try value.encode(to: encoder)
        case .finishRecovery(let value):
            try tagged.encode("finish_recovery", forKey: .tag)
            try value.encode(to: encoder)
        case .confirm(let value):
            try tagged.encode("confirm", forKey: .tag)
            try value.encode(to: encoder)
        case .approveDevice(let value):
            try tagged.encode("approve_device", forKey: .tag)
            try value.encode(to: encoder)
        case .denyDevice(let value):
            try tagged.encode("deny_device", forKey: .tag)
            try value.encode(to: encoder)
        case .deviceSignIn(let value):
            try tagged.encode("device_sign_in", forKey: .tag)
            try value.encode(to: encoder)
        case .deviceSignInStop(let value):
            try tagged.encode("device_sign_in_stop", forKey: .tag)
            try value.encode(to: encoder)
        case .signOut(let value):
            try tagged.encode("sign_out", forKey: .tag)
            try value.encode(to: encoder)
        case .enterProfile(let value):
            try tagged.encode("enter_profile", forKey: .tag)
            try value.encode(to: encoder)
        case .play(let value):
            try tagged.encode("play", forKey: .tag)
            try value.encode(to: encoder)
        case .pause(let value):
            try tagged.encode("pause", forKey: .tag)
            try value.encode(to: encoder)
        case .unpause(let value):
            try tagged.encode("unpause", forKey: .tag)
            try value.encode(to: encoder)
        case .seek(let value):
            try tagged.encode("seek", forKey: .tag)
            try value.encode(to: encoder)
        case .selectAudio(let value):
            try tagged.encode("select_audio", forKey: .tag)
            try value.encode(to: encoder)
        case .selectText(let value):
            try tagged.encode("select_text", forKey: .tag)
            try value.encode(to: encoder)
        case .nextSubtitleFile(let value):
            try tagged.encode("next_subtitle_file", forKey: .tag)
            try value.encode(to: encoder)
        case .setRate(let value):
            try tagged.encode("set_rate", forKey: .tag)
            try value.encode(to: encoder)
        case .stop(let value):
            try tagged.encode("stop", forKey: .tag)
            try value.encode(to: encoder)
        case .command(let value):
            try tagged.encode("command", forKey: .tag)
            try value.encode(to: encoder)
        case .request(let value):
            try tagged.encode("request", forKey: .tag)
            try value.encode(to: encoder)
        case .download(let value):
            try tagged.encode("download", forKey: .tag)
            try value.encode(to: encoder)
        case .downloadsWifiOnly(let value):
            try tagged.encode("downloads_wifi_only", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// Age card shown once at the start of play.
public struct AgeCard: Codable, Equatable, Sendable {
    public var label: String
    public var reasons: [String]?

    enum CodingKeys: String, CodingKey {
        case label = "label"
        case reasons = "reasons"
    }

    public init(label: String, reasons: [String]? = nil) {
        self.label = label
        self.reasons = reasons
    }
}

/// An age mark, as this viewer reads it. Each screen picks its shape.
public struct AgeMark: Codable, Equatable, Sendable {
    public var label: String
    public var tone: AgeTone

    enum CodingKeys: String, CodingKey {
        case label = "label"
        case tone = "tone"
    }

    public init(label: String, tone: AgeTone) {
        self.label = label
        self.tone = tone
    }
}

/// The colour family of an age mark. The server picks it and each app paints it.
public struct AgeTone: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let green = AgeTone(rawValue: "green")
    public static let yellow = AgeTone(rawValue: "yellow")
    public static let orange = AgeTone(rawValue: "orange")
    public static let pink = AgeTone(rawValue: "pink")
    public static let red = AgeTone(rawValue: "red")
    public static let darkRed = AgeTone(rawValue: "dark_red")
    public static let blue = AgeTone(rawValue: "blue")
    public static let grey = AgeTone(rawValue: "grey")
}

/// One way to play. Attempts arrive in the order to try, ranked once on the server. `headers` is required, even when empty, and no provider name is carried.
public struct Attempt: Codable, Equatable, Sendable {
    public var audio: [String]?
    /// Bits per second the source declares. Absent when nothing read one.
    public var bitrate: Int?
    public var codecs: [String]?
    public var container: String?
    /// Wall time, ms since 1970, after which the address stops working.
    public var expiresAtMs: Int?
    /// Opaque group. After a failure the core skips other attempts of this group.
    public var group: String
    /// Headers the player must send, such as Referer, Origin, User-Agent.
    public var headers: [String: String]
    public var height: Int?
    public var id: String
    /// Key delivery path for a protected stream. Filled only by the server.
    public var key: KeyDelivery?
    public var kind: AttemptKind
    public var url: String
    /// True when the finder fetched and read this address.
    public var verified: Bool

    enum CodingKeys: String, CodingKey {
        case audio = "audio"
        case bitrate = "bitrate"
        case codecs = "codecs"
        case container = "container"
        case expiresAtMs = "expires_at_ms"
        case group = "group"
        case headers = "headers"
        case height = "height"
        case id = "id"
        case key = "key"
        case kind = "kind"
        case url = "url"
        case verified = "verified"
    }

    public init(audio: [String]? = nil, bitrate: Int? = nil, codecs: [String]? = nil, container: String? = nil, expiresAtMs: Int? = nil, group: String, headers: [String: String], height: Int? = nil, id: String, key: KeyDelivery? = nil, kind: AttemptKind, url: String, verified: Bool) {
        self.audio = audio
        self.bitrate = bitrate
        self.codecs = codecs
        self.container = container
        self.expiresAtMs = expiresAtMs
        self.group = group
        self.headers = headers
        self.height = height
        self.id = id
        self.key = key
        self.kind = kind
        self.url = url
        self.verified = verified
    }
}

/// How an attempt is played.
public struct AttemptKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let hls = AttemptKind(rawValue: "hls")
    public static let dash = AttemptKind(rawValue: "dash")
    public static let file = AttemptKind(rawValue: "file")
    public static let embed = AttemptKind(rawValue: "embed")
}

/// One picture a profile can wear.
public struct AvatarPicture: Codable, Equatable, Sendable {
    public var name: String
    /// Where the picture sits on this server.
    public var path: String

    enum CodingKeys: String, CodingKey {
        case name = "name"
        case path = "path"
    }

    public init(name: String, path: String) {
        self.name = name
        self.path = path
    }
}

/// A row of pictures on one theme. `kids` says a Kids profile may wear them.
public struct AvatarSet: Codable, Equatable, Sendable {
    public var kids: Bool
    public var name: String
    public var pictures: [AvatarPicture]

    enum CodingKeys: String, CodingKey {
        case kids = "kids"
        case name = "name"
        case pictures = "pictures"
    }

    public init(kids: Bool, name: String, pictures: [AvatarPicture]) {
        self.kids = kids
        self.name = name
        self.pictures = pictures
    }
}

public struct AvatarSets: Codable, Equatable, Sendable {
    public var sets: [AvatarSet]

    enum CodingKeys: String, CodingKey {
        case sets = "sets"
    }

    public init(sets: [AvatarSet]) {
        self.sets = sets
    }
}

/// A mark on a tile.
public struct Badge: Codable, Equatable, Sendable {
    public var kind: BadgeKind
    public var rank: Int?

    enum CodingKeys: String, CodingKey {
        case kind = "kind"
        case rank = "rank"
    }

    public init(kind: BadgeKind, rank: Int? = nil) {
        self.kind = kind
        self.rank = rank
    }
}

/// Marks on a tile.
public struct BadgeKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let ranked = BadgeKind(rawValue: "ranked")
    public static let new = BadgeKind(rawValue: "new")
}

/// Where the body of an answer goes. An answer outside 200 to 299 always comes to the core, because the core reads its error code.
public struct BodyTarget: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let core = BodyTarget(rawValue: "core")
    public static let screen = BodyTarget(rawValue: "screen")
}

/// Name and contact, filled into text at render time.
public struct BrandValues: Codable, Equatable, Sendable {
    public var name: String
    public var supportEmail: String

    enum CodingKeys: String, CodingKey {
        case name = "name"
        case supportEmail = "support_email"
    }

    public init(name: String, supportEmail: String) {
        self.name = name
        self.supportEmail = supportEmail
    }
}

/// Whether a resolved source link may be reused across viewers on the server. Absent defaults to `Private` (fail-closed: never shared across users).
public struct CacheScope: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let `private` = CacheScope(rawValue: "private")
    public static let shared = CacheScope(rawValue: "shared")
}

/// A day of the calendar, YYYY-MM-DD. The app writes it out in the viewer's own words.
public struct CalendarDay: Codable, Hashable, Sendable {
    public let rawValue: String

    public init(_ rawValue: String) throws {
        guard rawValue.range(of: "^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$", options: .regularExpression) != nil else {
            throw ContractError.refused("CalendarDay")
        }
        self.rawValue = rawValue
    }

    public init(from decoder: Decoder) throws {
        try self.init(try decoder.singleValueContainer().decode(String.self))
    }

    public func encode(to encoder: Encoder) throws {
        var single = encoder.singleValueContainer()
        try single.encode(rawValue)
    }
}

/// What a device can do. The server filters attempts and sections by this card.
public struct CapabilityCard: Codable, Equatable, Sendable {
    /// True when the player switches variants during play.
    public var adaptive: Bool
    public var app: String
    /// Attempt kinds this player opens. An embed appears only when listed here.
    public var attemptKinds: [AttemptKind]
    public var `class`: DeviceClass
    /// Codecs this player opens, such as avc1, hvc1, mp4a.
    public var codecs: [String]
    /// Containers this player opens, such as ts, fmp4, mp4.
    public var containers: [String]
    public var form: Form
    public var input: [InputKind]
    /// Key systems this player opens. Empty means none, and a protected attempt is dropped for this device.
    public var keySystems: [KeySystem]?
    public var languages: [String]
    public var maxHeight: Int
    /// Request headers the player can set on media, such as Referer.
    public var mediaHeaders: [String]
    public var os: String
    public var osVersion: String
    /// True when the driver reports video width or has_picture.
    public var reportsPicture: Bool
    public var screenHeight: Int
    public var screenWidth: Int
    /// True when the device has a durable secret store.
    public var secretStore: Bool
    /// Section kinds this build draws. Others fall back to a plain row.
    public var sectionKinds: [SectionKind]
    /// Tallest picture this device plays with a secure path. Absent means not known.
    public var secureMaxHeight: Int?
    /// True when the player can load a side subtitle file.
    public var sideSubtitles: Bool
    /// Bytes this device gives to kept commands and screens. 0 means none.
    public var storageBytes: Int
    public var version: String

    enum CodingKeys: String, CodingKey {
        case adaptive = "adaptive"
        case app = "app"
        case attemptKinds = "attempt_kinds"
        case `class` = "class"
        case codecs = "codecs"
        case containers = "containers"
        case form = "form"
        case input = "input"
        case keySystems = "key_systems"
        case languages = "languages"
        case maxHeight = "max_height"
        case mediaHeaders = "media_headers"
        case os = "os"
        case osVersion = "os_version"
        case reportsPicture = "reports_picture"
        case screenHeight = "screen_height"
        case screenWidth = "screen_width"
        case secretStore = "secret_store"
        case sectionKinds = "section_kinds"
        case secureMaxHeight = "secure_max_height"
        case sideSubtitles = "side_subtitles"
        case storageBytes = "storage_bytes"
        case version = "version"
    }

    public init(adaptive: Bool, app: String, attemptKinds: [AttemptKind], `class`: DeviceClass, codecs: [String], containers: [String], form: Form, input: [InputKind], keySystems: [KeySystem]? = nil, languages: [String], maxHeight: Int, mediaHeaders: [String], os: String, osVersion: String, reportsPicture: Bool, screenHeight: Int, screenWidth: Int, secretStore: Bool, sectionKinds: [SectionKind], secureMaxHeight: Int? = nil, sideSubtitles: Bool, storageBytes: Int, version: String) {
        self.adaptive = adaptive
        self.app = app
        self.attemptKinds = attemptKinds
        self.`class` = `class`
        self.codecs = codecs
        self.containers = containers
        self.form = form
        self.input = input
        self.keySystems = keySystems
        self.languages = languages
        self.maxHeight = maxHeight
        self.mediaHeaders = mediaHeaders
        self.os = os
        self.osVersion = osVersion
        self.reportsPicture = reportsPicture
        self.screenHeight = screenHeight
        self.screenWidth = screenWidth
        self.secretStore = secretStore
        self.sectionKinds = sectionKinds
        self.secureMaxHeight = secureMaxHeight
        self.sideSubtitles = sideSubtitles
        self.storageBytes = storageBytes
        self.version = version
    }
}

/// Approved artwork and lettering for a wide card. Image roles are backdrop and logo. Coordinates are physical, measured from the left and top in whole thousandths of a 16:9 picture. The rectangle includes the logo file's transparent margins.
public struct CardArt: Codable, Equatable, Sendable {
    public var high: Int
    public var images: [Image]?
    public var left: Int
    public var logo: String?
    /// Empty means the standard raster logo widths, 45, 92, 154, 185, 300 and 500.
    public var logoWidths: [Int]?
    /// Templates use one `{width}` placeholder for the numeric width.
    public var picture: String?
    /// Empty means the standard card backdrop widths, 500, 780 and 1280.
    public var pictureWidths: [Int]?
    public var top: Int
    /// When true, use the logo's alpha as a mask in the text colour.
    public var white: Bool?
    public var wide: Int

    enum CodingKeys: String, CodingKey {
        case high = "high"
        case images = "images"
        case left = "left"
        case logo = "logo"
        case logoWidths = "logo_widths"
        case picture = "picture"
        case pictureWidths = "picture_widths"
        case top = "top"
        case white = "white"
        case wide = "wide"
    }

    public init(high: Int, images: [Image]? = nil, left: Int, logo: String? = nil, logoWidths: [Int]? = nil, picture: String? = nil, pictureWidths: [Int]? = nil, top: Int, white: Bool? = nil, wide: Int) {
        self.high = high
        self.images = images
        self.left = left
        self.logo = logo
        self.logoWidths = logoWidths
        self.picture = picture
        self.pictureWidths = pictureWidths
        self.top = top
        self.white = white
        self.wide = wide
    }
}

/// One change a device reads.
public struct ChangeTitle: Codable, Equatable, Sendable {
    public var list: ListState
    public var rating: RatingState
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case list = "list"
        case rating = "rating"
        case title = "title"
    }

    public init(list: ListState, rating: RatingState, title: TitleKey) {
        self.list = list
        self.rating = rating
        self.title = title
    }
}

public struct ChangeProgress: Codable, Equatable, Sendable {
    public var state: ProgressState

    enum CodingKeys: String, CodingKey {
        case state = "state"
    }

    public init(state: ProgressState) {
        self.state = state
    }
}

/// Hidden as a whole, every episode of a series included.
public struct ChangeHidden: Codable, Equatable, Sendable {
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case title = "title"
    }

    public init(title: TitleKey) {
        self.title = title
    }
}

public struct ChangeHistoryCleared: Codable, Equatable, Sendable {
    public var changedAtMs: Int

    enum CodingKeys: String, CodingKey {
        case changedAtMs = "changed_at_ms"
    }

    public init(changedAtMs: Int) {
        self.changedAtMs = changedAtMs
    }
}

public struct ChangeSetting: Codable, Equatable, Sendable {
    public var key: SettingKey
    public var value: String

    enum CodingKeys: String, CodingKey {
        case key = "key"
        case value = "value"
    }

    public init(key: SettingKey, value: String) {
        self.key = key
        self.value = value
    }
}

/// Reminder set or cleared on a coming title.
public struct ChangeRemind: Codable, Equatable, Sendable {
    public var on: Bool
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case on = "on"
        case title = "title"
    }

    public init(on: Bool, title: TitleKey) {
        self.on = on
        self.title = title
    }
}

public enum Change: Codable, Equatable, Sendable {
    case title(ChangeTitle)
    case progress(ChangeProgress)
    case hidden(ChangeHidden)
    case historyCleared(ChangeHistoryCleared)
    case setting(ChangeSetting)
    case remind(ChangeRemind)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "change" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "title": self = .title(try ChangeTitle(from: decoder))
        case "progress": self = .progress(try ChangeProgress(from: decoder))
        case "hidden": self = .hidden(try ChangeHidden(from: decoder))
        case "history_cleared": self = .historyCleared(try ChangeHistoryCleared(from: decoder))
        case "setting": self = .setting(try ChangeSetting(from: decoder))
        case "remind": self = .remind(try ChangeRemind(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .title(let value):
            try tagged.encode("title", forKey: .tag)
            try value.encode(to: encoder)
        case .progress(let value):
            try tagged.encode("progress", forKey: .tag)
            try value.encode(to: encoder)
        case .hidden(let value):
            try tagged.encode("hidden", forKey: .tag)
            try value.encode(to: encoder)
        case .historyCleared(let value):
            try tagged.encode("history_cleared", forKey: .tag)
            try value.encode(to: encoder)
        case .setting(let value):
            try tagged.encode("setting", forKey: .tag)
            try value.encode(to: encoder)
        case .remind(let value):
            try tagged.encode("remind", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// `GET /v1/changes`.
public struct Changes: Codable, Equatable, Sendable {
    public var changes: [Change]
    public var cursor: Cursor
    public var hasMore: Bool

    enum CodingKeys: String, CodingKey {
        case changes = "changes"
        case cursor = "cursor"
        case hasMore = "has_more"
    }

    public init(changes: [Change], cursor: Cursor, hasMore: Bool) {
        self.changes = changes
        self.cursor = cursor
        self.hasMore = hasMore
    }
}

/// One value per client class.
public struct ClassValue: Codable, Equatable, Sendable {
    public var `class`: DeviceClass
    public var value: Int

    enum CodingKeys: String, CodingKey {
        case `class` = "class"
        case value = "value"
    }

    public init(`class`: DeviceClass, value: Int) {
        self.`class` = `class`
        self.value = value
    }
}

/// Lowest app version a class may run.
public struct ClientFloor: Codable, Equatable, Sendable {
    public var `class`: DeviceClass
    public var version: String

    enum CodingKeys: String, CodingKey {
        case `class` = "class"
        case version = "version"
    }

    public init(`class`: DeviceClass, version: String) {
        self.`class` = `class`
        self.version = version
    }
}

public struct CodeSend: Codable, Equatable, Sendable {
    public var email: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
    }

    public init(email: String) {
        self.email = email
    }
}

/// A code was sent, or would have been. The answer never says whether the account exists.
public struct CodeSent: Codable, Equatable, Sendable {
    public var expiresIn: Int

    enum CodingKeys: String, CodingKey {
        case expiresIn = "expires_in"
    }

    public init(expiresIn: Int) {
        self.expiresIn = expiresIn
    }
}

public struct CodeSignIn: Codable, Equatable, Sendable {
    public var code: String
    public var email: String

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case email = "email"
    }

    public init(code: String, email: String) {
        self.code = code
        self.email = email
    }
}

/// One change to a profile's facts.
/// Add to or remove from the saved list. Leaves the rating alone.
public struct CommandList: Codable, Equatable, Sendable {
    public var inList: Bool
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case inList = "in_list"
        case title = "title"
    }

    public init(inList: Bool, title: TitleKey) {
        self.inList = inList
        self.title = title
    }
}

/// Set or clear a rating. Leaves the list entry alone.
public struct CommandRate: Codable, Equatable, Sendable {
    public var rating: Rating?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case rating = "rating"
        case title = "title"
    }

    public init(rating: Rating? = nil, title: TitleKey) {
        self.rating = rating
        self.title = title
    }
}

/// Hide a title from history. For a series this covers every episode.
public struct CommandHide: Codable, Equatable, Sendable {
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case title = "title"
    }

    public init(title: TitleKey) {
        self.title = title
    }
}

/// Clear all history of this profile, as one operation.
public struct CommandClearHistory: Codable, Equatable, Sendable {

    public init() {
    }
}

/// Save a position, in whole seconds.
public struct CommandPosition: Codable, Equatable, Sendable {
    public var baseVersion: Int?
    public var durationS: Int
    public var episode: EpisodeRef?
    public var intent: PositionIntent?
    public var positionS: Int
    public var title: TitleKey
    public var watchSessionId: String?

    enum CodingKeys: String, CodingKey {
        case baseVersion = "base_version"
        case durationS = "duration_s"
        case episode = "episode"
        case intent = "intent"
        case positionS = "position_s"
        case title = "title"
        case watchSessionId = "watch_session_id"
    }

    public init(baseVersion: Int? = nil, durationS: Int, episode: EpisodeRef? = nil, intent: PositionIntent? = nil, positionS: Int, title: TitleKey, watchSessionId: String? = nil) {
        self.baseVersion = baseVersion
        self.durationS = durationS
        self.episode = episode
        self.intent = intent
        self.positionS = positionS
        self.title = title
        self.watchSessionId = watchSessionId
    }
}

/// Change one profile setting. Booleans as true or false, style as JSON text.
public struct CommandSetting: Codable, Equatable, Sendable {
    public var key: SettingKey
    public var value: String

    enum CodingKeys: String, CodingKey {
        case key = "key"
        case value = "value"
    }

    public init(key: SettingKey, value: String) {
        self.key = key
        self.value = value
    }
}

/// A viewer signal. Discarded by the server when consent is off.
public struct CommandFeedback: Codable, Equatable, Sendable {
    public var event: FeedbackEvent
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case event = "event"
        case title = "title"
    }

    public init(event: FeedbackEvent, title: TitleKey) {
        self.event = event
        self.title = title
    }
}

/// A trailer failed to play for this title.
public struct CommandTrailerRefused: Codable, Equatable, Sendable {
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case title = "title"
    }

    public init(title: TitleKey) {
        self.title = title
    }
}

/// Set or clear a reminder on a coming title.
public struct CommandRemind: Codable, Equatable, Sendable {
    public var on: Bool
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case on = "on"
        case title = "title"
    }

    public init(on: Bool, title: TitleKey) {
        self.on = on
        self.title = title
    }
}

public enum Command: Codable, Equatable, Sendable {
    case list(CommandList)
    case rate(CommandRate)
    case hide(CommandHide)
    case clearHistory(CommandClearHistory)
    case position(CommandPosition)
    case setting(CommandSetting)
    case feedback(CommandFeedback)
    case trailerRefused(CommandTrailerRefused)
    case remind(CommandRemind)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "command" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "list": self = .list(try CommandList(from: decoder))
        case "rate": self = .rate(try CommandRate(from: decoder))
        case "hide": self = .hide(try CommandHide(from: decoder))
        case "clear_history": self = .clearHistory(try CommandClearHistory(from: decoder))
        case "position": self = .position(try CommandPosition(from: decoder))
        case "setting": self = .setting(try CommandSetting(from: decoder))
        case "feedback": self = .feedback(try CommandFeedback(from: decoder))
        case "trailer_refused": self = .trailerRefused(try CommandTrailerRefused(from: decoder))
        case "remind": self = .remind(try CommandRemind(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .list(let value):
            try tagged.encode("list", forKey: .tag)
            try value.encode(to: encoder)
        case .rate(let value):
            try tagged.encode("rate", forKey: .tag)
            try value.encode(to: encoder)
        case .hide(let value):
            try tagged.encode("hide", forKey: .tag)
            try value.encode(to: encoder)
        case .clearHistory(let value):
            try tagged.encode("clear_history", forKey: .tag)
            try value.encode(to: encoder)
        case .position(let value):
            try tagged.encode("position", forKey: .tag)
            try value.encode(to: encoder)
        case .setting(let value):
            try tagged.encode("setting", forKey: .tag)
            try value.encode(to: encoder)
        case .feedback(let value):
            try tagged.encode("feedback", forKey: .tag)
            try value.encode(to: encoder)
        case .trailerRefused(let value):
            try tagged.encode("trailer_refused", forKey: .tag)
            try value.encode(to: encoder)
        case .remind(let value):
            try tagged.encode("remind", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// Answer for a batch, one entry per op.
public struct CommandAnswer: Codable, Equatable, Sendable {
    public var answers: [OpAnswer]

    enum CodingKeys: String, CodingKey {
        case answers = "answers"
    }

    public init(answers: [OpAnswer]) {
        self.answers = answers
    }
}

/// `POST /v1/commands`. Idempotent by op id.
public struct CommandBatch: Codable, Equatable, Sendable {
    public var ops: [CommandOp]

    enum CodingKeys: String, CodingKey {
        case ops = "ops"
    }

    public init(ops: [CommandOp]) {
        self.ops = ops
    }
}

/// One queued op. A missing `age_ms` means age unknown, and the server orders by arrival.
public struct CommandOp: Codable, Equatable, Sendable {
    public var ageMs: Int?
    public var opId: String
    public var body: CommandOpBody

    private enum CodingKeys: String, CodingKey {
        case ageMs = "age_ms"
        case opId = "op_id"
    }

    public init(ageMs: Int? = nil, opId: String, body: CommandOpBody) {
        self.ageMs = ageMs
        self.opId = opId
        self.body = body
    }

    public init(from decoder: Decoder) throws {
        let keyed = try decoder.container(keyedBy: CodingKeys.self)
        self.ageMs = try keyed.decodeIfPresent(Int.self, forKey: .ageMs)
        self.opId = try keyed.decode(String.self, forKey: .opId)
        self.body = try CommandOpBody(from: decoder)
    }

    public func encode(to encoder: Encoder) throws {
        var keyed = encoder.container(keyedBy: CodingKeys.self)
        try keyed.encodeIfPresent(ageMs, forKey: .ageMs)
        try keyed.encode(opId, forKey: .opId)
        try body.encode(to: encoder)
    }
}

/// Add to or remove from the saved list. Leaves the rating alone.
public struct CommandOpList: Codable, Equatable, Sendable {
    public var inList: Bool
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case inList = "in_list"
        case title = "title"
    }

    public init(inList: Bool, title: TitleKey) {
        self.inList = inList
        self.title = title
    }
}

/// Set or clear a rating. Leaves the list entry alone.
public struct CommandOpRate: Codable, Equatable, Sendable {
    public var rating: Rating?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case rating = "rating"
        case title = "title"
    }

    public init(rating: Rating? = nil, title: TitleKey) {
        self.rating = rating
        self.title = title
    }
}

/// Hide a title from history. For a series this covers every episode.
public struct CommandOpHide: Codable, Equatable, Sendable {
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case title = "title"
    }

    public init(title: TitleKey) {
        self.title = title
    }
}

/// Clear all history of this profile, as one operation.
public struct CommandOpClearHistory: Codable, Equatable, Sendable {

    public init() {
    }
}

/// Save a position, in whole seconds.
public struct CommandOpPosition: Codable, Equatable, Sendable {
    public var baseVersion: Int?
    public var durationS: Int
    public var episode: EpisodeRef?
    public var intent: PositionIntent?
    public var positionS: Int
    public var title: TitleKey
    public var watchSessionId: String?

    enum CodingKeys: String, CodingKey {
        case baseVersion = "base_version"
        case durationS = "duration_s"
        case episode = "episode"
        case intent = "intent"
        case positionS = "position_s"
        case title = "title"
        case watchSessionId = "watch_session_id"
    }

    public init(baseVersion: Int? = nil, durationS: Int, episode: EpisodeRef? = nil, intent: PositionIntent? = nil, positionS: Int, title: TitleKey, watchSessionId: String? = nil) {
        self.baseVersion = baseVersion
        self.durationS = durationS
        self.episode = episode
        self.intent = intent
        self.positionS = positionS
        self.title = title
        self.watchSessionId = watchSessionId
    }
}

/// Change one profile setting. Booleans as true or false, style as JSON text.
public struct CommandOpSetting: Codable, Equatable, Sendable {
    public var key: SettingKey
    public var value: String

    enum CodingKeys: String, CodingKey {
        case key = "key"
        case value = "value"
    }

    public init(key: SettingKey, value: String) {
        self.key = key
        self.value = value
    }
}

/// A viewer signal. Discarded by the server when consent is off.
public struct CommandOpFeedback: Codable, Equatable, Sendable {
    public var event: FeedbackEvent
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case event = "event"
        case title = "title"
    }

    public init(event: FeedbackEvent, title: TitleKey) {
        self.event = event
        self.title = title
    }
}

/// A trailer failed to play for this title.
public struct CommandOpTrailerRefused: Codable, Equatable, Sendable {
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case title = "title"
    }

    public init(title: TitleKey) {
        self.title = title
    }
}

/// Set or clear a reminder on a coming title.
public struct CommandOpRemind: Codable, Equatable, Sendable {
    public var on: Bool
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case on = "on"
        case title = "title"
    }

    public init(on: Bool, title: TitleKey) {
        self.on = on
        self.title = title
    }
}

public enum CommandOpBody: Codable, Equatable, Sendable {
    case list(CommandOpList)
    case rate(CommandOpRate)
    case hide(CommandOpHide)
    case clearHistory(CommandOpClearHistory)
    case position(CommandOpPosition)
    case setting(CommandOpSetting)
    case feedback(CommandOpFeedback)
    case trailerRefused(CommandOpTrailerRefused)
    case remind(CommandOpRemind)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "command" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "list": self = .list(try CommandOpList(from: decoder))
        case "rate": self = .rate(try CommandOpRate(from: decoder))
        case "hide": self = .hide(try CommandOpHide(from: decoder))
        case "clear_history": self = .clearHistory(try CommandOpClearHistory(from: decoder))
        case "position": self = .position(try CommandOpPosition(from: decoder))
        case "setting": self = .setting(try CommandOpSetting(from: decoder))
        case "feedback": self = .feedback(try CommandOpFeedback(from: decoder))
        case "trailer_refused": self = .trailerRefused(try CommandOpTrailerRefused(from: decoder))
        case "remind": self = .remind(try CommandOpRemind(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .list(let value):
            try tagged.encode("list", forKey: .tag)
            try value.encode(to: encoder)
        case .rate(let value):
            try tagged.encode("rate", forKey: .tag)
            try value.encode(to: encoder)
        case .hide(let value):
            try tagged.encode("hide", forKey: .tag)
            try value.encode(to: encoder)
        case .clearHistory(let value):
            try tagged.encode("clear_history", forKey: .tag)
            try value.encode(to: encoder)
        case .position(let value):
            try tagged.encode("position", forKey: .tag)
            try value.encode(to: encoder)
        case .setting(let value):
            try tagged.encode("setting", forKey: .tag)
            try value.encode(to: encoder)
        case .feedback(let value):
            try tagged.encode("feedback", forKey: .tag)
            try value.encode(to: encoder)
        case .trailerRefused(let value):
            try tagged.encode("trailer_refused", forKey: .tag)
            try value.encode(to: encoder)
        case .remind(let value):
            try tagged.encode("remind", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// Step up. Send a password or an emailed code.
public struct Confirm: Codable, Equatable, Sendable {
    public var code: String?
    public var password: String?

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case password = "password"
    }

    public init(code: String? = nil, password: String? = nil) {
        self.code = code
        self.password = password
    }
}

/// A step up holds for this many seconds and a refresh never renews it.
public struct Confirmed: Codable, Equatable, Sendable {
    public var validS: Int

    enum CodingKeys: String, CodingKey {
        case validS = "valid_s"
    }

    public init(validS: Int) {
        self.validS = validS
    }
}

/// Consent for personal rows.
public struct Consent: Codable, Equatable, Sendable {
    public var personal: Bool

    enum CodingKeys: String, CodingKey {
        case personal = "personal"
    }

    public init(personal: Bool) {
        self.personal = personal
    }
}

/// Given to `core_open`, once. The seed is the only random input the core ever gets.
public struct CoreConfig: Codable, Equatable, Sendable {
    public var app: String
    /// What this device can do. The core sends its hash after sign in.
    public var card: CapabilityCard?
    public var `class`: DeviceClass
    public var contract: WireDate
    public var form: Form
    /// Asks for the offline layer. Absent, the core runs alone. The core itself never reads it; the bridge's machine does.
    public var layer: LayerConfig?
    public var mode: CoreMode
    public var os: String
    /// Hex digits, at least 32.
    public var seed: String
    public var type: CoreConfigTag
    public var version: String

    enum CodingKeys: String, CodingKey {
        case app = "app"
        case card = "card"
        case `class` = "class"
        case contract = "contract"
        case form = "form"
        case layer = "layer"
        case mode = "mode"
        case os = "os"
        case seed = "seed"
        case type = "type"
        case version = "version"
    }

    public init(app: String, card: CapabilityCard? = nil, `class`: DeviceClass, contract: WireDate, form: Form, layer: LayerConfig? = nil, mode: CoreMode, os: String, seed: String, type: CoreConfigTag, version: String) {
        self.app = app
        self.card = card
        self.`class` = `class`
        self.contract = contract
        self.form = form
        self.layer = layer
        self.mode = mode
        self.os = os
        self.seed = seed
        self.type = type
        self.version = version
    }
}

/// Type tag of `CoreConfig`.
public enum CoreConfigTag: String, Codable, Sendable { case value = "core_config" }

/// One step of input. Every input carries wall time and monotonic time.
public struct CoreIn: Codable, Equatable, Sendable {
    public var contract: WireDate
    public var events: [Event]
    /// Monotonic time, ms. Restarts at boot.
    public var monoMs: Int
    /// Wall time, ms since 1970.
    public var nowMs: Int
    public var type: CoreInTag

    enum CodingKeys: String, CodingKey {
        case contract = "contract"
        case events = "events"
        case monoMs = "mono_ms"
        case nowMs = "now_ms"
        case type = "type"
    }

    public init(contract: WireDate, events: [Event], monoMs: Int, nowMs: Int, type: CoreInTag) {
        self.contract = contract
        self.events = events
        self.monoMs = monoMs
        self.nowMs = nowMs
        self.type = type
    }
}

/// Type tag of `CoreIn`.
public enum CoreInTag: String, Codable, Sendable { case value = "core_in" }

/// Where the core runs for this device.
public struct CoreMode: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let local = CoreMode(rawValue: "local")
    public static let hosted = CoreMode(rawValue: "hosted")
}

/// One step of output.
public struct CoreOut: Codable, Equatable, Sendable {
    public var contract: WireDate
    public var effects: [Effect]
    /// Monotonic time at which the host steps the core again. Absent means no wake.
    public var nextWakeMs: Int?
    public var type: CoreOutTag
    /// Ids of in events of a type this core does not know.
    public var unsupported: [String]?
    public var view: View?

    enum CodingKeys: String, CodingKey {
        case contract = "contract"
        case effects = "effects"
        case nextWakeMs = "next_wake_ms"
        case type = "type"
        case unsupported = "unsupported"
        case view = "view"
    }

    public init(contract: WireDate, effects: [Effect], nextWakeMs: Int? = nil, type: CoreOutTag, unsupported: [String]? = nil, view: View? = nil) {
        self.contract = contract
        self.effects = effects
        self.nextWakeMs = nextWakeMs
        self.type = type
        self.unsupported = unsupported
        self.view = view
    }
}

/// Type tag of `CoreOut`.
public enum CoreOutTag: String, Codable, Sendable { case value = "core_out" }

/// One cue.
public struct Cue: Codable, Equatable, Sendable {
    public var endMs: Int
    public var startMs: Int
    public var text: String

    enum CodingKeys: String, CodingKey {
        case endMs = "end_ms"
        case startMs = "start_ms"
        case text = "text"
    }

    public init(endMs: Int, startMs: Int, text: String) {
        self.endMs = endMs
        self.startMs = startMs
        self.text = text
    }
}

/// An opaque position in a list. Clients hand it back and never read it.
public typealias Cursor = String

/// True when the server wants the whole card.
public struct DeviceCardAnswer: Codable, Equatable, Sendable {
    public var sendCard: Bool

    enum CodingKeys: String, CodingKey {
        case sendCard = "send_card"
    }

    public init(sendCard: Bool) {
        self.sendCard = sendCard
    }
}

/// Sent at each start. The card travels only when the server asks or the app or OS changed.
public struct DeviceCardRequest: Codable, Equatable, Sendable {
    public var card: CapabilityCard?
    public var cardHash: String
    public var deviceKey: String

    enum CodingKeys: String, CodingKey {
        case card = "card"
        case cardHash = "card_hash"
        case deviceKey = "device_key"
    }

    public init(card: CapabilityCard? = nil, cardHash: String, deviceKey: String) {
        self.card = card
        self.cardHash = cardHash
        self.deviceKey = deviceKey
    }
}

/// Client class. Minimum versions, start deadlines and reachability are kept per class.
public struct DeviceClass: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let web = DeviceClass(rawValue: "web")
    public static let phone = DeviceClass(rawValue: "phone")
    public static let tablet = DeviceClass(rawValue: "tablet")
    public static let desktop = DeviceClass(rawValue: "desktop")
    public static let tv = DeviceClass(rawValue: "tv")
    public static let box = DeviceClass(rawValue: "box")
    public static let car = DeviceClass(rawValue: "car")
}

/// Device sign in. The screen shows `user_code` even when it shows a QR code.
public struct DeviceCode: Codable, Equatable, Sendable {
    public var deviceCode: String
    public var expiresIn: Int
    public var interval: Int
    public var userCode: String
    public var verificationUri: String
    public var verificationUriComplete: String

    enum CodingKeys: String, CodingKey {
        case deviceCode = "device_code"
        case expiresIn = "expires_in"
        case interval = "interval"
        case userCode = "user_code"
        case verificationUri = "verification_uri"
        case verificationUriComplete = "verification_uri_complete"
    }

    public init(deviceCode: String, expiresIn: Int, interval: Int, userCode: String, verificationUri: String, verificationUriComplete: String) {
        self.deviceCode = deviceCode
        self.expiresIn = expiresIn
        self.interval = interval
        self.userCode = userCode
        self.verificationUri = verificationUri
        self.verificationUriComplete = verificationUriComplete
    }
}

public struct DeviceCodeRequest: Codable, Equatable, Sendable {
    public var deviceName: String

    enum CodingKeys: String, CodingKey {
        case deviceName = "device_name"
    }

    public init(deviceName: String) {
        self.deviceName = deviceName
    }
}

public struct DeviceDecision: Codable, Equatable, Sendable {
    public var userCode: String

    enum CodingKeys: String, CodingKey {
        case userCode = "user_code"
    }

    public init(userCode: String) {
        self.userCode = userCode
    }
}

public struct DeviceList: Codable, Equatable, Sendable {
    public var devices: [DeviceSession]

    enum CodingKeys: String, CodingKey {
        case devices = "devices"
    }

    public init(devices: [DeviceSession]) {
        self.devices = devices
    }
}

/// Answers while a device waits for approval.
public struct DevicePoll: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let authorizationPending = DevicePoll(rawValue: "authorization_pending")
    public static let slowDown = DevicePoll(rawValue: "slow_down")
    public static let accessDenied = DevicePoll(rawValue: "access_denied")
    public static let expiredToken = DevicePoll(rawValue: "expired_token")
}

/// One signed in device.
public struct DeviceSession: Codable, Equatable, Sendable {
    public var `class`: DeviceClass
    public var current: Bool
    public var id: String
    public var lastSeenMs: Int
    public var name: String

    enum CodingKeys: String, CodingKey {
        case `class` = "class"
        case current = "current"
        case id = "id"
        case lastSeenMs = "last_seen_ms"
        case name = "name"
    }

    public init(`class`: DeviceClass, current: Bool, id: String, lastSeenMs: Int, name: String) {
        self.`class` = `class`
        self.current = current
        self.id = id
        self.lastSeenMs = lastSeenMs
        self.name = name
    }
}

/// Where a device sign in stands.
public struct DeviceSignInState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let idle = DeviceSignInState(rawValue: "idle")
    public static let waiting = DeviceSignInState(rawValue: "waiting")
    public static let denied = DeviceSignInState(rawValue: "denied")
    public static let expired = DeviceSignInState(rawValue: "expired")
    public static let off = DeviceSignInState(rawValue: "off")
}

/// Device sign in state for screens. A dead code is left out, so no screen can show one, and the device code has no field here.
public struct DeviceSignInView: Codable, Equatable, Sendable {
    /// Seconds this code lives, counted from when it reached this view.
    public var expiresIn: Int?
    public var state: DeviceSignInState
    /// The screen shows this even when it shows a QR code.
    public var userCode: String?
    public var verificationUri: String?
    /// The same address with the code in it, for a QR code.
    public var verificationUriComplete: String?

    enum CodingKeys: String, CodingKey {
        case expiresIn = "expires_in"
        case state = "state"
        case userCode = "user_code"
        case verificationUri = "verification_uri"
        case verificationUriComplete = "verification_uri_complete"
    }

    public init(expiresIn: Int? = nil, state: DeviceSignInState, userCode: String? = nil, verificationUri: String? = nil, verificationUriComplete: String? = nil) {
        self.expiresIn = expiresIn
        self.state = state
        self.userCode = userCode
        self.verificationUri = verificationUri
        self.verificationUriComplete = verificationUriComplete
    }
}

/// Either tokens or a word saying to wait or stop.
public struct DeviceTokenAnswer: Codable, Equatable, Sendable {
    public var poll: DevicePoll?
    public var signedIn: SignedIn?

    enum CodingKeys: String, CodingKey {
        case poll = "poll"
        case signedIn = "signed_in"
    }

    public init(poll: DevicePoll? = nil, signedIn: SignedIn? = nil) {
        self.poll = poll
        self.signedIn = signedIn
    }
}

public struct DeviceTokenRequest: Codable, Equatable, Sendable {
    public var deviceCode: String

    enum CodingKeys: String, CodingKey {
        case deviceCode = "device_code"
    }

    public init(deviceCode: String) {
        self.deviceCode = deviceCode
    }
}

/// Answer with no data.
public struct Done: Codable, Equatable, Sendable {
    public var done: Bool

    enum CodingKeys: String, CodingKey {
        case done = "done"
    }

    public init(done: Bool) {
        self.done = done
    }
}

/// Ask for a title or an episode to keep on this device. The answer is a `DownloadGrant`.
public struct DownloadAsk: Codable, Equatable, Sendable {
    public var episode: EpisodeRef?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case title = "title"
    }

    public init(episode: EpisodeRef? = nil, title: TitleKey) {
        self.episode = episode
        self.title = title
    }
}

/// What a page already shows of a title, kept with its download so the list can be drawn with no connection.
public struct DownloadCard: Codable, Equatable, Sendable {
    public var episodeName: String?
    /// A picture's address on the server.
    public var image: String?
    public var name: String
    public var runtimeMin: Int?

    enum CodingKeys: String, CodingKey {
        case episodeName = "episode_name"
        case image = "image"
        case name = "name"
        case runtimeMin = "runtime_min"
    }

    public init(episodeName: String? = nil, image: String? = nil, name: String, runtimeMin: Int? = nil) {
        self.episodeName = episodeName
        self.image = image
        self.name = name
        self.runtimeMin = runtimeMin
    }
}

/// Exact, profile-bound authorization for one direct media asset.
public struct DownloadGrant: Codable, Equatable, Sendable {
    public var episode: EpisodeRef?
    /// Wall time, ms since 1970, when this grant stops authorizing use.
    public var expiresAtMs: Int
    public var profileId: String
    /// SHA-256 digest as 64 lowercase hexadecimal characters.
    public var sha256: String
    public var title: TitleKey
    public var totalBytes: Int
    public var url: String

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case expiresAtMs = "expires_at_ms"
        case profileId = "profile_id"
        case sha256 = "sha256"
        case title = "title"
        case totalBytes = "total_bytes"
        case url = "url"
    }

    public init(episode: EpisodeRef? = nil, expiresAtMs: Int, profileId: String, sha256: String, title: TitleKey, totalBytes: Int, url: String) {
        self.episode = episode
        self.expiresAtMs = expiresAtMs
        self.profileId = profileId
        self.sha256 = sha256
        self.title = title
        self.totalBytes = totalBytes
        self.url = url
    }
}

/// Request an offline grant for one attempt in a profile-owned play session.
public struct DownloadGrantRequest: Codable, Equatable, Sendable {
    public var attemptId: String

    enum CodingKeys: String, CodingKey {
        case attemptId = "attempt_id"
    }

    public init(attemptId: String) {
        self.attemptId = attemptId
    }
}

/// `/v1/titles/{kind}/{id}/download`. For a series it holds for each episode.
public struct DownloadOffer: Codable, Equatable, Sendable {
    /// Absent when this title cannot be downloaded, so no button is drawn.
    public var totalBytes: Int?

    enum CodingKeys: String, CodingKey {
        case totalBytes = "total_bytes"
    }

    public init(totalBytes: Int? = nil) {
        self.totalBytes = totalBytes
    }
}

/// What a viewer asks of a download. An add asks again after it failed or ran out.
public struct DownloadOp: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let add = DownloadOp(rawValue: "add")
    public static let pause = DownloadOp(rawValue: "pause")
    public static let resume = DownloadOp(rawValue: "resume")
    public static let remove = DownloadOp(rawValue: "remove")
}

/// Where a download stands, as a screen draws it.
public struct DownloadState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let queued = DownloadState(rawValue: "queued")
    public static let running = DownloadState(rawValue: "running")
    public static let paused = DownloadState(rawValue: "paused")
    public static let waitingWifi = DownloadState(rawValue: "waiting_wifi")
    public static let waitingConnection = DownloadState(rawValue: "waiting_connection")
    public static let failed = DownloadState(rawValue: "failed")
    public static let done = DownloadState(rawValue: "done")
    public static let expired = DownloadState(rawValue: "expired")
    public static let noRoom = DownloadState(rawValue: "no_room")
}

/// One download of the profile in use.
public struct DownloadView: Codable, Equatable, Sendable {
    public var bytes: Int?
    public var card: DownloadCard
    public var episode: EpisodeRef?
    public var expiresAtMs: Int?
    /// Names its file at the host, and nothing else.
    public var key: String
    public var state: DownloadState
    public var title: TitleKey
    /// Absent until the server has said how large it is.
    public var totalBytes: Int?

    enum CodingKeys: String, CodingKey {
        case bytes = "bytes"
        case card = "card"
        case episode = "episode"
        case expiresAtMs = "expires_at_ms"
        case key = "key"
        case state = "state"
        case title = "title"
        case totalBytes = "total_bytes"
    }

    public init(bytes: Int? = nil, card: DownloadCard, episode: EpisodeRef? = nil, expiresAtMs: Int? = nil, key: String, state: DownloadState, title: TitleKey, totalBytes: Int? = nil) {
        self.bytes = bytes
        self.card = card
        self.episode = episode
        self.expiresAtMs = expiresAtMs
        self.key = key
        self.state = state
        self.title = title
        self.totalBytes = totalBytes
    }
}

/// The downloads of the profile in use, in the order they were asked for.
public struct DownloadsView: Codable, Equatable, Sendable {
    public var items: [DownloadView]?
    public var wifiOnly: Bool?

    enum CodingKeys: String, CodingKey {
        case items = "items"
        case wifiOnly = "wifi_only"
    }

    public init(items: [DownloadView]? = nil, wifiOnly: Bool? = nil) {
        self.items = items
        self.wifiOnly = wifiOnly
    }
}

/// A command to the player. Attempts carry their headers here.
public struct DriverCommandOpen: Codable, Equatable, Sendable {
    public var generation: Int
    public var headers: [String: String]
    /// Absent for a stream that needs no key, which is every stream today.
    public var key: KeyDelivery?
    public var maxBitrate: Int?
    public var maxHeight: Int?
    public var startAtMs: Int
    public var url: String

    enum CodingKeys: String, CodingKey {
        case generation = "generation"
        case headers = "headers"
        case key = "key"
        case maxBitrate = "max_bitrate"
        case maxHeight = "max_height"
        case startAtMs = "start_at_ms"
        case url = "url"
    }

    public init(generation: Int, headers: [String: String], key: KeyDelivery? = nil, maxBitrate: Int? = nil, maxHeight: Int? = nil, startAtMs: Int, url: String) {
        self.generation = generation
        self.headers = headers
        self.key = key
        self.maxBitrate = maxBitrate
        self.maxHeight = maxHeight
        self.startAtMs = startAtMs
        self.url = url
    }
}

public struct DriverCommandPlay: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct DriverCommandPause: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct DriverCommandSeek: Codable, Equatable, Sendable {
    public var toMs: Int

    enum CodingKeys: String, CodingKey {
        case toMs = "to_ms"
    }

    public init(toMs: Int) {
        self.toMs = toMs
    }
}

public struct DriverCommandRate: Codable, Equatable, Sendable {
    public var percent: Int

    enum CodingKeys: String, CodingKey {
        case percent = "percent"
    }

    public init(percent: Int) {
        self.percent = percent
    }
}

public struct DriverCommandVolume: Codable, Equatable, Sendable {
    public var percent: Int

    enum CodingKeys: String, CodingKey {
        case percent = "percent"
    }

    public init(percent: Int) {
        self.percent = percent
    }
}

public struct DriverCommandSelectAudio: Codable, Equatable, Sendable {
    public var track: String

    enum CodingKeys: String, CodingKey {
        case track = "track"
    }

    public init(track: String) {
        self.track = track
    }
}

public struct DriverCommandSelectText: Codable, Equatable, Sendable {
    public var track: String?

    enum CodingKeys: String, CodingKey {
        case track = "track"
    }

    public init(track: String? = nil) {
        self.track = track
    }
}

public struct DriverCommandClose: Codable, Equatable, Sendable {

    public init() {
    }
}

public enum DriverCommand: Codable, Equatable, Sendable {
    case open(DriverCommandOpen)
    case play(DriverCommandPlay)
    case pause(DriverCommandPause)
    case seek(DriverCommandSeek)
    case rate(DriverCommandRate)
    case volume(DriverCommandVolume)
    case selectAudio(DriverCommandSelectAudio)
    case selectText(DriverCommandSelectText)
    case close(DriverCommandClose)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "op" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "open": self = .open(try DriverCommandOpen(from: decoder))
        case "play": self = .play(try DriverCommandPlay(from: decoder))
        case "pause": self = .pause(try DriverCommandPause(from: decoder))
        case "seek": self = .seek(try DriverCommandSeek(from: decoder))
        case "rate": self = .rate(try DriverCommandRate(from: decoder))
        case "volume": self = .volume(try DriverCommandVolume(from: decoder))
        case "select_audio": self = .selectAudio(try DriverCommandSelectAudio(from: decoder))
        case "select_text": self = .selectText(try DriverCommandSelectText(from: decoder))
        case "close": self = .close(try DriverCommandClose(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .open(let value):
            try tagged.encode("open", forKey: .tag)
            try value.encode(to: encoder)
        case .play(let value):
            try tagged.encode("play", forKey: .tag)
            try value.encode(to: encoder)
        case .pause(let value):
            try tagged.encode("pause", forKey: .tag)
            try value.encode(to: encoder)
        case .seek(let value):
            try tagged.encode("seek", forKey: .tag)
            try value.encode(to: encoder)
        case .rate(let value):
            try tagged.encode("rate", forKey: .tag)
            try value.encode(to: encoder)
        case .volume(let value):
            try tagged.encode("volume", forKey: .tag)
            try value.encode(to: encoder)
        case .selectAudio(let value):
            try tagged.encode("select_audio", forKey: .tag)
            try value.encode(to: encoder)
        case .selectText(let value):
            try tagged.encode("select_text", forKey: .tag)
            try value.encode(to: encoder)
        case .close(let value):
            try tagged.encode("close", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// What the driver reports. No driver decides failover or no picture by itself.
public struct DriverEventFirstFrame: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct DriverEventPosition: Codable, Equatable, Sendable {
    /// 0 or absent when not known.
    public var durationMs: Int?
    /// Absent means unknown, and the no picture rule stays off.
    public var hasPicture: Bool?
    public var timeMs: Int
    public var videoWidth: Int?

    enum CodingKeys: String, CodingKey {
        case durationMs = "duration_ms"
        case hasPicture = "has_picture"
        case timeMs = "time_ms"
        case videoWidth = "video_width"
    }

    public init(durationMs: Int? = nil, hasPicture: Bool? = nil, timeMs: Int, videoWidth: Int? = nil) {
        self.durationMs = durationMs
        self.hasPicture = hasPicture
        self.timeMs = timeMs
        self.videoWidth = videoWidth
    }
}

public struct DriverEventStalled: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct DriverEventEnded: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct DriverEventTracks: Codable, Equatable, Sendable {
    public var audio: [Track]
    public var text: [Track]

    enum CodingKeys: String, CodingKey {
        case audio = "audio"
        case text = "text"
    }

    public init(audio: [Track], text: [Track]) {
        self.audio = audio
        self.text = text
    }
}

public struct DriverEventError: Codable, Equatable, Sendable {
    public var `class`: ErrorClass

    enum CodingKeys: String, CodingKey {
        case `class` = "class"
    }

    public init(`class`: ErrorClass) {
        self.`class` = `class`
    }
}

public enum DriverEvent: Codable, Equatable, Sendable {
    case firstFrame(DriverEventFirstFrame)
    case position(DriverEventPosition)
    case stalled(DriverEventStalled)
    case ended(DriverEventEnded)
    case tracks(DriverEventTracks)
    case error(DriverEventError)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "kind" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "first_frame": self = .firstFrame(try DriverEventFirstFrame(from: decoder))
        case "position": self = .position(try DriverEventPosition(from: decoder))
        case "stalled": self = .stalled(try DriverEventStalled(from: decoder))
        case "ended": self = .ended(try DriverEventEnded(from: decoder))
        case "tracks": self = .tracks(try DriverEventTracks(from: decoder))
        case "error": self = .error(try DriverEventError(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .firstFrame(let value):
            try tagged.encode("first_frame", forKey: .tag)
            try value.encode(to: encoder)
        case .position(let value):
            try tagged.encode("position", forKey: .tag)
            try value.encode(to: encoder)
        case .stalled(let value):
            try tagged.encode("stalled", forKey: .tag)
            try value.encode(to: encoder)
        case .ended(let value):
            try tagged.encode("ended", forKey: .tag)
            try value.encode(to: encoder)
        case .tracks(let value):
            try tagged.encode("tracks", forKey: .tag)
            try value.encode(to: encoder)
        case .error(let value):
            try tagged.encode("error", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// One effect. The result comes back as an event with this id.
public struct Effect: Codable, Equatable, Sendable {
    public var id: String
    public var body: EffectBody

    private enum CodingKeys: String, CodingKey {
        case id = "id"
    }

    public init(id: String, body: EffectBody) {
        self.id = id
        self.body = body
    }

    public init(from decoder: Decoder) throws {
        let keyed = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try keyed.decode(String.self, forKey: .id)
        self.body = try EffectBody(from: decoder)
    }

    public func encode(to encoder: Encoder) throws {
        var keyed = encoder.container(keyedBy: CodingKeys.self)
        try keyed.encode(id, forKey: .id)
        try body.encode(to: encoder)
    }
}

/// A path, never an address. The host holds the base address.
public struct EffectHttp: Codable, Equatable, Sendable {
    public var body: String?
    public var `class`: HttpClass
    public var deadlineMs: Int
    public var headers: [String: String]?
    public var method: HttpMethod
    public var path: String
    /// Opaque scope of an account and profile, for kept copies.
    public var scope: String?
    public var to: BodyTarget

    enum CodingKeys: String, CodingKey {
        case body = "body"
        case `class` = "class"
        case deadlineMs = "deadline_ms"
        case headers = "headers"
        case method = "method"
        case path = "path"
        case scope = "scope"
        case to = "to"
    }

    public init(body: String? = nil, `class`: HttpClass, deadlineMs: Int, headers: [String: String]? = nil, method: HttpMethod, path: String, scope: String? = nil, to: BodyTarget) {
        self.body = body
        self.`class` = `class`
        self.deadlineMs = deadlineMs
        self.headers = headers
        self.method = method
        self.path = path
        self.scope = scope
        self.to = to
    }
}

public struct EffectStore: Codable, Equatable, Sendable {
    public var key: String?
    public var op: StoreOp
    public var value: String?

    enum CodingKeys: String, CodingKey {
        case key = "key"
        case op = "op"
        case value = "value"
    }

    public init(key: String? = nil, op: StoreOp, value: String? = nil) {
        self.key = key
        self.op = op
        self.value = value
    }
}

public struct EffectSecret: Codable, Equatable, Sendable {
    public var name: String
    public var op: SecretOp
    public var value: String?

    enum CodingKeys: String, CodingKey {
        case name = "name"
        case op = "op"
        case value = "value"
    }

    public init(name: String, op: SecretOp, value: String? = nil) {
        self.name = name
        self.op = op
        self.value = value
    }
}

public struct EffectTimer: Codable, Equatable, Sendable {
    public var afterMs: Int?
    public var op: TimerOp

    enum CodingKeys: String, CodingKey {
        case afterMs = "after_ms"
        case op = "op"
    }

    public init(afterMs: Int? = nil, op: TimerOp) {
        self.afterMs = afterMs
        self.op = op
    }
}

public struct EffectPlayer: Codable, Equatable, Sendable {
    public var command: DriverCommand

    enum CodingKeys: String, CodingKey {
        case command = "command"
    }

    public init(command: DriverCommand) {
        self.command = command
    }
}

/// A one time notice or a kept page. Lasting state travels in `view`.
public struct EffectView: Codable, Equatable, Sendable {
    public var body: ScreenBody?
    public var notice: Notice?

    enum CodingKeys: String, CodingKey {
        case body = "body"
        case notice = "notice"
    }

    public init(body: ScreenBody? = nil, notice: Notice? = nil) {
        self.body = body
        self.notice = notice
    }
}

public struct EffectOpen: Codable, Equatable, Sendable {
    public var target: RouteTarget

    enum CodingKeys: String, CodingKey {
        case target = "target"
    }

    public init(target: RouteTarget) {
        self.target = target
    }
}

public struct EffectLog: Codable, Equatable, Sendable {
    public var code: String
    public var detail: String?
    public var level: LogLevel

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case detail = "detail"
        case level = "level"
    }

    public init(code: String, detail: String? = nil, level: LogLevel) {
        self.code = code
        self.detail = detail
        self.level = level
    }
}

/// Move a file to this device. The host checks the size and the digest before it says done, and keeps the file until it is told to remove it.
public struct EffectTransfer: Codable, Equatable, Sendable {
    /// With a start.
    public var file: TransferFile?
    public var key: String
    public var op: TransferOp

    enum CodingKeys: String, CodingKey {
        case file = "file"
        case key = "key"
        case op = "op"
    }

    public init(file: TransferFile? = nil, key: String, op: TransferOp) {
        self.file = file
        self.key = key
        self.op = op
    }
}

public enum EffectBody: Codable, Equatable, Sendable {
    case http(EffectHttp)
    case store(EffectStore)
    case secret(EffectSecret)
    case timer(EffectTimer)
    case player(EffectPlayer)
    case view(EffectView)
    case open(EffectOpen)
    case log(EffectLog)
    case transfer(EffectTransfer)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "kind" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "http": self = .http(try EffectHttp(from: decoder))
        case "store": self = .store(try EffectStore(from: decoder))
        case "secret": self = .secret(try EffectSecret(from: decoder))
        case "timer": self = .timer(try EffectTimer(from: decoder))
        case "player": self = .player(try EffectPlayer(from: decoder))
        case "view": self = .view(try EffectView(from: decoder))
        case "open": self = .open(try EffectOpen(from: decoder))
        case "log": self = .log(try EffectLog(from: decoder))
        case "transfer": self = .transfer(try EffectTransfer(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .http(let value):
            try tagged.encode("http", forKey: .tag)
            try value.encode(to: encoder)
        case .store(let value):
            try tagged.encode("store", forKey: .tag)
            try value.encode(to: encoder)
        case .secret(let value):
            try tagged.encode("secret", forKey: .tag)
            try value.encode(to: encoder)
        case .timer(let value):
            try tagged.encode("timer", forKey: .tag)
            try value.encode(to: encoder)
        case .player(let value):
            try tagged.encode("player", forKey: .tag)
            try value.encode(to: encoder)
        case .view(let value):
            try tagged.encode("view", forKey: .tag)
            try value.encode(to: encoder)
        case .open(let value):
            try tagged.encode("open", forKey: .tag)
            try value.encode(to: encoder)
        case .log(let value):
            try tagged.encode("log", forKey: .tag)
            try value.encode(to: encoder)
        case .transfer(let value):
            try tagged.encode("transfer", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

public struct EmailChange: Codable, Equatable, Sendable {
    public var email: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
    }

    public init(email: String) {
        self.email = email
    }
}

/// Why a session ended.
public struct EndReason: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let signedOut = EndReason(rawValue: "signed_out")
    public static let everywhere = EndReason(rawValue: "everywhere")
    public static let refused = EndReason(rawValue: "refused")
    public static let elsewhere = EndReason(rawValue: "elsewhere")
}

/// One episode.
public struct Episode: Codable, Equatable, Sendable {
    public var images: [Image]?
    public var name: String
    public var number: Int
    public var overview: String?
    /// Whole percent watched.
    public var percent: Int?
    public var runtimeMin: Int?

    enum CodingKeys: String, CodingKey {
        case images = "images"
        case name = "name"
        case number = "number"
        case overview = "overview"
        case percent = "percent"
        case runtimeMin = "runtime_min"
    }

    public init(images: [Image]? = nil, name: String, number: Int, overview: String? = nil, percent: Int? = nil, runtimeMin: Int? = nil) {
        self.images = images
        self.name = name
        self.number = number
        self.overview = overview
        self.percent = percent
        self.runtimeMin = runtimeMin
    }
}

/// One episode of a series. A film has none.
public struct EpisodeRef: Codable, Equatable, Sendable {
    public var episode: Int
    public var season: Int

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case season = "season"
    }

    public init(episode: Int, season: Int) {
        self.episode = episode
        self.season = season
    }
}

/// Body of every error answer.
public struct ErrorBody: Codable, Equatable, Sendable {
    /// The build that answered.
    public var build: String
    public var code: ErrorCode
    /// Label key for this error.
    public var label: String
    public var notice: Notice?
    public var retryAfterS: Int?

    enum CodingKeys: String, CodingKey {
        case build = "build"
        case code = "code"
        case label = "label"
        case notice = "notice"
        case retryAfterS = "retry_after_s"
    }

    public init(build: String, code: ErrorCode, label: String, notice: Notice? = nil, retryAfterS: Int? = nil) {
        self.build = build
        self.code = code
        self.label = label
        self.notice = notice
        self.retryAfterS = retryAfterS
    }
}

/// Failure classes a driver reports. The core picks the next attempt from these.
public struct ErrorClass: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let network = ErrorClass(rawValue: "network")
    public static let manifest = ErrorClass(rawValue: "manifest")
    public static let segment = ErrorClass(rawValue: "segment")
    public static let decode = ErrorClass(rawValue: "decode")
    public static let key = ErrorClass(rawValue: "key")
    public static let format = ErrorClass(rawValue: "format")
    public static let refused = ErrorClass(rawValue: "refused")
}

/// Stable error code. A code this build does not know reads as `Unknown`.
public struct ErrorCode: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let badRequest = ErrorCode(rawValue: "bad_request")
    public static let unauthorized = ErrorCode(rawValue: "unauthorized")
    public static let sessionEnded = ErrorCode(rawValue: "session_ended")
    public static let profileRequired = ErrorCode(rawValue: "profile_required")
    public static let pinRequired = ErrorCode(rawValue: "pin_required")
    public static let stepUpRequired = ErrorCode(rawValue: "step_up_required")
    public static let refused = ErrorCode(rawValue: "refused")
    public static let notFound = ErrorCode(rawValue: "not_found")
    public static let noLongerAvailable = ErrorCode(rawValue: "no_longer_available")
    public static let conflict = ErrorCode(rawValue: "conflict")
    public static let rateLimited = ErrorCode(rawValue: "rate_limited")
    public static let overloaded = ErrorCode(rawValue: "overloaded")
    public static let deadlineExceeded = ErrorCode(rawValue: "deadline_exceeded")
    public static let upgradeRequired = ErrorCode(rawValue: "upgrade_required")
    public static let unsupported = ErrorCode(rawValue: "unsupported")
    public static let noSource = ErrorCode(rawValue: "no_source")
    public static let clockWrong = ErrorCode(rawValue: "clock_wrong")
    public static let `internal` = ErrorCode(rawValue: "internal")
}

/// One event. `id` is the id of the effect it answers, when it answers one.
public struct Event: Codable, Equatable, Sendable {
    public var id: String?
    public var body: EventBody

    private enum CodingKeys: String, CodingKey {
        case id = "id"
    }

    public init(id: String? = nil, body: EventBody) {
        self.id = id
        self.body = body
    }

    public init(from decoder: Decoder) throws {
        let keyed = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try keyed.decodeIfPresent(String.self, forKey: .id)
        self.body = try EventBody(from: decoder)
    }

    public func encode(to encoder: Encoder) throws {
        var keyed = encoder.container(keyedBy: CodingKeys.self)
        try keyed.encodeIfPresent(id, forKey: .id)
        try body.encode(to: encoder)
    }
}

/// An http effect got an answer. Every status is data.
public struct EventHttpDone: Codable, Equatable, Sendable {
    /// Absent when the body went to the screen.
    public var body: String?
    public var headers: [String: String]?
    public var status: Int

    enum CodingKeys: String, CodingKey {
        case body = "body"
        case headers = "headers"
        case status = "status"
    }

    public init(body: String? = nil, headers: [String: String]? = nil, status: Int) {
        self.body = body
        self.headers = headers
        self.status = status
    }
}

/// An http effect got no answer at all.
public struct EventHttpFailed: Codable, Equatable, Sendable {
    public var reason: NoAnswerReason

    enum CodingKeys: String, CodingKey {
        case reason = "reason"
    }

    public init(reason: NoAnswerReason) {
        self.reason = reason
    }
}

public struct EventStoreDone: Codable, Equatable, Sendable {
    public var keys: [String]?
    public var value: String?

    enum CodingKeys: String, CodingKey {
        case keys = "keys"
        case value = "value"
    }

    public init(keys: [String]? = nil, value: String? = nil) {
        self.keys = keys
        self.value = value
    }
}

public struct EventSecretDone: Codable, Equatable, Sendable {
    public var value: String?

    enum CodingKeys: String, CodingKey {
        case value = "value"
    }

    public init(value: String? = nil) {
        self.value = value
    }
}

public struct EventTimerFired: Codable, Equatable, Sendable {

    public init() {
    }
}

/// The host cannot perform this effect.
public struct EventUnsupported: Codable, Equatable, Sendable {

    public init() {
    }
}

/// The effect with this id was dropped.
public struct EventCancelled: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct EventSuspend: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct EventResume: Codable, Equatable, Sendable {

    public init() {
    }
}

public struct EventVisibility: Codable, Equatable, Sendable {
    public var visible: Bool

    enum CodingKeys: String, CodingKey {
        case visible = "visible"
    }

    public init(visible: Bool) {
        self.visible = visible
    }
}

public struct EventNetwork: Codable, Equatable, Sendable {
    public var online: Bool

    enum CodingKeys: String, CodingKey {
        case online = "online"
    }

    public init(online: Bool) {
        self.online = online
    }
}

/// Touch, key, wheel or playing video in view.
public struct EventActivity: Codable, Equatable, Sendable {

    public init() {
    }
}

/// Another tab of this browser ended the session. The server has heard already.
public struct EventEndedElsewhere: Codable, Equatable, Sendable {

    public init() {
    }
}

/// An address or deep link to open.
public struct EventAddress: Codable, Equatable, Sendable {
    public var address: String

    enum CodingKeys: String, CodingKey {
        case address = "address"
    }

    public init(address: String) {
        self.address = address
    }
}

public struct EventAction: Codable, Equatable, Sendable {
    public var action: Action

    enum CodingKeys: String, CodingKey {
        case action = "action"
    }

    public init(action: Action) {
        self.action = action
    }
}

/// A driver event, stamped with the generation of the open that made it.
public struct EventDriver: Codable, Equatable, Sendable {
    public var event: DriverEvent
    public var generation: Int

    enum CodingKeys: String, CodingKey {
        case event = "event"
        case generation = "generation"
    }

    public init(event: DriverEvent, generation: Int) {
        self.event = event
        self.generation = generation
    }
}

/// How a file of `EffectBody::Transfer` is doing. About one a second while bytes move, and one for each file the host holds when it starts.
public struct EventTransfer: Codable, Equatable, Sendable {
    /// Bytes on the device.
    public var bytes: Int?
    public var key: String
    public var state: TransferState

    enum CodingKeys: String, CodingKey {
        case bytes = "bytes"
        case key = "key"
        case state = "state"
    }

    public init(bytes: Int? = nil, key: String, state: TransferState) {
        self.bytes = bytes
        self.key = key
        self.state = state
    }
}

public enum EventBody: Codable, Equatable, Sendable {
    case httpDone(EventHttpDone)
    case httpFailed(EventHttpFailed)
    case storeDone(EventStoreDone)
    case secretDone(EventSecretDone)
    case timerFired(EventTimerFired)
    case unsupported(EventUnsupported)
    case cancelled(EventCancelled)
    case suspend(EventSuspend)
    case resume(EventResume)
    case visibility(EventVisibility)
    case network(EventNetwork)
    case activity(EventActivity)
    case endedElsewhere(EventEndedElsewhere)
    case address(EventAddress)
    case action(EventAction)
    case driver(EventDriver)
    case transfer(EventTransfer)
    /// A tag this build does not know.
    case unknown(String)

    private enum TagKey: String, CodingKey { case tag = "type" }

    public init(from decoder: Decoder) throws {
        let tagged = try decoder.container(keyedBy: TagKey.self)
        let tag = try tagged.decode(String.self, forKey: .tag)
        switch tag {
        case "http_done": self = .httpDone(try EventHttpDone(from: decoder))
        case "http_failed": self = .httpFailed(try EventHttpFailed(from: decoder))
        case "store_done": self = .storeDone(try EventStoreDone(from: decoder))
        case "secret_done": self = .secretDone(try EventSecretDone(from: decoder))
        case "timer_fired": self = .timerFired(try EventTimerFired(from: decoder))
        case "unsupported": self = .unsupported(try EventUnsupported(from: decoder))
        case "cancelled": self = .cancelled(try EventCancelled(from: decoder))
        case "suspend": self = .suspend(try EventSuspend(from: decoder))
        case "resume": self = .resume(try EventResume(from: decoder))
        case "visibility": self = .visibility(try EventVisibility(from: decoder))
        case "network": self = .network(try EventNetwork(from: decoder))
        case "activity": self = .activity(try EventActivity(from: decoder))
        case "ended_elsewhere": self = .endedElsewhere(try EventEndedElsewhere(from: decoder))
        case "address": self = .address(try EventAddress(from: decoder))
        case "action": self = .action(try EventAction(from: decoder))
        case "driver": self = .driver(try EventDriver(from: decoder))
        case "transfer": self = .transfer(try EventTransfer(from: decoder))
        default: self = .unknown(tag)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var tagged = encoder.container(keyedBy: TagKey.self)
        switch self {
        case .httpDone(let value):
            try tagged.encode("http_done", forKey: .tag)
            try value.encode(to: encoder)
        case .httpFailed(let value):
            try tagged.encode("http_failed", forKey: .tag)
            try value.encode(to: encoder)
        case .storeDone(let value):
            try tagged.encode("store_done", forKey: .tag)
            try value.encode(to: encoder)
        case .secretDone(let value):
            try tagged.encode("secret_done", forKey: .tag)
            try value.encode(to: encoder)
        case .timerFired(let value):
            try tagged.encode("timer_fired", forKey: .tag)
            try value.encode(to: encoder)
        case .unsupported(let value):
            try tagged.encode("unsupported", forKey: .tag)
            try value.encode(to: encoder)
        case .cancelled(let value):
            try tagged.encode("cancelled", forKey: .tag)
            try value.encode(to: encoder)
        case .suspend(let value):
            try tagged.encode("suspend", forKey: .tag)
            try value.encode(to: encoder)
        case .resume(let value):
            try tagged.encode("resume", forKey: .tag)
            try value.encode(to: encoder)
        case .visibility(let value):
            try tagged.encode("visibility", forKey: .tag)
            try value.encode(to: encoder)
        case .network(let value):
            try tagged.encode("network", forKey: .tag)
            try value.encode(to: encoder)
        case .activity(let value):
            try tagged.encode("activity", forKey: .tag)
            try value.encode(to: encoder)
        case .endedElsewhere(let value):
            try tagged.encode("ended_elsewhere", forKey: .tag)
            try value.encode(to: encoder)
        case .address(let value):
            try tagged.encode("address", forKey: .tag)
            try value.encode(to: encoder)
        case .action(let value):
            try tagged.encode("action", forKey: .tag)
            try value.encode(to: encoder)
        case .driver(let value):
            try tagged.encode("driver", forKey: .tag)
            try value.encode(to: encoder)
        case .transfer(let value):
            try tagged.encode("transfer", forKey: .tag)
            try value.encode(to: encoder)
        case .unknown(let tag):
            try tagged.encode(tag, forKey: .tag)
        }
    }
}

/// Feature values. With no answer from the server, accounts are required.
public struct Features: Codable, Equatable, Sendable {
    public var accountsRequired: Bool?
    public var clips: Bool?
    public var games: Bool?
    public var originalAudio: Bool?
    /// Tier for visitors. Present only when accounts are not required.
    public var visitorTier: String?

    enum CodingKeys: String, CodingKey {
        case accountsRequired = "accounts_required"
        case clips = "clips"
        case games = "games"
        case originalAudio = "original_audio"
        case visitorTier = "visitor_tier"
    }

    public init(accountsRequired: Bool? = nil, clips: Bool? = nil, games: Bool? = nil, originalAudio: Bool? = nil, visitorTier: String? = nil) {
        self.accountsRequired = accountsRequired
        self.clips = clips
        self.games = games
        self.originalAudio = originalAudio
        self.visitorTier = visitorTier
    }
}

/// Signals a viewer gives.
public struct FeedbackEvent: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let click = FeedbackEvent(rawValue: "click")
    public static let start = FeedbackEvent(rawValue: "start")
    public static let complete = FeedbackEvent(rawValue: "complete")
    public static let like = FeedbackEvent(rawValue: "like")
    public static let skip = FeedbackEvent(rawValue: "skip")
}

/// Answer, possibly partial when the budget ran out.
public struct FindAnswer: Codable, Equatable, Sendable {
    /// Read the rest through `/v1/find/{job}`.
    public var job: String?
    public var outcome: FindOutcome
    public var sources: [FoundSource]

    enum CodingKeys: String, CodingKey {
        case job = "job"
        case outcome = "outcome"
        case sources = "sources"
    }

    public init(job: String? = nil, outcome: FindOutcome, sources: [FoundSource]) {
        self.job = job
        self.outcome = outcome
        self.sources = sources
    }
}

/// How a search for sources ended.
public struct FindOutcome: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let found = FindOutcome(rawValue: "found")
    public static let partial = FindOutcome(rawValue: "partial")
    public static let notFound = FindOutcome(rawValue: "not_found")
    public static let pending = FindOutcome(rawValue: "pending")
}

/// Title facts come from the server, so a finder never looks them up.
public struct FindRequest: Codable, Equatable, Sendable {
    /// Total time this search may take.
    public var budgetMs: Int
    public var episode: EpisodeRef?
    /// External IMDb identifier when known (e.g. `tt0063350`).
    public var imdbId: String?
    /// True when the catalogue marks this title as anime.
    public var isAnime: Bool?
    public var name: String
    /// ISO 639-1 original language of the title when known.
    public var originalLanguage: String?
    /// Alternate and original-language names of the title.
    public var otherNames: [String]?
    /// Runtime in minutes (movie runtime or median episode runtime) when known.
    public var runtimeMin: Int?
    public var title: TitleKey
    public var year: Int?

    enum CodingKeys: String, CodingKey {
        case budgetMs = "budget_ms"
        case episode = "episode"
        case imdbId = "imdb_id"
        case isAnime = "is_anime"
        case name = "name"
        case originalLanguage = "original_language"
        case otherNames = "other_names"
        case runtimeMin = "runtime_min"
        case title = "title"
        case year = "year"
    }

    public init(budgetMs: Int, episode: EpisodeRef? = nil, imdbId: String? = nil, isAnime: Bool? = nil, name: String, originalLanguage: String? = nil, otherNames: [String]? = nil, runtimeMin: Int? = nil, title: TitleKey, year: Int? = nil) {
        self.budgetMs = budgetMs
        self.episode = episode
        self.imdbId = imdbId
        self.isAnime = isAnime
        self.name = name
        self.originalLanguage = originalLanguage
        self.otherNames = otherNames
        self.runtimeMin = runtimeMin
        self.title = title
        self.year = year
    }
}

/// `/v1/health` of a finder.
public struct FinderHealth: Codable, Equatable, Sendable {
    public var build: String
    public var slots: [SlotHealth]?
    public var state: ServiceState

    enum CodingKeys: String, CodingKey {
        case build = "build"
        case slots = "slots"
        case state = "state"
    }

    public init(build: String, slots: [SlotHealth]? = nil, state: ServiceState) {
        self.build = build
        self.slots = slots
        self.state = state
    }
}

/// The form a client draws in. A browser on a phone is class web, form phone.
public struct Form: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let phone = Form(rawValue: "phone")
    public static let tablet = Form(rawValue: "tablet")
    public static let desktop = Form(rawValue: "desktop")
    public static let tv = Form(rawValue: "tv")
}

/// One source as facts. The server turns these into ranked attempts.
public struct FoundSource: Codable, Equatable, Sendable {
    public var audio: [String]?
    /// Whether a cached link may be reused across viewers. Absent defaults to `Private`.
    public var cacheScope: CacheScope?
    public var container: String?
    public var group: String
    public var headers: [String: String]
    public var height: Int?
    /// Key system a protected source requires. The server holds every licence address.
    public var keySystem: KeySystem?
    public var kind: AttemptKind
    /// How many seconds this link remains valid (e.g. 86400 for 24h+ links). Absent means do not cache past the play session.
    public var ttlS: Int?
    public var url: String
    public var verified: Bool

    enum CodingKeys: String, CodingKey {
        case audio = "audio"
        case cacheScope = "cache_scope"
        case container = "container"
        case group = "group"
        case headers = "headers"
        case height = "height"
        case keySystem = "key_system"
        case kind = "kind"
        case ttlS = "ttl_s"
        case url = "url"
        case verified = "verified"
    }

    public init(audio: [String]? = nil, cacheScope: CacheScope? = nil, container: String? = nil, group: String, headers: [String: String], height: Int? = nil, keySystem: KeySystem? = nil, kind: AttemptKind, ttlS: Int? = nil, url: String, verified: Bool) {
        self.audio = audio
        self.cacheScope = cacheScope
        self.container = container
        self.group = group
        self.headers = headers
        self.height = height
        self.keySystem = keySystem
        self.kind = kind
        self.ttlS = ttlS
        self.url = url
        self.verified = verified
    }
}

/// The facts of the line under a title's logo on the profile chooser. Never words: the app writes them in the viewer's language, with the date in its own month names and digits.
public struct GateLine: Codable, Equatable, Sendable {
    /// The day, for `coming` and `seasons_coming`.
    public var date: CalendarDay?
    public var kind: GateLineKind
    /// Films or series, for `ranked`.
    public var media: TitleKind?
    /// The place from 1, for `ranked`.
    public var rank: Int?

    enum CodingKeys: String, CodingKey {
        case date = "date"
        case kind = "kind"
        case media = "media"
        case rank = "rank"
    }

    public init(date: CalendarDay? = nil, kind: GateLineKind, media: TitleKind? = nil, rank: Int? = nil) {
        self.date = date
        self.kind = kind
        self.media = media
        self.rank = rank
    }
}

/// What the line under a title's logo on the profile chooser tells. The app writes the words.
public struct GateLineKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let coming = GateLineKind(rawValue: "coming")
    public static let seasonsComing = GateLineKind(rawValue: "seasons_coming")
    public static let ranked = GateLineKind(rawValue: "ranked")
    public static let none = GateLineKind(rawValue: "none")
}

/// One title shown over the profile chooser: its tile, with art, logo and poster, and its line.
public struct GateTitle: Codable, Equatable, Sendable {
    public var line: GateLine
    public var tile: Tile

    enum CodingKeys: String, CodingKey {
        case line = "line"
        case tile = "tile"
    }

    public init(line: GateLine, tile: Tile) {
        self.line = line
        self.tile = tile
    }
}

/// True while the who is watching prompt should show.
public struct GateView: Codable, Equatable, Sendable {
    public var ask: Bool

    enum CodingKeys: String, CodingKey {
        case ask = "ask"
    }

    public init(ask: Bool) {
        self.ask = ask
    }
}

/// First answer a client reads.
public struct Hello: Codable, Equatable, Sendable {
    public var brand: BrandValues
    public var clientMin: [ClientFloor]
    /// Wire dates this server answers.
    public var contract: VersionRange
    public var features: Features
    /// Builds refused by name.
    public var killedBuilds: [String]?
    public var limits: Limits
    public var moved: [MovedAddress]?
    /// False stops playback everywhere with a notice.
    public var playback: Bool
    public var rollouts: [Rollout]?
    public var startDeadlineMs: [ClassValue]
    /// Seconds this answer stays good.
    public var ttlS: Int

    enum CodingKeys: String, CodingKey {
        case brand = "brand"
        case clientMin = "client_min"
        case contract = "contract"
        case features = "features"
        case killedBuilds = "killed_builds"
        case limits = "limits"
        case moved = "moved"
        case playback = "playback"
        case rollouts = "rollouts"
        case startDeadlineMs = "start_deadline_ms"
        case ttlS = "ttl_s"
    }

    public init(brand: BrandValues, clientMin: [ClientFloor], contract: VersionRange, features: Features, killedBuilds: [String]? = nil, limits: Limits, moved: [MovedAddress]? = nil, playback: Bool, rollouts: [Rollout]? = nil, startDeadlineMs: [ClassValue], ttlS: Int) {
        self.brand = brand
        self.clientMin = clientMin
        self.contract = contract
        self.features = features
        self.killedBuilds = killedBuilds
        self.limits = limits
        self.moved = moved
        self.playback = playback
        self.rollouts = rollouts
        self.startDeadlineMs = startDeadlineMs
        self.ttlS = ttlS
    }
}

/// `/v1/help/articles/{slug}`.
public struct HelpArticle: Codable, Equatable, Sendable {
    public var related: [HelpLink]?
    public var sections: [HelpSection]
    public var slug: String
    public var title: String

    enum CodingKeys: String, CodingKey {
        case related = "related"
        case sections = "sections"
        case slug = "slug"
        case title = "title"
    }

    public init(related: [HelpLink]? = nil, sections: [HelpSection], slug: String, title: String) {
        self.related = related
        self.sections = sections
        self.slug = slug
        self.title = title
    }
}

public struct HelpBlock: Codable, Equatable, Sendable {
    public var kind: HelpBlockKind
    public var lines: [HelpLine]?
    /// The action of a tool block.
    public var tool: String?

    enum CodingKeys: String, CodingKey {
        case kind = "kind"
        case lines = "lines"
        case tool = "tool"
    }

    public init(kind: HelpBlockKind, lines: [HelpLine]? = nil, tool: String? = nil) {
        self.kind = kind
        self.lines = lines
        self.tool = tool
    }
}

/// What a block of an article is.
public struct HelpBlockKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let paragraph = HelpBlockKind(rawValue: "paragraph")
    public static let heading = HelpBlockKind(rawValue: "heading")
    public static let steps = HelpBlockKind(rawValue: "steps")
    public static let list = HelpBlockKind(rawValue: "list")
    public static let note = HelpBlockKind(rawValue: "note")
    public static let tool = HelpBlockKind(rawValue: "tool")
}

public struct HelpGroup: Codable, Equatable, Sendable {
    public var articles: [HelpLink]
    public var id: String
    public var title: String

    enum CodingKeys: String, CodingKey {
        case articles = "articles"
        case id = "id"
        case title = "title"
    }

    public init(articles: [HelpLink], id: String, title: String) {
        self.articles = articles
        self.id = id
        self.title = title
    }
}

/// `/v1/help`.
public struct HelpHome: Codable, Equatable, Sendable {
    public var policies: [HelpPolicyLink]
    public var popular: [HelpLink]
    public var topics: [HelpTopic]

    enum CodingKeys: String, CodingKey {
        case policies = "policies"
        case popular = "popular"
        case topics = "topics"
    }

    public init(policies: [HelpPolicyLink], popular: [HelpLink], topics: [HelpTopic]) {
        self.policies = policies
        self.popular = popular
        self.topics = topics
    }
}

/// One line of a block. A paragraph has one, a list has one per item.
public struct HelpLine: Codable, Equatable, Sendable {
    public var runs: [HelpRun]

    enum CodingKeys: String, CodingKey {
        case runs = "runs"
    }

    public init(runs: [HelpRun]) {
        self.runs = runs
    }
}

/// An article as a list shows it.
public struct HelpLink: Codable, Equatable, Sendable {
    public var slug: String
    public var summary: String?
    public var title: String

    enum CodingKeys: String, CodingKey {
        case slug = "slug"
        case summary = "summary"
        case title = "title"
    }

    public init(slug: String, summary: String? = nil, title: String) {
        self.slug = slug
        self.summary = summary
        self.title = title
    }
}

/// `/v1/help/policies/{id}`.
public struct HelpPolicy: Codable, Equatable, Sendable {
    public var id: String
    public var sections: [HelpSection]
    public var title: String
    public var updated: String?

    enum CodingKeys: String, CodingKey {
        case id = "id"
        case sections = "sections"
        case title = "title"
        case updated = "updated"
    }

    public init(id: String, sections: [HelpSection], title: String, updated: String? = nil) {
        self.id = id
        self.sections = sections
        self.title = title
        self.updated = updated
    }
}

public struct HelpPolicyLink: Codable, Equatable, Sendable {
    public var id: String
    public var title: String

    enum CodingKeys: String, CodingKey {
        case id = "id"
        case title = "title"
    }

    public init(id: String, title: String) {
        self.id = id
        self.title = title
    }
}

/// `/v1/help/search`.
public struct HelpResults: Codable, Equatable, Sendable {
    public var articles: [HelpLink]

    enum CodingKeys: String, CodingKey {
        case articles = "articles"
    }

    public init(articles: [HelpLink]) {
        self.articles = articles
    }
}

/// Some words of a line, with how they are marked.
public struct HelpRun: Codable, Equatable, Sendable {
    public var bold: Bool?
    /// Where the words lead: an address in the app, a web page or a mail address.
    public var link: String?
    public var text: String

    enum CodingKeys: String, CodingKey {
        case bold = "bold"
        case link = "link"
        case text = "text"
    }

    public init(bold: Bool? = nil, link: String? = nil, text: String) {
        self.bold = bold
        self.link = link
        self.text = text
    }
}

/// A part of a page. A folded one starts closed where the app can open and close it.
public struct HelpSection: Codable, Equatable, Sendable {
    public var blocks: [HelpBlock]
    public var folded: Bool?
    public var title: String?

    enum CodingKeys: String, CodingKey {
        case blocks = "blocks"
        case folded = "folded"
        case title = "title"
    }

    public init(blocks: [HelpBlock], folded: Bool? = nil, title: String? = nil) {
        self.blocks = blocks
        self.folded = folded
        self.title = title
    }
}

public struct HelpTopic: Codable, Equatable, Sendable {
    public var groups: [HelpGroup]
    public var id: String
    public var title: String

    enum CodingKeys: String, CodingKey {
        case groups = "groups"
        case id = "id"
        case title = "title"
    }

    public init(groups: [HelpGroup], id: String, title: String) {
        self.groups = groups
        self.id = id
        self.title = title
    }
}

/// `POST /v1/core/step`. `config` is sent on the first step of a hosted session.
public struct HostedStep: Codable, Equatable, Sendable {
    public var config: CoreConfig?
    public var input: CoreIn

    enum CodingKeys: String, CodingKey {
        case config = "config"
        case input = "input"
    }

    public init(config: CoreConfig? = nil, input: CoreIn) {
        self.config = config
        self.input = input
    }
}

/// How an http effect may be handled.
public struct HttpClass: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let command = HttpClass(rawValue: "command")
    public static let cacheable = HttpClass(rawValue: "cacheable")
    public static let plain = HttpClass(rawValue: "plain")
}

/// Methods of an http effect.
public struct HttpMethod: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let gET = HttpMethod(rawValue: "GET")
    public static let pOST = HttpMethod(rawValue: "POST")
    public static let pUT = HttpMethod(rawValue: "PUT")
    public static let pATCH = HttpMethod(rawValue: "PATCH")
    public static let dELETE = HttpMethod(rawValue: "DELETE")
}

/// One image address. Images go straight from the host to the viewer.
public struct Image: Codable, Equatable, Sendable {
    public var role: ImageRole
    public var url: String
    /// The picture's own width in pixels. One role may stand several times at different widths: a client takes the narrowest that fills its place, and the first when it cannot tell.
    public var width: Int?

    enum CodingKeys: String, CodingKey {
        case role = "role"
        case url = "url"
        case width = "width"
    }

    public init(role: ImageRole, url: String, width: Int? = nil) {
        self.role = role
        self.url = url
        self.width = width
    }
}

/// What an image is for.
public struct ImageRole: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let poster = ImageRole(rawValue: "poster")
    public static let backdrop = ImageRole(rawValue: "backdrop")
    public static let logo = ImageRole(rawValue: "logo")
    public static let still = ImageRole(rawValue: "still")
    public static let avatar = ImageRole(rawValue: "avatar")
    public static let art = ImageRole(rawValue: "art")
}

/// Input a device has.
public struct InputKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let touch = InputKind(rawValue: "touch")
    public static let pointer = InputKind(rawValue: "pointer")
    public static let keyboard = InputKind(rawValue: "keyboard")
    public static let remote = InputKind(rawValue: "remote")
    public static let gamepad = InputKind(rawValue: "gamepad")
    public static let rotary = InputKind(rawValue: "rotary")
}

/// Where a protected stream's keys come from.  A path, never an address, as an http effect is. The host holds the base address, so the licence server is the same server the core already talks to, and there is nowhere in this type to name another one.
public struct KeyDelivery: Codable, Equatable, Sendable {
    /// Where the key system's server certificate is read, for the systems that ask for one before the first request. A path, never an address.
    public var certificatePath: String?
    /// Headers the player must send with the licence request.
    public var headers: [String: String]?
    /// A path, never an address.
    public var path: String
    public var system: KeySystem

    enum CodingKeys: String, CodingKey {
        case certificatePath = "certificate_path"
        case headers = "headers"
        case path = "path"
        case system = "system"
    }

    public init(certificatePath: String? = nil, headers: [String: String]? = nil, path: String, system: KeySystem) {
        self.certificatePath = certificatePath
        self.headers = headers
        self.path = path
        self.system = system
    }
}

/// A key system a player can open a protected stream with. The word is the contract's own; each adapter maps it to the name its platform uses.
public struct KeySystem: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let widevine = KeySystem(rawValue: "widevine")
    public static let playReady = KeySystem(rawValue: "play_ready")
    public static let fairPlay = KeySystem(rawValue: "fair_play")
    public static let clearKey = KeySystem(rawValue: "clear_key")
}

/// A language this server has text for, named in itself.
public struct Language: Codable, Equatable, Sendable {
    public var code: String
    public var dir: TextDirection?
    public var name: String

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case dir = "dir"
        case name = "name"
    }

    public init(code: String, dir: TextDirection? = nil, name: String) {
        self.code = code
        self.dir = dir
        self.name = name
    }
}

public struct LanguageList: Codable, Equatable, Sendable {
    public var languages: [Language]

    enum CodingKeys: String, CodingKey {
        case languages = "languages"
    }

    public init(languages: [Language]) {
        self.languages = languages
    }
}

/// Asks `core_open` for the offline layer, as `CoreConfig.layer`.
public struct LayerConfig: Codable, Equatable, Sendable {
    /// Names this boot. It changes when monotonic time restarts.
    public var bootId: String
    /// True keeps the list of downloads and nothing else: pages and commands go through as they would with no layer.
    public var downloadsOnly: Bool?
    /// The byte cap from the capability card. 0 means nothing is kept across a restart.
    public var storageBytes: Int

    enum CodingKeys: String, CodingKey {
        case bootId = "boot_id"
        case downloadsOnly = "downloads_only"
        case storageBytes = "storage_bytes"
    }

    public init(bootId: String, downloadsOnly: Bool? = nil, storageBytes: Int) {
        self.bootId = bootId
        self.downloadsOnly = downloadsOnly
        self.storageBytes = storageBytes
    }
}

/// Limits served from one place, so no client holds a copy.
public struct Limits: Codable, Equatable, Sendable {
    public var blockedTitleMax: Int
    public var blockedTitlesMax: Int
    public var codeDigits: Int
    public var codeValidS: Int
    public var commandBatchMax: Int
    public var handleMax: Int
    public var handleMin: Int
    public var nameMax: Int
    public var passwordMin: Int
    public var phoneDigitsMax: Int
    public var phoneDigitsMin: Int
    public var pinDigits: Int
    public var profileNameMax: Int
    public var profilesMax: Int
    public var stepUpS: Int

    enum CodingKeys: String, CodingKey {
        case blockedTitleMax = "blocked_title_max"
        case blockedTitlesMax = "blocked_titles_max"
        case codeDigits = "code_digits"
        case codeValidS = "code_valid_s"
        case commandBatchMax = "command_batch_max"
        case handleMax = "handle_max"
        case handleMin = "handle_min"
        case nameMax = "name_max"
        case passwordMin = "password_min"
        case phoneDigitsMax = "phone_digits_max"
        case phoneDigitsMin = "phone_digits_min"
        case pinDigits = "pin_digits"
        case profileNameMax = "profile_name_max"
        case profilesMax = "profiles_max"
        case stepUpS = "step_up_s"
    }

    public init(blockedTitleMax: Int, blockedTitlesMax: Int, codeDigits: Int, codeValidS: Int, commandBatchMax: Int, handleMax: Int, handleMin: Int, nameMax: Int, passwordMin: Int, phoneDigitsMax: Int, phoneDigitsMin: Int, pinDigits: Int, profileNameMax: Int, profilesMax: Int, stepUpS: Int) {
        self.blockedTitleMax = blockedTitleMax
        self.blockedTitlesMax = blockedTitlesMax
        self.codeDigits = codeDigits
        self.codeValidS = codeValidS
        self.commandBatchMax = commandBatchMax
        self.handleMax = handleMax
        self.handleMin = handleMin
        self.nameMax = nameMax
        self.passwordMin = passwordMin
        self.phoneDigitsMax = phoneDigitsMax
        self.phoneDigitsMin = phoneDigitsMin
        self.pinDigits = pinDigits
        self.profileNameMax = profileNameMax
        self.profilesMax = profilesMax
        self.stepUpS = stepUpS
    }
}

/// List state of a title, versioned apart from its rating.
public struct ListState: Codable, Equatable, Sendable {
    public var changedAtMs: Int
    public var inList: Bool
    public var version: Int

    enum CodingKeys: String, CodingKey {
        case changedAtMs = "changed_at_ms"
        case inList = "in_list"
        case version = "version"
    }

    public init(changedAtMs: Int, inList: Bool, version: Int) {
        self.changedAtMs = changedAtMs
        self.inList = inList
        self.version = version
    }
}

/// Log levels.
public struct LogLevel: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let debug = LogLevel(rawValue: "debug")
    public static let info = LogLevel(rawValue: "info")
    public static let warn = LogLevel(rawValue: "warn")
    public static let error = LogLevel(rawValue: "error")
}

/// Skip marks.
public struct Marks: Codable, Equatable, Sendable {
    public var windows: [TimeWindow]

    enum CodingKeys: String, CodingKey {
        case windows = "windows"
    }

    public init(windows: [TimeWindow]) {
        self.windows = windows
    }
}

/// Ask for skip marks, after first frame, series only.
public struct MarksRequest: Codable, Equatable, Sendable {
    public var attempt: String
    public var delayMs: Int?
    public var durationMs: Int
    public var file: String?

    enum CodingKeys: String, CodingKey {
        case attempt = "attempt"
        case delayMs = "delay_ms"
        case durationMs = "duration_ms"
        case file = "file"
    }

    public init(attempt: String, delayMs: Int? = nil, durationMs: Int, file: String? = nil) {
        self.attempt = attempt
        self.delayMs = delayMs
        self.durationMs = durationMs
        self.file = file
    }
}

/// The next part of a screen or a section.
public struct More: Codable, Equatable, Sendable {
    public var cursor: Cursor?
    public var sections: [Section]?
    public var tiles: [Tile]?

    enum CodingKeys: String, CodingKey {
        case cursor = "cursor"
        case sections = "sections"
        case tiles = "tiles"
    }

    public init(cursor: Cursor? = nil, sections: [Section]? = nil, tiles: [Tile]? = nil) {
        self.cursor = cursor
        self.sections = sections
        self.tiles = tiles
    }
}

/// Late attempts.
public struct MoreAttempts: Codable, Equatable, Sendable {
    public var attempts: [Attempt]
    public var more: Bool

    enum CodingKeys: String, CodingKey {
        case attempts = "attempts"
        case more = "more"
    }

    public init(attempts: [Attempt], more: Bool) {
        self.attempts = attempts
        self.more = more
    }
}

/// One row of the moved address table.
public struct MovedAddress: Codable, Equatable, Sendable {
    public var from: String
    public var to: String

    enum CodingKeys: String, CodingKey {
        case from = "from"
        case to = "to"
    }

    public init(from: String, to: String) {
        self.from = from
        self.to = to
    }
}

/// The menu for this class and profile.
public struct Nav: Codable, Equatable, Sendable {
    public var items: [NavItem]
    public var ttlS: Int

    enum CodingKeys: String, CodingKey {
        case items = "items"
        case ttlS = "ttl_s"
    }

    public init(items: [NavItem], ttlS: Int) {
        self.items = items
        self.ttlS = ttlS
    }
}

/// One entry of the menu.
public struct NavItem: Codable, Equatable, Sendable {
    public var genre: String?
    public var id: String
    public var label: String
    public var screen: ScreenName

    enum CodingKeys: String, CodingKey {
        case genre = "genre"
        case id = "id"
        case label = "label"
        case screen = "screen"
    }

    public init(genre: String? = nil, id: String, label: String, screen: ScreenName) {
        self.genre = genre
        self.id = id
        self.label = label
        self.screen = screen
    }
}

/// Why an http effect got no answer. Any status at all is an answer.
public struct NoAnswerReason: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let offline = NoAnswerReason(rawValue: "offline")
    public static let timeout = NoAnswerReason(rawValue: "timeout")
    public static let tls = NoAnswerReason(rawValue: "tls")
    public static let clockWrong = NoAnswerReason(rawValue: "clock_wrong")
    public static let cancelled = NoAnswerReason(rawValue: "cancelled")
}

/// Text a client can draw with no other knowledge, including a client below the floor.
public struct Notice: Codable, Equatable, Sendable {
    public var actionAddress: String?
    public var actionLabel: String?
    /// Label key, for clients with the strings.
    public var label: String
    /// Plain text in the viewer's language.
    public var text: String

    enum CodingKeys: String, CodingKey {
        case actionAddress = "action_address"
        case actionLabel = "action_label"
        case label = "label"
        case text = "text"
    }

    public init(actionAddress: String? = nil, actionLabel: String? = nil, label: String, text: String) {
        self.actionAddress = actionAddress
        self.actionLabel = actionLabel
        self.label = label
        self.text = text
    }
}

/// One item in the notification feed.
public struct NoticeItem: Codable, Equatable, Sendable {
    public var date: CalendarDay
    public var id: String
    public var kind: NoticeKind
    public var tile: Tile
    public var unread: Bool

    enum CodingKeys: String, CodingKey {
        case date = "date"
        case id = "id"
        case kind = "kind"
        case tile = "tile"
        case unread = "unread"
    }

    public init(date: CalendarDay, id: String, kind: NoticeKind, tile: Tile, unread: Bool) {
        self.date = date
        self.id = id
        self.kind = kind
        self.tile = tile
        self.unread = unread
    }
}

/// What kind of notice this is.
public struct NoticeKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let newArrival = NoticeKind(rawValue: "new_arrival")
    public static let coming = NoticeKind(rawValue: "coming")
    public static let reminderLive = NoticeKind(rawValue: "reminder_live")
    public static let newSeason = NoticeKind(rawValue: "new_season")
    public static let newEpisode = NoticeKind(rawValue: "new_episode")
}

/// `GET /v1/notifications/count`.
public struct NotificationCount: Codable, Equatable, Sendable {
    public var unread: Int

    enum CodingKeys: String, CodingKey {
        case unread = "unread"
    }

    public init(unread: Int) {
        self.unread = unread
    }
}

/// `POST /v1/notifications/read`.
public struct NotificationRead: Codable, Equatable, Sendable {
    public var upTo: String

    enum CodingKeys: String, CodingKey {
        case upTo = "up_to"
    }

    public init(upTo: String) {
        self.upTo = upTo
    }
}

/// `GET /v1/notifications`.
public struct Notifications: Codable, Equatable, Sendable {
    public var cursor: String?
    public var hasMore: Bool
    public var items: [NoticeItem]

    enum CodingKeys: String, CodingKey {
        case cursor = "cursor"
        case hasMore = "has_more"
        case items = "items"
    }

    public init(cursor: String? = nil, hasMore: Bool, items: [NoticeItem]) {
        self.cursor = cursor
        self.hasMore = hasMore
        self.items = items
    }
}

/// Answer for one op.
public struct OpAnswer: Codable, Equatable, Sendable {
    public var opId: String
    public var outcome: Outcome

    enum CodingKeys: String, CodingKey {
        case opId = "op_id"
        case outcome = "outcome"
    }

    public init(opId: String, outcome: Outcome) {
        self.opId = opId
        self.outcome = outcome
    }
}

/// Answer per op.
public struct Outcome: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let applied = Outcome(rawValue: "applied")
    public static let superseded = Outcome(rawValue: "superseded")
    public static let rejected = Outcome(rawValue: "rejected")
}

public struct PasswordChange: Codable, Equatable, Sendable {
    public var newPassword: String

    enum CodingKeys: String, CodingKey {
        case newPassword = "new_password"
    }

    public init(newPassword: String) {
        self.newPassword = newPassword
    }
}

public struct PasswordSignIn: Codable, Equatable, Sendable {
    public var email: String
    public var password: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case password = "password"
    }

    public init(email: String, password: String) {
        self.email = email
        self.password = password
    }
}

public struct PhoneChange: Codable, Equatable, Sendable {
    public var phone: String

    enum CodingKeys: String, CodingKey {
        case phone = "phone"
    }

    public init(phone: String) {
        self.phone = phone
    }
}

/// Absent clears the PIN.
public struct PinSet: Codable, Equatable, Sendable {
    public var pin: String?

    enum CodingKeys: String, CodingKey {
        case pin = "pin"
    }

    public init(pin: String? = nil) {
        self.pin = pin
    }
}

/// Answer to a play request.
public struct PlayAnswer: Codable, Equatable, Sendable {
    public var ageCard: AgeCard?
    public var attempts: [Attempt]
    public var audioDefault: String?
    /// This profile's setting: the next episode starts by itself at the end of play.
    public var autoplayNext: Bool?
    /// Attempts removed by the capability card.
    public var dropped: Int
    /// The episode that plays: the one asked for, or the server's choice when none was. Absent for a film.
    public var episode: EpisodeRef?
    /// True when more attempts may arrive through `/v1/play/{id}/more`.
    public var more: Bool
    /// The next episode in the server's order, across seasons. Absent on the last one.
    public var nextEpisode: EpisodeRef?
    public var playId: String
    /// Where to start.
    public var startAtMs: Int
    public var subtitleDefault: String?

    enum CodingKeys: String, CodingKey {
        case ageCard = "age_card"
        case attempts = "attempts"
        case audioDefault = "audio_default"
        case autoplayNext = "autoplay_next"
        case dropped = "dropped"
        case episode = "episode"
        case more = "more"
        case nextEpisode = "next_episode"
        case playId = "play_id"
        case startAtMs = "start_at_ms"
        case subtitleDefault = "subtitle_default"
    }

    public init(ageCard: AgeCard? = nil, attempts: [Attempt], audioDefault: String? = nil, autoplayNext: Bool? = nil, dropped: Int, episode: EpisodeRef? = nil, more: Bool, nextEpisode: EpisodeRef? = nil, playId: String, startAtMs: Int, subtitleDefault: String? = nil) {
        self.ageCard = ageCard
        self.attempts = attempts
        self.audioDefault = audioDefault
        self.autoplayNext = autoplayNext
        self.dropped = dropped
        self.episode = episode
        self.more = more
        self.nextEpisode = nextEpisode
        self.playId = playId
        self.startAtMs = startAtMs
        self.subtitleDefault = subtitleDefault
    }
}

/// One thing that happened during play.
public struct PlayEvent: Codable, Equatable, Sendable {
    public var atMs: Int
    public var attempt: String?
    public var failure: ErrorClass?
    public var firstFrameMs: Int?
    public var host: String?
    public var name: PlayEventName
    public var rung: CoreMode?

    enum CodingKeys: String, CodingKey {
        case atMs = "at_ms"
        case attempt = "attempt"
        case failure = "failure"
        case firstFrameMs = "first_frame_ms"
        case host = "host"
        case name = "name"
        case rung = "rung"
    }

    public init(atMs: Int, attempt: String? = nil, failure: ErrorClass? = nil, firstFrameMs: Int? = nil, host: String? = nil, name: PlayEventName, rung: CoreMode? = nil) {
        self.atMs = atMs
        self.attempt = attempt
        self.failure = failure
        self.firstFrameMs = firstFrameMs
        self.host = host
        self.name = name
        self.rung = rung
    }
}

/// What a play report says happened.
public struct PlayEventName: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let firstFrame = PlayEventName(rawValue: "first_frame")
    public static let rebuffer = PlayEventName(rawValue: "rebuffer")
    public static let failure = PlayEventName(rawValue: "failure")
    public static let ended = PlayEventName(rawValue: "ended")
}

/// `/v1/play/{id}/events`.
public struct PlayEvents: Codable, Equatable, Sendable {
    public var events: [PlayEvent]

    enum CodingKeys: String, CodingKey {
        case events = "events"
    }

    public init(events: [PlayEvent]) {
        self.events = events
    }
}

/// Ask to play a title.
public struct PlayRequest: Codable, Equatable, Sendable {
    /// Absent for a film. A series without one plays where this profile is in it, and the answer names the episode.
    public var episode: EpisodeRef?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case title = "title"
    }

    public init(episode: EpisodeRef? = nil, title: TitleKey) {
        self.episode = episode
        self.title = title
    }
}

/// Where the play session stands.
public struct PlayState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let resolving = PlayState(rawValue: "resolving")
    public static let starting = PlayState(rawValue: "starting")
    public static let playing = PlayState(rawValue: "playing")
    public static let paused = PlayState(rawValue: "paused")
    public static let stalled = PlayState(rawValue: "stalled")
    public static let switching = PlayState(rawValue: "switching")
    public static let ended = PlayState(rawValue: "ended")
    public static let failed = PlayState(rawValue: "failed")
}

/// Play session state for screens.
public struct PlayView: Codable, Equatable, Sendable {
    /// Currently selected sidecar subtitle file id (from `subtitles`), cycled by `NextSubtitleFile`.
    public var activeSubtitleFile: String?
    public var attempt: String?
    /// Server play id for direct downloads when the active attempt needs no request headers.
    public var downloadPlayId: String?
    public var episode: EpisodeRef?
    /// Absent on the last episode, so no screen offers one that does not exist.
    public var nextEpisode: EpisodeRef?
    /// Playback speed as a percentage of normal speed; absent when 100 (1.0x).
    public var ratePercent: Int?
    public var state: PlayState
    /// Several episodes started by themselves with nobody touching anything, so the next one waits until the viewer says they are still there.
    public var stillAsking: Bool?
    /// Sidecar subtitle files discovered from `/v1/subtitles` for this title/episode.
    public var subtitles: SubtitleList?
    public var title: TitleKey
    public var windows: [TimeWindow]?

    enum CodingKeys: String, CodingKey {
        case activeSubtitleFile = "active_subtitle_file"
        case attempt = "attempt"
        case downloadPlayId = "download_play_id"
        case episode = "episode"
        case nextEpisode = "next_episode"
        case ratePercent = "rate_percent"
        case state = "state"
        case stillAsking = "still_asking"
        case subtitles = "subtitles"
        case title = "title"
        case windows = "windows"
    }

    public init(activeSubtitleFile: String? = nil, attempt: String? = nil, downloadPlayId: String? = nil, episode: EpisodeRef? = nil, nextEpisode: EpisodeRef? = nil, ratePercent: Int? = nil, state: PlayState, stillAsking: Bool? = nil, subtitles: SubtitleList? = nil, title: TitleKey, windows: [TimeWindow]? = nil) {
        self.activeSubtitleFile = activeSubtitleFile
        self.attempt = attempt
        self.downloadPlayId = downloadPlayId
        self.episode = episode
        self.nextEpisode = nextEpisode
        self.ratePercent = ratePercent
        self.state = state
        self.stillAsking = stillAsking
        self.subtitles = subtitles
        self.title = title
        self.windows = windows
    }
}

/// Why a playback position command was emitted.
public struct PositionIntent: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let progress = PositionIntent(rawValue: "progress")
    public static let seek = PositionIntent(rawValue: "seek")
    public static let restart = PositionIntent(rawValue: "restart")
}

/// One profile.
public struct Profile: Codable, Equatable, Sendable {
    public var avatar: String?
    public var hasPin: Bool
    public var id: String
    public var kids: Bool
    /// A language code from `/v1/languages`, absent until one is chosen.
    public var language: String?
    public var main: Bool
    public var name: String

    enum CodingKeys: String, CodingKey {
        case avatar = "avatar"
        case hasPin = "has_pin"
        case id = "id"
        case kids = "kids"
        case language = "language"
        case main = "main"
        case name = "name"
    }

    public init(avatar: String? = nil, hasPin: Bool, id: String, kids: Bool, language: String? = nil, main: Bool, name: String) {
        self.avatar = avatar
        self.hasPin = hasPin
        self.id = id
        self.kids = kids
        self.language = language
        self.main = main
        self.name = name
    }
}

public struct ProfileCreate: Codable, Equatable, Sendable {
    public var kids: Bool?
    public var name: String

    enum CodingKeys: String, CodingKey {
        case kids = "kids"
        case name = "name"
    }

    public init(kids: Bool? = nil, name: String) {
        self.kids = kids
        self.name = name
    }
}

public struct ProfileEnter: Codable, Equatable, Sendable {
    public var pin: String?

    enum CodingKeys: String, CodingKey {
        case pin = "pin"
    }

    public init(pin: String? = nil) {
        self.pin = pin
    }
}

/// The profile answer names its home, so the core can map it to a target.
public struct ProfileEntered: Codable, Equatable, Sendable {
    public var home: ScreenName
    public var profile: Profile

    enum CodingKeys: String, CodingKey {
        case home = "home"
        case profile = "profile"
    }

    public init(home: ScreenName, profile: Profile) {
        self.home = home
        self.profile = profile
    }
}

/// Titles shown over the profile chooser before anyone has chosen a profile, at most three, in order. Chosen for the whole account: never above the most open tier among its profiles.
public struct ProfileGate: Codable, Equatable, Sendable {
    public var titles: [GateTitle]
    /// Seconds this answer stays good.
    public var ttlS: Int

    enum CodingKeys: String, CodingKey {
        case titles = "titles"
        case ttlS = "ttl_s"
    }

    public init(titles: [GateTitle], ttlS: Int) {
        self.titles = titles
        self.ttlS = ttlS
    }
}

/// Needs a step up. Never reachable through a queued command.
public struct ProfileLimits: Codable, Equatable, Sendable {
    public var ageRating: String
    public var blockedTitles: [String]

    enum CodingKeys: String, CodingKey {
        case ageRating = "age_rating"
        case blockedTitles = "blocked_titles"
    }

    public init(ageRating: String, blockedTitles: [String]) {
        self.ageRating = ageRating
        self.blockedTitles = blockedTitles
    }
}

public struct ProfileList: Codable, Equatable, Sendable {
    /// The profile this session is in, as the server has it. Absent when it is in none.
    public var active: String?
    public var profiles: [Profile]

    enum CodingKeys: String, CodingKey {
        case active = "active"
        case profiles = "profiles"
    }

    public init(active: String? = nil, profiles: [Profile]) {
        self.active = active
        self.profiles = profiles
    }
}

public struct ProfileSettings: Codable, Equatable, Sendable {
    public var audioLanguage: String?
    public var autoplayNext: Bool
    public var autoplayPreviews: Bool
    public var gender: String?
    public var handle: String?
    public var subtitleLanguage: String?
    public var subtitleStyle: [String: String]?
    public var uiLanguage: String?

    enum CodingKeys: String, CodingKey {
        case audioLanguage = "audio_language"
        case autoplayNext = "autoplay_next"
        case autoplayPreviews = "autoplay_previews"
        case gender = "gender"
        case handle = "handle"
        case subtitleLanguage = "subtitle_language"
        case subtitleStyle = "subtitle_style"
        case uiLanguage = "ui_language"
    }

    public init(audioLanguage: String? = nil, autoplayNext: Bool, autoplayPreviews: Bool, gender: String? = nil, handle: String? = nil, subtitleLanguage: String? = nil, subtitleStyle: [String: String]? = nil, uiLanguage: String? = nil) {
        self.audioLanguage = audioLanguage
        self.autoplayNext = autoplayNext
        self.autoplayPreviews = autoplayPreviews
        self.gender = gender
        self.handle = handle
        self.subtitleLanguage = subtitleLanguage
        self.subtitleStyle = subtitleStyle
        self.uiLanguage = uiLanguage
    }
}

public struct ProfileTransfer: Codable, Equatable, Sendable {
    public var toAccountEmail: String

    enum CodingKeys: String, CodingKey {
        case toAccountEmail = "to_account_email"
    }

    public init(toAccountEmail: String) {
        self.toAccountEmail = toAccountEmail
    }
}

public struct ProfileUpdate: Codable, Equatable, Sendable {
    public var avatar: String?
    public var kids: Bool?
    public var language: String?
    public var name: String?

    enum CodingKeys: String, CodingKey {
        case avatar = "avatar"
        case kids = "kids"
        case language = "language"
        case name = "name"
    }

    public init(avatar: String? = nil, kids: Bool? = nil, language: String? = nil, name: String? = nil) {
        self.avatar = avatar
        self.kids = kids
        self.language = language
        self.name = name
    }
}

/// A position, key by title and episode.
public struct ProgressState: Codable, Equatable, Sendable {
    public var changedAtMs: Int
    public var completed: Bool
    public var durationS: Int
    public var episode: EpisodeRef?
    public var hidden: Bool
    public var positionS: Int
    public var title: TitleKey
    public var version: Int

    enum CodingKeys: String, CodingKey {
        case changedAtMs = "changed_at_ms"
        case completed = "completed"
        case durationS = "duration_s"
        case episode = "episode"
        case hidden = "hidden"
        case positionS = "position_s"
        case title = "title"
        case version = "version"
    }

    public init(changedAtMs: Int, completed: Bool, durationS: Int, episode: EpisodeRef? = nil, hidden: Bool, positionS: Int, title: TitleKey, version: Int) {
        self.changedAtMs = changedAtMs
        self.completed = completed
        self.durationS = durationS
        self.episode = episode
        self.hidden = hidden
        self.positionS = positionS
        self.title = title
        self.version = version
    }
}

/// Titles a visitor may look at before signing in, most watched first. A series also carries pictures of its first episodes, so a television can show the title as a slideshow.
public struct PublicTitles: Codable, Equatable, Sendable {
    public var titles: [TitleDetail]

    enum CodingKeys: String, CodingKey {
        case titles = "titles"
    }

    public init(titles: [TitleDetail]) {
        self.titles = titles
    }
}

/// Rating words on the wire. Screens use the words like, love and dislike.
public struct Rating: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let down = Rating(rawValue: "down")
    public static let up = Rating(rawValue: "up")
    public static let love = Rating(rawValue: "love")
}

/// Rating state of a title, versioned apart from its list state.
public struct RatingState: Codable, Equatable, Sendable {
    public var changedAtMs: Int
    /// Absent when no rating is set.
    public var rating: Rating?
    public var version: Int

    enum CodingKeys: String, CodingKey {
        case changedAtMs = "changed_at_ms"
        case rating = "rating"
        case version = "version"
    }

    public init(changedAtMs: Int, rating: Rating? = nil, version: Int) {
        self.changedAtMs = changedAtMs
        self.rating = rating
        self.version = version
    }
}

/// `/v1/ready`, for outside checks.
public struct Ready: Codable, Equatable, Sendable {
    public var build: String
    public var dataAgeS: Int
    public var dataHash: String
    public var finder: ServiceState
    public var index: ServiceState

    enum CodingKeys: String, CodingKey {
        case build = "build"
        case dataAgeS = "data_age_s"
        case dataHash = "data_hash"
        case finder = "finder"
        case index = "index"
    }

    public init(build: String, dataAgeS: Int, dataHash: String, finder: ServiceState, index: ServiceState) {
        self.build = build
        self.dataAgeS = dataAgeS
        self.dataHash = dataHash
        self.finder = finder
        self.index = index
    }
}

public struct RecoveryFinish: Codable, Equatable, Sendable {
    public var code: String
    public var email: String
    public var newPassword: String

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case email = "email"
        case newPassword = "new_password"
    }

    public init(code: String, email: String, newPassword: String) {
        self.code = code
        self.email = email
        self.newPassword = newPassword
    }
}

public struct RecoveryStart: Codable, Equatable, Sendable {
    public var email: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
    }

    public init(email: String) {
        self.email = email
    }
}

public struct RefreshRequest: Codable, Equatable, Sendable {
    public var refreshToken: String

    enum CodingKeys: String, CodingKey {
        case refreshToken = "refresh_token"
    }

    public init(refreshToken: String) {
        self.refreshToken = refreshToken
    }
}

/// Events after which a screen should be read again.
public struct RefreshTrigger: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let focus = RefreshTrigger(rawValue: "focus")
    public static let signIn = RefreshTrigger(rawValue: "sign_in")
    public static let profileChange = RefreshTrigger(rawValue: "profile_change")
    public static let listChange = RefreshTrigger(rawValue: "list_change")
    public static let historyChange = RefreshTrigger(rawValue: "history_change")
}

/// `/v1/reports`.
public struct Report: Codable, Equatable, Sendable {
    public var build: String
    public var code: String
    public var detail: String?

    enum CodingKeys: String, CodingKey {
        case build = "build"
        case code = "code"
        case detail = "detail"
    }

    public init(build: String, code: String, detail: String? = nil) {
        self.build = build
        self.code = code
        self.detail = detail
    }
}

/// Where play picks up: the episode of a series, and 0 for one not started yet.
public struct Resume: Codable, Equatable, Sendable {
    public var episode: EpisodeRef?
    public var positionS: Int

    enum CodingKeys: String, CodingKey {
        case episode = "episode"
        case positionS = "position_s"
    }

    public init(episode: EpisodeRef? = nil, positionS: Int) {
        self.episode = episode
        self.positionS = positionS
    }
}

/// A staged rollout. The bucket comes from the household, so a home moves together.
public struct Rollout: Codable, Equatable, Sendable {
    public var name: String
    public var percent: Int

    enum CodingKeys: String, CodingKey {
        case name = "name"
        case percent = "percent"
    }

    public init(name: String, percent: Int) {
        self.name = name
        self.percent = percent
    }
}

/// What an address opens.
public struct RouteTarget: Codable, Equatable, Sendable {
    /// The code an approve address carried, as it stood in the address.
    public var code: String?
    public var episode: EpisodeRef?
    /// The genre, for the genre screen.
    public var genre: String?
    /// A safe address to return to after sign in.
    public var next: String?
    public var screen: ScreenName?
    public var target: Target
    public var title: TitleKey?

    enum CodingKeys: String, CodingKey {
        case code = "code"
        case episode = "episode"
        case genre = "genre"
        case next = "next"
        case screen = "screen"
        case target = "target"
        case title = "title"
    }

    public init(code: String? = nil, episode: EpisodeRef? = nil, genre: String? = nil, next: String? = nil, screen: ScreenName? = nil, target: Target, title: TitleKey? = nil) {
        self.code = code
        self.episode = episode
        self.genre = genre
        self.next = next
        self.screen = screen
        self.target = target
        self.title = title
    }
}

/// A built page.
public struct Screen: Codable, Equatable, Sendable {
    /// Reads more sections through `/v1/more/{cursor}`.
    public var cursor: Cursor?
    public var name: ScreenName
    public var refreshOn: [RefreshTrigger]?
    public var sections: [Section]
    /// Seconds this answer stays good.
    public var ttlS: Int

    enum CodingKeys: String, CodingKey {
        case cursor = "cursor"
        case name = "name"
        case refreshOn = "refresh_on"
        case sections = "sections"
        case ttlS = "ttl_s"
    }

    public init(cursor: Cursor? = nil, name: ScreenName, refreshOn: [RefreshTrigger]? = nil, sections: [Section], ttlS: Int) {
        self.cursor = cursor
        self.name = name
        self.refreshOn = refreshOn
        self.sections = sections
        self.ttlS = ttlS
    }
}

/// A page body handed to a screen. It stands in for the answer to an http effect whose body was going to the screen.
public struct ScreenBody: Codable, Equatable, Sendable {
    public var body: String
    /// Id of the http effect this answers.
    public var request: String
    /// True when this copy is past its ttl and was kept for when the network is gone.
    public var stale: Bool?

    enum CodingKeys: String, CodingKey {
        case body = "body"
        case request = "request"
        case stale = "stale"
    }

    public init(body: String, request: String, stale: Bool? = nil) {
        self.body = body
        self.request = request
        self.stale = stale
    }
}

/// The screens the server builds.
public struct ScreenName: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let home = ScreenName(rawValue: "home")
    public static let films = ScreenName(rawValue: "films")
    public static let series = ScreenName(rawValue: "series")
    public static let genre = ScreenName(rawValue: "genre")
    public static let new = ScreenName(rawValue: "new")
    public static let myList = ScreenName(rawValue: "my-list")
    public static let kids = ScreenName(rawValue: "kids")
    public static let search = ScreenName(rawValue: "search")
    public static let notifications = ScreenName(rawValue: "notifications")
    public static let activity = ScreenName(rawValue: "activity")
    public static let games = ScreenName(rawValue: "games")
    public static let clips = ScreenName(rawValue: "clips")
    public static let language = ScreenName(rawValue: "language")
    public static let mine = ScreenName(rawValue: "mine")
    public static let help = ScreenName(rawValue: "help")
    public static let settings = ScreenName(rawValue: "settings")
}

/// One season with its episodes.
public struct Season: Codable, Equatable, Sendable {
    public var episodes: [Episode]
    public var name: String?
    public var number: Int

    enum CodingKeys: String, CodingKey {
        case episodes = "episodes"
        case name = "name"
        case number = "number"
    }

    public init(episodes: [Episode], name: String? = nil, number: Int) {
        self.episodes = episodes
        self.name = name
        self.number = number
    }
}

/// A season named on a title page.
public struct SeasonSummary: Codable, Equatable, Sendable {
    public var episodeCount: Int
    public var number: Int

    enum CodingKeys: String, CodingKey {
        case episodeCount = "episode_count"
        case number = "number"
    }

    public init(episodeCount: Int, number: Int) {
        self.episodeCount = episodeCount
        self.number = number
    }
}

/// Secret operations.
public struct SecretOp: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let get = SecretOp(rawValue: "get")
    public static let put = SecretOp(rawValue: "put")
    public static let delete = SecretOp(rawValue: "delete")
}

/// One row, hero, grid or notice of a screen.
public struct Section: Codable, Equatable, Sendable {
    /// Reads more of this section through `/v1/more/{cursor}`.
    public var cursor: Cursor?
    public var id: String
    public var kind: SectionKind
    public var notice: Notice?
    public var tiles: [Tile]?
    /// Translated title.
    public var title: String?

    enum CodingKeys: String, CodingKey {
        case cursor = "cursor"
        case id = "id"
        case kind = "kind"
        case notice = "notice"
        case tiles = "tiles"
        case title = "title"
    }

    public init(cursor: Cursor? = nil, id: String, kind: SectionKind, notice: Notice? = nil, tiles: [Tile]? = nil, title: String? = nil) {
        self.cursor = cursor
        self.id = id
        self.kind = kind
        self.notice = notice
        self.tiles = tiles
        self.title = title
    }
}

/// Section kinds. A kind this build does not draw falls back to a plain row.
public struct SectionKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let hero = SectionKind(rawValue: "hero")
    public static let row = SectionKind(rawValue: "row")
    public static let ranked = SectionKind(rawValue: "ranked")
    public static let `continue` = SectionKind(rawValue: "continue")
    public static let grid = SectionKind(rawValue: "grid")
    public static let notice = SectionKind(rawValue: "notice")
}

/// State of a part of the service.
public struct ServiceState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let ready = ServiceState(rawValue: "ready")
    public static let degraded = ServiceState(rawValue: "degraded")
    public static let down = ServiceState(rawValue: "down")
}

/// Where sign in stands.
public struct SessionState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let starting = SessionState(rawValue: "starting")
    public static let signedOut = SessionState(rawValue: "signed_out")
    public static let signedIn = SessionState(rawValue: "signed_in")
}

/// Sign in state for screens. Tokens never appear here.
public struct SessionView: Codable, Equatable, Sendable {
    public var email: String?
    public var ended: EndReason?
    public var expiresAtMs: Int?
    public var profile: String?
    /// Opaque scope of this account and profile, the same value http effects carry.
    public var scope: String?
    public var state: SessionState
    public var userId: String?

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case ended = "ended"
        case expiresAtMs = "expires_at_ms"
        case profile = "profile"
        case scope = "scope"
        case state = "state"
        case userId = "user_id"
    }

    public init(email: String? = nil, ended: EndReason? = nil, expiresAtMs: Int? = nil, profile: String? = nil, scope: String? = nil, state: SessionState, userId: String? = nil) {
        self.email = email
        self.ended = ended
        self.expiresAtMs = expiresAtMs
        self.profile = profile
        self.scope = scope
        self.state = state
        self.userId = userId
    }
}

/// Settings a queued command may change. Age rating and blocked titles are absent on purpose: they need a step up, so a queued write can never touch them.
public struct SettingKey: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let autoplayNext = SettingKey(rawValue: "autoplay_next")
    public static let autoplayPreviews = SettingKey(rawValue: "autoplay_previews")
    public static let audioLanguage = SettingKey(rawValue: "audio_language")
    public static let subtitleLanguage = SettingKey(rawValue: "subtitle_language")
    public static let subtitleStyle = SettingKey(rawValue: "subtitle_style")
    public static let uiLanguage = SettingKey(rawValue: "ui_language")
    public static let handle = SettingKey(rawValue: "handle")
    public static let gender = SettingKey(rawValue: "gender")
}

public struct SignOut: Codable, Equatable, Sendable {
    /// True ends every session of this account.
    public var everywhere: Bool

    enum CodingKeys: String, CodingKey {
        case everywhere = "everywhere"
    }

    public init(everywhere: Bool) {
        self.everywhere = everywhere
    }
}

public struct SignUp: Codable, Equatable, Sendable {
    public var email: String
    public var firstName: String
    public var lastName: String
    public var password: String

    enum CodingKeys: String, CodingKey {
        case email = "email"
        case firstName = "first_name"
        case lastName = "last_name"
        case password = "password"
    }

    public init(email: String, firstName: String, lastName: String, password: String) {
        self.email = email
        self.firstName = firstName
        self.lastName = lastName
        self.password = password
    }
}

/// Opaque tokens. `expires_in` is seconds, so no device clock decides anything.
public struct SignedIn: Codable, Equatable, Sendable {
    public var accessToken: String
    public var email: String
    public var expiresIn: Int
    public var refreshToken: String
    public var userId: String

    enum CodingKeys: String, CodingKey {
        case accessToken = "access_token"
        case email = "email"
        case expiresIn = "expires_in"
        case refreshToken = "refresh_token"
        case userId = "user_id"
    }

    public init(accessToken: String, email: String, expiresIn: Int, refreshToken: String, userId: String) {
        self.accessToken = accessToken
        self.email = email
        self.expiresIn = expiresIn
        self.refreshToken = refreshToken
        self.userId = userId
    }
}

/// Health of one source slot inside a finder.
public struct SlotHealth: Codable, Equatable, Sendable {
    public var consecutiveFailures: Int?
    public var name: String
    public var restingRemainingS: Int?
    public var state: ServiceState

    enum CodingKeys: String, CodingKey {
        case consecutiveFailures = "consecutive_failures"
        case name = "name"
        case restingRemainingS = "resting_remaining_s"
        case state = "state"
    }

    public init(consecutiveFailures: Int? = nil, name: String, restingRemainingS: Int? = nil, state: ServiceState) {
        self.consecutiveFailures = consecutiveFailures
        self.name = name
        self.restingRemainingS = restingRemainingS
        self.state = state
    }
}

/// Store operations. Only the offline layer uses store.
public struct StoreOp: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let get = StoreOp(rawValue: "get")
    public static let put = StoreOp(rawValue: "put")
    public static let delete = StoreOp(rawValue: "delete")
    public static let list = StoreOp(rawValue: "list")
}

/// `/v1/strings/{lang}`. Text holds the placeholders below.
public struct Strings: Codable, Equatable, Sendable {
    /// Which way this language runs. Absent from older servers, which only spoke left to right.
    public var dir: TextDirection?
    public var lang: String
    public var texts: [String: String]

    enum CodingKeys: String, CodingKey {
        case dir = "dir"
        case lang = "lang"
        case texts = "texts"
    }

    public init(dir: TextDirection? = nil, lang: String, texts: [String: String]) {
        self.dir = dir
        self.lang = lang
        self.texts = texts
    }
}

/// `/v1/subtitles/{file}`. The core checks `last_end_ms` against the driver's duration.
public struct SubtitleBody: Codable, Equatable, Sendable {
    public var cues: [Cue]
    public var lastEndMs: Int

    enum CodingKeys: String, CodingKey {
        case cues = "cues"
        case lastEndMs = "last_end_ms"
    }

    public init(cues: [Cue], lastEndMs: Int) {
        self.cues = cues
        self.lastEndMs = lastEndMs
    }
}

/// One subtitle file of a language, in the order to try.
public struct SubtitleFile: Codable, Equatable, Sendable {
    public var hearingImpaired: Bool?
    public var id: String

    enum CodingKeys: String, CodingKey {
        case hearingImpaired = "hearing_impaired"
        case id = "id"
    }

    public init(hearingImpaired: Bool? = nil, id: String) {
        self.hearingImpaired = hearingImpaired
        self.id = id
    }
}

/// One language.
public struct SubtitleLanguage: Codable, Equatable, Sendable {
    public var files: [SubtitleFile]
    public var label: String
    public var lang: String

    enum CodingKeys: String, CodingKey {
        case files = "files"
        case label = "label"
        case lang = "lang"
    }

    public init(files: [SubtitleFile], label: String, lang: String) {
        self.files = files
        self.label = label
        self.lang = lang
    }
}

/// `/v1/subtitles`.
public struct SubtitleList: Codable, Equatable, Sendable {
    public var languages: [SubtitleLanguage]

    enum CodingKeys: String, CodingKey {
        case languages = "languages"
    }

    public init(languages: [SubtitleLanguage]) {
        self.languages = languages
    }
}

/// Search suggestions.
public struct Suggestions: Codable, Equatable, Sendable {
    public var items: [String]

    enum CodingKeys: String, CodingKey {
        case items = "items"
    }

    public init(items: [String]) {
        self.items = items
    }
}

/// A semantic target. Each device maps it to one of its own screens.
public struct Target: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let start = Target(rawValue: "start")
    public static let signIn = Target(rawValue: "sign_in")
    public static let profiles = Target(rawValue: "profiles")
    public static let home = Target(rawValue: "home")
    public static let kidsHome = Target(rawValue: "kids_home")
    public static let screen = Target(rawValue: "screen")
    public static let title = Target(rawValue: "title")
    public static let watch = Target(rawValue: "watch")
    public static let notFound = Target(rawValue: "not_found")
    public static let wait = Target(rawValue: "wait")
    public static let upgrade = Target(rawValue: "upgrade")
    public static let activate = Target(rawValue: "activate")
}

/// Which way a language's lines run. The apps lay out, mirror and move focus by it; the player's timeline and the brand's art never turn.
public struct TextDirection: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let ltr = TextDirection(rawValue: "ltr")
    public static let rtl = TextDirection(rawValue: "rtl")
}

/// One title in a section.
public struct Tile: Codable, Equatable, Sendable {
    public var badges: [Badge]?
    /// The chosen artwork for wide cards, when the catalogue has one.
    public var card: CardArt?
    public var episode: EpisodeRef?
    public var images: [Image]?
    public var name: String
    /// Whole percent watched.
    public var percent: Int?
    public var tags: [String]?
    public var title: TitleKey

    enum CodingKeys: String, CodingKey {
        case badges = "badges"
        case card = "card"
        case episode = "episode"
        case images = "images"
        case name = "name"
        case percent = "percent"
        case tags = "tags"
        case title = "title"
    }

    public init(badges: [Badge]? = nil, card: CardArt? = nil, episode: EpisodeRef? = nil, images: [Image]? = nil, name: String, percent: Int? = nil, tags: [String]? = nil, title: TitleKey) {
        self.badges = badges
        self.card = card
        self.episode = episode
        self.images = images
        self.name = name
        self.percent = percent
        self.tags = tags
        self.title = title
    }
}

/// A span of a video the host compares to player time. Nothing ticks across the boundary.
public struct TimeWindow: Codable, Equatable, Sendable {
    public var endMs: Int
    public var kind: WindowKind
    /// Where a skip button moves to.
    public var seekToMs: Int?
    public var startMs: Int
    public var text: String?

    enum CodingKeys: String, CodingKey {
        case endMs = "end_ms"
        case kind = "kind"
        case seekToMs = "seek_to_ms"
        case startMs = "start_ms"
        case text = "text"
    }

    public init(endMs: Int, kind: WindowKind, seekToMs: Int? = nil, startMs: Int, text: String? = nil) {
        self.endMs = endMs
        self.kind = kind
        self.seekToMs = seekToMs
        self.startMs = startMs
        self.text = text
    }
}

/// Timer operations. A clear uses the id of the timer it clears.
public struct TimerOp: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let set = TimerOp(rawValue: "set")
    public static let clear = TimerOp(rawValue: "clear")
}

/// Facts of one title.
public struct TitleDetail: Codable, Equatable, Sendable {
    /// Absent when the title has no rating in either system.
    public var age: AgeMark?
    /// When this title becomes available to watch. Absent when already available.
    public var availableFrom: CalendarDay?
    /// The best known of its cast, in billing order.
    public var cast: [String]?
    public var genres: [String]?
    public var images: [Image]?
    /// True when this profile has saved the title.
    public var inList: Bool?
    /// A film's directors, or the creators of a series.
    public var madeBy: [String]?
    /// Hidden when empty.
    public var moreLikeThis: [Tile]?
    public var name: String
    public var overview: String?
    /// What this profile said about the title.
    public var rating: Rating?
    /// True when this profile set a reminder for when this title arrives.
    public var reminderSet: Bool?
    /// Where this profile left off. Absent when there is nothing to go back to.
    public var resume: Resume?
    public var runtimeMin: Int?
    public var seasons: [SeasonSummary]?
    public var title: TitleKey
    public var year: Int?

    enum CodingKeys: String, CodingKey {
        case age = "age"
        case availableFrom = "available_from"
        case cast = "cast"
        case genres = "genres"
        case images = "images"
        case inList = "in_list"
        case madeBy = "made_by"
        case moreLikeThis = "more_like_this"
        case name = "name"
        case overview = "overview"
        case rating = "rating"
        case reminderSet = "reminder_set"
        case resume = "resume"
        case runtimeMin = "runtime_min"
        case seasons = "seasons"
        case title = "title"
        case year = "year"
    }

    public init(age: AgeMark? = nil, availableFrom: CalendarDay? = nil, cast: [String]? = nil, genres: [String]? = nil, images: [Image]? = nil, inList: Bool? = nil, madeBy: [String]? = nil, moreLikeThis: [Tile]? = nil, name: String, overview: String? = nil, rating: Rating? = nil, reminderSet: Bool? = nil, resume: Resume? = nil, runtimeMin: Int? = nil, seasons: [SeasonSummary]? = nil, title: TitleKey, year: Int? = nil) {
        self.age = age
        self.availableFrom = availableFrom
        self.cast = cast
        self.genres = genres
        self.images = images
        self.inList = inList
        self.madeBy = madeBy
        self.moreLikeThis = moreLikeThis
        self.name = name
        self.overview = overview
        self.rating = rating
        self.reminderSet = reminderSet
        self.resume = resume
        self.runtimeMin = runtimeMin
        self.seasons = seasons
        self.title = title
        self.year = year
    }
}

/// movie:<id> or tv:<id>. A bare id does not parse.
public struct TitleKey: Codable, Hashable, Sendable {
    public let rawValue: String

    public init(_ rawValue: String) throws {
        guard rawValue.range(of: "^(movie|tv):(?:[1-9][0-9]{0,8}|1[0-9]{9}|20[0-9]{8}|21[0-3][0-9]{7}|214[0-6][0-9]{6}|2147[0-3][0-9]{5}|21474[0-7][0-9]{4}|214748[0-2][0-9]{3}|2147483[0-5][0-9]{2}|21474836[0-3][0-9]|214748364[0-7])$", options: .regularExpression) != nil else {
            throw ContractError.refused("TitleKey")
        }
        self.rawValue = rawValue
    }

    public init(from decoder: Decoder) throws {
        try self.init(try decoder.singleValueContainer().decode(String.self))
    }

    public func encode(to encoder: Encoder) throws {
        var single = encoder.singleValueContainer()
        try single.encode(rawValue)
    }
}

/// The two kinds of title. Closed on purpose: a new kind reaches old clients only through a dated transform, so a key always names a kind this build can open.
public struct TitleKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let movie = TitleKind(rawValue: "movie")
    public static let tv = TitleKind(rawValue: "tv")
}

/// One audio or text track, with the tag the manifest gave it.
public struct Track: Codable, Equatable, Sendable {
    public var id: String
    public var label: String?
    public var lang: String?
    /// True for the track playing now.
    public var selected: Bool?

    enum CodingKeys: String, CodingKey {
        case id = "id"
        case label = "label"
        case lang = "lang"
        case selected = "selected"
    }

    public init(id: String, label: String? = nil, lang: String? = nil, selected: Bool? = nil) {
        self.id = id
        self.label = label
        self.lang = lang
        self.selected = selected
    }
}

/// A file to fetch, from its grant.
public struct TransferFile: Codable, Equatable, Sendable {
    /// Wall time, ms since 1970, after which the file may not be played.
    public var expiresAtMs: Int
    /// SHA-256 digest as 64 lowercase hexadecimal characters.
    public var sha256: String
    public var totalBytes: Int
    public var url: String
    public var wifiOnly: Bool?

    enum CodingKeys: String, CodingKey {
        case expiresAtMs = "expires_at_ms"
        case sha256 = "sha256"
        case totalBytes = "total_bytes"
        case url = "url"
        case wifiOnly = "wifi_only"
    }

    public init(expiresAtMs: Int, sha256: String, totalBytes: Int, url: String, wifiOnly: Bool? = nil) {
        self.expiresAtMs = expiresAtMs
        self.sha256 = sha256
        self.totalBytes = totalBytes
        self.url = url
        self.wifiOnly = wifiOnly
    }
}

/// Transfer operations for the host. Files are fetched one after another, in the order their starts came. A start for a file that is whole takes its new end date and answers done. A pause keeps what has arrived.
public struct TransferOp: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let start = TransferOp(rawValue: "start")
    public static let pause = TransferOp(rawValue: "pause")
    public static let remove = TransferOp(rawValue: "remove")
}

/// What the host says of one transfer.
public struct TransferState: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let running = TransferState(rawValue: "running")
    public static let waitingWifi = TransferState(rawValue: "waiting_wifi")
    public static let waitingConnection = TransferState(rawValue: "waiting_connection")
    public static let done = TransferState(rawValue: "done")
    public static let noRoom = TransferState(rawValue: "no_room")
    public static let failed = TransferState(rawValue: "failed")
    public static let stale = TransferState(rawValue: "stale")
    public static let gone = TransferState(rawValue: "gone")
}

/// The wire dates a server answers. Never compared for equality.
public struct VersionRange: Codable, Equatable, Sendable {
    public var max: WireDate
    public var min: WireDate

    enum CodingKeys: String, CodingKey {
        case max = "max"
        case min = "min"
    }

    public init(max: WireDate, min: WireDate) {
        self.max = max
        self.min = min
    }
}

/// Changed screen state. A part that is absent did not change.
public struct View: Codable, Equatable, Sendable {
    public var account: AccountStepView?
    public var deviceSignIn: DeviceSignInView?
    public var downloads: DownloadsView?
    public var gate: GateView?
    /// The last hello read, so a screen takes limits and features from one place.
    public var hello: Hello?
    public var play: PlayView?
    /// The account's profiles, for the picker. No PIN is ever held here.
    public var profiles: ProfileList?
    public var route: RouteTarget?
    public var session: SessionView?

    enum CodingKeys: String, CodingKey {
        case account = "account"
        case deviceSignIn = "device_sign_in"
        case downloads = "downloads"
        case gate = "gate"
        case hello = "hello"
        case play = "play"
        case profiles = "profiles"
        case route = "route"
        case session = "session"
    }

    public init(account: AccountStepView? = nil, deviceSignIn: DeviceSignInView? = nil, downloads: DownloadsView? = nil, gate: GateView? = nil, hello: Hello? = nil, play: PlayView? = nil, profiles: ProfileList? = nil, route: RouteTarget? = nil, session: SessionView? = nil) {
        self.account = account
        self.deviceSignIn = deviceSignIn
        self.downloads = downloads
        self.gate = gate
        self.hello = hello
        self.play = play
        self.profiles = profiles
        self.route = route
        self.session = session
    }
}

/// Windows of time inside a video.
public struct WindowKind: RawRepresentable, Codable, Hashable, Sendable {
    public var rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public static let recap = WindowKind(rawValue: "recap")
    public static let intro = WindowKind(rawValue: "intro")
    public static let credits = WindowKind(rawValue: "credits")
    public static let ageCard = WindowKind(rawValue: "age_card")
    public static let cue = WindowKind(rawValue: "cue")
}

/// A wire date, YYYY-MM-DD.
public struct WireDate: Codable, Hashable, Sendable {
    public let rawValue: String

    public init(_ rawValue: String) throws {
        guard rawValue.range(of: "^[0-9]{4}-[0-9]{2}-[0-9]{2}$", options: .regularExpression) != nil else {
            throw ContractError.refused("WireDate")
        }
        self.rawValue = rawValue
    }

    public init(from decoder: Decoder) throws {
        try self.init(try decoder.singleValueContainer().decode(String.self))
    }

    public func encode(to encoder: Encoder) throws {
        var single = encoder.singleValueContainer()
        try single.encode(rawValue)
    }
}
