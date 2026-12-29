import AppKit
import Contract
import Ports
import SurfacesShared
import SwiftProtobuf
import SwiftUI

/// The places of the account pages, in the order the menu lists them.
enum MacPlace: CaseIterable {
    case account, devices, profiles, playback, languages, subtitles, privacy

    /// The places a viewer has. A kids profile has no account and no devices, and a visitor has only
    /// the language.
    static func shown(signedIn: Bool, kids: Bool) -> [MacPlace] {
        guard signedIn else { return [.languages] }
        return kids ? [.playback, .languages, .subtitles, .privacy] : allCases
    }

    var word: String {
        switch self {
        case .account: "settings.account"
        case .devices: "settings.devices"
        case .profiles: "profiles.manage"
        case .playback: "settings.playback"
        case .languages: "settings.languages"
        case .subtitles: "settings.subtitles"
        case .privacy: "settings.privacy"
        }
    }

    var drawing: MacDrawing {
        switch self {
        case .account: .shared("icon_person")
        case .devices: .devices
        case .profiles: .shared("icon_face")
        case .playback: .preview
        case .languages: .globe
        case .subtitles: .subtitles
        case .privacy: .shared("icon_locked")
        }
    }
}

/// What the account pages sent the viewer to the page of faces for.
enum MacSent: Equatable { case profile(String), add }

/// The colour the server keeps for yellow words, and the one these apps kept before it.
private let yellowKept = (now: "#ffff00", before: "#ffd54f")

/// The profiles that may move to another account: never the main one, and none at all when it is the
/// only one. The server refuses both.
func macMayMove(_ profiles: [Profile]) -> [Profile] {
    profiles.count > 1 ? profiles.filter { !$0.main } : []
}

/// An address worth sending: trimmed, one `@` with something on each side, no spaces. The server
/// decides whether an account has it.
func macPlausibleEmail(_ raw: String) -> String? {
    let email = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    let halves = email.split(separator: "@", omittingEmptySubsequences: false)
    guard halves.count == 2, halves.allSatisfy({ !$0.isEmpty }), !email.contains(where: \.isWhitespace) else { return nil }
    return email
}

/// Keep these words as a file of this name in the viewer's own Downloads folder, beside and never over
/// one that is there. False where it could not be written.
func macKeepFile(_ name: String, _ body: Data, in folder: URL? = nil) -> Bool {
    guard let folder = folder ?? FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first else { return false }
    let stem = (name as NSString).deletingPathExtension, end = (name as NSString).pathExtension
    for copy in 1..<100 {
        let file = folder.appendingPathComponent(copy == 1 ? name : "\(stem)-\(copy).\(end)")
        do {
            try body.write(to: file, options: .withoutOverwriting)
            return true
        } catch CocoaError.fileWriteFileExists {
            continue
        } catch {
            return false
        }
    }
    return false
}

/// The account pages: a list of places down the side, and the one that is open beside it. These are the
/// web's own (`apps/web/src/surfaces/settings.rs`), number for number.
struct MacSettingsView: SwiftUI.View {
    /// What asked the server something it wants to know the viewer for first.
    private enum Retry: Equatable {
        case devices, removeDevice(String), removeOthers, deleteAccount, export, transfer
    }

    private enum Asking: Equatable { case removeDevice(String), removeOthers, everywhere, deleteAccount, history }
    private enum Moving: Equatable { case shut, form, asking(String, String) }

    let shell: Shell
    let seen: Seen
    @Binding var place: MacPlace
    /// Open one profile's own page, or the page that adds one, which is the page of faces.
    let toFaces: (MacSent) -> Void

    @State private var settings: ProfileSettings?
    @State private var devices: [DeviceSession]?
    @State private var devicesFailed = false
    @State private var account: Account?
    @State private var languages: [Language] = []
    @State private var hello: Hello?
    @State private var asking: Asking?
    @State private var historyCleared = false

    @State private var personal: Bool?
    @State private var personalTrouble: String?
    @State private var exporting = false
    @State private var exported: Bool?
    @State private var exportTrouble: String?
    @State private var moving = Moving.shut
    @State private var moveFrom = ""
    @State private var moveTo = ""
    @State private var moveTrouble: String?
    @State private var moved = false

    @State private var retry: Retry?
    @State private var usesCode = false
    @State private var password = ""
    @State private var code = ""
    @State private var stepUpFailed = false
    @State private var stepUpBusy = false
    @FocusState private var focus: MacEntry?

    init(shell: Shell, seen: Seen, place: Binding<MacPlace> = .constant(.account), toFaces: @escaping (MacSent) -> Void = { _ in }) {
        self.shell = shell
        self.seen = seen
        _place = place
        self.toFaces = toFaces
    }

    private var signedIn: Bool { seen.active != nil || !seen.profiles.isEmpty }
    private var kids: Bool { seen.profiles.first { $0.id == seen.active }?.kids == true }
    private var shown: [MacPlace] { MacPlace.shown(signedIn: signedIn, kids: kids) }
    private var open: MacPlace { shown.contains(place) ? place : shown[0] }

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let block = MacAccount.block(geo.size.width)
            let edge = (geo.size.width - block) / 2
            let menu = block * MacAccount.menu
            ZStack(alignment: .topLeading) {
                MacAccountScroll {
                    VStack(alignment: .leading, spacing: 0) {
                        MacPageName(words: seen.say(open.word))
                        page
                    }
                    .frame(width: block - menu - MacAccount.between, alignment: .leading)
                    .padding(.leading, edge + menu + MacAccount.between)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .id(open)
                // The menu stays where it is while the page beside it moves.
                places
                    .frame(width: menu, alignment: .leading)
                    .padding(.leading, edge)
                    .padding(.top, MacAccount.top)
                if retry != nil { stepUp }
            }
        }
        .background(Back)
        .task { await load() }
        .task(id: open) {
            if open == .devices, devices == nil { await reloadDevices() }
        }
        .onChange(of: open) { _, _ in
            // A question asked on one place is not still open when the viewer comes back to it.
            asking = nil
            historyCleared = false
        }
    }

    private var places: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            MacMenuLine(drawing: .shared("icon_back"), word: seen.say("common.back")) { shell.back() }
                .keyboardShortcut(retry == nil ? .init(.escape, modifiers: []) : nil)
                .padding(.bottom, 16)
                .accessibilityIdentifier("settings.back")
            ForEach(shown, id: \.self) { one in
                MacMenuLine(drawing: one.drawing, word: seen.say(one.word), open: one == open) { place = one }
                    .accessibilityIdentifier(one.word)
            }
        }
    }

    @ViewBuilder private var page: some SwiftUI.View {
        switch open {
        case .account: accountPage
        case .devices: devicesPage
        case .profiles: profilesPage
        case .playback: playbackPage
        case .languages: languagesPage
        case .subtitles: subtitlesPage
        case .privacy: privacyPage
        }
    }

    private func confirm(_ key: String, grave: Bool = false, go: @escaping () -> Void) -> some SwiftUI.View {
        MacConfirm(ask: seen.say(key), yes: seen.say("common.done"), no: seen.say("common.cancel"), grave: grave) {
            asking = nil
            go()
        } leave: {
            asking = nil
        }
    }

    private var tv: some SwiftUI.View {
        MacAccountRow(drawing: .screen, name: seen.say("settings.pair_tv")) { shell.go(Address.activate) }
    }

    // MARK: The account

    @ViewBuilder private var accountPage: some SwiftUI.View {
        let name = account.map { "\($0.firstName) \($0.lastName)".trimmingCharacters(in: .whitespaces) } ?? ""
        MacCard {
            if !name.isEmpty { MacFact(drawing: .shared("icon_person"), name: seen.say("settings.account_name"), help: name) }
            MacFact(drawing: .mail, name: seen.say("settings.account_email"), help: account?.email ?? "").parted(!name.isEmpty)
        }
        MacPartName(words: seen.say("settings.title"))
        MacCard {
            tv
            ForEach([MacPlace.devices, .profiles, .privacy], id: \.self) { to in
                MacAccountRow(drawing: to.drawing, name: seen.say(to.word)) { place = to }.parted()
            }
        }
        if asking == .deleteAccount {
            MacCard {
                confirm("settings.delete_account.ask", grave: true) { Task { await deleteAccount() } }
            }
            .padding(.top, 24)
        } else {
            MacGraveWord(word: seen.say("settings.delete_account")) { asking = .deleteAccount }
                .padding(.top, 24)
        }
    }

    // MARK: The devices

    @ViewBuilder private var devicesPage: some SwiftUI.View {
        if devicesFailed {
            quiet("problem-failed")
        } else if devices == nil {
            quiet("say.loading")
        }
        if let devices, !devices.isEmpty {
            MacCard {
                ForEach(Array(devices.enumerated()), id: \.element.id) { at, device in
                    deviceRow(device).parted(at > 0)
                }
            }
        }
        MacCard {
            tv
            if devices?.contains(where: { !$0.current }) == true {
                if asking == .removeOthers {
                    confirm("settings.devices_sign_out_others.ask") { Task { await remove("others=true", .removeOthers) } }.parted()
                } else {
                    MacAccountRow(drawing: .shared("icon_leave"), name: seen.say("settings.devices_sign_out_others")) { asking = .removeOthers }.parted()
                }
            }
            if asking == .everywhere {
                confirm("settings.sign_out_everywhere.ask") { shell.act(.signOut(ActionSignOut(everywhere: true))) }.parted()
            } else {
                MacAccountRow(drawing: .shared("icon_leave"), name: seen.say("settings.sign_out_everywhere")) { asking = .everywhere }.parted()
            }
        }
        .padding(.top, 32)
    }

    private func quiet(_ key: String) -> some SwiftUI.View {
        Text(seen.say(key)).line(14, high: 21).foregroundStyle(.white.opacity(MacAccount.soft))
    }

    /// One signed-in device. The one in hand has a tick and names its system; `settings.device_current`
    /// is not used here, because in every language it says "this television".
    @ViewBuilder private func deviceRow(_ device: DeviceSession) -> some SwiftUI.View {
        if asking == .removeDevice(device.id) {
            confirm("settings.device_remove.ask") { Task { await removeDevice(device.id) } }
        } else {
            MacRowWords(name: macDeviceName(device), help: macDeviceLine(device, language: seen.language)) {
                MacDrawn(drawing: .devices)
            } end: {
                if device.current {
                    MacRowMark(end: .chosen)
                } else {
                    MacSmallButton(word: seen.say("settings.device_remove")) { asking = .removeDevice(device.id) }
                }
            }
            .accessibilityElement(children: device.current ? .combine : .contain)
            .accessibilityValue(device.current ? seen.say("say.chosen") : "")
        }
    }

    // MARK: The profiles

    private var profilesPage: some SwiftUI.View {
        MacCard {
            ForEach(Array(seen.profiles.enumerated()), id: \.element.id) { at, one in
                let on = one.id == seen.active
                Button { toFaces(.profile(one.id)) } label: {
                    MacRowWords(name: one.name, help: one.kids ? seen.say("profile.age.kids") : nil, locked: one.hasPin_p) {
                        face(one)
                    } end: {
                        MacRowMark(end: on ? .chosenOnward : .onward)
                    }
                }
                .buttonStyle(MacRowStyle())
                .saysItsWords(on: on)
                .parted(at > 0)
            }
            if macCanAddProfile(count: seen.profiles.count, hello: hello) {
                VStack(spacing: 12) {
                    MacWideButton(word: seen.say("profile.add")) { toFaces(.add) }
                    Text(macFallbackWord(seen, "profile.add.help", ""))
                        .line(14, high: 21)
                        .foregroundStyle(.white.opacity(MacAccount.soft))
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(MacAccount.side)
                .frame(maxWidth: .infinity)
                .parted()
            }
        }
    }

    private func face(_ one: Profile) -> some SwiftUI.View {
        ProfileAvatar(pictures: shell.pictures, profile: one, server: seen.server, size: 40, cornerRadius: Corner.field / 2)
    }

    // MARK: Playback

    private var playbackPage: some SwiftUI.View {
        MacCard {
            switchRow(.next, "settings.autoplay_next", on: settings?.autoplayNext ?? true) { on in save { $0.autoplayNext = on } }
            switchRow(.preview, "settings.autoplay_previews", on: settings?.autoplayPreviews ?? true) { on in save { $0.autoplayPreviews = on } }
                .parted()
        }
    }

    private func switchRow(_ drawing: MacDrawing, _ key: String, on: Bool, set: @escaping (Bool) -> Void) -> some SwiftUI.View {
        Toggle(isOn: Binding(get: { on }, set: set)) {
            HStack(spacing: MacAccount.gap) {
                MacDrawn(drawing: drawing)
                Text(seen.say(key)).line(18, 500, high: 27).foregroundStyle(.white)
            }
        }
        .toggleStyle(MacSwitchStyle(row: true))
    }

    // MARK: The languages

    private var languagesPage: some SwiftUI.View {
        MacCard {
            ForEach(Array(languages.enumerated()), id: \.element.code) { at, one in
                let on = one.code == seen.language
                MacAccountRow(name: one.name, end: on ? .chosen : .nothing, pick: true) { if !on { speak(one.code) } }
                    .parted(at > 0)
            }
        }
    }

    private func speak(_ code: String) {
        shell.speak(code)
        guard let active = seen.profiles.first(where: { $0.id == seen.active }) else { return }
        Task {
            let answer = await shell.write("PATCH", "/v1/profiles/\(active.id)", bytes(ProfileUpdate.with { $0.language = code }))
            if let kept = answer.flatMap({ try? Profile(serializedBytes: $0) }), !kept.id.isEmpty { shell.keep(kept) }
        }
    }

    // MARK: The subtitles

    @ViewBuilder private var subtitlesPage: some SwiftUI.View {
        let style = settings?.subtitleStyle ?? [:]
        let size = Int(style["size"] ?? "").flatMap { (0...2).contains($0) ? $0 : nil } ?? 1
        let yellow = [yellowKept.now, yellowKept.before].contains((style["color"] ?? "").lowercased())
        let black = style["background"] == "black"
        Text(seen.say("settings.subtitle_preview"))
            .brand([18, 24, 32][size], 600)
            .foregroundStyle(yellow ? Color(red: 1, green: 1, blue: 0) : .white)
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .background(Color.black.opacity(black ? 1 : 0), in: MacRounded(Corner.field / 2))
            .frame(maxWidth: .infinity)
            .frame(height: 180)
            .background(LinearGradient(colors: [Raised, Back], startPoint: .top, endPoint: .bottom), in: MacRounded(Corner.card))
            .overlay(MacRounded(Corner.card).strokeBorder(MacAccount.line))
        MacCard {
            MacChoice(
                drawing: .subtitles, name: seen.say("settings.subtitle_size"),
                answers: [(0, "settings.size_small"), (1, "settings.size_medium"), (2, "settings.size_large")].map { ($0.0, seen.say($0.1)) },
                chosen: size
            ) { to in save { $0.subtitleStyle["size"] = "\(to)" } }
            MacChoice(
                drawing: .shared("icon_pencil"), name: seen.say("settings.subtitle_color"),
                answers: [(false, seen.say("settings.color_white")), (true, seen.say("settings.color_yellow"))],
                chosen: yellow
            ) { to in save { $0.subtitleStyle["color"] = to ? yellowKept.now : "#ffffff" } }
                .parted()
            MacChoice(
                drawing: .screen, name: seen.say("settings.subtitle_background"),
                answers: [(false, seen.say("settings.bg_none")), (true, seen.say("settings.bg_black"))],
                chosen: black
            ) { to in save { $0.subtitleStyle["background"] = to ? "black" : "none" } }
                .parted()
        }
        .padding(.top, 32)
    }

    // MARK: Privacy

    private var privacyPage: some SwiftUI.View {
        MacCard {
            MacChoice(
                drawing: .star, name: seen.say("settings.personal"), help: seen.say("settings.personal.help"),
                answers: [(true, seen.say("settings.on")), (false, seen.say("settings.off"))],
                chosen: personal, choose: choosePersonal
            )
            if let personalTrouble { MacRowNote(words: personalTrouble, trouble: true) }
            if !kids {
                MacAccountRow(drawing: .shared("icon_download"), name: seen.say("settings.export"), help: seen.say("settings.export.help")) {
                    Task { await export() }
                }
                .disabled(exporting)
                .parted()
                if exported == true { MacRowNote(words: seen.say("settings.export.done")) }
                if let exportTrouble { MacRowNote(words: exportTrouble, trouble: true) }
                if !macMayMove(seen.profiles).isEmpty || moved { transfer }
            }
            if asking == .history {
                confirm("settings.clear_history.ask") {
                    historyCleared = true
                    shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                }
                .parted()
            } else {
                MacAccountRow(drawing: .history, name: seen.say("settings.clear_history")) {
                    historyCleared = false
                    asking = .history
                }
                .parted()
            }
            if historyCleared { MacRowNote(words: seen.say("settings.cleared")) }
        }
    }

    private func choosePersonal(_ on: Bool) {
        personalTrouble = nil
        Task {
            let (status, answer) = await shell.sendStatus("PUT", "/v1/consent", bytes(Consent.with { $0.personal = on }))
            if ok(status) { personal = on } else { personalTrouble = refusal(answer) }
        }
    }

    private func export() async {
        guard !exporting else { return }
        exporting = true
        exported = nil
        exportTrouble = nil
        let (status, answer) = await shell.askStatus("/v1/account/export")
        exporting = false
        if wantsToKnow(status, answer) {
            ask(.export)
        } else if ok(status), let held = try? AccountExport(serializedBytes: answer), let words = macExport(held),
                  macKeepFile("account-export-\(macDay(Date())).json", words) {
            exported = true
        } else {
            exportTrouble = ok(status) ? seen.say("problem-failed") : refusal(answer)
        }
    }

    @ViewBuilder private var transfer: some SwiftUI.View {
        let may = macMayMove(seen.profiles)
        let from = may.first { $0.id == moveFrom } ?? may.first
        if moving == .shut {
            if !may.isEmpty {
                MacAccountRow(drawing: .transfer, name: seen.say("settings.transfer"), help: seen.say("settings.transfer.help")) {
                    moved = false
                    moveTrouble = nil
                    moving = .form
                }
                .parted()
            }
        } else {
            MacFact(drawing: .transfer, name: seen.say("settings.transfer"), help: seen.say("settings.transfer.help")).parted()
        }
        if moved { MacRowNote(words: seen.say("settings.transfer.done")) }
        switch moving {
        case .shut: EmptyView()
        case .form:
            VStack(alignment: .leading, spacing: 0) {
                Text(seen.say("profiles.choose")).line(14, high: 21).foregroundStyle(.white.opacity(MacAccount.soft))
                VStack(spacing: 4) {
                    ForEach(may, id: \.id) { one in
                        MacPickFace(name: one.name, on: one.id == from?.id) { face(one) } act: { moveFrom = one.id }
                    }
                }
                .padding(.horizontal, -12)
                .padding(.top, 8)
                MacEntryField(label: seen.say("settings.transfer.email"), text: $moveTo, entry: .email, focus: $focus, kind: .emailAddress) {
                    next(from)
                }
                .padding(.top, 24)
                if let moveTrouble {
                    Text(moveTrouble).line(14, high: 21).foregroundStyle(Join).fixedSize(horizontal: false, vertical: true)
                }
                HStack(spacing: 12) {
                    MacAnswerButton(word: seen.say("common.next")) { next(from) }
                    MacAnswerButton(word: seen.say("common.cancel"), look: .quiet) {
                        moveTrouble = nil
                        moving = .shut
                    }
                }
                .padding(.top, 16)
            }
            .padding(MacAccount.side)
            .parted()
        case .asking(let id, let email):
            MacConfirm(ask: seen.say("settings.transfer.ask"), yes: seen.say("common.done"), no: seen.say("common.cancel")) {
                Task { await move(id, to: email) }
            } leave: {
                moving = .form
            }
            .parted()
        }
    }

    private func next(_ from: Profile?) {
        guard let email = macPlausibleEmail(moveTo) else {
            moveTrouble = seen.say("error.email")
            focus = .email
            return
        }
        guard let from else { return }
        moveTrouble = nil
        moving = .asking(from.id, email)
    }

    private func move(_ id: String, to email: String) async {
        moveTrouble = nil
        let (status, answer) = await shell.sendStatus(
            "POST", "/v1/profiles/\(encoded(id))/transfer", bytes(ProfileTransfer.with { $0.toAccountEmail = email })
        )
        if ok(status) {
            moving = .shut
            moveFrom = ""
            moveTo = ""
            moved = true
            // It belongs to the other account now, and a viewer who was watching as it chooses again.
            let was = seen.active == id
            shell.keepAll(seen.profiles.filter { $0.id != id })
            if was { shell.go(Address.profiles) }
        } else if wantsToKnow(status, answer) {
            ask(.transfer)
        } else {
            moving = .form
            moveTrouble = refusal(answer)
        }
    }

    // MARK: Who is asking

    private var stepUp: some SwiftUI.View {
        ZStack {
            Back.opacity(0.72)
                .contentShape(Rectangle())
                .onTapGesture {}
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 16) {
                Text(seen.say("settings.confirm_identity"))
                    .line(24, 600, high: 36)
                    .foregroundStyle(.white)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                if usesCode {
                    MacEntryField(label: seen.say("signin.code"), text: $code, entry: .name, focus: $focus, kind: .oneTimeCode, submit: known)
                } else {
                    MacPasswordField(
                        label: seen.say("signin.password"), show: seen.say("signin.password.show"), hide: seen.say("signin.password.hide"),
                        text: $password, focus: $focus, kind: .password, submit: known
                    )
                }
                if stepUpFailed { MacTrouble(words: seen.say(usesCode ? "error.code" : "error.sign_in")).padding(.top, -14) }
                HStack(spacing: 12) {
                    MacWideButton(word: seen.say("common.done"), solid: true, act: known).disabled(stepUpBusy)
                    MacWideButton(word: seen.say("common.cancel")) { shutStepUp() }
                        .keyboardShortcut(.escape, modifiers: [])
                }
                MacWordButton(word: seen.say(usesCode ? "signin.use_password" : "signin.use_code"), weight: 500) {
                    if usesCode {
                        usesCode = false
                        code = ""
                        stepUpFailed = false
                        focus = .password
                    } else {
                        Task { await sendCode() }
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(.top, 4)
            }
            .padding(32)
            .frame(width: 480)
            .background(Plate, in: MacRounded(Corner.panel))
            .overlay(MacRounded(Corner.panel).strokeBorder(Color.white.opacity(0.10)))
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
        }
        .onAppear { focus = .password }
    }

    private func ask(_ what: Retry) {
        password = ""
        code = ""
        usesCode = false
        stepUpFailed = false
        retry = what
    }

    private func shutStepUp() {
        retry = nil
        password = ""
        code = ""
        usesCode = false
        stepUpFailed = false
        if devices == nil, open == .devices { devicesFailed = true }
    }

    private func sendCode() async {
        guard let email = account?.email, !email.isEmpty else {
            stepUpFailed = true
            return
        }
        stepUpFailed = false
        let (status, _) = await shell.sendStatus("POST", "/v1/auth/code", bytes(CodeSend.with { $0.email = email }))
        if ok(status) {
            usesCode = true
            focus = .name
        } else {
            stepUpFailed = true
        }
    }

    private func known() {
        guard !stepUpBusy, let again = retry else { return }
        let typed = usesCode
            ? code.filter { $0.isASCII && ($0.isLetter || $0.isNumber) }.uppercased()
            : password
        guard !typed.isEmpty else {
            stepUpFailed = true
            return
        }
        let who = Confirm.with { if usesCode { $0.code = typed } else { $0.password = typed } }
        stepUpBusy = true
        stepUpFailed = false
        Task {
            let (status, _) = await shell.sendStatus("POST", "/v1/auth/confirm", bytes(who))
            stepUpBusy = false
            guard retry == again else { return }
            guard ok(status) else {
                stepUpFailed = true
                return
            }
            retry = nil
            password = ""
            code = ""
            switch again {
            case .devices: await reloadDevices()
            case .removeDevice(let id): await removeDevice(id)
            case .removeOthers: await remove("others=true", .removeOthers)
            case .deleteAccount: await deleteAccount()
            case .export: await export()
            case .transfer:
                if case .asking(let id, let email) = moving { await move(id, to: email) }
            }
        }
    }

    // MARK: Asking the server

    private func load() async {
        async let spoken = shell.read("/v1/languages", as: LanguageList.self)
        async let greeting = shell.read("/v1/hello", as: Hello.self)
        if signedIn {
            async let kept = shell.read("/v1/profiles/me/settings", as: ProfileSettings.self)
            async let held = kids ? nil : shell.read("/v1/account", as: Account.self)
            settings = await kept ?? settings
            account = await held ?? account
        }
        languages = await spoken?.languages ?? []
        hello = await greeting
    }

    private func reloadDevices() async {
        guard !kids else { return }
        let (status, answer) = await shell.askStatus("/v1/devices")
        if ok(status), let list = try? DeviceList(serializedBytes: answer) {
            devicesFailed = false
            devices = list.devices
        } else if wantsToKnow(status, answer) {
            ask(.devices)
        } else {
            devicesFailed = true
        }
    }

    private func removeDevice(_ id: String) async { await remove("id=\(encoded(id))", .removeDevice(id)) }

    private func remove(_ which: String, _ again: Retry) async {
        let (status, answer) = await shell.sendStatus("DELETE", "/v1/devices?\(which)")
        if ok(status) {
            await reloadDevices()
        } else if wantsToKnow(status, answer) {
            ask(again)
        }
    }

    private func deleteAccount() async {
        let (status, answer) = await shell.sendStatus("DELETE", "/v1/account")
        if ok(status) {
            shell.act(.signOut(ActionSignOut(everywhere: true)))
        } else if wantsToKnow(status, answer) {
            ask(.deleteAccount)
        }
    }

    private func save(_ change: (inout ProfileSettings) -> Void) {
        var next = settings ?? ProfileSettings.with {
            $0.autoplayNext = true
            $0.autoplayPreviews = true
        }
        change(&next)
        settings = next
        if !next.subtitleStyle.isEmpty {
            let style = next.subtitleStyle
            shell.player.wordsLook(
                size: Int(style["size"] ?? "") ?? 1,
                color: style["color"] ?? "#ffffff",
                background: style["background"] ?? "none"
            )
        }
        Task { _ = await shell.write("PATCH", "/v1/profiles/me/settings", bytes(next)) }
    }

    private func ok(_ status: Int) -> Bool { (200...299).contains(status) }

    /// True only when the server asks who this is. A kids profile is refused with the same number.
    private func wantsToKnow(_ status: Int, _ answer: Data) -> Bool {
        status == 403 && (try? ErrorBody(serializedBytes: answer))?.code == .stepUpRequired
    }

    /// The words for a refusal: the server's own where this language has them, else that it failed.
    private func refusal(_ answer: Data) -> String {
        let label = (try? ErrorBody(serializedBytes: answer))?.label ?? ""
        let words = macFallbackWord(seen, label, "")
        return words.isEmpty ? seen.say("problem-failed") : words
    }

    private func encoded(_ word: String) -> String {
        word.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))) ?? word
    }

    private func bytes(_ message: some SwiftProtobuf.Message) -> Data { (try? message.serializedData()) ?? Data() }
}

/// Everything held about an account, in plain indented JSON.
func macExport(_ held: AccountExport) -> Data? {
    var options = JSONEncodingOptions()
    options.preserveProtoFieldNames = true
    guard let packed = try? held.jsonUTF8Data(options: options),
          let read = try? JSONSerialization.jsonObject(with: packed) else { return nil }
    return try? JSONSerialization.data(withJSONObject: read, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
}

/// The day this is, as a file's name holds it.
func macDay(_ now: Date) -> String {
    now.formatted(.iso8601.year().month().day().dateSeparator(.dash))
}

/// The one thing on the account page that cannot be taken back.
private struct MacGraveWord: SwiftUI.View {
    let word: String
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(18, 500)
                .foregroundStyle(Join)
                .padding(.horizontal, 16)
                .frame(height: 48)
                .background(Join.opacity(hovered ? 0.12 : 0), in: MacRounded(Corner.field))
                .contentShape(MacRounded(Corner.field))
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// A button as wide as what it is in, 48 high.
private struct MacWideButton: SwiftUI.View {
    let word: String
    var solid = false
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(16, 600)
                .foregroundStyle(solid ? Back : .white)
                .lineLimit(1)
                .frame(maxWidth: .infinity)
                .frame(height: 48)
                .background(Color.white.opacity(solid ? (hovered ? 0.84 : 1) : hovered ? 0.20 : 0.14), in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// One of the profiles that can be moved.
private struct MacPickFace<Face: SwiftUI.View>: SwiftUI.View {
    let name: String
    let on: Bool
    @ViewBuilder let face: Face
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: act) {
            HStack(spacing: MacAccount.gap) {
                face
                Text(name).brand(16, 500).foregroundStyle(.white).lineLimit(1)
                Spacer(minLength: 0)
                if on { MacDrawn(drawing: .shared("icon_check")) }
            }
            .padding(.horizontal, 12)
            .frame(height: 56)
            .background(Color.white.opacity(hovered ? 0.05 : 0), in: MacRounded(Corner.card))
            .contentShape(MacRounded(Corner.card))
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords(on: on)
    }
}

/// A switch drawn for a dark page, in place of the system's tick box. A reader still meets a switch:
/// what it is told is the system's own toggle.
struct MacSwitchStyle: ToggleStyle {
    /// It is a whole row of a card, which answers from edge to edge.
    var row = false

    func makeBody(configuration: Configuration) -> some SwiftUI.View {
        Drawn(configuration: configuration, row: row)
            .accessibilityRepresentation {
                Toggle(isOn: configuration.$isOn) { configuration.label }
            }
    }

    private struct Drawn: SwiftUI.View {
        let configuration: Configuration
        let row: Bool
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
                            .fill(on ? Accent : Color.white.opacity(hovered ? 0.30 : 0.24))
                        MacRounded(Corner.button)
                            .fill(Color.white)
                            .frame(width: 20, height: 20)
                            .padding(3)
                    }
                    .frame(width: 44, height: 26)
                    .animation(.easeOut(duration: 0.16), value: on)
                }
                .padding(row ? MacAccount.side : 0)
                .frame(minHeight: row ? 80 : nil)
                .background(Color.white.opacity(row && hovered ? 0.05 : 0))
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
    let written = day.formatted(.dateTime.day().month(.abbreviated).year().locale(Locale(identifier: language.isEmpty ? "en" : language)))
    // In the digits the rest of the page uses.
    return number(written)
}
