import Foundation

/// What the player and the settings pages decide, apart from the drawing, so it is checked without
/// a television. Nothing here may need more than Foundation.

/// What Back does while a film is on the screen.
enum PlayerBack { case hideControls, leave }

/// Back first puts away controls the viewer has moved up into, and only then leaves the film
/// (`Watch.kt`, `Watch.tsx`). `blocked` is a failure or a question, which Back always leaves.
func playerBack(blocked: Bool, paused: Bool, shown: Bool, onBar: Bool) -> PlayerBack {
    !blocked && !paused && shown && !onBar ? .hideControls : .leave
}

/// Where a press of Left or Right on the bar aims, or nil when there is nowhere to go: a live
/// stream has no other place in it.
func seekAim(from: Int64, by: Int64, length: Int64, live: Bool) -> Int64? {
    live ? nil : min(max(from + by, 0), length > 0 ? length : Int64.max)
}

/// Whether a saved subtitle colour is yellow. The phones write the second, the televisions the first.
func isYellow(_ color: String) -> Bool {
    ["#ffff00", "#ffd54f", "yellow"].contains(color.lowercased())
}
