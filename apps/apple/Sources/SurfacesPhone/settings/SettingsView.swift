import Contract
import Ports
import SurfacesShared
import SwiftUI

struct SettingsView: View {
    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var loading = true
    @State private var failed = false
    @State private var saving = false

    private let subtitleSizes = [0, 1, 2]
    private let subtitleColors = ["#ffffff", "#ffd54f", "#80d8ff"]
    private let subtitleBackgrounds = ["none", "semi", "solid"]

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
    }

    private var header: some View {
        HStack(spacing: 12) {
            Button { shell.back() } label: {
                Icon("icon_back", 22, tint: .white)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .says(seen.say("player.back"))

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
        }
    }

    private var subtitlesSection: some View {
        let style = settings?.subtitleStyle ?? [:]
        let currentSize = Int(style["size"] ?? "") ?? 1
        let currentColor = (style["color"] ?? "#ffffff").lowercased()
        let currentBg = style["background"] ?? "none"

        return sectionBox(seen.say("player.subtitles")) {
            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_size")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 8) {
                    ForEach(subtitleSizes, id: \.self) { size in
                        chip(number(size + 1), active: currentSize == size) {
                            update { var s = $0.subtitleStyle ?? [:]; s["size"] = "\(size)"; $0.subtitleStyle = s }
                        }
                    }
                }
            }

            Divider().overlay(Color.white.opacity(0.08))

            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_color")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 12) {
                    ForEach(subtitleColors, id: \.self) { hex in
                        Button {
                            update { var s = $0.subtitleStyle ?? [:]; s["color"] = hex; $0.subtitleStyle = s }
                        } label: {
                            Circle()
                                .fill(colorFromHex(hex))
                                .frame(width: 30, height: 30)
                                .overlay(Circle().stroke(currentColor == hex ? Accent : Color.white.opacity(0.25), lineWidth: currentColor == hex ? 3 : 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            Divider().overlay(Color.white.opacity(0.08))

            VStack(alignment: .leading, spacing: 10) {
                Text(seen.say("settings.subtitle_bg")).brand(13, 600).foregroundStyle(Muted)
                HStack(spacing: 8) {
                    ForEach(subtitleBackgrounds, id: \.self) { bg in
                        chip(seen.say("settings.subtitle_bg.\(bg)"), active: currentBg == bg) {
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
                        Button {
                            removeDevice(device.id)
                        } label: {
                            Text(seen.say("common.remove"))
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
            } else {
                Text(seen.say("settings.devices.empty"))
                    .brand(14, 400)
                    .foregroundStyle(Muted)
            }
        }
    }

    private var accountSection: some View {
        sectionBox(seen.say("settings.account")) {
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
                    Text(seen.say("door.help")).brand(15, 500).foregroundStyle(.white)
                    Spacer()
                    Icon("icon_back", 16, tint: Muted).rotationEffect(.degrees(180))
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()

            Divider().overlay(Color.white.opacity(0.08))

            Button { shell.act(.signOut(ActionSignOut(everywhere: false))) } label: {
                Text(seen.say("settings.sign_out"))
                    .brand(15, 700)
                    .foregroundStyle(Join)
                    .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .saysItsWords()
        }
    }

    private var errorState: some View {
        VStack(spacing: 12) {
            Text(seen.say("error.offline")).brand(15, 500).foregroundStyle(Muted)
            Button {
                Task { await load() }
            } label: {
                Text(seen.say("common.retry"))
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

    private func colorFromHex(_ hex: String) -> Color {
        guard hex.hasPrefix("#"), hex.count == 7, let value = Int(hex.dropFirst(), radix: 16) else { return .white }
        return Color(
            red: Double((value >> 16) & 0xFF) / 255.0,
            green: Double((value >> 8) & 0xFF) / 255.0,
            blue: Double(value & 0xFF) / 255.0
        )
    }

    private func load() async {
        loading = true
        failed = false
        let settingsText = await shell.read("/v1/profiles/me/settings")
        let devicesText = await shell.read("/v1/devices")
        if let settingsText, let parsed = try? JSONDecoder().decode(ProfileSettings.self, from: Data(settingsText.utf8)) {
            settings = parsed
        } else {
            failed = settingsText == nil
        }
        if let devicesText, let parsed = try? JSONDecoder().decode(DeviceList.self, from: Data(devicesText.utf8)) {
            devices = parsed.devices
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
            _ = await shell.write("DELETE", "/v1/devices/\(id)", "")
            if let refreshed = await shell.read("/v1/devices"),
               let parsed = try? JSONDecoder().decode(DeviceList.self, from: Data(refreshed.utf8)) {
                devices = parsed.devices
            }
        }
    }
}
