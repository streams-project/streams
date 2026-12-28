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
            VStack(spacing: 0) {
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) { EmptyView() }
                ScrollView {
                    ZStack(alignment: .topLeading) {
                        arrow.padding(.leading, beside ? 0 : -12)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(title)
                                .brand(beside ? 40 : 30, 700)
                                .tracking(-0.8)
                                .foregroundStyle(.white)
                                .accessibilityAddTraits(.isHeader)
                            if let help {
                                Text(help)
                                    .brand(17)
                                    .foregroundStyle(Muted)
                                    .padding(.top, 8)
                            }
                            content.padding(.top, 32)
                        }
                        .frame(maxWidth: 690, alignment: .leading)
                        .frame(maxWidth: .infinity)
                        .padding(.top, beside ? 0 : 60)
                    }
                    .padding(.horizontal, margin)
                    .padding(.top, 28)
                    .padding(.bottom, 48)
                }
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

    @ViewBuilder private var content: some SwiftUI.View {
        switch page {
        case .all: all
        case .edit: edit
        case .icon: icons
        case .language: speech
        case .password, .pin, .pinAgain: lock
        }
    }

    // MARK: What the profile has

    private var all: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 32) {
            card {
                row("edit", person.name, seen.say("profile.settings.edit"), act: { turn(.edit) }) {
                    face(person, 40)
                }
                line
                row(
                    "lock",
                    seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"),
                    person.hasPin_p ? nil : seen.say("profile.settings.lock"),
                    act: { turn(.password) }
                ) { mark(person.hasPin_p ? "lock.open" : "lock") }
            }
            card {
                row("language", seen.say("profile.language"), spoken, act: { turn(.language) }) { mark("globe") }
                if let age {
                    line
                    row("age", age.name, age.help, act: nil) { mark("person") }
                }
            }
            if let trouble { MacTrouble(words: trouble) }
            // The first profile of an account stays with it, so it has no such button.
            if !person.main { end }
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
                VStack(alignment: .leading, spacing: 18) {
                    Text(seen.say("profile.delete.ask")).brand(17, 500).foregroundStyle(.white)
                    HStack(spacing: 12) {
                        pill(seen.say("profile.delete"), Join, act: remove)
                            .accessibilityIdentifier("profile.delete.yes")
                        pill(seen.say("common.cancel"), .white.opacity(0.14)) { asking = false }
                    }
                }
                .padding(20)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Plate, in: MacRounded(Corner.card))
                .overlay(MacRounded(Corner.card).strokeBorder(Color.white.opacity(0.08)))
            } else {
                Button { asking = true } label: {
                    Text(seen.say("profile.delete"))
                        .brand(16, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 26)
                        .frame(height: 52)
                        .background(Color.white.opacity(hovered == "delete" ? 0.06 : 0), in: MacRounded(Corner.button))
                        .overlay(MacRounded(Corner.button).strokeBorder(Color.white.opacity(0.34)))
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
            if let trouble { MacTrouble(words: trouble) }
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

    private var icons: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 32) {
            ForEach(sets, id: \.name) { set in
                VStack(alignment: .leading, spacing: 12) {
                    Text(set.name).brand(18, 500).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 84), spacing: 12)], alignment: .leading, spacing: 12) {
                        ForEach(Array(set.pictures.enumerated()), id: \.element.path) { place, picture in
                            Button {
                                avatar = picture.path
                                turn(.edit)
                            } label: {
                                face(wearing(picture.path), 84)
                                    .overlay {
                                        let on = avatar == picture.path || hovered == picture.path
                                        RoundedRectangle(cornerRadius: Corner.field + 2, style: .continuous)
                                            .stroke(Color.white.opacity(on ? 1 : 0), lineWidth: 2.5)
                                            .padding(-3)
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

    private var speech: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 24) {
            if let trouble { MacTrouble(words: trouble) }
            card {
                ForEach(Array(languages.enumerated()), id: \.element.code) { place, language in
                    let on = person.hasLanguage && person.language == language.code
                    if place > 0 { line }
                    Button {
                        if on { turn(.all) } else { send(ProfileUpdate.with { $0.language = language.code }) }
                    } label: {
                        HStack {
                            Text(language.name).brand(17, 500).foregroundStyle(.white)
                            Spacer(minLength: 0)
                            if on { Icon("icon_check", 18, tint: .white) }
                        }
                        .padding(.horizontal, 20)
                        .frame(height: 60)
                        .background(Color.white.opacity(hovered == language.code ? 0.05 : 0))
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .onHover { hovered = $0 ? language.code : nil }
                    .says(language.name, on: on)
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
            if let trouble { MacTrouble(words: trouble) }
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
            pictures: shell.pictures, profile: person, server: seen.server, size: size,
            cornerRadius: size < 48 ? Corner.field / 2 : Corner.field
        )
    }

    private func mark(_ name: String) -> some SwiftUI.View {
        Image(systemName: name)
            .font(.system(size: 20, weight: .regular))
            .foregroundStyle(.white)
            .frame(width: 40, height: 40)
            .accessibilityHidden(true)
    }

    private var line: some SwiftUI.View {
        Rectangle().fill(Color.white.opacity(0.10)).frame(height: 1).padding(.horizontal, 20)
    }

    private func card(@ViewBuilder _ rows: () -> some SwiftUI.View) -> some SwiftUI.View {
        VStack(spacing: 0, content: rows)
            .background(Plate)
            .clipShape(MacRounded(Corner.card))
            .overlay(MacRounded(Corner.card).strokeBorder(Color.white.opacity(0.08)))
    }

    @ViewBuilder private func row(
        _ id: String, _ name: String, _ help: String?, act: (() -> Void)?,
        @ViewBuilder lead: () -> some SwiftUI.View
    ) -> some SwiftUI.View {
        let drawn = HStack(spacing: 16) {
            lead()
            VStack(alignment: .leading, spacing: 3) {
                Text(name).brand(18, 500).foregroundStyle(.white).lineLimit(1)
                if let help { Text(help).brand(14).foregroundStyle(Muted) }
            }
            Spacer(minLength: 0)
            if act != nil {
                Image(systemName: "chevron.forward")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(Muted)
                    .accessibilityHidden(true)
            }
        }
        .padding(.horizontal, 20)
        .frame(minHeight: 88)
        .background(Color.white.opacity(act != nil && hovered == id ? 0.05 : 0))
        .contentShape(Rectangle())
        if let act {
            Button(action: act) { drawn }
                .buttonStyle(.plain)
                .onHover { hovered = $0 ? id : nil }
                .saysItsWords()
                .accessibilityIdentifier("profile.row.\(id)")
        } else {
            drawn
        }
    }

    private func pill(_ word: String, _ fill: Color, act: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(16, 600)
                .foregroundStyle(.white)
                .padding(.horizontal, 24)
                .frame(height: 48)
                .background(fill, in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .disabled(busy)
        .saysItsWords()
    }
}
