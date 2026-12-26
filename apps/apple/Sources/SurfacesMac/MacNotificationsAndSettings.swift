import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacNotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var items: [NoticeItem] = []
    @State private var cursor: String?
    @State private var hasMore = false
    @State private var loading = true
    @State private var failed = false

    init(shell: Shell, seen: Seen, seedItems: [NoticeItem]? = nil) {
        self.shell = shell
        self.seen = seen
        if let seedItems {
            _items = State(initialValue: seedItems)
            _loading = State(initialValue: false)
        }
    }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 20) {
            Text(macFallbackWord(seen, "notifications.title", "Notifications"))
                .brand(24, 800)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            if loading && items.isEmpty {
                ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160)
            } else if failed && items.isEmpty {
                VStack(spacing: 12) {
                    Text(macFallbackWord(seen, "error.no_server", "Unable to load notifications.")).brand(15, 500).foregroundStyle(Muted)
                    Button { Task { await load() } } label: {
                        Text(macFallbackWord(seen, "error.try_again", "Try again"))
                            .brand(14, 700)
                            .foregroundStyle(Back)
                            .padding(.horizontal, 18)
                            .frame(height: 36)
                            .background(Color.white, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                .frame(maxWidth: .infinity, minHeight: 160)
            } else if items.isEmpty {
                VStack(spacing: 14) {
                    Icon("icon_bell", 40, tint: Muted.opacity(0.6))
                    Text(macFallbackWord(seen, "notifications.empty", "You're all caught up."))
                        .brand(15, 500)
                        .foregroundStyle(Muted)
                }
                .frame(maxWidth: .infinity, minHeight: 180)
            } else {
                ScrollView {
                    VStack(spacing: 10) {
                        ForEach(items, id: \.id) { item in
                            Button {
                                markRead(item)
                                shell.go(Address.title + macTitlePath(item.tile.title))
                            } label: {
                                HStack(spacing: 14) {
                                    Circle()
                                        .fill(item.unread ? Accent : Color.clear)
                                        .frame(width: 8, height: 8)
                                    ZStack {
                                        RoundedRectangle(cornerRadius: Corner.card)
                                            .fill(Raised)
                                        if let url = wide(item.tile.images) ?? tall(item.tile.images) {
                                            Art(shell.pictures, url, box: CGSize(width: 96, height: 54))
                                                .frame(width: 96, height: 54)
                                        } else {
                                            Text(String(item.tile.name.prefix(2)).uppercased())
                                                .brand(15, 800)
                                                .foregroundStyle(Muted)
                                        }
                                    }
                                    .frame(width: 96, height: 54)
                                    .clipShape(RoundedRectangle(cornerRadius: Corner.card))

                                    VStack(alignment: .leading, spacing: 3) {
                                        Text(item.tile.name)
                                            .brand(15, item.unread ? 700 : 500)
                                            .foregroundStyle(.white)
                                            .lineLimit(1)
                                        Text("\(labelFor(item.kind)) · \(item.date.rawValue)")
                                            .brand(12, 500)
                                            .foregroundStyle(Muted)
                                    }
                                    Spacer()
                                }
                                .padding(12)
                                .background(item.unread ? Raised.opacity(0.75) : Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }

                        if hasMore, let cursor {
                            Button { Task { await loadMore(cursor) } } label: {
                                Text(macFallbackWord(seen, "common.next", "Load more"))
                                    .brand(13, 600)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 18)
                                    .frame(height: 36)
                                    .background(Raised, in: Capsule())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
        .task {
            if items.isEmpty { await load() }
        }
    }

    private func labelFor(_ kind: NoticeKind) -> String {
        switch kind {
        case .newArrival: return macFallbackWord(seen, "notifications.new_arrival", "New Arrival")
        case .coming: return macFallbackWord(seen, "notifications.coming", "Coming Soon")
        case .reminderLive: return macFallbackWord(seen, "notifications.reminder_live", "Reminder")
        case .newSeason: return macFallbackWord(seen, "notifications.new_season", "New Season")
        case .newEpisode: return macFallbackWord(seen, "notifications.new_episode", "New Episode")
        default: return macFallbackWord(seen, "notifications.title", "Update")
        }
    }

    private func markRead(_ item: NoticeItem) {
        guard item.unread else { return }
        if let idx = items.firstIndex(where: { $0.id == item.id }) {
            items[idx].unread = false
        }
        shell.send("POST", "/v1/notifications/read", "{\"up_to\":\"\(item.id)\"}") { _, _ in
            shell.refreshNotifications()
        }
    }

    private func load() async {
        loading = true
        failed = false
        if let raw = await shell.read("/v1/notifications"),
           let feed = try? JSONDecoder().decode(Notifications.self, from: Data(raw.utf8)) {
            items = feed.items
            cursor = feed.cursor
            hasMore = feed.hasMore
        } else {
            failed = true
        }
        loading = false
    }

    private func loadMore(_ c: String) async {
        if let raw = await shell.read("/v1/notifications?cursor=\(c)"),
           let feed = try? JSONDecoder().decode(Notifications.self, from: Data(raw.utf8)) {
            items.append(contentsOf: feed.items)
            cursor = feed.cursor
            hasMore = feed.hasMore
        }
    }
}

struct MacSettingsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var account: Account?
    @State private var loading = true
    @State private var historyCleared = false

    private let subtitleSizes = [0, 1, 2]
    private let subtitleColors = ["#ffffff", "#ffd54f"]
    private let subtitleBackgrounds = ["none", "black"]

    init(shell: Shell, seen: Seen, preload: (ProfileSettings, [DeviceSession], Account?)? = nil) {
        self.shell = shell
        self.seen = seen
        if let preload {
            _settings = State(initialValue: preload.0)
            _devices = State(initialValue: preload.1)
            _account = State(initialValue: preload.2)
            _loading = State(initialValue: false)
        }
    }

    var body: some SwiftUI.View {
        let style = settings?.subtitleStyle ?? [:]
        let currentSize = Int(style["size"] ?? "") ?? 1
        let currentColor = (style["color"] ?? "#ffffff").lowercased()
        let currentBg = style["background"] ?? "none"
        let sizeKeys = ["settings.size_small", "settings.size_medium", "settings.size_large"]

        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text(macFallbackWord(seen, "settings.title", "Settings"))
                    .brand(24, 800)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                if loading {
                    ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 140)
                } else {
                    card(macFallbackWord(seen, "settings.playback", "Playback")) {
                        Toggle(macFallbackWord(seen, "settings.autoplay_next", "Autoplay next episode"), isOn: Binding(
                            get: { settings?.autoplayNext ?? true },
                            set: { v in save { $0.autoplayNext = v } }
                        ))
                        .tint(Accent)
                        Toggle(macFallbackWord(seen, "settings.autoplay_previews", "Autoplay previews"), isOn: Binding(
                            get: { settings?.autoplayPreviews ?? true },
                            set: { v in save { $0.autoplayPreviews = v } }
                        ))
                        .tint(Accent)
                        Button {
                            shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                            historyCleared = true
                        } label: {
                            Text(macFallbackWord(seen, historyCleared ? "settings.cleared" : "settings.clear_history", historyCleared ? "Viewing history cleared." : "Clear viewing history"))
                                .brand(13, 600)
                                .foregroundStyle(historyCleared ? Muted : Join)
                        }
                        .buttonStyle(.plain)
                        .disabled(historyCleared)
                    }

                    card(macFallbackWord(seen, "settings.subtitles", "Subtitles")) {
                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_size", "Text size")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleSizes, id: \.self) { size in
                                chip(macFallbackWord(seen, sizeKeys[size], "\(size + 1)"), active: currentSize == size) {
                                    save { var s = $0.subtitleStyle ?? [:]; s["size"] = "\(size)"; $0.subtitleStyle = s }
                                }
                            }
                        }
                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_color", "Text color")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleColors, id: \.self) { hex in
                                chip(macFallbackWord(seen, hex == "#ffd54f" ? "settings.color_yellow" : "settings.color_white", hex == "#ffd54f" ? "Yellow" : "White"), active: currentColor == hex) {
                                    save { var s = $0.subtitleStyle ?? [:]; s["color"] = hex; $0.subtitleStyle = s }
                                }
                            }
                        }
                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_background", "Background")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleBackgrounds, id: \.self) { bg in
                                chip(macFallbackWord(seen, bg == "black" ? "settings.bg_black" : "settings.bg_none", bg == "black" ? "Black" : "None"), active: currentBg == bg) {
                                    save { var s = $0.subtitleStyle ?? [:]; s["background"] = bg; $0.subtitleStyle = s }
                                }
                            }
                        }
                    }

                    card(macFallbackWord(seen, "settings.devices", "Devices")) {
                        if let devices, !devices.isEmpty {
                            ForEach(devices, id: \.id) { device in
                                HStack {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(device.name).brand(14, 700).foregroundStyle(.white)
                                        Text(device.current ? macFallbackWord(seen, "settings.device_current", "This device") : device.`class`.rawValue)
                                            .brand(12, 400)
                                            .foregroundStyle(Muted)
                                    }
                                    Spacer()
                                    if !device.current {
                                        Button(macFallbackWord(seen, "settings.device_remove", "Sign Out")) {
                                            Task {
                                                let encoded = device.id.addingPercentEncoding(
                                                    withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))
                                                ) ?? device.id
                                                _ = await shell.write("DELETE", "/v1/devices?id=\(encoded)", "")
                                                await reloadDevices()
                                            }
                                        }
                                        .foregroundStyle(Join)
                                    }
                                }
                            }
                        } else {
                            Text(macFallbackWord(seen, "help.contact.none", "No connected devices."))
                                .brand(14, 400)
                                .foregroundStyle(Muted)
                        }
                    }

                    card(macFallbackWord(seen, "settings.account", "Account")) {
                        if let account {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("\(account.firstName) \(account.lastName)").brand(14, 700).foregroundStyle(.white)
                                Text(account.email).brand(13, 400).foregroundStyle(Muted)
                            }
                        }
                        HStack(spacing: 12) {
                            Text(seen.server.isEmpty ? "Local" : seen.server).brand(13, 400).foregroundStyle(Muted)
                            Spacer()
                            Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                                Text(macFallbackWord(seen, "settings.device_remove", "Sign Out"))
                                    .brand(13, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 14)
                                    .frame(height: 34)
                                    .background(Raised, in: RoundedRectangle(cornerRadius: min(Corner.button, 10)))
                            }
                            .buttonStyle(.plain)

                            Button { shell.act(.signOut(ActionSignOut(everywhere: true))) } label: {
                                Text(macFallbackWord(seen, "settings.sign_out_everywhere", "Sign out everywhere"))
                                    .brand(13, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 14)
                                    .frame(height: 34)
                                    .background(Join, in: RoundedRectangle(cornerRadius: min(Corner.button, 10)))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
        }
        .task {
            if settings == nil {
                async let s = shell.read("/v1/profiles/me/settings")
                async let a = shell.read("/v1/account")
                let (sRaw, aRaw) = await (s, a)
                if let sRaw { settings = try? JSONDecoder().decode(ProfileSettings.self, from: Data(sRaw.utf8)) }
                if let aRaw { account = try? JSONDecoder().decode(Account.self, from: Data(aRaw.utf8)) }
                await reloadDevices()
                loading = false
            }
        }
    }

    private func reloadDevices() async {
        if let d = await shell.read("/v1/devices"),
           let list = try? JSONDecoder().decode(DeviceList.self, from: Data(d.utf8)) {
            devices = list.devices
        }
    }

    private func save(_ mutate: (inout ProfileSettings) -> Void) {
        var next = settings ?? ProfileSettings(autoplayNext: true, autoplayPreviews: true)
        mutate(&next)
        settings = next
        if let style = next.subtitleStyle {
            shell.player.wordsLook(
                size: Int(style["size"] ?? "") ?? 1,
                color: style["color"] ?? "#ffffff",
                background: style["background"] ?? "none"
            )
        }
        Task {
            if let data = try? JSONEncoder().encode(next),
               let body = String(data: data, encoding: .utf8) {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
        }
    }

    private func chip(_ label: String, active: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Text(label)
                .brand(12, active ? 700 : 500)
                .foregroundStyle(active ? Back : .white)
                .padding(.horizontal, 12)
                .frame(height: 30)
                .background(active ? Color.white : Raised, in: Capsule())
        }
        .buttonStyle(.plain)
        .saysItsWords(on: active)
    }

    private func card<C: SwiftUI.View>(_ title: String, @ViewBuilder content: () -> C) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title).brand(13, 700).foregroundStyle(Muted).textCase(.uppercase)
            VStack(alignment: .leading, spacing: 12) { content() }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
        }
    }
}

struct MacHelpView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var checking = false
    @State private var result: String?

    var body: some SwiftUI.View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text(macFallbackWord(seen, "help.title", "Get Help"))
                    .brand(24, 800)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                VStack(alignment: .leading, spacing: 8) {
                    Text(macFallbackWord(seen, "help.server", "Server")).brand(13, 700).foregroundStyle(Muted)
                    Text(seen.server.isEmpty ? "Local" : seen.server).brand(14, 500).foregroundStyle(.white)
                    if let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String {
                        Text("\(macFallbackWord(seen, "help.app_version", "App Version")): \(version)")
                            .brand(13, 400)
                            .foregroundStyle(Muted)
                    }
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))

                VStack(alignment: .leading, spacing: 12) {
                    Text(macFallbackWord(seen, "help.network", "Network")).brand(15, 700).foregroundStyle(.white)
                    Text(macFallbackWord(seen, "help.check.hint", "Tests the connection to this server."))
                        .brand(13, 400)
                        .foregroundStyle(Muted)
                    Button(action: runCheck) {
                        HStack(spacing: 8) {
                            if checking { ProgressView().tint(Back).scaleEffect(0.8) }
                            Text(macFallbackWord(seen, "help.check", "Check your network"))
                                .brand(13, 700)
                                .foregroundStyle(Back)
                        }
                        .padding(.horizontal, 16)
                        .frame(height: 36)
                        .background(Color.white, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .disabled(checking)
                    if let result {
                        Text(result).brand(13, 500).foregroundStyle(Muted)
                    }
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
            }
            .padding(28)
            .frame(maxWidth: 720, alignment: .leading)
        }
    }

    private func runCheck() {
        checking = true
        result = nil
        let started = Date()
        Task {
            let reply = await shell.read("/v1/ready")
            let ms = max(1, Int(Date().timeIntervalSince(started) * 1000))
            if reply != nil {
                result = macFallbackWord(seen, "help.check.ok", "{brand} answered in {ms} ms.")
                    .fill("brand", seen.brand)
                    .fill("ms", ms)
            } else {
                result = macFallbackWord(seen, "help.check.fail", "{brand} did not answer.")
                    .fill("brand", seen.brand)
            }
            checking = false
        }
    }
}
