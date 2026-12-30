import Contract
import Ports
import SwiftUI

private let defaultProfilesMax = 5
private let defaultNameMax = 32
private let defaultPinDigits = 4

/// Who is watching: a column of profiles on the left, and a title chosen for the one in focus.
public struct Profiles: View {
    let shell: Shell
    let seen: Seen
    @State private var hello: Hello?
    @State private var at = 0
    @State private var pencil = false
    @State private var locked: Profile?
    @State private var editing: Profile?
    @State private var adding = false
    @State private var wanted: String?

    /// True once this run has been past the chooser, so Back returns rather than leaves the app.
    var fromInside = false

    public init(shell: Shell, seen: Seen, fromInside: Bool = false) {
        self.fromInside = fromInside
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let list = seen.profiles
        // A hello with no limits, or a limit it does not carry, keeps the default: a missing number
        // read as 0 would allow no profiles at all.
        let limits = hello.flatMap { $0.hasLimits ? $0.limits : nil }
        let profilesMax = limits.flatMap { $0.hasProfilesMax ? Int($0.profilesMax) : nil } ?? defaultProfilesMax
        let nameMax = limits.flatMap { $0.hasProfileNameMax ? Int($0.profileNameMax) : nil } ?? defaultNameMax
        let pinDigits = limits.flatMap { $0.hasPinDigits ? Int($0.pinDigits) : nil } ?? defaultPinDigits
        let canAdd = list.count < profilesMax
        let maxIndex = canAdd ? list.count : list.count - 1

        Group {
            if adding {
                AddProfile(shell: shell, seen: seen, nameMax: nameMax) { created in
                    adding = false
                    pencil = false
                    wanted = created
                }
            } else if let person = editing {
                EditProfile(shell: shell, seen: seen, person: person, pinDigits: pinDigits) {
                    editing = nil
                    pencil = false
                }
            } else if let person = locked {
                PinPanel(shell: shell, seen: seen, person: person, digitsCount: pinDigits, unlocked: { pin in
                    let toEdit = pencil
                    locked = nil
                    if toEdit {
                        editing = person
                    } else {
                        shell.speak(person.language)
                        shell.act(.enterProfile(ActionEnterProfile(pin: pin, profile: person.id)))
                    }
                }, leave: { locked = nil })
            } else {
                chooser(list, list[safe: at] ?? list.last, canAdd, maxIndex)
            }
        }
        .task { hello = await shell.read("/v1/hello").flatMap { try? Hello(serializedBytes: $0) } }
        .onChange(of: list.map(\.id)) { _, ids in
            // A profile just made takes the focus once it is in the list.
            if let wanted, let found = ids.firstIndex(of: wanted) {
                at = found
                self.wanted = nil
            }
            if maxIndex >= 0 && at > maxIndex { at = maxIndex }
        }
    }

    private func chooser(_ list: [Profile], _ feature: Profile?, _ canAdd: Bool, _ maxIndex: Int) -> some View {
        let person = list[safe: at]

        func press(_ word: Word) -> Bool {
            switch word {
            case .up:
                guard at > 0 else { return false }
                at -= 1
                pencil = false
            case .down:
                guard at < maxIndex else { return false }
                at += 1
                pencil = false
            case .left:
                guard person != nil else { return false }
                pencil = true
            case .right: pencil = false
            case .ok:
                if let person {
                    if person.hasPin_p { locked = person }
                    else if pencil { editing = person }
                    else {
                        shell.speak(person.language)
                        shell.act(.enterProfile(ActionEnterProfile(profile: person.id)))
                    }
                } else if canAdd {
                    adding = true
                }
            // Opened with Switch Profiles, Back returns to the page; at the start of the app it leaves.
            case .back:
                if fromInside { shell.back() } else { return false }
            }
            return true
        }

        // What the remote is on: a profile, or the row that makes a new one. This screen paints its
        // own focus, so this is what a person using a screen reader hears as they press keys
        // (`app/Remote.swift`). Left puts the pencil on the profile, which changes what Ok does
        // rather than where the remote is, so it is said too.
        let hereIs = person.map { who in
            sayBoth(
                who.hasPin_p ? seen.say("say.profile_locked").fill("name", who.name) : who.name,
                pencil ? seen.say("profile.edit") : nil
            )
        } ?? (canAdd ? seen.say("profile.add") : "")

        return ZStack(alignment: .topLeading) {
            if let feature { ProfileFeature(shell: shell, id: feature.id) }
            VStack(alignment: .leading, spacing: 8.ref) {
                // The brand's mark is decoration (`Mark` marks itself): the page's own line is
                // drawn under it and says what the page is for.
                Mark(68)
                Text(seen.say("profiles.choose")).brand(30, 600).foregroundStyle(.white)
                    .lineLimit(2)
                    .accessibilityAddTraits(.isHeader)
            }
            .frame(width: 560.ref, alignment: .leading)
            .offset(x: 193.ref, y: 34.ref)
            VStack(alignment: .leading, spacing: 26.ref) {
                ForEach(Array(list.enumerated()), id: \.element.id) { index, profile in
                    ProfileRow(
                        pictures: shell.pictures,
                        person: profile, on: index == at, pencil: pencil && index == at,
                        server: seen.server,
                        pencilWord: seen.say("profile.edit"),
                        lockedWord: seen.say("say.profile_locked").fill("name", profile.name),
                        kidsWord: seen.say("profile.badge.kids")
                    )
                }
                if canAdd { AddProfileRow(word: seen.say("profile.add"), on: at == list.count) }
            }
            .frame(width: 720.ref, alignment: .topLeading)
            .offset(y: 168.ref)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .remote(says: hereIs) { press($0) }
    }
}
