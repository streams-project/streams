import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The sheet behind the face at the head of the viewer's page: who is watching, everyone else on
/// the account, and the ways to the settings, the account, help and out (reference: faces 100 and
/// 64, lines 58 high at a pitch of 70).
struct ProfileSheet: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @State private var managing = false
    @State private var leaving = false

    var body: some View {
        let words = seen.words
        let me = seen.profiles.first { $0.id == seen.active }
        let others = seen.profiles.filter { $0.id != seen.active }

        VStack(spacing: 0) {
            Capsule().fill(Color.white.opacity(0.35)).frame(width: 32, height: 4).padding(.top, 10).decoration()
            ZStack {
                Text(words["profile.settings"] ?? "").brand(20, 700).foregroundStyle(.white).accessibilityAddTraits(.isHeader)
                RoundClose(says: words["say.close"] ?? "") { place?.close() }.frame(maxWidth: .infinity, alignment: .trailing)
            }
            .padding(.horizontal, 10)
            .frame(height: grown(56))

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: 0) {
                    if let me { card(me, words) }

                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(alignment: .top, spacing: 16) {
                            ForEach(others, id: \.id) { other($0, words) }
                            if managing, seen.profiles.count < Int(seen.limits.profilesMax) { add(words) }
                        }
                        .padding(.horizontal, 24)
                        .containerRelativeFrame(.horizontal, alignment: .center) { width, _ in max(width, CGFloat(others.count) * 80 + 32) }
                    }
                    .padding(.top, 24)

                    if !seen.profiles.isEmpty, me?.kids != true {
                        Button { withAnimation(.easeOut(duration: 0.2)) { managing.toggle() } } label: {
                            Text(words[managing ? "common.done" : "profiles.manage"] ?? "")
                                .brand(16, 700)
                                .foregroundStyle(managing ? Back : .white)
                                .padding(.horizontal, 17)
                                .frame(minHeight: 43)
                                .background(managing ? Color.white : Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: min(Corner.button, 21.5)))
                        }
                        .buttonStyle(Pressed())
                        .saysItsWords()
                        .padding(.vertical, 36)
                    }

                    VStack(spacing: 12) {
                        // The server keeps both from a Kids profile, so neither is offered on one.
                        if me?.kids != true {
                            line("icon_gear", words["settings.title"]) { settings([]) }
                            line("icon_person", words["settings.account"]) { settings([.account]) }
                        }
                        line("icon_question", words["help.title"]) { shell.go(Address.help) }
                        line("icon_leave", words["menu.sign_out"]) { leaving = true }
                    }
                    .padding(.horizontal, 16)
                    .padding(.bottom, 24)
                }
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .frame(maxWidth: 560)
        .frame(maxWidth: .infinity)
        .background {
            UnevenRoundedRectangle(topLeadingRadius: Corner.card, topTrailingRadius: Corner.card)
                .fill(sheetFill)
                .ignoresSafeArea(edges: .bottom)
        }
        .padding(.top, 8)
        .alert(words["menu.sign_out"] ?? "", isPresented: $leaving) {
            Button(words["common.cancel"] ?? "", role: .cancel) {}
            Button(words["menu.sign_out"] ?? "", role: .destructive) {
                place?.close()
                shell.act(.signOut(ActionSignOut(everywhere: false)))
            }
        } message: {
            Text(words["menu.sign_out.ask_here"] ?? "")
        }
    }

    private func settings(_ steps: [SettingsStep]) {
        place?.enter(steps)
        shell.go(Address.settings)
    }

    private func card(_ me: Profile, _ words: [String: String]) -> some View {
        VStack(spacing: 10) {
            ProfileAvatar(pictures: shell.pictures, profile: me, server: seen.server, size: 100, cornerRadius: Corner.card)
            HStack(spacing: 6) {
                Text(me.name).brand(17, 700).foregroundStyle(.white).lineLimit(1)
                if me.kids { kidsBadge(9, words) }
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 16)
        .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: Corner.panel))
        .overlay(alignment: .trailing) {
            if !me.kids {
                Button { settings([.profile(me.id)]) } label: { Icon("icon_pencil", 24).frame(width: 56, height: 56) }
                    .buttonStyle(Pressed())
                    .says(sayBoth(words["profile.edit"], me.name))
                    .padding(.trailing, 12)
                    .padding(.bottom, 24)
            }
        }
        .padding(.horizontal, 16)
    }

    private func other(_ person: Profile, _ words: [String: String]) -> some View {
        Button {
            if managing { return settings([.profile(person.id)]) }
            place?.close()
            if person.hasPin_p {
                place?.show { PinSheet(profile: person, shell: shell, seen: seen) { place?.close() } }
            } else { shell.act(.enterProfile(ActionEnterProfile(profile: person.id))) }
        } label: {
            VStack(spacing: 6) {
                ProfileAvatar(pictures: shell.pictures, profile: person, server: seen.server, size: 64, cornerRadius: Corner.card)
                    .overlay(alignment: .bottomTrailing) { if person.kids, !managing { kidsBadge(8, words).padding(3) } }
                    .overlay {
                        if managing {
                            RoundedRectangle(cornerRadius: Corner.card).fill(.black.opacity(0.6)).overlay { Icon("icon_pencil", 24) }
                        }
                    }
                Text(person.name).brand(15, 600).foregroundStyle(.white).lineLimit(1)
                if person.hasPin_p, !managing { Icon("icon_locked", 12, tint: Muted).decoration() }
            }
            .frame(width: 72)
        }
        .buttonStyle(Pressed())
        .says(
            managing ? sayBoth(words["profile.edit"], person.name)
                : person.hasPin_p ? (words["say.profile_locked"] ?? "").fill("name", person.name) : person.name
        )
    }

    /// The mark of a child's profile.
    private func kidsBadge(_ size: CGFloat, _ words: [String: String]) -> some View {
        Text(words["profile.badge.kids"] ?? "")
            .brand(size, 800)
            .foregroundStyle(.white)
            .padding(.horizontal, 4)
            .padding(.vertical, 1)
            .background(Join, in: RoundedRectangle(cornerRadius: Corner.chip / 3))
    }

    private func add(_ words: [String: String]) -> some View {
        Button { settings([.addProfile]) } label: {
            VStack(spacing: 6) {
                Icon("icon_plus", 24)
                    .frame(width: 64, height: 64)
                    .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: Corner.card))
                Text(words["profile.add"] ?? "").brand(15, 600).foregroundStyle(.white).multilineTextAlignment(.center).lineLimit(2)
            }
            .frame(width: 72)
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }

    private func line(_ icon: String, _ word: String?, _ go: @escaping () -> Void) -> some View {
        Button(action: go) {
            HStack(spacing: 14) {
                Icon(icon, 24)
                Text(word ?? "").brand(17, 700).foregroundStyle(.white).lineLimit(1)
                Spacer(minLength: 8)
                Onward()
            }
            .padding(.horizontal, 14)
            .frame(minHeight: 58)
            .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: Corner.card))
        }
        .buttonStyle(Pressed())
        .saysItsWords()
    }
}
