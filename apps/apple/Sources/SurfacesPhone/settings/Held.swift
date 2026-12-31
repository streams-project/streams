import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// What the settings' pages read once and share, so going from one to another does not ask again.
@Observable
@MainActor
final class Held {
    /// Something asked of the server: not yet, on its way, refused, or here.
    enum Asked<Value> {
        case not, asking, refused
        case here(Value)

        var value: Value? { if case .here(let value) = self { value } else { nil } }
        var isRefused: Bool { if case .refused = self { true } else { false } }
    }

    private(set) var settings: Asked<ProfileSettings> = .not
    private(set) var account: Asked<Account> = .not
    private(set) var devices: Asked<[DeviceSession]> = .not
    private(set) var languages: Asked<[Language]> = .not
    private(set) var policies: [HelpPolicyLink] = []
    private(set) var limits: [String: ProfileLimits] = [:]
    /// The last write of the settings still on its way. A later one waits for it, so the server
    /// keeps them in the order the viewer chose them.
    private var writing: Task<Void, Never>?
    /// How many changes the viewer has made, so a read asked before one does not undo it.
    private var changes = 0

    func readSettings(_ shell: Shell) async {
        if settings.value == nil { settings = .asking }
        await writing?.value
        let asked = changes
        guard let found = await shell.read("/v1/profiles/me/settings", as: ProfileSettings.self) else {
            if settings.value == nil { settings = .refused }
            return
        }
        guard changes == asked else { return }
        settings = .here(found)
    }

    func readAccount(_ shell: Shell) async {
        if account.value == nil { account = .asking }
        if let found = await shell.read("/v1/account", as: Account.self) { account = .here(found) } else if account.value == nil { account = .refused }
    }

    func readLanguages(_ shell: Shell) async {
        guard languages.value == nil else { return }
        languages = .asking
        if let found = await shell.read("/v1/languages", as: LanguageList.self) { languages = .here(found.languages) } else { languages = .refused }
    }

    func readPolicies(_ shell: Shell, _ language: String) async {
        guard policies.isEmpty, let home = await shell.read("/v1/help" + inLanguage(language), as: HelpHome.self) else { return }
        policies = home.policies
    }

    func readLimits(_ shell: Shell, _ profile: String) async {
        if let found = await shell.read("/v1/profiles/\(profile)/limits", as: ProfileLimits.self) { limits[profile] = found }
    }

    func keep(_ found: ProfileLimits, for profile: String) { limits[profile] = found }

    /// Reads the signed in devices. The answer's status is given back, for a page that has to ask
    /// for the password first.
    func readDevices(_ shell: Shell) async -> Data? {
        if devices.value == nil { devices = .asking }
        let (status, body) = await shell.askStatus("/v1/devices")
        if (200...299).contains(status), let found = try? DeviceList(serializedBytes: body) {
            devices = .here(found.devices)
            return nil
        }
        if devices.value == nil { devices = .refused }
        return body
    }

    /// Changes the settings of the profile in use. They change at once, and go back if the server
    /// will not take them.
    func change(_ shell: Shell, _ change: (inout ProfileSettings) -> Void, refused: @escaping () -> Void) {
        guard var next = settings.value else { return }
        let old = next
        change(&next)
        guard next != old else { return }
        changes += 1
        settings = .here(next)
        look(shell, next)
        let before = writing
        writing = Task {
            await before?.value
            let body = (try? next.serializedData()) ?? Data()
            guard await shell.write("PATCH", "/v1/profiles/me/settings", body) == nil else { return }
            // A later choice stands on this one: only the last one's refusal takes anything back.
            guard settings.value == next else { return }
            settings = .here(old)
            look(shell, old)
            refused()
        }
    }

    private func look(_ shell: Shell, _ settings: ProfileSettings) {
        let style = SubtitleStyleConfig(from: settings.subtitleStyle)
        shell.player.wordsLook(size: style.sizeIndex, color: style.colorHex, background: style.background)
    }
}

/// The part of an address that asks for help in the viewer's language.
func inLanguage(_ language: String) -> String { language.isEmpty ? "" : "?lang=\(language)" }

/// A word as part of an address.
func inAddress(_ word: String) -> String {
    word.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))) ?? word
}

/// What to say about an answer that was a refusal: the server's own reason where there are words
/// for it, or that it did not work.
@MainActor
func refusal(_ body: Data?, _ seen: Seen) -> String {
    if let body, let why = try? ErrorBody(serializedBytes: body), !why.label.isEmpty {
        let said = seen.words[why.label] ?? seen.words["error." + why.label] ?? ""
        if !said.isEmpty { return said }
    }
    return seen.words["error.try_again"] ?? ""
}

/// Whether an answer was only that the password has to be given first.
func wantsPassword(_ status: Int, _ body: Data) -> Bool {
    guard status == 403 else { return false }
    guard let why = try? ErrorBody(serializedBytes: body), why.hasCode else { return true }
    return why.code == .stepUpRequired
}

/// Sends something the server may first want the account's password for, and asks for it when it
/// does (reference: note 08, every change to the account asks who it is before it is made).
@MainActor
func sendAsked(
    _ shell: Shell, _ seen: Seen, _ place: Place?,
    _ method: String, _ path: String, _ body: Data = Data(),
    done: @escaping (Data) -> Void, refused: @escaping (String) -> Void
) async {
    let (status, reply) = method == "GET" ? await shell.askStatus(path) : await shell.sendStatus(method, path, body)
    if (200...299).contains(status) { return done(reply) }
    guard let place, wantsPassword(status, reply) else { return refused(refusal(reply, seen)) }
    place.show {
        PasswordSheet(shell: shell, seen: seen) {
            // Asked for once. A second refusal is a refusal.
            Task { @MainActor in
                let (status, reply) = method == "GET" ? await shell.askStatus(path) : await shell.sendStatus(method, path, body)
                if (200...299).contains(status) { done(reply) } else { refused(refusal(reply, seen)) }
            }
        }
    }
}

/// Asks for the account's password before something that needs it.
struct PasswordSheet: View {
    let shell: Shell
    let seen: Seen
    var line: String = ""
    let then: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var password = ""
    @State private var working = false
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        FootSheet(title: words["settings.confirm_identity"] ?? "", closeSays: words["say.close"] ?? "") {
            VStack(spacing: 16) {
                if !line.isEmpty { Text(line).brand(15, 400).foregroundStyle(quietInk).frame(maxWidth: .infinity, alignment: .leading) }
                Typed(name: words["signin.password"] ?? "", text: $password, hidden: true, kind: .password, wrong: wrong != nil, submit: send)
                Wrong(word: wrong)
                FinishButton(word: words["common.done"] ?? "", working: working, go: send).disabled(password.isEmpty)
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 8)
        }
    }

    private func send() {
        guard !password.isEmpty, !working else { return }
        working = true
        wrong = nil
        Task {
            let body = (try? Confirm.with { $0.password = password }.serializedData()) ?? Data()
            let (status, reply) = await shell.sendStatus("POST", "/v1/auth/confirm", body)
            working = false
            guard (200...299).contains(status) else {
                password = ""
                wrong = status == 401 || status == 403 ? seen.words["error.sign_in"] : refusal(reply, seen)
                return
            }
            place?.close()
            then()
        }
    }
}
