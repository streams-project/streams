import Contract
import Ports
import SurfacesShared
import SwiftUI

struct MacNotificationsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    var body: some SwiftUI.View {
        let items = seen.screen?.sections.flatMap { $0.tiles ?? [] } ?? []
        VStack(alignment: .leading, spacing: 20) {
            Text(macFallbackWord(seen, "nav.notifications", "Notifications"))
                .brand(24, 800)
                .foregroundStyle(.white)
                .accessibilityAddTraits(.isHeader)

            if items.isEmpty {
                Text(macFallbackWord(seen, "notifications.empty", "You're all caught up."))
                    .brand(15, 500)
                    .foregroundStyle(Muted)
                    .frame(maxWidth: .infinity, minHeight: 160)
            } else {
                ScrollView {
                    VStack(spacing: 10) {
                        ForEach(items, id: \.title.rawValue) { tile in
                            Button {
                                shell.go(Address.title + macTitlePath(tile.title))
                            } label: {
                                HStack(spacing: 14) {
                                    RoundedRectangle(cornerRadius: Corner.card)
                                        .fill(Raised)
                                        .frame(width: 96, height: 54)
                                        .overlay {
                                            if let url = wide(tile.images) ?? tall(tile.images) {
                                                Art(shell.pictures, url, box: CGSize(width: 96, height: 54))
                                            }
                                        }
                                        .clipShape(RoundedRectangle(cornerRadius: Corner.card))
                                    Text(tile.name).brand(15, 600).foregroundStyle(.white)
                                    Spacer()
                                }
                                .padding(12)
                                .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(28)
    }
}

struct MacSettingsView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var loading = true

    var body: some SwiftUI.View {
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
                    }

                    card(macFallbackWord(seen, "settings.devices", "Devices")) {
                        if let devices, !devices.isEmpty {
                            ForEach(devices, id: \.id) { device in
                                HStack {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(device.name).brand(14, 700).foregroundStyle(.white)
                                        Text(device.`class`.rawValue).brand(12, 400).foregroundStyle(Muted)
                                    }
                                    Spacer()
                                    Button(macFallbackWord(seen, "common.remove", "Remove")) {
                                        Task {
                                            _ = await shell.write("DELETE", "/v1/devices/\(device.id)", "")
                                            await reloadDevices()
                                        }
                                    }
                                    .foregroundStyle(Join)
                                }
                            }
                        } else {
                            Text(macFallbackWord(seen, "settings.devices.empty", "No connected devices."))
                                .brand(14, 400)
                                .foregroundStyle(Muted)
                        }
                    }

                    card(macFallbackWord(seen, "settings.account", "Account")) {
                        HStack {
                            Text(seen.server.isEmpty ? "Local" : seen.server).brand(13, 400).foregroundStyle(Muted)
                            Spacer()
                            Button {
                                shell.act(.signOut(ActionSignOut(everywhere: false)))
                            } label: {
                                Text(macFallbackWord(seen, "settings.sign_out", "Sign Out"))
                                    .brand(14, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 16)
                                    .frame(height: 36)
                                    .background(Join, in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            .padding(28)
            .frame(maxWidth: 720, alignment: .leading)
        }
        .task {
            let s = await shell.read("/v1/profiles/me/settings")
            if let s { settings = try? JSONDecoder().decode(ProfileSettings.self, from: Data(s.utf8)) }
            await reloadDevices()
            loading = false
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
        Task {
            if let data = try? JSONEncoder().encode(next),
               let body = String(data: data, encoding: .utf8) {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
        }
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
