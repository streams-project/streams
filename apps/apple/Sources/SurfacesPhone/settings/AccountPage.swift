import Contract
import Ports
import SurfacesShared
import SwiftUI
import UniformTypeIdentifiers

/// The account: whose it is, how it is kept safe, where it is signed in, and the ways to leave it
/// (reference: note 08, "Account": cards of lines under group names, the ways out edged at the foot).
struct AccountPage: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let open: (SettingsStep) -> Void
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var leavingAll = false
    @State private var deleting = false
    @State private var working = false

    var body: some View {
        let words = seen.words
        StepPage(title: words["settings.account"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 8) {
                if held.account.isRefused {
                    Problem(title: words["error.no_server"] ?? "", action: words["say.try_again"] ?? "") { Task { await held.readAccount(shell) } }
                        .padding(.vertical, 40)
                } else {
                    who(words)
                }
                OpenLine(mark: .icon("icon_locked"), name: words["recover.new"] ?? "") { open(.password) }

                group(words["settings.devices"])
                OpenLine(mark: .phone, name: words["settings.devices"] ?? "") { open(.devices) }
                OpenLine(mark: .icon("icon_cast"), name: words["settings.pair_tv"] ?? "") { shell.go(Address.activate) }

                group(words["settings.privacy"])
                if seen.profiles.contains(where: { !$0.main }) {
                    OpenLine(mark: .icon("icon_share"), name: words["settings.transfer"] ?? "", help: words["settings.transfer.help"] ?? "") { open(.transfer) }
                }
                OpenLine(mark: .icon("icon_download"), name: words["settings.export"] ?? "", help: words["settings.export.help"] ?? "", go: export)

                VStack(spacing: 12) {
                    EdgedButton(word: words["settings.sign_out_everywhere"] ?? "") { leavingAll = true }
                    EdgedButton(word: words["settings.delete_account"] ?? "", danger: true) { deleting = true }
                }
                .padding(.top, 32)
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .disabled(working)
        }
        .task { await held.readAccount(shell) }
        .alert(words["settings.sign_out_everywhere"] ?? "", isPresented: $leavingAll) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.device_remove"] ?? "", role: .destructive) { shell.act(.signOut(ActionSignOut(everywhere: true))) }
        } message: {
            Text(words["settings.sign_out_everywhere.ask_here"] ?? "")
        }
        .alert(words["settings.delete_account"] ?? "", isPresented: $deleting) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.delete_account"] ?? "", role: .destructive, action: delete)
        } message: {
            Text(words["settings.delete_account.ask"] ?? "")
        }
    }

    private func who(_ words: [String: String]) -> some View {
        let account = held.account.value
        let name = [account?.firstName ?? "", account?.lastName ?? ""].filter { !$0.isEmpty }.joined(separator: " ")
        return SetLine(mark: .icon("icon_person"), name: name.isEmpty ? " " : name, help: account?.email ?? " ") { EmptyView() }
            .accessibilityElement(children: .combine)
    }

    private func group(_ word: String?) -> some View {
        Text(word ?? "")
            .brand(16, 700)
            .foregroundStyle(.white)
            .accessibilityAddTraits(.isHeader)
            .padding(.top, 24)
            .padding(.bottom, 4)
    }

    private func delete() {
        working = true
        Task {
            await sendAsked(shell, seen, place, "DELETE", "/v1/account") { _ in
                shell.act(.signOut(ActionSignOut(everywhere: false)))
            } refused: { place?.say($0) }
            working = false
        }
    }

    /// The copy is asked for and offered.
    private func export() {
        working = true
        Task {
            await sendAsked(shell, seen, place, "GET", "/v1/account/export") { body in
                guard let copy = try? AccountExport(serializedBytes: body), let json = try? copy.jsonUTF8Data() else { return }
                let brand = seen.brand.lowercased().filter(\.isLetter)
                place?.show { CopySheet(seen: seen, copy: AccountCopy(name: "\(brand.isEmpty ? "account" : brand)-account.json", json: json)) }
            } refused: { place?.say($0) }
            working = false
        }
    }
}

#if !os(tvOS)
/// The copy as the system hands it on. It is held in memory and nowhere else: the system writes a
/// file of its own for whoever the viewer gives it to, and nothing of the account stays behind.
private struct AccountCopy: Transferable {
    let name: String
    let json: Data

    static var transferRepresentation: some TransferRepresentation {
        DataRepresentation(exportedContentType: .json) { $0.json }.suggestedFileName { $0.name }
    }
}
#else
private struct AccountCopy {
    let name: String
    let json: Data
}
#endif

/// The copy of the account, ready to be kept somewhere.
private struct CopySheet: View {
    let seen: Seen
    let copy: AccountCopy

    var body: some View {
        let words = seen.words
        FootSheet(title: words["settings.export"] ?? "", closeSays: words["say.close"] ?? "") {
            #if !os(tvOS)
            ShareLink(item: copy, preview: SharePreview(copy.name)) {
                HStack(spacing: 27) {
                    Icon("icon_share", 24)
                    Text(copy.name).brand(17, 400).foregroundStyle(.white)
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 12)
                .frame(minHeight: 56)
            }
            .buttonStyle(Pressed())
            .saysItsWords()
            #endif
        }
    }
}

/// Where the account is signed in, this device first, each with a way to sign it out.
struct DevicesPage: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var leaving: DeviceSession?
    @State private var leavingOthers = false

    var body: some View {
        let words = seen.words
        let devices = (held.devices.value ?? []).sorted { $0.current && !$1.current }
        StepPage(title: words["settings.devices"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(spacing: 8) {
                if held.devices.isRefused {
                    Problem(title: words["error.no_server"] ?? "", action: words["say.try_again"] ?? "", go: read).padding(.vertical, 40)
                } else if held.devices.value == nil {
                    ProgressView().tint(.white).frame(maxWidth: .infinity, minHeight: 160).accessibilityLabel(words["say.loading"] ?? "")
                }
                ForEach(devices, id: \.id) { device in
                    SetLine(mark: device.class == .tv || device.class == .box ? .icon("icon_cast") : .phone, name: device.name, help: when(device)) {
                        if !device.current {
                            QuietButton(word: words["settings.device_remove"] ?? "", high: 36) { leaving = device }
                        }
                    }
                }
                if devices.count > 1 {
                    EdgedButton(word: words["settings.devices_sign_out_others"] ?? "") { leavingOthers = true }.padding(.top, 24)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
        }
        .task { read() }
        .alert(words["settings.device_remove.ask"] ?? "", isPresented: Binding(get: { leaving != nil }, set: { if !$0 { leaving = nil } }), presenting: leaving) { device in
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.device_remove"] ?? "", role: .destructive) { remove("/v1/devices?id=\(inAddress(device.id))") }
        } message: { Text($0.name) }
        .alert(words["settings.devices_sign_out_others.ask"] ?? "", isPresented: $leavingOthers) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.device_remove"] ?? "", role: .destructive) { remove("/v1/devices") }
        }
    }

    /// When the device was last here, in the viewer's own words for days and hours.
    private func when(_ device: DeviceSession) -> String {
        guard device.hasLastSeenMs, device.lastSeenMs > 0 else { return "" }
        let words = DateFormatter()
        words.locale = Locale(identifier: "\(Speaking.code)@numbers=\(Speaking.digits)")
        words.dateStyle = .medium
        words.timeStyle = .short
        words.doesRelativeDateFormatting = true
        return words.string(from: Date(timeIntervalSince1970: Double(device.lastSeenMs) / 1000))
    }

    private func read() {
        Task {
            guard let why = await held.readDevices(shell), wantsPassword(403, why), (try? ErrorBody(serializedBytes: why))?.hasCode == true else { return }
            place?.show { PasswordSheet(shell: shell, seen: seen) { Task { _ = await held.readDevices(shell) } } }
        }
    }

    private func remove(_ path: String) {
        Task {
            await sendAsked(shell, seen, place, "DELETE", path) { _ in
                Task { _ = await held.readDevices(shell) }
            } refused: { place?.say($0) }
        }
    }
}

/// Choosing a new password for the account. Who it is gets asked for by the server first.
struct PasswordPage: View {
    let shell: Shell
    let seen: Seen
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var password = ""
    @State private var working = false
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        let least = Int(seen.limits.passwordMin)
        StepPage(title: words["recover.new"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 12) {
                Typed(name: words["signin.new_password"] ?? "", text: $password, hidden: true, kind: .newPassword, wrong: wrong != nil) { save(least) }
                if least > 0 {
                    Text((words["signup.password.hint"] ?? "").fill("n", number(least))).brand(13, 400).foregroundStyle(quietInk)
                }
                Wrong(word: wrong)
                FinishButton(word: words["common.save"] ?? "", working: working) { save(least) }
                    .disabled(password.isEmpty)
                    .padding(.top, 12)
            }
            .padding(16)
        }
    }

    private func save(_ least: Int) {
        guard password.count >= max(1, least) else { return wrong = seen.words["error.password"] }
        working = true
        wrong = nil
        Task {
            let body = (try? PasswordChange.with { $0.newPassword = password }.serializedData()) ?? Data()
            await sendAsked(shell, seen, place, "POST", "/v1/account/password", body) { _ in back() } refused: { wrong = $0 }
            working = false
        }
    }
}

/// Moving a profile, with its list and what it has watched, to another account.
struct TransferPage: View {
    let shell: Shell
    let seen: Seen
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var chosen: String?
    @State private var email = ""
    @State private var asking = false
    @State private var working = false
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        StepPage(title: words["settings.transfer"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 16) {
                Text(words["settings.transfer.help"] ?? "").brand(15, 400).foregroundStyle(quietInk).padding(.horizontal, 16)
                VStack(spacing: 0) {
                    ForEach(seen.profiles.filter { !$0.main }, id: \.id) { person in
                        ChoiceLine(name: person.name, chosen: chosen == person.id) { chosen = person.id }
                    }
                }
                VStack(spacing: 12) {
                    Typed(name: words["settings.transfer.email"] ?? "", text: $email, kind: .emailAddress, keys: .emailAddress, wrong: wrong != nil)
                    Wrong(word: wrong)
                    FinishButton(word: words["settings.transfer"] ?? "", working: working) { asking = true }
                        .disabled(chosen == nil || !email.contains("@"))
                }
                .padding(.horizontal, 16)
            }
            .padding(.top, 12)
        }
        .alert(words["settings.transfer"] ?? "", isPresented: $asking) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.transfer"] ?? "", role: .destructive, action: move)
        } message: { Text(words["settings.transfer.ask"] ?? "") }
    }

    private func move() {
        guard let chosen else { return }
        working = true
        wrong = nil
        Task {
            let body = (try? ProfileTransfer.with { $0.toAccountEmail = email.trimmingCharacters(in: .whitespaces) }.serializedData()) ?? Data()
            await sendAsked(shell, seen, place, "POST", "/v1/profiles/\(chosen)/transfer", body) { _ in
                shell.keepAll(seen.profiles.filter { $0.id != chosen })
                place?.say(seen.words["settings.transfer.done"] ?? "")
                back()
            } refused: { wrong = $0 }
            working = false
        }
    }
}
