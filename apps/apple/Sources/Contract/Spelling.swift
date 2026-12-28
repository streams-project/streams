// The contract.v1 types as the screens already spell them (decision 82, D3). The types are generated
// from the protobuf schema by this package's plugin; this file only gives a few of them the names the
// Apple screens were written against, so a call site such as `.seek(ActionSeek(toMs: 0))` reads as
// it did and builds a contract.v1 message. Messages compare by value, so a test that compares an
// action it expects keeps working.
import Foundation

extension TitleKey {
    /// `movie:550` or `tv:1399`; anything else is refused, as the JSON contract refused it.
    public init(_ rawValue: String) throws {
        let parts = rawValue.split(separator: ":", maxSplits: 1).map(String.init)
        guard parts.count == 2, let id = UInt64(parts[1]), (1...UInt64(Int32.max)).contains(id) else {
            throw ContractError.refused("TitleKey")
        }
        switch parts[0] {
        case "movie": self.init(kind: .movie, id: id)
        case "tv": self.init(kind: .tv, id: id)
        default: throw ContractError.refused("TitleKey")
        }
    }

    public init(kind: TitleKind, id: UInt64) {
        self.init()
        self.kind = kind
        self.id = id
    }

    /// The key as the address bar and the screens write it.
    public var rawValue: String { "\(kind == .tv ? "tv" : "movie"):\(id)" }
}

/// A value the contract refuses, named by its type.
public enum ContractError: Error { case refused(String) }

extension Action {
    public static func signIn(_ arm: SignIn) -> Action { .with { $0.signIn = arm } }
    public static func sendCode(_ arm: SendCode) -> Action { .with { $0.sendCode = arm } }
    public static func signInCode(_ arm: SignInCode) -> Action { .with { $0.signInCode = arm } }
    public static func signUp(_ arm: SignUp) -> Action { .with { $0.signUp = arm } }
    public static func startRecovery(_ arm: StartRecovery) -> Action { .with { $0.startRecovery = arm } }
    public static func finishRecovery(_ arm: FinishRecovery) -> Action { .with { $0.finishRecovery = arm } }
    public static func confirm(_ arm: Confirm) -> Action { .with { $0.confirm = arm } }
    public static func approveDevice(_ arm: ApproveDevice) -> Action { .with { $0.approveDevice = arm } }
    public static func denyDevice(_ arm: DenyDevice) -> Action { .with { $0.denyDevice = arm } }
    public static func deviceSignIn(_ arm: DeviceSignIn) -> Action { .with { $0.deviceSignIn = arm } }
    public static func deviceSignInStop(_ arm: DeviceSignInStop) -> Action { .with { $0.deviceSignInStop = arm } }
    public static func signOut(_ arm: SignOut) -> Action { .with { $0.signOut = arm } }
    public static func enterProfile(_ arm: EnterProfile) -> Action { .with { $0.enterProfile = arm } }
    public static func play(_ arm: Play) -> Action { .with { $0.play = arm } }
    public static func pause(_ arm: Pause) -> Action { .with { $0.pause = arm } }
    public static func unpause(_ arm: Unpause) -> Action { .with { $0.unpause = arm } }
    public static func seek(_ arm: Seek) -> Action { .with { $0.seek = arm } }
    public static func selectAudio(_ arm: SelectAudio) -> Action { .with { $0.selectAudio = arm } }
    public static func selectText(_ arm: SelectText) -> Action { .with { $0.selectText = arm } }
    public static func nextSubtitleFile(_ arm: NextSubtitleFile) -> Action { .with { $0.nextSubtitleFile = arm } }
    public static func setRate(_ arm: SetRate) -> Action { .with { $0.setRate = arm } }
    public static func stop(_ arm: Stop) -> Action { .with { $0.stop = arm } }
    public static func command(_ arm: CommandAction) -> Action { .with { $0.command = arm } }
}

public func ActionSignIn(email: String, password: String) -> Action.SignIn {
    .with { $0.email = email; $0.password = password }
}

public func ActionSendCode(email: String) -> Action.SendCode {
    .with { $0.email = email }
}

public func ActionSignInCode(email: String, code: String) -> Action.SignInCode {
    .with { $0.email = email; $0.code = code }
}

public func ActionSignUp(email: String, password: String, name: String) -> Action.SignUp {
    .with { $0.email = email; $0.password = password; $0.name = name }
}

public func ActionStartRecovery(email: String) -> Action.StartRecovery {
    .with { $0.email = email }
}

public func ActionFinishRecovery(email: String, code: String, newPassword: String) -> Action.FinishRecovery {
    .with { $0.email = email; $0.code = code; $0.newPassword = newPassword }
}

public func ActionConfirm(password: String) -> Action.Confirm { .with { $0.password = password } }
public func ActionConfirm(code: String) -> Action.Confirm { .with { $0.code = code } }
public func ActionApproveDevice(userCode: String) -> Action.ApproveDevice { .with { $0.userCode = userCode } }
public func ActionDenyDevice(userCode: String) -> Action.DenyDevice { .with { $0.userCode = userCode } }

public func ActionDeviceSignIn(deviceName: String) -> Action.DeviceSignIn { .with { $0.deviceName = deviceName } }
public func ActionDeviceSignInStop() -> Action.DeviceSignInStop { .init() }

public func ActionSignOut(everywhere: Bool) -> Action.SignOut { .with { $0.everywhere = everywhere } }

public func ActionEnterProfile(pin: String? = nil, profile: String) -> Action.EnterProfile {
    .with {
        $0.profile = profile
        if let pin { $0.pin = pin }
    }
}

public func ActionPlay(episode: EpisodeRef? = nil, title: TitleKey) -> Action.Play {
    .with {
        $0.title = title
        if let episode { $0.episode = episode }
    }
}

public func ActionPause() -> Action.Pause { .init() }
public func ActionUnpause() -> Action.Unpause { .init() }
public func ActionStop() -> Action.Stop { .init() }
public func ActionSeek(toMs: Int) -> Action.Seek { .with { $0.toMs = UInt64(max(0, toMs)) } }
public func ActionSelectAudio(track: String) -> Action.SelectAudio { .with { $0.track = track } }

/// No track turns the subtitles off.
public func ActionSelectText(track: String? = nil) -> Action.SelectText {
    .with { if let track { $0.track = track } }
}

public func ActionNextSubtitleFile() -> Action.NextSubtitleFile { .init() }
public func ActionSetRate(percent: UInt32) -> Action.SetRate { .with { $0.percent = percent } }

public func ActionCommand(command: Command) -> Action.CommandAction { .with { $0.command = command } }

extension Command {
    public static func list(_ arm: List) -> Command { .with { $0.list = arm } }
    public static func rate(_ arm: Rate) -> Command { .with { $0.rate = arm } }
    public static func hide(_ arm: Hide) -> Command { .with { $0.hide = arm } }
    public static func clearHistory(_ arm: ClearHistory) -> Command { .with { $0.clearHistory_p = arm } }
    public static func setting(_ arm: Setting) -> Command { .with { $0.setting = arm } }
    public static func remind(_ arm: Remind) -> Command { .with { $0.remind = arm } }
}

public func CommandList(inList: Bool, title: TitleKey) -> Command.List { .with { $0.inList = inList; $0.title = title } }

/// No rating takes the rating away.
public func CommandRate(rating: Rating? = nil, title: TitleKey) -> Command.Rate {
    .with {
        $0.title = title
        if let rating { $0.rating = rating }
    }
}

public func CommandHide(title: TitleKey) -> Command.Hide { .with { $0.title = title } }
public func CommandClearHistory() -> Command.ClearHistory { .init() }
public func CommandSetting(key: SettingKey, value: String) -> Command.Setting { .with { $0.key = key; $0.value = value } }
public func CommandRemind(on: Bool, title: TitleKey) -> Command.Remind { .with { $0.on = on; $0.title = title } }

/// Where a list goes on: opaque to every client, a string on both wires.
public typealias Cursor = String

extension DriverCommand {
    public static func play(_ arm: Play) -> DriverCommand { .with { $0.play = arm } }
    public static func pause(_ arm: Pause) -> DriverCommand { .with { $0.pause = arm } }
    public static func seek(_ arm: Seek) -> DriverCommand { .with { $0.seek = arm } }
}

public func DriverCommandPlay() -> DriverCommand.Play { .init() }
public func DriverCommandPause() -> DriverCommand.Pause { .init() }
public func DriverCommandSeek(toMs: Int) -> DriverCommand.Seek { .with { $0.toMs = UInt64(max(0, toMs)) } }

extension CalendarDay {
    /// The day as `YYYY-MM-DD`, as the JSON contract wrote it; the wire holds it as one number.
    public var rawValue: String {
        String(format: "%04d-%02d-%02d", Int(ymd / 10_000), Int(ymd / 100 % 100), Int(ymd % 100))
    }

    /// A day read from `YYYY-MM-DD`; anything else is refused.
    public init(_ rawValue: String) throws {
        let digits = rawValue.filter(\.isNumber)
        guard rawValue.count == 10, digits.count == 8, let ymd = UInt64(digits) else {
            throw ContractError.refused("CalendarDay")
        }
        self.init()
        self.ymd = ymd
    }
}

// Initializers with the labels the screens and their tests were written against. Each builds the
// contract.v1 message; an argument left nil leaves the field absent, as the JSON contract did.

extension Image {
    public init(role: ImageRole, url: String, width: Int? = nil) {
        self.init()
        self.role = role
        self.url = url
        if let width { self.width = UInt32(width) }
    }
}

extension RouteTarget {
    public init(
        code: String? = nil, episode: EpisodeRef? = nil, genre: String? = nil, next: String? = nil,
        screen: ScreenName? = nil, target: Target, title: TitleKey? = nil
    ) {
        self.init()
        if let code { self.code = code }
        if let episode { self.episode = episode }
        if let genre { self.genre = genre }
        if let next { self.next = next }
        if let screen { self.screen = screen }
        self.target = target
        if let title { self.title = title }
    }
}

extension NavItem {
    public init(genre: String? = nil, id: String, label: String, screen: ScreenName) {
        self.init()
        if let genre { self.genre = genre }
        self.id = id
        self.label = label
        self.screen = screen
    }
}

extension Profile {
    public init(
        avatar: String? = nil, hasPin: Bool, id: String, kids: Bool, language: String? = nil, main: Bool,
        name: String
    ) {
        self.init()
        if let avatar { self.avatar = avatar }
        self.hasPin_p = hasPin
        self.id = id
        self.kids = kids
        if let language { self.language = language }
        self.main = main
        self.name = name
    }
}

extension Badge {
    public init(kind: BadgeKind, rank: Int? = nil) {
        self.init()
        self.kind = kind
        if let rank { self.rank = UInt32(rank) }
    }
}

extension Track {
    public init(id: String, label: String? = nil, lang: String? = nil, selected: Bool? = nil) {
        self.init()
        self.id = id
        if let label { self.label = label }
        if let lang { self.lang = lang }
        if let selected { self.selected = selected }
    }
}

extension Tile {
    public init(
        badges: [Badge]? = nil, episode: EpisodeRef? = nil, images: [Image]? = nil, name: String,
        percent: Int? = nil, tags: [String]? = nil, title: TitleKey
    ) {
        self.init()
        self.badges = badges ?? []
        if let episode { self.episode = episode }
        self.images = images ?? []
        self.name = name
        if let percent { self.percent = UInt32(percent) }
        self.tags = tags ?? []
        self.title = title
    }
}

extension Section {
    public init(
        cursor: Cursor? = nil, id: String, kind: SectionKind, notice: Notice? = nil, tiles: [Tile]? = nil,
        title: String? = nil
    ) {
        self.init()
        if let cursor { self.cursor = cursor }
        self.id = id
        self.kind = kind
        if let notice { self.notice = notice }
        self.tiles = tiles ?? []
        if let title { self.title = title }
    }
}

