// Generated from the contract. Do not edit.

extension AccountStep {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .signIn: return "sign_in"
        case .sendCode: return "send_code"
        case .signInCode: return "sign_in_code"
        case .signUp: return "sign_up"
        case .startRecovery: return "start_recovery"
        case .finishRecovery: return "finish_recovery"
        case .confirm: return "confirm"
        case .approveDevice: return "approve_device"
        case .denyDevice: return "deny_device"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "sign_in": self = .signIn
        case "send_code": self = .sendCode
        case "sign_in_code": self = .signInCode
        case "sign_up": self = .signUp
        case "start_recovery": self = .startRecovery
        case "finish_recovery": self = .finishRecovery
        case "confirm": self = .confirm
        case "approve_device": self = .approveDevice
        case "deny_device": self = .denyDevice
        default: return nil
        }
    }
}

extension AccountStepState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .sending: return "sending"
        case .done: return "done"
        case .idle: return "idle"
        case .failed: return "failed"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "sending": self = .sending
        case "done": self = .done
        case "idle": self = .idle
        case "failed": self = .failed
        default: return nil
        }
    }
}

extension AgeTone {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .green: return "green"
        case .yellow: return "yellow"
        case .orange: return "orange"
        case .pink: return "pink"
        case .red: return "red"
        case .darkRed: return "dark_red"
        case .blue: return "blue"
        case .grey: return "grey"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "green": self = .green
        case "yellow": self = .yellow
        case "orange": self = .orange
        case "pink": self = .pink
        case "red": self = .red
        case "dark_red": self = .darkRed
        case "blue": self = .blue
        case "grey": self = .grey
        default: return nil
        }
    }
}

extension AttemptKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .hls: return "hls"
        case .dash: return "dash"
        case .file: return "file"
        case .embed: return "embed"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "hls": self = .hls
        case "dash": self = .dash
        case "file": self = .file
        case "embed": self = .embed
        default: return nil
        }
    }
}

extension BadgeKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .ranked: return "ranked"
        case .new: return "new"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "ranked": self = .ranked
        case "new": self = .new
        default: return nil
        }
    }
}

extension BodyTarget {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .core: return "core"
        case .screen: return "screen"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "core": self = .core
        case "screen": self = .screen
        default: return nil
        }
    }
}

extension CacheScope {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .`private`: return "private"
        case .shared: return "shared"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "private": self = .`private`
        case "shared": self = .shared
        default: return nil
        }
    }
}

extension CoreMode {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .local: return "local"
        case .hosted: return "hosted"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "local": self = .local
        case "hosted": self = .hosted
        default: return nil
        }
    }
}

extension DeviceClass {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .web: return "web"
        case .phone: return "phone"
        case .tablet: return "tablet"
        case .desktop: return "desktop"
        case .tv: return "tv"
        case .box: return "box"
        case .car: return "car"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "web": self = .web
        case "phone": self = .phone
        case "tablet": self = .tablet
        case "desktop": self = .desktop
        case "tv": self = .tv
        case "box": self = .box
        case "car": self = .car
        default: return nil
        }
    }
}

extension DevicePoll {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .authorizationPending: return "authorization_pending"
        case .slowDown: return "slow_down"
        case .accessDenied: return "access_denied"
        case .expiredToken: return "expired_token"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "authorization_pending": self = .authorizationPending
        case "slow_down": self = .slowDown
        case "access_denied": self = .accessDenied
        case "expired_token": self = .expiredToken
        default: return nil
        }
    }
}

extension DeviceSignInState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .idle: return "idle"
        case .waiting: return "waiting"
        case .denied: return "denied"
        case .expired: return "expired"
        case .off: return "off"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "idle": self = .idle
        case "waiting": self = .waiting
        case "denied": self = .denied
        case "expired": self = .expired
        case "off": self = .off
        default: return nil
        }
    }
}

extension DownloadOp {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .add: return "add"
        case .pause: return "pause"
        case .resume: return "resume"
        case .remove: return "remove"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "add": self = .add
        case "pause": self = .pause
        case "resume": self = .resume
        case "remove": self = .remove
        default: return nil
        }
    }
}

extension DownloadState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .queued: return "queued"
        case .running: return "running"
        case .paused: return "paused"
        case .waitingWifi: return "waiting_wifi"
        case .waitingConnection: return "waiting_connection"
        case .failed: return "failed"
        case .done: return "done"
        case .expired: return "expired"
        case .noRoom: return "no_room"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "queued": self = .queued
        case "running": self = .running
        case "paused": self = .paused
        case "waiting_wifi": self = .waitingWifi
        case "waiting_connection": self = .waitingConnection
        case "failed": self = .failed
        case "done": self = .done
        case "expired": self = .expired
        case "no_room": self = .noRoom
        default: return nil
        }
    }
}

extension EndReason {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .signedOut: return "signed_out"
        case .everywhere: return "everywhere"
        case .refused: return "refused"
        case .elsewhere: return "elsewhere"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "signed_out": self = .signedOut
        case "everywhere": self = .everywhere
        case "refused": self = .refused
        case "elsewhere": self = .elsewhere
        default: return nil
        }
    }
}

extension ErrorClass {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .network: return "network"
        case .manifest: return "manifest"
        case .segment: return "segment"
        case .decode: return "decode"
        case .key: return "key"
        case .format: return "format"
        case .refused: return "refused"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "network": self = .network
        case "manifest": self = .manifest
        case "segment": self = .segment
        case "decode": self = .decode
        case "key": self = .key
        case "format": self = .format
        case "refused": self = .refused
        default: return nil
        }
    }
}

extension ErrorCode {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .badRequest: return "bad_request"
        case .unauthorized: return "unauthorized"
        case .sessionEnded: return "session_ended"
        case .profileRequired: return "profile_required"
        case .pinRequired: return "pin_required"
        case .stepUpRequired: return "step_up_required"
        case .refused: return "refused"
        case .notFound: return "not_found"
        case .noLongerAvailable: return "no_longer_available"
        case .conflict: return "conflict"
        case .rateLimited: return "rate_limited"
        case .overloaded: return "overloaded"
        case .deadlineExceeded: return "deadline_exceeded"
        case .upgradeRequired: return "upgrade_required"
        case .unsupported: return "unsupported"
        case .noSource: return "no_source"
        case .clockWrong: return "clock_wrong"
        case .`internal`: return "internal"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "bad_request": self = .badRequest
        case "unauthorized": self = .unauthorized
        case "session_ended": self = .sessionEnded
        case "profile_required": self = .profileRequired
        case "pin_required": self = .pinRequired
        case "step_up_required": self = .stepUpRequired
        case "refused": self = .refused
        case "not_found": self = .notFound
        case "no_longer_available": self = .noLongerAvailable
        case "conflict": self = .conflict
        case "rate_limited": self = .rateLimited
        case "overloaded": self = .overloaded
        case "deadline_exceeded": self = .deadlineExceeded
        case "upgrade_required": self = .upgradeRequired
        case "unsupported": self = .unsupported
        case "no_source": self = .noSource
        case "clock_wrong": self = .clockWrong
        case "internal": self = .`internal`
        default: return nil
        }
    }
}

extension FeedbackEvent {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .click: return "click"
        case .start: return "start"
        case .complete: return "complete"
        case .like: return "like"
        case .skip: return "skip"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "click": self = .click
        case "start": self = .start
        case "complete": self = .complete
        case "like": self = .like
        case "skip": self = .skip
        default: return nil
        }
    }
}

extension FindOutcome {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .found: return "found"
        case .partial: return "partial"
        case .notFound: return "not_found"
        case .pending: return "pending"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "found": self = .found
        case "partial": self = .partial
        case "not_found": self = .notFound
        case "pending": self = .pending
        default: return nil
        }
    }
}

extension Form {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .phone: return "phone"
        case .tablet: return "tablet"
        case .desktop: return "desktop"
        case .tv: return "tv"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "phone": self = .phone
        case "tablet": self = .tablet
        case "desktop": self = .desktop
        case "tv": self = .tv
        default: return nil
        }
    }
}

extension GateLineKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .coming: return "coming"
        case .seasonsComing: return "seasons_coming"
        case .ranked: return "ranked"
        case .none: return "none"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "coming": self = .coming
        case "seasons_coming": self = .seasonsComing
        case "ranked": self = .ranked
        case "none": self = .none
        default: return nil
        }
    }
}

extension HelpBlockKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .paragraph: return "paragraph"
        case .heading: return "heading"
        case .steps: return "steps"
        case .list: return "list"
        case .note: return "note"
        case .tool: return "tool"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "paragraph": self = .paragraph
        case "heading": self = .heading
        case "steps": self = .steps
        case "list": self = .list
        case "note": self = .note
        case "tool": self = .tool
        default: return nil
        }
    }
}

extension HttpClass {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .command: return "command"
        case .cacheable: return "cacheable"
        case .plain: return "plain"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "command": self = .command
        case "cacheable": self = .cacheable
        case "plain": self = .plain
        default: return nil
        }
    }
}

extension HttpMethod {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .get: return "GET"
        case .post: return "POST"
        case .put: return "PUT"
        case .patch: return "PATCH"
        case .delete: return "DELETE"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "GET": self = .get
        case "POST": self = .post
        case "PUT": self = .put
        case "PATCH": self = .patch
        case "DELETE": self = .delete
        default: return nil
        }
    }
}

extension ImageRole {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .poster: return "poster"
        case .backdrop: return "backdrop"
        case .logo: return "logo"
        case .still: return "still"
        case .avatar: return "avatar"
        case .art: return "art"
        case .card: return "card"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "poster": self = .poster
        case "backdrop": self = .backdrop
        case "logo": self = .logo
        case "still": self = .still
        case "avatar": self = .avatar
        case "art": self = .art
        case "card": self = .card
        default: return nil
        }
    }
}

extension InputKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .touch: return "touch"
        case .pointer: return "pointer"
        case .keyboard: return "keyboard"
        case .remote: return "remote"
        case .gamepad: return "gamepad"
        case .rotary: return "rotary"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "touch": self = .touch
        case "pointer": self = .pointer
        case "keyboard": self = .keyboard
        case "remote": self = .remote
        case "gamepad": self = .gamepad
        case "rotary": self = .rotary
        default: return nil
        }
    }
}

extension KeySystem {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .widevine: return "widevine"
        case .playReady: return "play_ready"
        case .fairPlay: return "fair_play"
        case .clearKey: return "clear_key"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "widevine": self = .widevine
        case "play_ready": self = .playReady
        case "fair_play": self = .fairPlay
        case "clear_key": self = .clearKey
        default: return nil
        }
    }
}

extension LogLevel {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .debug: return "debug"
        case .info: return "info"
        case .warn: return "warn"
        case .error: return "error"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "debug": self = .debug
        case "info": self = .info
        case "warn": self = .warn
        case "error": self = .error
        default: return nil
        }
    }
}

extension NoAnswerReason {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .offline: return "offline"
        case .timeout: return "timeout"
        case .tls: return "tls"
        case .clockWrong: return "clock_wrong"
        case .cancelled: return "cancelled"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "offline": self = .offline
        case "timeout": self = .timeout
        case "tls": self = .tls
        case "clock_wrong": self = .clockWrong
        case "cancelled": self = .cancelled
        default: return nil
        }
    }
}

extension NoticeKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .newArrival: return "new_arrival"
        case .coming: return "coming"
        case .reminderLive: return "reminder_live"
        case .newSeason: return "new_season"
        case .newEpisode: return "new_episode"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "new_arrival": self = .newArrival
        case "coming": self = .coming
        case "reminder_live": self = .reminderLive
        case "new_season": self = .newSeason
        case "new_episode": self = .newEpisode
        default: return nil
        }
    }
}

extension Outcome {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .applied: return "applied"
        case .superseded: return "superseded"
        case .rejected: return "rejected"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "applied": self = .applied
        case "superseded": self = .superseded
        case "rejected": self = .rejected
        default: return nil
        }
    }
}

extension PlayEventName {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .firstFrame: return "first_frame"
        case .rebuffer: return "rebuffer"
        case .failure: return "failure"
        case .ended: return "ended"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "first_frame": self = .firstFrame
        case "rebuffer": self = .rebuffer
        case "failure": self = .failure
        case "ended": self = .ended
        default: return nil
        }
    }
}

extension PlayState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .resolving: return "resolving"
        case .starting: return "starting"
        case .playing: return "playing"
        case .paused: return "paused"
        case .stalled: return "stalled"
        case .switching: return "switching"
        case .ended: return "ended"
        case .failed: return "failed"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "resolving": self = .resolving
        case "starting": self = .starting
        case "playing": self = .playing
        case "paused": self = .paused
        case "stalled": self = .stalled
        case "switching": self = .switching
        case "ended": self = .ended
        case "failed": self = .failed
        default: return nil
        }
    }
}

extension PositionIntent {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .progress: return "progress"
        case .seek: return "seek"
        case .restart: return "restart"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "progress": self = .progress
        case "seek": self = .seek
        case "restart": self = .restart
        default: return nil
        }
    }
}

extension Rating {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .down: return "down"
        case .up: return "up"
        case .love: return "love"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "down": self = .down
        case "up": self = .up
        case "love": self = .love
        default: return nil
        }
    }
}

extension RefreshTrigger {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .focus: return "focus"
        case .signIn: return "sign_in"
        case .profileChange: return "profile_change"
        case .listChange: return "list_change"
        case .historyChange: return "history_change"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "focus": self = .focus
        case "sign_in": self = .signIn
        case "profile_change": self = .profileChange
        case "list_change": self = .listChange
        case "history_change": self = .historyChange
        default: return nil
        }
    }
}

extension ScreenName {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .home: return "home"
        case .films: return "films"
        case .series: return "series"
        case .genre: return "genre"
        case .new: return "new"
        case .myList: return "my-list"
        case .kids: return "kids"
        case .search: return "search"
        case .notifications: return "notifications"
        case .activity: return "activity"
        case .games: return "games"
        case .clips: return "clips"
        case .language: return "language"
        case .mine: return "mine"
        case .help: return "help"
        case .settings: return "settings"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "home": self = .home
        case "films": self = .films
        case "series": self = .series
        case "genre": self = .genre
        case "new": self = .new
        case "my-list": self = .myList
        case "kids": self = .kids
        case "search": self = .search
        case "notifications": self = .notifications
        case "activity": self = .activity
        case "games": self = .games
        case "clips": self = .clips
        case "language": self = .language
        case "mine": self = .mine
        case "help": self = .help
        case "settings": self = .settings
        default: return nil
        }
    }
}

extension SecretOp {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .get: return "get"
        case .put: return "put"
        case .delete: return "delete"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "get": self = .get
        case "put": self = .put
        case "delete": self = .delete
        default: return nil
        }
    }
}

extension SectionKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .hero: return "hero"
        case .row: return "row"
        case .ranked: return "ranked"
        case .`continue`: return "continue"
        case .grid: return "grid"
        case .notice: return "notice"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "hero": self = .hero
        case "row": self = .row
        case "ranked": self = .ranked
        case "continue": self = .`continue`
        case "grid": self = .grid
        case "notice": self = .notice
        default: return nil
        }
    }
}

extension ServiceState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .ready: return "ready"
        case .degraded: return "degraded"
        case .down: return "down"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "ready": self = .ready
        case "degraded": self = .degraded
        case "down": self = .down
        default: return nil
        }
    }
}

extension SessionState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .starting: return "starting"
        case .signedOut: return "signed_out"
        case .signedIn: return "signed_in"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "starting": self = .starting
        case "signed_out": self = .signedOut
        case "signed_in": self = .signedIn
        default: return nil
        }
    }
}

extension SettingKey {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .autoplayNext: return "autoplay_next"
        case .autoplayPreviews: return "autoplay_previews"
        case .audioLanguage: return "audio_language"
        case .subtitleLanguage: return "subtitle_language"
        case .subtitleStyle: return "subtitle_style"
        case .uiLanguage: return "ui_language"
        case .handle: return "handle"
        case .gender: return "gender"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "autoplay_next": self = .autoplayNext
        case "autoplay_previews": self = .autoplayPreviews
        case "audio_language": self = .audioLanguage
        case "subtitle_language": self = .subtitleLanguage
        case "subtitle_style": self = .subtitleStyle
        case "ui_language": self = .uiLanguage
        case "handle": self = .handle
        case "gender": self = .gender
        default: return nil
        }
    }
}

extension StoreOp {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .get: return "get"
        case .put: return "put"
        case .delete: return "delete"
        case .list: return "list"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "get": self = .get
        case "put": self = .put
        case "delete": self = .delete
        case "list": self = .list
        default: return nil
        }
    }
}

extension Target {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .start: return "start"
        case .signIn: return "sign_in"
        case .profiles: return "profiles"
        case .home: return "home"
        case .kidsHome: return "kids_home"
        case .screen: return "screen"
        case .title: return "title"
        case .watch: return "watch"
        case .notFound: return "not_found"
        case .wait: return "wait"
        case .upgrade: return "upgrade"
        case .activate: return "activate"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "start": self = .start
        case "sign_in": self = .signIn
        case "profiles": self = .profiles
        case "home": self = .home
        case "kids_home": self = .kidsHome
        case "screen": self = .screen
        case "title": self = .title
        case "watch": self = .watch
        case "not_found": self = .notFound
        case "wait": self = .wait
        case "upgrade": self = .upgrade
        case "activate": self = .activate
        default: return nil
        }
    }
}

extension TextDirection {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .ltr: return "ltr"
        case .rtl: return "rtl"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "ltr": self = .ltr
        case "rtl": self = .rtl
        default: return nil
        }
    }
}

extension TimerOp {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .set: return "set"
        case .clear: return "clear"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "set": self = .set
        case "clear": self = .clear
        default: return nil
        }
    }
}

extension TitleKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .movie: return "movie"
        case .tv: return "tv"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "movie": self = .movie
        case "tv": self = .tv
        default: return nil
        }
    }
}

extension TransferOp {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .start: return "start"
        case .pause: return "pause"
        case .remove: return "remove"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "start": self = .start
        case "pause": self = .pause
        case "remove": self = .remove
        default: return nil
        }
    }
}

extension TransferState {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .running: return "running"
        case .waitingWifi: return "waiting_wifi"
        case .waitingConnection: return "waiting_connection"
        case .done: return "done"
        case .noRoom: return "no_room"
        case .failed: return "failed"
        case .stale: return "stale"
        case .gone: return "gone"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "running": self = .running
        case "waiting_wifi": self = .waitingWifi
        case "waiting_connection": self = .waitingConnection
        case "done": self = .done
        case "no_room": self = .noRoom
        case "failed": self = .failed
        case "stale": self = .stale
        case "gone": self = .gone
        default: return nil
        }
    }
}

extension WindowKind {
    /// The word the JSON contract wrote, for keys and addresses; "" for a value this build does not know.
    public var word: String {
        switch self {
        case .recap: return "recap"
        case .intro: return "intro"
        case .credits: return "credits"
        case .ageCard: return "age_card"
        case .cue: return "cue"
        default: return ""
        }
    }

    /// The value a word names, or nil for a word this build does not know.
    public init?(word: String) {
        switch word {
        case "recap": self = .recap
        case "intro": self = .intro
        case "credits": self = .credits
        case "age_card": self = .ageCard
        case "cue": self = .cue
        default: return nil
        }
    }
}
