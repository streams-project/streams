import SurfacesShared
import SwiftUI

func clock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

/// Back ten seconds, play or pause, on ten seconds, and where the film is.
///
/// Every move has a button, so nothing needs a drag. The line itself also answers to a tap or a
/// drag along it, for a viewer who would rather point at a place, and to a reader's up and down.
struct PlayRow: SwiftUI.View {
    let words: [String: String]
    let atMs: Int64
    let lengthMs: Int64
    let playing: Bool
    let flip: () -> Void
    let by: (Int64) -> Void
    let to: (Int64) -> Void

    static let step: Int64 = 10_000

    var body: some SwiftUI.View {
        let live = lengthMs <= 0
        let said = live ? clock(atMs) : (words["say.position"] ?? "").fill("at", clock(atMs)).fill("length", clock(lengthMs))
        HStack(spacing: 12) {
            if !live {
                RoundButton(icon: "icon_back_10", says: words["player.back_10"] ?? "", quiet: false, size: 30) { by(-Self.step) }
            }
            Button(action: flip) {
                Icon(playing ? "icon_pause" : "icon_play", 30, tint: Back)
                    .frame(width: Reach.target, height: Reach.target)
                    .background(Ink, in: Circle())
            }
            .buttonStyle(.plain)
            .reachable(says: words[playing ? "say.pause" : "common.play"] ?? "", state: said, corner: Reach.target / 2)
            if !live {
                RoundButton(icon: "icon_forward_10", says: words["player.forward_10"] ?? "", quiet: false, size: 30) { by(Self.step) }
                Text(clock(atMs)).brand(17, 600).monospacedDigit().foregroundStyle(Ink).fixedSize().decoration()
                line(said)
                Text(clock(lengthMs)).brand(17, 600).monospacedDigit().foregroundStyle(InkSoft).fixedSize().decoration()
            } else {
                Text(words["player.live"] ?? "").brand(17, 700).foregroundStyle(Ink)
                Spacer(minLength: 0)
            }
        }
    }

    private func line(_ said: String) -> some SwiftUI.View {
        GeometryReader { space in
            let wide = max(space.size.width, 1), share = min(1, max(0, CGFloat(atMs) / CGFloat(lengthMs)))
            ZStack(alignment: .leading) {
                Capsule().fill(Ink.opacity(0.35)).frame(height: 8)
                Capsule().fill(Accent).frame(width: max(wide * share, 8), height: 8)
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { touch in
                to(Int64(min(1, max(0, touch.location.x / wide)) * CGFloat(lengthMs)))
            })
        }
        .frame(height: Reach.target)
        .accessibilityElement()
        .accessibilityLabel(said)
        .accessibilityAdjustableAction { way in by(way == .increment ? Self.step : -Self.step) }
    }
}
