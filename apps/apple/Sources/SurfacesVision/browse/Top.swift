import Contract
import Ports
import SurfacesShared
import SwiftUI

/// What a profile's menu offers, in the television's order.
enum MenuPick: Equatable {
    case switchProfiles
    case other(Profile)
    case settings
    case help
}

func menuPicks(profiles: [Profile], current: Profile?) -> [MenuPick] {
    var picks: [MenuPick] = [.switchProfiles]
    picks += profiles.filter { $0.id != current?.id }.map(MenuPick.other)
    if !profiles.isEmpty, current?.kids != true { picks.append(.settings) }
    return picks + [.help]
}

func bellSays(_ words: [String: String], unread: Int) -> String {
    guard unread > 0, let pattern = words["say.notifications_unread"], !pattern.isEmpty else {
        return words["notifications.title"] ?? ""
    }
    return pattern.fill("n", unread)
}

@MainActor
func personHere(_ seen: Seen) -> Profile? {
    seen.profiles.first { $0.id == seen.active } ?? seen.profiles.first
}

/// The two ends of the television's bar, along the top of a page: the face with its menu at the
/// start, the bell and the mark at the end. What stands between them there is the window's own
/// tab bar here.
struct Top: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let page: Page

    static let face: CGFloat = 40

    var body: some SwiftUI.View {
        HStack(spacing: 12) {
            if let person = personHere(seen) { who(person) }
            Spacer(minLength: 0)
            if seen.active != nil {
                RoundButton(icon: "icon_bell", says: bellSays(seen.words, unread: seen.unreadNotifications), quiet: false) {
                    shell.go(Address.notifications)
                }
                .overlay(alignment: .topTrailing) { count }
            }
            Mark(44).frame(width: Reach.target, height: Reach.target)
        }
        .padding(.leading, page.edge - (Reach.target - Self.face) / 2)
        .padding(.trailing, page.edge - (Reach.target - 44) / 2)
        .frame(height: Reach.target)
    }

    @ViewBuilder
    private var count: some SwiftUI.View {
        if seen.unreadNotifications > 0 {
            Text(number(seen.unreadNotifications))
                .brand(BrandFont.fixed(14), 800)
                .foregroundStyle(Ink)
                .padding(.horizontal, 6)
                .frame(minWidth: 22, minHeight: 22)
                .background(Accent, in: Capsule())
                .padding(4)
                .allowsHitTesting(false)
                .decoration()
        }
    }

    private func who(_ person: Profile) -> some SwiftUI.View {
        Menu {
            ForEach(Array(menuPicks(profiles: seen.profiles, current: person).enumerated()), id: \.offset) { _, pick in
                switch pick {
                case .switchProfiles:
                    Button(seen.say("menu.switch")) { shell.go(Address.profiles) }
                case .other(let other):
                    Button {
                        enter(other)
                    } label: {
                        if other.hasPin_p { Label(other.name, systemImage: "lock") } else { Text(other.name) }
                    }
                    .accessibilityLabel(other.hasPin_p ? seen.say("say.profile_locked").fill("name", other.name) : other.name)
                case .settings:
                    Button { shell.go(Address.settings) } label: { Label(seen.say("menu.settings"), systemImage: "gearshape") }
                case .help:
                    Button { shell.go(Address.help) } label: { Label(seen.say("menu.help"), systemImage: "questionmark.circle") }
                }
            }
        } label: {
            HStack(spacing: 6) {
                ProfileAvatar(
                    pictures: shell.pictures, profile: person, server: seen.server, size: Self.face,
                    cornerRadius: Round.face(Self.face)
                )
                Icon("icon_caret_down", 14).decoration()
            }
            .padding(.horizontal, (Reach.target - Self.face) / 2)
            .frame(height: Reach.target)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .reachable(says: person.name, corner: Reach.target / 2)
    }

    private func enter(_ other: Profile) {
        if other.hasPin_p { return shell.go(Address.profiles) }
        shell.speak(other.language)
        shell.act(.enterProfile(ActionEnterProfile(profile: other.id)))
    }
}
