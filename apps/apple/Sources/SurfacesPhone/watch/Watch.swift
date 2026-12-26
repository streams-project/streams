import Contract
import Ports
import SwiftUI
import UIKit

private struct AirPlayPicker: UIViewRepresentable {
    let player: Player

    func makeUIView(context: Context) -> UIView {
        player.airPlayPicker() as? UIView ?? UIView()
    }

    func updateUIView(_ uiView: UIView, context: Context) {}
}

private let controlsFor = 3.0
private let endedWait = 0.8
let phoneSeekStepMs: Int64 = 10_000

private let watchShade = LinearGradient(
    stops: [
        .init(color: .black.opacity(0.6), location: 0),
        .init(color: .clear, location: 0.28),
        .init(color: .clear, location: 0.58),
        .init(color: .black.opacity(0.75), location: 1),
    ],
    startPoint: .top,
    endPoint: .bottom
)

func phoneClock(_ ms: Int64) -> String {
    let seconds = max(0, ms / 1000)
    if seconds >= 3600 {
        return number(String(format: "%d:%02d:%02d", seconds / 3600, seconds / 60 % 60, seconds % 60))
    }
    return number(String(format: "%d:%02d", seconds / 60 % 60, seconds % 60))
}

func seekBackTarget(_ positionMs: Int64) -> Int {
    Int(max(0, positionMs - phoneSeekStepMs))
}

func seekForwardTarget(_ positionMs: Int64, lengthMs: Int64) -> Int {
    let raw = positionMs + phoneSeekStepMs
    return lengthMs > 0 ? Int(min(raw, lengthMs)) : Int(max(0, raw))
}

enum PhoneSkipTarget: Equatable {
    case seek(Int)
    case next(String)
}

struct PhoneSkipOffer: Equatable {
    let labelKey: String
    let target: PhoneSkipTarget
}

func activeWindow(in windows: [TimeWindow]?, at positionMs: Int64, kinds: Set<WindowKind>) -> TimeWindow? {
    windows?.first { kinds.contains($0.kind) && positionMs >= Int64($0.startMs) && positionMs < Int64($0.endMs) }
}

func activeSkipOffer(play: PlayView?, positionMs: Int64) -> PhoneSkipOffer? {
    guard let play, play.state != .failed, play.stillAsking != true else { return nil }
    if let part = activeWindow(in: play.windows, at: positionMs, kinds: [.intro, .recap]) {
        let key = part.kind == .intro ? "player.skip_intro" : "player.skip_recap"
        return PhoneSkipOffer(labelKey: key, target: .seek(Int(part.hasSeekToMs ? part.seekToMs : part.endMs)))
    }
    guard let episode = play.hasNextEpisode ? play.nextEpisode : nil,
          activeWindow(in: play.windows, at: positionMs, kinds: [.credits]) != nil else {
        return nil
    }
    let path = play.title.rawValue.replacingOccurrences(of: ":", with: "/")
    return PhoneSkipOffer(
        labelKey: "player.next",
        target: .next("\(Address.watch)\(path)/\(episode.season)/\(episode.episode)")
    )
}

func uniqueTracks(_ tracks: [Track]) -> [Track] {
    var order: [String] = []
    var groups: [String: [Track]] = [:]
    for track in tracks {
        let key = track.hasLang ? track.lang : track.id
        if groups[key] == nil { order.append(key) }
        groups[key, default: []].append(track)
    }
    return order.compactMap { key in
        groups[key].flatMap { same in same.first { $0.selected == true } ?? same.first }
    }
}

func phoneTrackName(_ track: Track, _ language: String) -> String {
    let locale = language.isEmpty ? "en" : language
    if let lang = track.hasLang ? track.lang : nil,
       let word = Locale(identifier: locale).localizedString(forLanguageCode: lang),
       !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    if let label = track.hasLabel ? track.label : nil, !label.isEmpty { return label }
    return track.id
}

@MainActor
func positionWords(_ seen: Seen, at ms: Int64) -> String {
    seen.lengthMs > 0
        ? seen.say("say.position")
            .fill("at", phoneClock(ms))
            .fill("length", phoneClock(seen.lengthMs))
        : phoneClock(ms)
}

/// The picture of what plays, from the player port.
private struct Picture: UIViewRepresentable {
    let shell: Shell

    func makeUIView(context: Context) -> UIView {
        shell.player.picture(context) as? UIView ?? UIView()
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

private struct HideWhen: ViewModifier {
    let hidden: Bool

    @ViewBuilder
    func body(content: Content) -> some View {
        if hidden {
            content.accessibilityHidden(true)
        } else {
            content
        }
    }
}

/// Interactive timeline scrubber; `Slider` is unavailable on tvOS while `Package.swift` builds all targets for `.tvOS`.
private struct WatchScrubber: View {
    let shell: Shell
    let seen: Seen
    @Binding var woke: Int
    @Binding var dragging: Bool
    @Binding var scrubMs: Double
    let position: String

    var body: some View {
        #if os(tvOS)
        EmptyView()
        #else
        Slider(
            value: Binding(
                get: {
                    let upper = max(Double(seen.lengthMs), 0)
                    return dragging ? min(max(scrubMs, 0), max(upper, 1)) : min(max(Double(seen.positionMs), 0), max(upper, 1))
                },
                set: { newValue in
                    scrubMs = newValue
                    if !dragging {
                        shell.act(.seek(ActionSeek(toMs: max(0, Int(newValue.rounded())))))
                    }
                }
            ),
            in: 0...max(Double(seen.lengthMs), 1),
            onEditingChanged: { editing in
                woke += 1
                dragging = editing
                if editing {
                    scrubMs = min(max(Double(seen.positionMs), 0), max(Double(seen.lengthMs), 1))
                } else {
                    shell.act(.seek(ActionSeek(toMs: max(0, Int(scrubMs.rounded())))))
                }
            }
        )
        .tint(Accent)
        .disabled(seen.lengthMs <= 0)
        .accessibilityRepresentation {
            Color.clear
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(position)
                .accessibilityValue(position)
                .accessibilityAdjustableAction { direction in
                    guard seen.lengthMs > 0 else { return }
                    woke += 1
                    let target = direction == .increment
                        ? seekForwardTarget(seen.positionMs, lengthMs: seen.lengthMs)
                        : seekBackTarget(seen.positionMs)
                    shell.act(.seek(ActionSeek(toMs: target)))
                }
        }
        #endif
    }
}

private extension View {
    @ViewBuilder
    func buttonSays(_ label: String) -> some View {
        if label.isEmpty {
            self
        } else {
            accessibilityLabel(label)
        }
    }
}

private struct SheetCross: View {
    var body: some View {
        Canvas { context, size in
            let stroke = StrokeStyle(lineWidth: 2, lineCap: .round)
            context.stroke(Path { p in
                p.move(to: CGPoint(x: 4, y: 4))
                p.addLine(to: CGPoint(x: size.width - 4, y: size.height - 4))
                p.move(to: CGPoint(x: 4, y: size.height - 4))
                p.addLine(to: CGPoint(x: size.width - 4, y: 4))
            }, with: .color(.white), style: stroke)
        }
        .frame(width: 16, height: 16)
    }
}

private struct TrackOptionRow: View {
    let title: String
    let chosen: Bool
    let chosenWord: String
    let select: () -> Void

    var body: some View {
        Button(action: select) {
            HStack(spacing: 10) {
                Icon("icon_check", 18, tint: .white)
                    .opacity(chosen ? 1 : 0)
                Text(title)
                    .brand(15, chosen ? 700 : 400)
                    .foregroundStyle(chosen ? .white : Muted)
                Spacer()
            }
            .padding(.horizontal, 12)
            .frame(height: 44)
            .background(chosen ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: Corner.field))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .saysItsWords(state: chosen ? chosenWord : "", on: chosen)
    }
}

/// Audio and subtitle options rendered flat so accessibility readers and tests can inspect every row.
struct WatchTrackLists: View {
    let shell: Shell
    let seen: Seen
    let onPick: () -> Void

    var body: some View {
        let sounds = uniqueTracks(seen.audio)
        let lines = uniqueTracks(seen.text)
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let sidecars = sidecarLanguages(for: seen.play)
        let hasSelectedLine = activeSidecar != nil || lines.contains { $0.selected == true }

        VStack(alignment: .leading, spacing: 20) {
            if !sounds.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text(seen.say("player.audio"))
                        .brand(16, 700)
                        .foregroundStyle(.white)
                        .accessibilityAddTraits(.isHeader)

                    ForEach(sounds, id: \.id) { sound in
                        let chosen = sound.selected == true
                        TrackOptionRow(
                            title: phoneTrackName(sound, seen.language),
                            chosen: chosen,
                            chosenWord: seen.say("say.chosen")
                        ) {
                            shell.act(.selectAudio(ActionSelectAudio(track: sound.id)))
                            onPick()
                        }
                    }
                }
            }

            VStack(alignment: .leading, spacing: 8) {
                Text(seen.say("player.subtitles"))
                    .brand(16, 700)
                    .foregroundStyle(.white)
                    .accessibilityAddTraits(.isHeader)

                TrackOptionRow(
                    title: seen.say("player.subtitles_off"),
                    chosen: !hasSelectedLine,
                    chosenWord: seen.say("say.chosen")
                ) {
                    shell.act(.selectText(ActionSelectText(track: nil)))
                    onPick()
                }

                ForEach(lines, id: \.id) { line in
                    let chosen = activeSidecar == nil && line.selected == true
                    TrackOptionRow(
                        title: phoneTrackName(line, seen.language),
                        chosen: chosen,
                        chosenWord: seen.say("say.chosen")
                    ) {
                        shell.act(.selectText(ActionSelectText(track: line.id)))
                        onPick()
                    }
                }

                ForEach(sidecars, id: \.lang) { language in
                    if let firstFile = language.files.first {
                        let chosen = activeSidecar != nil && language.files.contains { $0.id == activeSidecar }
                        TrackOptionRow(
                            title: language.label.isEmpty ? language.lang : language.label,
                            chosen: chosen,
                            chosenWord: seen.say("say.chosen")
                        ) {
                            shell.act(.selectText(ActionSelectText(track: firstFile.id)))
                            onPick()
                        }
                    }
                }

                if activeSidecarHasMultipleFiles(for: seen.play) {
                    Button {
                        shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                    } label: {
                        Text(seen.say("player.next_subtitle"))
                            .brand(14, 700)
                            .foregroundStyle(Accent)
                            .padding(.horizontal, 12)
                            .frame(height: 40, alignment: .leading)
                    }
                    .buttonStyle(.plain)
                    .saysItsWords()
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct WatchTrackSheet: View {
    let shell: Shell
    let seen: Seen
    let onDismiss: () -> Void

    var body: some View {
        ZStack(alignment: .bottom) {
            Color.black.opacity(0.65)
                .ignoresSafeArea()
                .contentShape(Rectangle())
                .onTapGesture(perform: onDismiss)
                .decoration()

            VStack(spacing: 0) {
                HStack {
                    Spacer()
                    Button(action: onDismiss) {
                        SheetCross()
                            .decoration()
                            .frame(width: 44, height: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .buttonSays(seen.say("say.close"))
                }
                .padding(.horizontal, 12)
                .padding(.top, 8)

                ScrollView(.vertical, showsIndicators: false) {
                    WatchTrackLists(shell: shell, seen: seen, onPick: onDismiss)
                        .padding(.horizontal, 20)
                        .padding(.bottom, 24)
                }
                .frame(maxHeight: 380)
            }
            .frame(maxWidth: .infinity)
            .background(Plate, in: RoundedRectangle(cornerRadius: Corner.panel))
            .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.12), lineWidth: 1))
            .padding(.horizontal, 12)
            .padding(.bottom, 12)
        }
    }
}

/// The picture and its interactive transport, scrubber, skip window, lock, and track controls.
public struct Watch: View {
    let shell: Shell
    let seen: Seen
    @State private var woke = 1
    @State private var shown = true
    @State private var locked = false
    @State private var trackSheetOpen = false
    @State private var dragging = false
    @State private var scrubMs: Double = 0
    @State private var detail: TitleDetail?
    @State private var kept: ProfileSettings?

    public init(shell: Shell, seen: Seen) {
        self.shell = shell
        self.seen = seen
    }

    public var body: some View {
        let play = seen.play
        let playing = play?.state == .playing
        let failed = play?.state == .failed
        let asking = play?.stillAsking == true
        let displayMs = dragging ? Int64(scrubMs.rounded()) : seen.positionMs
        let position = positionWords(seen, at: displayMs)
        let skipOffer = activeSkipOffer(play: play, positionMs: seen.positionMs)
        let ratePercent = currentRatePercent(for: play)
        let activeSidecar = activeSidecarFileId(for: play)
        let activeSidecarLang = activeSidecarLanguage(for: play)?.lang
        let hasMultipleSidecars = activeSidecarHasMultipleFiles(for: play)
        let subtitleStyle = SubtitleStyleConfig(from: kept?.subtitleStyle)

        func toggle() {
            shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
        }

        func leave() {
            shell.act(.stop(ActionStop()))
            shell.back()
        }

        func runSkip(_ offer: PhoneSkipOffer) {
            woke += 1
            switch offer.target {
            case .seek(let toMs):
                shell.act(.seek(ActionSeek(toMs: toMs)))
            case .next(let address):
                shell.swap(address)
            }
        }

        return ZStack {
            Color.black.ignoresSafeArea()
            Picture(shell: shell).decoration()

            SidecarSubtitleOverlay(
                shell: shell,
                fileId: activeSidecar,
                languageCode: activeSidecarLang,
                positionMs: seen.positionMs,
                bottomPadding: skipOffer != nil ? (shown ? 202 : 92) : (shown ? 150 : 36),
                fontSize: 18,
                style: subtitleStyle
            )

            if !failed && !asking {
                let backdropLabel = locked ? seen.say("player.unlock") : seen.say(playing ? "say.pause" : "common.play")
                Color.clear
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        shown.toggle()
                        if shown { woke += 1 }
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(backdropLabel)
                    .accessibilityValue(locked ? "" : position)
                    .accessibilityAddTraits(.isButton)
                    .accessibilityAction {
                        if locked {
                            shown = true
                            woke += 1
                        } else {
                            woke += 1
                            toggle()
                        }
                    }
                    .accessibilityHidden(shown || trackSheetOpen || backdropLabel.isEmpty)
            }

            switch play?.state {
            case nil, .resolving?, .starting?, .stalled?, .switching?:
                let loadingWord = seen.say("say.loading")
                ProgressView()
                    .progressViewStyle(.circular)
                    .tint(.white)
                    .scaleEffect(1.5)
                    .accessibilityLabel(loadingWord)
                    .modifier(HideWhen(hidden: loadingWord.isEmpty))
            default:
                EmptyView()
            }

            if failed {
                VStack {
                    HStack {
                        Button(action: leave) {
                            Icon("icon_back", 24, tint: .white)
                                .frame(width: 44, height: 44)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .buttonSays(seen.say("player.back"))
                        Spacer()
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 12)
                    Spacer()
                    VStack(spacing: 16) {
                        Text(seen.notice ?? seen.say("error.no_source"))
                            .brand(16, 600)
                            .foregroundStyle(.white)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 24)
                        if !seen.say("problem.retry").isEmpty {
                            Button {
                                if let play, play.hasTitle {
                                    shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
                                } else {
                                    shell.retry()
                                }
                            } label: {
                                Text(seen.say("problem.retry"))
                                    .brand(15, 700)
                                    .foregroundStyle(Back)
                                    .padding(.horizontal, 24)
                                    .frame(height: 44)
                                    .background(Color.white, in: RoundedRectangle(cornerRadius: min(Corner.button, 22)))
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }
                    }
                    Spacer()
                }
            } else if asking {
                ZStack {
                    Color.black.opacity(0.8).ignoresSafeArea()
                    VStack(spacing: 16) {
                        Text(seen.say("player.still"))
                            .brand(20, 700)
                            .foregroundStyle(.white)
                            .multilineTextAlignment(.center)
                            .accessibilityAddTraits(.isHeader)

                        Button {
                            if let play, play.hasNextEpisode, case let episode = play.nextEpisode {
                                let path = play.title.rawValue.replacingOccurrences(of: ":", with: "/")
                                shell.swap("\(Address.watch)\(path)/\(episode.season)/\(episode.episode)")
                            } else {
                                shell.act(.unpause(ActionUnpause()))
                            }
                        } label: {
                            Text(seen.say("player.still.yes"))
                                .brand(15, 700)
                                .foregroundStyle(.black)
                                .padding(.horizontal, 24)
                                .frame(height: 44)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: min(Corner.button, 22)))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()

                        Button(action: leave) {
                            Text(seen.say("player.still.no"))
                                .brand(15, 600)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 24)
                                .frame(height: 44)
                                .background(Raised, in: RoundedRectangle(cornerRadius: min(Corner.button, 22)))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                    }
                    .padding(24)
                }
            } else if locked {
                if shown {
                    VStack {
                        Spacer()
                        Button {
                            locked = false
                            shown = true
                            woke += 1
                        } label: {
                            HStack(spacing: 8) {
                                Icon("icon_locked", 18, tint: .white)
                                Text(seen.say("player.unlock"))
                                    .brand(14, 700)
                                    .foregroundStyle(.white)
                            }
                            .padding(.horizontal, 18)
                            .frame(height: 44)
                            .background(Color.black.opacity(0.75), in: RoundedRectangle(cornerRadius: min(Corner.button, 22)))
                            .overlay(RoundedRectangle(cornerRadius: min(Corner.button, 22)).stroke(Color.white.opacity(0.35), lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                        .saysItsWords()
                        .padding(.bottom, 28)
                    }
                }
            } else {
                ZStack {
                    if shown {
                        watchShade.ignoresSafeArea().allowsHitTesting(false)
                    }

                    VStack(spacing: 0) {
                        if shown {
                            HStack(spacing: 10) {
                                Button(action: leave) {
                                    Icon("icon_back", 24, tint: .white)
                                        .frame(width: 44, height: 44)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .buttonSays(seen.say("player.back"))

                                if let titleName = detail?.name, !titleName.isEmpty {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(titleName)
                                            .brand(16, 700)
                                            .foregroundStyle(.white)
                                            .lineLimit(1)
                                        if let episode = play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                                            Text("S\(episode.season): E\(episode.episode)")
                                                .brand(12, 400)
                                                .foregroundStyle(.white.opacity(0.75))
                                        }
                                    }
                                    .accessibilityElement(children: .combine)
                                    .accessibilityAddTraits(.isHeader)
                                }

                                Spacer()
                            }
                            .padding(.horizontal, 16)
                            .padding(.top, 12)
                        }

                        Spacer()

                        if shown {
                            HStack(spacing: 40) {
                                Button {
                                    woke += 1
                                    shell.act(.seek(ActionSeek(toMs: seekBackTarget(seen.positionMs))))
                                } label: {
                                    Icon("icon_back_10", 30, tint: .white)
                                        .frame(width: 56, height: 56)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .buttonSays(seen.say("player.back_10"))

                                Button {
                                    woke += 1
                                    toggle()
                                } label: {
                                    Icon(playing ? "icon_pause" : "icon_play", 38, tint: .white)
                                        .frame(width: 68, height: 68)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .buttonSays(seen.say(playing ? "say.pause" : "common.play"))

                                Button {
                                    woke += 1
                                    shell.act(.seek(ActionSeek(toMs: seekForwardTarget(seen.positionMs, lengthMs: seen.lengthMs))))
                                } label: {
                                    Icon("icon_forward_10", 30, tint: .white)
                                        .frame(width: 56, height: 56)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .buttonSays(seen.say("player.forward_10"))
                            }
                        }

                        Spacer()

                        VStack(spacing: 12) {
                            if let offer = skipOffer, !seen.say(offer.labelKey).isEmpty {
                                HStack {
                                    Spacer()
                                    Button {
                                        runSkip(offer)
                                    } label: {
                                        Text(seen.say(offer.labelKey))
                                            .brand(14, 700)
                                            .foregroundStyle(.black)
                                            .padding(.horizontal, 18)
                                            .frame(height: 40)
                                            .background(Color.white, in: RoundedRectangle(cornerRadius: min(Corner.button, 20)))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords()
                                }
                            }

                            if shown {
                                HStack(spacing: 10) {
                                    Text(phoneClock(displayMs))
                                        .brand(13, 500)
                                        .foregroundStyle(.white)
                                        .monospacedDigit()
                                        .decoration()

                                    WatchScrubber(
                                        shell: shell,
                                        seen: seen,
                                        woke: $woke,
                                        dragging: $dragging,
                                        scrubMs: $scrubMs,
                                        position: position
                                    )

                                    Text(phoneClock(seen.lengthMs))
                                        .brand(13, 500)
                                        .foregroundStyle(.white.opacity(0.8))
                                        .monospacedDigit()
                                        .decoration()
                                }

                                VStack(spacing: 8) {
                                    if hasMultipleSidecars {
                                        HStack {
                                            Spacer()
                                            Button {
                                                woke += 1
                                                shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                                            } label: {
                                                Text(seen.say("player.next_subtitle"))
                                                    .brand(12, 600)
                                                    .foregroundStyle(.white)
                                                    .lineLimit(1)
                                                    .padding(.horizontal, 12)
                                                    .frame(height: 34)
                                                    .background(Raised.opacity(0.88), in: RoundedRectangle(cornerRadius: min(Corner.button, 12)))
                                            }
                                            .buttonStyle(.plain)
                                            .saysItsWords()
                                            Spacer()
                                        }
                                    }

                                    HStack(spacing: 8) {
                                        Button {
                                            locked = true
                                            shown = true
                                            woke += 1
                                        } label: {
                                            HStack(spacing: 5) {
                                                Icon("icon_lock_open", 18, tint: .white)
                                                Text(seen.say("player.lock"))
                                                    .brand(12, 600)
                                                    .foregroundStyle(.white)
                                                    .lineLimit(1)
                                                    .minimumScaleFactor(0.75)
                                            }
                                            .padding(.horizontal, 8)
                                            .frame(height: 40)
                                            .contentShape(Rectangle())
                                        }
                                        .buttonStyle(.plain)
                                        .saysItsWords()

                                        Menu {
                                            ForEach(playbackRates, id: \.self) { value in
                                                Button {
                                                    woke += 1
                                                    shell.act(.setRate(ActionSetRate(percent: value)))
                                                } label: {
                                                    if ratePercent == value {
                                                        Label(playbackRateLabel(value), systemImage: "checkmark")
                                                    } else {
                                                        Text(playbackRateLabel(value))
                                                    }
                                                }
                                            }
                                        } label: {
                                            Text(playbackRateLabel(ratePercent))
                                                .brand(12, 700)
                                                .foregroundStyle(.white)
                                                .fixedSize()
                                                .padding(.horizontal, 10)
                                                .frame(height: 36)
                                                .background(Raised.opacity(0.85), in: RoundedRectangle(cornerRadius: min(Corner.button, 12)))
                                        }
                                        .accessibilityLabel(seen.say("player.speed"))
                                        .accessibilityValue(playbackRateLabel(ratePercent))

                                        Button {
                                            woke += 1
                                            trackSheetOpen = true
                                        } label: {
                                            HStack(spacing: 5) {
                                                Icon("icon_subtitles", 18, tint: .white)
                                                Text(seen.say("player.subtitles"))
                                                    .brand(12, 600)
                                                    .foregroundStyle(.white)
                                                    .lineLimit(1)
                                                    .minimumScaleFactor(0.75)
                                            }
                                            .padding(.horizontal, 8)
                                            .frame(height: 40)
                                            .contentShape(Rectangle())
                                        }
                                        .buttonStyle(.plain)
                                        .buttonSays(sayBoth(seen.say("player.audio"), seen.say("player.subtitles")))

                                        if shell.player.isPictureInPictureSupported {
                                            Button {
                                                woke += 1
                                                shell.player.togglePictureInPicture()
                                            } label: {
                                                Image(systemName: shell.player.isPictureInPictureActive ? "pip.exit" : "pip.enter")
                                                    .font(.system(size: 16, weight: .semibold))
                                                    .foregroundStyle(.white)
                                                    .frame(width: 38, height: 38)
                                                    .contentShape(Rectangle())
                                            }
                                            .buttonStyle(.plain)
                                            .buttonSays(seen.say("player.pip"))
                                        }

                                        AirPlayPicker(player: shell.player)
                                            .frame(width: 34, height: 34)
                                            .accessibilityLabel(seen.say("player.cast"))
                                    }
                                }
                            }
                        }
                        .padding(.horizontal, 20)
                        .padding(.bottom, 24)
                    }
                }
                .modifier(HideWhen(hidden: trackSheetOpen))
            }

            if trackSheetOpen && !locked && !failed && !asking {
                WatchTrackSheet(shell: shell, seen: seen) {
                    trackSheetOpen = false
                    woke += 1
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .environment(\.layoutDirection, .leftToRight)
        .task(id: "\(woke) \(playing) \(dragging) \(trackSheetOpen) \(locked) \(shown)") {
            guard shown, playing, !dragging, !trackSheetOpen else { return }
            try? await Task.sleep(nanoseconds: UInt64(controlsFor * 1e9))
            if !Task.isCancelled { shown = false }
        }
        .task(id: play?.title) {
            guard let key = play?.title else { return }
            if let have = seen.detail, have.title == key {
                detail = have
            } else {
                detail = await shell.read("/v1/titles/" + key.rawValue.replacingOccurrences(of: ":", with: "/"))
                    .flatMap { try? TitleDetail(serializedBytes: $0) }
            }
        }
        .task {
            kept = await shell.read("/v1/profiles/me/settings")
                .flatMap { try? ProfileSettings(serializedBytes: $0) }
        }
        .onChange(of: kept) { _, now in
            let look = now?.subtitleStyle ?? [:]
            shell.player.wordsLook(
                size: Int(look["size"] ?? "") ?? 1,
                color: look["color"] ?? "#ffffff",
                background: look["background"] ?? "none"
            )
        }
        .task(id: "\(play?.state.word ?? "") \(asking)") {
            guard play?.state == .ended && !asking else { return }
            try? await Task.sleep(nanoseconds: UInt64(endedWait * 1e9))
            if !Task.isCancelled { shell.back() }
        }
    }
}
