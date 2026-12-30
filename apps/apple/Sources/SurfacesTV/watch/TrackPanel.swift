import Contract
import Observation
import Ports
import SurfacesShared
import SwiftUI

/// Where the focus is in the full lists: Audio (0), Subtitles (1, with Off first), and Speed (2).
@Observable
@MainActor
final class TrackPanelState {
    var open = false
    var column = 0
    var line = 0

    func show(_ seen: Seen) {
        open = true
        let sounds = oneOfEach(seen.audio)
        if !sounds.isEmpty {
            column = 0
            line = max(0, sounds.firstIndex { $0.playing } ?? 0)
        } else {
            column = 1
            line = (linesOf(seen, coreSidecarTracks(for: seen.play)).firstIndex { $0.playing } ?? -1) + 1
        }
    }

    func showSpeed(_ seen: Seen) {
        if isLiveStream(seen) {
            show(seen)
            return
        }
        open = true
        column = 2
        line = playbackRates.firstIndex(of: currentRatePercent(for: seen.play)) ?? 2
    }

    /// The panel takes every key while it is open.
    func press(_ word: Word, _ shell: Shell, _ seen: Seen, _ files: [Track], _ chooseLine: (Track?) -> Void) {
        let sounds = oneOfEach(seen.audio)
        let lines = linesOf(seen, files)
        let hasNextSub = activeSidecarHasMultipleFiles(for: seen.play)
        let allowSpeed = !isLiveStream(seen)
        if !allowSpeed && column == 2 {
            column = 1
            line = (lines.firstIndex { $0.playing } ?? -1) + 1
        }
        if column == 0 && sounds.isEmpty {
            column = 1
            line = (lines.firstIndex { $0.playing } ?? -1) + 1
        }
        let subLast = lines.count + (hasNextSub ? 1 : 0)
        let last = max(0, column == 0 ? sounds.count - 1 : column == 1 ? subLast : playbackRates.count - 1)
        line = min(max(0, line), last)
        switch word {
        case .back: open = false
        case .up: if line > 0 { line -= 1 }
        case .down: if line < last { line += 1 }
        case .left:
            if column == 2 {
                column = 1
                line = (lines.firstIndex { $0.playing } ?? -1) + 1
            } else if column == 1 && !sounds.isEmpty {
                column = 0
                line = max(0, sounds.firstIndex { $0.playing } ?? 0)
            } else {
                open = false
            }
        case .right:
            if column == 0 {
                column = 1
                line = (lines.firstIndex { $0.playing } ?? -1) + 1
            } else if column == 1 && allowSpeed {
                column = 2
                line = playbackRates.firstIndex(of: currentRatePercent(for: seen.play)) ?? 2
            }
        case .ok:
            if column == 0 {
                if let sound = sounds[safe: line] { shell.act(.selectAudio(ActionSelectAudio(track: sound.id))) }
            } else if column == 1 {
                if line == 0 {
                    chooseLine(nil)
                } else if line <= lines.count {
                    chooseLine(lines[safe: line - 1])
                } else if hasNextSub {
                    shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                }
            } else if allowSpeed, let rate = playbackRates[safe: line] {
                shell.act(.setRate(ActionSetRate(percent: rate)))
            }
        }
    }

    /// The line the remote is on, for a screen reader (`TrackPanel.kt`, `saying`).
    func saying(_ seen: Seen, _ files: [Track]) -> String {
        let sounds = oneOfEach(seen.audio)
        let lines = linesOf(seen, files)
        switch column {
        case 0 where !sounds.isEmpty:
            return sounds[safe: line].map { nameOf($0, seen.language) } ?? ""
        case 2 where !isLiveStream(seen):
            return playbackRates[safe: line].map { number(playbackRateLabel($0)) } ?? ""
        default:
            if line == 0 { return seen.say("player.subtitles_off") }
            return lines[safe: line - 1].map { nameOf($0, seen.language) } ?? seen.say("player.next_subtitle")
        }
    }
}

private let trackRowStep: CGFloat = 69
private let trackListVisibleHeight: CGFloat = 760

private struct Tracks: View {
    let head: String
    let lines: [String]
    let focus: Int
    let kept: Int
    let x: CGFloat
    var width: CGFloat = 520

    var body: some View {
        let activeRow = focus >= 0 ? focus : max(0, kept)
        let maxScroll = max(0, CGFloat(lines.count) * trackRowStep - trackListVisibleHeight)
        let scrollOffset = min(maxScroll, CGFloat(max(0, activeRow - 6)) * trackRowStep)
        VStack(alignment: .leading, spacing: 24.ref) {
            Text(head).brand(40, 700).foregroundStyle(.white).padding(.leading, menuWords.ref)
            ZStack(alignment: .topLeading) {
                Menu(lines: lines.map { MenuLine(word: $0) }, focus: focus, width: width, kept: kept)
                    .offset(y: -scrollOffset.ref)
                    .animation(.easeOut(duration: 0.2), value: activeRow)
            }
            .frame(width: (width + 20).ref, height: trackListVisibleHeight.ref, alignment: .topLeading)
            .clipped()
        }
        .offset(x: x.ref, y: 180.ref)
    }
}

/// Every sound, every subtitle, and playback speed, over the picture, which goes on playing.
struct TrackPanel: View {
    let state: TrackPanelState
    let seen: Seen
    let files: [Track]

    var body: some View {
        let sounds = oneOfEach(seen.audio)
        let lines = linesOf(seen, files)
        let hasNextSub = activeSidecarHasMultipleFiles(for: seen.play)
        let allowSpeed = !isLiveStream(seen)
        let subtitleLines = [seen.say("player.subtitles_off")]
            + lines.map { nameOf($0, seen.language) }
            + (hasNextSub ? [seen.say("player.next_subtitle")] : [])
        let rateIndex = playbackRates.firstIndex(of: currentRatePercent(for: seen.play)) ?? -1
        let colWide: CGFloat = allowSpeed ? 520 : 620
        let col0X: CGFloat = allowSpeed ? 110 : 160
        let col1X: CGFloat = allowSpeed ? 690 : 960
        let col2X: CGFloat = 1270

        ZStack(alignment: .topLeading) {
            Color.black.opacity(0.8)
            if !sounds.isEmpty {
                Tracks(
                    head: seen.say("player.audio"),
                    lines: sounds.map { nameOf($0, seen.language) },
                    focus: state.column == 0 ? state.line : -1,
                    kept: sounds.firstIndex { $0.playing } ?? -1,
                    x: col0X,
                    width: colWide
                )
            }
            Tracks(
                head: seen.say("player.subtitles"),
                lines: subtitleLines,
                focus: state.column == 1 ? state.line : -1,
                kept: (lines.firstIndex { $0.playing } ?? -1) + 1,
                x: col1X,
                width: colWide
            )
            if allowSpeed {
                Tracks(
                    head: seen.say("player.speed"),
                    lines: playbackRates.map { number(playbackRateLabel($0)) },
                    focus: state.column == 2 ? state.line : -1,
                    kept: rateIndex,
                    x: col2X,
                    width: colWide
                )
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}
