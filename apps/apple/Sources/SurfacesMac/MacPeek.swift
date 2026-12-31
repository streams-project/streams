import AppKit
import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// The card that comes up over a tile when the pointer rests on it, what a viewer thinks of a title, and
/// the words of a control that has only a mark. The web's (`peek.rs` and the end of `style.css`) and the
/// desktop window's (`surfaces/peek.rs`), number for number: change it there first, then here.
enum MacPeekSize {
    static let rests: Duration = .milliseconds(400)
    static let rateRests: Duration = .milliseconds(300)
    /// The window all of this starts at.
    static let wide: CGFloat = 960
    static let grown: CGFloat = 1.5
    static let under: CGFloat = 166
    static let clear: CGFloat = 8
    static let grows = (into: 0.3, out: 0.25)
    static let fades = (into: 0.05, out: 0.15)

    /// Where the card of a tile stands, and the point of the window it grows about. `foot` is the bottom of
    /// the tile's own picture, and the card's picture ends there too, as far as the window lets it.
    static func place(x: CGFloat, wide: CGFloat, foot: CGFloat, window: CGSize) -> (card: CGRect, about: CGPoint) {
        let across = wide * grown, art = across * 9 / 16, edge = macPageMargin(for: window.width)
        let left = max(edge, min(window.width - edge - across, x + (wide - across) / 2))
        let top = max(clear, min(window.height - clear - art - under, foot - art))
        let from = 1 / grown
        return (
            CGRect(x: left, y: top, width: across, height: art + under),
            CGPoint(x: left + (x - left) / (1 - from), y: top + (foot - top - art * from) / (1 - from))
        )
    }
}

/// Which title's card is up over a page. One for each page: the tiles tell it where the pointer is.
@MainActor @Observable
final class MacPeek {
    /// The page's own space, which every place here is in.
    static let space = "peek"

    struct Shown: Identifiable {
        let id = UUID()
        let tile: Tile
        let ranked: Bool
        let remove: (() -> Void)?
        let card: CGRect
        let about: CGPoint
        let sourceBox: CGSize
        let titled: Bool
        var leaving = false
    }

    private(set) var cards: [Shown] = []
    @ObservationIgnored var window: CGSize = .zero
    /// Where the pointed tile's picture is, kept up to date by the tile.
    @ObservationIgnored var picture: CGRect = .zero
    @ObservationIgnored private var on: String?
    @ObservationIgnored private var seen: CGPoint?
    /// Where the pointer stood when the page last moved under it.
    @ObservationIgnored private var parked: CGPoint?
    @ObservationIgnored private var waits: Task<Void, Never>?
    @ObservationIgnored private var watch: Any?

    private var up: Shown? { cards.first { !$0.leaving } }

    /// The pointer is on a tile's picture. Its card comes once it has rested there. A page that moves
    /// under a pointer that is still brings nothing up.
    func over(_ tile: Tile, at point: CGPoint, ranked: Bool, rtl: Bool, remove: (() -> Void)?,
              sourceBox: CGSize? = nil, titled: Bool = false) {
        // The page is not told of a pointer that one of its tiles is told of.
        moved(point)
        let id = tile.title.rawValue
        guard point != parked, on != id, up == nil, NSEvent.pressedMouseButtons == 0, window.width >= MacPeekSize.wide else { return }
        on = id
        waits?.cancel()
        waits = Task {
            try? await Task.sleep(for: MacPeekSize.rests)
            // The place is this tile's own only while the pointer is on it.
            guard !Task.isCancelled, on == id, let seen, picture.insetBy(dx: -4, dy: -4).contains(seen) else { return }
            // In a Top 10 the tile is the numeral's half as well.
            let x = ranked && !rtl ? picture.minX - picture.width : picture.minX
            let wide = ranked ? picture.width * 2 : picture.width
            let foot = picture.maxY
            // With less than half of it in the window it is the tile the row goes on with.
            guard wide > 0, (0...window.width).contains(x + wide / 2) else { return }
            let place = MacPeekSize.place(x: x, wide: wide, foot: foot, window: window)
            cards.append(Shown(tile: tile, ranked: ranked, remove: remove, card: place.card, about: place.about,
                               sourceBox: sourceBox ?? picture.size, titled: titled))
        }
    }

    func off(_ tile: Tile) {
        guard on == tile.title.rawValue else { return }
        on = nil
        if up == nil { waits?.cancel() }
    }

    /// The pointer went on, over any part of the page, or out of it.
    func moved(_ point: CGPoint?) {
        seen = point
        guard let point else { return leave() }
        if point != parked { parked = nil }
        if let up, !up.card.contains(point) { leave() }
    }

    func leave() {
        waits?.cancel()
        on = nil
        guard let at = cards.firstIndex(where: { !$0.leaving }) else { return }
        cards[at].leaving = true
        let id = cards[at].id
        Task {
            try? await Task.sleep(for: .seconds(MacPeekSize.grows.out))
            cards.removeAll { $0.id == id }
        }
    }

    /// The card goes when the pointer is on anything but it, when a wheel moves the page out from under
    /// it, and on Escape.
    func listen() {
        guard watch == nil else { return }
        watch = NSEvent.addLocalMonitorForEvents(matching: [.scrollWheel, .keyDown, .mouseMoved]) { [weak self] event in
            if event.type == .mouseMoved, let page = event.window?.contentView {
                let at = page.convert(event.locationInWindow, from: nil)
                let point = CGPoint(x: at.x, y: page.isFlipped ? at.y : page.bounds.height - at.y)
                MainActor.assumeIsolated { if self?.up != nil { self?.moved(point) } }
                return event
            }
            let (wheel, key) = (event.type == .scrollWheel, event.keyCode(53))
            let took = MainActor.assumeIsolated {
                guard let self, wheel || key && self.up != nil else { return false }
                if wheel { self.parked = self.seen }
                self.leave()
                return key
            }
            return took ? nil : event
        }
    }

    func stop() {
        leave()
        if let watch { NSEvent.removeMonitor(watch) }
        watch = nil
    }
}

extension EnvironmentValues {
    @Entry var macPeek: MacPeek?
}

/// A tile whose card comes up. Put on the picture, before anything beside or under it.
struct MacPeeks: ViewModifier {
    let tile: Tile
    var ranked = false
    let box: CGSize
    var remove: (() -> Void)?
    var titled = false
    @Environment(\.macPeek) private var peek
    @Environment(\.layoutDirection) private var direction
    @State private var on = false

    func body(content: Content) -> some SwiftUI.View {
        content
            .background(alignment: .top) {
                if on, let peek {
                    GeometryReader { geo in
                        let box = geo.frame(in: .named(MacPeek.space))
                        Color.clear.onChange(of: box, initial: true) { _, now in peek.picture = now }
                    }
                    .frame(height: box.height)
                }
            }
            .onContinuousHover(coordinateSpace: .named(MacPeek.space)) { phase in
                switch phase {
                case .active(let point):
                    on = true
                    peek?.over(tile, at: point, ranked: ranked, rtl: direction == .rightToLeft,
                               remove: remove, sourceBox: box, titled: titled)
                case .ended:
                    on = false
                    peek?.off(tile)
                }
            }
    }
}

/// The page with its cards over it, and over its bar.
struct MacPeekLayer: ViewModifier {
    let shell: Shell
    let seen: Seen
    let window: CGSize
    @State private var peek = MacPeek()

    func body(content: Content) -> some SwiftUI.View {
        ZStack(alignment: .topLeading) {
            content.environment(\.macPeek, peek)
            // Places are counted from the left in both directions of writing.
            ZStack(alignment: .topLeading) {
                Color.clear.allowsHitTesting(false)
                ForEach(peek.cards) { shown in
                    MacPeekCard(shell: shell, seen: seen, shown: shown, page: window.width) { peek.leave() }
                        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
                        .frame(width: shown.card.width, height: shown.card.height)
                        .modifier(MacPeekMotion(shown: shown))
                        .offset(x: shown.card.minX, y: shown.card.minY)
                        .allowsHitTesting(!shown.leaving)
                }
            }
            .environment(\.layoutDirection, .leftToRight)
        }
        .coordinateSpace(.named(MacPeek.space))
        .onContinuousHover(coordinateSpace: .named(MacPeek.space)) { phase in
            if case .active(let point) = phase { peek.moved(point) } else { peek.moved(nil) }
        }
        .onChange(of: window, initial: true) { _, now in
            peek.window = now
            peek.leave()
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in peek.leave() }
        .onAppear { peek.listen() }
        .onDisappear { peek.stop() }
    }
}

extension NSEvent {
    /// True for a press of this key. Any other event has no key to ask for.
    fileprivate func keyCode(_ code: UInt16) -> Bool { type == .keyDown && keyCode == code }
}

/// How a card comes and goes: out of its own tile and back into it.
private struct MacPeekMotion: ViewModifier {
    let shown: MacPeek.Shown
    @State private var here = false
    @Environment(\.accessibilityReduceMotion) private var still

    func body(content: Content) -> some SwiftUI.View {
        let up = here && !shown.leaving
        let (grow, fade) = shown.leaving ? (MacPeekSize.grows.out, MacPeekSize.fades.out) : (MacPeekSize.grows.into, MacPeekSize.fades.into)
        let about = UnitPoint(x: (shown.about.x - shown.card.minX) / shown.card.width, y: (shown.about.y - shown.card.minY) / shown.card.height)
        content
            .animation(.linear(duration: fade)) { $0.opacity(up ? 1 : 0) }
            .animation(.timingCurve(0.21, 0, 0.07, 1, duration: grow)) { $0.scaleEffect(up || still ? 1 : 1 / MacPeekSize.grown, anchor: about) }
            .onAppear { here = true }
    }
}

private struct MacPeekCard: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let shown: MacPeek.Shown
    let page: CGFloat
    let leave: () -> Void

    @State private var detail: TitleDetail?
    @State private var inList = false
    @State private var reminded = false
    @State private var rating: Rating?
    @State private var hovered: String?

    private var tile: Tile { shown.tile }

    var body: some SwiftUI.View {
        let box = CGSize(width: shown.card.width, height: shown.card.height - MacPeekSize.under)
        VStack(alignment: .leading, spacing: 0) {
            Button(action: open) { picture(box) }.buttonStyle(.plain).says(tile.name)
            controls
                .padding(.horizontal, 16)
                .padding(.top, 20)
                .zIndex(1)
            Button(action: open) { words }.buttonStyle(.plain).accessibilityHidden(true)
        }
        .frame(width: box.width, height: shown.card.height, alignment: .top)
        .background {
            MacRounded(Corner.panel).fill(Plate).shadow(color: .black.opacity(0.5), radius: 12, y: 8)
        }
        .contentShape(Rectangle())
        .focusable(false)
        .accessibilityElement(children: .contain)
        .task {
            guard let raw = await shell.read("/v1/titles/\(macTitlePath(tile.title))"),
                  let read = try? TitleDetail(serializedBytes: raw), read.title == tile.title else { return }
            inList = read.inList
            reminded = read.reminderSet
            rating = read.hasRating ? read.rating : nil
            detail = read
        }
    }

    private func open() { shell.go(macTitleAddress(tile.title)) }

    private func picture(_ box: CGSize) -> some SwiftUI.View {
        Group {
            if shown.titled || tile.hasCard {
                MacWideCard(pictures: shell.pictures, tile: tile, box: box, page: page, fallbackBox: shown.sourceBox)
            } else {
                cleanPicture(box)
            }
        }
        .frame(width: box.width, height: box.height)
        .overlay(alignment: tile.hasCard && tile.card.top + tile.card.high / 2 < 500 ? .bottomLeading : .topLeading) {
            if shown.ranked { rankBadge }
        }
        .clipShape(UnevenRoundedRectangle(topLeadingRadius: Corner.panel, topTrailingRadius: Corner.panel, style: .circular))
        .contentShape(Rectangle())
    }

    private func cleanPicture(_ box: CGSize) -> some SwiftUI.View {
        ZStack(alignment: .bottomLeading) {
            Raised
            if wide(tile.images) != nil {
                Art(shell.pictures, images: tile.images, box: box, fit: macPosterOnly(tile) != nil,
                    fallbackBox: shown.sourceBox, fallbackKind: shown.ranked ? .tall : .wide)
                    .frame(width: box.width, height: box.height)
            }
            LinearGradient(stops: macEased(Plate, from: 0.80, to: 0.5), startPoint: .bottom, endPoint: .top)
            TitleWordmark(shell.pictures, logoURL: nil, title: tile.name, box: CGSize(width: box.width / 2, height: 56), fontSize: 18, line: 22, weight: 700, lines: 1, stand: .bottomLeading)
                .padding(.horizontal, 16)
                .padding(.bottom, 14)
        }
        .frame(width: box.width, height: box.height)
    }

    private var rankBadge: some SwiftUI.View {
        Text(macFallbackWord(seen, "badge.top_10", "TOP 10"))
            .line(11, 800, high: 12)
            .foregroundStyle(.white)
            .multilineTextAlignment(.center)
            .frame(width: 32, height: 34)
            .background(Join, in: MacRounded(Corner.field / 2))
            .padding(12)
    }

    private var coming: Bool { detail?.hasAvailableFrom == true }

    private var controls: some SwiftUI.View {
        let underWay = tile.hasPercent && tile.percent > 0 || detail.map { $0.hasResume && $0.resume.positionS > 0 } == true
        let (icon, word) = switch (coming, reminded, underWay) {
        case (true, true, _): ("icon_check", "remind.set")
        case (true, false, _): ("icon_bell", "remind.me")
        case (false, _, true): ("icon_play", "title.resume")
        case (false, _, false): ("icon_play", "common.play")
        }
        return HStack(spacing: 8) {
            Button {
                if coming {
                    reminded.toggle()
                    shell.act(.command(ActionCommand(command: .remind(CommandRemind(on: reminded, title: tile.title)))))
                } else {
                    Task { await play() }
                }
            } label: {
                Icon(icon, 24, tint: Back)
                    .frame(width: 72, height: 40)
                    .background(Color(white: hovered == "play" ? 0.84 : 1), in: MacRounded(Corner.button))
                    .contentShape(MacRounded(Corner.button))
            }
            .buttonStyle(.plain)
            .onHover { hovered = $0 ? "play" : nil }
            .says(macFallbackWord(seen, word, "Play"))
            MacMark(icon: inList ? "icon_check" : "icon_plus", says: macFallbackWord(seen, inList ? "list.added" : "list.add", "My List"), size: 40) {
                inList.toggle()
                shell.act(.command(ActionCommand(command: .list(CommandList(inList: inList, title: tile.title)))))
            }
            .disabled(detail == nil)
            MacThumb(shell: shell, seen: seen, title: tile.title, rating: $rating, size: 40)
                .disabled(detail == nil)
            if let remove = shown.remove {
                MacMark(says: macFallbackWord(seen, "row.continue.remove", "Remove from Row"), size: 40, action: { leave(); remove() }) {
                    MacCross().fill(.white).frame(width: 22, height: 22)
                }
            }
            Spacer(minLength: 0)
            MacMark(says: macFallbackWord(seen, "common.more_info", "More Info"), size: 40, action: open) {
                MacChevronDown().fill(.white).frame(width: 22, height: 22)
            }
        }
    }

    /// A series says where it plays from only once its page is read, so a press waits for that.
    private func play() async {
        guard macIsSeries(tile.title) else { return shell.go(macWatchAddress(tile.title)) }
        var read = detail
        if read == nil, let raw = await shell.read("/v1/titles/\(macTitlePath(tile.title))") {
            read = try? TitleDetail(serializedBytes: raw)
        }
        if let read, read.hasResume, read.resume.hasEpisode {
            return shell.go("\(macWatchAddress(tile.title))/\(read.resume.episode.season)/\(read.resume.episode.episode)")
        }
        let number = read?.seasons.first.map { Int($0.number) } ?? 1
        let raw = await shell.read("/v1/titles/\(macTitlePath(tile.title))/seasons/\(number)")
        let first = raw.flatMap { try? Season(serializedBytes: $0) }?.episodes.first.map { Int($0.number) } ?? 1
        shell.go("\(macWatchAddress(tile.title))/\(number)/\(first)")
    }

    private var words: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 8) {
                fact(macFallbackWord(seen, macIsSeries(tile.title) ? "title.kind.series" : "title.kind.film", ""))
                if let detail {
                    if detail.hasAge, !detail.age.label.isEmpty { AgeTicket(detail.age, size: 12).fixedSize() }
                    if !detail.seasons.isEmpty {
                        fact(seen.words.counted("title.season", detail.seasons.count))
                    } else if detail.hasRuntimeMin {
                        fact(macLength(seen, Int(detail.runtimeMin)))
                    }
                }
            }
            .frame(height: 24)
            Group {
                if tile.hasPercent, tile.percent > 0 {
                    GeometryReader { geo in
                        Color.white.opacity(0.24)
                            .overlay(alignment: .leading) { Capsule().fill(Accent).frame(width: geo.size.width * min(1, CGFloat(tile.percent) / 100)) }
                            .clipShape(Capsule())
                    }
                    .frame(height: 3)
                } else {
                    kinds
                }
            }
            .frame(height: 24)
        }
        .padding(.horizontal, 16)
        .padding(.top, 20)
        .frame(width: shown.card.width, height: 106, alignment: .topLeading)
        .clipped()
        .contentShape(Rectangle())
    }

    private var kinds: some SwiftUI.View {
        let read = detail?.genres ?? []
        return HStack(spacing: 8) {
            ForEach(Array((read.isEmpty ? tile.tags : read).prefix(3).enumerated()), id: \.offset) { at, kind in
                if at > 0 { exactly("•", 14).foregroundStyle(.white.opacity(0.4)) }
                exactly(kind, 14).foregroundStyle(.white)
            }
        }
    }

    private func fact(_ words: String) -> some SwiftUI.View { exactly(words, 16).foregroundStyle(Muted) }

    /// At its own width to the fraction, as a browser sets a line of them.
    private func exactly(_ words: String, _ size: CGFloat) -> some SwiftUI.View {
        Text(words).brand(size, 400).fixedSize().frame(width: BrandFont.wide(words, size, 400), alignment: .leading)
    }
}

/// One round control with a mark, whose words come up over it.
struct MacMark<Mark: SwiftUI.View>: SwiftUI.View {
    let says: String
    let size: CGFloat
    var chosen = false
    /// In the three thumbs a disc has no ground of its own.
    var bare = false
    var tipped = true
    let action: () -> Void
    @ViewBuilder let mark: () -> Mark
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: action) {
            mark()
                .frame(width: size, height: size)
                .background(ground, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .focusable(false)
        .onHover { hovered = $0 }
        .overlay(alignment: .top) {
            if tipped { MacTip(says: says, shown: hovered) }
        }
        .zIndex(hovered ? 1 : 0)
        .says(says)
    }

    private var ground: Color {
        if chosen { return Color(white: hovered ? 0.84 : 1) }
        if bare { return .white.opacity(hovered ? 0.1 : 0) }
        return MacOverPicture.opacity(hovered ? 0.6 : 0.4)
    }
}

extension MacMark where Mark == Icon {
    init(icon: String, says: String, size: CGFloat, chosen: Bool = false, bare: Bool = false, tipped: Bool = true, action: @escaping () -> Void) {
        self.init(says: says, size: size, chosen: chosen, bare: bare, tipped: tipped, action: action) {
            Icon(icon, 22, tint: chosen ? Back : .white)
        }
    }
}

/// The words of a control, 8 over it.
struct MacTip: SwiftUI.View {
    let says: String
    let shown: Bool

    var body: some SwiftUI.View {
        let ground = ZStack { Color.white; Back.opacity(0.12) }
        Text(says)
            .brand(14, 500)
            .foregroundStyle(Back)
            .fixedSize()
            .padding(.horizontal, 12)
            .frame(height: 32)
            .background { ground.clipShape(MacRounded(Corner.field / 2)) }
            .overlay(alignment: .bottom) {
                ground.frame(width: 12, height: 6).clipShape(MacPoint()).offset(y: 6)
            }
            .fixedSize()
            .frame(width: 0, height: 0, alignment: .bottom)
            .offset(y: -8)
            .opacity(shown ? 1 : 0)
            .animation(.timingCurve(0.25, 0.1, 0.25, 1, duration: 0.2), value: shown)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// What a viewer thinks of a title: one disc that wears what was said, and the three over it when the
/// pointer rests there or presses it.
struct MacThumb: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let title: TitleKey
    @Binding var rating: Rating?
    let size: CGFloat

    @State private var open = false
    /// Which of the two the pointer is on. The way between them counts as the three.
    @State private var within = (disc: false, three: false)
    @State private var waits: Task<Void, Never>?
    @State private var watch: Any?
    @Environment(\.isEnabled) private var enabled

    var body: some SwiftUI.View {
        let (icon, says) = look(rating ?? .up)
        MacMark(icon: icon, says: says, size: size, chosen: rating != nil, tipped: false) { show(true) }
            .accessibilityIdentifier("title.rating")
            .onHover { on in
                within.disc = on
                settle()
            }
            .overlay(alignment: .top) {
                HStack(spacing: 0) {
                    ForEach([Rating.down, .up, .love], id: \.self) { target in
                        let (icon, says) = look(target)
                        MacMark(icon: icon, says: says, size: 40, chosen: rating == target, bare: true) {
                            let next: Rating? = rating == target ? nil : target
                            rating = next
                            shell.act(.command(ActionCommand(command: .rate(CommandRate(rating: next, title: title)))))
                        }
                        .accessibilityIdentifier("title.\(icon)")
                    }
                }
                .frame(width: 130, height: 48)
                .background {
                    ZStack { Plate; Color.white.opacity(0.12) }
                        .clipShape(MacRounded(Corner.button))
                        .shadow(color: .black.opacity(0.5), radius: 12, y: 8)
                }
                .padding(.bottom, 8)
                .contentShape(Rectangle())
                .onHover { on in
                    within.three = on
                    settle()
                }
                .frame(width: 0, height: 0, alignment: .bottom)
                .opacity(open ? 1 : 0)
                .animation(open ? .easeOut(duration: 0.1) : .easeIn(duration: 0.09), value: open)
                .allowsHitTesting(open)
                .accessibilityHidden(!open)
            }
            .zIndex(open ? 2 : 0)
            .onDisappear { show(false) }
    }

    private func look(_ rating: Rating) -> (icon: String, says: String) {
        switch rating {
        case .down: ("icon_thumb_down", macFallbackWord(seen, "player.down", "Not for me"))
        case .love: ("icon_love", macFallbackWord(seen, "player.love", "Love this!"))
        default: ("icon_thumb_up", macFallbackWord(seen, "player.up", "I like this"))
        }
    }

    /// Up once the pointer has rested on the disc, and down once it is on neither.
    private func settle() {
        waits?.cancel()
        let on = within.disc || within.three
        guard on != open, enabled else { return }
        waits = Task {
            // From one to the other it is on neither for a moment.
            try? await Task.sleep(for: on ? MacPeekSize.rateRests : .milliseconds(20))
            if !Task.isCancelled { show(on) }
        }
    }

    private func show(_ on: Bool) {
        waits?.cancel()
        open = on
        if let watch { NSEvent.removeMonitor(watch) }
        watch = nil
        guard on else { return }
        // Escape shuts this before the card or the page it is on.
        watch = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard event.keyCode(53) else { return event }
            MainActor.assumeIsolated { show(false) }
            return nil
        }
    }
}

/// The point under a control's words.
private struct MacPoint: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.addLines([CGPoint(x: rect.minX, y: rect.minY), CGPoint(x: rect.maxX, y: rect.minY), CGPoint(x: rect.midX, y: rect.maxY)])
        path.closeSubpath()
        return path
    }
}

/// The web's `DOWN` (`icons.rs`), on its own 24 squares.
struct MacChevronDown: Shape {
    func path(in rect: CGRect) -> Path {
        let points: [(CGFloat, CGFloat)] = [(12, 16), (5, 9), (6.4, 7.6), (12, 13.2), (17.6, 7.6), (19, 9)]
        var path = Path()
        path.addLines(points.map { CGPoint(x: rect.minX + $0.0 / 24 * rect.width, y: rect.minY + $0.1 / 24 * rect.height) })
        path.closeSubpath()
        return path
    }
}
