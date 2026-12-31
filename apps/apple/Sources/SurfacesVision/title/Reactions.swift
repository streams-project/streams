import Contract
import SurfacesShared
import SwiftUI

private let reactions: [(rating: Rating, icon: String, key: String)] = [
    (.down, "icon_thumb_down", "player.down"),
    (.up, "icon_thumb_up", "player.up"),
    (.love, "icon_love", "player.love"),
]

/// What the viewer thought of it, as three pictures in a row. The chosen one is filled and says so.
struct Reactions: SwiftUI.View {
    let words: [String: String]
    let chosen: Rating?
    let pick: (Rating) -> Void

    var body: some SwiftUI.View {
        HStack(spacing: 8) {
            ForEach(reactions, id: \.key) { choice in
                let on = chosen == choice.rating
                RoundButton(
                    icon: on ? choice.icon + "_filled" : choice.icon,
                    says: words[choice.key] ?? "",
                    state: on ? (words["say.chosen"] ?? "") : "",
                    quiet: on, size: 26
                ) { pick(choice.rating) }
            }
        }
    }
}
