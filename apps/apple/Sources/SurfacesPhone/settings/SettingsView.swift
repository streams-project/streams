import Contract
import Ports
import SurfacesShared
import SwiftUI

struct SettingsView: View {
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
    @State private var failed = false
    @State private var saving = false
    @State private var historyCleared = false
    @State private var confirmClearHistory = false
    @State private var confirmSignOutAll = false
    @State private var confirmDeleteAccount = false
    @State private var deletingAccount = false
    @State private var pendingStepUp: StepUpAction? = nil
    @State private var stepUpPassword = ""
    @State private var stepUpBusy = false
    @State private var stepUpError: String? = nil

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
                            let signedIn = seen.active != nil || !seen.profiles.isEmpty || account != nil
                            if pendingStepUp != nil {
                                stepUpSection
                            }
                            playbackSection
                            subtitlesSection
                            if signedIn {
                                devicesSection
                                accountSection
                            } else {
                                visitorLinksSection
                            }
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
        .alert(seen.say("settings.delete_account.ask"), isPresented: $confirmDeleteAccount) {
            Button(seen.say("common.cancel"), role: .cancel) {}
            Button(seen.say("settings.delete_account"), role: .destructive) {
                Task { await deleteAccount() }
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

            if seen.active != nil || !seen.profiles.isEmpty || account != nil {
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
                            update { var s = $0.subtitleStyle; s["size"] = "\(size)"; $0.subtitleStyle = s }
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
                            update { var s = $0.subtitleStyle; s["color"] = hex; $0.subtitleStyle = s }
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
                            update { var s = $0.subtitleStyle; s["background"] = bg; $0.subtitleStyle = s }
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
                            Text(device.`class`.word).brand(12, 400).foregroundStyle(Muted)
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

            Button { shell.go(Address.activate) } label: {
                HStack {
                    Text(seen.say("settings.pair_tv")).brand(15, 500).foregroundStyle(.white)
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

            Divider().overlay(Color.white.opacity(0.08))

            Button { confirmDeleteAccount = true } label: {
                Text(seen.say("settings.delete_account"))
                    .brand(15, 700)
                    .foregroundStyle(Join)
                    .frame(maxWidth: .infinity, minHeight: 38, alignment: .leading)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(deletingAccount)
            .saysItsWords()
        }
    }

    private var visitorLinksSection: some View {
        sectionBox(seen.say("help.title")) {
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
        }
    }

    private var stepUpSection: some View {
        sectionBox(seen.say("settings.confirm_identity")) {
            SecureField(seen.say("signin.password"), text: $stepUpPassword)
                .padding(12)
                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.field))
                .foregroundStyle(.white)
                .accessibilityLabel(seen.say("signin.password"))
                .onSubmit { Task { await confirmStepUp() } }

            if let stepUpError, !stepUpError.isEmpty {
                Text(stepUpError)
                    .brand(13, 500)
                    .foregroundStyle(Join)
            }

            HStack(spacing: 12) {
                Button { Task { await confirmStepUp() } } label: {
                    Group {
                        if stepUpBusy {
                            ProgressView().tint(Back).scaleEffect(0.8)
                        } else {
                            Text(seen.say("common.done"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                        }
                    }
                    .padding(.horizontal, 20)
                    .frame(height: 40)
                    .background(Color.white, in: Capsule())
                }
                .buttonStyle(.plain)
                .disabled(stepUpBusy || stepUpPassword.isEmpty)
                .saysItsWords()

                Button {
                    pendingStepUp = nil
                    stepUpPassword = ""
                    stepUpError = nil
                } label: {
                    Text(seen.say("common.cancel"))
                        .brand(14, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 18)
                        .frame(height: 40)
                        .background(Raised, in: Capsule())
                }
                .buttonStyle(.plain)
                .disabled(stepUpBusy)
                .saysItsWords()
            }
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
        let signedIn = seen.active != nil || !seen.profiles.isEmpty
        guard signedIn else {
            loading = false
            return
        }
        async let sReq = shell.read("/v1/profiles/me/settings")
        async let dReq = shell.askStatus("/v1/devices")
        async let aReq = shell.read("/v1/account")
        let (settingsText, (devicesStatus, devicesBody), accountText) = await (sReq, dReq, aReq)
        if let settingsText, let parsed = try? ProfileSettings(serializedBytes: settingsText) {
            settings = parsed
        } else {
            failed = settingsText == nil
        }
        if devicesStatus == 403 {
            pendingStepUp = .loadDevices
        } else if (200...299).contains(devicesStatus), let parsed = try? DeviceList(serializedBytes: devicesBody) {
            devices = parsed.devices
        }
        if let accountText, let parsed = try? Account(serializedBytes: accountText) {
            account = parsed
        }
        loading = false
    }

    private func reloadDevices() async {
        let (status, body) = await shell.askStatus("/v1/devices")
        if status == 403 {
            pendingStepUp = .loadDevices
        } else if (200...299).contains(status), let parsed = try? DeviceList(serializedBytes: body) {
            devices = parsed.devices
        }
    }

    private func update(_ mutate: (inout ProfileSettings) -> Void) {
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
        saving = true
        Task {
            if let body = try? next.serializedData() {
                _ = await shell.write("PATCH", "/v1/profiles/me/settings", body)
            }
            saving = false
        }
    }

    private func removeDevice(_ id: String) {
        Task { await performRemoveDevice(id) }
    }

    private func performRemoveDevice(_ id: String) async {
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
                await performRemoveDevice(id)
            case .deleteAccount:
                await deleteAccount()
            }
        } else if let err = try? ErrorBody(serializedBytes: reply), !err.label.isEmpty {
            stepUpError = seen.say(err.label)
        } else {
            stepUpError = seen.say("error.sign_in")
        }
    }
}
