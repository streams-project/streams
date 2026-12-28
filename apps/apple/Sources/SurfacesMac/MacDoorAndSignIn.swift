import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The way in for someone who is not signed in: today's titles behind one headline and one line to
/// start on. Signing in is at the top.
struct MacDoorView: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    /// What is typed here is still there on the page it leads to.
    @Binding var email: String
    /// Opens the sign-in page: true to join, false to sign in.
    let enter: (_ joining: Bool) -> Void

    @FocusState private var focus: MacEntry?
    @State private var hovered: String?

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let compact = geo.size.width < 920

            ZStack(alignment: .top) {
                MacEntranceWall(shell: shell)

                VStack(spacing: 0) {
                    Text(macFallbackWord(seen, "door.watch", "Join to Watch"))
                        .brand(compact ? 56 : 76, 800)
                        .tracking(compact ? -1.6 : -2.6)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .lineLimit(2)
                        .minimumScaleFactor(0.6)
                        .accessibilityAddTraits(.isHeader)

                    Text(macFallbackWord(seen, "door.lead", ""))
                        .brand(18, 500)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .padding(.top, 14)

                    HStack(spacing: 10) {
                        MacEntryField(
                            label: macFallbackWord(seen, "signin.email", "Email address"),
                            text: $email, entry: .email, focus: $focus, kind: .username
                        ) { enter(true) }
                            .frame(maxWidth: 380)

                        Button { enter(true) } label: {
                            HStack(spacing: 12) {
                                Text(macFallbackWord(seen, "door.join", "Get Started")).brand(21, 700)
                                Image(systemName: "chevron.forward")
                                    .font(.system(size: 16, weight: .bold))
                                    .accessibilityHidden(true)
                            }
                            .foregroundStyle(.white)
                            .fixedSize()
                            .padding(.horizontal, 30)
                            .frame(minWidth: 208, minHeight: MacEntrance.fieldHeight)
                            .background(Accent, in: MacRounded(Corner.button))
                            .brightness(hovered == "join" ? 0.06 : 0)
                        }
                        .buttonStyle(.plain)
                        .onHover { hovered = $0 ? "join" : nil }
                        .saysItsWords()
                        .accessibilityIdentifier("door.join")
                    }
                    .padding(.top, 24)
                }
                .padding(.horizontal, macPageMargin(for: geo.size.width))
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) {
                    Button { enter(false) } label: {
                        Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                            .brand(15, 600)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 18)
                            .frame(height: 36)
                            .background(Accent, in: MacRounded(Corner.button))
                            .brightness(hovered == "sign_in" ? 0.06 : 0)
                    }
                    .buttonStyle(.plain)
                    .onHover { hovered = $0 ? "sign_in" : nil }
                    .saysItsWords()
                    .accessibilityIdentifier("door.sign_in")
                }
            }
        }
    }
}

private struct MacEntranceWall: SwiftUI.View {
    let shell: Shell
    /// Pictures that have really arrived, in the order the titles came. A picture that never comes
    /// has no cell, so the wall has no empty frames in it.
    @State private var wall: [SwiftUI.Image] = []
    @Environment(\.displayScale) private var scale

    var body: some SwiftUI.View {
        GeometryReader { geo in
            MacDoorBackdrop(wall: wall, size: geo.size)
        }
        .task { await hangWall() }
    }

    /// Today's titles, which the server offers a visitor when its owner has set a visitor tier. With
    /// none, or with no pictures, the backdrop stands on its own.
    private func hangWall() async {
        guard wall.isEmpty,
              let raw = await shell.read("/v1/public/trending"),
              let titles = try? PublicTitles(serializedBytes: raw).titles else { return }
        let wants = macDoorPictures(titles).map { wanted($0, MacDoorBackdrop.cell, scale) }
        // Started together, then taken in order.
        for want in wants { shell.pictures.warm(want) {} }
        var arrived: [SwiftUI.Image] = []
        for want in wants {
            guard !Task.isCancelled else { return }
            let answer = await shell.pictures.picture(want)
            if let picture = drawn(answer) { arrived.append(picture) }
        }
        // All at once, so the wall never fills in one square at a time.
        guard arrived.count >= MacDoorBackdrop.fewest else { return }
        withAnimation(.easeOut(duration: 0.5)) { wall = arrived }
    }
}

/// The wide pictures of these titles, one from each title before a second from any, each once.
func macDoorPictures(_ titles: [TitleDetail], limit: Int = 24) -> [String] {
    let each = titles.map { title in
        title.images.filter { $0.role == .backdrop || $0.role == .still }.map(\.url)
    }
    var met = Set<String>()
    var found: [String] = []
    for turn in 0..<(each.map(\.count).max() ?? 0) {
        for urls in each where turn < urls.count && !urls[turn].isEmpty && met.insert(urls[turn]).inserted {
            found.append(urls[turn])
        }
    }
    return Array(found.prefix(limit))
}

/// What stands behind the door: a leaning wall of pictures under a shade that keeps the middle dark
/// enough to read on, or, with no pictures, the light every page of signing in has. It never draws a frame with nothing in it.
struct MacDoorBackdrop: SwiftUI.View {
    /// The largest box a picture has on the wall, in points.
    static let cell = CGSize(width: 377, height: 212)
    /// How wide the boxes of a row are, in turn. No two rows next to each other begin alike.
    private static let widths: [CGFloat] = [377, 300, 377, 170, 377, 330, 250]
    /// Fewer than this repeat too plainly to be a wall.
    static let fewest = 5
    private static let gap: CGFloat = 12

    let wall: [SwiftUI.Image]
    let size: CGSize

    var body: some SwiftUI.View {
        ZStack {
            Wash()
            if !wall.isEmpty {
                Back
                pictures
                    .transition(.opacity)
                shade
            }
        }
        .frame(width: size.width, height: size.height)
        .clipped()
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }

    private var pictures: some SwiftUI.View {
        // Leaning uncovers the corners, so the wall is hung well past every edge.
        let rows = Int((size.height * 1.5 / (Self.cell.height + Self.gap)).rounded(.up)) + 2
        let columns = Int((size.width * 1.6 / 300).rounded(.up)) + 1
        return VStack(alignment: .leading, spacing: Self.gap) {
            ForEach(0..<rows, id: \.self) { row in
                HStack(spacing: Self.gap) {
                    ForEach(0..<columns, id: \.self) { column in hung(row, column) }
                }
                .offset(x: row.isMultiple(of: 2) ? 0 : -210)
            }
        }
        .fixedSize()
        .rotationEffect(.degrees(8))
        .rotation3DEffect(.degrees(16), axis: (x: 1, y: 0, z: 0), perspective: 0.5)
        .scaleEffect(1.08)
        .frame(width: size.width, height: size.height)
        // The wall leans one way on a page of either direction, as a picture does.
        .environment(\.layoutDirection, .leftToRight)
    }

    private func hung(_ row: Int, _ column: Int) -> some SwiftUI.View {
        // A step that shares no factor with how many pictures there are, so a row uses all of them
        // before one comes round again.
        let step = [5, 3, 2].first { wall.count % $0 != 0 } ?? 1
        let picture = wall[(column * step + row * 3) % wall.count]
        let width = Self.widths[(column + row * 2) % Self.widths.count]
        return picture
            .resizable()
            .scaledToFill()
            .frame(width: width, height: Self.cell.height)
            .clipShape(RoundedRectangle(cornerRadius: Corner.card, style: .continuous))
    }

    private var shade: some SwiftUI.View {
        ZStack {
            LinearGradient(
                stops: [
                    .init(color: Back.opacity(0.88), location: 0),
                    .init(color: Back.opacity(0.20), location: 0.26),
                    .init(color: Back.opacity(0.20), location: 0.62),
                    .init(color: Back.opacity(0.96), location: 1),
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            EllipticalGradient(
                stops: [
                    .init(color: Back.opacity(0.82), location: 0),
                    .init(color: Back.opacity(0.52), location: 0.70),
                    .init(color: Back.opacity(0.40), location: 1),
                ],
                center: .center,
                startRadiusFraction: 0,
                endRadiusFraction: 0.45
            )
        }
    }
}

/// Answering a device that shows a code: this account may sign it in, or it may not.
struct MacActivateView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var code = ""
    @State private var heard = 0
    @FocusState private var focus: MacEntry?

    private func stands(_ step: AccountStep, _ state: AccountStepState) -> Bool {
        seen.account?.step == step && seen.account?.state == state
    }

    var body: some SwiftUI.View {
        let sending = seen.account?.state == .sending
        let done = stands(.approveDevice, .done) || stands(.denyDevice, .done)
        ZStack(alignment: .top) {
            Wash()
            VStack(alignment: .leading, spacing: 0) {
                Text(macFallbackWord(seen, "settings.pair_tv", "Sign in on TV"))
                    .brand(34, 700)
                    .tracking(-0.85)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)
                if done {
                    Text(macFallbackWord(seen, "common.done", "Done"))
                        .brand(16)
                        .foregroundStyle(Muted)
                        .padding(.top, 8)
                    MacPill(word: macFallbackWord(seen, "common.back", "Back")) { shell.back() }
                        .padding(.top, 26)
                } else {
                    Text(macFallbackWord(seen, "signin.step2", "Confirm this code on your phone or tablet"))
                        .brand(16)
                        .foregroundStyle(Muted)
                        .padding(.top, 8)
                    MacEntryField(
                        label: macFallbackWord(seen, "signin.code", "Verification code"),
                        text: $code, entry: .code, focus: $focus
                    ) { answer(.approveDevice(ActionApproveDevice(userCode: code))) }
                        .padding(.top, 26)
                    if seen.account?.state == .failed, seen.notices > heard, let trouble = seen.macNotice {
                        MacTrouble(words: trouble)
                    }
                    MacPill(word: macFallbackWord(seen, "common.done", "Done"),
                            busy: stands(.approveDevice, .sending), waiting: sending) {
                        answer(.approveDevice(ActionApproveDevice(userCode: code)))
                    }
                    .padding(.top, 20)
                    MacPill(word: macFallbackWord(seen, "common.cancel", "Cancel"), quiet: true,
                            busy: stands(.denyDevice, .sending), waiting: sending) {
                        answer(.denyDevice(ActionDenyDevice(userCode: code)))
                    }
                    .padding(.top, 12)
                }
            }
            .frame(width: MacEntrance.column)
            .padding(.top, 148)
            MacEntranceBar(brand: seen.brand, rtl: seen.rtl,
                           back: (macFallbackWord(seen, "common.back", "Back"), { shell.back() })) { EmptyView() }
        }
        .onAppear {
            heard = seen.notices
            focus = .code
            if code.isEmpty, let carried = seen.route.flatMap({ $0.hasCode ? $0.code : nil }) {
                code = inHalves(carried)
            }
        }
    }

    private func answer(_ action: Action) {
        heard = seen.notices
        shell.act(action)
    }
}
