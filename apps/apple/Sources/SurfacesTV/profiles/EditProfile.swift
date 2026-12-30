import Contract
import Ports
import SwiftProtobuf
import SwiftUI

/// The pages of Edit Profile.
enum EditStep { case menu, name, icon, language, lock, delete }

private func rowsOf(_ sets: AvatarSets?, _ history: String, _ person: Profile) -> [PictureRow] {
    let rows = (sets?.sets ?? []).map { PictureRow(label: $0.name, pictures: $0.pictures.map(\.path)) }
    guard let worn = person.hasAvatar ? person.avatar : nil, worn.hasPrefix("/") else { return rows }
    return Array(rows.prefix(1)) + [PictureRow(label: history, pictures: [worn])] + Array(rows.dropFirst())
}

private func decode<T: SwiftProtobuf.Message>(_ type: T.Type, _ text: Data?) -> T? {
    text.flatMap { try? type.init(serializedBytes: $0) }
}

/// Edit Profile. It opens from the picker and from Settings, and takes the same profile either way.
struct EditProfile: View {
    let shell: Shell
    let seen: Seen
    let start: Profile
    var pinDigits = 4
    let leave: () -> Void
    @State private var person: Profile
    @State private var step = EditStep.menu
    /// What was asked for and did not happen, said on the page it was asked from until it is left.
    @State private var refused: String?
    @State private var menuAt = 0
    @State private var sets: AvatarSets?
    @State private var languages: [Language] = []
    @State private var limit = ""

    init(shell: Shell, seen: Seen, person: Profile, pinDigits: Int = 4, leave: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.start = person
        self.pinDigits = pinDigits
        self.leave = leave
        _person = State(initialValue: person)
    }

    private func open(_ next: EditStep) {
        refused = nil
        step = next
    }

    private func save(_ change: ProfileUpdate) {
        refused = nil
        Task {
            let body = (try? change.serializedData()) ?? Data()
            let answer = await shell.write("PATCH", "/v1/profiles/\(person.id)", body)
            guard let updated = decode(Profile.self, answer) else {
                refused = seen.say("error.try_again")
                return
            }
            person = updated
            shell.keep(updated)
            step = .menu
        }
    }

    private func remove() {
        refused = nil
        Task {
            guard await shell.write("DELETE", "/v1/profiles/\(person.id)") != nil else {
                refused = seen.say("error.try_again")
                return
            }
            let updated = decode(ProfileList.self, await shell.read("/v1/profiles"))?.profiles
                ?? seen.profiles.filter { $0.id != person.id }
            shell.keepAll(updated)
            leave()
        }
    }

    var body: some View {
        Group {
            switch step {
            case .menu, .delete:
                EditMenu(
                    pictures: shell.pictures, seen: seen, person: person, limit: limit,
                    language: languages.first { $0.code == (person.hasLanguage ? person.language : seen.language) }?.name,
                    sets: !(sets?.sets ?? []).isEmpty, at: menuAt,
                    refused: refused, forget: { refused = nil },
                    move: { menuAt = $0 },
                    open: { chosen in if chosen == .delete { remove() } else { open(chosen) } },
                    leave: leave
                )
            case .name:
                EditName(pictures: shell.pictures, seen: seen, person: person, refused: refused) { name in
                    guard let name else { return open(.menu) }
                    if name.trimmingCharacters(in: .whitespaces).isEmpty {
                        refused = seen.say("error.name")
                    } else {
                        save(ProfileUpdate.with { $0.name = name })
                    }
                }
            case .icon:
                EditIcon(pictures: shell.pictures, seen: seen, person: person, rows: rowsOf(sets, seen.say("profile.icon.history"), person), refused: refused) { chosen in
                    if let chosen { save(ProfileUpdate.with { $0.avatar = chosen }) } else { open(.menu) }
                }
            case .language:
                EditLanguage(seen: seen, list: languages, current: person.hasLanguage ? person.language : seen.language, refused: refused) { code in
                    if let code { save(ProfileUpdate.with { $0.language = code }) } else { open(.menu) }
                }
            case .lock:
                EditLock(shell: shell, seen: seen, person: person, pinDigits: pinDigits) { updated in
                    if let updated { person = updated }
                    step = .menu
                }
            }
        }
        .task(id: person.id) {
            sets = decode(AvatarSets.self, await shell.read("/v1/profiles/\(person.id)/avatars"))
            limit = decode(ProfileLimits.self, await shell.read("/v1/profiles/\(person.id)/limits"))?.ageRating ?? ""
        }
        .task { languages = decode(LanguageList.self, await shell.read("/v1/languages"))?.languages ?? [] }
        .onChange(of: person.language, initial: true) { _, language in shell.speak(language) }
    }
}
