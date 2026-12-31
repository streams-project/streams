import Contract
import Ports
import SurfacesShared
import SwiftUI
#if canImport(UIKit)
import UIKit

/// The film without a sound that plays on the first card.
struct Film: UIViewRepresentable {
    let shell: Shell
    let url: String
    let on: Bool

    final class Kept { var shell: Shell? }
    func makeCoordinator() -> Kept { Kept() }

    func makeUIView(context: Context) -> UIView {
        context.coordinator.shell = shell
        let view = shell.reel.picture(context, url: url, loop: true, ready: {}, ended: {}) as? UIView ?? UIView()
        shell.reel.play(view, on)
        return view
    }

    func updateUIView(_ view: UIView, context: Context) { shell.reel.play(view, on) }

    static func dismantleUIView(_ view: UIView, coordinator: Kept) { coordinator.shell?.reel.release(view) }
}
#endif

/// The door before anyone has signed in: the showreel with the ways in on it, then a card for each
/// title people watch today.
///
/// Kept at `app/Routes.swift` so `platform/tools/check_bound_server.py` checks the live door surface
/// directly. The television moves between the cards with the arrows of its remote; here two buttons
/// do it, so nothing has to be dragged.
struct Door: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    var plays = true
    @State private var at = 0
    @State private var titles: [TitleDetail] = []
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some SwiftUI.View {
        GeometryReader { space in
            let page = Page(space.size.width, space.size.height)
            VStack(spacing: 20) {
                DoorTop(seen: seen, page: page, card: at, titles: !titles.isEmpty, show: show) { shell.go(Address.sign_in) }
                    .padding(.horizontal, page.edge)
                ZStack {
                    if at == 0 { reel(page) } else if at <= titles.count {
                        DoorCard(pictures: shell.pictures, detail: titles[at - 1], words: seen.words, page: page) { shell.go(Address.sign_in) }
                            .id(at)
                            .transition(.opacity)
                    }
                    HStack {
                        if at > 0 { turn("icon_back", "common.back") { show(at - 1) } }
                        Spacer(minLength: 0)
                        if at < titles.count { turn("next", "common.next") { show(at + 1) } }
                    }
                    .padding(.horizontal, 14)
                }
                .padding(.horizontal, page.edge)
                .padding(.bottom, page.edge * 0.75)
            }
            .padding(.top, 20)
        }
        .task {
            titles = await shell.read("/v1/public/trending").flatMap { try? PublicTitles(serializedBytes: $0).titles } ?? []
        }
    }

    private func show(_ card: Int) {
        withAnimation(still ? nil : .easeInOut(duration: 0.3)) { at = min(max(card, 0), titles.count) }
    }

    private func turn(_ icon: String, _ word: String, _ act: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: act) {
            Icon("icon_back", 24, tint: Ink)
                .rotationEffect(.degrees(icon == "icon_back" ? 0 : 180))
                .frame(width: Reach.target, height: Reach.target)
                .glass(Reach.target / 2)
        }
        .buttonStyle(.plain)
        .reachable(says: seen.say(word), corner: Reach.target / 2)
    }

    private func reel(_ page: Page) -> some SwiftUI.View {
        let shape = shapeOf(Round.panel)
        return ZStack(alignment: .bottom) {
            Wash()
            #if canImport(UIKit)
            if plays { Film(shell: shell, url: "\(seen.server)/tv/showreel.mp4", on: at == 0 && !still).decoration() }
            #endif
            LinearGradient(colors: [.clear, .black.opacity(0.6)], startPoint: .center, endPoint: .bottom).decoration()
            DoorWays(seen: seen, page: page, help: { shell.go(Address.help) }, enter: { shell.go(Address.sign_in) })
                .padding(page.of(56))
        }
        .clipShape(shape)
        .overlay(shape.stroke(Rim, lineWidth: 1.5))
        .transition(.opacity)
    }
}

/// The three buttons on the showreel, where the television has them.
struct DoorWays: SwiftUI.View {
    let seen: Seen
    let page: Page
    let help: () -> Void
    let enter: () -> Void

    var body: some SwiftUI.View {
        HStack(spacing: 16) {
            Pill(word: seen.say("door.help"), page: page, act: help)
            Spacer(minLength: 0)
            Pill(word: seen.say("door.sign_in"), page: page, act: enter)
            Pill(word: seen.say("door.join"), first: true, page: page, act: enter)
        }
    }
}

struct DoorTop: SwiftUI.View {
    let seen: Seen
    let page: Page
    let card: Int
    let titles: Bool
    let show: (Int) -> Void
    let enter: () -> Void

    var body: some SwiftUI.View {
        HStack(spacing: 12) {
            BrandLine(name: seen.brand, page: page)
            if titles {
                Spacer().frame(width: 12)
                RoundButton(icon: "icon_home", says: seen.say("nav.home"), state: card == 0 ? seen.say("say.chosen") : "", quiet: card == 0) { show(0) }
                PickLine(word: seen.say("door.trending"), chosen: card > 0, chosenWord: seen.say("say.chosen"), page: page) { show(max(card, 1)) }
                    .fixedSize()
            }
            Spacer(minLength: 0)
            if card > 0 { Pill(word: seen.say("door.sign_in"), page: page, act: enter) }
        }
    }
}

/// A title people watch today: its clean picture, its lettering, a few words and the way in.
struct DoorCard: SwiftUI.View {
    let pictures: Pictures
    let detail: TitleDetail
    let words: [String: String]
    let page: Page
    let enter: () -> Void

    var body: some SwiftUI.View {
        let shape = shapeOf(Round.panel)
        GeometryReader { space in
            ZStack(alignment: .bottomLeading) {
                Raised
                Art(pictures, images: detail.images, box: space.size)
                    .frame(width: space.size.width, height: space.size.height)
                    .decoration()
                SideShade(across: page.narrow).decoration()
                VStack(alignment: .leading, spacing: 14) {
                    TitleWordmark(
                        pictures, logoURL: detail.images.first { $0.role == .logo }?.url, title: detail.name,
                        box: CGSize(width: page.of(520), height: page.of(180)), fontSize: page.of(64), stand: .bottomLeading
                    )
                    .frame(width: page.of(520), height: page.of(180), alignment: .bottomLeading)
                    .accessibilityAddTraits(.isHeader)
                    Facts(detail, words, page: page)
                    Text(detail.overview).brand(page.of(30)).lines(page.of(30), page.of(39)).foregroundStyle(InkSoft)
                        .lineLimit(3).frame(maxWidth: page.of(760), alignment: .leading)
                    Pill(word: words["door.watch"] ?? "", first: true, page: page, act: enter)
                }
                .padding(.leading, page.of(74) + Reach.target * 0.6)
                .padding(.trailing, Reach.target + 24)
                .padding(.bottom, page.of(64))
            }
        }
        .clipShape(shape)
        .overlay(shape.stroke(Rim, lineWidth: 1.5))
    }
}
