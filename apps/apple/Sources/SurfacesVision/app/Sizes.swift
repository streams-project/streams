import CoreGraphics
import SwiftUI

/// How large things are drawn in a window of a given width.
///
/// Every length starts as the television's, on its page 1920 wide, and is brought down with the
/// window: two thirds at the width this app opens at. It stops shrinking at 0.6, so words stay
/// readable in a small window, and stops growing at 0.85, so a very wide window shows more titles
/// instead of larger ones. `VisionTests/Layout.swift` holds the rules at every width.
public struct Page: Equatable, Sendable {
    public let width: CGFloat
    public let height: CGFloat

    public init(_ width: CGFloat, _ height: CGFloat = windowHigh) {
        self.width = width
        self.height = height
    }

    /// The share of the television's size this window draws at.
    public var share: CGFloat { min(max(width / 1920, 0.6), 0.85) }

    /// A television length in this window's points.
    public func of(_ television: CGFloat) -> CGFloat { (television * share).rounded() }

    /// The room between the window's side and what stands in it.
    public var edge: CGFloat { of(72) }

    /// The words and pictures between the two edges.
    public var inner: CGFloat { max(width - 2 * edge, 0) }

    /// How many wide cards stand side by side: as many as fit without one under the floor.
    public var across: Int {
        max(1, Int(((inner + gutter) / (Reach.tileFloor + gutter)).rounded(.down)))
    }

    public var tile: CGSize {
        let count = CGFloat(across)
        let wide = (inner - (count - 1) * gutter) / count
        return CGSize(width: wide, height: (wide * 9 / 16).rounded())
    }

    /// The poster in a Top 10 card. The numeral takes the rest of a wide card's width, so the
    /// columns of a Top 10 row line up with the rows above and below it.
    public var poster: CGSize {
        let wide = (tile.width * 0.68).rounded()
        return CGSize(width: wide, height: (wide * 3 / 2).rounded())
    }

    /// Full-bleed hero across the top of the window, leaving the first row of cards clearly visible.
    public var hero: CGSize {
        let rowRoom = (of(32) * 1.3).rounded() + titleGap + tile.height + rowGap
        let ceiling = max(of(460), height - rowRoom)
        return CGSize(width: width, height: min(max(of(480), (width * 0.41).rounded()), ceiling).rounded())
    }

    /// The longest line of a title page's story and credits.
    public var story: CGFloat { min(of(900), inner) }

    /// Keep the middle half of a wide backdrop clear for faces.
    public var heroStory: CGFloat { narrow ? inner : min(of(520), max(260, width / 4 - edge)) }

    /// True where the words of a page no longer fit beside anything.
    public var narrow: Bool { width < 900 }
}

/// Between two cards in a row.
public let gutter: CGFloat = 16

/// Between one row and the next.
public let rowGap: CGFloat = 32

/// Between a row's title and its cards.
public let titleGap: CGFloat = 12

/// The window this app opens at, as `VisionApp/Main.swift` asks for it.
public let windowWide: CGFloat = 1280
public let windowHigh: CGFloat = 760

/// The smallest window: three cards would no longer fit, and two still do.
public let windowLeast = CGSize(width: 720, height: 520)

/// The brand's corners at this family's size.
private let windowScale: CGFloat = 1.25

public enum Round {
    public static let card = (Corner.card * windowScale).rounded()
    public static let panel = (Corner.panel * windowScale).rounded()
    public static let field = (Corner.field * windowScale).rounded()
    public static let chip = (field / 2).rounded(.down)

    /// The corner of a thing standing inside another, so the two curves run side by side.
    public static func inside(_ outer: CGFloat, _ inset: CGFloat) -> CGFloat { max(outer - inset, chip) }

    /// A profile's picture, as the television rounds it.
    public static func face(_ size: CGFloat) -> CGFloat { size * 0.16 }
}

func shapeOf(_ corner: CGFloat) -> RoundedRectangle {
    RoundedRectangle(cornerRadius: corner, style: .continuous)
}

extension SwiftUI.View {
    func lines(_ size: CGFloat, _ height: CGFloat) -> some SwiftUI.View {
        lineSpacing(max(0, height - size * 1.21))
    }
}
