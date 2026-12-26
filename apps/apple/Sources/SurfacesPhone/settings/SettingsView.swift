import Contract
import Ports
import SurfacesShared
import SwiftUI

struct SettingsView: View {
    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var account: Account?
    @State private var loading = true
    @State private var failed = false
    @State private var saving = false
    @State private var historyCleared = false
    @State private var confirmClearHistory = false
    @State private var confirmSignOutAll = false

    private let subtitleSizes = [0, 1, 2]
    private let subtitleColors = ["#ffffff", "#ffd54f"]
    private let subtitleBackgrounds = ["none", "black"]

    var body: some View {
        GeometryReader { proxy in
            let edge = pageEdge(proxy.size.width)
            VStack(spacing: 0) {
                header
                ScrollView {
                    VStack(alignment: .leading, spacing: 20) {
                        if loading {
                            ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160)
                        } else if failed {
                            errorState
                        } else {
                            playbackSection
                            subtitlesSection
                            devicesSection
                            accountSection
                        }
                    }
                    .padding(.horizontal, edge)
                    .padding(.vertical, 20)
                }
            }
            .background(Back.ignoresSafeArea())
        }
        .task { await load() }
        .alert(seen.say("settings.clear_history.ask"), isPresented: $confirmClearHistory) {
            Button(seen.say("common.cancel"), role: .cancel) {}
            Button(seen.say("settings.clear_history"), role: .destructive) {
                shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                historyCleared = true
            }
        }
        .alert(seen.say("settings.sign_out_everywhere.ask"), isPresented: $confirmSignOutAll) {
            Button(seen.say("common.cancel"), role: .cancel) {}
            Button(seen.say("settings.sign_out_everywhere"), role: .destructive) {
                shell.act(.signOut(ActionSignOut(everywhere: true)))
            }
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            Button { shell.back() } label: {
                Icon("icon_back", 22, tint: .white)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .says(seen.say("common.back"))

            Text(seen.say("settings.title"))
                .brand(20, 700)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            Spacer()

            if saving {
                ProgressView().tint(.white).scaleEffect(0.8)
            }
        }
        .padding(.horizontal, 12)
        .frame(height: 56)
        .background(Back.opacity(0.95))
    }

    private var playbackSection: some View {
        let autoplay = settings?.autoplayNext ?? true
        let previews = settings?.autoplayPreviews ?? true
        return sectionBox(seen.say("settings.playback")) {
            Toggle(isOn: Binding(
                get: { autoplay },
                set: { next in update { $0.autoplayNext = next } }
            )) {
                Text(seen.say("settings.autoplay_next"))
                    .brand(15, 500)
                    .foregroundStyle(.white)
            }
            .tint(Accent)
            .saysSwitch(seen.say("settings.autoplay_next"))

            Divider().overlay(Color.white.opacity(0.08))

            Toggle(isOn: Binding(
                get: { previews },
                set: { next in update { $0.autoplayPreviews = next } }
            )) {
                Text(seen.say("settings.autoplay_previews"))
                    .brand(15, 500)
                    .foregroundStyle(.white)
            }
            .tint(Accent)
            .saysSwitch(seen.say("settings.autoplay_previews"))

            Divider().overlay(Color.white.opacity(0.08))

            Button { confirmClearHistory = true } label: {
                HStack {
                    Text(seen.say(historyCleared ? "settings.cleared" : "settings.clear_history"))
                        .brand(15, 500)
                        .foregroundStyle(historyCleared ? Muted : .white)
                    Spacer()
                }
                .frame(minHeight: 36)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(historyCleared)
            .saysItsWords()
        }
    }

    private var subtitlesSection: some View {
        let style = settings?.subtitleStyle ?? [:]
        let currentSize = Int(style["size"] ?? "") ?? 1
        let currentColor = (style["color"] ?? "#ffffff").lowercased()
        let currentBg = style["background"] ?? "none"
        let sizeKeys = ["settings.size_small", "settings.size_medium", "settings.size_large"]

        return sectionBox(seen.say("settings.subtitles")) {
            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_size")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 8) {
                    ForEach(subtitleSizes, id: \.self) { size in
                        chip(seen.say(sizeKeys[size]), active: currentSize == size) {
                            update { var s = $0.subtitleStyle ?? [:]; s["size"] = "\(size)"; $0.subtitleStyle = s }
                        }
                    }
                }
            }

            Divider().overlay(Color.white.opacity(0.08))

            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_color")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 8) {
                    ForEach(subtitleColors, id: \.self) { hex in
                        let key = hex == "#ffd54f" ? "settings.color_yellow" : "settings.color_white"
                        chip(seen.say(key), active: currentColor == hex) {
                            update { var s = $0.subtitleStyle ?? [:]; s["color"] = hex; $0.subtitleStyle = s }
                        }
                    }
                }
            }

            Divider().overlay(Color.white.opacity(0.08))

            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_background")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 8) {
                    ForEach(subtitleBackgrounds, id: \.self) { bg in
                        chip(seen.say(bg == "black" ? "settings.bg_black" : "settings.bg_none"), active: currentBg == bg) {
                            update { var s = $0.subtitleStyle ?? [:]; s["background"] = bg; $0.subtitleStyle = s }
                        }
                    }
                }
            }
        }
    }

    private var devicesSection: some View {
        sectionBox(seen.say("settings.devices")) {
            if let devices, !devices.isEmpty {
                ForEach(Array(devices.enumerated()), id: \.element.id) { index, device in
                    if index > 0 { Divider().overlay(Color.white.opacity(0.08)) }
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(device.name).brand(15, 600).foregroundStyle(.white)
                            Text(device.`class`.rawValue).brand(12, 400).foregroundStyle(Muted)
                        }
                        Spacer()
                        if !device.current {
                            Button { removeDevice(device.id) } label: {
                                Text(seen.say("settings.device_remove"))
                                    .brand(13, 600)
                                    .foregroundStyle(Join)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 6)
                                    .background(Raised, in: Capsule())
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }
                    }
                }
            } else {
                Text(seen.say("help.contact.none"))
                    .brand(14, 400)
                    .foregroundStyle(Muted)
            }
        }
    }

    private var accountSection: some View {
        sectionBox(seen.say("settings.account")) {
            if let account {
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(account.firstName) \(account.lastName)").brand(15, 600).foregroundStyle(.white)
                    Text(account.email).brand(13, 400).foregroundStyle(Muted)
                }
                Divider().overlay(Color.white.opacity(0.08))
            }

            Button { shell.go(Address.profiles) } label: {
                HStack {
                    Text(seen.say("profiles.choose.phone")).brand(15, 500).foregroundStyle(.white)
                    Spacer()
                    Icon("icon_back", 16, tint: Muted).rotationEffect(.degrees(180))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()

            Divider().overlay(Color.white.opacity(0.08))

            Button { shell.go(Address.help) } label: {
                HStack {
                    Text(seen.say("help.title")).brand(15, 500).foregroundStyle(.white)
                    Spacer()
                    Icon("icon_back", 16, tint: Muted).rotationEffect(.degrees(180))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()

            Divider().overlay(Color.white.opacity(0.08))

            Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                Text(seen.say("settings.device_remove"))
                    .brand(15, 700)
                    .foregroundStyle(.white)
                    .frame(maxWidth: .infinity, minHeight: 38, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()

            Divider().overlay(Color.white.opacity(0.08))

            Button { confirmSignOutAll = true } label: {
                Text(seen.say("settings.sign_out_everywhere"))
                    .brand(15, 700)
                    .foregroundStyle(Join)
                    .frame(maxWidth: .infinity, minHeight: 38, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()
        }
    }

    private var errorState: some View {
        VStack(spacing: 12) {
            Text(seen.say("error.no_server")).brand(15, 500).foregroundStyle(Muted)
            Button {
                Task { await load() }
            } label: {
                Text(seen.say("error.try_again"))
                    .brand(14, 700)
                    .foregroundStyle(Back)
                    .padding(.horizontal, 20)
                    .frame(height: 40)
                    .background(Color.white, in: Capsule())
            }
            .buttonStyle(.plain)
            .saysItsWords()
        }
        .frame(maxWidth: .infinity, minHeight: 160)
    }

    private func sectionBox<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if !title.isEmpty {
                Text(title)
                    .brand(13, 700)
                    .foregroundStyle(Muted)
                    .textCase(.uppercase)
                    .accessibilityAddTraits(.isHeader)
            }
            VStack(alignment: .leading, spacing: 12) {
                content()
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
        }
    }

    private func chip(_ label: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .brand(13, active ? 700 : 500)
                .foregroundStyle(active ? Back : .white)
                .padding(.horizontal, 14)
                .frame(height: 34)
                .background(active ? Color.white : Raised, in: Capsule())
        }
        .buttonStyle(.plain)
        .saysItsWords(on: active)
    }

    private func load() async {
        loading = true
        failed = false
        async let sReq = shell.read("/v1/profiles/me/settings")
        async let dReq = shell.read("/v1/devices")
        async let aReq = shell.read("/v1/account")
        let (settingsText, devicesText, accountText) = await (sReq, dReq, aReq)
        if let settingsText, let parsed = try? JSONDecoder().decode(ProfileSettings.self, from: Data(settingsText.utf8)) {
            settings = parsed
        } else {
            failed = settingsText == nil
        }
        if let devicesText, let parsed = try? JSONDecoder().decode(DeviceList.self, from: Data(devicesText.utf8)) {
            devices = parsed.devices
        }
        if let accountText, let parsed = try? JSONDecoder().decode(Account.self, from: Data(accountText.utf8)) {
            account = parsed
        }
        loading = false
    }

    private func update(_ mutate: (inout ProfileSettings) -> Void) {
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
        saving = true
        Task {
            if let data = try? JSONEncoder().encode(next),
               let body = String(data: data, encoding: .utf8) {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
            saving = false
        }
    }

    private func removeDevice(_ id: String) {
        Task {
            let encoded = id.addingPercentEncoding(
                withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))
            ) ?? id
            _ = await shell.write("DELETE", "/v1/devices?id=\(encoded)", "")
            if let refreshed = await shell.read("/v1/devices"),
               let parsed = try? JSONDecoder().decode(DeviceList.self, from: Data(refreshed.utf8)) {
                devices = parsed.devices
            }
        }
    }
}
