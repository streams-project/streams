import SurfacesShared
import SwiftUI

/// The width a screen has to work with, by class, never by device name: compact phones, medium
/// (large phones on their side, small tablets), expanded tablets. These equal Sizes.kt.
public enum WidthClass { case compact, medium, expanded }

public func widthClass(_ width: CGFloat) -> WidthClass {
    width < 600 ? .compact : width < 840 ? .medium : .expanded
}

/// The side margin of a page: 12 points on a phone, wider on tablets.
public func pageEdge(_ width: CGFloat) -> CGFloat {
    switch widthClass(width) {
    case .compact: 12
    case .medium: 24
    case .expanded: 40
    }
}

/// A row's tile. A phone draws the measured 119 x 166.6. A tablet on its side shows 6.2 of them
/// across, whatever its size (the reference's store picture, `store_screens/ipad_1.jpg`); a tablet
/// held upright has no reference and keeps the step between the two.
func tileBox(_ width: CGFloat) -> CGSize {
    guard width >= 600 else { return CGSize(width: tileWide, height: tileHigh) }
    let wide = (width / (width < 1000 ? 5.4 : 6.6)).rounded()
    return CGSize(width: wide, height: (wide * tileHigh / tileWide).rounded())
}

/// How high the billboard stands on a page this big: the reference's 0.712 card on a phone (capped
/// on short phones so the Play and My List buttons stay clear of the floating bottom bar), and on
/// a tablet a wide one, 2.16 to 1 on its side as the store picture's. Upright has no reference.
func billboardHigh(_ page: CGSize) -> CGFloat {
    let wide = max(0, page.width - 2 * cardSide)
    guard page.width >= 600 else {
        let tall = wide / 0.712
        return page.height > 0 ? min(tall, max(280, page.height - 245)) : tall
    }
    return page.width > page.height ? wide / 2.16 : wide * 9 / 16
}

/// The most the system's text size is followed: its first size made for poor sight. Past it a page
/// 320 wide holds two or three words a line.
let askedMost: CGFloat = 28.0 / 17

/// What a size of the system's makes of a page's own words, 17 points at the usual one: the sizes
/// Apple gives for its Body style (Human Interface Guidelines, Typography).
func asked(_ type: DynamicTypeSize) -> CGFloat {
    let body: CGFloat = switch type {
    case .xSmall: 14
    case .small: 15
    case .medium: 16
    case .large: 17
    case .xLarge: 19
    case .xxLarge: 21
    case .xxxLarge: 23
    default: askedMost * 17
    }
    return body / 17
}

/// The height of a box that holds lines of words, with the room those lines gain at the text size
/// the viewer asked for. A smaller size leaves the box, and what a finger has to hit, as it was.
@MainActor func grown(_ high: CGFloat, lines: CGFloat = 1) -> CGFloat {
    high + max(0, BrandFont.asked - 1) * 20 * lines
}

/// A reference size for words that have to stay inside a mark or a bar, which follow the viewer's
/// text size only so far.
@MainActor func capped(_ size: CGFloat, to most: CGFloat = 1.15) -> CGFloat {
    BrandFont.fixed(min(size * most, BrandFont.drawn(size) / BrandFont.scale))
}

private struct TileBoxKey: EnvironmentKey {
    static let defaultValue = CGSize(width: tileWide, height: tileHigh)
}

extension EnvironmentValues {
    /// The size of a row's tile on the page being drawn.
    var tileBox: CGSize {
        get { self[TileBoxKey.self] }
        set { self[TileBoxKey.self] = newValue }
    }
}
