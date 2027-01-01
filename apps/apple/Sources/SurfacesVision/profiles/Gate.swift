import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The limits the server sets, or the ones every server has had so far.
struct GateLimits {
    var profiles = 5
    var name = 32
    var pin = 4

    init(_ hello: Hello? = nil) {
        guard let hello, hello.hasLimits else { return }
        let sent = hello.limits
        if sent.hasProfilesMax { profiles = Int(sent.profilesMax) }
        if sent.hasProfileNameMax { name = Int(sent.profileNameMax) }
        if sent.hasPinDigits { pin = max(1, Int(sent.pinDigits)) }
    }
}

/// Who is watching: large profile pictures in one centred row, names underneath, and "Choose a
/// Profile" above with nothing competing. More than five profiles scroll smoothly; edit and add
/// stay one pinch away.
struct Gate: SwiftUI.View {
    private enum Step: Equatable { case choose, add, pin(Profile, edit: Bool), edit(Profile) }

    let shell: Shell
    let seen: Seen
    @State private var hello: Hello?
    @State private var step = Step.choose
    @State private var editing = false

    var body: some SwiftUI.View {
        let limits = GateLimits(hello)
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            switch step {
            case .choose: choose(page, limits)
            case .add: AddProfile(shell: shell, seen: seen, nameMost: limits.name, page: page) { step = .choose }
            case .edit(let person): EditProfile(shell: shell, seen: seen, start: person, limits: limits, page: page) { step = .choose }
            case .pin(let person, let edit):
                PinPage(shell: shell, seen: seen, person: person, count: limits.pin, page: page, unlocked: { pin in
                    if edit { step = .edit(person) } else { enter(person, pin) }
                }, leave: { step = .choose })
            }
        }
        .task { hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) } }
    }

    private func enter(_ person: Profile, _ pin: String? = nil) {
        shell.speak(person.hasLanguage ? person.language : nil)
        shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: person.id)))
    }

    private func choose(_ page: Page, _ limits: GateLimits) -> some SwiftUI.View {
        let places = seen.profiles.count + (seen.profiles.count < limits.profiles ? 1 : 0)
        let size = ProfileTile.size(for: page, places: places)
        return ZStack(alignment: .topLeading) {
            ScrollView {
                VStack(spacing: page.of(40)) {
                    Spacer(minLength: 48)
                    Text(seen.say("profiles.choose"))
                        .brand(page.of(52), 700)
                        .foregroundStyle(Ink)
                        .multilineTextAlignment(.center)
                        .accessibilityAddTraits(.isHeader)
                    ScrollView(.horizontal) {
                        HStack(alignment: .top, spacing: page.of(32)) {
                            ForEach(seen.profiles, id: \.id) { person in
                                ProfileTile(
                                    pictures: shell.pictures, person: person, server: seen.server,
                                    words: seen.words, page: page, size: size, editing: editing
                                ) {
                                    if editing {
                                        step = person.hasPin_p ? .pin(person, edit: true) : .edit(person)
                                    } else if person.hasPin_p {
                                        step = .pin(person, edit: false)
                                    } else {
                                        enter(person)
                                    }
                                }
                            }
                            if seen.profiles.count < limits.profiles {
                                AddProfileTile(word: seen.say("profile.add"), page: page, size: size) {
                                    editing = false
                                    step = .add
                                }
                            }
                        }
                        .frame(minWidth: page.inner)
                        .padding(.horizontal, page.edge)
                        .padding(.vertical, 8)
                    }
                    .scrollIndicators(.hidden)
                    .scrollClipDisabled()
                    if !seen.profiles.isEmpty {
                        Pill(word: seen.say(editing ? "common.done" : "profiles.manage"), first: editing, compact: true, page: page) {
                            editing.toggle()
                        }
                    }
                    Spacer(minLength: 36)
                }
                .frame(minHeight: page.height)
                .frame(maxWidth: .infinity)
            }
            .scrollIndicators(.hidden)
            // While it asks who is watching there is nothing to go back to.
            if seen.active != nil, !seen.asksWho {
                RoundButton(icon: "icon_back", says: seen.say("common.back"), act: shell.back)
                    .padding(.leading, page.edge)
                    .padding(.top, 24)
            }
        }
    }
}

/// One profile portrait with its name centred underneath.
struct ProfileTile: SwiftUI.View {
    let pictures: Pictures
    let person: Profile
    let server: String
    let words: [String: String]
    let page: Page
    let size: CGFloat
    var editing = false
    let act: () -> Void

    static func size(for page: Page, places: Int = 5) -> CGFloat {
        // Leave room for Add Profile and the four points around each face.
        let count = CGFloat(min(max(places, 1), 5))
        let room = (page.inner - (count - 1) * page.of(32)) / count - 8
        return min(page.of(240), 188, room.rounded(.down))
    }

    var body: some SwiftUI.View {
        let spoken: String = if editing {
            (words["profile.edit"] ?? "") + "\n" + person.name
        } else if person.hasPin_p {
            (words["say.profile_locked"] ?? "").fill("name", person.name)
        } else {
            person.name
        }
        Button(action: act) {
            VStack(spacing: 12) {
                ProfileAvatar(pictures: pictures, profile: person, server: server, size: size, cornerRadius: Round.face(size))
                    .overlay(alignment: .bottomTrailing) {
                        if person.kids {
                            Text((words["profile.badge.kids"] ?? "").uppercased()).brand(11, 800).foregroundStyle(Ink)
                                .padding(.horizontal, 6).padding(.vertical, 2)
                                .background(Color.black.opacity(0.72), in: shapeOf(Round.chip))
                                .padding(8)
                        }
                    }
                    .overlay {
                        if editing {
                            shapeOf(Round.face(size)).fill(Back.opacity(0.5))
                                .overlay {
                                    Icon("icon_pencil", 30, tint: Ink)
                                        .frame(width: 56, height: 56)
                                        .background(Back.opacity(0.68), in: Circle())
                                }
                        }
                    }
                HStack(spacing: 6) {
                    Text(person.name)
                        .brand(page.of(28), 600)
                        .foregroundStyle(InkSoft)
                        .lineLimit(2)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                    if person.hasPin_p { Icon("icon_locked", 16, tint: Muted) }
                }
                // A width and not a most: a tile asked for its size with no width offered would
                // promise the name one line, and a name of two would push its face up the row.
                .frame(width: size)
            }
            .padding(4)
        }
        .buttonStyle(.plain)
        .reachable(says: spoken, corner: Round.face(size))
    }
}

struct AddProfileTile: SwiftUI.View {
    let word: String
    let page: Page
    let size: CGFloat
    let act: () -> Void

    var body: some SwiftUI.View {
        Button(action: act) {
            VStack(spacing: 12) {
                shapeOf(Round.face(size)).fill(Raised)
                    .frame(width: size, height: size)
                    .overlay(Icon("icon_plus", 36, tint: Ink))
                Text(word)
                    .brand(page.of(28), 600)
                    .foregroundStyle(Muted)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(width: size)
            }
            .padding(4)
        }
        .buttonStyle(.plain)
        .reachable(says: word, corner: Round.face(size))
    }
}
