import SurfacesShared
import SwiftUI

/// One line of a list of things to do: a picture and a word, as the television's menus draw them.
struct MenuLine: SwiftUI.View {
    let word: String
    let icon: String
    var first = false
    var state = ""
    let page: Page
    let act: () -> Void

    var body: some SwiftUI.View {
        let ink = first ? Back : Ink
        Button(action: act) {
            HStack(spacing: page.of(24)) {
                Icon(icon, page.of(34), tint: ink).decoration()
                Text(word).brand(page.of(30), first ? 700 : 500).foregroundStyle(ink).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, page.of(32))
            .padding(.vertical, 6)
            .frame(minHeight: Reach.target)
            .background(first ? Ink : .clear, in: Capsule())
        }
        .buttonStyle(.plain)
        .reachable(says: word, state: state, corner: Reach.target / 2)
    }
}
