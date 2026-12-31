import Contract
import SwiftUI

/// `word` is the key of what this rating is called; the player's rating pills say the same three.
private struct Reaction {
    let rating: Rating
    let plain: String
    let filled: String
    let word: String
}

private let choices = [
    Reaction(rating: .down, plain: "icon_thumb_down", filled: "icon_thumb_down_filled", word: "player.down"),
    Reaction(rating: .up, plain: "icon_thumb_up", filled: "icon_thumb_up_filled", word: "player.up"),
    Reaction(rating: .love, plain: "icon_love", filled: "icon_love_filled", word: "player.love"),
]

/// How many ratings the row offers.
let reactionCount = choices.count

/// The rating at a place in the row.
func reactionAt(_ index: Int) -> Rating { choices[index].rating }

/// What the rating at a place in the row is called, in the viewer's language. Three faces and no
/// words at all is the clearest case on this surface of a control a person cannot hear.
func reactionWord(_ index: Int, _ words: [String: String]) -> String {
    guard choices.indices.contains(index) else { return "" }
    return words[choices[index].word] ?? ""
}

/// Places the floating reaction label pill centered over the focused circle (`centerX`), clamped to
/// `minX` (`pageEdge`) with a downward pointer tip directly above the circle (`Reactions.kt:54-95`).
private struct ReactionTipLayout: Layout {
    let centerX: CGFloat
    let minX: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard subviews.count == 2 else { return .zero }
        let pill = subviews[0].sizeThatFits(.unspecified)
        let tip = subviews[1].sizeThatFits(.unspecified)
        let pillX = max(minX, centerX - pill.width / 2)
        return CGSize(width: pillX + pill.width, height: pill.height + tip.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 2 else { return }
        let pill = subviews[0].sizeThatFits(.unspecified)
        let tip = subviews[1].sizeThatFits(.unspecified)
        let pillX = max(minX, centerX - pill.width / 2)
        let minTip = pillX + tip.width
        let maxTip = max(minTip, pillX + pill.width - tip.width * 2)
        let tipX = min(max(centerX - tip.width / 2, minTip), maxTip)
        subviews[0].place(
            at: CGPoint(x: bounds.minX + pillX, y: bounds.minY),
            proposal: ProposedViewSize(pill)
        )
        subviews[1].place(
            at: CGPoint(x: bounds.minX + tipX, y: bounds.minY + pill.height - 1),
            proposal: ProposedViewSize(tip)
        )
    }
}

private struct DownTriangle: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.midX, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}

/// Three ways to rate a title. `focus` is -1 when the row has no focus.
struct Reactions: View {
    let chosen: Rating?
    let focus: Int
    let left: CGFloat
    let top: CGFloat
    var words: [String: String] = [:]

    var body: some View {
        let focusedLabel = reactionWord(focus, words)
        ZStack(alignment: .topLeading) {
            // Floating white tooltip pill above the focused reaction circle (`Reactions.kt`, `side-title.jpg`).
            // Marked decoration because the circle below already carries the same spoken label.
            if choices.indices.contains(focus), !focusedLabel.isEmpty {
                ReactionTipLayout(centerX: (left + CGFloat(focus) * 90 + 32).ref, minX: pageEdge.ref) {
                    Text(focusedLabel)
                        .brand(24, 700)
                        .foregroundStyle(Back)
                        .lineLimit(1)
                        .fixedSize()
                        .padding(.horizontal, 22.ref)
                        .frame(height: 46.ref)
                        .background(Color.white, in: Capsule())
                    DownTriangle()
                        .fill(Color.white)
                        .frame(width: 16.ref, height: 9.ref)
                }
                .offset(y: (top - 66).ref)
                .decoration()
            }
            ForEach(Array(choices.enumerated()), id: \.offset) { index, choice in
                let on = index == focus
                Circle()
                    .fill(on ? Color.white : .clear)
                    .frame(width: 64.ref, height: 64.ref)
                    .overlay(Icon(chosen == choice.rating ? choice.filled : choice.plain, 38, tint: on ? Back : .white))
                    // A thumb is a picture with no words anywhere near it, and which of the three
                    // is filled in is the rating already given. So each one is given its name, and
                    // the filled one says it is the chosen rating.
                    .spoken(reactionWord(index, words), on: on)
                    .accessibilityValue(chosen == choice.rating ? (words["say.chosen"] ?? "") : "")
                    .offset(x: (left + CGFloat(index) * 90).ref, y: top.ref)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}
