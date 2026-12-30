import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The settings: the app's own page, and over it the page inside it the viewer has opened.
struct SettingsView: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var held = Held()

    var body: some View {
        let steps = place?.steps ?? []
        ZStack {
            // Under a page opened from elsewhere there is nothing of the viewer's to go back to.
            if (place?.floor ?? 0) == 0 {
                AppSettings(shell: shell, seen: seen, held: held, open: { place?.push($0) }, back: back)
                    .unread(!steps.isEmpty)
            }
            ForEach(Array(steps.enumerated()), id: \.offset) { at, step in
                StepView(shell: shell, seen: seen, held: held, step: step, open: { place?.push($0) }, back: back)
                    .id(step)
                    .unread(at < steps.count - 1)
                    .transition(at < (place?.floor ?? 0) ? .identity : comes(from: .trailing, still))
                    .zIndex(Double(at + 1))
            }
        }
    }

    private func back() {
        if place?.pop() != true { shell.back() }
    }
}

/// The page one step stands for. The gate opens some of them too, before anyone has come in.
struct StepView: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let step: SettingsStep
    let open: (SettingsStep) -> Void
    let back: () -> Void

    var body: some View {
        switch step {
        case .account: AccountPage(shell: shell, seen: seen, held: held, open: open, back: back)
        case .password: PasswordPage(shell: shell, seen: seen, back: back)
        case .devices: DevicesPage(shell: shell, seen: seen, held: held, back: back)
        case .transfer: TransferPage(shell: shell, seen: seen, back: back)
        case .addProfile: AddProfile(shell: shell, seen: seen, back: back)
        case .profile(let id): with(id) { EditProfile(shell: shell, seen: seen, held: held, person: $0, open: open, back: back) }
        case .language(let id): with(id) { DisplayLanguage(shell: shell, seen: seen, held: held, person: $0, back: back) }
        case .restrictions(let id): with(id) { AgeRatings(shell: shell, seen: seen, held: held, person: $0, back: back) }
        case .lock(let id): with(id) { ProfileLock(shell: shell, seen: seen, person: $0, back: back) }
        case .icon(let id): with(id) { PickIcon(shell: shell, seen: seen, person: $0, back: back) }
        case .spoken: SpokenLanguages(shell: shell, seen: seen, held: held, back: back)
        case .subtitles: SubtitleLook(shell: shell, seen: seen, held: held, back: back)
        case .network: CheckNetwork(shell: shell, seen: seen, back: back)
        case .policy(let id, let title):
            Reading(shell: shell, seen: seen, title: title, address: "/v1/help/policies/\(inAddress(id))", back: back)
        }
    }

    /// The person a page is about. A profile taken away while its page is open leaves nothing to
    /// draw, and the page goes back by itself.
    @ViewBuilder
    private func with(_ id: String, @ViewBuilder _ page: (Profile) -> some View) -> some View {
        if let person = seen.profiles.first(where: { $0.id == id }) { page(person) } else { Back.ignoresSafeArea() }
    }
}

/// The app's own settings: what concerns this device and the app on it (downloads, devices,
/// network, about), drawn with the rounded row cards of capture 161811.
private struct AppSettings: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let open: (SettingsStep) -> Void
    let back: () -> Void

    var body: some View {
        let words = seen.words
        let canManage = !seen.profiles.isEmpty && seen.profiles.first(where: { $0.id == seen.active })?.kids != true
        let wifiOnly = Binding<Bool>(
            get: { seen.downloads?.wifiOnly ?? true },
            set: { on in shell.act(Action.with { $0.downloadsWifiOnly = .with { $0.on = on } }) }
        )
        StepPage(title: words["settings.title"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 8) {
                if shell.downloads != nil {
                    GroupName(word: words["downloads.title"] ?? "", inset: false)
                    SwitchLine(
                        mark: .icon("icon_download"),
                        name: words["downloads.wifi_only"] ?? "",
                        help: words["downloads.wifi_only.help"] ?? "",
                        on: wifiOnly
                    )
                    StorageBar(shell: shell, seen: seen, words: words)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 14)
                        .background(Plate, in: RoundedRectangle(cornerRadius: Corner.card))
                        .overlay(RoundedRectangle(cornerRadius: Corner.card).stroke(Color.white.opacity(0.08), lineWidth: 1))
                }

                if canManage {
                    GroupName(word: words["settings.devices"] ?? "", inset: false)
                    OpenLine(mark: .phone, name: words["settings.devices"] ?? "") { open(.devices) }
                    OpenLine(mark: .icon("icon_cast"), name: words["settings.pair_tv"] ?? "") { shell.go(Address.activate) }
                }

                GroupName(word: words["help.network"] ?? "", inset: false)
                OpenLine(mark: .antenna, name: words["help.check"] ?? "") { open(.network) }
                OpenLine(mark: .icon("icon_question"), name: words["help.title"] ?? "") { shell.go(Address.help) }

                GroupName(word: words["settings.about"] ?? "", inset: false)
                SetLine(mark: .phone, name: words["help.device"] ?? "", help: device(words)) { EmptyView() }
                    .accessibilityElement(children: .combine)
                if canManage {
                    OpenLine(
                        mark: .icon("icon_person"),
                        name: words["settings.account"] ?? "",
                        help: held.account.value.map { "\(words["settings.account_email"] ?? ""): \($0.email)" } ?? ""
                    ) { open(.account) }
                }

                if !held.policies.isEmpty {
                    GroupName(word: words["help.policies"] ?? "", inset: false)
                    ForEach(held.policies, id: \.id) { policy in
                        OpenLine(mark: .page, name: policy.title) { open(.policy(policy.id, policy.title)) }
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 4)
        }
        .task {
            if canManage { await held.readAccount(shell) }
            await held.readPolicies(shell, seen.language)
        }
    }

    private func device(_ words: [String: String]) -> String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? ""
        let system = "\(UIDevice.current.systemName) \(UIDevice.current.systemVersion)"
        return [
            version.isEmpty ? "" : "\(words["help.app_version"] ?? ""): \(version)\(build.isEmpty ? "" : " (\(build))")",
            "\(words["help.software"] ?? ""): \(system)",
            "\(words["help.model"] ?? ""): \(modelName())",
        ].filter { !$0.isEmpty }.joined(separator: "\n")
    }
}

/// The name the maker gives this model, `iPhone16,2`, which is what someone helping has to know.
func modelName() -> String {
    var facts = utsname()
    uname(&facts)
    let bytes = withUnsafeBytes(of: &facts.machine) { Array($0.prefix { $0 != 0 }) }
    return String(decoding: bytes, as: UTF8.self)
}
