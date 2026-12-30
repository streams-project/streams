import Contract
import Ports
import SurfacesShared
import SwiftProtobuf
import SwiftUI

/// The pages of one profile.
enum MacProfilePage: Equatable {
    /// What the profile has.
    case all
    /// Its name and its picture.
    case edit, icon, language
    /// Its lock: who is asking, then the PIN, then the same PIN again.
    case password, pin, pinAgain

    /// The page the arrow goes to. None leaves the profile.
    var up: MacProfilePage? {
        switch self {
        case .all: nil
        case .icon: .edit
        case .edit, .language, .password, .pin, .pinAgain: .all
        }
    }
}

/// What a save sends: only what the viewer changed, and nothing at all when that is nothing.
func macProfileChange(_ person: Profile, name: String, avatar: String) -> ProfileUpdate? {
    let name = name.trimmingCharacters(in: .whitespaces)
    let renamed = name != person.name
    let dressed = !avatar.isEmpty && avatar != (person.hasAvatar ? person.avatar : "")
    guard renamed || dressed else { return nil }
    return ProfileUpdate.with {
        if renamed { $0.name = name }
        if dressed { $0.avatar = avatar }
    }
}

/// One profile's own settings.
///
/// The pencils of "Manage Profiles" choose a profile and change nothing: a press opens this page in
/// the place of the faces, as the reference does (`/settings/<profile>`, "Manage profile and
/// preferences"). Each line opens the one page that changes it, and the arrow goes up one page at a
/// time and ends at the pencils. Only what the server keeps for a profile that is not watching is
/// here.
struct MacProfileSettings: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let person: Profile
    var pinDigits = 4
    let leave: () -> Void

    @State var page = MacProfilePage.all
    @State private var name = ""
    @State private var avatar = ""
    @State private var password = ""
    @State private var pin = ""
    @State private var firstPin = ""
    @State private var trouble: String?
    @State private var busy = false
    @State private var asking = false
    @State private var sets: [AvatarSet] = []
    @State private var languages: [Language] = []
    @State private var limit: String?
    @State private var hovered: String?
    @FocusState private var focus: MacEntry?

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let beside = geo.size.width >= 920
            let margin = macPageMargin(for: geo.size.width)
            let apart: CGFloat = beside ? 32 : 24
            VStack(spacing: 0) {
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) { EmptyView() }
                ScrollView {
                    ZStack(alignment: .topLeading) {
                        arrow.padding(.leading, beside ? 0 : -12).padding(.top, beside ? 4 : 0)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(title)
                                .tracking(beside ? -1 : -0.75)
                                .line(beside ? 40 : 30, 700, high: beside ? 48 : 38)
                                .foregroundStyle(.white)
                                .accessibilityAddTraits(.isHeader)
                            if let help {
                                Text(help)
                                    .line(17, high: 24)
                                    .foregroundStyle(Muted)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .padding(.top, apart - 16)
                            }
                            // The page's name has 4 of room under it, and a form keeps its parts closer.
                            content(width: min(690, geo.size.width - 2 * margin), apart: apart)
                                .padding(.top, help == nil ? apart + 4 : isForm ? 24 : apart)
                        }
                        .frame(maxWidth: 690, alignment: .leading)
                        .frame(maxWidth: .infinity)
                        .padding(.top, beside ? 4 : 52)
                    }
                    .padding(.horizontal, margin)
                    .padding(.top, 8)
                    .padding(.bottom, 48)
                }
                .scrollContentBackground(.hidden)
                .scrollIndicators(.never)
                .id(page)
            }
        }
        .background(Back)
        .task(id: person.id) {
            async let pictures = shell.read("/v1/profiles/\(person.id)/avatars")
            async let limits = shell.read("/v1/profiles/\(person.id)/limits")
            async let spoken = shell.read("/v1/languages")
            sets = await pictures.flatMap { try? AvatarSets(serializedBytes: $0) }?.sets ?? []
            limit = await limits.flatMap { try? ProfileLimits(serializedBytes: $0) }?.ageRating
            languages = await spoken.flatMap { try? LanguageList(serializedBytes: $0) }?.languages ?? []
        }
    }

    // MARK: Moving between the pages

    /// No password and no PIN goes along to another page.
    private func turn(_ next: MacProfilePage) {
        password = ""
        pin = ""
        if next != .pinAgain { firstPin = "" }
        trouble = nil
        asking = false
        busy = false
        // The picture was chosen for this edit, so coming back with it keeps the edit.
        if next == .edit, page != .icon {
            name = person.name
            avatar = person.hasAvatar ? person.avatar : ""
        }
        page = next
        Task { @MainActor in
            switch next {
            case .password: focus = .password
            case .pin, .pinAgain: focus = .code
            default: focus = nil
            }
        }
    }

    private func up() {
        if asking { asking = false } else if let next = page.up { turn(next) } else { leave() }
    }

    private var arrow: some SwiftUI.View {
        Button(action: up) {
            Icon("icon_back", 24, tint: .white)
                .frame(width: 48, height: 48)
                .background(Color.white.opacity(hovered == "back" ? 0.10 : 0), in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .keyboardShortcut(.escape, modifiers: [])
        .onHover { hovered = $0 ? "back" : nil }
        .says(seen.say("common.back"))
        .accessibilityIdentifier("profile.back")
    }

    private var title: String {
        switch page {
        case .all: seen.say("profile.settings")
        case .edit: seen.say("profile.edit")
        case .icon: seen.say("profile.icon")
        case .language: seen.say("profile.language")
        case .password: seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock")
        case .pin, .pinAgain: seen.say("profile.lock")
        }
    }

    private var help: String? {
        switch page {
        case .all, .edit: nil
        case .icon: seen.say("profile.icon.help")
        case .language: seen.say("profile.language.help")
        case .password: seen.say("profile.lock.password.help")
        case .pin: seen.say("profile.lock.pin.help")
        case .pinAgain: seen.say("profile.lock.confirm.help")
        }
    }

    private var isForm: Bool { [.password, .pin, .pinAgain].contains(page) }

    @ViewBuilder private func content(width: CGFloat, apart: CGFloat) -> some SwiftUI.View {
        switch page {
        case .all: all
        case .edit: edit
        case .icon: icons(width)
        case .language: speech(apart)
        case .password, .pin, .pinAgain: lock
        }
    }

    // MARK: What the profile has

    private var all: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 32) {
            MacCard {
                row("edit", person.name, seen.say("profile.settings.edit"), act: { turn(.edit) }) {
                    face(person, 40)
                }
                row(
                    "lock",
                    seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"),
                    person.hasPin_p ? nil : seen.say("profile.settings.lock"),
                    act: { turn(.password) }
                ) { MacDrawn(drawing: .shared(person.hasPin_p ? "icon_lock_open" : "icon_locked")) }
                    .parted()
            }
            MacCard {
                row("language", seen.say("profile.language"), spoken, act: { turn(.language) }) { MacDrawn(drawing: .globe) }
                if let age {
                    row("age", age.name, age.help, act: nil) { MacDrawn(drawing: .shared("icon_person")) }.parted()
                }
            }
            if let trouble { MacTrouble(words: trouble, over: 0) }
            // The first profile of an account stays, and so does the one that is watching.
            if !person.main, person.id != seen.active { end }
        }
    }

    private var spoken: String {
        languages.first { person.hasLanguage && $0.code == person.language }?.name
            ?? seen.say("profile.language.help")
    }

    /// What this profile may watch, in words. The server holds the rule, and this only says it.
    private var age: (name: String, help: String)? {
        guard let limit else { return nil }
        let key = person.kids ? "kids" : limit
        return (
            seen.words["profile.age.\(key)"] ?? seen.say("profile.age.limit").fill("age", limit),
            seen.words["profile.age.\(key).help"] ?? seen.say("profile.age.limit.help")
        )
    }

    private var end: some SwiftUI.View {
        Group {
            if asking {
                MacCard {
                    MacConfirm(ask: seen.say("profile.delete.ask"), yes: seen.say("profile.delete"), no: seen.say("common.cancel"), grave: true, go: remove) {
                        asking = false
                    }
                    .disabled(busy)
                    .accessibilityIdentifier("profile.delete.ask")
                }
            } else {
                Button { asking = true } label: {
                    Text(seen.say("profile.delete"))
                        .brand(16, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 25)
                        .frame(height: 52)
                        .background(Color.white.opacity(hovered == "delete" ? 0.06 : 0), in: MacRounded(Corner.button))
                        .overlay(MacRounded(Corner.button).strokeBorder(Color.white.opacity(0.30)))
                        .contentShape(MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .onHover { hovered = $0 ? "delete" : nil }
                .saysItsWords()
                .accessibilityIdentifier("profile.delete")
            }
        }
    }

    // MARK: Its name and its picture

    private var edit: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 24) {
            Button { turn(.icon) } label: {
                face(worn, 120)
                    .overlay(alignment: .bottomTrailing) {
                        if !sets.isEmpty {
                            Icon("icon_pencil", 18, tint: .white)
                                .frame(width: 36, height: 36)
                                .background(Back.opacity(0.8), in: MacRounded(Corner.button))
                                .padding(8)
                        }
                    }
            }
            .buttonStyle(.plain)
            .disabled(sets.isEmpty)
            .says(seen.say("say.avatar_pick"))
            .accessibilityIdentifier("profile.icon")
            MacEntryField(label: seen.say("profile.name"), text: $name, entry: .name, focus: $focus, submit: save)
            if let trouble { MacTrouble(words: trouble, over: 0) }
            HStack(spacing: 12) {
                MacPill(word: seen.say("common.save"), busy: busy, waiting: busy, act: save)
                    .accessibilityIdentifier("profile.save")
                MacPill(word: seen.say("common.cancel"), quiet: true) { turn(.all) }
            }
        }
        .frame(maxWidth: MacEntrance.column, alignment: .leading)
    }

    private var worn: Profile {
        var worn = person
        if !avatar.isEmpty { worn.avatar = avatar }
        return worn
    }

    /// As many across as 84 leaves room for, each as wide as that makes it.
    private func icons(_ width: CGFloat) -> some SwiftUI.View {
        let gap: CGFloat = 12
        let across = max(1, ((width + gap) / (84 + gap)).rounded(.down))
        let side = (width - (across - 1) * gap) / across
        return VStack(alignment: .leading, spacing: 32) {
            ForEach(sets, id: \.name) { set in
                VStack(alignment: .leading, spacing: gap) {
                    Text(set.name).line(18, 500, high: 24).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                    LazyVGrid(
                        columns: Array(repeating: GridItem(.fixed(side), spacing: gap), count: Int(across)),
                        alignment: .leading, spacing: gap
                    ) {
                        ForEach(Array(set.pictures.enumerated()), id: \.element.path) { place, picture in
                            Button {
                                avatar = picture.path
                                turn(.edit)
                            } label: {
                                ProfileAvatar(
                                    pictures: shell.pictures, profile: wearing(picture.path), server: seen.server,
                                    size: side, cornerRadius: Corner.card
                                )
                                .overlay {
                                    // 2 wide and 2 clear of the picture.
                                    let on = avatar == picture.path || hovered == picture.path
                                    RoundedRectangle(cornerRadius: Corner.card + 4, style: .continuous)
                                        .strokeBorder(Color.white.opacity(on ? 1 : 0), lineWidth: 2)
                                        .padding(-4)
                                }
                            }
                            .buttonStyle(.plain)
                            .onHover { hovered = $0 ? picture.path : nil }
                            .says(
                                seen.say("say.avatar_in_set").fill("n", number(place + 1)).fill("set", set.name),
                                on: avatar == picture.path
                            )
                        }
                    }
                }
            }
        }
    }

    private func wearing(_ path: String) -> Profile {
        var dressed = person
        dressed.avatar = path
        return dressed
    }

    // MARK: Its language

    private func speech(_ apart: CGFloat) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: apart) {
            if let trouble { MacTrouble(words: trouble, over: 0) }
            MacCard {
                ForEach(Array(languages.enumerated()), id: \.element.code) { place, language in
                    let on = person.hasLanguage && person.language == language.code
                    MacAccountRow(name: language.name, end: on ? .chosen : .nothing, pick: true) {
                        if on { turn(.all) } else { send(ProfileUpdate.with { $0.language = language.code }) }
                    }
                    .parted(place > 0)
                }
            }
        }
    }

    // MARK: Its lock

    private var lock: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 24) {
            if page == .password {
                MacPasswordField(
                    label: seen.say("signin.password"),
                    show: seen.say("signin.password.show"),
                    hide: seen.say("signin.password.hide"),
                    text: $password,
                    focus: $focus,
                    kind: .password,
                    submit: lockNext
                )
            } else {
                MacCodeBoxes(
                    label: seen.say("say.pin"), digits: pinDigits, code: $pin, focus: $focus,
                    secret: true, submit: lockNext
                )
                .id(page)
            }
            if let trouble { MacTrouble(words: trouble, over: 0) }
            HStack(spacing: 12) {
                MacPill(word: lockWord, busy: busy, waiting: busy, act: lockNext)
                    .accessibilityIdentifier("profile.lock.next")
                MacPill(word: seen.say("common.cancel"), quiet: true) { turn(.all) }
            }
        }
        .frame(maxWidth: MacEntrance.column, alignment: .leading)
    }

    private var lockWord: String {
        switch page {
        case .password where person.hasPin_p: seen.say("profile.lock.remove")
        case .pinAgain: seen.say("common.save")
        default: seen.say("common.next")
        }
    }

    private func lockNext() {
        guard !busy else { return }
        trouble = nil
        switch page {
        case .password:
            guard !password.isEmpty else { focus = .password; return }
            let confirm = Confirm.with { $0.password = password }
            password = ""
            busy = true
            Task {
                let known = await shell.write("POST", "/v1/auth/confirm", bytes(confirm)) != nil
                busy = false
                // The page may have been left while the answer was on its way.
                guard page == .password else { return }
                if !known {
                    trouble = seen.say("error.sign_in")
                    focus = .password
                } else if person.hasPin_p {
                    keepPin(nil)
                } else {
                    turn(.pin)
                }
            }
        case .pin where pin.count == pinDigits:
            firstPin = pin
            turn(.pinAgain)
        case .pinAgain where pin.count == pinDigits:
            if pin == firstPin {
                keepPin(pin)
            } else {
                turn(.pin)
                trouble = seen.say("profile.lock.mismatch")
            }
        default:
            focus = .code
        }
    }

    private func keepPin(_ pin: String?) {
        busy = true
        Task {
            let body = bytes(PinSet.with { if let pin { $0.pin = pin } })
            let kept = await shell.write("PUT", "/v1/profiles/\(person.id)/pin", body) != nil
            busy = false
            if kept {
                var locked = person
                locked.hasPin_p = pin != nil
                shell.keep(locked)
                turn(.all)
            } else {
                trouble = seen.say("problem-failed")
            }
        }
    }

    // MARK: Saving

    private func save() {
        guard !busy else { return }
        guard !name.trimmingCharacters(in: .whitespaces).isEmpty else {
            trouble = seen.say("error.name")
            focus = .name
            return
        }
        if let change = macProfileChange(person, name: name, avatar: avatar) { send(change) } else { turn(.all) }
    }

    private func send(_ change: ProfileUpdate) {
        guard !busy else { return }
        busy = true
        trouble = nil
        Task {
            let answer = await shell.write("PATCH", "/v1/profiles/\(person.id)", bytes(change))
            busy = false
            if let kept = answer.flatMap({ try? Profile(serializedBytes: $0) }) {
                shell.keep(kept)
                // The words on the screen follow only the profile that is watching.
                if change.hasLanguage, seen.active == person.id { shell.speak(change.language) }
                turn(.all)
            } else {
                trouble = seen.say("problem-failed")
            }
        }
    }

    private func remove() {
        guard !busy else { return }
        busy = true
        Task {
            let gone = await shell.write("DELETE", "/v1/profiles/\(person.id)") != nil
            busy = false
            if gone {
                shell.keepAll(seen.profiles.filter { $0.id != person.id })
                leave()
            } else {
                trouble = seen.say("problem-failed")
            }
        }
    }

    private func bytes(_ message: some SwiftProtobuf.Message) -> Data {
        (try? message.serializedData()) ?? Data()
    }

    // MARK: The parts

    private func face(_ person: Profile, _ size: CGFloat) -> some SwiftUI.View {
        ProfileAvatar(
            pictures: shell.pictures,
            profile: macResolvedAvatarProfile(person, in: seen.profiles),
            server: seen.server,
            size: size,
            cornerRadius: size < 48 ? Corner.field / 2 : Corner.field
        )
    }

    @ViewBuilder private func row(
        _ id: String, _ name: String, _ help: String?, act: (() -> Void)?,
        @ViewBuilder lead: () -> some SwiftUI.View
    ) -> some SwiftUI.View {
        if let act {
            Button(action: act) {
                MacRowWords(name: name, help: help, lead: lead) { MacRowMark(end: .onward) }
            }
            .buttonStyle(MacRowStyle())
            .saysItsWords()
            .accessibilityIdentifier("profile.row.\(id)")
        } else {
            MacRowWords(name: name, help: help, lead: lead) { EmptyView() }
                .accessibilityElement(children: .combine)
        }
    }
}
