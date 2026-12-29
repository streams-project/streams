import AppKit
import SurfacesShared
import SwiftUI

/// What the account pages, Help and one profile's own page are made of: a line round a few rows.
///
/// Every number is the web's (`apps/web/style.css`, `.settings-frame` and what follows it). The
/// desktop window draws the same (`apps/desktop/src/surfaces/settings.rs`). Change the style sheet
/// first, then those two.
enum MacAccount {
    /// Where the page starts under the bar, and what is under its last line.
    static let top: CGFloat = 104
    static let foot: CGFloat = 64
    /// The menu's share of the block, and what stands between it and the page.
    static let menu: CGFloat = 0.275
    static let between: CGFloat = 32
    static let side: CGFloat = 24
    static let gap: CGFloat = 16
    /// Words that explain, and a heading over a second card.
    static let soft: CGFloat = 0.7
    static let heading: CGFloat = 0.8

    /// How wide the menu and the page are together: 77.5 % of the window, never under a thousand and
    /// never past 1350, and always inside the page's own margins.
    static func block(_ wide: CGFloat) -> CGFloat {
        min(wide - 2 * macPageMargin(for: wide), max(wide * 0.775, 1000), 1350)
    }

    /// The quiet grey of a line and of a small button.
    static let line = MacOverPicture.opacity(0.4)
}

/// A drawing: one of the shared pictures by name, or one only these pages have.
enum MacDrawing: Equatable {
    case shared(String)
    /// The outline itself, on 24 squares, as `apps/web/src/surfaces/icons.rs` has it.
    case path(String)

    static let mail = path("M20 4H4a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h16a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2Zm0 14H4V8l8 5 8-5v10Zm-8-7L4 6h16l-8 5Z")
    static let screen = path("M21 3H3a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h5v2h8v-2h5a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2Zm0 14H3V5h18v12Z")
    static let devices = path("M4 6h18V4H4a2 2 0 0 0-2 2v11H0v3h14v-3H4V6Zm19 2h-6c-.55 0-1 .45-1 1v10c0 .55.45 1 1 1h6c.55 0 1-.45 1-1V9c0-.55-.45-1-1-1Zm-1 9h-4v-7h4v7Z")
    static let globe = path("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm6.93 6h-2.95a15.7 15.7 0 0 0-1.38-3.56A8.03 8.03 0 0 1 18.92 8ZM12 4.04c.83 1.2 1.48 2.53 1.91 3.96h-3.82c.43-1.43 1.08-2.76 1.91-3.96ZM4.26 14a8.2 8.2 0 0 1 0-4h3.38a16.5 16.5 0 0 0 0 4H4.26Zm.82 2h2.95c.32 1.25.78 2.45 1.38 3.56A8 8 0 0 1 5.08 16Zm2.95-8H5.08a8 8 0 0 1 4.33-3.56A15.7 15.7 0 0 0 8.03 8ZM12 19.96A14 14 0 0 1 10.09 16h3.82A14 14 0 0 1 12 19.96ZM14.34 14H9.66a14.7 14.7 0 0 1 0-4h4.68a14.6 14.6 0 0 1 0 4Zm.25 5.56c.6-1.11 1.06-2.31 1.38-3.56h2.95a8.03 8.03 0 0 1-4.33 3.56ZM16.36 14a16.5 16.5 0 0 0 0-4h3.38a8.2 8.2 0 0 1 0 4h-3.38Z")
    static let next = path("M6 18l8.5-6L6 6v12Zm2-8.14L11.03 12 8 14.14V9.86ZM16 6h2v12h-2V6Z")
    static let preview = path("M10 16.5l6-4.5-6-4.5v9ZM12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16Z")
    static let star = path("M22 9.24l-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24ZM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4Z")
    static let history = path("M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6a7 7 0 1 1 2.05 4.95l-1.42 1.42A9 9 0 1 0 13 3Zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12Z")
    static let transfer = path("M6.99 11 3 15l3.99 4v-3H14v-2H6.99v-3ZM21 9l-3.99-4v3H10v2h7.01v3L21 9Z")
    static let subtitles = path("M7.875 9.375a1.125 1.125 0 0 1 1.125 -1.125h6a1.125 1.125 0 0 1 0 2.25H9a1.125 1.125 0 0 1 -1.125 -1.125m1.125 4.875h6a1.125 1.125 0 0 0 0 -2.25H9a1.125 1.125 0 0 0 0 2.25m13.125 -9v12a1.875 1.875 0 0 1 -1.875 1.875h-5.448l-1.174 2.055a1.875 1.875 0 0 1 -3.257 0L9.198 19.125H3.75a1.875 1.875 0 0 1 -1.875 -1.875V5.25a1.875 1.875 0 0 1 1.875 -1.875h16.5a1.875 1.875 0 0 1 1.875 1.875m-2.25 0.375H4.125v11.25h5.725a1.125 1.125 0 0 1 0.977 0.567L12 19.494l1.173 -2.052a1.125 1.125 0 0 1 0.977 -.567H19.875Z")
    static let alert = path("M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm1 15h-2v-2h2v2Zm0-4h-2V7h2v6Z")
    static let flag = path("M5 21V4h9.2l.4 2H20v10h-6.2l-.4-2H7v7H5Zm2-9h8.05l.4 2H18V8h-5.05l-.4-2H7v6Z")
    static let eye = path("M12 6a9.77 9.77 0 0 1 8.82 5.5 9.77 9.77 0 0 1-17.64 0A9.77 9.77 0 0 1 12 6Zm0-2C7 4 2.73 7.11 1 11.5 2.73 15.89 7 19 12 19s9.27-3.11 11-7.5C21.27 7.11 17 4 12 4Zm0 5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5Zm0-2a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z")
    static let eyeOff = path("M12 6a9.77 9.77 0 0 1 8.82 5.5 9.65 9.65 0 0 1-2.41 3.12l1.41 1.41A11.8 11.8 0 0 0 23 11.5C21.27 7.11 17 4 12 4c-1.27 0-2.49.2-3.64.57l1.65 1.65A9.6 9.6 0 0 1 12 6Zm-1.07 1.14L13 9.21c.57.25 1.03.71 1.28 1.28l2.07 2.07c.08-.34.14-.7.14-1.07A4.5 4.5 0 0 0 10.93 7.14ZM2.01 3.87l2.68 2.68A11.74 11.74 0 0 0 1 11.5C2.73 15.89 7 19 12 19c1.52 0 2.98-.29 4.32-.82l3.42 3.42 1.41-1.41L3.42 2.45 2.01 3.87Zm7.5 7.5 2.61 2.61a2.5 2.5 0 0 1-2.61-2.61Zm-3.4-3.4 1.75 1.75a4.5 4.5 0 0 0 5.91 5.91l.98.98c-.88.24-1.8.38-2.75.38a9.77 9.77 0 0 1-8.82-5.5 9.9 9.9 0 0 1 2.93-3.52Z")
    static let phone = path("M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2Zm0 2v16h8V4H8Zm2.5 13h3v1.5h-3V17Z")
    static let onward = path("M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6-6-6Z")
    static let down = path("M12 16 5 9l1.4-1.4 5.6 5.6 5.6-5.6L19 9z")
}

/// A drawing in one colour. It says nothing by itself: the row it is in does.
struct MacDrawn: SwiftUI.View {
    let drawing: MacDrawing
    var size: CGFloat = 24
    var tint: Color = .white

    private final class Kept: @unchecked Sendable {
        static let made = NSCache<NSString, NSImage>()
    }

    private static func image(_ outline: String) -> NSImage? {
        if let kept = Kept.made.object(forKey: outline as NSString) { return kept }
        let drawing = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\"><path d=\"\(outline)\"/></svg>"
        guard let image = NSImage(data: Data(drawing.utf8)) else { return nil }
        image.isTemplate = true
        Kept.made.setObject(image, forKey: outline as NSString)
        return image
    }

    var body: some SwiftUI.View {
        switch drawing {
        case .shared(let name):
            Icon(name, size, tint: tint)
        case .path(let outline):
            if let image = Self.image(outline) {
                SwiftUI.Image(nsImage: image)
                    .renderingMode(.template)
                    .resizable()
                    .frame(width: size, height: size)
                    .foregroundStyle(tint)
                    .flipsForRightToLeftLayoutDirection(drawing == .onward)
                    .accessibilityHidden(true)
            }
        }
    }
}

/// Rows that belong together, inside one line.
struct MacCard<Rows: SwiftUI.View>: SwiftUI.View {
    @ViewBuilder let rows: Rows

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 0) { rows }
            .frame(maxWidth: .infinity, alignment: .leading)
            .clipShape(MacRounded(Corner.card))
            .overlay(MacRounded(Corner.card).strokeBorder(MacAccount.line).allowsHitTesting(false))
    }
}

extension SwiftUI.View {
    /// The line between this row and the one over it. It takes no room.
    func parted(_ on: Bool = true) -> some SwiftUI.View {
        overlay(alignment: .top) {
            if on {
                MacAccount.line.frame(height: 1).padding(.horizontal, MacAccount.side).accessibilityHidden(true)
            }
        }
    }
}

/// What a row has at its end.
enum MacRowEnd: Equatable { case nothing, onward, chosen, chosenOnward, fold(Bool) }

/// A mark, a name with a line under it, and what stands at the end.
struct MacRowWords<Lead: SwiftUI.View, End: SwiftUI.View, Under: SwiftUI.View>: SwiftUI.View {
    let name: String
    /// The profile has a lock, which stands beside its name.
    var locked = false
    /// One of a list to pick from, which is lower.
    var pick = false
    @ViewBuilder let lead: Lead
    @ViewBuilder let end: End
    /// The line under the name.
    @ViewBuilder let under: Under

    var body: some SwiftUI.View {
        HStack(spacing: MacAccount.gap) {
            lead
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(name).line(18, 500, high: 27).foregroundStyle(.white)
                        .fixedSize(horizontal: false, vertical: true)
                    if locked { Icon("icon_locked", 16, tint: Muted) }
                }
                under
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            end
        }
        .padding(.horizontal, MacAccount.side)
        .padding(.vertical, pick ? 12 : MacAccount.side)
        .frame(minHeight: pick ? 60 : 80)
        .contentShape(Rectangle())
    }
}

extension MacRowWords where Under == MacRowHelp? {
    init(name: String, help: String? = nil, locked: Bool = false, pick: Bool = false,
         @ViewBuilder lead: () -> Lead, @ViewBuilder end: () -> End) {
        self.init(name: name, locked: locked, pick: pick, lead: lead, end: end) {
            if let help, !help.isEmpty { MacRowHelp(words: Text(help)) }
        }
    }
}

/// The line under a row's name.
struct MacRowHelp: SwiftUI.View {
    let words: Text

    var body: some SwiftUI.View {
        words.line(14, high: 21).foregroundStyle(.white.opacity(MacAccount.soft)).fixedSize(horizontal: false, vertical: true)
    }
}

struct MacRowMark: SwiftUI.View {
    let end: MacRowEnd

    var body: some SwiftUI.View {
        HStack(spacing: MacAccount.gap) {
            if end == .chosen || end == .chosenOnward { MacDrawn(drawing: .shared("icon_check")) }
            if end == .onward || end == .chosenOnward {
                MacDrawn(drawing: .onward, size: 20).padding(.trailing, -4)
            }
            if case .fold(let open) = end {
                MacDrawn(drawing: .down, size: 20)
                    .rotationEffect(.degrees(open ? 180 : 0))
                    .animation(.easeOut(duration: 0.16), value: open)
            }
        }
        .accessibilityHidden(true)
    }
}

/// How a row that can be pressed looks under the pointer.
struct MacRowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some SwiftUI.View { Drawn(configuration: configuration) }

    private struct Drawn: SwiftUI.View {
        let configuration: Configuration
        @State private var hovered = false
        @Environment(\.isEnabled) private var enabled

        var body: some SwiftUI.View {
            configuration.label
                .background(Color.white.opacity(configuration.isPressed ? 0.08 : hovered ? 0.05 : 0))
                .animation(.linear(duration: 0.12), value: hovered)
                .opacity(enabled ? 1 : 0.6)
                .onHover { hovered = $0 }
        }
    }
}

/// A row that is one control.
struct MacAccountRow: SwiftUI.View {
    var drawing: MacDrawing?
    let name: String
    var help: String?
    var end = MacRowEnd.onward
    var pick = false
    let act: () -> Void

    var body: some SwiftUI.View {
        Button(action: act) {
            MacRowWords(name: name, help: help, pick: pick) {
                if let drawing { MacDrawn(drawing: drawing) }
            } end: {
                if end != .nothing { MacRowMark(end: end) }
            }
        }
        .buttonStyle(MacRowStyle())
        .saysItsWords(on: end == .chosen)
    }
}

/// A row that says one thing and changes nothing.
struct MacFact: SwiftUI.View {
    let drawing: MacDrawing
    let name: String
    let help: String

    var body: some SwiftUI.View {
        MacRowWords(name: name, help: help) { MacDrawn(drawing: drawing) } end: { EmptyView() }
            .accessibilityElement(children: .combine)
    }
}

/// A few answers side by side, one of them chosen, or none while nobody has said.
struct MacChoice<Answer: Hashable>: SwiftUI.View {
    let drawing: MacDrawing
    let name: String
    var help: String?
    let answers: [(Answer, String)]
    let chosen: Answer?
    let choose: (Answer) -> Void
    @State private var hovered: Answer?

    var body: some SwiftUI.View {
        MacRowWords(name: name, help: help) { MacDrawn(drawing: drawing) } end: {
            HStack(spacing: 0) {
                ForEach(answers, id: \.0) { answer, word in
                    let on = answer == chosen
                    Button { choose(answer) } label: {
                        Text(word)
                            .brand(14, 500)
                            .foregroundStyle(on ? Back : .white)
                            .lineLimit(1)
                            .padding(.horizontal, 16)
                            .frame(minWidth: 84, minHeight: 36, maxHeight: 36)
                            .background(Color.white.opacity(on ? 1 : hovered == answer ? 0.10 : 0), in: MacRounded(Corner.button))
                            .contentShape(MacRounded(Corner.button))
                    }
                    .buttonStyle(.plain)
                    .onHover { hovered = $0 ? answer : (hovered == answer ? nil : hovered) }
                    .says("\(name): \(word)", on: on)
                }
            }
            .fixedSize()
            .padding(4)
            .background(Color.white.opacity(0.10), in: MacRounded(Corner.button))
        }
    }
}

/// A small button at the end of a row.
struct MacSmallButton: SwiftUI.View {
    let word: String
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(14, 500)
                .foregroundStyle(.white)
                .lineLimit(1)
                .padding(.horizontal, 16)
                .frame(height: 36)
                .background(MacOverPicture.opacity(hovered ? 0.6 : 0.4), in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .fixedSize()
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// One of two buttons under a question: what goes on, or the quiet way out.
struct MacAnswerButton: SwiftUI.View {
    enum Look { case solid, quiet, grave }

    let word: String
    var look = Look.solid
    let act: () -> Void
    @State private var hovered = false

    private var fill: Color {
        switch look {
        case .solid: .white.opacity(hovered ? 0.84 : 1)
        case .quiet: .white.opacity(hovered ? 0.20 : 0.14)
        case .grave: Join
        }
    }

    var body: some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(14, 600)
                .foregroundStyle(look == .solid ? Back : .white)
                .lineLimit(1)
                .padding(.horizontal, 20)
                .frame(minWidth: 120)
                .frame(height: 40)
                .background(fill, in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .fixedSize()
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// The question before something, in the place it was asked from. `grave` is for what cannot be taken
/// back.
struct MacConfirm: SwiftUI.View {
    let ask: String
    let yes: String
    let no: String
    var grave = false
    let go: () -> Void
    let leave: () -> Void

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: MacAccount.gap) {
            Text(ask).line(16, 500, high: 24).foregroundStyle(.white).fixedSize(horizontal: false, vertical: true)
            HStack(spacing: 12) {
                MacAnswerButton(word: yes, look: grave ? .grave : .solid, act: go)
                MacAnswerButton(word: no, look: .quiet, act: leave)
            }
        }
        .padding(MacAccount.side)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(ask)
    }
}

/// A button as wide as what it is in, 48 high.
struct MacWideButton: SwiftUI.View {
    let word: String
    var solid = false
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: act) {
            Text(word)
                .brand(16, 600)
                .foregroundStyle(solid ? Back : .white)
                .lineLimit(1)
                .frame(maxWidth: .infinity)
                .frame(height: 48)
                .background(Color.white.opacity(solid ? (hovered ? 0.84 : 1) : hovered ? 0.24 : 0.16), in: MacRounded(Corner.button))
                .contentShape(MacRounded(Corner.button))
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords()
    }
}

/// A card over what the page shows, in the middle of the window: who is asking, a PIN, a new profile.
/// Nothing behind it can be pressed.
struct MacCardOver<Inside: SwiftUI.View>: SwiftUI.View {
    /// The room round what is in it, and the line round the card.
    static var side: CGFloat { 33 }
    var width: CGFloat = 480
    var spacing: CGFloat = 16
    @ViewBuilder let inside: Inside

    var body: some SwiftUI.View {
        ZStack {
            Back.opacity(0.72)
                .contentShape(Rectangle())
                .onTapGesture {}
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: spacing) { inside }
                .padding(Self.side)
                .frame(width: width)
                .background(Plate, in: MacRounded(Corner.panel))
                .overlay(MacRounded(Corner.panel).strokeBorder(Color.white.opacity(0.10)))
                .accessibilityElement(children: .contain)
                .accessibilityAddTraits(.isModal)
        }
    }
}

/// What came of the row over it, or what went wrong with it.
struct MacRowNote: SwiftUI.View {
    let words: String
    var trouble = false

    var body: some SwiftUI.View {
        Text(words)
            .line(14, high: 21)
            .foregroundStyle(trouble ? Join : .white.opacity(MacAccount.soft))
            .fixedSize(horizontal: false, vertical: true)
            .padding(.leading, MacAccount.side + 24 + MacAccount.gap)
            .padding(.trailing, MacAccount.side)
            .padding(.bottom, MacAccount.side)
            .padding(.top, -12)
    }
}

/// The name of a page of these.
struct MacPageName: SwiftUI.View {
    let words: String

    var body: some SwiftUI.View {
        Text(words)
            .line(40, 700, high: 51)
            .foregroundStyle(.white)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.bottom, 16)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The name of a part of a page.
struct MacPartName: SwiftUI.View {
    let words: String

    var body: some SwiftUI.View {
        Text(words)
            .line(18, high: 27)
            .foregroundStyle(.white.opacity(MacAccount.heading))
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 32)
            .padding(.bottom, 16)
            .accessibilityAddTraits(.isHeader)
    }
}

/// The way back over a page, or one of the places in the menu. The open place is in full white and
/// heavier, which is all that marks it.
struct MacMenuLine: SwiftUI.View {
    let drawing: MacDrawing
    let word: String
    var open: Bool?
    let act: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        let white = open != false || hovered
        Button(action: act) {
            HStack(spacing: 12) {
                MacDrawn(drawing: drawing)
                Text(word)
                    .brand(open == nil ? 14 : 16, open == true ? 700 : 500)
                    .foregroundStyle(.white)
                    .lineLimit(1)
            }
            .opacity(white ? 1 : MacAccount.soft)
            .padding(.horizontal, 12)
            .frame(maxWidth: open == nil ? nil : .infinity, minHeight: 40, maxHeight: 40, alignment: .leading)
            .background(Color.white.opacity(open == nil && hovered ? 0.08 : 0), in: MacRounded(Corner.field))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .saysItsWords(on: open == true)
    }
}

/// A page of these scrolls under the bar, which is told when it has.
struct MacAccountScroll<Page: SwiftUI.View>: SwiftUI.View {
    @ViewBuilder let page: Page
    private static var space: String { "account" }

    var body: some SwiftUI.View {
        ScrollView {
            page
                .padding(.top, MacAccount.top)
                .padding(.bottom, MacAccount.foot)
                .background {
                    GeometryReader { inner in
                        Color.clear.preference(key: MacScrolled.self, value: inner.frame(in: .named(Self.space)).minY < -8)
                    }
                }
        }
        .coordinateSpace(.named(Self.space))
        .scrollContentBackground(.hidden)
        .scrollIndicators(.never)
    }
}
