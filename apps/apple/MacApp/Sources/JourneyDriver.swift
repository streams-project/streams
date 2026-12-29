#if DEBUG
import Adapters
import AppKit
import Contract
import CoreHost
import Foundation
import MediaPlayer
import Ports
import SwiftProtobuf

/// Opt-in `#if DEBUG` native macOS GUI journey driver.
/// Dormant unless `--journey-out <dir>` is explicitly passed to `MacApp`.
/// Drives the actual booted `MacApp` `NSWindow`, real `CoreHost.Host`, real `UrlNetwork`,
/// real `AvPlayer`, and real AppKit `NSEvent` / `NSAccessibility` actions against an isolated
/// live server, capturing real rendered window bitmaps and verifying clean exit teardown.
@MainActor
enum MacJourneyDriver {
    private static var started = false

    static func startIfRequested(host: CoreHost.Host, player: AvPlayer) {
        guard !started else { return }
        let args = CommandLine.arguments
        guard let outIdx = args.firstIndex(of: "--journey-out"), outIdx + 1 < args.count else {
            return
        }
        started = true
        let outDir = URL(fileURLWithPath: args[outIdx + 1], isDirectory: true)
        let mode = value(for: "--journey-mode", in: args) ?? "visitor"
        let email = value(for: "--journey-email", in: args)
        let password = value(for: "--journey-password", in: args)
        let preferredWatch = value(for: "--journey-watch", in: args)
        let preferredTitle = value(for: "--journey-title", in: args)
        let preferredSeries = value(for: "--journey-series", in: args)

        Task { @MainActor in
            await run(
                host: host,
                player: player,
                outDir: outDir,
                mode: mode,
                email: email,
                password: password,
                preferredTitle: preferredTitle,
                preferredSeries: preferredSeries,
                preferredWatch: preferredWatch
            )
        }
    }

    static func value(for flag: String, in args: [String]) -> String? {
        guard let idx = args.firstIndex(of: flag), idx + 1 < args.count else { return nil }
        return args[idx + 1]
    }

    private static func run(
        host: CoreHost.Host,
        player: AvPlayer,
        outDir: URL,
        mode: String,
        email: String?,
        password: String?,
        preferredTitle: String?,
        preferredSeries: String?,
        preferredWatch: String?
    ) async {
        var logs: [String] = []
        var checks: [String: Any] = [:]
        var failures: [String] = []

        func log(_ line: String) {
            let entry = "[\(ISO8601DateFormatter().string(from: Date()))] \(line)"
            logs.append(entry)
            print(entry)
            fflush(stdout)
        }

        func fail(_ msg: String) {
            failures.append(msg)
            log("FAIL: \(msg)")
        }

        try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

        guard let window = await waitForWindow(timeout: 8.0) else {
            fail("NSWindow never appeared")
            finish(outDir: outDir, logs: logs, checks: checks, failures: failures, host: host, player: player)
            return
        }

        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        resize(window, width: 1280, height: 720)
        log("Window ready at 1280x720 (mode=\(mode), server=\(host.seen.server))")

        // One still of each place at one size, to lay over the other desktops' own.
        if mode == "look" {
            let size = (value(for: "--journey-size", in: CommandLine.arguments) ?? "1440x900").split(separator: "x").compactMap { Double($0) }
            resize(window, width: size[0], height: size[1])
            // The one pointer here is `point`'s. The page also asks where the one on the screen is, so the
            // window stands where that one hardly ever goes: all but a strip of it past the screen's side.
            if let screen = window.screen { window.setFrameOrigin(NSPoint(x: screen.frame.maxX - 40, y: window.frame.minY)) }
            // Signed in first when an account is given, and in the profile that is named.
            if let email, let password {
                _ = await waitUntil(timeout: 12) { host.seen.route?.target == .start }
                host.act(.signIn(ActionSignIn(email: email, password: password)))
                _ = await waitUntil(timeout: 12) { host.seen.route?.target == .profiles && !host.seen.profiles.isEmpty }
                if let name = value(for: "--journey-profile", in: CommandLine.arguments),
                   let profile = host.seen.profiles.first(where: { $0.name == name }) {
                    host.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
                    _ = await waitUntil(timeout: 12) { host.seen.route?.target == .home }
                }
            }
            for place in (value(for: "--journey-look", in: CommandLine.arguments) ?? "home=/").split(separator: ",") {
                // A place is `name=/address`, and may go on with `;scroll:Y`, `;click:X:Y`, `;point:X:Y` and `;type:words`.
                let part = place.split(separator: "=", maxSplits: 1).map(String.init)
                let steps = part[1].split(separator: ";").map(String.init)
                host.go(steps[0])
                await settle(3)
                scroll(window, to: 0)
                point(window, x: 2, fromTop: size[1] - 2)
                await settle(0.5)
                for step in steps.dropFirst() {
                    let word = step.split(separator: ":").map(String.init)
                    let at = word.dropFirst().compactMap { Double($0) }
                    if word[0] == "scroll" { scroll(window, to: at[0]) }
                    if word[0] == "type" { (window.firstResponder as? NSTextView)?.insertText(word[1], replacementRange: NSRange(location: NSNotFound, length: 0)) }
                    if word[0] == "click" { click(window, x: at[0], fromTop: at[1]) }
                    if word[0] == "point" { point(window, x: at[0], fromTop: at[1]) }
                    if word[0] == "tab" { sendKey(window: window, chars: "\t", keyCode: 48, modifiers: []) }
                    await settle(1)
                }
                capture(window, to: outDir.appendingPathComponent("\(part[0]).png"), log: log)
            }
            finish(outDir: outDir, logs: logs, checks: checks, failures: failures, host: host, player: player)
            return
        }

        if mode == "signin" {
            await signInJourney(host: host, window: window, outDir: outDir, log: log, check: { checks[$0] = $1 }, fail: fail)
            finish(outDir: outDir, logs: logs, checks: checks, failures: failures, host: host, player: player)
            return
        }

        if mode == "account" {
            // 1. Verify accounts-on lands on Door (.start)
            let onDoor = await waitUntil(timeout: 12.0) { host.seen.route?.target == .start }
            checks["accounts_on_lands_on_door"] = onDoor
            if !onDoor { fail("Expected .start door, got \(host.seen.route?.target.word ?? "nil")") }
            // The wall behind the door is hung once its pictures have arrived.
            await settle(2.5)
            capture(window, to: outDir.appendingPathComponent("01-door-1280x720.png"), log: log)

            // 2. Navigate to Sign In via Accessibility press or menu/route
            if !pressButton(in: window, matchingTitleOrId: ["Sign In", "door.sign_in"]) {
                host.go(Address.sign_in)
            }
            let onSignIn = await waitUntil(timeout: 6.0) { host.seen.route?.target == .signIn }
            checks["sign_in_opened"] = onSignIn
            await settle(0.5)
            capture(window, to: outDir.appendingPathComponent("02-signin-1280x720.png"), log: log)

            // 3. Sign in with isolated test account (create first via /v1/auth/signup if fresh isolated DB)
            if let email, let password {
                let signUpBody = (try? SignUp.with {
                    $0.email = email
                    $0.password = password
                    $0.firstName = "Test"
                    $0.lastName = "Viewer"
                }.serializedData()) ?? Data()
                let (signUpStatus, _) = await host.sendStatus("POST", "/v1/auth/signup", signUpBody)
                checks["signup_status"] = signUpStatus
                log("Fresh isolated test account signup status=\(signUpStatus)")

                host.act(.signIn(ActionSignIn(email: email, password: password)))
                let passedSignIn = await waitUntil(timeout: 12.0) {
                    let t = host.seen.route?.target
                    return t == .profiles || t == .home
                }
                checks["sign_in_succeeded"] = passedSignIn
                if !passedSignIn {
                    fail("Sign-in did not reach profiles/home; route=\(host.seen.route?.target.word ?? "nil") notice=\(host.seen.notice ?? "")")
                }
                await settle(0.6)
                if host.seen.route?.target == .profiles {
                    // Assign real brand fuzzy-creature avatars via server PATCH so both HTTP /avatars/*.webp
                    // and bundled fallback paths are verified in the live profile chooser capture.
                    let avatarPaths = ["/avatars/sky.webp", "/avatars/orange.webp", "/avatars/violet.webp", "/avatars/lime.webp"]
                    for (idx, profile) in host.seen.profiles.enumerated() {
                        let chosen = avatarPaths[idx % avatarPaths.count]
                        let body = (try? ProfileUpdate.with {
                            $0.name = profile.name
                            $0.kids = profile.kids
                            $0.avatar = chosen
                        }.serializedData()) ?? Data()
                        if let reply = await host.write("PATCH", "/v1/profiles/\(profile.id)", body),
                           let updated = try? Profile(serializedBytes: reply) {
                            host.keep(updated)
                        }
                    }
                    await settle(0.8)
                    capture(window, to: outDir.appendingPathComponent("03-profiles-1280x720.png"), log: log)
                    checks["profiles_count"] = host.seen.profiles.count
                    if let first = host.seen.profiles.first {
                        log("Entering profile \(first.name) (\(first.id)) avatar=\(first.avatar)")
                        if !pressButton(in: window, matchingTitleOrId: [first.name]) {
                            host.act(.enterProfile(ActionEnterProfile(profile: first.id)))
                        }
                    }
                }
            }
        }

        // Wait for Home screen & real catalogue sections
        let onHome = await waitUntil(timeout: 15.0) {
            host.seen.route?.target == .home && host.seen.screen != nil && !(host.seen.screen?.sections.isEmpty ?? true)
        }
        checks["home_loaded"] = onHome
        checks["accounts_required"] = host.seen.accountsRequired
        checks["initial_route_after_boot"] = host.seen.route?.target.word ?? "nil"
        checks["home_sections_count"] = host.seen.screen?.sections.count ?? 0
        if mode == "visitor" {
            checks["visitor_skipped_door"] = (host.seen.accountsRequired == false && onHome)
        }
        if !onHome {
            fail("Home screen did not load (route=\(host.seen.route?.target.word ?? "nil"))")
            finish(outDir: outDir, logs: logs, checks: checks, failures: failures, host: host, player: player)
            return
        }

        // The first page's pictures are decoded one after another and all arrive about 2.5 s in.
        await settle(4.5)
        capture(window, to: outDir.appendingPathComponent("home-1280x720.png"), log: log)

        // Resize checks at 820x560 (minimum desktop breakpoint) and 1440x900
        resize(window, width: 820, height: 560)
        await settle(0.6)
        capture(window, to: outDir.appendingPathComponent("home-820x560.png"), log: log)

        resize(window, width: 1440, height: 900)
        await settle(0.6)
        capture(window, to: outDir.appendingPathComponent("home-1440x900.png"), log: log)

        resize(window, width: 1280, height: 720)
        await settle(0.5)

        // A real click on the capsule, through the window's own title bar.
        click(window, x: 657, fromTop: 32)
        checks["nav_click_reaches_films"] = await waitUntil(timeout: 4.0) { host.seen.route?.screen == .films }
        await settle(1.8)
        capture(window, to: outDir.appendingPathComponent("films-1280x720.png"), log: log)

        for (address, name) in [(Address.series, "series"), (Address.mine, "mine"), (Address.notifications, "notifications"), (Address.help, "help")] {
            host.go(address)
            await settle(1.6)
            capture(window, to: outDir.appendingPathComponent("\(name)-1280x720.png"), log: log)
        }

        // Search the live help catalogue, then follow the first article.
        click(window, x: 540, fromTop: 217)
        await settle(0.2)
        if let editor = window.firstResponder as? NSTextView {
            editor.insertText("subtitles", replacementRange: editor.selectedRange())
            await settle(1.0)
            capture(window, to: outDir.appendingPathComponent("help-search-1280x720.png"), log: log)
            click(window, x: 395, fromTop: 304)
            await settle(1.0)
            capture(window, to: outDir.appendingPathComponent("help-article-1280x720.png"), log: log)
        }

        // Keyboard shortcut Cmd+F -> Search
        sendKey(window: window, chars: "f", keyCode: 3, modifiers: [.command])
        let searchViaKey = await waitUntil(timeout: 3.0) { host.seen.route?.screen == .search }
        if !searchViaKey {
            if !pressButton(in: window, matchingTitleOrId: ["nav.search", "Search"]) {
                host.go(Address.search)
            }
        }
        let onSearch = await waitUntil(timeout: 4.0) { host.seen.route?.screen == .search }
        checks["search_via_cmd_f"] = searchViaKey
        checks["search_reached"] = onSearch
        await settle(2.0)
        capture(window, to: outDir.appendingPathComponent("search-1280x720.png"), log: log)
        resize(window, width: 1440, height: 900)
        await settle(1.0)
        capture(window, to: outDir.appendingPathComponent("search-1440x900.png"), log: log)
        resize(window, width: 1280, height: 720)
        await settle(0.4)

        resize(window, width: 820, height: 560)
        await settle(0.5)
        capture(window, to: outDir.appendingPathComponent("search-820x560.png"), log: log)
        resize(window, width: 1280, height: 720)

        // Return Home via Cmd+1
        sendKey(window: window, chars: "1", keyCode: 18, modifiers: [.command])
        let backHome = await waitUntil(timeout: 4.0) { host.seen.route?.target == .home }
        if !backHome { host.go(Address.home) }
        _ = await waitUntil(timeout: 4.0) { host.seen.route?.target == .home }
        checks["home_via_cmd_1"] = backHome
        await settle(0.5)

        // Browse -> Title Detail (via clicking hero More Info button or preferred title)
        let clickedMoreInfo: Bool
        if let preferredTitle, !preferredTitle.isEmpty {
            host.go(preferredTitle)
            clickedMoreInfo = false
        } else {
            clickedMoreInfo = pressButton(in: window, matchingTitleOrId: ["hero.more_info", "More Info"])
            if !clickedMoreInfo {
                if let tile = host.seen.screen?.sections.flatMap(\.tiles).first {
                    let slug = tile.title.rawValue.replacingOccurrences(of: ":", with: "-")
                    host.go(Address.title + slug)
                }
            }
        }
        checks["title_opened_via_ax_press"] = clickedMoreInfo

        let onTitle = await waitUntil(timeout: 12.0) {
            host.seen.route?.target == .title && host.seen.detail != nil
        }
        checks["title_detail_loaded"] = onTitle
        checks["title_detail_name"] = host.seen.detail?.name ?? ""
        checks["title_detail_seasons"] = host.seen.detail?.seasons.count ?? 0
        if !onTitle {
            fail("Title detail did not load (route=\(host.seen.route?.target.word ?? "nil"))")
        } else {
            await settle(1.0)
            capture(window, to: outDir.appendingPathComponent("title-1280x720.png"), log: log)
            resize(window, width: 820, height: 560)
            await settle(0.5)
            capture(window, to: outDir.appendingPathComponent("title-820x560.png"), log: log)
            resize(window, width: 1280, height: 720)
            await settle(0.4)
        }

        // If a series route was requested, verify series detail (+ seasons when signed in)
        if let preferredSeries, !preferredSeries.isEmpty {
            host.go(preferredSeries)
            let expectSeasons = (mode == "account")
            let seriesLoaded = await waitUntil(timeout: 12.0) {
                host.seen.route?.target == .title
                    && host.seen.detail?.title.rawValue.hasPrefix("tv:") == true
                    && (!expectSeasons || !(host.seen.detail?.seasons.isEmpty ?? true))
            }
            checks["series_detail_loaded"] = seriesLoaded
            checks["series_seasons_count"] = host.seen.detail?.seasons.count ?? 0
            if seriesLoaded {
                await settle(1.5)
                capture(window, to: outDir.appendingPathComponent("series-detail-1280x720.png"), log: log)
                resize(window, width: 1440, height: 900)
                await settle(1.0)
                // One rating given, so the chosen look is in the picture too.
                if let box = window.contentView?.bounds {
                    let picture = min((box.width * 9 / 16).rounded(), max(360, (box.height * 0.74).rounded()))
                    click(window, x: (box.width - 1080) / 2 + 252, fromTop: picture - 45)
                }
                await settle(0.8)
                capture(window, to: outDir.appendingPathComponent("series-detail-1440x900.png"), log: log)
                scroll(window, to: 560)
                await settle(1.0)
                capture(window, to: outDir.appendingPathComponent("series-episodes-1440x900.png"), log: log)
                scroll(window, to: 0)
                resize(window, width: 1280, height: 720)
                await settle(0.4)
            } else {
                fail("Series detail \(preferredSeries) did not load (seasons=\(host.seen.detail?.seasons.count ?? 0))")
            }
        }

        // Launch Playback
        if let preferredWatch, !preferredWatch.isEmpty {
            host.go(preferredWatch)
        } else {
            if !pressButton(in: window, matchingTitleOrId: ["title.play", "Play", "Resume"]) {
                if let detail = host.seen.detail {
                    let path = detail.title.rawValue.replacingOccurrences(of: ":", with: "/")
                    if detail.title.rawValue.hasPrefix("tv:") {
                        host.go("\(Address.watch)\(path)/1/1")
                    } else {
                        host.go(Address.watch + path)
                    }
                }
            }
        }

        let onWatch = await waitUntil(timeout: 10.0) { host.seen.route?.target == .watch }
        checks["watch_route_entered"] = onWatch
        let startedPlaying = await waitUntil(timeout: 18.0) {
            host.seen.play?.state == .playing && host.seen.lengthMs > 0
        }
        checks["playback_started_real_avplayer"] = startedPlaying
        checks["playback_state"] = host.seen.play?.state.word ?? "nil"
        checks["playback_length_ms"] = host.seen.lengthMs
        checks["playback_sidecar_languages"] = host.seen.play?.subtitles.languages.map(\.lang) ?? []
        log("Watch state=\(host.seen.play?.state.word ?? "nil") pos=\(host.seen.positionMs)ms len=\(host.seen.lengthMs)ms sidecars=\(host.seen.play?.subtitles.languages.map(\.lang) ?? [])")

        if startedPlaying {
            // Let playback advance and render real video frames
            await settle(2.0)
            let posBeforePause = host.seen.positionMs
            checks["playback_position_advanced_ms"] = posBeforePause
            capture(window, to: outDir.appendingPathComponent("watch-playing-1280x720.png"), log: log)

            // Seek forward via real Right Arrow key event
            let beforeSeek = host.seen.positionMs
            sendKey(window: window, chars: String(UnicodeScalar(NSRightArrowFunctionKey)!), keyCode: 124, modifiers: [])
            let seekWorked = await waitUntil(timeout: 5.0) {
                host.seen.positionMs >= beforeSeek + 4_000 || host.seen.positionMs >= max(0, host.seen.lengthMs - 3_000)
            }
            checks["seek_forward_key_worked"] = seekWorked
            checks["position_after_seek_ms"] = host.seen.positionMs
            log("After RightArrow seek: \(beforeSeek)ms -> \(host.seen.positionMs)ms")

            // Rate change via real ']' key event (1.0x -> 1.25x)
            sendKey(window: window, chars: "]", keyCode: 30, modifiers: [])
            let rateChanged = await waitUntil(timeout: 4.0) {
                host.seen.play?.ratePercent == 125 && abs(player.currentRate - 1.25) < 0.05
            }
            checks["rate_key_changed_to_125"] = rateChanged
            checks["avplayer_rate"] = player.currentRate
            log("After ']' rate key: core=\(host.seen.play?.ratePercent ?? 0)% avplayer=\(player.currentRate)x")

            // Captions / Subtitles: open in-window Subtitles & Audio panel via real 'c' key
            sendKey(window: window, chars: "c", keyCode: 8, modifiers: [])
            await settle(3.6)
            capture(window, to: outDir.appendingPathComponent("watch-subtitles-panel-1280x720.png"), log: log)
            if let firstLang = host.seen.play?.subtitles.languages.first, let firstFile = firstLang.files.first {
                host.act(.selectText(ActionSelectText(track: firstFile.id)))
                let activeSet = await waitUntil(timeout: 4.0) {
                    host.seen.play?.activeSubtitleFile == firstFile.id
                }
                checks["sidecar_subtitle_selected"] = activeSet
                sendKey(window: window, chars: "\u{1B}", keyCode: 53, modifiers: [])
                await settle(1.0)
                capture(window, to: outDir.appendingPathComponent("watch-captions-1280x720.png"), log: log)
            } else {
                sendKey(window: window, chars: "\u{1B}", keyCode: 53, modifiers: [])
                await settle(0.3)
            }

            // Pause via real Space key event
            sendKey(window: window, chars: " ", keyCode: 49, modifiers: [])
            let pausedViaSpace = await waitUntil(timeout: 4.0) { host.seen.play?.state == .paused }
            checks["pause_via_space_key"] = pausedViaSpace
            await settle(0.85)
            capture(window, to: outDir.appendingPathComponent("watch-paused-1280x720.png"), log: log)

            // Resize Watch to 820x560 while paused (so OSD stays visible) and verify compact OSD layout
            resize(window, width: 820, height: 560)
            await settle(0.5)
            capture(window, to: outDir.appendingPathComponent("watch-compact-820x560.png"), log: log)
            resize(window, width: 1280, height: 720)
            await settle(0.4)

            // Full screen holds the picture and nothing else.
            var clean = true
            var back = true
            for cycle in 1...4 {
                window.toggleFullScreen(nil)
                await settle(2.2)
                let clear = window.styleMask.contains(.fullScreen) && window.toolbar == nil
                clean = clean && clear
                if !clear { fail("Full screen toolbar on cycle \(cycle)") }
                if cycle == 1 {
                    capture(window, to: outDir.appendingPathComponent("watch-full-screen.png"), log: log)
                }
                guard window.styleMask.contains(.fullScreen) else { back = false; break }
                window.toggleFullScreen(nil)
                let restored = await waitUntil(timeout: 6) { !window.styleMask.contains(.fullScreen) && window.toolbar != nil }
                await settle(1.0)
                let stable = restored && !window.styleMask.contains(.fullScreen) && window.toolbar?.isVisible == true
                log("Exit \(cycle): restored=\(restored) visible=\(window.toolbar?.isVisible == true) windowed=\(!window.styleMask.contains(.fullScreen))")
                checks["toolbar_exit_\(cycle)"] = stable
                if !stable {
                    back = false
                    fail("The window did not keep its toolbar after full screen on cycle \(cycle)")
                    break
                }
            }
            checks["full_screen_has_no_toolbar"] = clean
            checks["toolbar_back_after_full_screen"] = back

            // Exit Watch via real Escape key event
            sendKey(window: window, chars: "\u{1B}", keyCode: 53, modifiers: [])
            let exitedViaEsc = await waitUntil(timeout: 5.0) { host.seen.route?.target != .watch }
            checks["watch_exit_via_escape"] = exitedViaEsc
            if !exitedViaEsc {
                host.act(.stop(ActionStop()))
                host.back()
                _ = await waitUntil(timeout: 4.0) { host.seen.route?.target != .watch }
            }
            await settle(0.5)
        } else {
            fail("Real AVPlayer playback did not reach .playing state")
            capture(window, to: outDir.appendingPathComponent("watch-failed-1280x720.png"), log: log)
            host.act(.stop(ActionStop()))
            host.back()
            await settle(0.5)
        }

        // Open Settings via Cmd+,
        sendKey(window: window, chars: ",", keyCode: 43, modifiers: [.command])
        let settingsViaKey = await waitUntil(timeout: 3.0) { host.seen.route?.screen == .settings }
        if !settingsViaKey {
            host.go(Address.settings)
        }
        let onSettings = await waitUntil(timeout: 6.0) { host.seen.route?.screen == .settings }
        checks["settings_via_cmd_comma"] = settingsViaKey
        checks["settings_reached"] = onSettings
        await settle(1.0)
        capture(window, to: outDir.appendingPathComponent("settings-1280x720.png"), log: log)
        // Tall enough to hold the devices under the first two panels.
        resize(window, width: 1280, height: 1200)
        await settle(0.6)
        capture(window, to: outDir.appendingPathComponent("settings-1280x1200.png"), log: log)
        resize(window, width: 1280, height: 720)
        await settle(0.4)

        // Verify live Arabic RTL localization & mirrored layout on Home
        host.speak("ar")
        let rtlReady = await waitUntil(timeout: 6.0) { host.seen.rtl && host.seen.language == "ar" }
        checks["live_arabic_rtl_loaded"] = rtlReady
        if rtlReady {
            host.go(Address.home)
            _ = await waitUntil(timeout: 5.0) { host.seen.route?.target == .home }
            await settle(0.8)
            capture(window, to: outDir.appendingPathComponent("home-rtl-ar-1280x720.png"), log: log)
            if let preferredSeries, !preferredSeries.isEmpty {
                host.go(preferredSeries)
                _ = await waitUntil(timeout: 8.0) { host.seen.route?.target == .title && host.seen.detail != nil }
                resize(window, width: 1280, height: 1000)
                await settle(1.5)
                capture(window, to: outDir.appendingPathComponent("series-detail-rtl-ar-1280x1000.png"), log: log)
                resize(window, width: 1280, height: 720)
                host.go(Address.home)
                _ = await waitUntil(timeout: 5.0) { host.seen.route?.target == .home }
            }
            host.speak("en")
            _ = await waitUntil(timeout: 4.0) { !host.seen.rtl }
        }

        if mode == "account" {
            // Test Sign Out back to Door
            host.act(.signOut(ActionSignOut(everywhere: false)))
            let signedOutToDoor = await waitUntil(timeout: 8.0) { host.seen.route?.target == .start }
            checks["sign_out_returned_to_door"] = signedOutToDoor
            await settle(2.5)
            capture(window, to: outDir.appendingPathComponent("after-signout-door-1280x720.png"), log: log)
        }

        // Verify clean shutdown: remote targets & Now Playing cleared
        checks["remote_targets_before_shutdown"] = player.activeRemoteTargetCount
        host.shutdown()
        await settle(0.3)
        checks["remote_targets_after_shutdown"] = player.activeRemoteTargetCount
        checks["now_playing_cleared_after_shutdown"] = (MPNowPlayingInfoCenter.default().nowPlayingInfo == nil)
        if player.activeRemoteTargetCount != 0 {
            fail("Leftover remote command targets after shutdown: \(player.activeRemoteTargetCount)")
        }
        if MPNowPlayingInfoCenter.default().nowPlayingInfo != nil {
            fail("Now Playing info not cleared after shutdown")
        }

        finish(outDir: outDir, logs: logs, checks: checks, failures: failures, host: host, player: player)
    }

    static func finish(
        outDir: URL,
        logs: [String],
        checks: [String: Any],
        failures: [String],
        host: CoreHost.Host,
        player: AvPlayer
    ) {
        host.shutdown()
        let report: [String: Any] = [
            "ok": failures.isEmpty,
            "failures": failures,
            "checks": checks,
            "remoteTargetsAfterExit": player.activeRemoteTargetCount,
        ]
        if let json = try? JSONSerialization.data(withJSONObject: report, options: [.prettyPrinted, .sortedKeys]) {
            try? json.write(to: outDir.appendingPathComponent("journey-report.json"))
        }
        try? logs.joined(separator: "\n").write(
            to: outDir.appendingPathComponent("journey.log"),
            atomically: true,
            encoding: .utf8
        )
        NSApp.terminate(nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            exit(failures.isEmpty ? 0 : 1)
        }
    }

    private static func waitForWindow(timeout: TimeInterval) async -> NSWindow? {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if let win = NSApp.windows.first(where: { $0.contentView != nil }) {
                return win
            }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        return nil
    }

    static func waitUntil(timeout: TimeInterval, predicate: () -> Bool) async -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if predicate() { return true }
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        return predicate()
    }

    static func settle(_ seconds: Double) async {
        try? await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
    }

    static func resize(_ window: NSWindow, width: CGFloat, height: CGFloat) {
        window.setContentSize(NSSize(width: width, height: height))
        window.layoutIfNeeded()
        window.displayIfNeeded()
    }

    static func sendKey(window: NSWindow, chars: String, keyCode: UInt16, modifiers: NSEvent.ModifierFlags) {
        window.makeKeyAndOrderFront(nil)
        if let down = NSEvent.keyEvent(
            with: .keyDown,
            location: .zero,
            modifierFlags: modifiers,
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            characters: chars,
            charactersIgnoringModifiers: chars,
            isARepeat: false,
            keyCode: keyCode
        ) {
            NSApp.sendEvent(down)
        }
        if let up = NSEvent.keyEvent(
            with: .keyUp,
            location: .zero,
            modifierFlags: modifiers,
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            characters: chars,
            charactersIgnoringModifiers: chars,
            isARepeat: false,
            keyCode: keyCode
        ) {
            NSApp.sendEvent(up)
        }
    }

    /// A mouse press and release at a point, sent the way the window server sends one.
    static func click(_ window: NSWindow, x: CGFloat, fromTop: CGFloat) {
        let spot = NSPoint(x: x, y: window.frame.height - fromTop)
        for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            if let event = NSEvent.mouseEvent(
                with: kind, location: spot, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1
            ) {
                // The field editor runs its own mouse tracking loop on press. Queue both
                // events first so it can consume the release without a physical click.
                NSApp.postEvent(event, atStart: false)
            }
        }
    }

    /// Tells the page the pointer is here, without moving the one on the screen.
    private static func point(_ window: NSWindow, x: CGFloat, fromTop: CGFloat) {
        guard let event = NSEvent.mouseEvent(
            with: .mouseMoved, location: NSPoint(x: x, y: window.frame.height - fromTop), modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
            eventNumber: 0, clickCount: 0, pressure: 0
        ) else { return }
        var queue: [NSView] = window.contentView.map { [$0] } ?? []
        while !queue.isEmpty {
            let view = queue.removeFirst()
            for area in view.trackingAreas where area.options.contains(.mouseMoved) {
                (area.owner as? NSResponder)?.mouseMoved(with: event)
            }
            queue.append(contentsOf: view.subviews)
        }
    }

    /// Moves the page itself, which is the tallest thing that scrolls.
    private static func scroll(_ window: NSWindow, to y: CGFloat) {
        var queue: [NSView] = window.contentView.map { [$0] } ?? []
        var pages: [NSScrollView] = []
        while !queue.isEmpty {
            let view = queue.removeFirst()
            if let page = view as? NSScrollView { pages.append(page) }
            queue.append(contentsOf: view.subviews)
        }
        guard let page = pages.max(by: { ($0.documentView?.frame.height ?? 0) < ($1.documentView?.frame.height ?? 0) }) else { return }
        page.contentView.scroll(to: NSPoint(x: 0, y: y))
        page.reflectScrolledClipView(page.contentView)
    }

    private static func pressButton(in window: NSWindow, matchingTitleOrId targets: [String]) -> Bool {
        guard let root = window.contentView else { return false }
        var queue: [AnyObject] = [root]
        var visited = Set<ObjectIdentifier>()
        while !queue.isEmpty {
            let cur = queue.removeFirst()
            let oid = ObjectIdentifier(cur)
            if visited.contains(oid) { continue }
            visited.insert(oid)

            if let el = cur as? NSAccessibilityProtocol {
                let id = el.accessibilityIdentifier()
                let label = el.accessibilityLabel() ?? ""
                let title = el.accessibilityTitle() ?? ""
                if targets.contains(where: { !$0.isEmpty && ($0 == id || $0 == label || $0 == title) }) {
                    if el.accessibilityPerformPress() {
                        return true
                    }
                }
                if let children = el.accessibilityChildren() {
                    for child in children {
                        queue.append(child as AnyObject)
                    }
                }
            }
            if let view = cur as? NSView {
                for sub in view.subviews {
                    queue.append(sub)
                }
            }
        }
        return false
    }

    static func capture(_ window: NSWindow, to url: URL, log: (String) -> Void) {
        guard let view = window.contentView else { return }
        view.layoutSubtreeIfNeeded()
        view.displayIfNeeded()
        CATransaction.flush()

        // Prefer WindowServer GPU capture of our own app window (no Screen Recording TCC needed
        // for our own CGWindowID, and captures Metal ScrollViews + AVPlayerLayer video frames).
        if window.windowNumber > 0,
           let cgImg = CGWindowListCreateImage(
               .null,
               .optionIncludingWindow,
               CGWindowID(window.windowNumber),
               [.boundsIgnoreFraming, .bestResolution]
           ),
           cgImg.width > 100, cgImg.height > 100 {
            let rep = NSBitmapImageRep(cgImage: cgImg)
            if let png = rep.representation(using: .png, properties: [:]) {
                try? png.write(to: url)
                log("Captured \(url.lastPathComponent) via CGWindow (\(cgImg.width)x\(cgImg.height), \(png.count) bytes)")
                return
            }
        }

        let bounds = view.bounds
        guard bounds.width > 0, bounds.height > 0,
              let rep = view.bitmapImageRepForCachingDisplay(in: bounds) else {
            log("Capture failed for \(url.lastPathComponent)")
            return
        }
        view.cacheDisplay(in: bounds, to: rep)
        if let png = rep.representation(using: .png, properties: [:]) {
            try? png.write(to: url)
            log("Captured \(url.lastPathComponent) via cacheDisplay (\(Int(bounds.width))x\(Int(bounds.height)), \(png.count) bytes)")
        }
    }
}
#endif
