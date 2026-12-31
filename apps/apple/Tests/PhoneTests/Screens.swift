#if canImport(UIKit)
import Contract
import Foundation
import Ports
import SwiftUI
import UIKit

import Stand

@testable import SurfacesPhone

/// A whole screen, built from the parts the app builds it from, so a test reads Home rather than a
/// handful of pieces that happen to be easy to host. Nothing here is a stand-in for a surface: the
/// views are the real ones and the data is the shape the server sends.
///
/// The stub below answers the `Shell` port and records nothing. A screen reader never presses a
/// control, so no test here needs an answer back; a screen that asks for the rest of its rows gets
/// nothing and draws the rows it was given, which is what the first answer of a real page draws.
@MainActor
final class NoPlayer: Player {
    func command(_ given: DriverCommand) {}
    func listen(_ report: @escaping (Int64, DriverEvent) -> Void) {}
    func picture(_ context: Any) -> Any { UIView() }
    func now() -> Int64 { 0 }
    func lift(_ share: Float) {}
    func wordsLook(size: Int, color: String, background: String) {}
}

@MainActor
final class NoShell: Shell {
    let seen = Seen()
    /// The pictures this screen asked for, which a test may read, and which answer nothing drawn
    /// by default: every address in these fixtures is on `example.invalid`, so a refusal is what a
    /// real read of one would come to anyway.
    let shown = ToldPictures()
    let playing = NoPlayer()
    var pictures: Pictures { shown }
    var player: Player { playing }
    var reel: Reel { fatalError("no screen under test reels") }
    func retry() {}
    func go(_ address: String) {}
    func swap(_ address: String) {}
    func back() {}
    var downloads: Downloads?
    private(set) var acted: [Action] = []
    func act(_ action: Action) { acted.append(action) }
    /// What a path answers, for a page that needs to read something. Every other path is empty.
    var answers: [String: Data] = [:]
    // Both answer at once with nothing, rather than never answering. A stub that keeps its reply
    // forever leaves `await shell.read(...)` suspended for the life of the test, and a screen whose
    // `.task` never finishes does not commit its accessibility tree: measured on 2026-11-12, a
    // series' title page reached only the three controls pinned outside its scroll view, while the
    // same page for a film - which asks for nothing - reached all of them. An empty answer fails to
    // decode, which is the "gets nothing" this stub is for.
    func ask(_ path: String, reply: @escaping (Int, Data) -> Void) { answers[path].map { reply(200, $0) } ?? reply(0, Data()) }
    func send(_ method: String, _ path: String, _ body: Data, reply: @escaping (Int, Data) -> Void) { reply(0, Data()) }
    func keep(_ profile: Profile) {}
    func keepAll(_ profiles: [Profile]) {}
    func speak(_ language: String?) {}
    func refreshNotifications() {}
}

/// The words these screens are given. They are the real English values out of `strings/en.json`, so
/// a test can assert that what is heard is what the strings hold - and so a label wired to a key
/// that `strings/` does not carry shows up as an empty label instead of passing on a literal.
///
/// Every key here was read from `strings/en.json` on 2026-11-12. A key added to a label and missing
/// from this list reads as "" and the silence tests catch it.
@MainActor
let phoneWords: [String: String] = [
    "common.play": "Play",
    "downloads.find": "Find something to download",
    "downloads.help": "Films and episodes you download are kept here.",
    "downloads.title": "Downloads",
    "downloads.episode": "Download {episode}",
    "player.download": "Download",
    "common.back": "Back",
    "common.done": "Done",
    "common.more_info": "More Info",
    "door.sign_in": "Sign In",
    "error.no_source": "This title cannot play right now.",
    "error.not_found": "That is not here.",
    "list.add": "My List",
    "list.added": "In My List",
    "nav.home": "Home",
    "nav.search": "Search",
    "nav.series": "Series",
    "nav.films": "Films",
    "nav.categories": "Categories",
    "nav.mine": "My {brand}",
    "notifications.title": "Notifications",
    "row.continue_watching": "Continue Watching",
    "row.continue.remove": "Remove from row",
    "row.my_list": "My List",
    "badge.new": "New",
    "badge.ranked": "#{rank}",
    "title.kind.series": "Series",
    "title.kind.film": "Film",
    "profiles.choose.phone": "Choose your profile",
    "profiles.edit": "Edit",
    "profiles.manage": "Manage Profiles",
    "profile.add": "Add Profile",
    "profile.badge.kids": "kids",
    "profile.pin.enter": "Enter your PIN to access this profile.",
    "say.cast": "Play on another device",
    "say.chosen": "Selected",
    "say.close": "Close",
    "say.delete": "Delete",
    "say.loading": "Loading",
    "search.recommended": "Your Search Recommendations",
    "say.season_pick": "Choose a season",
    "say.show_less": "Tap for less",
    "say.show_more": "Tap for more",
    "say.unread": "Not read yet",
    "player.audio": "Audio",
    "player.other": "Other…",
    "report.problem": "Report a problem",
    "report.sent": "Thanks — your report has been sent.",
    "settings.playback": "Playback",
    "player.back": "Back",
    "player.back_10": "Seek back 10 seconds",
    "player.down": "Not for me",
    "player.forward_10": "Seek forward 10 seconds",
    "player.lock": "Lock screen",
    "player.love": "Love this!",
    "player.next": "Next Episode",
    "player.next_subtitle": "Try another subtitle",
    "player.skip_intro": "Skip Intro",
    "player.skip_recap": "Skip Recap",
    "player.speed": "Playback speed",
    "player.still": "Are you still watching?",
    "player.still.no": "I'm Done",
    "player.still.yes": "Continue Watching",
    "player.subtitles": "Subtitles",
    "player.subtitles_off": "Off",
    "player.unlock": "Unlock screen",
    "player.up": "I like this",
    "remind.me": "Remind Me",
    "remind.set": "Reminder Set",
    "title.episodes_more": "Episodes & More",
    "title.more_like": "More Like This",
    "title.season.number": "Season {n}",
    "say.more_options": "More options",
    "say.notifications_unread": "Notifications, {n} new",
    "say.pause": "Pause",
    "say.pin": "Enter your PIN",
    "say.position": "{at} of {length}",
    "say.profile_locked": "{name}, locked with a PIN",
    "say.ranked": "{title}, no. {rank} today",
    "say.see_all": "See everything in {row}",
    "say.watched": "{title}, {percent}% watched",
    "common.cancel": "Cancel",
    "common.more": "… more",
    "games.soon": "Games are on the way.",
    "gate.coming": "Coming on {date}",
    "gate.ranked.films": "No. {rank} in Films Today",
    "gate.ranked.series": "No. {rank} in Series Today",
    "gate.seasons_coming": "Seasons coming on {date}",
    "mine.empty": "Titles you save, like or start will show up here.",
    "nav.games": "Games",
    "nav.new": "New & Popular",
    "notice.off.titles": "The catalogue is not available right now.",
    "notifications.empty": "No notifications yet.",
    "notification.new_arrival": "New Arrival",
    "notification.new_season": "New Season",
    "problem-failed": "Something went wrong. Try again.",
    "problem.offline": "Cannot Connect",
    "problem.offline.help": "Check your connection and try again.",
    "problem.retry": "Try Again",
    "profile.edit": "Edit profile",
    "profile.settings": "Profile settings",
    "row.liked": "Series & Films You've Liked",
    "search.empty": "Your search for \"{query}\" did not have any matches.\nSuggestions:\n- Try different keywords\n- Looking for a film or series?\n- Try using a title or a genre",
    "settings.account": "Account",
    "settings.history": "Viewing History",
    "settings.title": "Settings",
    "help.title": "Get Help",
    "menu.sign_out": "Sign Out",
    "menu.sign_out.ask_here": "Sign out of this device?",
    "title.continue_episode": "Continue Episode {n}",
    "title.rate": "Rate",
    "title.resume": "Resume",
    "title.share": "Share",
    "badge.top_10": "TOP 10",
    "say.watched_percent": "{percent}% watched",
    "title.season.many": "{n} Seasons",
    "title.season.one": "{n} Season",
    "title.length.both": "{hours} {minutes}",
    "title.length.hours": "{h}h {m}m",
    "title.length.hours.many": "{n} hours",
    "title.length.hours.one": "{n} hour",
    "title.length.minutes": "{m}m",
    "title.length.minutes.many": "{n} minutes",
    "title.length.minutes.one": "{n} minute",
    "common.next": "Next",
    "common.save": "Save",
    "door.join": "Get Started",
    "error.code": "That code is not right, or it has expired.",
    "error.email": "That email address does not look right.",
    "error.name": "Please enter your name.",
    "error.no_server": "Cannot connect right now. Check your internet connection.",
    "error.password": "Passwords need at least 8 characters.",
    "error.pin_wrong": "That PIN is not right.",
    "error.sign_in": "That email or password is not right.",
    "error.sign_up": "That did not work. If you already joined, sign in instead.",
    "error.try_again": "Busy right now. Try again in a moment.",
    "help.app_version": "App Version",
    "help.check": "Check your network",
    "help.check.fail": "{brand} did not answer.",
    "help.check.hint": "Tests your connection.",
    "help.check.ok": "{brand} answered in {ms} ms.",
    "help.contact": "Contact us",
    "help.contact.hint": "To contact {brand}:",
    "help.contact.none": "There is no contact address yet.",
    "help.device": "Device",
    "help.intro": "Find answers about your account, watching and more.",
    "help.model": "Device Model",
    "help.network": "Network",
    "help.off": "Help is not available right now.",
    "help.policies": "Policies",
    "help.software": "Software Version",
    "language.digits": "latn",
    "language.text_scale": "1",
    "notification.coming": "Coming Soon",
    "notification.new_episode": "New Episode",
    "notification.reminder_live": "Now Available",
    "player.audio_subtitles": "Audio & Subtitles",
    "problem.not_found": "Page Not Found",
    "problem.not_found.help": "We could not find that page.",
    "problem.upgrade": "Update Required",
    "problem.upgrade.help": "Update this app to continue watching {brand}.",
    "profile.add.help": "Add a profile for another person watching {brand}.",
    "profile.age.18": "All Age Ratings",
    "profile.age.18.help": "Showing titles of all age ratings for this profile.",
    "profile.age.kids": "Kids",
    "profile.age.kids.help": "Showing titles for kids on this profile.",
    "profile.age.limit": "Up to {age}",
    "profile.age.limit.help": "Showing titles up to this age rating on this profile.",
    "profile.delete": "Delete Profile",
    "profile.delete.ask": "Delete this profile?",
    "profile.icon": "Icon",
    "profile.language": "Language",
    "profile.language.help": "Update your language.",
    "profile.lock": "Profile Lock",
    "profile.lock.confirm.help": "Enter the same PIN again to confirm.",
    "profile.lock.mismatch": "Those PINs did not match. Try again.",
    "profile.lock.password.help": "Enter your account password to change Profile Lock.",
    "profile.lock.pin.help": "Choose a PIN for this profile.",
    "profile.lock.remove": "Remove Profile Lock",
    "profile.name": "Name",
    "profile.settings.lock": "Ask for a PIN to open this profile",
    "recover.new": "Choose a new password",
    "say.avatar_in_set": "Picture {n} in {set}",
    "say.avatar_pick": "Change your picture",
    "say.try_again": "Try again",
    "settings.about": "About",
    "settings.account_email": "Email",
    "settings.autoplay_next": "Autoplay next episode",
    "settings.autoplay_previews": "Autoplay previews",
    "settings.bg_black": "Black",
    "settings.bg_none": "None",
    "settings.clear_history": "Clear viewing history",
    "settings.clear_history.ask": "Clear viewing history and My List for this profile?",
    "settings.cleared": "Viewing history cleared.",
    "settings.color_white": "White",
    "settings.color_yellow": "Yellow",
    "settings.confirm_identity": "Confirm your password to continue",
    "settings.delete_account": "Delete account",
    "settings.delete_account.ask": "Permanently delete your account, all profiles, and viewing history?",
    "settings.device_remove": "Sign Out",
    "settings.device_remove.ask": "Sign out this device?",
    "settings.devices": "Devices",
    "settings.devices_sign_out_others": "Sign out of all other devices",
    "settings.devices_sign_out_others.ask": "Sign out of all other devices?",
    "settings.export": "Download personal information",
    "settings.export.help": "Download a JSON copy of the account, profiles, and signed-in devices held here.",
    "settings.languages": "Languages",
    "settings.on": "On",
    "settings.pair_tv": "Sign in on TV",
    "settings.privacy": "Privacy and data",
    "settings.sign_out_everywhere": "Sign out everywhere",
    "settings.size_large": "Large",
    "settings.size_medium": "Medium",
    "settings.size_small": "Small",
    "settings.subtitle_background": "Background",
    "settings.subtitle_color": "Text colour",
    "settings.subtitle_preview": "Sample subtitle text",
    "settings.subtitle_size": "Text size",
    "settings.subtitles": "Subtitles",
    "settings.transfer": "Transfer a profile",
    "settings.transfer.ask": "Move this profile and its viewing history to the destination account?",
    "settings.transfer.done": "Profile transferred.",
    "settings.transfer.email": "Destination account email",
    "settings.transfer.help": "Move a secondary profile, along with its list and viewing history, to another account.",
    "signin.code": "Verification code",
    "signin.code.send": "Email me a sign-in code",
    "signin.email": "Email address",
    "signin.forgot": "Forgot password?",
    "signin.join_done": "Sign in with the password you chose. If that address already has an account, we have emailed it.",
    "signin.new_password": "New password",
    "signin.password": "Password",
    "signin.reset_password": "Reset Password",
    "signin.step2": "Confirm this code on your phone or tablet",
    "signup.password.hint": "At least {n} characters",
    "door.help": "Get Help",
    "door.lead": "Ready to watch? Enter your email to get started.",
    "door.trending": "Trending Now",
    "recover.back": "Back to Sign In",
    "recover.lead": "Enter your email address and we'll send you a code to choose a new one.",
    "recover.send": "Email Me a Code",
    "recover.title": "Forgot password",
    "signin.code.resend": "Resend code",
    "signin.code.resend_in": "Resend code in {time}",
    "signin.code.sent": "We sent a {n}-digit code to {email}. It expires {minutes} minutes after it's sent.",
    "signin.have_account": "Already have an account?",
    "signin.new_here": "New to {brand}?",
    "signin.or": "OR",
    "signin.password.hide": "Hide password",
    "signin.password.show": "Show password",
    "signin.use_code": "Use a Sign-In Code",
    "signin.use_password": "Use Password Instead",
    "signup.lead": "{brand} is free. A few details and you're ready to watch.",
    "signup.title": "Create your account",
    "title.episode": "Episode {n}",
]

/// A tile as the catalogue sends one. `TitleKey` refuses anything but `movie:` or `tv:` and a
/// number (`Contract.swift`), so the keys here are real ones and `try!` is the assertion that they
/// are: a key this fixture got wrong fails the test rather than quietly building a different tile.
func tile(_ name: String, _ key: String, badges: [Contract.Badge]? = nil, percent: Int? = nil) -> Tile {
    Tile(
        badges: badges,
        images: [Contract.Image(role: .poster, url: "https://example.invalid/\(name).jpg")],
        name: name,
        percent: percent,
        tags: ["Thrilling", "Dark"],
        title: try! TitleKey(key)
    )
}

func section(_ id: String, _ title: String, _ kind: SectionKind, _ tiles: [Tile]) -> Contract.Section {
    Contract.Section(id: id, kind: kind, tiles: tiles, title: title)
}

/// A title's page as the server sends one: a film, with a synopsis long enough to fold, more genres
/// than the line shows, and three titles like it. No treatment picture, so the name is drawn as text
/// and the page's heading is a word rather than an image.
@MainActor
func titleSeen(series: Bool = false) -> (NoShell, Seen) {
    let (shell, seen) = homeSeen()
    let key = try! TitleKey(series ? "tv:21" : "movie:21")
    let detail = TitleDetail(
        genres: ["Thriller", "Dark", "Mystery", "Crime", "Drama"],
        images: [Contract.Image(role: .poster, url: "https://example.invalid/p.jpg")],
        inList: false,
        moreLikeThis: [tile("North Road", "movie:12"), tile("Glasshouse", "tv:13")],
        name: "The Deep",
        overview: String(repeating: "A diver goes down and does not come back up. ", count: 5),
        rating: nil,
        reminderSet: false,
        runtimeMin: 118,
        seasons: series ? [SeasonSummary(episodeCount: 8, number: 1), SeasonSummary(episodeCount: 6, number: 2)] : nil,
        title: key,
        year: 2024
    )
    seen.detail = detail
    // The page draws itself when the detail in hand is the one the address asks for, so the route
    // carries the key and no screen name: `Target.title` is what the shell sets for a title.
    seen.route = RouteTarget(target: .title, title: key)
    return (shell, seen)
}

/// Home as the server sends it: a hero, a plain row, a ranked row and a continue row.
@MainActor
func homeSeen() -> (NoShell, Seen) {
    let shell = NoShell()
    let seen = shell.seen
    seen.words = phoneWords
    seen.language = "en"
    // Not the product's name. No source file in this project may spell it - it lives in
    // `brand.json` alone and `launcher/tests/one_name.rs` fails the workspace for any tracked file
    // that repeats it, a comment or a fixture included. Nothing here turns on which word it is:
    // the surface fills `{brand}` with whatever this says, and the tests ask whether a control
    // speaks, not what the product is called.
    seen.brand = "Example"
    seen.server = "https://example.invalid"
    seen.active = "p1"
    seen.unreadNotifications = 3
    seen.profiles = [Profile(hasPin: false, id: "p1", kids: false, main: true, name: "Ibrahim")]
    seen.nav = [
        NavItem(id: "home", label: "Home", screen: .home),
        NavItem(id: "series", label: "Series", screen: .series),
        NavItem(id: "films", label: "Films", screen: .films),
        NavItem(id: "search", label: "Search", screen: .search),
        NavItem(id: "mine", label: "My Example", screen: .mine),
    ]
    seen.route = RouteTarget(screen: .home, target: .screen)
    seen.screen = Screen(
        name: .home,
        sections: [
            section("hero", "", .hero, [tile("The Deep", "movie:11")]),
            section("picks", "Picked for You Today", .row, [
                tile("North Road", "movie:12"),
                tile("Glasshouse", "tv:13", badges: [Contract.Badge(kind: .new)]),
            ]),
            section("top", "Top 10", .ranked, [
                tile("Harbour", "movie:14", badges: [Contract.Badge(kind: .ranked, rank: 1)]),
                tile("Low Tide", "movie:15", badges: [Contract.Badge(kind: .ranked, rank: 2)]),
            ]),
            section("going", "Continue Watching", .continue, [
                tile("Signal", "tv:16", percent: 42),
            ]),
        ],
        ttlS: 60
    )
    return (shell, seen)
}

/// Search as the core opens it: ScreenName.search with no initial Screen payload.
@MainActor
func searchSeen() -> (NoShell, Seen) {
    let (shell, seen) = homeSeen()
    seen.route = RouteTarget(screen: .search, target: .screen)
    seen.screen = nil
    return (shell, seen)
}
#endif
