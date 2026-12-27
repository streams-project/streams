import Contract
import Ports
import SurfacesShared
import SwiftUI
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
#endif

private let macControlsAutoHideSeconds: Double = 3.5
private let macEndedAutoBackSeconds: Double = 0.8

#if canImport(AppKit) && !canImport(UIKit)
private struct MacVideoSurface: NSViewRepresentable {
    let player: Player

    func makeNSView(context: Context) -> NSView {
        player.picture(context) as? NSView ?? NSView()
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}
#endif

/// Active skip or credits next-episode offer for the macOS player.
enum MacWatchOffer: Equatable {
    case skipIntro(Int)
    case skipRecap(Int)
    case nextEpisode(String)

    var labelKey: String {
        switch self {
        case .skipIntro: return "player.skip_intro"
        case .skipRecap: return "player.skip_recap"
        case .nextEpisode: return "player.next"
        }
    }

    var fallback: String {
        switch self {
        case .skipIntro: return "Skip Intro"
        case .skipRecap: return "Skip Recap"
        case .nextEpisode: return "Next Episode"
        }
    }
}

func activeMacWatchOffer(play: PlayView?, positionMs: Int64) -> MacWatchOffer? {
    guard let play, play.state != .failed, !play.stillAsking else { return nil }
    let pos = UInt64(max(0, positionMs))
    if let window = play.windows.first(where: { ($0.kind == .intro || $0.kind == .recap) && pos >= $0.startMs && pos < $0.endMs }) {
        let toMs = Int(window.hasSeekToMs ? window.seekToMs : window.endMs)
        return window.kind == .recap ? .skipRecap(toMs) : .skipIntro(toMs)
    }
    if play.hasNextEpisode, play.hasTitle,
       play.windows.contains(where: { $0.kind == .credits && pos >= $0.startMs && pos < $0.endMs }) {
        let next = play.nextEpisode
        return .nextEpisode("\(Address.watch)\(macTitlePath(play.title))/\(next.season)/\(next.episode)")
    }
    return nil
}

struct MacWatchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var showControls = true
    @State private var activityTick = 1
    @State private var showTracks = false
    @State private var showSpeed = false
    @State private var volume = 100
    @State private var muted = false
    @State private var dragging = false
    @State private var scrubMs: Double = 0
    @State private var subtitleStyle = SubtitleStyleConfig.standard
    @State private var lastHoverPoint: CGPoint?
    @State private var fetchedDetail: TitleDetail?
    #if canImport(AppKit) && !canImport(UIKit)
    @State private var keyMonitor: Any?
    #endif

    var body: some SwiftUI.View {
        let play = seen.play
        let state = play?.state
        let playing = state == .playing
        let buffering = state == .resolving || state == .starting || state == .stalled || state == .switching
        let failed = state == .failed
        let stillAsking = play?.stillAsking == true
        let titleName: String = {
            if let play, play.hasTitle {
                if let d = seen.detail, d.title == play.title, !d.name.isEmpty { return d.name }
                if let d = fetchedDetail, d.title == play.title, !d.name.isEmpty { return d.name }
            }
            return seen.detail?.name ?? fetchedDetail?.name ?? ""
        }()
        let ratePercent = currentRatePercent(for: play)
        let activeSidecar = activeSidecarFileId(for: play)
        let activeSidecarLang = activeSidecarLanguage(for: play)?.lang
        let hasMultipleSidecars = activeSidecarHasMultipleFiles(for: play)
        let displayMs = dragging ? Int64(scrubMs.rounded()) : seen.positionMs
        let activeOffer = activeMacWatchOffer(play: play, positionMs: seen.positionMs)
        let hasOfferRow = activeOffer != nil || (showControls && play?.hasNextEpisode == true && play?.hasTitle == true)
        let subtitleBottomPadding: CGFloat = hasOfferRow
            ? (showControls ? 186 : 82)
            : (showControls ? 140 : 44)

        GeometryReader { geo in
            let compact = geo.size.width < 940

            ZStack {
                Color.black.ignoresSafeArea()
                #if canImport(AppKit) && !canImport(UIKit)
                MacVideoSurface(player: shell.player)
                    .ignoresSafeArea()
                    .accessibilityHidden(true)
                #endif

                SidecarSubtitleOverlay(
                    shell: shell,
                    fileId: activeSidecar,
                    languageCode: activeSidecarLang,
                    positionMs: seen.positionMs,
                    bottomPadding: subtitleBottomPadding,
                    fontSize: compact ? 19 : 22,
                    style: subtitleStyle
                )

                // Persistent keyboard shortcuts remain active even when the OSD auto-hides.
                if !failed && !stillAsking {
                    keyboardShortcuts(playing: playing, ratePercent: ratePercent)
                }

                if buffering && !failed {
                    ProgressView()
                        .tint(.white)
                        .scaleEffect(1.3)
                        .accessibilityLabel(macFallbackWord(seen, "say.loading", "Loading"))
                }

                if failed {
                    failedOverlay(play: play)
                } else if stillAsking {
                    stillAskingOverlay(play: play)
                } else {
                    // Contextual Skip Intro/Recap & Credits Next Episode pill stays reachable even when OSD is hidden.
                    if activeOffer != nil || (showControls && play?.hasNextEpisode == true && play?.hasTitle == true) {
                        VStack {
                            Spacer()
                            HStack(spacing: 10) {
                                Spacer()
                                if let offer = activeOffer {
                                    Button { runOffer(offer) } label: {
                                        Text(macFallbackWord(seen, offer.labelKey, offer.fallback))
                                            .brand(14, 700)
                                            .foregroundStyle(Back)
                                            .padding(.horizontal, 18)
                                            .frame(height: 38)
                                            .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords()
                                }
                                if showControls,
                                   let play, play.hasNextEpisode, play.hasTitle,
                                   case .nextEpisode = activeOffer == nil ? Optional<MacWatchOffer>.none : activeOffer {
                                    EmptyView()
                                } else if showControls, let play, play.hasNextEpisode, play.hasTitle {
                                    let next = play.nextEpisode
                                    let path = macTitlePath(play.title)
                                    Button {
                                        wake()
                                        shell.swap("\(Address.watch)\(path)/\(next.season)/\(next.episode)")
                                    } label: {
                                        HStack(spacing: 6) {
                                            Text(macFallbackWord(seen, "player.next", "Next Episode"))
                                                .brand(14, 700)
                                                .foregroundStyle(.white)
                                                .lineLimit(1)
                                            Icon("icon_next", 16, tint: .white)
                                        }
                                        .padding(.horizontal, 16)
                                        .frame(height: 38)
                                        .background(Raised.opacity(0.92), in: RoundedRectangle(cornerRadius: Corner.button))
                                        .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.18), lineWidth: 1))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords()
                                }
                            }
                            .padding(.horizontal, 20)
                            .padding(.bottom, showControls ? 132 : 28)
                        }
                    }

                    if showControls {
                        controlsOverlay(
                            titleName: titleName,
                            play: play,
                            playing: playing,
                            displayMs: displayMs,
                            ratePercent: ratePercent,
                            hasMultipleSidecars: hasMultipleSidecars,
                            compact: compact
                        )
                    }

                    if showSpeed || showTracks {
                        Color.black.opacity(0.001)
                            .ignoresSafeArea()
                            .contentShape(Rectangle())
                            .onTapGesture {
                                showSpeed = false
                                showTracks = false
                            }
                            .accessibilityHidden(true)

                        VStack {
                            Spacer()
                            HStack {
                                Spacer()
                                if showSpeed {
                                    speedPopover(ratePercent: ratePercent)
                                        .clipShape(RoundedRectangle(cornerRadius: Corner.panel))
                                        .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.14), lineWidth: 1))
                                        .shadow(color: .black.opacity(0.6), radius: 18, y: 8)
                                } else if showTracks {
                                    tracksPopover
                                        .clipShape(RoundedRectangle(cornerRadius: Corner.panel))
                                        .overlay(RoundedRectangle(cornerRadius: Corner.panel).stroke(Color.white.opacity(0.14), lineWidth: 1))
                                        .shadow(color: .black.opacity(0.6), radius: 18, y: 8)
                                }
                            }
                            .padding(.trailing, 20)
                            .padding(.bottom, 108)
                        }
                    }
                }
            }
            .contentShape(Rectangle())
            .onTapGesture {
                guard !failed && !stillAsking else { return }
                withAnimation(.easeInOut(duration: 0.16)) {
                    showControls.toggle()
                    if showControls { activityTick += 1 }
                }
            }
            .onContinuousHover { phase in
                guard !failed && !stillAsking else { return }
                if case .active(let pt) = phase {
                    let moved = lastHoverPoint.map { hypot($0.x - pt.x, $0.y - pt.y) > 4 } ?? true
                    if moved {
                        lastHoverPoint = pt
                        wake()
                    }
                }
            }
        }
        .environment(\.layoutDirection, .leftToRight)
        #if canImport(AppKit) && !canImport(UIKit)
        .onAppear { installKeyMonitor() }
        .onDisappear { removeKeyMonitor() }
        #endif
        .onChange(of: showControls, initial: true) { _, visible in
            shell.player.lift(visible ? 0.2 : 0.0)
        }
        .task(id: "\(activityTick)-\(playing)-\(showTracks)-\(showSpeed)-\(dragging)") {
            guard playing, showControls, !showTracks, !showSpeed, !dragging else { return }
            try? await Task.sleep(nanoseconds: UInt64(macControlsAutoHideSeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            withAnimation(.easeInOut(duration: 0.22)) {
                showControls = false
            }
        }
        .task(id: "\(play?.state.word ?? "")-\(stillAsking)") {
            guard play?.state == .ended, !stillAsking else { return }
            try? await Task.sleep(nanoseconds: UInt64(macEndedAutoBackSeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            leave()
        }
        .task(id: play?.title.rawValue) {
            guard let key = play?.title else { return }
            if let have = seen.detail, have.title == key {
                fetchedDetail = have
            } else {
                let loaded = await shell.read("/v1/titles/\(macTitlePath(key))")
                    .flatMap { try? TitleDetail(serializedBytes: $0) }
                if let loaded {
                    fetchedDetail = loaded
                    let subtitle = play.flatMap { $0.hasEpisode ? "S\($0.episode.season) E\($0.episode.episode)" : nil }
                    shell.player.updateNowPlaying(
                        title: loaded.name,
                        subtitle: subtitle,
                        durationMs: seen.lengthMs,
                        positionMs: seen.positionMs,
                        isPlaying: seen.play?.state == .playing
                    )
                }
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

    private func wake() {
        if !showControls {
            withAnimation(.easeInOut(duration: 0.16)) { showControls = true }
        }
        activityTick += 1
    }

    private func leave() {
        shell.act(.stop(ActionStop()))
        shell.back()
    }

    private func retryPlayback(_ play: PlayView?) {
        if let play, play.hasTitle {
            shell.act(.play(ActionPlay(episode: play.hasEpisode ? play.episode : nil, title: play.title)))
        } else {
            shell.retry()
        }
    }

    private func runOffer(_ offer: MacWatchOffer) {
        wake()
        switch offer {
        case .skipIntro(let toMs), .skipRecap(let toMs):
            shell.act(.seek(ActionSeek(toMs: toMs)))
        case .nextEpisode(let address):
            shell.swap(address)
        }
    }

    private func stepSpeed(current: UInt32, delta: Int) {
        wake()
        let idx = playbackRates.firstIndex(of: current) ?? playbackRates.firstIndex(of: 100) ?? 2
        let nextIdx = min(max(idx + delta, 0), playbackRates.count - 1)
        shell.act(.setRate(ActionSetRate(percent: playbackRates[nextIdx])))
    }

    private func toggleMute() {
        wake()
        muted.toggle()
        shell.player.command(DriverCommand.with {
            $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(muted ? 0 : volume) }
        })
    }

    private func toggleFullScreen() {
        wake()
        #if canImport(AppKit) && !canImport(UIKit)
        NSApp.keyWindow?.toggleFullScreen(nil)
        #endif
    }

    #if canImport(AppKit) && !canImport(UIKit)
    private func installKeyMonitor() {
        removeKeyMonitor()
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            let mods = event.modifierFlags.intersection([.command, .control, .option])
            guard mods.isEmpty else { return event }
            if NSApp.keyWindow?.firstResponder is NSTextView {
                return event
            }
            let play = seen.play
            let failed = play?.state == .failed
            let stillAsking = play?.stillAsking == true
            if event.keyCode == 53 { // Escape
                if showTracks {
                    showTracks = false
                } else if showSpeed {
                    showSpeed = false
                } else {
                    leave()
                }
                return nil
            }
            guard !failed && !stillAsking else { return event }
            switch event.keyCode {
            case 49: // Space
                wake()
                let isPlaying = play?.state == .playing
                shell.act(isPlaying ? .pause(ActionPause()) : .unpause(ActionUnpause()))
                return nil
            case 123: // Left Arrow
                wake()
                shell.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
                return nil
            case 124: // Right Arrow
                wake()
                let target = Int(seen.positionMs) + 10_000
                let clamped = seen.lengthMs > 0 ? min(Int(seen.lengthMs), target) : target
                shell.act(.seek(ActionSeek(toMs: clamped)))
                return nil
            default:
                break
            }
            switch event.charactersIgnoringModifiers?.lowercased() {
            case "m":
                toggleMute()
                return nil
            case "r":
                wake()
                shell.act(.seek(ActionSeek(toMs: 0)))
                return nil
            case "c":
                wake()
                showTracks.toggle()
                if showTracks { showSpeed = false }
                return nil
            case "f":
                toggleFullScreen()
                return nil
            case "[":
                stepSpeed(current: currentRatePercent(for: play), delta: -1)
                return nil
            case "]":
                stepSpeed(current: currentRatePercent(for: play), delta: 1)
                return nil
            default:
                return event
            }
        }
    }

    private func removeKeyMonitor() {
        if let monitor = keyMonitor {
            NSEvent.removeMonitor(monitor)
            keyMonitor = nil
        }
    }
    #endif

    private func keyboardShortcuts(playing: Bool, ratePercent: UInt32) -> some SwiftUI.View {
        Group {
            Button("") {
                wake()
                shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
            }
            .keyboardShortcut(.space, modifiers: [])

            Button("") {
                wake()
                shell.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
            }
            .keyboardShortcut(.leftArrow, modifiers: [])

            Button("") {
                wake()
                let target = Int(seen.positionMs) + 10_000
                let clamped = seen.lengthMs > 0 ? min(Int(seen.lengthMs), target) : target
                shell.act(.seek(ActionSeek(toMs: clamped)))
            }
            .keyboardShortcut(.rightArrow, modifiers: [])

            Button("") {
                if showTracks {
                    showTracks = false
                } else if showSpeed {
                    showSpeed = false
                } else {
                    leave()
                }
            }
            .keyboardShortcut(.escape, modifiers: [])

            Button("") { toggleMute() }
                .keyboardShortcut("m", modifiers: [])

            Button("") {
                wake()
                shell.act(.seek(ActionSeek(toMs: 0)))
            }
            .keyboardShortcut("r", modifiers: [])

            Button("") {
                wake()
                showTracks.toggle()
                if showTracks { showSpeed = false }
            }
            .keyboardShortcut("c", modifiers: [])

            Button("") { toggleFullScreen() }
                .keyboardShortcut("f", modifiers: [])

            Button("") { stepSpeed(current: ratePercent, delta: -1) }
                .keyboardShortcut("[", modifiers: [])

            Button("") { stepSpeed(current: ratePercent, delta: 1) }
                .keyboardShortcut("]", modifiers: [])
        }
        .frame(width: 0, height: 0)
        .opacity(0.001)
        .accessibilityHidden(true)
    }

    private func failedOverlay(play: PlayView?) -> some SwiftUI.View {
        VStack(spacing: 16) {
            Text(seen.notice ?? macFallbackWord(seen, "error.no_source", "This title cannot play right now."))
                .brand(18, 700)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
            HStack(spacing: 12) {
                Button { leave() } label: {
                    Text(macFallbackWord(seen, "player.back", "Back"))
                        .brand(14, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 18)
                        .frame(height: 40)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.escape, modifiers: [])
                .saysItsWords()

                Button { retryPlayback(play) } label: {
                    Text(macFallbackWord(seen, "problem.retry", "Try Again"))
                        .brand(14, 700)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 20)
                        .frame(height: 40)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .padding(28)
        .background(Plate.opacity(0.95), in: RoundedRectangle(cornerRadius: Corner.panel))
    }

    private func stillAskingOverlay(play: PlayView?) -> some SwiftUI.View {
        VStack(spacing: 16) {
            Text(macFallbackWord(seen, "player.still", "Are you still watching?"))
                .brand(20, 700)
                .foregroundStyle(.white)
            HStack(spacing: 12) {
                Button { leave() } label: {
                    Text(macFallbackWord(seen, "player.still.no", "I'm Done"))
                        .brand(14, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 18)
                        .frame(height: 40)
                        .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()

                Button {
                    if let play, play.hasNextEpisode, play.hasTitle {
                        let next = play.nextEpisode
                        shell.swap("\(Address.watch)\(macTitlePath(play.title))/\(next.season)/\(next.episode)")
                    } else {
                        shell.act(.unpause(ActionUnpause()))
                    }
                } label: {
                    Text(macFallbackWord(seen, "player.still.yes", "Continue Watching"))
                        .brand(14, 700)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 20)
                        .frame(height: 40)
                        .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .padding(28)
        .background(Plate.opacity(0.95), in: RoundedRectangle(cornerRadius: Corner.panel))
    }

    private func controlsOverlay(
        titleName: String,
        play: PlayView?,
        playing: Bool,
        displayMs: Int64,
        ratePercent: UInt32,
        hasMultipleSidecars: Bool,
        compact: Bool
    ) -> some SwiftUI.View {
        VStack {
            // Top bar
            HStack(spacing: 12) {
                Button { leave() } label: {
                    HStack(spacing: 6) {
                        Icon("icon_back", 18, tint: .white)
                        Text(macFallbackWord(seen, "player.back", "Back"))
                            .brand(14, 600)
                            .foregroundStyle(.white)
                    }
                    .padding(.horizontal, 12)
                    .frame(height: 36)
                    .background(Raised.opacity(0.82), in: RoundedRectangle(cornerRadius: Corner.button))
                    .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.12), lineWidth: 1))
                }
                .buttonStyle(.plain)
                .saysItsWords()
                .accessibilityIdentifier("watch.back")

                if !titleName.isEmpty {
                    Text(titleName)
                        .brand(16, 700)
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
                if let ep = play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                    Text("S\(ep.season) E\(ep.episode)")
                        .brand(13, 700)
                        .foregroundStyle(.white.opacity(0.88))
                        .shadow(color: .black.opacity(0.65), radius: 2, y: 1)
                        .fixedSize()
                }
                Spacer(minLength: 8)
                if shell.player.isPictureInPictureSupported {
                    Button {
                        wake()
                        shell.player.togglePictureInPicture()
                    } label: {
                        Image(systemName: shell.player.isPictureInPictureActive ? "pip.exit" : "pip.enter")
                            .foregroundStyle(.white)
                            .frame(width: 36, height: 36)
                            .background(Raised.opacity(0.82), in: RoundedRectangle(cornerRadius: Corner.button))
                            .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.12), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.pip", "Picture in Picture"))
                }
                Button { toggleFullScreen() } label: {
                    Icon("icon_full_screen", 18, tint: .white)
                        .frame(width: 36, height: 36)
                        .background(Raised.opacity(0.82), in: RoundedRectangle(cornerRadius: Corner.button))
                        .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.12), lineWidth: 1))
                }
                .buttonStyle(.plain)
                .says(macFallbackWord(seen, "player.full_screen", "Full screen"))
            }
            .padding(20)
            .background(
                LinearGradient(
                    colors: [Color.black.opacity(0.75), Color.clear],
                    startPoint: .top,
                    endPoint: .bottom
                )
            )

            Spacer()

            // Bottom controls
            VStack(spacing: 12) {
                HStack(spacing: 12) {
                    Text(macClock(displayMs)).brand(12, 600).foregroundStyle(.white).monospacedDigit()
                    Slider(
                        value: Binding(
                            get: {
                                let upper = max(Double(seen.lengthMs), 1)
                                return dragging ? min(max(scrubMs, 0), upper) : min(max(Double(seen.positionMs), 0), upper)
                            },
                            set: { next in
                                scrubMs = next
                                if !dragging {
                                    wake()
                                    shell.act(.seek(ActionSeek(toMs: max(0, Int(next.rounded())))))
                                }
                            }
                        ),
                        in: 0...max(Double(seen.lengthMs), 1),
                        onEditingChanged: { editing in
                            wake()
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
                    Text(macClock(seen.lengthMs)).brand(12, 600).foregroundStyle(Muted).monospacedDigit()
                }

                HStack(spacing: compact ? 8 : 12) {
                    Button {
                        wake()
                        shell.act(.seek(ActionSeek(toMs: 0)))
                    } label: {
                        Icon("icon_restart", 20, tint: .white)
                            .frame(width: 34, height: 34)
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.restart", "Start Over"))

                    Button {
                        wake()
                        shell.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
                    } label: {
                        Icon("icon_back_10", 22, tint: .white)
                            .frame(width: 38, height: 38)
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.back_10", "Seek back 10 seconds"))

                    Button {
                        wake()
                        shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
                    } label: {
                        Icon(playing ? "icon_pause" : "icon_play", 24, tint: Back)
                            .frame(width: 44, height: 44)
                            .background(Color.white, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, playing ? "say.pause" : "common.play", playing ? "Pause" : "Play"))
                    .accessibilityIdentifier("watch.play_pause")

                    Button {
                        wake()
                        let target = Int(seen.positionMs) + 10_000
                        let clamped = seen.lengthMs > 0 ? min(Int(seen.lengthMs), target) : target
                        shell.act(.seek(ActionSeek(toMs: clamped)))
                    } label: {
                        Icon("icon_forward_10", 22, tint: .white)
                            .frame(width: 38, height: 38)
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.forward_10", "Seek forward 10 seconds"))

                    Button { toggleMute() } label: {
                        Icon(muted || volume == 0 ? "icon_muted" : "icon_speaker", 20, tint: .white)
                            .frame(width: 34, height: 34)
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.unmute", "Mute"))

                    Slider(
                        value: Binding(
                            get: { muted ? 0 : Double(volume) },
                            set: { next in
                                wake()
                                volume = Int(next)
                                muted = volume == 0
                                shell.player.command(DriverCommand.with {
                                    $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(volume) }
                                })
                            }
                        ),
                        in: 0...100
                    )
                    .frame(width: compact ? 64 : 84)
                    .tint(.white)

                    Spacer(minLength: 8)

                    Button {
                        wake()
                        showSpeed.toggle()
                        if showSpeed { showTracks = false }
                    } label: {
                        HStack(spacing: 5) {
                            Icon("icon_speed", 16, tint: .white)
                            Text(playbackRateLabel(ratePercent))
                                .brand(13, 700)
                                .foregroundStyle(.white)
                                .fixedSize()
                        }
                        .padding(.horizontal, 12)
                        .frame(height: 36)
                        .background(Raised.opacity(0.88), in: RoundedRectangle(cornerRadius: Corner.button))
                        .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .says(macFallbackWord(seen, "player.speed", "Playback speed"), state: playbackRateLabel(ratePercent))
                    .accessibilityIdentifier("watch.speed")

                    if hasMultipleSidecars {
                        Button {
                            wake()
                            shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                        } label: {
                            Text(macFallbackWord(seen, "player.next_subtitle", "Try another subtitle"))
                                .brand(13, 600)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                                .truncationMode(.tail)
                                .padding(.horizontal, 12)
                                .frame(height: 36)
                                .background(Raised.opacity(0.88), in: RoundedRectangle(cornerRadius: Corner.button))
                                .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                        .frame(maxWidth: compact ? 150 : 220)
                        .saysItsWords()
                    }

                    Button {
                        wake()
                        showTracks.toggle()
                        if showTracks { showSpeed = false }
                    } label: {
                        HStack(spacing: 6) {
                            Icon("icon_subtitles", 18, tint: .white)
                            if !compact {
                                Text(macFallbackWord(seen, "player.subtitles", "Subtitles"))
                                    .brand(13, 600)
                                    .foregroundStyle(.white)
                                    .lineLimit(1)
                            }
                        }
                        .padding(.horizontal, 12)
                        .frame(height: 36)
                        .background(Raised.opacity(0.88), in: RoundedRectangle(cornerRadius: Corner.button))
                        .overlay(RoundedRectangle(cornerRadius: Corner.button).stroke(Color.white.opacity(0.14), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .says(sayBoth(macFallbackWord(seen, "player.audio", "Audio"), macFallbackWord(seen, "player.subtitles", "Subtitles")))
                    .accessibilityIdentifier("watch.subtitles")
                }
            }
            .padding(20)
            .background(
                LinearGradient(
                    colors: [Color.clear, Color.black.opacity(0.88)],
                    startPoint: .top,
                    endPoint: .bottom
                )
            )
        }
    }

    private func speedPopover(ratePercent: UInt32) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 8) {
            Text(macFallbackWord(seen, "player.speed", "Playback speed"))
                .brand(13, 700)
                .foregroundStyle(Muted)
            ForEach(playbackRates, id: \.self) { value in
                let chosen = ratePercent == value
                Button {
                    shell.act(.setRate(ActionSetRate(percent: value)))
                    showSpeed = false
                } label: {
                    HStack {
                        Text(playbackRateLabel(value))
                            .brand(14, chosen ? 700 : 500)
                            .foregroundStyle(.white)
                        Spacer()
                        if chosen { Icon("icon_check", 14, tint: Accent) }
                    }
                    .padding(.horizontal, 10)
                    .frame(height: 32)
                    .background(chosen ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: 8))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .saysItsWords(state: chosen ? macFallbackWord(seen, "say.chosen", "Selected") : "")
            }
        }
        .padding(14)
        .frame(width: 180)
        .background(Plate)
    }

    var tracksPopover: some SwiftUI.View {
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let sidecars = sidecarLanguages(for: seen.play)
        let sounds = macUniqueTracks(seen.audio)
        let embeddedText = macUniqueTracks(seen.text)
        let hasSelectedText = activeSidecar != nil || embeddedText.contains(where: \.selected)

        return ScrollView(.vertical, showsIndicators: true) {
            VStack(alignment: .leading, spacing: 10) {
                Text(macFallbackWord(seen, "player.audio", "Audio"))
                    .brand(13, 700)
                    .foregroundStyle(Muted)
                    .accessibilityAddTraits(.isHeader)
                if sounds.isEmpty {
                    Text(macFallbackWord(seen, "settings.off", "Default")).brand(13, 400).foregroundStyle(.white)
                } else {
                    ForEach(sounds, id: \.id) { track in
                        Button {
                            shell.act(.selectAudio(ActionSelectAudio(track: track.id)))
                        } label: {
                            HStack {
                                Text(macTrackName(track, seen.language))
                                    .brand(13, track.selected ? 700 : 400)
                                    .foregroundStyle(.white)
                                    .lineLimit(1)
                                Spacer()
                                if track.selected { Icon("icon_check", 14, tint: Accent) }
                            }
                            .padding(.horizontal, 8)
                            .frame(height: 30)
                            .background(track.selected ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }

                Divider().overlay(Color.white.opacity(0.1))

                Text(macFallbackWord(seen, "player.subtitles", "Subtitles"))
                    .brand(13, 700)
                    .foregroundStyle(Muted)
                    .accessibilityAddTraits(.isHeader)
                Button {
                    shell.act(.selectText(ActionSelectText(track: nil)))
                } label: {
                    HStack {
                        Text(macFallbackWord(seen, "player.subtitles_off", "Off"))
                            .brand(13, !hasSelectedText ? 700 : 400)
                            .foregroundStyle(.white)
                        Spacer()
                        if !hasSelectedText { Icon("icon_check", 14, tint: Accent) }
                    }
                    .padding(.horizontal, 8)
                    .frame(height: 30)
                    .background(!hasSelectedText ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                ForEach(embeddedText, id: \.id) { track in
                    let selected = activeSidecar == nil && track.selected
                    Button {
                        shell.act(.selectText(ActionSelectText(track: track.id)))
                    } label: {
                        HStack {
                            Text(macTrackName(track, seen.language))
                                .brand(13, selected ? 700 : 400)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                            Spacer()
                            if selected { Icon("icon_check", 14, tint: Accent) }
                        }
                        .padding(.horizontal, 8)
                        .frame(height: 30)
                        .background(selected ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                ForEach(sidecars, id: \.lang) { language in
                    if let firstFile = language.files.first {
                        let selected = activeSidecar != nil && language.files.contains { $0.id == activeSidecar }
                        Button {
                            shell.act(.selectText(ActionSelectText(track: firstFile.id)))
                        } label: {
                            HStack {
                                Text(language.label.isEmpty ? language.lang : language.label)
                                    .brand(13, selected ? 700 : 400)
                                    .foregroundStyle(.white)
                                    .lineLimit(1)
                                Spacer()
                                if selected { Icon("icon_check", 14, tint: Accent) }
                            }
                            .padding(.horizontal, 8)
                            .frame(height: 30)
                            .background(selected ? Raised : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                if activeSidecarHasMultipleFiles(for: seen.play) {
                    Divider().overlay(Color.white.opacity(0.1))
                    Button {
                        shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                    } label: {
                        Text(macFallbackWord(seen, "player.next_subtitle", "Try another subtitle"))
                            .brand(13, 600)
                            .foregroundStyle(Accent)
                            .padding(.horizontal, 8)
                            .frame(height: 30, alignment: .leading)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(16)
        }
        .frame(width: 260)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxHeight: 320)
        .background(Plate)
    }
}

func macUniqueTracks(_ tracks: [Track]) -> [Track] {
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

func macTrackName(_ track: Track, _ language: String) -> String {
    let locale = language.isEmpty ? "en" : language
    if let lang = track.hasLang ? track.lang : nil,
       let word = Locale(identifier: locale).localizedString(forLanguageCode: lang),
       !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    if track.hasLabel, !track.label.isEmpty { return track.label }
    return track.id
}
