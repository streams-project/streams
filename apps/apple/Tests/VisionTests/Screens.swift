#if canImport(UIKit)
import Contract
import Foundation
import Heard
import Ports
import SwiftUI

import Stand

@testable import SurfacesVision

/// Where these tests run, said once so no test below has to pretend.
///
/// There is no visionOS simulator on this machine. Measured on 2026-11-14: `xcrun simctl list
/// runtimes` answers iOS 26.5 and tvOS 26.5 and nothing else, and `xcrun simctl list devicetypes`
/// has no visionOS device at all. The SDKs are installed -- `swift build --triple
/// arm64-apple-xros1.0-simulator` compiles `SurfacesVision` on this machine -- so the module is
/// *built* for visionOS; it is never *run* there, here or anywhere, by anything.
///
/// So `check_apple.py` resolves this target to the iPhone simulator, and that is where every
/// number any test here prints was taken. `SurfacesVision` is written to compile on both platforms
/// for exactly this reason: a module behind `#if os(visionOS)` would be an empty module on the one
/// simulator that exists, and a test target that ran nothing would be a green run that proved
/// nothing, which is the failure this project refuses above all others.
///
/// What running here does prove: the window rule's arithmetic, that every control carries words,
/// and how large each control is actually laid out -- none of which is a fact about visionOS, and
/// all of which is a fact about this code.
///
/// What it cannot prove, and what only a device can: that the system's gaze highlight lands on the
/// shape each control hands it, that 60 pt is in fact large enough to look at, that the window's
/// glass leaves the text readable against a real room, and that a bar drawn inline is the right
/// answer where an ornament exists.

/// A player that plays nothing and keeps what it was told.
final class ToldPlayer: Player {
    private(set) var told: [DriverCommand] = []
    /// Every loudness asked for, in order.
    var levels: [Int] { told.compactMap { if case .volume(let level) = $0.op { Int(level.percent) } else { nil } } }
    func command(_ given: DriverCommand) { told.append(given) }
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { UIView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
    func shutdown() {}
}

/// Answers the `Shell` port and records nothing. A screen reader never presses a control, so no
/// test here needs an answer back; the two calls that would reply answer at once with nothing,
/// because a stub that keeps its reply forever leaves a screen's `.task` suspended, and a screen
/// whose task never finishes does not commit its accessibility tree.
@MainActor
final class NoShell: Shell {
    let seen = Seen()
    /// The pictures a screen asked for, which a test may read, and which answer nothing drawn by
    /// default: every address in these fixtures is on `example.invalid`, so a refusal is what a
    /// real read of one would come to anyway.
    let shown = ToldPictures()
    var pictures: Pictures { shown }
    let played = ToldPlayer()
    var player: Player { played }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) {}
    func swap(_ address: String) {}
    func back() {}
    func act(_ action: Action) {}
    /// Optional replies keyed by path, for tests that drive paging or detail reads.
    var replies: [String: (Int, Data)] = [:]
    /// Optional handler when a test holds an in-flight read to check deduplication.
    var askHandler: ((String, @escaping (Int, Data) -> Void) -> Void)?
    /// The addresses asked of the server, in order.
    private(set) var asks: [String] = []
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) {
        asks.append(path)
        if let askHandler { return askHandler(path, reply) }
        if let hit = replies[path] { return reply(hit.0, hit.1) }
        reply(0, Data())
    }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

/// The words these screens are given: the real English values out of `strings/en.json`, read on
/// 2026-11-14. A key wired to a label that `strings/` does not carry then shows up as an empty
/// label and the silence tests below catch it, instead of an English literal written here passing.
@MainActor
let visionWords: [String: String] = [
    "badge.new": "New",
    "badge.ranked": "#{rank}",
    "common.more_info": "More Info",
    "common.play": "Play",
    "door.help": "Get Help",
    "door.join": "Get Started",
    "door.sign_in": "Sign In",
    "door.trending": "Trending Now",
    "error.no_server": "Cannot connect right now. Check your internet connection.",
    "error.pin_wrong": "That PIN is not right.",
    "error.rate_limited": "Too many tries. Wait a little while and try again.",
    "error.try_again": "Busy right now. Try again in a moment.",
    "games.soon": "Games are on the way.",
    "list.add": "My List",
    "list.added": "In My List",
    "menu.help": "Get Help",
    "menu.settings": "Settings",
    "menu.switch": "Switch Profiles",
    "mine.empty": "Titles you save, like or start will show up here.",
    "nav.films": "Films",
    "nav.home": "Home",
    "nav.search": "Search",
    "nav.series": "Series",
    "notification.new_season": "New Season",
    "notifications.title": "Notifications",
    "player.audio": "Audio",
    "player.audio_subtitles": "Audio & Subtitles",
    "player.back": "Back",
    "player.back_10": "Seek back 10 seconds",
    "player.down": "Not for me",
    "player.forward_10": "Seek forward 10 seconds",
    "player.full_screen": "Full screen",
    "player.love": "Love this!",
    "player.next": "Next Episode",
    "player.next_subtitle": "Try another subtitle",
    "player.restart": "Start Over",
    "player.speed": "Playback speed",
    "player.unmute": "Unmute",
    "player.up": "I like this",
    "profile.edit": "Edit profile",
    "row.continue_watching": "Continue Watching",
    "row.my_list": "My List",
    "say.chosen": "Selected",
    "say.close": "Close",
    "say.delete": "Delete",
    "say.loading": "Loading",
    "say.more_options": "More options",
    "say.notifications_unread": "Notifications, {n} new",
    "say.pause": "Pause",
    "say.pin": "Enter your PIN",
    "say.position": "{at} of {length}",
    "say.profile_locked": "{name}, locked with a PIN",
    "say.unread": "Not read yet",
    "say.watched_percent": "{percent}% watched",
    "settings.about": "About",
    "settings.account": "Account",
    "settings.account_email": "Email",
    "settings.account_name": "Name",
    "settings.audio_language": "Audio language",
    "settings.autoplay_next": "Autoplay next episode",
    "settings.autoplay_previews": "Autoplay previews",
    "settings.bg_black": "Black",
    "settings.bg_none": "None",
    "settings.clear_history": "Clear viewing history",
    "settings.clear_history.ask": "Clear viewing history and My List for this profile?",
    "settings.cleared": "Viewing history cleared.",
    "settings.color_white": "White",
    "settings.color_yellow": "Yellow",
    "settings.device_current": "This TV",
    "settings.device_remove": "Sign Out",
    "settings.device_remove.ask": "Sign out this device?",
    "settings.device_this": "This device",
    "settings.devices": "Devices",
    "settings.devices_sign_out_others": "Sign out of all other devices",
    "settings.devices_sign_out_others.ask": "Sign out of all other devices?",
    "settings.history": "Viewing History",
    "settings.intro": "Change playback, language, subtitles and account options for this TV.",
    "settings.intro_here": "Change playback, language, subtitles and account options for this device.",
    "settings.languages": "Languages",
    "settings.off": "Off",
    "settings.on": "On",
    "settings.pair_tv": "Sign in on TV",
    "settings.playback": "Playback",
    "settings.sign_out_everywhere": "Sign out everywhere",
    "settings.sign_out_everywhere.ask": "Sign out of this TV and every other device?",
    "settings.sign_out_everywhere.ask_here": "Sign out of this device and every other device?",
    "settings.size_large": "Large",
    "settings.size_medium": "Medium",
    "settings.size_small": "Small",
    "settings.subtitle_background": "Background",
    "settings.subtitle_color": "Text colour",
    "settings.subtitle_language": "Subtitle language",
    "settings.subtitle_preview": "Sample subtitle text",
    "settings.subtitle_size": "Text size",
    "settings.subtitles": "Subtitles",
    "settings.title": "Settings",
    "title.continue_episode": "Continue Episode {n}",
    "title.episodes_more": "Episodes & More",
    "title.length.both": "{hours} {minutes}",
    "title.length.hours.many": "{n} hours",
    "title.length.hours.one": "{n} hour",
    "title.length.minutes": "{m}m",
    "title.length.minutes.many": "{n} minutes",
    "title.length.minutes.one": "{n} minute",
    "title.more_like": "More Like This",
    "title.play_episode": "Play Episode {n}",
    "title.resume": "Resume",
    "title.season.many": "{n} Seasons",
    "title.season.number": "Season {n}",
    "title.season.one": "{n} Season",
]

/// A tile as the catalogue sends one. `TitleKey` refuses anything but `movie:` or `tv:` and a
/// number, so the keys here are real ones and `try!` is the assertion that they are.
func tile(_ name: String, _ key: String, badges: [Contract.Badge] = [], percent: Int? = nil) -> Tile {
    Tile.with {
        $0.badges = badges
        $0.images = [Contract.Image(role: .backdrop, url: "https://example.invalid/\(name).jpg")]
        $0.name = name
        if let percent { $0.percent = UInt32(percent) }
        $0.tags = ["Thrilling", "Dark"]
        $0.title = try! TitleKey(key)
    }
}

func section(_ id: String, _ title: String, _ kind: SectionKind, _ tiles: [Tile]) -> Contract.Section {
    Contract.Section.with { $0.id = id; $0.kind = kind; $0.tiles = tiles; $0.title = title }
}

/// A profile as the server sends one.
func person(_ name: String, _ id: String) -> Profile {
    Profile(hasPin: false, id: id, kids: false, main: id == "p1", name: name)
}

/// A page of rows as a first answer carries it: a hero, a plain row, a ranked row and a row the
/// viewer has started.
@MainActor
func aHomeScreen() -> Contract.Screen {
    Contract.Screen.with {
        $0.name = .home
        $0.ttlS = 60
        $0.sections = [
            section("hero", "", .hero, [tile("Sunfall", "movie:101")]),
            section("picks", "Picked for You Today", .row, [
                tile("Harbour Light", "movie:102"),
                tile("The Long Field", "tv:103"),
                tile("Nightbus", "movie:104"),
            ]),
            section("top", "Top 10 Today", .ranked, [
                tile("Glasshouse", "movie:105", badges: [Contract.Badge.with { $0.kind = .ranked; $0.rank = 1 }]),
                tile("Paper Moon", "tv:106", badges: [Contract.Badge.with { $0.kind = .ranked; $0.rank = 2 }]),
            ]),
            section("continue", "Continue Watching", .continue, [
                tile("Salt Road", "tv:107", percent: 72),
            ]),
        ]
    }
}

/// One title, as a detail answer carries it.
@MainActor
func aTitle(series: Bool = false) -> TitleDetail {
    TitleDetail.with {
        $0.genres = ["Thriller"]
        $0.images = [Contract.Image(role: .backdrop, url: "https://example.invalid/hero.jpg")]
        $0.inList = false
        $0.moreLikeThis = [tile("Nightbus", "movie:104"), tile("Paper Moon", "tv:106")]
        $0.name = "Harbour Light"
        $0.overview = "A harbourmaster finds a boat nobody will claim."
        $0.runtimeMin = 104
        if series { $0.seasons = [SeasonSummary.with { $0.episodeCount = 6; $0.number = 1 }] }
        $0.title = try! TitleKey(series ? "tv:103" : "movie:102")
        $0.year = 2019
    }
}

/// A shell holding a page of rows, ready to draw.
@MainActor
func aBrowsingShell() -> NoShell {
    let shell = NoShell()
    shell.seen.words = visionWords
    shell.seen.screen = aHomeScreen()
    shell.seen.route = RouteTarget(screen: .home, target: .home)
    shell.seen.profiles = [person("Ibrahim", "p1")]
    shell.seen.active = "p1"
    shell.seen.nav = [
        NavItem(id: "home", label: "Home", screen: .home),
        NavItem(id: "series", label: "Series", screen: .series),
        NavItem(id: "films", label: "Films", screen: .films),
    ]
    return shell
}

/// A shell holding one title, ready to draw.
@MainActor
func aTitleShell(series: Bool = false) -> NoShell {
    let shell = NoShell()
    let detail = aTitle(series: series)
    shell.seen.words = visionWords
    shell.seen.detail = detail
    shell.seen.route = RouteTarget(target: .title, title: detail.title)
    return shell
}

/// The window this surface opens at, as a size a test can draw into.
@MainActor
let aWindow = CGSize(width: windowWide, height: windowHigh)

/// A whole screen drawn in that window and read once it has really been built.
///
/// Waited on rather than slept through. `Tests/Heard` records what a fixed settle cost on
/// 2026-11-14: with eighteen agents building, two tests drawing the same screen disagreed in one
/// run, because a duration asserts how fast the machine is as well as what the product does.
///
/// What is waited for is the picture port, and that is not an arbitrary signal. Every tile and
/// every backdrop on these screens draws through `Art`, which asks the port from its `task` -- and
/// a `task` runs only after that view's first frame is on screen. So `asked.count` reaching `n` is
/// the lazy stack reporting that it has built and laid out at least `n` of its children, which is
/// the exact condition these reads need and the exact one a duration was standing in for.
@MainActor
func heardWhenDrawn<V: SwiftUI.View>(_ view: V, _ shell: NoShell, pictures: Int) -> [Heard] {
    heard(view, size: aWindow) { shell.shown.asked.count >= pictures }
}

/// A part read until it has at least `least` elements in it, or until the reads stop helping.
///
/// For the parts that ask the picture port for nothing -- a bar of words, a row of buttons -- where
/// there is no port to wait on and the only other option is a fixed settle.
///
/// A fixed settle is what this replaces, and it was measured failing. On 2026-11-14, with mutation
/// runs building in the background, `heard(aNavBar(), size: aWindow)` at the default 0.1 s settle
/// returned fewer than its five controls intermittently: three tests failed in every mutated run
/// regardless of which line had been mutated, including runs whose mutation could not touch the bar
/// at all. Those failures said the machine was busy, not that the product was wrong, and a harness
/// that cannot tell those apart makes every mutation look caught.
///
/// So the wait escalates instead of being guessed: a quick read first, and a longer one only if the
/// quick one came back short. A fast machine still finishes in 0.1 s. A loaded one takes longer and
/// still gets the truth. A part that genuinely has too few controls fails on the count assertion in
/// the test, which is where that belongs, after the last try rather than the first.
@MainActor
func heardAtLeast<V: SwiftUI.View>(_ view: V, _ least: Int) -> [Heard] {
    var found: [Heard] = []
    for settle in [0.1, 0.4, 1.2, 3.0] {
        found = heard(view, size: aWindow, settle: settle)
        if found.count >= least { return found }
    }
    return found
}

// MARK: - The parts of a screen, each drawable on its own
//
// A whole screen cannot be read here: anything inside a `ScrollView` reaches `Tests/Heard` as
// nothing at all (measured 2026-11-14, written up in `Speech.swift`). So the screens' parts are
// built here once, with the same fixtures, and every test reads them rather than each test
// assembling its own and drifting from what the screens really draw.

@MainActor
let aNav = [
    NavItem(id: "home", label: "Home", screen: .home),
    NavItem(id: "series", label: "Series", screen: .series),
    NavItem(id: "films", label: "Films", screen: .films),
]

/// The bar's entries as this Mac draws them. The device's own bar is the system's and is not here.
@MainActor
func aBar() -> TabColumn {
    TabColumn(entries: entriesOf(aNav, visionWords), chosen: "home", here: visionWords["say.chosen"]!, go: { _ in })
}

@MainActor
func aTop(_ shell: NoShell) -> Top {
    Top(shell: shell, seen: shell.seen, page: aPage)
}

let aPage = Page(windowWide, windowHigh)

@MainActor
func aHero(_ shell: NoShell) -> Hero {
    Hero(shell: shell, seen: shell.seen, store: DetailStore(), tile: tile("Sunfall", "movie:101"), page: aPage)
}

@MainActor
func aTile(_ shell: NoShell, percent: Int? = nil) -> TileCard {
    TileCard(
        pictures: shell.shown,
        tile: tile("Salt Road", "tv:107", percent: percent),
        words: visionWords,
        page: aPage,
        open: { _ in }
    )
}

@MainActor
func aTitleMenu(saved: Bool) -> TitleMenu {
    TitleMenu(
        data: aTitle(series: true),
        words: visionWords,
        playing: visionWords["title.play_episode"]!.fill("n", 1),
        saved: saved, reminded: false, page: aPage,
        play: {}, episodes: {}, more: {}, list: {}, remind: {}
    )
}

/// The player's slim glass ornament bar over a film half an hour in.
@MainActor
func aWatchBar(_ shell: NoShell, playing: Bool = true, page: Page = aPage) -> WatchBar {
    WatchBar(
        seen: shell.seen, page: page, at: shell.seen.positionMs, playing: playing,
        restart: {}, next: {}, flip: {}, by: { _ in }, to: { _ in }, tracks: {}, choose: { _ in }, full: {}
    )
}

/// The player's top Close and Volume controls.
@MainActor
func aWatchTop(_ shell: NoShell, page: Page = aPage, level: Int = 80) -> WatchTop {
    WatchTop(words: shell.seen.words, page: page, level: level, leave: {}, toggleMute: {}, setVolume: { _, _ in })
}

/// A shell with a film playing, for the player's own screen.
@MainActor
func aWatchingShell() -> NoShell {
    let shell = NoShell()
    shell.seen.words = visionWords
    shell.seen.route = RouteTarget(target: .watch, title: try! TitleKey("movie:102"))
    shell.seen.positionMs = 1_830_000
    shell.seen.lengthMs = 6_240_000
    return shell
}
#endif
