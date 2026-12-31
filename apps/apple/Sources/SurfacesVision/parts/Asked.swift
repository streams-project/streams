import SurfacesShared
import SwiftUI

/// A question on glass, and its two answers.
///
/// `careful` is for a question whose answer cannot be taken back. The white button is then the one
/// that leaves everything as it was, as the television opens such a question on Cancel.
struct Asked: SwiftUI.View {
    let words: String
    let page: Page
    let yes: String
    let no: String
    var careful = false
    let act: () -> Void
    let leave: () -> Void

    var body: some SwiftUI.View {
        VStack(spacing: 28) {
            Text(words).brand(page.of(40), 700).foregroundStyle(Ink).multilineTextAlignment(.center)
                .frame(maxWidth: 560).accessibilityAddTraits(.isHeader)
            HStack(spacing: 16) {
                Pill(word: yes, first: !careful, page: page, act: act)
                Pill(word: no, first: careful, page: page, act: leave)
            }
        }
        .padding(36)
        .glass(Round.panel)
        .forward(Depth.panel)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, leave)
    }
}

extension SwiftUI.View {
    /// Puts something in front of the page while it is wanted, and the page out of reach behind it.
    func behind<Front: SwiftUI.View>(_ on: Bool, leave: @escaping () -> Void, @ViewBuilder _ front: () -> Front) -> some SwiftUI.View {
        ZStack {
            accessibilityHidden(on)
            if on {
                Color.black.opacity(0.55).ignoresSafeArea().onTapGesture(perform: leave).decoration()
                front()
            }
        }
    }
}
