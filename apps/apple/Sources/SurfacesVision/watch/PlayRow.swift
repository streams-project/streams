import SurfacesShared
import SwiftUI

func clock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

/// Crisp cross mark for the circular close button at the top-leading corner of the player.
struct CrossMark: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
        path.move(to: CGPoint(x: rect.maxX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
        return path
    }
}

/// Slim seek bar inside the player's glass ornament. Every seek also has discrete ±10 s buttons so
/// nothing requires a drag; the bar answers taps, drags, and VoiceOver adjustments.
struct TimelineLine: SwiftUI.View {
    let atMs: Int64
    let lengthMs: Int64
    let said: String
    let by: (Int64) -> Void
    let to: (Int64) -> Void

    static let step: Int64 = 10_000

    var body: some SwiftUI.View {
        GeometryReader { space in
            let wide = max(space.size.width, 1), share = min(1, max(0, CGFloat(atMs) / CGFloat(max(lengthMs, 1))))
            ZStack(alignment: .leading) {
                Capsule().fill(Ink.opacity(0.32)).frame(height: 8)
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

/// How loud the film is, and the level it comes back to after silence.
///
/// A line pulled to zero passes every level on its way, so what it passes is not kept: only where it
/// rests above zero is.
struct Loudness: Equatable {
    private(set) var level = 100
    private var kept = 100

    /// The line under a moving pinch.
    mutating func slide(to next: Int) { level = min(100, max(0, next)) }

    /// The pinch let go.
    mutating func rest() { if level > 0 { kept = level } }

    /// The speaker: silence, or the last level that could be heard.
    mutating func flip() {
        rest()
        level = level > 0 ? 0 : kept
    }
}

/// Top-leading Close button and top-trailing Volume pill over the film while controls are shown.
struct WatchTop: SwiftUI.View {
    let words: [String: String]
    let page: Page
    /// The level the player was last told, 0 to 100.
    let level: Int
    let leave: () -> Void
    let toggleMute: () -> Void
    /// A new level, and true when the viewer has settled on it.
    let setVolume: (Int, Bool) -> Void

    var body: some SwiftUI.View {
        let speaker = level == 0 ? "icon_muted" : level <= 50 ? "icon_speaker_low" : "icon_speaker"
        let soundWord = words[level == 0 ? "player.unmute" : "player.audio"] ?? ""
        let levelText = "\(number(level))%"
        HStack(spacing: 16) {
            Button(action: leave) {
                CrossMark()
                    .stroke(Ink, style: StrokeStyle(lineWidth: 2.4, lineCap: .round))
                    .frame(width: 18, height: 18)
                    .frame(width: Reach.target, height: Reach.target)
                    .glassCircle()
            }
            .buttonStyle(.plain)
            .reachable(says: words["say.close"] ?? "", corner: Reach.target / 2)
            Spacer(minLength: 0)
            HStack(spacing: 4) {
                volumeSlider(level: level, label: words["player.audio"] ?? "", value: levelText)
                    .frame(width: page.narrow ? 88 : 136)
                    .padding(.leading, 18)
                Button(action: toggleMute) {
                    Icon(speaker, 22, tint: Ink)
                        .frame(width: Reach.target, height: Reach.target)
                }
                .buttonStyle(.plain)
                .reachable(says: soundWord, state: levelText, corner: Reach.target / 2)
            }
            .glassCapsule()
        }
        .padding(.horizontal, 24)
        .padding(.top, 24)
    }

    private func volumeSlider(level: Int, label: String, value: String) -> some SwiftUI.View {
        GeometryReader { space in
            let wide = max(space.size.width, 1), share = min(1, max(0, CGFloat(level) / 100))
            ZStack(alignment: .leading) {
                Capsule().fill(Ink.opacity(0.32)).frame(height: 8)
                Capsule().fill(Ink).frame(width: max(wide * share, share > 0 ? 8 : 0), height: 8)
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { touch in setVolume(Int((min(1, max(0, touch.location.x / wide)) * 100).rounded()), false) }
                .onEnded { touch in setVolume(Int((min(1, max(0, touch.location.x / wide)) * 100).rounded()), true) })
        }
        .frame(height: Reach.target)
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityValue(value)
        .accessibilityAdjustableAction { way in
            setVolume(level + (way == .increment ? 10 : -10), true)
        }
    }
}
