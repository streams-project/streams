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
                            .background(Color.white, in: MacRounded(Corner.button))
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
                                shell.go(macTitleAddress(item.tile.title))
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
                                    .background(Raised, in: MacRounded(Corner.button))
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
        let body = (try? NotificationRead.with { $0.upTo = item.id }.serializedData()) ?? Data()
        shell.send("POST", "/v1/notifications/read", body) { _, _ in
            shell.refreshNotifications()
        }
    }

    private func load() async {
        guard seen.active != nil || !seen.profiles.isEmpty else {
            items = []
            failed = false
            loading = false
            return
        }
        loading = true
        failed = false
        if let raw = await shell.read("/v1/notifications"),
           let feed = try? Notifications(serializedBytes: raw) {
            items = feed.items
            cursor = feed.hasCursor ? feed.cursor : nil
            hasMore = feed.hasMore_p
        } else {
            failed = true
        }
        loading = false
    }

    private func loadMore(_ c: String) async {
        if let raw = await shell.read("/v1/notifications?cursor=\(c)"),
           let feed = try? Notifications(serializedBytes: raw) {
            items.append(contentsOf: feed.items)
            cursor = feed.hasCursor ? feed.cursor : nil
            hasMore = feed.hasMore_p
        }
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
                        .overlay(RoundedRectangle(cornerRadius: Corner.field, style: .continuous).stroke(Color.white.opacity(0.08), lineWidth: 1))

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
                    } else {
                        card(macFallbackWord(seen, "help.server", "Server")) {
                            Text(seen.server.isEmpty ? "Local" : seen.server)
                                .brand(13, 500)
                                .foregroundStyle(.white)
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
                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: Corner.panel, style: .continuous).stroke(Color.white.opacity(0.08), lineWidth: 1))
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
                        .background(Color.white, in: MacRounded(Corner.button))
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
