import Contract
import Foundation
import Ports
import SurfacesShared
import SwiftProtobuf
import SwiftUI

private func wire(_ value: some SwiftProtobuf.Message) -> Data { (try? value.serializedData()) ?? Data() }

private func decode<T: SwiftProtobuf.Message>(_ type: T.Type, _ body: Data?) -> T? { body.flatMap { try? type.init(serializedBytes: $0) } }

struct PictureSet: Equatable {
    let name: String
    let pictures: [String]
}

/// The sets the server offers, with the picture worn now after the first of them.
func pictureSets(_ sets: AvatarSets?, worn: String?, history: String) -> [PictureSet] {
    let all = (sets?.sets ?? []).map { PictureSet(name: $0.name, pictures: $0.pictures.map(\.path)) }
    guard let worn, worn.hasPrefix("/") else { return all }
    return Array(all.prefix(1)) + [PictureSet(name: history, pictures: [worn])] + Array(all.dropFirst())
}

/// Changing a profile: its name, picture, language and lock, or taking it away.
struct EditProfile: SwiftUI.View {
    private enum Step { case menu, name, picture, language, lock }

    let shell: Shell
    let seen: Seen
    let start: Profile
    let limits: GateLimits
    let page: Page
    let leave: () -> Void
    @State private var changed: Profile?
    @State private var step = Step.menu
    @State private var name = ""
    @State private var refused: String?
    @State private var asking = false
    @State private var sets: AvatarSets?
    @State private var languages: [Language] = []
    @State private var age = ""

    private var person: Profile { changed ?? start }
    private var spoken: String { person.hasLanguage ? person.language : seen.language }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 24) {
            switch step {
            case .menu: menu
            case .name:
                head("profile.name.help") { open(.menu) }
                ProfileSides(page: page, card: card) {
                    Field(text: $name, word: seen.say("profile.name"), page: page, done: rename)
                    HStack(spacing: 16) {
                        Pill(word: seen.say("common.done"), first: true, page: page, act: rename)
                        Pill(word: seen.say("common.cancel"), page: page) { open(.menu) }
                    }
                }
            case .picture:
                head("profile.icon.help") { open(.menu) }
                PictureSets(
                    pictures: shell.pictures, server: seen.server, words: seen.words, page: page, worn: person.hasAvatar ? person.avatar : nil,
                    sets: pictureSets(sets, worn: person.hasAvatar ? person.avatar : nil, history: seen.say("profile.icon.history"))
                ) { path in save(ProfileUpdate.with { $0.avatar = path }) }
            case .language:
                head("profile.language.help") { open(.menu) }
                LanguageGrid(list: languages, chosen: spoken, chosenWord: seen.say("say.chosen"), page: page) { code in
                    save(ProfileUpdate.with { $0.language = code })
                }
            case .lock:
                EditLock(shell: shell, seen: seen, person: person, count: limits.pin, page: page) { updated in
                    if let updated { changed = updated }
                    open(.menu)
                }
            }
        }
        .behind(asking, leave: { asking = false }) {
            Asked(
                words: seen.say("profile.delete.ask"), page: page, yes: seen.say("profile.delete"), no: seen.say("common.cancel"),
                careful: true, act: remove, leave: { asking = false }
            )
        }
        .task(id: start.id) {
            async let pictures = shell.read("/v1/profiles/\(start.id)/avatars")
            async let limit = shell.read("/v1/profiles/\(start.id)/limits")
            async let spoken = shell.read("/v1/languages")
            sets = decode(AvatarSets.self, await pictures)
            age = decode(ProfileLimits.self, await limit)?.ageRating ?? ""
            languages = decode(LanguageList.self, await spoken)?.languages ?? []
        }
        .onChange(of: person.language, initial: true) { _, language in shell.speak(language.isEmpty ? nil : language) }
    }

    private var card: ProfileCard {
        ProfileCard(
            pictures: shell.pictures, person: person, server: seen.server,
            under: languages.first { $0.code == spoken }?.name ?? "", page: page
        )
    }

    private func head(_ help: String, back: @escaping () -> Void) -> some SwiftUI.View {
        PageHead(title: seen.say("profile.edit"), help: refused ?? seen.say(help), backWord: seen.say("common.back"), page: page, back: back)
    }

    @ViewBuilder
    private var menu: some SwiftUI.View {
        head("profile.edit.help", back: leave)
        ProfileSides(page: page, card: card) {
            MenuLine(word: seen.say("profile.name"), icon: "icon_person", page: page) { name = person.name; open(.name) }
            if !(sets?.sets ?? []).isEmpty { MenuLine(word: seen.say("profile.icon"), icon: "icon_face", page: page) { open(.picture) } }
            MenuLine(word: seen.say("profile.language"), icon: "icon_language", page: page) { open(.language) }
            MenuLine(
                word: seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"),
                icon: person.hasPin_p ? "icon_lock_open" : "icon_locked", page: page
            ) { open(.lock) }
            if !person.main { MenuLine(word: seen.say("profile.delete"), icon: "icon_erase", page: page) { asking = true } }
            ageNote
            Pill(word: seen.say("common.done"), first: true, page: page, act: leave).padding(.top, 12)
        }
    }

    private var ageNote: some SwiftUI.View {
        let key = person.kids ? "kids" : age
        return VStack(alignment: .leading, spacing: 8) {
            Text(seen.words["profile.age.\(key)"] ?? seen.say("profile.age.limit").fill("age", age)).brand(page.of(26), 700).foregroundStyle(Ink)
                .padding(.horizontal, 8).padding(.vertical, 2).background(Quiet, in: shapeOf(Round.chip))
            Text(seen.words["profile.age.\(key).help"] ?? seen.say("profile.age.limit.help")).brand(page.of(28)).foregroundStyle(InkSoft)
        }
        .padding(.horizontal, page.of(32))
        .padding(.top, 12)
        .opacity(key.isEmpty ? 0 : 1)
        .accessibilityElement(children: .combine)
        .accessibilityHidden(key.isEmpty)
    }

    private func open(_ next: Step) {
        refused = nil
        step = next
    }

    private func rename() {
        let trimmed = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(limits.name))
        guard !trimmed.isEmpty else { return refused = seen.say("error.name") }
        save(ProfileUpdate.with { $0.name = trimmed })
    }

    private func save(_ change: ProfileUpdate) {
        refused = nil
        Task {
            guard let got = decode(Profile.self, await shell.write("PATCH", "/v1/profiles/\(person.id)", wire(change))) else {
                return refused = seen.say("error.try_again")
            }
            changed = got
            shell.keep(got)
            open(.menu)
        }
    }

    private func remove() {
        asking = false
        Task {
            guard await shell.write("DELETE", "/v1/profiles/\(person.id)") != nil else { return refused = seen.say("error.try_again") }
            shell.keepAll(decode(ProfileList.self, await shell.read("/v1/profiles"))?.profiles ?? seen.profiles.filter { $0.id != person.id })
            leave()
        }
    }
}

/// The pictures a profile can wear, one row for each set.
struct PictureSets: SwiftUI.View {
    let pictures: Pictures
    let server: String
    let words: [String: String]
    let page: Page
    let worn: String?
    let sets: [PictureSet]
    let pick: (String) -> Void

    var body: some SwiftUI.View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 24) {
                ForEach(Array(sets.enumerated()), id: \.offset) { _, set in
                    VStack(alignment: .leading, spacing: 10) {
                        RowTitle(set.name, page)
                        ScrollView(.horizontal) {
                            LazyHStack(spacing: gutter) {
                                ForEach(Array(set.pictures.enumerated()), id: \.offset) { index, path in one(set, index, path) }
                            }
                            .padding(.horizontal, page.edge)
                        }
                        .scrollIndicators(.hidden)
                        .scrollClipDisabled()
                    }
                }
            }
            .padding(.bottom, page.edge)
        }
        .scrollIndicators(.hidden)
    }

    private func one(_ set: PictureSet, _ index: Int, _ path: String) -> some SwiftUI.View {
        let size = page.of(200)
        return Button { pick(path) } label: {
            ZStack {
                Raised
                Art(pictures, server + path, box: CGSize(width: size, height: size))
            }
            .frame(width: size, height: size)
            .clipShape(shapeOf(Round.face(size)))
        }
        .buttonStyle(.plain)
        .reachable(
            says: (words["say.avatar_in_set"] ?? "").fill("n", index + 1).fill("set", set.name),
            state: path == worn ? words["say.chosen"] ?? "" : "", corner: Round.face(size)
        )
    }
}

/// Putting a lock on a profile or taking it off. The account's password comes first.
struct EditLock: SwiftUI.View {
    private enum Step { case password, first, second }

    let shell: Shell
    let seen: Seen
    let person: Profile
    let count: Int
    let page: Page
    let finish: (Profile?) -> Void
    @State private var step = Step.password
    @State private var password = ""
    @State private var typed = ""
    @State private var chosen = ""
    @State private var refused: String?
    @State private var busy = false

    var body: some SwiftUI.View {
        let help = switch step {
        case .password: "profile.lock.password.help"
        case .first: "profile.lock.pin.help"
        case .second: "profile.lock.confirm.help"
        }
        PageHead(
            title: seen.say(person.hasPin_p ? "profile.lock.remove" : "profile.lock"), help: refused ?? seen.say(help),
            backWord: seen.say("common.back"), page: page
        ) { finish(nil) }
        ProfileSides(page: page, card: ProfileCard(pictures: shell.pictures, person: person, server: seen.server, page: page)) {
            if step == .password {
                Field(text: $password, word: seen.say("signin.password"), hidden: true, page: page, done: confirm)
                HStack(spacing: 16) {
                    Pill(word: seen.say("common.next"), first: true, page: page, act: confirm)
                    Pill(word: seen.say("common.cancel"), page: page) { finish(nil) }
                }
            } else {
                PinPad(count: count, words: seen.words, page: page, full: full, typed: $typed)
            }
        }
        .disabled(busy)
    }

    private func confirm() {
        guard !busy, !password.isEmpty else { return }
        busy = true
        refused = nil
        let body = wire(Confirm.with { $0.password = password })
        password = ""
        Task {
            let good = await shell.write("POST", "/v1/auth/confirm", body) != nil
            busy = false
            if !good { refused = seen.say("error.sign_in") } else if person.hasPin_p { save(nil) } else { step = .first }
        }
    }

    private func full(_ pin: String) {
        typed = ""
        if step == .first {
            chosen = pin
            refused = nil
            step = .second
        } else if pin == chosen {
            save(pin)
        } else {
            chosen = ""
            refused = seen.say("profile.lock.mismatch")
            step = .first
        }
    }

    private func save(_ pin: String?) {
        guard !busy else { return }
        busy = true
        Task {
            let answer = await shell.write("PUT", "/v1/profiles/\(person.id)/pin", wire(PinSet.with { if let pin { $0.pin = pin } }))
            busy = false
            guard answer != nil else { return refused = seen.say("error.try_again") }
            var mine = person
            mine.hasPin_p = pin != nil
            let list = decode(ProfileList.self, await shell.read("/v1/profiles"))?.profiles
                ?? seen.profiles.map { $0.id == person.id ? mine : $0 }
            shell.keepAll(list)
            finish(list.first { $0.id == person.id } ?? mine)
        }
    }
}
