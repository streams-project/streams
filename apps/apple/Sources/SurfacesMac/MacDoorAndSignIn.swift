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
    @State private var hovered = false

    var body: some SwiftUI.View {
        GeometryReader { geo in
            let margin = macPageMargin(for: geo.size.width)

            ZStack(alignment: .top) {
                MacEntranceWall(shell: shell)

                VStack(spacing: 0) {
                    start
                        .padding(.horizontal, margin)
                        .padding(.vertical, 24)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    MacDoorFoot(shell: shell, seen: seen, margin: margin)
                }
                .padding(.top, macChromeHeight)

                MacEntranceBar(brand: seen.brand, rtl: seen.rtl, back: nil) {
                    Button { enter(false) } label: {
                        Text(macFallbackWord(seen, "door.sign_in", "Sign In"))
                            .brand(15, 600)
                            .foregroundStyle(.white)
                            .padding(.horizontal, 19)
                            .frame(height: 36)
                            .background(Accent, in: MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                    .accessibilityIdentifier("door.sign_in")
                }
            }
        }
    }

    private var start: some SwiftUI.View {
        VStack(spacing: 0) {
            Text(macFallbackWord(seen, "door.watch", "Join to Watch"))
                .tracking(76 * MacEntrance.doorClose)
                .line(76, 800, high: 76 * 1.12)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)

            Text(macFallbackWord(seen, "door.lead", ""))
                .line(18, 500, high: 26)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 14)

            HStack(spacing: 10) {
                MacEntryField(
                    label: macFallbackWord(seen, "signin.email", "Email address"),
                    text: $email, entry: .email, focus: $focus, kind: .username
                ) { enter(true) }

                Button { enter(true) } label: {
                    HStack(spacing: 10) {
                        Text(macFallbackWord(seen, "door.join", "Get Started")).brand(21, 700)
                        MacDrawn(drawing: .onward, size: 28)
                    }
                    .foregroundStyle(.white)
                    .fixedSize()
                    .padding(.leading, 28)
                    .padding(.trailing, 20)
                    .frame(minWidth: 208, minHeight: MacEntrance.fieldHeight)
                    .background { MacBlue(hovered: hovered) }
                }
                .buttonStyle(.plain)
                .onHover { hovered = $0 }
                .saysItsWords()
                .accessibilityIdentifier("door.join")
            }
            .frame(maxWidth: 598)
            .padding(.top, 24)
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
    /// How many rows the wall has and how many pictures are in one, which is past every edge of the
    /// largest window once it leans. Every other row starts further back.
    private static let rows = 9
    private static let across = 10
    private static let back: CGFloat = 210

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
        // Centred by its widest row, which is the first.
        VStack(alignment: .leading, spacing: Self.gap) {
            ForEach(0..<Self.rows, id: \.self) { row in
                HStack(spacing: Self.gap) {
                    ForEach(0..<Self.across, id: \.self) { column in hung(row, column) }
                }
                .offset(x: row.isMultiple(of: 2) ? 0 : -Self.back)
            }
        }
        .fixedSize()
        .rotationEffect(.degrees(8))
        .scaleEffect(size.width < 2400 ? 1.08 : 2)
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

    /// Dark enough all over, darker behind the words, and darkest where the bar and the foot are.
    private var shade: some SwiftUI.View {
        ZStack {
            Back.opacity(0.52)
            LinearGradient(
                stops: [.init(color: Back.opacity(0), location: 0.62), .init(color: Back.opacity(0.95), location: 1)],
                startPoint: .top, endPoint: .bottom
            )
            LinearGradient(
                stops: [.init(color: Back.opacity(0.85), location: 0), .init(color: Back.opacity(0), location: 0.26)],
                startPoint: .top, endPoint: .bottom
            )
            EllipticalGradient(
                colors: [Back.opacity(0.70), Back.opacity(0)],
                center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5
            )
            .frame(height: size.height * 0.9)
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
        GeometryReader { geo in
            ZStack(alignment: .top) {
                Wash()
                VStack(spacing: 0) {
                    asking(sending: sending, done: done)
                        .frame(width: MacEntrance.column)
                        .padding(.top, MacEntrance.top(geo.size.height))
                    Spacer(minLength: 0)
                    MacDoorFoot(shell: shell, seen: seen, margin: macPageMargin(for: geo.size.width))
                }
                MacEntranceBar(brand: seen.brand, rtl: seen.rtl,
                               back: (macFallbackWord(seen, "common.back", "Back"), { shell.back() })) { EmptyView() }
            }
        }
        .onAppear {
            heard = seen.notices
            focus = .code
            if code.isEmpty, let carried = seen.route.flatMap({ $0.hasCode ? $0.code : nil }) {
                code = inHalves(carried)
            }
        }
    }

    private func asking(sending: Bool, done: Bool) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) {
            MacEntranceHeading(words: macFallbackWord(seen, "settings.pair_tv", "Sign in on TV"))
            if done {
                Text(macFallbackWord(seen, "common.done", "Done"))
                    .line(16, high: 24)
                    .foregroundStyle(Muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
                MacPill(word: macFallbackWord(seen, "nav.home", "Home")) { shell.go(Address.home) }
                    .padding(.top, 20)
            } else {
                Text(macFallbackWord(seen, "signin.step2", "Confirm this code on your phone or tablet"))
                    .line(16, high: 24)
                    .foregroundStyle(Muted)
                    .fixedSize(horizontal: false, vertical: true)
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
    }

    private func answer(_ action: Action) {
        heard = seen.notices
        shell.act(action)
    }
}
