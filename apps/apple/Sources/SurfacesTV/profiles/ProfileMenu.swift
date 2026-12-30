import Contract
import Ports
import SwiftUI

enum ProfileMenuPick: Equatable {
    case switchProfiles
    case other(Profile)
    case settings
    case help
}

/// The lines shown in the profile menu, in order: current profile (Switch Profiles), the other
/// profiles, Settings (for adult profiles when signed in), and Get Help (`ProfileMenu.kt:106-114`).
func profileMenuPicks(profiles: [Profile], current: Profile?) -> [ProfileMenuPick] {
    let others = profiles.filter { $0.id != current?.id }
    let showSettings = !profiles.isEmpty && current?.kids != true
    var picks: [ProfileMenuPick] = [.switchProfiles] + others.map(ProfileMenuPick.other)
    if showSettings { picks.append(.settings) }
    picks.append(.help)
    return picks
}

/// The card's padding, and a line's padding before its face.
let menuInset: CGFloat = 12
private let linePad: CGFloat = 16
private let lineHigh: CGFloat = 84
private let menuFace: CGFloat = 60

/// The card opens from the face in the top bar: its first face is centred where that face is
/// (the bar's face is 48 at the page edge, centre 68), so the menu seems to grow out of it.
private let menuX = pageEdge + 24 - menuFace / 2 - linePad - menuInset
private let menuY = 68 - lineHigh / 2 - menuInset

/// One line of the card: a face or an icon, a word, and what it does.
private struct Line<Lead: View>: View {
    let on: Bool
    let word: String
    var under: String? = nil
    @ViewBuilder let lead: (Color) -> Lead

    var body: some View {
        let ink = on ? Back : Color.white
        HStack(spacing: 20.ref) {
            lead(ink).frame(width: menuFace.ref, height: menuFace.ref)
            VStack(alignment: .leading, spacing: 0) {
                Text(word).brand(28, under != nil ? 700 : 400).foregroundStyle(ink).lineLimit(1).frame(height: 34.ref)
                if let under { Text(under).brand(22).foregroundStyle(on ? Back : Muted).lineLimit(1).frame(height: 28.ref) }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, linePad.ref)
        .frame(height: lineHigh.ref)
        .background(on ? Color.white : .clear, in: shapeOf(Round.inside(Round.panel, menuInset)))
        // The line draws its own word, and the line under it where there is one, so it gathers both
        // rather than being given a copy. The face or icon at its head is decoration: the word
        // beside it says the same thing. `on` is the white plate, which a person listening cannot
        // see. Mirrors `saysItsWords(on)` in android's `tv/profiles/ProfileMenu.kt`.
        .saysItsWords(on: on)
    }
}

/// The card behind the face: who is watching, the other profiles, Settings (non-kids), and help.
/// A television app has no Exit line on Apple TV: the system's own Back leaves the app, and there
/// is no way for an app to quit.
struct ProfileMenu: View {
    let shell: Shell
    let seen: Seen
    let person: Profile?
    let leave: () -> Void
    @State private var at = 0

    /// The words of a line of the card, for what the remote is on. The words themselves are the
    /// same ones the line draws, so nothing here is written in English.
    private func wordOf(_ pick: ProfileMenuPick?) -> String {
        switch pick {
        case .switchProfiles: return sayBoth(person?.name, seen.say("menu.switch"))
        case .other(let other): return other.name
        case .settings: return seen.say("menu.settings")
        case .help: return seen.say("menu.help")
        case nil: return ""
        }
    }

    var body: some View {
        let picks = profileMenuPicks(profiles: seen.profiles, current: person)
        let index = min(max(at, 0), max(0, picks.count - 1))
        let cardShape = shapeOf(Round.panel)

        func choose() {
            switch picks[index] {
            case .switchProfiles: shell.go(Address.profiles)
            case .other(let other):
                if other.hasPin_p {
                    shell.go(Address.profiles)
                } else {
                    shell.speak(other.language)
                    shell.act(.enterProfile(ActionEnterProfile(profile: other.id)))
                }
            case .settings:
                leave()
                shell.go(Address.settings)
            case .help:
                leave()
                shell.go(Address.help)
            }
        }

        return ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                ForEach(Array(picks.enumerated()), id: \.offset) { idx, pick in
                    let on = idx == index
                    switch pick {
                    case .switchProfiles:
                        Line(on: on, word: person?.name ?? "", under: seen.say("menu.switch")) { _ in
                            Face(shell.pictures, person, menuFace, seen.server)
                        }
                    case .other(let other):
                        Line(on: on, word: other.name) { _ in Face(shell.pictures, other, menuFace, seen.server) }
                    case .settings:
                        Line(on: on, word: seen.say("menu.settings")) { Icon("icon_gear", 38, tint: $0) }
                    case .help:
                        Line(on: on, word: seen.say("menu.help")) { Icon("icon_question", 38, tint: $0) }
                    }
                }
            }
            .padding(menuInset.ref)
            .frame(width: 470.ref)
            .background(Plate, in: cardShape)
            .overlay(cardShape.stroke(Color.white.opacity(0.14), lineWidth: 2.ref))
            .offset(x: menuX.ref, y: menuY.ref)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color.black.opacity(0.55))
        // What the remote is on: a line of the card. The first line is who is watching and opens the
        // chooser, then other profiles, Settings (adult profiles), and Get Help.
        .remote(says: wordOf(picks[safe: index])) { word in
            switch word {
            case .up: if index > 0 { at = index - 1 }
            case .down: if index < picks.count - 1 { at = index + 1 }
            case .ok: choose()
            // The card hangs from the face at the left, so Left closes it as Back does.
            case .back, .left: leave()
            default: break
            }
            return true
        }
    }
}
