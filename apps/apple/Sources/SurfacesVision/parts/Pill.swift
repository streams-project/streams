import SurfacesShared
import SwiftUI

/// A button with a word in it, in the television's shape.
///
/// On a television the button in use turns white. Nothing here knows which one is looked at, so
/// the first button of a group is white at rest and the others are quiet, and the system lights
/// whichever is looked at.
struct Pill: SwiftUI.View {
    let word: String
    var icon: String?
    var first = false
    var wide: CGFloat?
    var state = ""
    var compact = false
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        let ink = first ? Back : Ink
        let size = compact ? page.of(26) : page.of(32)
        Button(action: act) {
            HStack(spacing: compact ? page.of(10) : page.of(12)) {
                if let icon { Icon(icon, compact ? page.of(28) : page.of(34), tint: ink).decoration() }
                Text(word).brand(size, 700).foregroundStyle(ink)
                    .lineLimit(compact ? 1 : nil)
                    .minimumScaleFactor(compact ? 0.85 : 1)
                    .multilineTextAlignment(.center)
            }
            .padding(.horizontal, compact ? max(page.of(28), 18) : page.of(46))
            .padding(.vertical, 6)
            .frame(minWidth: wide, minHeight: Reach.target)
            .background(first ? Ink : Quiet, in: Capsule())
        }
        .buttonStyle(.plain)
        .reachable(says: word, state: state, corner: Reach.target / 2)
    }
}

/// A round button with a picture in it and words for a reader.
struct RoundButton: SwiftUI.View {
    let icon: String
    let says: String
    var state = ""
    var quiet = true
    var size: CGFloat = 24
    let act: () -> Void

    var body: some SwiftUI.View {
        Button(action: act) {
            Icon(icon, size, tint: Ink)
                .frame(width: Reach.target, height: Reach.target)
                .background(quiet ? Quiet : .clear, in: Circle())
        }
        .buttonStyle(.plain)
        .reachable(says: says, state: state, corner: Reach.target / 2)
    }
}
