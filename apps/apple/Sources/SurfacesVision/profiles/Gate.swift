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

/// Who is watching: the profiles in a column at the leading side, and a title picked for one of
/// them filling the rest, as on the television.
///
/// The television shows the title of the profile the remote is on. Nothing here knows which face
/// is looked at, so it is the title of who watched last.
struct Gate: SwiftUI.View {
    private enum Step: Equatable { case choose, add, pin(Profile, edit: Bool), edit(Profile) }

    let shell: Shell
    let seen: Seen
    @State private var hello: Hello?
    @State private var step = Step.choose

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
        ZStack(alignment: .topLeading) {
            if !page.narrow, let who = personHere(seen) { GateFeature(shell: shell, id: who.id, page: page) }
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 16) {
                        if seen.active != nil { RoundButton(icon: "icon_back", says: seen.say("common.back"), act: shell.back) }
                        Mark(page.of(68))
                    }
                    Text(seen.say("profiles.choose")).brand(page.of(44), 700).foregroundStyle(Ink)
                        .accessibilityAddTraits(.isHeader)
                        .padding(.bottom, 6)
                    ForEach(seen.profiles, id: \.id) { person in
                        GateRow(pictures: shell.pictures, person: person, server: seen.server, words: seen.words, page: page) {
                            if person.hasPin_p { step = .pin(person, edit: false) } else { enter(person) }
                        } edit: {
                            step = person.hasPin_p ? .pin(person, edit: true) : .edit(person)
                        }
                    }
                    if seen.profiles.count < limits.profiles {
                        GateAdd(word: seen.say("profile.add"), page: page) { step = .add }
                    }
                }
                .frame(width: page.narrow ? nil : page.of(600), alignment: .leading)
                .padding(.leading, page.edge)
                .padding(.vertical, 28)
            }
            .scrollIndicators(.hidden)
        }
    }
}

private let face: CGFloat = 92

/// One profile: the face and the name open it, the pencil beside them changes it.
struct GateRow: SwiftUI.View {
    let pictures: Pictures
    let person: Profile
    let server: String
    let words: [String: String]
    let page: Page
    let act: () -> Void
    let edit: () -> Void

    var body: some SwiftUI.View {
        HStack(spacing: 8) {
            Button(action: act) {
                HStack(spacing: 18) {
                    ProfileAvatar(pictures: pictures, profile: person, server: server, size: face, cornerRadius: Round.face(face))
                        .overlay(alignment: .bottomTrailing) {
                            if person.kids {
                                Text((words["profile.badge.kids"] ?? "").uppercased()).brand(11, 800).foregroundStyle(Ink)
                                    .padding(.horizontal, 6).padding(.vertical, 2)
                                    .background(Color.black.opacity(0.72), in: shapeOf(Round.chip))
                                    .padding(5)
                            }
                        }
                    Text(person.name).brand(page.of(40), 700).foregroundStyle(Ink).lineLimit(2).multilineTextAlignment(.leading)
                    if person.hasPin_p { Icon("icon_locked", 20, tint: Muted) }
                    Spacer(minLength: 0)
                }
                .padding(6)
            }
            .buttonStyle(.plain)
            .reachable(
                says: person.hasPin_p ? (words["say.profile_locked"] ?? "").fill("name", person.name) : person.name,
                corner: Round.face(face) + 6
            )
            RoundButton(icon: "icon_pencil", says: (words["profile.edit"] ?? "") + "\n" + person.name, quiet: false, act: edit)
        }
    }
}

struct GateAdd: SwiftUI.View {
    let word: String
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        Button(action: act) {
            HStack(spacing: 18) {
                shapeOf(Round.face(face)).fill(Raised).frame(width: face, height: face).overlay(Icon("icon_plus", 32, tint: Ink))
                Text(word).brand(page.of(40), 700).foregroundStyle(Ink)
                Spacer(minLength: 0)
            }
            .padding(6)
        }
        .buttonStyle(.plain)
        .reachable(says: word, corner: Round.face(face) + 6)
    }
}

/// A title the server picked for a profile, large on the trailing side.
struct GateFeature: SwiftUI.View {
    let shell: Shell
    let id: String
    let page: Page
    @State private var shown: Tile?

    var body: some SwiftUI.View {
        let box = CGSize(width: page.width * 0.72, height: page.height)
        ZStack(alignment: .bottomTrailing) {
            if let shown {
                Art(shell.pictures, images: shown.images, box: box)
                    .frame(width: box.width, height: box.height)
                    .overlay(LinearGradient(stops: [.init(color: .clear, location: 0.6), .init(color: .black.opacity(0.7), location: 1)], startPoint: .top, endPoint: .bottom))
                    // Last, so the picture has no edge where it meets the ground under the pencils.
                    .overlay(LinearGradient(stops: [.init(color: Back, location: 0.12), .init(color: Back.opacity(0), location: 0.55)], startPoint: .leading, endPoint: .trailing)
                        .flipsForRightToLeftLayoutDirection(true))
                VStack(alignment: .trailing, spacing: 6) {
                    Text(shown.name).brand(page.of(56), 800).foregroundStyle(Ink).lineLimit(2)
                    Text(shown.tags.joined(separator: " · ")).brand(page.of(28)).foregroundStyle(InkSoft)
                }
                .multilineTextAlignment(.trailing)
                .padding(page.of(56))
            }
        }
        .frame(width: page.width, height: page.height, alignment: .bottomTrailing)
        .transition(.opacity)
        .decoration()
        .task(id: id) {
            let got = await shell.read("/v1/profiles/\(id)/feature").flatMap { try? Tile(serializedBytes: $0) }
            if !Task.isCancelled { withAnimation(.linear(duration: 0.5)) { shown = got } }
        }
    }
}
