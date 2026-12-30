import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Everything about one profile: its face, its name, what it may see, its lock, its languages and
/// how it plays (reference: `android_edit_profile`, a face of 108.1 with a pencil of 26.1 on its corner,
/// the name 301.3 by 56.2, lines edge 16 with 7.8 between them, and the way to delete it held at the foot).
struct EditProfile: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let person: Profile
    let open: (SettingsStep) -> Void
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var name: ProfileName
    @State private var deleting = false
    @State private var clearing = false
    @State private var cleared = false
    @State private var working = false
    @FocusState private var naming: Bool
    @Environment(\.scenePhase) private var phase

    init(shell: Shell, seen: Seen, held: Held, person: Profile, open: @escaping (SettingsStep) -> Void, back: @escaping () -> Void) {
        self.shell = shell
        self.seen = seen
        self.held = held
        self.person = person
        self.open = open
        self.back = back
        _name = State(initialValue: ProfileName(person.name))
    }

    var body: some View {
        let words = seen.words
        let settings = held.settings.value
        StepPage(title: words["profile.edit"] ?? "", backSays: words["common.back"] ?? "", back: leave) {
            VStack(spacing: 8) {
                face(words)
                nameField(words).padding(.bottom, 12)

                if let limits = held.limits[person.id] {
                    let age = AgeWords.of(limits.ageRating, kids: person.kids, words)
                    OpenLine(mark: .icon("icon_report"), name: age.name, help: age.help) { open(.restrictions(person.id)) }
                }
                OpenLine(
                    mark: .icon(person.hasPin_p ? "icon_locked" : "icon_lock_open"), name: words["profile.lock"] ?? "",
                    help: words[person.hasPin_p ? "settings.on" : "profile.settings.lock"] ?? ""
                ) { open(.lock(person.id)) }
                OpenLine(mark: .icon("icon_language"), name: words["profile.language"] ?? "", help: language(words)) { open(.language(person.id)) }

                // The rest is kept with whoever is watching, so it can only be seen and changed
                // from inside the profile it belongs to.
                if person.id == seen.active, let settings {
                    OpenLine(mark: .icon("icon_subtitles"), name: words["player.audio_subtitles"] ?? "", help: spoken(settings, words)) { open(.spoken) }
                    OpenLine(mark: .icon("icon_info"), name: words["settings.subtitles"] ?? "", help: words[SubtitleLook.sizeWord(settings)] ?? "") { open(.subtitles) }
                    SwitchLine(mark: .icon("icon_next"), name: words["settings.autoplay_next"] ?? "", on: bind(\.autoplayNext, settings))
                    SwitchLine(mark: .icon("icon_play"), name: words["settings.autoplay_previews"] ?? "", on: bind(\.autoplayPreviews, settings))
                    OpenLine(mark: .icon("icon_episodes"), name: words["settings.history"] ?? "") { shell.go(Address.activity) }
                    OpenLine(mark: .icon("icon_restart"), name: words[cleared ? "settings.cleared" : "settings.clear_history"] ?? "") { clearing = true }
                        .disabled(cleared)
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 4)
            .disabled(working)
        } foot: {
            if !person.main {
                Button { deleting = true } label: {
                    HStack(spacing: 14) {
                        Bin(ink: quietInk, size: 20)
                        Text(words["profile.delete"] ?? "").brand(16, 700).foregroundStyle(quietInk)
                    }
                    .frame(maxWidth: .infinity, minHeight: 56)
                }
                .buttonStyle(Pressed())
                .saysItsWords()
                .disabled(working)
            }
        }
        // The page can be taken away by something other than its own arrow.
        .onDisappear { name.left(send, seen.words["error.name"]) }
        .onChange(of: phase) { _, now in if now == .background { name.left(send, seen.words["error.name"]) } }
        .task(id: person.id) {
            async let limits: Void = held.readLimits(shell, person.id)
            async let languages: Void = held.readLanguages(shell)
            if person.id == seen.active { await held.readSettings(shell) }
            _ = await (limits, languages)
        }
        .alert(words["profile.delete.ask"] ?? "", isPresented: $deleting) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["profile.delete"] ?? "", role: .destructive, action: delete)
        } message: { Text(person.name) }
        .alert(words["settings.clear_history"] ?? "", isPresented: $clearing) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["settings.clear_history"] ?? "", role: .destructive) {
                shell.act(.command(ActionCommand(command: .clearHistory(CommandClearHistory()))))
                cleared = true
            }
        } message: { Text(words["settings.clear_history.ask"] ?? "") }
    }

    private func face(_ words: [String: String]) -> some View {
        Button { open(.icon(person.id)) } label: {
            ProfileAvatar(pictures: shell.pictures, profile: person, server: seen.server, size: 108, cornerRadius: Corner.card)
                .overlay(alignment: .bottomTrailing) {
                    Icon("icon_pencil", 16, tint: Back)
                        .frame(width: 26, height: 26)
                        .background(.white, in: RoundedRectangle(cornerRadius: 6))
                        .offset(x: 4, y: 4)
                }
        }
        .buttonStyle(Pressed())
        .says(words["say.avatar_pick"] ?? "")
        .padding(.bottom, 16)
    }

    private func nameField(_ words: [String: String]) -> some View {
        VStack(spacing: 8) {
            ZStack(alignment: .leading) {
                if name.typed.isEmpty {
                    Text(words["profile.name"] ?? "")
                        .font(BrandFont.of(17, 400))
                        .foregroundStyle(quietInk)
                        .lineLimit(1)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
                TextField("", text: $name.typed)
                    .font(BrandFont.of(17, 400))
                    .multilineTextAlignment(.leading)
                    .foregroundStyle(.white)
                    .tint(.white)
                    .textInputAutocapitalization(.words)
                    .submitLabel(.done)
                    .focused($naming)
                    .accessibilityLabel(words["profile.name"] ?? "")
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: 301, minHeight: 56)
            .background(Color.white.opacity(0.16), in: RoundedRectangle(cornerRadius: Corner.field))
            .overlay { if naming || name.wrong != nil { RoundedRectangle(cornerRadius: Corner.field).stroke(name.wrong != nil ? Join : .white, lineWidth: 2) } }
            .onChange(of: name.typed) { _, typed in
                let most = Int(seen.limits.profileNameMax)
                if most > 0, typed.count > most { name.typed = String(typed.prefix(most)) }
            }
            .onChange(of: naming) { _, on in if !on { name.save(send, seen.words["error.name"]) } }
            Wrong(word: name.wrong).frame(maxWidth: 301)
        }
    }

    private func language(_ words: [String: String]) -> String {
        let code = person.hasLanguage && !person.language.isEmpty ? person.language : seen.language
        return held.languages.value?.first { $0.code == code }?.name ?? words["profile.language.help"] ?? ""
    }

    /// The languages chosen for sound and words, by their own names, or that none has been.
    private func spoken(_ settings: ProfileSettings, _ words: [String: String]) -> String {
        let named = [settings.hasAudioLanguage ? settings.audioLanguage : "", settings.hasSubtitleLanguage ? settings.subtitleLanguage : ""]
            .compactMap { code in held.languages.value?.first { $0.code == code }?.name }
        return named.isEmpty ? words["settings.languages"] ?? "" : named.joined(separator: ", ")
    }

    private func bind(_ path: WritableKeyPath<ProfileSettings, Bool>, _ settings: ProfileSettings) -> Binding<Bool> {
        Binding(get: { settings[keyPath: path] }, set: { on in
            held.change(shell, { $0[keyPath: path] = on }, refused: { place?.say(seen.words["error.try_again"] ?? "") })
        })
    }

    private func leave() { name.close(send, seen.words["error.name"], back) }

    private func send(_ typed: String) async -> String? {
        await sendProfile(shell, seen, person.id, ProfileUpdate.with { $0.name = typed })
    }

    private func delete() {
        working = true
        Task {
            let (status, body) = await shell.sendStatus("DELETE", "/v1/profiles/\(person.id)")
            working = false
            guard (200...299).contains(status) else { place?.say(refusal(body, seen)); return }
            let mine = person.id == seen.active
            name.forget()
            back()
            shell.keepAll(seen.profiles.filter { $0.id != person.id })
            // Whoever was watching as this profile has to say who they are now.
            if mine { shell.go(Address.profiles) }
        }
    }
}

/// The name on the page of a profile. There is no button to save it with, so it is sent when the
/// viewer is done with the field or leaves the page, and nothing typed is lost: the way out waits
/// for the answer and stays to say so when the name is refused. Going back again leaves all the
/// same, so nobody without a connection is held there.
@MainActor
@Observable
final class ProfileName {
    typealias Send = (String) async -> String?

    private final class Save {
        let value: String

        init(_ value: String) { self.value = value }
    }

    var typed: String {
        didSet {
            guard typed != oldValue else { return }
            wrong = nil
            refused = nil
            leaving = nil
        }
    }
    /// Why the name was not taken, said under the field.
    private(set) var wrong: String?

    private var kept: String
    private var sending: Save?
    private var refused: String?
    private var leaving: (() -> Void)?
    private var last: Task<Void, Never>?

    init(_ name: String) {
        typed = name
        kept = name
    }

    private var name: String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Sends the name if it is not the one the server has. One after another, so two answers never cross.
    func save(_ send: @escaping Send, _ empty: String?) {
        let new = name
        guard new != (sending?.value ?? kept) else { return }
        guard !new.isEmpty else { return refuse(new, empty ?? "") }
        let request = Save(new)
        sending = request
        let before = last
        last = Task {
            await before?.value
            let why = await send(new)
            if why == nil { kept = new }
            // A later name is already on its way, and its answer is the one that counts.
            guard sending === request else { return }
            sending = nil
            if let why { return refuse(new, why) }
            let go = leaving
            leaving = nil
            go?()
        }
    }

    /// The way out of the page.
    func close(_ send: @escaping Send, _ empty: String?, _ back: @escaping () -> Void) {
        guard leaving == nil, name != refused, name != kept || sending != nil else { return back() }
        leaving = back
        save(send, empty)
    }

    /// The page is gone, or the app is: a name still being typed is sent all the same.
    func left(_ send: @escaping Send, _ empty: String?) {
        guard !name.isEmpty, name != refused else { return }
        save(send, empty)
    }

    /// The profile is being taken away, and its name with it.
    func forget() { typed = kept }

    private func refuse(_ name: String, _ why: String) {
        leaving = nil
        guard self.name == name else { return }
        refused = name
        wrong = why
    }
}

/// Sends a change to a profile and keeps what the server made of it. Gives back why not, if not.
@MainActor
func sendProfile(_ shell: Shell, _ seen: Seen, _ id: String, _ change: ProfileUpdate) async -> String? {
    let (status, body) = await shell.sendStatus("PATCH", "/v1/profiles/\(id)", (try? change.serializedData()) ?? Data())
    guard (200...299).contains(status) else { return refusal(body, seen) }
    if let kept = try? Profile(serializedBytes: body) { shell.keep(kept) }
    return nil
}

/// The words for an age limit: its short name and what it does.
struct AgeWords {
    let name: String
    let help: String

    /// The limits the service keeps, narrowest first. A Kids profile never rises above the second.
    static let all = ["U", "PG", "12", "15", "18"]

    static func of(_ rating: String, kids: Bool, _ words: [String: String]) -> AgeWords {
        if kids { return AgeWords(name: words["profile.age.kids"] ?? "", help: words["profile.age.kids.help"] ?? "") }
        if rating == all.last { return AgeWords(name: words["profile.age.18"] ?? "", help: words["profile.age.18.help"] ?? "") }
        return AgeWords(name: (words["profile.age.limit"] ?? "").fill("age", number(rating)), help: words["profile.age.limit.help"] ?? "")
    }
}

/// How old a title may be made for and still be shown on a profile (reference: note 08, a stepper of
/// levels with the Kids profile last).
struct AgeRatings: View {
    let shell: Shell
    let seen: Seen
    let held: Held
    let person: Profile
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    /// The level tapped, drawn as chosen while the server is asked.
    @State private var going: String?

    var body: some View {
        let words = seen.words
        let limits = held.limits[person.id]
        let chosen = going ?? limits?.ageRating
        StepPage(title: person.name, backSays: words["common.back"] ?? "", back: back) {
            VStack(alignment: .leading, spacing: 0) {
                Text(AgeWords.of(chosen ?? "", kids: person.kids, words).help)
                    .brand(15, 400)
                    .foregroundStyle(quietInk)
                    .padding(16)
                ForEach(person.kids ? Array(AgeWords.all.prefix(2)) : AgeWords.all, id: \.self) { rating in
                    ChoiceLine(name: AgeWords.of(rating, kids: false, words).name, chosen: chosen == rating) { choose(rating, limits) }
                }
                // The main profile is a grown up's, and stays one.
                if !person.main {
                    SwitchLine(
                        mark: .icon("icon_face"), name: words["profile.age.kids"] ?? "", help: words["profile.age.kids.help"] ?? "",
                        on: Binding(get: { person.kids }, set: { kids in
                            Task { if let why = await sendProfile(shell, seen, person.id, ProfileUpdate.with { $0.kids = kids }) { place?.say(why) } }
                        })
                    )
                    .padding(.horizontal, 16)
                    .padding(.top, 24)
                }
            }
            .disabled(limits == nil || going != nil)
        }
        .task { await held.readLimits(shell, person.id) }
    }

    private func choose(_ rating: String, _ limits: ProfileLimits?) {
        // The titles blocked one by one are sent back as they were: this page does not show them.
        guard var next = limits, next.ageRating != rating else { return }
        next.ageRating = rating
        going = rating
        Task {
            await sendAsked(shell, seen, place, "PUT", "/v1/profiles/\(person.id)/limits", (try? next.serializedData()) ?? Data()) { body in
                held.keep((try? ProfileLimits(serializedBytes: body)) ?? next, for: person.id)
            } refused: { place?.say($0) }
            going = nil
        }
    }
}

/// The lock of a profile: what it does, and the way to put one on or take it off.
struct ProfileLock: View {
    let shell: Shell
    let seen: Seen
    let person: Profile
    let back: () -> Void

    @Environment(Place.self) private var place: Place?

    var body: some View {
        let words = seen.words
        StepPage(title: words["profile.lock"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(spacing: 20) {
                ZStack {
                    Circle().fill(Color.white.opacity(0.06)).frame(width: 132, height: 132)
                    Icon(person.hasPin_p ? "icon_locked" : "icon_lock_open", 60)
                }
                .padding(.top, 48)
                .decoration()
                Text(person.name).brand(22, 700).foregroundStyle(.white)
                Text(words["profile.settings.lock"] ?? "").brand(16, 400).foregroundStyle(quietInk).multilineTextAlignment(.center)
                LightButton(word: words[person.hasPin_p ? "profile.lock.remove" : "profile.lock"] ?? "", go: start).padding(.top, 12)
            }
            .padding(.horizontal, 32)
            .frame(maxWidth: .infinity)
        }
    }

    private func start() {
        place?.show {
            PasswordSheet(shell: shell, seen: seen, line: seen.words["profile.lock.password.help"] ?? "") {
                if person.hasPin_p { Task { if let why = await setPin(shell, seen, person, nil) { place?.say(why) } } } else {
                    place?.show { NewPin(shell: shell, seen: seen, person: person) }
                }
            }
        }
    }
}

@MainActor
private func setPin(_ shell: Shell, _ seen: Seen, _ person: Profile, _ pin: String?) async -> String? {
    let body = (try? PinSet.with { if let pin { $0.pin = pin } }.serializedData()) ?? Data()
    let (status, reply) = await shell.sendStatus("PUT", "/v1/profiles/\(person.id)/pin", body)
    guard (200...299).contains(status) else { return refusal(reply, seen) }
    var next = person
    next.hasPin_p = pin != nil
    shell.keep(next)
    return nil
}

/// Typing a new PIN, and the same again.
private struct NewPin: View {
    let shell: Shell
    let seen: Seen
    let person: Profile

    @Environment(Place.self) private var place: Place?
    @State private var first = ""
    @State private var typed = ""
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        FootSheet(title: words["profile.lock"] ?? "", closeSays: words["say.close"] ?? "") {
            VStack(spacing: 20) {
                Text(words[first.isEmpty ? "profile.lock.pin.help" : "profile.lock.confirm.help"] ?? "")
                    .brand(15, 400)
                    .foregroundStyle(quietInk)
                    .frame(maxWidth: .infinity, alignment: .leading)
                PinBoxes(digits: pinDigits(seen), pin: $typed, wrong: wrong != nil, says: words["say.pin"] ?? "", full: take)
                Wrong(word: wrong)
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 12)
        }
    }

    private func take(_ pin: String) {
        if first.isEmpty {
            wrong = nil
            first = pin
            typed = ""
        } else if pin != first {
            wrong = seen.words["profile.lock.mismatch"]
            first = ""
            typed = ""
        } else {
            Task {
                if let why = await setPin(shell, seen, person, pin) {
                    wrong = why
                    first = ""
                    typed = ""
                } else { place?.close() }
            }
        }
    }
}

@MainActor
func pinDigits(_ seen: Seen) -> Int { seen.limits.pinDigits > 0 ? Int(seen.limits.pinDigits) : 4 }

/// Every picture this profile may wear, a set a row.
struct PickIcon: View {
    let shell: Shell
    let seen: Seen
    let person: Profile
    let back: () -> Void

    @Environment(Place.self) private var place: Place?
    @State private var sets: [AvatarSet]?
    @State private var refused = false
    @State private var working = false

    var body: some View {
        let words = seen.words
        StepPage(title: words["profile.icon"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            if refused {
                Problem(title: words["error.no_server"] ?? "", action: words["say.try_again"] ?? "") { Task { await read() } }.padding(.vertical, 60)
            } else {
                VStack(alignment: .leading, spacing: 28) {
                    ForEach(Array((sets ?? []).enumerated()), id: \.offset) { _, set in
                        VStack(alignment: .leading, spacing: 10) {
                            Text(set.name).brand(18, 700).foregroundStyle(.white).padding(.horizontal, 16).accessibilityAddTraits(.isHeader)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(spacing: 10) {
                                    ForEach(Array(set.pictures.enumerated()), id: \.element.path) { at, picture in
                                        face(picture, set, at, words)
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .frame(height: 100)
                        }
                    }
                }
                .padding(.top, 16)
            }
        }
        .disabled(working)
        .task { await read() }
    }

    private func face(_ picture: AvatarPicture, _ set: AvatarSet, _ at: Int, _ words: [String: String]) -> some View {
        let worn = person.avatar == picture.path
        let says = picture.name.isEmpty ? (words["say.avatar_in_set"] ?? "").fill("n", number(at + 1)).fill("set", set.name) : picture.name
        var shown = person
        shown.avatar = picture.path
        return Button { wear(picture.path) } label: {
            ProfileAvatar(pictures: shell.pictures, profile: shown, server: seen.server, size: 96, cornerRadius: Corner.card)
                .overlay { if worn { RoundedRectangle(cornerRadius: Corner.card).strokeBorder(.white, lineWidth: 3) } }
        }
        .buttonStyle(Pressed())
        .says(says, on: worn)
    }

    private func read() async {
        refused = false
        let found = await shell.read("/v1/profiles/\(person.id)/avatars", as: AvatarSets.self)
        sets = found?.sets
        refused = found == nil
    }

    private func wear(_ path: String) {
        working = true
        Task {
            let why = await sendProfile(shell, seen, person.id, ProfileUpdate.with { $0.avatar = path })
            working = false
            if let why { place?.say(why) } else { back() }
        }
    }
}

/// Another person on the account: a face to come, a name, and whether they are a child.
struct AddProfile: View {
    let shell: Shell
    let seen: Seen
    let back: () -> Void

    @State private var name = ""
    @State private var kids = false
    @State private var working = false
    @State private var wrong: String?

    var body: some View {
        let words = seen.words
        StepPage(title: words["profile.add"] ?? "", backSays: words["common.back"] ?? "", back: back) {
            VStack(spacing: 20) {
                Text((words["profile.add.help"] ?? "").fill("brand", seen.brand))
                    .brand(15, 400)
                    .foregroundStyle(quietInk)
                    .multilineTextAlignment(.center)
                ProfileAvatar(
                    pictures: shell.pictures, profile: Profile.with { $0.name = name; $0.kids = kids },
                    server: seen.server, size: 108, cornerRadius: Corner.card
                )
                Typed(name: words["profile.name"] ?? "", text: $name, kind: .name, wrong: wrong != nil, submit: save)
                    .onChange(of: name) { _, typed in
                        wrong = nil
                        let most = Int(seen.limits.profileNameMax)
                        if most > 0, typed.count > most { name = String(typed.prefix(most)) }
                    }
                Wrong(word: wrong)
                SwitchLine(mark: .icon("icon_face"), name: words["profile.age.kids"] ?? "", help: words["profile.age.kids.help"] ?? "", on: $kids)
                FinishButton(word: words["common.save"] ?? "", working: working, go: save)
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .padding(16)
        }
    }

    private func save() {
        let typed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty, !working else { return wrong = seen.words["error.name"] }
        working = true
        Task {
            let body = (try? ProfileCreate.with { $0.name = typed; $0.kids = kids }.serializedData()) ?? Data()
            let (status, reply) = await shell.sendStatus("POST", "/v1/profiles", body)
            working = false
            guard (200...299).contains(status), let made = try? Profile(serializedBytes: reply) else { return wrong = refusal(reply, seen) }
            shell.keepAll(seen.profiles + [made])
            back()
        }
    }
}
