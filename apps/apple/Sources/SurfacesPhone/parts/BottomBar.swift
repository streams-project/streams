import Contract
import Ports
import SurfacesShared
import SwiftUI

/// One place on the bar: its icon, its word, whether it is the page in view, and where it goes.
/// The bar shows the profile's face in place of an icon, as the reference shows the viewer's.
struct BarItem: Identifiable {
    let icon: String
    let word: String
    let here: Bool
    var face: Profile? = nil
    var server: String = ""
    let go: () -> Void
    var id: String { icon + word }
}

@MainActor
func makeBarItems(shell: Shell, seen: Seen, here: String, leave: @escaping () -> Void = {}, again: @escaping () -> Void = {}) -> [BarItem] {
    var items: [BarItem] = []
    // The tab already open goes to the top of its page, and home from a page under it.
    func open(_ screens: Set<ScreenName>, _ address: String) -> () -> Void {
        {
            leave()
            let route = seen.route
            let there = route?.target == .home || route?.target == .kidsHome ? .home : (route?.target == .screen ? route?.screen : nil)
            if let there, screens.contains(there) { again() } else { shell.go(address) }
        }
    }

    let homeLabel = seen.nav.first(where: { $0.screen == .home })?.label ?? seen.say("nav.home")
    items.append(BarItem(icon: "icon_home", word: homeLabel, here: here == "home" || here == "kids", go: open([.home, .kids], Address.home)))

    if let clips = seen.nav.first(where: { $0.screen == .clips }) {
        items.append(BarItem(icon: "icon_clips", word: clips.label, here: here == "clips", go: open([.clips], Address.clips)))
    }

    let searchWord = seen.say("nav.search")
    let searchLabel = searchWord.isEmpty ? (seen.nav.first(where: { $0.screen == .search })?.label ?? "") : searchWord
    items.append(BarItem(icon: "icon_search", word: searchLabel, here: here == "search", go: open([.search], Address.search)))

    let person = seen.profiles.first(where: { $0.id == seen.active }) ?? seen.profiles.first
    if let mine = seen.nav.first(where: { $0.screen == .mine }) {
        items.append(BarItem(
            icon: "icon_user",
            word: mine.label,
            here: here == "mine",
            face: person,
            server: seen.server,
            go: open([.mine], Address.mine)
        ))
    }

    return items
}

/// The bar at the foot of every main page, floating as the reference's does: a plate 63 high with
/// 76 x 48 places two points apart, over a shade that ends the page behind it. It sits in the
/// reading direction, so it turns with a right to left language.
struct BottomBar: View {
    let pictures: Pictures
    let items: [BarItem]

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: min(Corner.button, PhoneTokens.barHeight / 2))

        HStack(spacing: PhoneTokens.barItemGap) {
            ForEach(items) { item in
                Button(action: item.go) {
                    VStack(spacing: PhoneTokens.barLabelGap) {
                        if let face = item.face {
                            // The face stands where the other places draw an icon, and the word
                            // beside it already names the place. A line round it says it is chosen.
                            ProfileAvatar(pictures: pictures, profile: face, server: item.server, size: PhoneTokens.barIcon, cornerRadius: PhoneTokens.barAvatarCorner)
                                .overlay(RoundedRectangle(cornerRadius: PhoneTokens.barAvatarCorner).stroke(.white, lineWidth: item.here ? 1.5 : 0))
                        } else {
                            Icon(item.icon, PhoneTokens.barIcon, tint: item.here ? .white : quietInk)
                        }
                        Text(item.word)
                            .brand(capped(PhoneTokens.barLabelSize), item.here ? 600 : 400)
                            .foregroundStyle(item.here ? .white : quietInk)
                            .lineLimit(1)
                            .minimumScaleFactor(0.7)
                    }
                    .padding(.horizontal, 4)
                    .frame(width: PhoneTokens.barItemWidth, height: PhoneTokens.barItemHeight)
                    .background(item.here ? barChosen : .clear, in: RoundedRectangle(cornerRadius: min(Corner.button, PhoneTokens.barItemHeight / 2)))
                    .animation(.easeOut(duration: 0.2), value: item.here)
                }
                .buttonStyle(Pressed())
                // Each place draws its own word under its icon, so the word is gathered rather than
                // given a second copy from a key. The page in view is drawn on a plate of its own,
                // which a person listening cannot see, so the chosen place says it is chosen.
                .saysItsWords(on: item.here)
            }
        }
        .padding(.horizontal, PhoneTokens.barPadX)
        .frame(height: PhoneTokens.barHeight)
        .background(barFill.opacity(0.97), in: shape)
        .overlay(shape.stroke(hairline, lineWidth: 1))
    }
}

/// The bar where it stands: 33 above the foot of a phone with no button (its own safe area), 16 on
/// one with a button, over the page fading into the ground.
struct BarAtFoot: View {
    let pictures: Pictures
    let items: [BarItem]

    var body: some View {
        GeometryReader { page in
            let foot = page.safeAreaInsets.bottom
            BottomBar(pictures: pictures, items: items)
                .frame(maxWidth: .infinity)
                .padding(.bottom, foot > 0 ? max(0, 33 - foot) : 16)
                .background(alignment: .bottom) {
                    LinearGradient(
                        stops: [
                            .init(color: Back.opacity(0), location: 0),
                            .init(color: Back.opacity(0.35), location: 0.35),
                            .init(color: Back.opacity(0.88), location: 0.75),
                            .init(color: Back, location: 1),
                        ],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                        .frame(height: 110 + foot)
                        .offset(y: foot)
                        .allowsHitTesting(false)
                        .decoration()
                }
                .frame(maxHeight: .infinity, alignment: .bottom)
        }
    }
}
