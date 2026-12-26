import Contract
import Ports
import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Watching a film in a window in space.
///
/// ## What this platform is better at, and what this file does about it
///
/// A television plays a film on a panel whose size the room decided years ago. A phone plays it on
/// something the size of a hand. Here the screen is as large as the viewer wants and the room can
/// be taken out of the picture, which is the one thing this hardware does that neither of the
/// others can do at all. Not using it would be the whole point of the platform left on the table.
///
/// **The decision, and the two alternatives rejected.** Playback happens in a window that the
/// viewer scales, and a film is additionally *offered* a dimmed immersive space. Not a volume: a
/// volume is for bounded three-dimensional content that is walked around and looked into, and a
/// flat film in one gains nothing while losing the ability to be scaled past the volume's own
/// bounds -- a film is a rectangle, and a rectangle wants a window or a screen, not a box. And not
/// an immersive space by default: taking somebody's room away without being asked is the wrong
/// default for a person half-watching something with a cup of tea, and it is exactly the kind of
/// decision that should be the viewer's. So: a window that grows, and an offer.
///
/// **What is built here and what is not.** The window and its controls are in this file. The
/// immersive space is *not* built, and that is deliberate rather than unfinished: an
/// `ImmersiveSpace` cannot be laid out, drawn, entered or left by anything on this machine -- there
/// is no visionOS simulator and no device -- so shipping one would mean shipping a screen that has
/// never been drawn anywhere, with no way to find out. The README carries it as the first thing a
/// device has to settle. What this file does is leave the seam where it goes.
///
/// ## Why every control here is a discrete press
///
/// There is no scrub-by-drag. That is an accessibility decision and it is the reason the bar below
/// is a readout rather than a slider. A drag needs a pinch held while the hand moves, and the
/// people most likely to be using this platform's other input methods are the people least able to
/// do that: Dwell Control activates a target by resting on it and cannot hold-and-move at all, and
/// Pointer Control aims with a head or a wrist, where a held drag is a tremor away from a seek to
/// the wrong place. Both exist because not everyone can pinch reliably or aim their eyes.
///
/// So moving through a film is done with presses: Start Over, and the next episode. Ten-second
/// steps belong here too and are **not** built, because they would need words and `strings/` has
/// no key for them -- `icon_back_10` and `icon_forward_10` are in the assets with nothing to call
/// them. Inventing English in Swift is the one thing this family's `Says.swift` refuses. The two
/// keys that would unblock it are named in the report.
///
/// Everything below is a plain `Button`, which is the other half of the same decision: a standard
/// control is driven by VoiceOver's activate, by Dwell, by Pointer Control and by a hardware
/// keyboard without this file knowing any of them exist. A custom gesture recogniser would have
/// worked for eye-and-pinch and for nothing else.

/// The picture of what plays, from the player port. Nothing here knows what decodes it.
#if canImport(UIKit)
private struct Picture: UIViewRepresentable {
    let player: Player

    func makeUIView(context: Context) -> UIView {
        player.picture(context) as? UIView ?? UIView()
    }

    func updateUIView(_ view: UIView, context: Context) {}
}
#else
private struct Picture: SwiftUI.View {
    let player: Player
    var body: some SwiftUI.View { Color.black }
}
#endif

/// A time as a clock reads it, in the interface language's digits.
func clock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

/// How far through the film it is: drawn as a bar, and said as one control's value.
///
/// The bar carries no height of its own, and that is the result of a mutation rather than an
/// oversight. It had `.frame(height: Reach.target)` on the reader below; removing that on
/// 2026-11-16 made no test fail, which asked the question the method exists for -- dead line, or
/// blind test? It was the dead line. `reachable` already forces the whole control to the minimum
/// and a `GeometryReader` fills what it is given, so the line restated the minimum in a second
/// place. The same redundancy was removed from the navigation bar's tabs and icons earlier, for the
/// same reason: the minimum has one home (`app/Reach.swift`), and a second copy is a number that
/// can drift from the one that matters.
///
/// Named `PositionBar` and not `Progress` so it cannot be confused with the thin bar drawn inside a
/// tile in `browse/Rows.swift`, which means a different thing in a different place.
///
/// The bar is the one thing on a player a person listening cannot read any other way -- the two
/// clocks are text, and the bar between them holds the whole of the information and says nothing.
/// So it is one element, named by what pressing it does and valued by where the film is, with both
/// words from `strings/`. The same split the television's player makes, for the same reason.
struct PositionBar: SwiftUI.View {
    let words: [String: String]
    let atMs: Int64
    let lengthMs: Int64
    let playing: Bool
    let flip: () -> Void

    var body: some SwiftUI.View {
        let share = lengthMs > 0 ? min(1, max(0, CGFloat(atMs) / CGFloat(lengthMs))) : 0
        let said = lengthMs > 0
            ? (words["say.position"] ?? "").fill("at", clock(atMs)).fill("length", clock(lengthMs))
            : clock(atMs)
        return Button(action: flip) {
            HStack(spacing: 12) {
                Text(clock(atMs)).brand(13, 600).foregroundStyle(InkSoft).monospacedDigit()
                GeometryReader { space in
                    ZStack(alignment: .leading) {
                        Capsule().fill(InkSoft.opacity(0.35))
                        Capsule().fill(Accent).frame(width: space.size.width * share)
                    }
                    .frame(height: 6)
                    .frame(maxHeight: .infinity)
                }
                Text(lengthMs > 0 ? clock(lengthMs) : "").brand(13, 600).foregroundStyle(InkSoft).monospacedDigit()
            }
        }
        .buttonStyle(.plain)
        .reachable(
            says: words[playing ? "say.pause" : "common.play"] ?? "",
            state: said,
            corner: Round.field
        )
    }
}

/// The player: the picture, and the discrete presses that drive it via the core (`shell.act`).
public struct Watch: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    @State private var showTracks = false
    @State private var showSpeed = false
    @State private var subtitleStyle = SubtitleStyleConfig.standard

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some SwiftUI.View {
        let words = seen.words
        let play = seen.play
        let playing = play?.state == .playing
        let ratePercent = currentRatePercent(for: play)
        let activeSidecar = activeSidecarFileId(for: play)
        let activeSidecarLang = activeSidecarLanguage(for: play)?.lang
        return ZStack {
            Picture(player: shell.player)
                .accessibilityHidden(true)

            SidecarSubtitleOverlay(
                shell: shell,
                fileId: activeSidecar,
                languageCode: activeSidecarLang,
                positionMs: seen.positionMs,
                bottomPadding: 150,
                fontSize: 22,
                style: subtitleStyle
            )

            if play?.state == .resolving || play?.state == .starting || play?.state == .stalled {
                ProgressView().tint(.white)
            } else if play?.state == .failed {
                VStack(spacing: 16) {
                    Text(seen.notice ?? (words["error.no_source"] ?? ""))
                        .brand(18, 600)
                        .foregroundStyle(Ink)
                    HStack(spacing: 14) {
                        Button { leave() } label: {
                            WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)

                        Button {
                            if let play, play.hasTitle {
                                shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
                            } else {
                                shell.retry()
                            }
                        } label: {
                            WordButton(word: words["problem.retry"] ?? words["error.try_again"] ?? "", icon: "icon_restart", dark: true)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                }
                .padding(24)
                .plate(Round.panel)
                .forward(Depth.panel)
            } else if play?.stillAsking == true {
                VStack(spacing: 16) {
                    Text(words["player.still"] ?? "")
                        .brand(20, 700)
                        .foregroundStyle(Ink)
                    HStack(spacing: 14) {
                        Button { leave() } label: {
                            WordButton(word: words["player.still.no"] ?? "", icon: "icon_back", dark: false)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)

                        Button {
                            if let play, play.hasNextEpisode, play.hasTitle {
                                let next = play.nextEpisode
                                let path = play.title.rawValue.replacingOccurrences(of: ":", with: "/")
                                shell.swap("\(Address.watch)\(path)/\(next.season)/\(next.episode)")
                            } else {
                                shell.act(.unpause(ActionUnpause()))
                            }
                        } label: {
                            WordButton(word: words["player.still.yes"] ?? "", icon: "icon_play", dark: true)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                }
                .padding(24)
                .plate(Round.panel)
                .forward(Depth.panel)
            }

            VStack {
                Spacer(minLength: 0)
                if let skip = activeSkipWindow, skip.hasSeekToMs {
                    HStack {
                        Spacer()
                        Button {
                            shell.act(.seek(ActionSeek(toMs: Int(skip.seekToMs))))
                        } label: {
                            WordButton(word: words[skip.kind == .recap ? "player.skip_recap" : "player.skip_intro"] ?? "", icon: "icon_next", dark: true)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                    .padding(.horizontal, 24)
                }
                if showSpeed {
                    speedPanel(words, ratePercent: ratePercent)
                        .padding(20)
                        .plate(Round.panel)
                        .forward(Depth.panel)
                        .padding(.horizontal, 24)
                }
                if showTracks {
                    tracksPanel(words)
                        .padding(20)
                        .plate(Round.panel)
                        .forward(Depth.panel)
                        .padding(.horizontal, 24)
                }
                controls(words, playing: playing, ratePercent: ratePercent)
                    .padding(20)
                    .plate(Round.panel)
                    .forward(Depth.controls)
                    .padding(24)
            }
        }
        .task {
            if let raw = await shell.read("/v1/profiles/me/settings"),
               let prefs = try? ProfileSettings(serializedBytes: raw) {
                let style = SubtitleStyleConfig(from: prefs.subtitleStyle)
                subtitleStyle = style
                shell.player.wordsLook(size: style.sizeIndex, color: style.colorHex, background: style.background)
            }
        }
    }

    private func leave() {
        shell.act(.stop(ActionStop()))
        shell.back()
    }

    private var activeSkipWindow: TimeWindow? {
        let pos = UInt64(max(0, seen.positionMs))
        return seen.play?.windows.first { w in
            (w.kind == .intro || w.kind == .recap) && w.hasSeekToMs && pos >= w.startMs && pos < w.endMs
        }
    }

    private func controls(_ words: [String: String], playing: Bool, ratePercent: UInt32) -> some SwiftUI.View {
        VStack(spacing: 14) {
            PositionBar(
                words: words, atMs: seen.positionMs, lengthMs: seen.lengthMs, playing: playing,
                flip: { flip(playing: playing) }
            )
            HStack(spacing: 12) {
                Button { leave() } label: {
                    WordButton(word: words["player.back"] ?? "", icon: "icon_back", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button { shell.act(.seek(ActionSeek(toMs: 0))) } label: {
                    WordButton(word: words["player.restart"] ?? "", icon: "icon_restart", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button {
                    let target = max(0, Int(seen.positionMs) - 10_000)
                    shell.act(.seek(ActionSeek(toMs: target)))
                } label: {
                    WordButton(word: words["player.back_10"] ?? "", icon: "icon_back_10", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button { flip(playing: playing) } label: {
                    WordButton(
                        word: words[playing ? "say.pause" : "common.play"] ?? "",
                        icon: playing ? "icon_pause" : "icon_play",
                        dark: true
                    )
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button {
                    let raw = Int(seen.positionMs) + 10_000
                    let target = seen.lengthMs > 0 ? min(Int(seen.lengthMs), raw) : raw
                    shell.act(.seek(ActionSeek(toMs: target)))
                } label: {
                    WordButton(word: words["player.forward_10"] ?? "", icon: "icon_forward_10", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)

                Button {
                    showSpeed.toggle()
                    if showSpeed { showTracks = false }
                } label: {
                    Text(playbackRateLabel(ratePercent))
                        .brand(15, 700)
                        .foregroundStyle(Ink)
                        .padding(.horizontal, 16)
                        .frame(minHeight: 44)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Round.field))
                }
                .buttonStyle(.plain)
                .reachable(
                    says: words["player.speed"] ?? "",
                    state: playbackRateLabel(ratePercent),
                    corner: Round.field
                )

                Button {
                    showTracks.toggle()
                    if showTracks { showSpeed = false }
                } label: {
                    WordButton(word: words["player.subtitles"] ?? "", icon: "icon_subtitles", dark: false)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }
        }
    }

    private func speedPanel(_ words: [String: String], ratePercent: UInt32) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text(words["player.speed"] ?? "").brand(16, 700).foregroundStyle(Ink)
                Spacer()
                Button { showSpeed = false } label: {
                    Text(words["common.done"] ?? "").brand(14, 700).foregroundStyle(Ink)
                }
                .buttonStyle(.plain)
                .reachable(corner: Round.field)
            }

            HStack(spacing: 12) {
                ForEach(playbackRates, id: \.self) { value in
                    let active = ratePercent == value
                    Button {
                        shell.act(.setRate(ActionSetRate(percent: value)))
                        showSpeed = false
                    } label: {
                        WordButton(
                            word: playbackRateLabel(value),
                            icon: active ? "icon_check" : "icon_play",
                            dark: active
                        )
                    }
                    .buttonStyle(.plain)
                    .reachable(
                        says: playbackRateLabel(value),
                        state: active ? (words["say.chosen"] ?? "") : "",
                        corner: Round.field
                    )
                }
            }
        }
    }

    private func tracksPanel(_ words: [String: String]) -> some SwiftUI.View {
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let sidecars = sidecarLanguages(for: seen.play)
        let hasSelectedText = activeSidecar != nil || seen.text.contains(where: \.selected)
        let cols = [GridItem(.adaptive(minimum: 150, maximum: 240), spacing: 12)]

        return ScrollView(.vertical, showsIndicators: true) {
            VStack(alignment: .leading, spacing: 14) {
                HStack {
                    Text(words["player.audio"] ?? "").brand(16, 700).foregroundStyle(Ink)
                    Spacer()
                    Button { showTracks = false } label: {
                        Text(words["common.done"] ?? "").brand(14, 700).foregroundStyle(Ink)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)
                }

                LazyVGrid(columns: cols, alignment: .leading, spacing: 12) {
                    ForEach(seen.audio, id: \.id) { track in
                        Button {
                            shell.act(.selectAudio(ActionSelectAudio(track: track.id)))
                        } label: {
                            WordButton(word: track.hasLabel ? track.label : (track.hasLang ? track.lang : track.id), icon: track.selected ? "icon_check" : "icon_speaker", dark: track.selected)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                }

                Text(words["player.subtitles"] ?? "").brand(16, 700).foregroundStyle(Ink)
                LazyVGrid(columns: cols, alignment: .leading, spacing: 12) {
                    Button {
                        shell.act(.selectText(ActionSelectText(track: nil)))
                    } label: {
                        WordButton(word: words["player.subtitles_off"] ?? "", icon: !hasSelectedText ? "icon_check" : "icon_subtitles", dark: !hasSelectedText)
                    }
                    .buttonStyle(.plain)
                    .reachable(corner: Round.field)

                    ForEach(seen.text, id: \.id) { track in
                        let active = activeSidecar == nil && track.selected
                        Button {
                            shell.act(.selectText(ActionSelectText(track: track.id)))
                        } label: {
                            WordButton(word: track.hasLabel ? track.label : (track.hasLang ? track.lang : track.id), icon: active ? "icon_check" : "icon_subtitles", dark: active)
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }

                    ForEach(sidecars, id: \.lang) { language in
                        if let firstFile = language.files.first {
                            let active = activeSidecar != nil && language.files.contains { $0.id == activeSidecar }
                            Button {
                                shell.act(.selectText(ActionSelectText(track: firstFile.id)))
                            } label: {
                                WordButton(
                                    word: language.label.isEmpty ? language.lang : language.label,
                                    icon: active ? "icon_check" : "icon_subtitles",
                                    dark: active
                                )
                            }
                            .buttonStyle(.plain)
                            .reachable(corner: Round.field)
                        }
                    }

                    if activeSidecarHasMultipleFiles(for: seen.play) {
                        Button {
                            shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                        } label: {
                            WordButton(
                                word: words["player.next_subtitle"] ?? "",
                                icon: "icon_subtitles",
                                dark: false
                            )
                        }
                        .buttonStyle(.plain)
                        .reachable(corner: Round.field)
                    }
                }
            }
        }
        .frame(maxHeight: 280)
    }

    private func flip(playing: Bool) {
        shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
    }
}
