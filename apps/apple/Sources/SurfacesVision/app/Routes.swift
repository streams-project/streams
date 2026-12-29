import Contract
import Foundation
import Ports
import SwiftUI

struct DoorView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(spacing: 28) {
            Spacer()
            Mark(96)
            Text(seen.brand)
                .brand(34, 800)
                .foregroundStyle(Ink)
            HStack(spacing: 20) {
                Button { shell.go(Address.sign_in) } label: {
                    WordButton(word: words["door.sign_in"] ?? "", icon: "icon_user", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
            Spacer()
        }
        .padding(40)
        .plate(Round.panel)
        .forward(Depth.panel)
    }
}

struct SignInView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var email = ""
    @State private var password = ""

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 18) {
            Text(words["door.sign_in"] ?? "")
                .brand(28, 700)
                .foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)

            TextField("", text: $email, prompt: Text(words["signin.email"] ?? ""))
                .padding(16)
                .plate(Round.field)
                .accessibilityLabel(words["signin.email"] ?? "")

            SecureField("", text: $password, prompt: Text(words["signin.password"] ?? ""))
                .padding(16)
                .plate(Round.field)
                .accessibilityLabel(words["signin.password"] ?? "")

            if let notice = seen.notice, !notice.isEmpty {
                Text(notice).brand(15, 500).foregroundStyle(Join)
            }

            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button {
                    shell.act(.signIn(ActionSignIn(email: email, password: password)))
                } label: {
                    WordButton(word: words["door.sign_in"] ?? "", icon: "icon_check", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
        }
        .padding(32)
        .frame(maxWidth: 520)
        .plate(Round.panel)
        .forward(Depth.panel)
    }
}

struct ProfileGateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var pinProfile: Profile?
    @State private var pinDigits = ""

    var body: some SwiftUI.View {
        let words = seen.words
        ZStack {
            VStack(spacing: 28) {
                Text(words["profiles.choose"] ?? words["profiles.choose.phone"] ?? "")
                    .brand(28, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)

                let cols = [GridItem(.adaptive(minimum: 120, maximum: 160), spacing: 24)]
                LazyVGrid(columns: cols, spacing: 24) {
                    ForEach(seen.profiles, id: \.id) { profile in
                        Button {
                            if profile.hasPin_p {
                                pinDigits = ""
                                pinProfile = profile
                            } else {
                                shell.act(.enterProfile(ActionEnterProfile(profile: profile.id)))
                            }
                        } label: {
                            VStack(spacing: 10) {
                                ZStack(alignment: .bottomTrailing) {
                                    ZStack {
                                        ProfileAvatar(
                                            pictures: shell.pictures,
                                            profile: profile,
                                            server: seen.server,
                                            size: 96,
                                            cornerRadius: Round.card
                                        )
                                    }
                                    if profile.hasPin_p {
                                        Icon("icon_locked", 16, tint: .white)
                                            .padding(6)
                                            .background(Color.black.opacity(0.65), in: Circle())
                                            .padding(4)
                                    }
                                }
                                Text(profile.name)
                                    .brand(15, 700)
                                    .foregroundStyle(Ink)
                                    .lineLimit(1)
                            }
                            .padding(10)
                        }
                        .buttonStyle(.plain)
                        .reachable(says: profile.name, corner: Round.card)
                    }
                }
                .frame(maxWidth: 720)
            }
            .padding(32)

            if let target = pinProfile {
                VStack(spacing: 18) {
                    Text(words["profile.pin.enter"] ?? "")
                        .brand(20, 700)
                        .foregroundStyle(Ink)
                    Text(String(repeating: "● ", count: pinDigits.count) + String(repeating: "○ ", count: max(0, 4 - pinDigits.count)))
                        .brand(24, 700)
                        .foregroundStyle(Ink)
                    let keypad = [["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["←", "0", "✓"]]
                    ForEach(keypad, id: \.self) { row in
                        HStack(spacing: 14) {
                            ForEach(row, id: \.self) { key in
                                Button {
                                    handlePinKey(key, target: target)
                                } label: {
                                    Text(key)
                                        .brand(22, 700)
                                        .foregroundStyle(Ink)
                                        .frame(width: Reach.target, height: Reach.target)
                                        .plate(Round.field)
                                }
                                .buttonStyle(.plain)
                                .reachable(says: key, corner: Round.field)
                            }
                        }
                    }
                    Button { pinProfile = nil } label: {
                        WordButton(word: words["common.cancel"] ?? "", icon: "icon_back", dark: false)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)
                }
                .padding(28)
                .plate(Round.panel)
                .forward(Depth.panel)
            }
        }
    }

    private func handlePinKey(_ key: String, target: Profile) {
        if key == "←" {
            if !pinDigits.isEmpty { pinDigits.removeLast() }
        } else if key == "✓" {
            if pinDigits.count == 4 {
                shell.act(.enterProfile(ActionEnterProfile(pin: pinDigits, profile: target.id)))
                pinProfile = nil
            }
        } else if pinDigits.count < 4 {
            pinDigits.append(key)
            if pinDigits.count == 4 {
                shell.act(.enterProfile(ActionEnterProfile(pin: pinDigits, profile: target.id)))
                pinProfile = nil
            }
        }
    }
}

struct SearchSubmission: Equatable {
    let query: String
    let id = UUID()

    init?(_ text: String) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        query = trimmed
    }

    var path: String {
        let encoded = query.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
        return "/v1/search?q=\(encoded)"
    }
}

func recommendedSearch(_ screen: Screen?) -> (title: String?, tiles: [Tile]) {
    guard let screen,
          let section = screen.sections.first(where: { $0.id == "recommended" }) ?? screen.sections.first,
          !section.tiles.isEmpty
    else { return (nil, []) }
    let title = section.hasTitle && !section.title.isEmpty ? section.title : nil
    return (title, section.tiles)
}

struct SearchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var query = ""
    @State private var submission: SearchSubmission?
    @State private var recommendedTitle: String?
    @State private var recommended: [Tile] = []
    @State private var recommendedLoaded = false
    @State private var results: [Tile] = []
    @State private var failed = false
    @State private var loading = false

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                TextField("", text: $query, prompt: Text(words["nav.search"] ?? ""))
                    .padding(16)
                    .plate(Round.field)
                    .onSubmit(submit)
                    .accessibilityLabel(words["nav.search"] ?? "")

                Button(action: submit) {
                    WordButton(word: words["nav.search"] ?? "", icon: "icon_search", dark: true)
                }
                .buttonStyle(.plain)
                .disabled(loading || query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .reachable(corner: Round.field)
            }

            let showingRecommended = submission == nil && query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            let shownTiles = showingRecommended ? recommended : results
            if loading {
                ProgressView(words["say.loading"] ?? "")
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else if failed {
                Text(words["error.no_server"] ?? "")
                    .brand(16, 500)
                    .foregroundStyle(InkSoft)
            } else if shownTiles.isEmpty {
                if let submission {
                    Text((words["search.empty"] ?? "").fill("query", submission.query))
                        .brand(16, 500)
                        .foregroundStyle(InkSoft)
                        .frame(maxWidth: .infinity, minHeight: 160)
                }
            } else {
                if showingRecommended, let heading = recommendedTitle ?? words["search.recommended"], !heading.isEmpty {
                    Text(heading)
                        .brand(22, 700)
                        .foregroundStyle(Ink)
                        .accessibilityAddTraits(.isHeader)
                }
                ScrollView {
                    let cols = [GridItem(.adaptive(minimum: 200, maximum: 280), spacing: 20)]
                    LazyVGrid(columns: cols, spacing: 20) {
                        ForEach(shownTiles, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(titleAddress(tile.title))
                            } label: {
                                VStack(alignment: .leading, spacing: 8) {
                                    Art(shell.pictures, wide(tile.images) ?? tall(tile.images), box: CGSize(width: 240, height: 135))
                                        .frame(height: 135)
                                        .clipShape(RoundedRectangle(cornerRadius: Round.card))
                                    Text(tile.name).brand(15, 700).foregroundStyle(Ink).lineLimit(1)
                                }
                                .padding(8)
                            }
                            .buttonStyle(.plain)
                            .reachable(says: tile.name, corner: Round.card)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
        .task {
            guard !recommendedLoaded else { return }
            recommendedLoaded = true
            let screen = await shell.read("/v1/screens/search", as: Screen.self)
            let decoded = recommendedSearch(screen)
            recommendedTitle = decoded.title
            recommended = decoded.tiles
        }
        .onChange(of: query) { _, _ in
            submission = nil
            loading = false
            failed = false
            results = []
        }
        .task(id: submission) {
            guard let submission else { return }
            let answer = await shell.read(submission.path, as: Screen.self)
            guard !Task.isCancelled, self.submission == submission else { return }
            var found = Set<TitleKey>()
            results = answer?.sections.flatMap(\.tiles).filter { found.insert($0.title).inserted } ?? []
            failed = answer == nil
            loading = false
        }
    }

    private func submit() {
        guard !loading, let request = SearchSubmission(query) else { return }
        submission = request
        failed = false
        loading = true
    }
}

struct NotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var items: [NoticeItem] = []
    @State private var loading = true
    @State private var failed = false

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Text(words["notifications.title"] ?? "")
                    .brand(26, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)
            }

            if loading {
                ProgressView().frame(maxWidth: .infinity, minHeight: 160)
            } else if failed {
                Text(words["error.no_server"] ?? "")
                    .brand(16, 500)
                    .foregroundStyle(InkSoft)
            } else if items.isEmpty {
                Text(words["notifications.empty"] ?? "")
                    .brand(16, 500)
                    .foregroundStyle(InkSoft)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    VStack(spacing: 14) {
                        ForEach(items, id: \.id) { item in
                            Button {
                                markRead(item)
                                shell.go(titleAddress(item.tile.title))
                            } label: {
                                HStack(spacing: 16) {
                                    Circle()
                                        .fill(item.unread ? Accent : Color.clear)
                                        .frame(width: 10, height: 10)
                                    Art(shell.pictures, wide(item.tile.images) ?? tall(item.tile.images), box: CGSize(width: 120, height: 68))
                                        .frame(width: 120, height: 68)
                                        .clipShape(RoundedRectangle(cornerRadius: Round.card))
                                    VStack(alignment: .leading, spacing: 4) {
                                        Text(item.tile.name).brand(16, item.unread ? 700 : 500).foregroundStyle(Ink)
                                        Text(visionDayWords(item.date.rawValue, language: seen.language, digits: seen.words["language.digits"] ?? "latn")).brand(13, 400).foregroundStyle(InkSoft)
                                    }
                                    Spacer()
                                }
                                .padding(12)
                                .plate(Round.card)
                            }
                            .buttonStyle(.plain)
                            .reachable(says: item.tile.name, corner: Round.card)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
        .task { await load() }
    }

    private func markRead(_ item: NoticeItem) {
        guard item.unread else { return }
        if let idx = items.firstIndex(where: { $0.id == item.id }) { items[idx].unread = false }
        let body = (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()
        shell.send("POST", "/v1/notifications/read", body) { _, _ in
            shell.refreshNotifications()
        }
    }

    private func load() async {
        loading = true
        failed = false
        if let raw = await shell.read("/v1/notifications"),
           let feed = try? Notifications(serializedBytes: raw) {
            items = feed.items
        } else {
            failed = true
        }
        loading = false
    }
}

struct SettingsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession] = []
    @State private var historyCleared = false

    var body: some SwiftUI.View {
        let words = seen.words
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                HStack(spacing: 16) {
                    Button { shell.back() } label: {
                        WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)

                    Text(words["settings.title"] ?? "")
                        .brand(26, 700)
                        .foregroundStyle(Ink)
                        .accessibilityAddTraits(.isHeader)
                }

                VStack(alignment: .leading, spacing: 14) {
                    Text(words["settings.playback"] ?? "").brand(16, 700).foregroundStyle(Ink)
                    Button {
                        toggle { $0.autoplayNext.toggle() }
                    } label: {
                        let on = settings?.autoplayNext ?? true
                        WordButton(word: words["settings.autoplay_next"] ?? "", icon: on ? "icon_check" : "icon_play", dark: on)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)

                    Button {
                        shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                        historyCleared = true
                    } label: {
                        WordButton(word: words[historyCleared ? "settings.cleared" : "settings.clear_history"] ?? "", icon: "icon_erase", dark: false)
                    }
                    .buttonStyle(.plain)
                    .disabled(historyCleared)
                    .reachable(corner: Round.field)
                }
                .padding(24)
                .plate(Round.panel)
                .forward(Depth.panel)

                if !devices.isEmpty {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(words["settings.devices"] ?? "").brand(16, 700).foregroundStyle(Ink)
                        ForEach(devices, id: \.id) { device in
                            HStack {
                                Text(device.name).brand(15, 600).foregroundStyle(Ink)
                                Spacer()
                                if !device.current {
                                    Button {
                                        Task {
                                            let encoded = device.id.addingPercentEncoding(
                                                withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))
                                            ) ?? device.id
                                            _ = await shell.write("DELETE", "/v1/devices?id=\(encoded)")
                                            await loadDevices()
                                        }
                                    } label: {
                                        WordButton(word: words["settings.device_remove"] ?? "", icon: "icon_leave", dark: false)
                                    }
                                    .buttonStyle(.plain)
                                    .reachable(corner: Round.field)
                                }
                            }
                        }
                    }
                    .padding(24)
                    .plate(Round.panel)
                    .forward(Depth.panel)
                }

                if seen.active != nil || !seen.profiles.isEmpty {
                    HStack(spacing: 16) {
                        Button { shell.go(Address.profiles) } label: {
                            WordButton(word: words["profiles.choose"] ?? "", icon: "icon_user", dark: false)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)

                        Button { shell.go(Address.activate) } label: {
                            WordButton(word: words["settings.pair_tv"] ?? "", icon: "icon_cast", dark: false)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)

                        Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                            WordButton(word: words["settings.device_remove"] ?? "", icon: "icon_leave", dark: true)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                }
            }
            .padding(28)
        }
        .task {
            guard seen.active != nil || !seen.profiles.isEmpty else { return }
            if let s = await shell.read("/v1/profiles/me/settings") {
                settings = try? ProfileSettings(serializedBytes: s)
            }
            await loadDevices()
        }
    }

    private func loadDevices() async {
        if let raw = await shell.read("/v1/devices"),
           let list = try? DeviceList(serializedBytes: raw) {
            devices = list.devices
        }
    }

    private func toggle(_ mutate: (inout ProfileSettings) -> Void) {
        var next = settings ?? ProfileSettings.with {
            $0.autoplayNext = true
            $0.autoplayPreviews = true
        }
        mutate(&next)
        settings = next
        Task {
            if let body = try? next.serializedData() {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
        }
    }
}

struct ActivateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var code = ""
    @State private var sending = false
    @State private var done = false
    @State private var errorMessage: String?

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Text(words["settings.pair_tv"] ?? "")
                    .brand(24, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)
            }

            if done {
                Text(words["common.done"] ?? "").brand(16, 600).foregroundStyle(Ink)
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            } else {
                Text(words["signin.step2"] ?? "").brand(15, 500).foregroundStyle(InkSoft)
                TextField("", text: $code, prompt: Text(words["signin.code"] ?? ""))
                    .padding(16)
                    .plate(Round.field)
                    .accessibilityLabel(words["signin.code"] ?? "")
                if let errorMessage, !errorMessage.isEmpty {
                    Text(errorMessage).brand(14, 500).foregroundStyle(Join)
                }
                HStack(spacing: 14) {
                    Button { Task { await decide("/v1/auth/device/approve") } } label: {
                        WordButton(word: words["common.done"] ?? "", icon: "icon_check", dark: true)
                    }
                    .buttonStyle(.plain)
                    .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .reachable(corner: Round.field)

                    Button { Task { await decide("/v1/auth/device/deny") } } label: {
                        WordButton(word: words["common.cancel"] ?? "", icon: "icon_back", dark: false)
                    }
                    .buttonStyle(.plain)
                    .disabled(sending || code.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .reachable(corner: Round.field)
                }
            }
        }
        .padding(32)
        .frame(maxWidth: 520)
        .plate(Round.panel)
        .forward(Depth.panel)
        .onAppear {
            if code.isEmpty, let initial = seen.route.flatMap({ $0.hasCode ? $0.code : nil }) {
                code = initial
            }
        }
    }

    private func decide(_ path: String) async {
        let trimmed = code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        guard !trimmed.isEmpty else { return }
        sending = true
        errorMessage = nil
        let body = (try? DeviceDecision.with { $0.userCode = trimmed }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", path, body)
        sending = false
        if (200...299).contains(status) {
            done = true
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            errorMessage = seen.say(err.label)
        } else {
            errorMessage = seen.say("error.code")
        }
    }
}

struct HelpView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var checking = false
    @State private var result: String?

    var body: some SwiftUI.View {
        let words = seen.words
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 16) {
                Button { shell.back() } label: {
                    WordButton(word: words["common.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Text(words["help.title"] ?? "")
                    .brand(26, 700)
                    .foregroundStyle(Ink)
                    .accessibilityAddTraits(.isHeader)
            }

            VStack(alignment: .leading, spacing: 10) {
                Text(words["help.server"] ?? "").brand(15, 700).foregroundStyle(Ink)
                Text(seen.server).brand(14, 400).foregroundStyle(InkSoft)
            }
            .padding(20)
            .plate(Round.panel)

            VStack(alignment: .leading, spacing: 12) {
                Text(words["help.network"] ?? "").brand(15, 700).foregroundStyle(Ink)
                Text(words["help.check.hint"] ?? "").brand(14, 400).foregroundStyle(InkSoft)
                Button { Task { await check() } } label: {
                    WordButton(word: words["help.check"] ?? "", icon: "icon_check", dark: true)
                }
                .buttonStyle(.plain)
                .disabled(checking)
                .reachable(corner: Round.field)
                if let result {
                    Text(result).brand(14, 500).foregroundStyle(InkSoft)
                }
            }
            .padding(20)
            .plate(Round.panel)
            Spacer(minLength: 0)
        }
        .padding(28)
    }

    private func check() async {
        checking = true
        result = nil
        let started = Date()
        let ok = await shell.read("/v1/ready") != nil
        let ms = max(1, Int(Date().timeIntervalSince(started) * 1000))
        result = ok
            ? seen.say("help.check.ok").fill("brand", seen.brand).fill("ms", ms)
            : seen.say("help.check.fail").fill("brand", seen.brand)
        checking = false
    }
}

struct VisionProblemView: SwiftUI.View {
    let heading: String
    let detail: String
    let actionWord: String?
    let action: (() -> Void)?

    var body: some SwiftUI.View {
        VStack(spacing: 16) {
            Text(heading)
                .brand(26, 700)
                .foregroundStyle(Ink)
                .accessibilityAddTraits(.isHeader)
            Text(detail)
                .brand(15, 500)
                .foregroundStyle(InkSoft)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 460)
            if let actionWord, !actionWord.isEmpty, let action {
                Button(action: action) {
                    WordButton(word: actionWord, icon: "icon_home", dark: true)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
        }
        .padding(32)
        .plate(Round.panel)
        .forward(Depth.panel)
    }
}

/// Formats a `CalendarDay` as day, full month, and year ("29 December 2026" in English), or empty
/// when unreadable, matching `SurfacesTV/parts/Days.swift`.
private func visionDayWords(_ raw: String, language: String, digits: String) -> String {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    let parts = trimmed.split(separator: "-", omittingEmptySubsequences: false)
    guard parts.count == 3,
          parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
          let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2])
    else { return "" }
    var cal = Calendar(identifier: .gregorian)
    cal.timeZone = TimeZone(identifier: "UTC")!
    var comps = DateComponents()
    comps.calendar = cal
    comps.timeZone = cal.timeZone
    comps.year = year
    comps.month = month
    comps.day = day
    guard comps.isValidDate(in: cal), let date = cal.date(from: comps) else { return "" }
    let base = (language.isEmpty || language == "en") ? "en_GB" : language
    let nums = digits.isEmpty ? "latn" : digits
    let formatter = DateFormatter()
    formatter.calendar = cal
    formatter.timeZone = cal.timeZone
    formatter.locale = Locale(identifier: "\(base)@numbers=\(nums)")
    formatter.setLocalizedDateFormatFromTemplate("dMMMMy")
    return formatter.string(from: date)
}
