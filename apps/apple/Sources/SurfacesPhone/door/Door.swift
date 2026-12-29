import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The first page for someone who has not signed in: today's titles, one after another behind the
/// words, and the two ways in. No reference was captured for it; it follows the profile chooser of
/// the same app, which stands on the same kind of picture.
struct Door: View {
    let shell: Shell
    let seen: Seen

    @Environment(Place.self) private var place: Place?
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var titles: [TitleDetail] = []
    @State private var at = 0
    @State private var near = false

    var body: some View {
        let words = seen.words
        GeometryReader { page in
            let wide = page.size.width
            let high = page.size.height + page.safeAreaInsets.top + page.safeAreaInsets.bottom
            ZStack(alignment: .bottom) {
                Back
                if titles.indices.contains(at) {
                    picture(titles[at], CGSize(width: wide, height: high))
                        .id(at)
                        .transition(.opacity)
                }
                LinearGradient(
                    stops: [
                        .init(color: Back.opacity(0.7), location: 0), .init(color: Back.opacity(0), location: 0.2),
                        .init(color: Back.opacity(0), location: 0.38), .init(color: Back.opacity(0.94), location: 0.7), .init(color: Back, location: 1),
                    ],
                    startPoint: .top, endPoint: .bottom
                )
                .allowsHitTesting(false)
            }
            .frame(width: wide, height: high)
            .ignoresSafeArea()

            VStack(spacing: 0) {
                HStack {
                    Mark(38)
                    Spacer()
                    Button { shell.go(Address.help) } label: {
                        Text(words["door.help"] ?? "").brand(15, 700).foregroundStyle(.white).padding(.horizontal, 8).frame(minHeight: 44)
                    }
                    .buttonStyle(Pressed())
                    .saysItsWords()
                }
                .padding(.horizontal, 16)
                .padding(.top, 6)

                ViewThatFits(in: .vertical) {
                    lower(words)
                    ScrollView(.vertical, showsIndicators: false) { lower(words) }
                }
                .frame(maxHeight: .infinity, alignment: .bottom)
            }
            .frame(width: wide, height: page.size.height)
        }
        .background(Back.ignoresSafeArea())
        .task { await read() }
        .task(id: titles.count) { await turn() }
    }

    private func lower(_ words: [String: String]) -> some View {
        VStack(spacing: 0) {
            if titles.isEmpty { Mark(96).padding(.bottom, 48) }
            if titles.indices.contains(at) {
                let title = titles[at]
                VStack(spacing: 10) {
                    Text(words["door.trending"] ?? "").brand(14, 700).foregroundStyle(quietInk)
                    TitleWordmark(
                        shell.pictures, logoURL: logo(title.images), title: title.name,
                        box: CGSize(width: 240, height: 84), fontSize: 30, stand: .bottom
                    )
                }
                .accessibilityElement(children: .combine)
                .id(at)
                .transition(.opacity)
                HStack(spacing: 6) {
                    ForEach(titles.indices, id: \.self) { dot in
                        Circle().fill(dot == at ? Color.white : Color.white.opacity(0.35)).frame(width: 6, height: 6)
                    }
                }
                .padding(.top, 18)
                .padding(.bottom, 26)
                .decoration()
            }
            Text(words["door.lead"] ?? "")
                .brand(17, 500)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .padding(.bottom, 20)
            VStack(spacing: 10) {
                Button { enter(joining: true) } label: {
                    Text(words["door.join"] ?? "")
                        .brand(17, 700)
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .background(Join, in: RoundedRectangle(cornerRadius: min(Corner.button, 26)))
                }
                .buttonStyle(Pressed())
                .saysItsWords()
                Button { enter(joining: false) } label: {
                    Text(words["door.sign_in"] ?? "")
                        .brand(17, 700)
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .background(Color.white.opacity(0.16), in: RoundedRectangle(cornerRadius: min(Corner.button, 26)))
                }
                .buttonStyle(Pressed())
                .saysItsWords()
            }
        }
        .frame(maxWidth: 420)
        .padding(.horizontal, 20)
        .padding(.bottom, 16)
        .frame(maxWidth: .infinity)
    }

    private func picture(_ title: TitleDetail, _ box: CGSize) -> some View {
        let bare = title.images.first { $0.role == .art }?.url
        let url = box.width > box.height ? wide(title.images) : bare ?? tall(title.images) ?? wide(title.images)
        return Group {
            if let url {
                Art(shell.pictures, url, box: box)
                    .frame(width: box.width, height: box.height)
                    .scaleEffect(near ? 1.06 : 1)
                    .clipped()
            }
        }
        .decoration()
    }

    private func enter(joining: Bool) {
        place?.joining = joining
        shell.go(Address.sign_in)
    }

    /// Today's titles, which a server offers a visitor only when its owner has said it may. With
    /// none the page stands on its mark.
    private func read() async {
        guard titles.isEmpty, let list = await shell.read("/v1/public/trending", as: PublicTitles.self) else { return }
        let drawn = list.titles.filter { wide($0.images) != nil || tall($0.images) != nil }.prefix(6)
        withAnimation(.easeOut(duration: 0.4)) { titles = Array(drawn) }
    }

    /// Turns to the next title, slowly, with the picture drawing nearer: the chooser's own pace.
    private func turn() async {
        guard titles.count > 1 else { return }
        while !Task.isCancelled {
            near = false
            if !still { withAnimation(.linear(duration: 4.4)) { near = true } }
            try? await Task.sleep(for: .seconds(4.4))
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: still ? 0 : 0.5)) { at = (at + 1) % titles.count }
        }
    }
}
