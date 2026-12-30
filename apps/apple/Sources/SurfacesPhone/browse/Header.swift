import Contract
import Ports
import SurfacesShared
import SwiftUI

/// The top bar's height (reference: 51.9 pt) and the chip row's (73.4 pt, chips 49.2 tall).
public let topBarHeight: CGFloat = PhoneTokens.topBarHeight
public let chipRowHeight: CGFloat = PhoneTokens.chipRowHeight
private let chipHigh: CGFloat = PhoneTokens.chipHeight
private let outlineHigh: CGFloat = PhoneTokens.chipOutlineHeight

/// The top of a main page, pinned: the brand's mark and the page's name on the left, the bell on the
/// right (reference: mark box 48 x 44 at 3.9 pt, name from 51.9 pt, 44 pt buttons). On a page reached
/// from a chip (Series, Films) the mark gives way to a back arrow, as the reference's does.
struct TopBar: View {
    let server: String
    let name: String
    let back: (() -> Void)?
    let bell: (() -> Void)?
    /// The way to what this device keeps, and how many titles that is.
    var downloads: (() -> Void)? = nil
    var savedCount = 0
    var unreadCount: Int = 0
    /// The words this bar's two icon-only controls are heard as. They draw no text of their own, so
    /// unlike every other control here they cannot borrow a label from what they show.
    var words: [String: String] = [:]

    var body: some View {
        HStack(spacing: 0) {
            // Either a back arrow, which is a control and needs words, or the brand's mark, which
            // is decoration: the page's own name is drawn next to it and says the same thing. Left
            // unmarked the mark was read out as "mark", the name of its own asset file, inside a
            // button that cannot be pressed (measured 2026-11-12).
            Group {
                if let back {
                    Button(action: back) { Icon("icon_back", PhoneTokens.topBarIcon, tint: .white).frame(width: PhoneTokens.topBarBox, height: PhoneTokens.topBarBox) }
                        .buttonStyle(Pressed())
                        .says(words["common.back"] ?? "")
                } else {
                    Mark(PhoneTokens.topBarMark).frame(width: PhoneTokens.topBarBox, height: PhoneTokens.topBarBox)
                }
            }
            .padding(.leading, 4)
            // Reference: the name starts at 51.9 beside the mark and at 68 beside an arrow.
            .padding(.trailing, back == nil ? 0 : 16)

            Text(name)
                .brand(capped(24), 700)
                .foregroundStyle(.white)
                .lineLimit(1)
                .truncationMode(.tail)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.trailing, bell == nil && downloads == nil ? 8 : 0)

            HStack(spacing: 0) {
                if let downloads { HeaderAction(icon: "icon_download", count: savedCount, says: words["downloads.title"] ?? "", go: downloads) }
                if let bell { BellButton(unread: unreadCount, words: words, go: bell) }
            }
            .padding(.trailing, bell == nil && downloads == nil ? 0 : 4)
        }
        .frame(height: topBarHeight)
    }
}

/// The bell, with how many notices are waiting drawn on it.
struct BellButton: View {
    let unread: Int
    let words: [String: String]
    let go: () -> Void

    var body: some View {
        // The bell says how many notices are waiting, because the count is drawn on it. Without
        // this the whole control was heard as the bare numeral - "3" - because SwiftUI took the
        // badge's text for the button's name and dropped the bell (measured 2026-11-12).
        HeaderAction(
            icon: "icon_bell", count: unread,
            says: unread > 0 ? (words["say.notifications_unread"] ?? "").fill("n", unread) : (words["notifications.title"] ?? ""), go: go
        )
    }
}

/// One control at the end of a header, with a count in its corner when there is something to count.
struct HeaderAction: View {
    let icon: String
    let count: Int
    let says: String
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            ZStack(alignment: .topTrailing) {
                Icon(icon, PhoneTokens.topBarIcon, tint: .white)
                    .frame(width: PhoneTokens.topBarBox, height: PhoneTokens.topBarBox)
                if count > 0 {
                    Text(count > 99 ? number(99) + "+" : number(count))
                        .brand(capped(PhoneTokens.topBarBadgeSize), 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .frame(minWidth: PhoneTokens.topBarBadgeMin, minHeight: PhoneTokens.topBarBadgeMin)
                        .background(Accent, in: Capsule())
                        .padding(.top, 6)
                        .padding(.trailing, 8)
                }
            }
        }
        .buttonStyle(Pressed())
        .says(says)
    }
}

/// One chip of the row: what it says, whether it is chosen, and where it goes.
struct Chip: Identifiable {
    let word: String
    let chosen: Bool
    var drops: Bool = false
    let go: () -> Void
    var id: String { word }
}

/// The chip row under the top bar, as the reference's: 49 pt chips from 16 pt in, 6 pt apart, 16 pt
/// padding, a 10 % white fill under a 1 pt edge of 10 % white, words 15 pt medium. The row reads as
/// one group: the first chip's outer side and the last chip's are round (brand.json
/// `chip_end_radius`), every other corner takes `chip_radius`. Start and end follow the reading
/// direction, so the group mirrors in Arabic and Hebrew.
struct ChipRow: View {
    let chips: [Chip]
    let shown: CGFloat

    var body: some View {
        let outline = chips.count == 1 && chips[0].drops
        let high = grown(outline ? outlineHigh : chipHigh)
        let inner = Corner.chip
        let outer = min(Corner.chipEnd, high / 2)

        ScrollView(.horizontal, showsIndicators: false) {
            LazyHStack(spacing: 6) {
                ForEach(Array(chips.enumerated()), id: \.element.id) { index, chip in
                    let first = index == 0
                    let last = index == chips.count - 1
                    // `UnevenRoundedRectangle`'s leading and trailing corners mirror automatically
                    // in right-to-left layouts; swapping them manually inverted them a second time.
                    let leadRadius = outline ? inner : (first ? outer : inner)
                    let trailRadius = outline ? inner : (last ? outer : inner)
                    let shape = UnevenRoundedRectangle(
                        topLeadingRadius: leadRadius,
                        bottomLeadingRadius: leadRadius,
                        bottomTrailingRadius: trailRadius,
                        topTrailingRadius: trailRadius
                    )
                    ChipButton(chip: chip, shape: shape, high: high, outline: outline)
                }
            }
            .padding(.horizontal, 16)
        }
        .frame(height: grown(chipRowHeight))
        .opacity(Double(shown))
    }
}

/// One chip, drawn. It stands apart from `ChipRow` because a chip cannot be read inside one:
/// measured on iPhone 17 on 2026-11-12, nothing inside a SwiftUI `ScrollView` reaches the
/// accessibility tree in a test process with no scene, lazy container or not, so a test that has to
/// hear a chip hosts this. The shape and the height are worked out by the row, which is the only
/// part that knows a chip's place in the group, and handed over unchanged.
struct ChipButton: View {
    let chip: Chip
    let shape: UnevenRoundedRectangle
    let high: CGFloat
    let outline: Bool

    var body: some View {
        let fill = chip.chosen ? Color.white : outline ? Color.clear : hairline
        let edge = chip.chosen ? Color.clear : outline ? Color.white.opacity(0.40) : hairline
        let ink = chip.chosen ? Back : quietInk

        // A chip draws its own word, and the caret beside it is decoration inside this one node.
        Button(action: chip.go) {
            HStack(spacing: 4) {
                Text(chip.word)
                    .brand(15, 500)
                    .foregroundStyle(ink)
                    .lineLimit(1)
                if chip.drops {
                    Icon("icon_caret_down", 18, tint: ink)
                }
            }
            .fixedSize(horizontal: true, vertical: false)
            .padding(.horizontal, 16)
            .frame(height: high)
            .background(fill, in: shape)
            .overlay(shape.stroke(edge, lineWidth: 1))
        }
        .buttonStyle(Pressed())
        .saysItsWords(on: chip.chosen)
    }
}
