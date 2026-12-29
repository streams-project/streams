import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacNotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    private let seeded: Bool

    @State private var items: [NoticeItem] = []
    @State private var cursor: String?
    @State private var loading = false
    @State private var failed = false

    init(shell: Shell, seen: Seen, seedItems: [NoticeItem]? = nil) {
        self.shell = shell
        self.seen = seen
        seeded = seedItems != nil
        if let seedItems { _items = State(initialValue: seedItems) }
    }

    var body: some SwiftUI.View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 16) {
                    Button { shell.back() } label: {
                        Icon("icon_back", 20, tint: .white)
                            .flipsForRightToLeftLayoutDirection(true)
                            .frame(width: 40, height: 40)
                            .background(Raised, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "common.back", "Back"))
                    Text(macFallbackWord(seen, "notifications.title", "Notifications"))
                        .brand(24, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)
                }
                .frame(height: 40)
                .padding(.bottom, 28)

                LazyVStack(spacing: 1) {
                    ForEach(items, id: \.id) { item in
                        noticeRow(item)
                    }
                }

                if loading {
                    message(macFallbackWord(seen, "say.loading", "Loading"))
                } else if failed {
                    VStack(spacing: 12) {
                        Text(macFallbackWord(seen, seen.offline ? "problem.offline.help" : "problem-failed", "Unable to load notifications."))
                            .brand(16, 400)
                            .foregroundStyle(Muted)
                            .multilineTextAlignment(.center)
                        feedButton("problem.retry", "Try Again") { Task { await readPage(cursor) } }
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 32)
                } else if items.isEmpty {
                    message(macFallbackWord(seen, "notifications.empty", "No notifications yet."))
                } else if let cursor {
                    feedButton("common.next", "Next") { Task { await readPage(cursor) } }
                        .frame(maxWidth: .infinity)
                        .padding(.top, 24)
                }
            }
            .frame(maxWidth: 880)
            .padding(.horizontal, 36)
            .padding(.top, 28)
            .padding(.bottom, 64)
            .frame(maxWidth: .infinity)
        }
        .task(id: seen.active) {
            guard !seeded else { return }
            items = []
            cursor = nil
            failed = false
            loading = false
            if seen.active != nil { await readPage(nil) }
        }
    }

    private func message(_ words: String) -> some SwiftUI.View {
        Text(words)
            .line(16, 400, high: 20)
            .foregroundStyle(Muted)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 32)
    }

    private func feedButton(_ key: String, _ fallback: String, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Text(macFallbackWord(seen, key, fallback))
                .brand(15, 500)
                .foregroundStyle(.white)
                .frame(minWidth: 180, minHeight: 42)
                .background(Raised, in: MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .saysItsWords()
    }

    private func noticeRow(_ item: NoticeItem) -> some SwiftUI.View {
        Button {
            markRead(item)
            shell.go(macTitleAddress(item.tile.title))
        } label: {
            HStack(spacing: 0) {
                Circle()
                    .fill(item.unread ? Accent : Color.clear)
                    .frame(width: 8, height: 8)
                    .frame(width: 34)
                ZStack {
                    Raised
                    if let url = wide(item.tile.images) ?? tall(item.tile.images) {
                        Art(shell.pictures, url, box: CGSize(width: 136, height: 76.5))
                    }
                }
                .frame(width: 136, height: 76.5)
                .clipShape(MacRounded(Corner.card))
                VStack(alignment: .leading, spacing: 0) {
                    if let label = labelFor(item.kind) {
                        Text(label).line(13, 500, high: 20)
                            .foregroundStyle(item.kind == .newArrival || item.kind == .reminderLive ? Accent : Muted)
                    }
                    Text(item.tile.name).line(17, item.unread ? 600 : 500, high: 24)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                    Text(item.date.rawValue).line(13, 400, high: 20)
                        .foregroundStyle(Muted)
                }
                .padding(.leading, 20)
                .padding(.trailing, 20)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(height: 107)
            .background(Plate, in: MacRounded(Corner.card))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .saysItsWords()
        .accessibilityValue(item.unread ? macFallbackWord(seen, "say.unread", "Unread") : "")
    }

    private func labelFor(_ kind: NoticeKind) -> String? {
        switch kind {
        case .newArrival: return macFallbackWord(seen, "notification.new_arrival", "New Arrival")
        case .coming: return macFallbackWord(seen, "notification.coming", "Coming Soon")
        case .reminderLive: return macFallbackWord(seen, "notification.reminder_live", "Reminder")
        case .newSeason: return macFallbackWord(seen, "notification.new_season", "New Season")
        case .newEpisode: return macFallbackWord(seen, "notification.new_episode", "New Episode")
        default: return nil
        }
    }

    private func markRead(_ item: NoticeItem) {
        guard item.unread else { return }
        if let end = items.firstIndex(where: { $0.id == item.id }) {
            for index in 0...end { items[index].unread = false }
        }
        let body = (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()
        shell.send("POST", "/v1/notifications/read", body) { _, _ in
            shell.refreshNotifications()
        }
    }

    private func readPage(_ after: String?) async {
        guard !loading else { return }
        loading = true
        failed = false
        var path = "/v1/notifications"
        if let after {
            var address = URLComponents()
            address.path = path
            address.queryItems = [URLQueryItem(name: "cursor", value: after)]
            path = address.string ?? path
        }
        let raw = await shell.read(path)
        guard !Task.isCancelled else { return }
        defer { loading = false }
        guard let raw, let feed = try? Notifications(serializedBytes: raw) else {
            failed = true
            return
        }
        if after != nil {
            var ids = Set(items.map(\.id))
            items.append(contentsOf: feed.items.filter { ids.insert($0.id).inserted })
        } else {
            items = feed.items
        }
        cursor = feed.hasMore_p && feed.hasCursor && !feed.cursor.isEmpty && feed.cursor != after ? feed.cursor : nil
    }
}

struct MacSettingsView: SwiftUI.View {
    private enum StepUpAction: Equatable {
        case loadDevices
        case removeDevice(String)
        case deleteAccount
    }

    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var account: Account?
    @State private var loading = true
    @State private var historyCleared = false
    @State private var pendingStepUp: StepUpAction? = nil
    @State private var stepUpPassword = ""
    @State private var stepUpBusy = false
    @State private var stepUpError: String? = nil
    @State private var confirmDeleteAccount = false
    @State private var deletingAccount = false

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
        let isSignedIn = seen.active != nil || !seen.profiles.isEmpty || account != nil
        let previewStyle = SubtitleStyleConfig(sizeIndex: currentSize, colorHex: currentColor, background: currentBg)

        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    HStack(spacing: 14) {
                        if let active = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first {
                            ProfileAvatar(pictures: shell.pictures, profile: active, server: seen.server, size: 42, cornerRadius: Corner.field)
                        }
                        Text(macFallbackWord(seen, "settings.title", "Settings"))
                            .brand(28, 800)
                            .foregroundStyle(.white)
                            .accessibilityAddTraits(.isHeader)
                    }

                if loading {
                    ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 140)
                } else {
                    if pendingStepUp != nil {
                        stepUpCard
                    }

                    card(macFallbackWord(seen, "settings.playback", "Playback")) {
                        switchRow(macFallbackWord(seen, "settings.autoplay_next", "Autoplay next episode"), isOn: Binding(
                            get: { settings?.autoplayNext ?? true },
                            set: { v in save { $0.autoplayNext = v } }
                        ))
                        MacHairline()
                        switchRow(macFallbackWord(seen, "settings.autoplay_previews", "Autoplay previews"), isOn: Binding(
                            get: { settings?.autoplayPreviews ?? true },
                            set: { v in save { $0.autoplayPreviews = v } }
                        ))
                        if isSignedIn {
                            MacHairline()
                            Button {
                                shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                                historyCleared = true
                            } label: {
                                Text(macFallbackWord(seen, historyCleared ? "settings.cleared" : "settings.clear_history", historyCleared ? "Viewing history cleared." : "Clear viewing history"))
                                    .brand(13, 600)
                                    .foregroundStyle(historyCleared ? Muted : Join)
                                    .frame(minHeight: 26)
                            }
                            .buttonStyle(.plain)
                            .disabled(historyCleared)
                        }
                    }

                    card(macFallbackWord(seen, "settings.subtitles", "Subtitles")) {
                        // Live Subtitle Appearance preview (`09-account-settings-hierarchy-desktop-web.md`)
                        ZStack {
                            RoundedRectangle(cornerRadius: Corner.field, style: .continuous)
                                .fill(
                                    LinearGradient(
                                        colors: [Color(red: 0x13 / 255.0, green: 0x1A / 255.0, blue: 0x2A / 255.0), Color.black],
                                        startPoint: .topLeading,
                                        endPoint: .bottomTrailing
                                    )
                                )
                            Text(macFallbackWord(seen, "settings.subtitle_preview", "Subtitles will look like this."))
                                .brand((16 * previewStyle.fontScale).rounded(), 600)
                                .foregroundStyle(previewStyle.foregroundColor)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 6)
                                .background(
                                    previewStyle.hasSolidBackground ? Color.black.opacity(0.92) : Color.clear,
                                    in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous)
                                )
                        }
                        .frame(height: 64)
                        .macRim(Corner.field)

                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_size", "Text size")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleSizes, id: \.self) { size in
                                chip(macFallbackWord(seen, sizeKeys[size], "\(size + 1)"), active: currentSize == size) {
                                    save { var s = $0.subtitleStyle; s["size"] = "\(size)"; $0.subtitleStyle = s }
                                }
                            }
                        }
                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_color", "Text color")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleColors, id: \.self) { hex in
                                chip(macFallbackWord(seen, hex == "#ffd54f" ? "settings.color_yellow" : "settings.color_white", hex == "#ffd54f" ? "Yellow" : "White"), active: currentColor == hex) {
                                    save { var s = $0.subtitleStyle; s["color"] = hex; $0.subtitleStyle = s }
                                }
                            }
                        }
                        HStack(spacing: 8) {
                            Text(macFallbackWord(seen, "settings.subtitle_background", "Background")).brand(13, 600).foregroundStyle(Muted).frame(width: 110, alignment: .leading)
                            ForEach(subtitleBackgrounds, id: \.self) { bg in
                                chip(macFallbackWord(seen, bg == "black" ? "settings.bg_black" : "settings.bg_none", bg == "black" ? "Black" : "None"), active: currentBg == bg) {
                                    save { var s = $0.subtitleStyle; s["background"] = bg; $0.subtitleStyle = s }
                                }
                            }
                        }
                    }

                    if isSignedIn {
                        card(macFallbackWord(seen, "settings.devices", "Devices")) {
                            if let devices, !devices.isEmpty {
                                ForEach(devices, id: \.id) { device in
                                    if device.id != devices.first?.id { MacHairline() }
                                    deviceRow(device)
                                }
                            } else {
                                Text(macFallbackWord(seen, "error.not_found", "No connected devices."))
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
                                Spacer()
                                Button { shell.go(Address.activate) } label: {
                                    Text(macFallbackWord(seen, "settings.pair_tv", "Sign in on TV"))
                                        .brand(13, 700)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 14)
                                        .frame(height: 34)
                                        .background(Raised, in: MacRounded(Corner.button))
                                }
                                .buttonStyle(.plain)

                                Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                                    Text(macFallbackWord(seen, "settings.device_remove", "Sign Out"))
                                        .brand(13, 700)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 14)
                                        .frame(height: 34)
                                        .background(Raised, in: MacRounded(Corner.button))
                                }
                                .buttonStyle(.plain)

                                Button { shell.act(.signOut(ActionSignOut(everywhere: true))) } label: {
                                    Text(macFallbackWord(seen, "settings.sign_out_everywhere", "Sign out everywhere"))
                                        .brand(13, 700)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 14)
                                        .frame(height: 34)
                                        .background(Join, in: MacRounded(Corner.button))
                                }
                                .buttonStyle(.plain)
                            }

                            Divider().overlay(Color.white.opacity(0.08))

                            HStack {
                                Button { confirmDeleteAccount = true } label: {
                                    Text(macFallbackWord(seen, "settings.delete_account", "Delete account"))
                                        .brand(13, 700)
                                        .foregroundStyle(Join)
                                }
                                .buttonStyle(.plain)
                                .disabled(deletingAccount)
                                Spacer()
                            }
                        }
                    }
                }
                }
                .padding(.horizontal, margin)
                .padding(.vertical, 24)
                .frame(maxWidth: 860, alignment: .leading)
                .frame(maxWidth: .infinity, alignment: .center)
            }
            .scrollContentBackground(.hidden)
            .background(Back)
        }
        .alert(macFallbackWord(seen, "settings.delete_account.ask", "Permanently delete your account, all profiles, and viewing history?"), isPresented: $confirmDeleteAccount) {
            Button(macFallbackWord(seen, "common.cancel", "Cancel"), role: .cancel) {}
            Button(macFallbackWord(seen, "settings.delete_account", "Delete account"), role: .destructive) {
                Task { await deleteAccount() }
            }
        }
        .task {
            if settings == nil {
                let signedIn = seen.active != nil || !seen.profiles.isEmpty
                if signedIn {
                    async let s = shell.read("/v1/profiles/me/settings")
                    async let a = shell.read("/v1/account")
                    let (sRaw, aRaw) = await (s, a)
                    if let sRaw { settings = try? ProfileSettings(serializedBytes: sRaw) }
                    if let aRaw { account = try? Account(serializedBytes: aRaw) }
                    await reloadDevices()
                }
                loading = false
            }
        }
    }

    private var stepUpCard: some SwiftUI.View {
        card(macFallbackWord(seen, "settings.confirm_identity", "Confirm your password to continue")) {
            SecureField(macFallbackWord(seen, "signin.password", "Password"), text: $stepUpPassword)
                .textFieldStyle(.plain)
                .padding(10)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
                .accessibilityLabel(macFallbackWord(seen, "signin.password", "Password"))
                .onSubmit { Task { await confirmStepUp() } }

            if let stepUpError, !stepUpError.isEmpty {
                Text(stepUpError)
                    .brand(12, 500)
                    .foregroundStyle(Join)
            }

            HStack(spacing: 10) {
                Button {
                    Task { await confirmStepUp() }
                } label: {
                    Group {
                        if stepUpBusy {
                            ProgressView().tint(Back).scaleEffect(0.75)
                        } else {
                            Text(macFallbackWord(seen, "common.done", "Done"))
                                .brand(13, 700)
                                .foregroundStyle(Back)
                        }
                    }
                    .padding(.horizontal, 16)
                    .frame(height: 34)
                    .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .disabled(stepUpBusy || stepUpPassword.isEmpty)

                Button {
                    pendingStepUp = nil
                    stepUpPassword = ""
                    stepUpError = nil
                } label: {
                    Text(macFallbackWord(seen, "common.cancel", "Cancel"))
                        .brand(13, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 14)
                        .frame(height: 34)
                        .background(Raised, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .disabled(stepUpBusy)
            }
        }
    }

    private func reloadDevices() async {
        let (status, data) = await shell.askStatus("/v1/devices")
        if status == 403 {
            pendingStepUp = .loadDevices
        } else if (200...299).contains(status),
                  let list = try? DeviceList(serializedBytes: data) {
            devices = list.devices
        }
    }

    private func removeDevice(_ id: String) async {
        let encoded = id.addingPercentEncoding(
            withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))
        ) ?? id
        let (status, _) = await shell.sendStatus("DELETE", "/v1/devices?id=\(encoded)")
        if status == 403 {
            pendingStepUp = .removeDevice(id)
        } else if (200...299).contains(status) {
            await reloadDevices()
        }
    }

    private func deleteAccount() async {
        deletingAccount = true
        let (status, _) = await shell.sendStatus("DELETE", "/v1/account")
        deletingAccount = false
        if status == 403 {
            pendingStepUp = .deleteAccount
        } else if (200...299).contains(status) {
            shell.act(.signOut(ActionSignOut(everywhere: false)))
        }
    }

    private func confirmStepUp() async {
        guard !stepUpPassword.isEmpty, let action = pendingStepUp else { return }
        stepUpBusy = true
        stepUpError = nil
        let body = (try? Confirm.with { $0.password = stepUpPassword }.serializedData()) ?? Data()
        let (status, reply) = await shell.sendStatus("POST", "/v1/auth/confirm", body)
        stepUpBusy = false
        if (200...299).contains(status) {
            pendingStepUp = nil
            stepUpPassword = ""
            stepUpError = nil
            switch action {
            case .loadDevices:
                await reloadDevices()
            case .removeDevice(let id):
                await removeDevice(id)
            case .deleteAccount:
                await deleteAccount()
            }
        } else {
            if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
                stepUpError = macFallbackWord(seen, err.label, "That email or password is not right.")
            } else {
                stepUpError = macFallbackWord(seen, "error.sign_in", "That email or password is not right.")
            }
        }
    }

    private func save(_ mutate: (inout ProfileSettings) -> Void) {
        var next = settings ?? ProfileSettings.with {
            $0.autoplayNext = true
            $0.autoplayPreviews = true
        }
        mutate(&next)
        settings = next
        if !next.subtitleStyle.isEmpty {
            let style = next.subtitleStyle
            shell.player.wordsLook(
                size: Int(style["size"] ?? "") ?? 1,
                color: style["color"] ?? "#ffffff",
                background: style["background"] ?? "none"
            )
        }
        Task {
            if let body = try? next.serializedData() {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
        }
    }

    private func switchRow(_ label: String, isOn: Binding<Bool>) -> some SwiftUI.View {
        Toggle(isOn: isOn) {
            Text(label).brand(14, 500).foregroundStyle(.white)
        }
        .toggleStyle(MacSwitchStyle())
    }

    /// One signed-in device. The one in hand has a tick and names its system; `settings.device_current`
    /// is not used here, because in every language it says "this television".
    private func deviceRow(_ device: DeviceSession) -> some SwiftUI.View {
        HStack(spacing: 14) {
            Image(systemName: macDeviceSymbol(device.`class`))
                .font(.system(size: 19, weight: .regular))
                .foregroundStyle(.white.opacity(0.85))
                .frame(width: 30)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(macDeviceName(device)).brand(14, 700).foregroundStyle(.white)
                let line = macDeviceLine(device, language: seen.language)
                if !line.isEmpty {
                    Text(line).brand(12, 400).foregroundStyle(Muted)
                }
            }
            .accessibilityElement(children: .combine)
            .accessibilityValue(device.current ? seen.say("say.chosen") : "")
            Spacer()
            if device.current {
                Icon("icon_check", 17, tint: Accent)
            } else {
                Button { Task { await removeDevice(device.id) } } label: {
                    Text(macFallbackWord(seen, "settings.device_remove", "Sign Out"))
                        .brand(13, 600)
                        .foregroundStyle(Join)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .frame(minHeight: 40)
    }

    private func chip(_ label: String, active: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            Text(label)
                .brand(12, active ? 700 : 500)
                .foregroundStyle(active ? Back : .white)
                .padding(.horizontal, 14)
                .frame(height: 32)
                .background(active ? Color.white : Raised, in: RoundedRectangle(cornerRadius: Corner.chip, style: .continuous))
        }
        .buttonStyle(.plain)
        .saysItsWords(on: active)
    }

    private func card<C: SwiftUI.View>(_ title: String, @ViewBuilder content: () -> C) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).brand(12, 700).foregroundStyle(Muted).textCase(.uppercase)
            VStack(alignment: .leading, spacing: 12) { content() }
                .padding(18)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(white: 0.105), in: MacRounded(Corner.panel))
                .macRim(Corner.panel)
        }
    }
}

/// A switch drawn for a dark page, in place of the system's tick box. A reader still meets a switch:
/// what it is told is the system's own toggle.
struct MacSwitchStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        Drawn(configuration: configuration)
            .accessibilityRepresentation {
                Toggle(isOn: configuration.$isOn) { configuration.label }
            }
    }

    private struct Drawn: SwiftUI.View {
        let configuration: Configuration
        @State private var hovered = false

        var body: some SwiftUI.View {
            let on = configuration.isOn
            Button { configuration.isOn.toggle() } label: {
                HStack(spacing: 16) {
                    configuration.label
                    Spacer(minLength: 0)
                    // Leading and trailing, so the knob crosses the other way on a page that does.
                    ZStack(alignment: on ? .trailing : .leading) {
                        MacRounded(Corner.button)
                            .fill(on ? Accent : Color.white.opacity(hovered ? 0.26 : 0.18))
                        MacRounded(Corner.button)
                            .fill(Color.white)
                            .frame(width: 20, height: 20)
                            .shadow(color: .black.opacity(0.35), radius: 2, y: 1)
                            .padding(3)
                    }
                    .frame(width: 46, height: 26)
                    .animation(.easeOut(duration: 0.16), value: on)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .onHover { hovered = $0 }
        }
    }
}

/// What a device is called. A sign-in with a password carries no name of the device's own, only the
/// name of this family of apps, so the product's name stands in: it is the same word in every language.
func macDeviceName(_ device: DeviceSession) -> String {
    let name = device.name.trimmingCharacters(in: .whitespacesAndNewlines)
    guard name.isEmpty || name.lowercased() == "apple" else { return name }
    if device.current { return "Mac" }
    switch device.`class` {
    case .phone: return "iPhone"
    case .tablet: return "iPad"
    case .tv: return "Apple TV"
    default: return "Apple"
    }
}

/// The line under a device: the system of the one in hand, and the day any other was last seen.
func macDeviceLine(_ device: DeviceSession, language: String) -> String {
    if device.current {
        let os = ProcessInfo.processInfo.operatingSystemVersion
        return "macOS " + number("\(os.majorVersion).\(os.minorVersion)")
    }
    guard device.lastSeenMs > 0 else { return "" }
    let day = Date(timeIntervalSince1970: Double(device.lastSeenMs) / 1000)
    let written = day.formatted(.dateTime.day().month(.wide).year().locale(Locale(identifier: language.isEmpty ? "en" : language)))
    // In the digits the rest of the page uses.
    return number(written)
}

private func macDeviceSymbol(_ kind: DeviceClass) -> String {
    switch kind {
    case .phone: "iphone"
    case .tablet: "ipad"
    case .tv, .box: "tv"
    case .car: "car"
    case .web: "globe"
    default: "laptopcomputer"
    }
}
