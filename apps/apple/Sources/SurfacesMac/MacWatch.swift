import Contract
import Ports
import SurfacesShared
import SwiftUI
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
#endif

private let macControlsAutoHideSeconds: Double = 3.2
private let macPauseScreenIdleSeconds: Double = 7.5
private let macEndedAutoBackSeconds: Double = 0.8

#if canImport(AppKit) && !canImport(UIKit)
private struct MacVideoSurface: NSViewRepresentable {
    let player: Player

    func makeNSView(context: Context) -> NSView {
        player.picture(context) as? NSView ?? NSView()
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}

private func setMacWindowTrafficLightsHidden(_ hidden: Bool) {
    guard let window = NSApp.keyWindow ?? NSApp.windows.first else { return }
    for buttonType: NSWindow.ButtonType in [.closeButton, .miniaturizeButton, .zoomButton] {
        window.standardWindowButton(buttonType)?.isHidden = hidden
    }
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

private enum WatchFlashKind: Equatable {
    case play
    case pause
    case back10
    case forward10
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

/// How loud the film is, and the level it comes back to after silence.
///
/// A slider pulled to zero passes every level on its way, so what it passes is not kept: only
/// where it rests above zero is.
struct MacLoudness: Equatable {
    private(set) var level = 100
    private var kept = 100

    /// The level under a moving drag or key press.
    mutating func slide(to next: Int) { level = min(100, max(0, next)) }

    /// The drag or adjustment has settled.
    mutating func rest() { if level > 0 { kept = level } }

    /// The speaker: silence, or the last level that could be heard.
    mutating func flip() {
        rest()
        level = level > 0 ? 0 : kept
    }
}

struct MacWatchView: SwiftUI.View {
    @Environment(\.macWindowButtons) private var windowButtons
    let shell: Shell
    let seen: Seen

    @State private var showControls = true
    @State private var showPauseScreen = false
    @State private var activityTick = 1
    @State private var showTracks = false
    @State private var showSpeed = false
    @State private var showReport = false
    @State private var sound = MacLoudness()
    @State private var dragging = false
    @State private var scrubMs: Double = 0
    @State private var scrubberHovered = false
    @State private var scrubHoverFrac: CGFloat? = nil
    @State private var hoveredButton: String?
    @State private var hoveredTrackRow: String?
    @FocusState private var speedFocus: UInt32?
    @FocusState private var trackFocus: String?
    @State private var subtitleStyle = SubtitleStyleConfig.standard
    @State private var lastHoverPoint: CGPoint?
    @State private var startedItem: String?
    @State private var showingTicket = false
    @State private var fetchedDetail: TitleDetail?
    @State private var flashKind: WatchFlashKind?
    @State private var flashToken = 0
    #if canImport(AppKit) && !canImport(UIKit)
    @State private var keyMonitor: Any?
    #endif

    var body: some SwiftUI.View {
        let play = seen.play
        let state = play?.state
        let playing = state == .playing
        let item = play.map { "\($0.title.rawValue)/\($0.episode.season)/\($0.episode.episode)" }
        let paused = state == .paused
        let buffering = state == .resolving || state == .starting || state == .stalled || state == .switching
        let failed = state == .failed
        let stillAsking = play?.stillAsking == true
        let activeDetail: TitleDetail? = {
            if let play, play.hasTitle {
                if let d = seen.detail, d.title == play.title { return d }
                if let d = fetchedDetail, d.title == play.title { return d }
            }
            return nil
        }()
        let titleName = activeDetail?.name ?? ""
        let ageMark = macAgeMark(activeDetail, playing: play, positionMs: seen.positionMs)
        let ratePercent = currentRatePercent(for: play)
        let activeSidecar = activeSidecarFileId(for: play)
        let activeSidecarLang = activeSidecarLanguage(for: play)?.lang
        let hasMultipleSidecars = activeSidecarHasMultipleFiles(for: play)
        let displayMs = dragging ? Int64(scrubMs.rounded()) : seen.positionMs
        let activeOffer = activeMacWatchOffer(play: play, positionMs: seen.positionMs)
        let hasOfferRow = activeOffer != nil
        let subtitleBottomPadding: CGFloat = hasOfferRow
            ? (showControls ? 168 : 82)
            : (showControls ? 124 : 44)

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

                // Action indicator discs (`note 126`/`127`)
                if let flashKind {
                    actionFlashOverlay(kind: flashKind, width: geo.size.width)
                        .id(flashToken)
                        .allowsHitTesting(false)
                        .environment(\.layoutDirection, .leftToRight)
                }

                if buffering && !failed {
                    ProgressView()
                        .tint(.white)
                        .scaleEffect(1.3)
                        .accessibilityLabel(macFallbackWord(seen, "say.loading", "Loading"))
                }

                if failed {
                    failedOverlay(play: play)
                        .accessibilityAddTraits(.isModal)
                } else if stillAsking {
                    stillAskingOverlay(play: play)
                        .accessibilityAddTraits(.isModal)
                } else if showPauseScreen && paused {
                    pauseIdleOverlay(detail: activeDetail, play: play)
                } else {
                    let popoverOpen = showSpeed || showTracks || showReport
                    Group {
                        // Contextual Skip Intro/Recap & Credits Next Episode pill
                        if let offer = activeOffer {
                            VStack {
                                Spacer()
                                HStack {
                                    Spacer()
                                    Button { runOffer(offer) } label: {
                                        Text(macFallbackWord(seen, offer.labelKey, offer.fallback))
                                            .brand(14, 700)
                                            .foregroundStyle(Back)
                                            .padding(.horizontal, 20)
                                            .frame(height: 40)
                                            .background(Color.white, in: MacRounded(Corner.button))
                                    }
                                    .buttonStyle(.plain)
                                    .saysItsWords()
                                }
                                .padding(.horizontal, 28)
                                .padding(.bottom, showControls ? 116 : 32)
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
                    }
                    .disabled(popoverOpen)
                    .accessibilityHidden(popoverOpen)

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
                                // Keep popovers above the bottom-right buttons while their text follows the language.
                                Group {
                                    if showSpeed {
                                        speedPanel(ratePercent: ratePercent)
                                    } else if showTracks {
                                        tracksPanel
                                    }
                                }
                                .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
                                .accessibilityAddTraits(.isModal)
                            }
                            .environment(\.layoutDirection, .leftToRight)
                            .padding(.trailing, 28)
                            .padding(.bottom, 98)
                        }
                    }
                }

                if showReport {
                    MacReportCard(shell: shell, seen: seen, about: .play(play, positionMs: seen.positionMs)) {
                        showReport = false
                    }
                    .accessibilityAddTraits(.isModal)
                }
            }
            .overlay(alignment: .topLeading) {
                if showingTicket, startedItem == item, let ageMark, !failed {
                    AgeTicket(ageMark, size: 16)
                        .shadow(color: .black.opacity(0.55), radius: 5)
                        .padding(.leading, 28)
                        .padding(.top, macChromeHeight + 16)
                        .allowsHitTesting(false)
                        .transition(.opacity)
                }
            }
            .animation(.easeInOut(duration: 0.4), value: showingTicket)
            .contentShape(Rectangle())
            .onTapGesture {
                guard !failed && !stillAsking && !showReport else { return }
                if showPauseScreen {
                    showPauseScreen = false
                    wake()
                    return
                }
                if showTracks || showSpeed {
                    showTracks = false
                    showSpeed = false
                    return
                }
                if showControls {
                    // Desktop rule (`note 127`): click on stage while controls visible toggles play/pause.
                    togglePlayPause(currentlyPlaying: playing)
                } else {
                    wake()
                }
            }
            .onContinuousHover { phase in
                guard !failed && !stillAsking && !showReport else { return }
                if case .active(let pt) = phase {
                    let moved = lastHoverPoint.map { hypot($0.x - pt.x, $0.y - pt.y) > 4 } ?? true
                    if moved {
                        lastHoverPoint = pt
                        showPauseScreen = false
                        wake()
                    }
                }
            }
        }
        .ignoresSafeArea()
        // One player serves every film and keeps its own level, so it is told the one shown here.
        .onAppear { applyVolume() }
        #if canImport(AppKit) && !canImport(UIKit)
        .onAppear {
            installKeyMonitor()
            setMacWindowTrafficLightsHidden(false)
        }
        .onDisappear {
            removeKeyMonitor()
            setMacWindowTrafficLightsHidden(false)
        }
        #endif
        .onChange(of: showControls, initial: true) { _, visible in
            shell.player.lift(visible ? 0.18 : 0.0)
            #if canImport(AppKit) && !canImport(UIKit)
            setMacWindowTrafficLightsHidden(!visible && !showPauseScreen)
            #endif
        }
        .task(id: "\(activityTick)-\(playing)-\(showTracks)-\(showSpeed)-\(showReport)-\(dragging)") {
            guard playing, showControls, !showTracks, !showSpeed, !showReport, !dragging else { return }
            try? await Task.sleep(nanoseconds: UInt64(macControlsAutoHideSeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            withAnimation(.easeInOut(duration: 0.22)) {
                showControls = false
            }
        }
        .task(id: "\(activityTick)-\(paused)-\(showTracks)-\(showSpeed)-\(showReport)-\(dragging)") {
            guard paused, !showTracks, !showSpeed, !showReport, !dragging else {
                showPauseScreen = false
                return
            }
            try? await Task.sleep(nanoseconds: UInt64(macPauseScreenIdleSeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            showPauseScreen = true
        }
        .task(id: "\(play?.state.word ?? "")-\(stillAsking)") {
            guard play?.state == .ended, !stillAsking else { return }
            try? await Task.sleep(nanoseconds: UInt64(macEndedAutoBackSeconds * 1_000_000_000))
            guard !Task.isCancelled else { return }
            leave()
        }
        // Start once per episode, independent of control visibility, stalls and pause/resume.
        .onChange(of: playing ? item : nil, initial: true) { _, current in
            if let current { startedItem = current }
        }
        .task(id: startedItem) {
            guard startedItem != nil else { return }
            showingTicket = true
            do { try await Task.sleep(for: .seconds(5)) } catch { return }
            showingTicket = false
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

    private func triggerFlash(_ kind: WatchFlashKind) {
        flashToken += 1
        let currentToken = flashToken
        flashKind = kind
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 580_000_000)
            if flashToken == currentToken {
                withAnimation(.easeOut(duration: 0.18)) {
                    flashKind = nil
                }
            }
        }
    }

    private func togglePlayPause(currentlyPlaying: Bool) {
        showPauseScreen = false
        wake()
        shell.act(currentlyPlaying ? .pause(ActionPause()) : .unpause(ActionUnpause()))
        triggerFlash(currentlyPlaying ? .pause : .play)
    }

    private func seekBy(_ deltaMs: Int) {
        showPauseScreen = false
        wake()
        let raw = Int(seen.positionMs) + deltaMs
        let target: Int
        if deltaMs < 0 {
            target = max(0, raw)
        } else {
            target = seen.lengthMs > 0 ? min(Int(seen.lengthMs), raw) : raw
        }
        shell.act(.seek(ActionSeek(toMs: target)))
        triggerFlash(deltaMs < 0 ? .back10 : .forward10)
    }

    private func leave() {
        #if canImport(AppKit) && !canImport(UIKit)
        setMacWindowTrafficLightsHidden(false)
        #endif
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

    private func applyVolume() {
        shell.player.command(DriverCommand.with {
            $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(sound.level) }
        })
    }

    private func toggleMute() {
        wake()
        sound.flip()
        applyVolume()
    }

    private func stepVolume(_ delta: Int) {
        wake()
        sound.slide(to: sound.level + delta)
        sound.rest()
        applyVolume()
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
                if showReport {
                    showReport = false
                } else if showTracks {
                    showTracks = false
                } else if showSpeed {
                    showSpeed = false
                } else {
                    leave()
                }
                return nil
            }
            // Open popovers and modals own arrow, space and letter keys until dismissed.
            guard !failed && !stillAsking && !showReport && !showSpeed && !showTracks else { return event }
            switch event.keyCode {
            case 49: // Space
                togglePlayPause(currentlyPlaying: play?.state != .paused)
                return nil
            case 123: // Left Arrow
                seekBy(-10_000)
                return nil
            case 124: // Right Arrow
                seekBy(10_000)
                return nil
            case 125: // Down Arrow
                stepVolume(-10)
                return nil
            case 126: // Up Arrow
                stepVolume(10)
                return nil
            default:
                break
            }
            switch event.charactersIgnoringModifiers?.lowercased() {
            case "k":
                togglePlayPause(currentlyPlaying: play?.state != .paused)
                return nil
            case "j":
                seekBy(-10_000)
                return nil
            case "l":
                seekBy(10_000)
                return nil
            case "m":
                toggleMute()
                return nil
            case "r":
                showPauseScreen = false
                wake()
                shell.act(.seek(ActionSeek(toMs: 0)))
                return nil
            case "c":
                showPauseScreen = false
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

    // MARK: - Overlays

    private func actionFlashOverlay(kind: WatchFlashKind, width: CGFloat) -> some SwiftUI.View {
        let iconName: String = switch kind {
        case .play: "icon_play"
        case .pause: "icon_pause"
        case .back10: "icon_back_10"
        case .forward10: "icon_forward_10"
        }
        let iconSize: CGFloat = switch kind {
        case .play, .pause: 32
        case .back10, .forward10: 38
        }
        let disc = Circle()
            .fill(Color.black.opacity(0.40))
            .frame(width: 100, height: 100)
            .overlay(Icon(iconName, iconSize, tint: .white))

        return ZStack {
            switch kind {
            case .play, .pause:
                disc
            case .back10:
                HStack {
                    disc.padding(.leading, max(64, width * 0.10))
                    Spacer()
                }
            case .forward10:
                HStack {
                    Spacer()
                    disc.padding(.trailing, max(64, width * 0.10))
                }
            }
        }
    }

    /// Idle pause screen (`01-pause-screen-85.353s.jpg`).
    private func pauseIdleOverlay(detail: TitleDetail?, play: PlayView?) -> some SwiftUI.View {
        ZStack {
            Color.black.opacity(0.52).ignoresSafeArea()
            VStack(alignment: .leading, spacing: 10) {
                Spacer()
                Text(macFallbackWord(seen, "player.watching", "You're watching"))
                    .brand(14, 500)
                    .foregroundStyle(.white.opacity(0.70))
                if let name = detail?.name, !name.isEmpty {
                    Text(name)
                        .brand(44, 800)
                        .foregroundStyle(.white)
                        .lineLimit(2)
                }
                if let ep = play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                    ForEach([
                        macFallbackWord(seen, "title.season.number", "Season {n}").fill("n", Int(ep.season)),
                        macFallbackWord(seen, "title.episode", "Episode {n}").fill("n", Int(ep.episode)),
                    ], id: \.self) { line in
                        Text(line)
                            .brand(18, 600)
                            .foregroundStyle(.white.opacity(0.88))
                    }
                }
                if let overview = detail?.macSynopsis, !overview.isEmpty {
                    Text(overview)
                        .brand(15, 400)
                        .foregroundStyle(.white.opacity(0.75))
                        .lineSpacing(4)
                        .lineLimit(3)
                        .frame(maxWidth: 560, alignment: .leading)
                        .padding(.top, 4)
                }
                Spacer()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 112)
            .padding(.trailing, 48)

            VStack {
                Spacer()
                HStack {
                    Spacer()
                    Text(macFallbackWord(seen, "player.paused", "Paused"))
                        .brand(15, 500)
                        .foregroundStyle(.white.opacity(0.75))
                }
                .padding(.trailing, 44)
                .padding(.bottom, 36)
            }
        }
    }

    func failedOverlay(play: PlayView?) -> some SwiftUI.View {
        VStack(spacing: 16) {
            Text(seen.macNotice ?? macFallbackWord(seen, "error.no_source", "This title cannot play right now."))
                .brand(18, 700)
                .foregroundStyle(.white)
                .multilineTextAlignment(.center)
            HStack(spacing: 12) {
                Button { leave() } label: {
                    Text(macFallbackWord(seen, "player.back", "Back"))
                        .brand(14, 600)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 20)
                        .frame(height: 40)
                        .background(Raised, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.escape, modifiers: [])
                .saysItsWords()

                Button { retryPlayback(play) } label: {
                    Text(macFallbackWord(seen, "problem.retry", "Try Again"))
                        .brand(14, 700)
                        .foregroundStyle(Back)
                        .padding(.horizontal, 22)
                        .frame(height: 40)
                        .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
            if MacTroubleKind.offered(seen) {
                Button {
                    showSpeed = false
                    showTracks = false
                    showReport = true
                } label: {
                    Text(seen.say(MacTroubleKind.heading))
                        .brand(16, 400)
                        .foregroundStyle(Muted)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                }
                .buttonStyle(.plain)
                .saysItsWords()
                .accessibilityIdentifier("watch.report")
            }
        }
        .padding(28)
        .background(Plate.opacity(0.94), in: MacRounded(Corner.panel))
        .overlay(MacRounded(Corner.panel).strokeBorder(Color.white.opacity(0.12), lineWidth: 1))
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
                        .padding(.horizontal, 20)
                        .frame(height: 40)
                        .background(Raised, in: MacRounded(Corner.button))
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
                        .padding(.horizontal, 22)
                        .frame(height: 40)
                        .background(Color.white, in: MacRounded(Corner.button))
                }
                .buttonStyle(.plain)
                .saysItsWords()
            }
        }
        .padding(28)
        .background(Plate.opacity(0.94), in: MacRounded(Corner.panel))
        .overlay(MacRounded(Corner.panel).strokeBorder(Color.white.opacity(0.12), lineWidth: 1))
    }

    // MARK: - Full-Bleed Cinema Chrome

    private func controlsOverlay(
        titleName: String,
        play: PlayView?,
        playing: Bool,
        displayMs: Int64,
        ratePercent: UInt32,
        hasMultipleSidecars: Bool,
        compact: Bool
    ) -> some SwiftUI.View {
        VStack(spacing: 0) {
            HStack {
                Button { leave() } label: {
                    Icon("icon_back", 17, tint: .white)
                        .frame(width: 40, height: 40)
                        .macGlass(Corner.button, lit: hoveredButton == "watch.back")
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .onHover { hoveredButton = $0 ? "watch.back" : nil }
                .says(macFallbackWord(seen, "player.back", "Back"))
                .accessibilityIdentifier("watch.back")
                Spacer()
                if MacTroubleKind.offered(seen) {
                    Button {
                        wake()
                        showSpeed = false
                        showTracks = false
                        showReport.toggle()
                    } label: {
                        MacDrawn(drawing: .flag, size: 20)
                            .foregroundStyle(.white)
                            .frame(width: 40, height: 40)
                            .contentShape(Rectangle())
                            .scaleEffect(hoveredButton == "watch.report" ? 1.15 : 1.0)
                            .animation(.easeOut(duration: 0.12), value: hoveredButton == "watch.report")
                    }
                    .buttonStyle(.plain)
                    .onHover { hoveredButton = $0 ? "watch.report" : (hoveredButton == "watch.report" ? nil : hoveredButton) }
                    .says(seen.say(MacTroubleKind.heading))
                    .accessibilityIdentifier("watch.report")
                }
            }
            // On the line of the window's own buttons, which stay at the physical left in either direction.
            .padding(.leading, seen.rtl ? 28 : windowButtons)
            .padding(.trailing, seen.rtl ? windowButtons : 28)
            .frame(height: macChromeHeight)
            .padding(.bottom, 32)
            .background(
                LinearGradient(
                    colors: [Color.black.opacity(0.72), Color.clear],
                    startPoint: .top,
                    endPoint: .bottom
                )
            )

            Spacer()

            // Bottom cinema transport bar
            VStack(spacing: 10) {
                // Slim scrubber (3pt -> 7pt on hover + floating time pill)
                cinemaScrubber(displayMs: displayMs)

                // Single clean borderless transport row: left controls | centered title | right utility icons
                HStack(spacing: compact ? 12 : 18) {
                    // Left cluster
                    HStack(spacing: compact ? 10 : 16) {
                        cinemaIconButton(
                            playing ? "icon_pause" : "icon_play",
                            size: 26,
                            id: "watch.play_pause",
                            label: macFallbackWord(seen, playing ? "say.pause" : "common.play", playing ? "Pause" : "Play")
                        ) {
                            togglePlayPause(currentlyPlaying: playing)
                        }

                        cinemaIconButton(
                            "icon_back_10",
                            size: 24,
                            id: "watch.seek_back",
                            label: macFallbackWord(seen, "player.back_10", "Seek back 10 seconds")
                        ) {
                            seekBy(-10_000)
                        }

                        cinemaIconButton(
                            "icon_forward_10",
                            size: 24,
                            id: "watch.seek_forward",
                            label: macFallbackWord(seen, "player.forward_10", "Seek forward 10 seconds")
                        ) {
                            seekBy(10_000)
                        }

                        HStack(spacing: 6) {
                            cinemaIconButton(
                                sound.level == 0 ? "icon_muted" : "icon_speaker",
                                size: 22,
                                id: "watch.mute",
                                label: macFallbackWord(
                                    seen,
                                    sound.level == 0 ? "player.unmute" : "player.audio",
                                    sound.level == 0 ? "Unmute" : "Audio"
                                )
                            ) {
                                toggleMute()
                            }
                            if !compact {
                                Slider(
                                    value: Binding(
                                        get: { Double(sound.level) },
                                        set: { next in
                                            wake()
                                            sound.slide(to: Int(next.rounded()))
                                            applyVolume()
                                        }
                                    ),
                                    in: 0...100,
                                    onEditingChanged: { editing in
                                        if !editing { sound.rest() }
                                    }
                                )
                                .frame(width: 72)
                                .tint(.white)
                                .accessibilityLabel(macFallbackWord(seen, "player.audio", "Audio"))
                                .accessibilityValue("\(number(sound.level))%")
                                .accessibilityIdentifier("watch.volume")
                            }
                        }
                    }

                    // Centered title + episode on the transport row
                    Spacer(minLength: 8)
                    if !titleName.isEmpty {
                        HStack(spacing: 8) {
                            Text(titleName)
                                .brand(15, 700)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                                .truncationMode(.tail)
                            if let ep = play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                                Text("S\(ep.season) E\(ep.episode)")
                                    .brand(14, 500)
                                    .foregroundStyle(.white.opacity(0.75))
                                    .fixedSize()
                            }
                        }
                        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
                        .shadow(color: .black.opacity(0.55), radius: 2, y: 1)
                    }
                    Spacer(minLength: 8)

                    // Right cluster (all clean borderless cinema controls)
                    HStack(spacing: compact ? 10 : 16) {
                        if let play, play.hasNextEpisode, play.hasTitle {
                            let next = play.nextEpisode
                            let path = macTitlePath(play.title)
                            cinemaIconButton(
                                "icon_next",
                                size: 22,
                                id: "watch.next",
                                label: macFallbackWord(seen, "player.next", "Next Episode")
                            ) {
                                wake()
                                shell.swap("\(Address.watch)\(path)/\(next.season)/\(next.episode)")
                            }
                        }

                        // Borderless speed button
                        Button {
                            wake()
                            showSpeed.toggle()
                            if showSpeed { showTracks = false }
                        } label: {
                            HStack(spacing: 5) {
                                Icon("icon_speed", 20, tint: showSpeed ? Accent : .white)
                                if ratePercent != 100 {
                                    Text(playbackRateLabel(ratePercent))
                                        .brand(13, 700)
                                        .foregroundStyle(.white)
                                        .fixedSize()
                                }
                            }
                            .frame(minWidth: 36, minHeight: 36)
                            .contentShape(Rectangle())
                            .scaleEffect(hoveredButton == "watch.speed" ? 1.15 : 1.0)
                            .animation(.easeOut(duration: 0.12), value: hoveredButton == "watch.speed")
                        }
                        .buttonStyle(.plain)
                        .onHover { hoveredButton = $0 ? "watch.speed" : (hoveredButton == "watch.speed" ? nil : hoveredButton) }
                        .says(macFallbackWord(seen, "player.speed", "Playback speed"), state: playbackRateLabel(ratePercent))
                        .accessibilityIdentifier("watch.speed")

                        cinemaIconButton(
                            "icon_subtitles",
                            size: 23,
                            id: "watch.subtitles",
                            tint: showTracks ? Accent : .white,
                            label: sayBoth(macFallbackWord(seen, "player.audio", "Audio"), macFallbackWord(seen, "player.subtitles", "Subtitles"))
                        ) {
                            wake()
                            showTracks.toggle()
                            if showTracks { showSpeed = false }
                        }

                        if hasMultipleSidecars {
                            cinemaIconButton(
                                "icon_restart",
                                size: 20,
                                id: "watch.next_sub",
                                label: macFallbackWord(seen, "player.next_subtitle", "Try another subtitle")
                            ) {
                                wake()
                                shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                            }
                        }

                        if shell.player.isPictureInPictureSupported {
                            Button {
                                wake()
                                shell.player.togglePictureInPicture()
                            } label: {
                                Image(systemName: shell.player.isPictureInPictureActive ? "pip.exit" : "pip.enter")
                                    .font(.system(size: 18, weight: .medium))
                                    .foregroundStyle(.white)
                                    .frame(width: 36, height: 36)
                                    .contentShape(Rectangle())
                                    .scaleEffect(hoveredButton == "watch.pip" ? 1.15 : 1.0)
                                    .animation(.easeOut(duration: 0.12), value: hoveredButton == "watch.pip")
                            }
                            .buttonStyle(.plain)
                            .onHover { hoveredButton = $0 ? "watch.pip" : (hoveredButton == "watch.pip" ? nil : hoveredButton) }
                            .says(macFallbackWord(seen, "player.pip", "Picture in Picture"))
                        }

                        cinemaIconButton(
                            "icon_full_screen",
                            size: 22,
                            id: "watch.fullscreen",
                            label: macFallbackWord(seen, "player.full_screen", "Full screen")
                        ) {
                            toggleFullScreen()
                        }
                    }
                }
                .frame(height: 44)
            }
            .padding(.horizontal, 28)
            .padding(.top, 26)
            .padding(.bottom, 18)
            // Film time, seek controls and volume run left to right in every language.
            .environment(\.layoutDirection, .leftToRight)
            .background(
                LinearGradient(
                    stops: [
                        .init(color: Color.clear, location: 0.0),
                        .init(color: Color.black.opacity(0.62), location: 0.45),
                        .init(color: Color.black.opacity(0.90), location: 1.0),
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                )
            )
        }
    }

    private func cinemaIconButton(
        _ icon: String,
        size: CGFloat,
        id: String,
        tint: Color = .white,
        label: String,
        action: @escaping () -> Void
    ) -> some SwiftUI.View {
        let isHovered = hoveredButton == id
        return Button(action: action) {
            Icon(icon, size, tint: tint)
                .frame(width: 36, height: 36)
                .contentShape(Rectangle())
                .scaleEffect(isHovered ? 1.18 : 1.0)
                .animation(.easeOut(duration: 0.12), value: isHovered)
        }
        .buttonStyle(.plain)
        .onHover { hoveredButton = $0 ? id : (hoveredButton == id ? nil : hoveredButton) }
        .says(label)
        .accessibilityIdentifier(id)
    }

    /// Cinema timeline bar (3pt idle -> 7pt hover, 14pt thumb, floating time pill).
    private func cinemaScrubber(displayMs: Int64) -> some SwiftUI.View {
        let total = max(seen.lengthMs, 1)
        let frac = min(1, max(0, CGFloat(displayMs) / CGFloat(total)))
        let remaining = max(0, seen.lengthMs - displayMs)
        let positionText: String = {
            if seen.lengthMs > 0 {
                return macFallbackWord(seen, "say.position", "{at} of {length}")
                    .replacingOccurrences(of: "{at}", with: macClock(displayMs))
                    .replacingOccurrences(of: "{length}", with: macClock(seen.lengthMs))
            }
            return macClock(displayMs)
        }()

        return HStack(spacing: 14) {
            GeometryReader { geo in
                let width = max(1, geo.size.width)
                let barHeight: CGFloat = (scrubberHovered || dragging) ? 7 : 3
                let thumbSize: CGFloat = 14

                ZStack(alignment: .leading) {
                    // Hover time pill (`note 126`: #1F1F1F pill floating above bar)
                    if let hoverFrac = scrubHoverFrac, seen.lengthMs > 0 {
                        let hoverMs = Int64(Double(seen.lengthMs) * Double(hoverFrac))
                        let clampedX = min(max(hoverFrac * width, 34), width - 34)
                        Text(macClock(hoverMs))
                            .brand(14, 600)
                            .foregroundStyle(.white)
                            .monospacedDigit()
                            .padding(.horizontal, 14)
                            .frame(height: 28)
                            .background(Raised.opacity(0.96), in: MacRounded(Corner.chipEnd))
                            .position(x: clampedX, y: -22)
                    }

                    // Track background
                    Capsule()
                        .fill(Color.white.opacity(0.32))
                        .frame(height: barHeight)

                    // Played fill (brand accent)
                    Capsule()
                        .fill(Accent)
                        .frame(width: max(0, width * frac), height: barHeight)

                    // Scrubber thumb
                    Circle()
                        .fill(Accent)
                        .frame(width: thumbSize, height: thumbSize)
                        .shadow(color: .black.opacity(0.45), radius: 3)
                        .offset(x: max(0, min(width - thumbSize, width * frac - thumbSize / 2)))
                }
                .frame(height: 22)
                .contentShape(Rectangle())
                .animation(.easeOut(duration: 0.10), value: scrubberHovered || dragging)
                .onContinuousHover { phase in
                    switch phase {
                    case .active(let pt):
                        scrubberHovered = true
                        scrubHoverFrac = min(1, max(0, pt.x / width))
                        wake()
                    case .ended:
                        scrubberHovered = false
                        scrubHoverFrac = nil
                    }
                }
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { value in
                            guard seen.lengthMs > 0 else { return }
                            wake()
                            dragging = true
                            let f = min(1, max(0, value.location.x / width))
                            scrubHoverFrac = f
                            scrubMs = Double(seen.lengthMs) * Double(f)
                        }
                        .onEnded { value in
                            guard seen.lengthMs > 0 else { return }
                            let f = min(1, max(0, value.location.x / width))
                            let targetMs = Int((Double(seen.lengthMs) * Double(f)).rounded())
                            dragging = false
                            shell.act(.seek(ActionSeek(toMs: max(0, targetMs))))
                        }
                )
            }
            .frame(height: 22)
            .focusable()
            .onKeyPress(.leftArrow) {
                guard seen.lengthMs > 0 else { return .ignored }
                seekBy(-10_000)
                return .handled
            }
            .onKeyPress(.rightArrow) {
                guard seen.lengthMs > 0 else { return .ignored }
                seekBy(10_000)
                return .handled
            }
            .accessibilityRepresentation {
                Slider(
                    value: Binding(
                        get: { Double(displayMs) },
                        set: { next in
                            guard seen.lengthMs > 0 else { return }
                            let target = Int(min(Double(seen.lengthMs), max(0, next.rounded())))
                            wake()
                            shell.act(.seek(ActionSeek(toMs: target)))
                        }
                    ),
                    in: 0...Double(total),
                    step: seen.lengthMs > 0 ? min(10_000, Double(total)) : 1
                ) {
                    Text(macFallbackWord(seen, "settings.playback", "Playback"))
                }
                .accessibilityValue(positionText)
                .accessibilityIdentifier("watch.scrubber")
                .accessibilityAdjustableAction { direction in
                    guard seen.lengthMs > 0 else { return }
                    seekBy(direction == .increment ? 10_000 : -10_000)
                }
            }

            Text(seen.lengthMs > 0 ? macClock(remaining) : macClock(displayMs))
                .brand(13, 500)
                .foregroundStyle(.white.opacity(0.88))
                .monospacedDigit()
                .fixedSize()
                .accessibilityHidden(true)
        }
    }

    // MARK: - Disciplined Two-Column Audio & Subtitles Panel & Horizontal Speed Bar

    private func speedPanel(ratePercent: UInt32) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 14) {
            Text(macFallbackWord(seen, "player.speed", "Playback Speed"))
                .brand(15, 700)
                .foregroundStyle(.white)

            ZStack {
                Rectangle()
                    .fill(Color.white.opacity(0.22))
                    .frame(height: 2)
                    .padding(.horizontal, 18)
                    .offset(y: -11)

                HStack(spacing: 0) {
                    ForEach(playbackRates, id: \.self) { value in
                        let chosen = ratePercent == value
                        Button {
                            shell.act(.setRate(ActionSetRate(percent: value)))
                            showSpeed = false
                        } label: {
                            VStack(spacing: 10) {
                                ZStack {
                                    Circle()
                                        .fill(chosen ? Color.white : Color(white: 0.45))
                                        .frame(width: chosen ? 14 : 9, height: chosen ? 14 : 9)
                                    if chosen {
                                        Circle()
                                            .stroke(Accent.opacity(0.8), lineWidth: 3)
                                            .frame(width: 20, height: 20)
                                    }
                                }
                                .frame(height: 22)

                                Text(playbackRateLabel(value))
                                    .brand(12, chosen ? 700 : 500)
                                    .foregroundStyle(chosen ? .white : Muted)
                            }
                            .frame(maxWidth: .infinity)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .focusable()
                        .focused($speedFocus, equals: value)
                        .saysItsWords(state: chosen ? macFallbackWord(seen, "say.chosen", "Selected") : "")
                    }
                }
            }
            .environment(\.layoutDirection, .leftToRight)
        }
        .padding(.horizontal, 22)
        .padding(.vertical, 18)
        .frame(width: 390)
        .background(Color.black.opacity(0.60), in: MacRounded(Corner.panel))
        .macGlass(Corner.panel)
        .shadow(color: .black.opacity(0.65), radius: 22, y: 10)
        .onAppear { speedFocus = ratePercent }
        .onKeyPress(phases: .down) { press in
            let idx = speedFocus.flatMap(playbackRates.firstIndex) ?? playbackRates.firstIndex(of: ratePercent) ?? 2
            switch press.key {
            case .leftArrow, .upArrow:
                speedFocus = playbackRates[(idx + playbackRates.count - 1) % playbackRates.count]
            case .rightArrow, .downArrow:
                speedFocus = playbackRates[(idx + 1) % playbackRates.count]
            case .home:
                speedFocus = playbackRates.first
            case .end:
                speedFocus = playbackRates.last
            case .return, .space:
                shell.act(.setRate(ActionSetRate(percent: playbackRates[idx])))
                showSpeed = false
            case .escape, .tab:
                showSpeed = false
            default:
                return .ignored
            }
            return .handled
        }
    }

    /// Compatibility alias for `MacTests`.
    var tracksPopover: some SwiftUI.View { tracksPanel }

    /// Disciplined two-column Audio & Subtitles panel (`note 125`/`126`/`127`).
    var tracksPanel: some SwiftUI.View {
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let sidecars = sidecarLanguages(for: seen.play)
        let sounds = macUniqueTracks(seen.audio)
        let embeddedText = macUniqueTracks(seen.text)
        let hasSelectedText = activeSidecar != nil || embeddedText.contains(where: \.selected)
        let orderedTracks: [(id: String, act: () -> Void)] = {
            var rows: [(String, () -> Void)] = []
            if sounds.isEmpty {
                rows.append(("audio.default", {}))
            } else {
                for track in sounds {
                    rows.append(("audio.\(track.id)", { shell.act(.selectAudio(ActionSelectAudio(track: track.id))) }))
                }
            }
            rows.append(("sub.off", { shell.act(.selectText(ActionSelectText(track: nil))) }))
            for track in embeddedText {
                rows.append(("sub.\(track.id)", { shell.act(.selectText(ActionSelectText(track: track.id))) }))
            }
            for language in sidecars {
                if let firstFile = language.files.first {
                    rows.append(("sidecar.\(language.lang)", { shell.act(.selectText(ActionSelectText(track: firstFile.id))) }))
                }
            }
            if activeSidecarHasMultipleFiles(for: seen.play) {
                rows.append(("sub.next", { shell.act(.nextSubtitleFile(ActionNextSubtitleFile())) }))
            }
            return rows
        }()

        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                // Left column: Audio
                VStack(alignment: .leading, spacing: 4) {
                    Text(macFallbackWord(seen, "player.audio", "Audio"))
                        .brand(15, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 12)
                        .padding(.bottom, 8)
                        .accessibilityAddTraits(.isHeader)

                    ScrollView(.vertical, showsIndicators: false) {
                        VStack(alignment: .leading, spacing: 2) {
                            if sounds.isEmpty {
                                trackOptionRow(
                                    id: "audio.default",
                                    label: macFallbackWord(seen, "player.audio", "Audio"),
                                    selected: true
                                ) {}
                            } else {
                                ForEach(sounds, id: \.id) { track in
                                    trackOptionRow(
                                        id: "audio.\(track.id)",
                                        label: macTrackName(track, seen.language, fallback: macWordOrEnglish(seen, "player.original", english: "Original", elsewhere: seen.say("player.audio"))),
                                        selected: track.selected
                                    ) {
                                        shell.act(.selectAudio(ActionSelectAudio(track: track.id)))
                                    }
                                }
                            }
                        }
                    }
                    .frame(maxHeight: 210)
                }
                .frame(width: 210, alignment: .leading)
                .padding(.vertical, 16)
                .padding(.horizontal, 10)

                Rectangle()
                    .fill(Color.white.opacity(0.10))
                    .frame(width: 1)
                    .padding(.vertical, 14)

                // Right column: Subtitles
                VStack(alignment: .leading, spacing: 4) {
                    Text(macFallbackWord(seen, "player.subtitles", "Subtitles"))
                        .brand(15, 700)
                        .foregroundStyle(.white)
                        .padding(.horizontal, 12)
                        .padding(.bottom, 8)
                        .accessibilityAddTraits(.isHeader)

                    ScrollView(.vertical, showsIndicators: false) {
                        VStack(alignment: .leading, spacing: 2) {
                            trackOptionRow(
                                id: "sub.off",
                                label: macFallbackWord(seen, "player.subtitles_off", "Off"),
                                selected: !hasSelectedText
                            ) {
                                shell.act(.selectText(ActionSelectText(track: nil)))
                            }

                            ForEach(embeddedText, id: \.id) { track in
                                let selected = activeSidecar == nil && track.selected
                                trackOptionRow(
                                    id: "sub.\(track.id)",
                                    label: macTrackName(track, seen.language, fallback: macFallbackWord(seen, "player.subtitles", "Subtitles")),
                                    selected: selected
                                ) {
                                    shell.act(.selectText(ActionSelectText(track: track.id)))
                                }
                            }

                            ForEach(sidecars, id: \.lang) { language in
                                if let firstFile = language.files.first {
                                    let selected = activeSidecar != nil && language.files.contains { $0.id == activeSidecar }
                                    trackOptionRow(
                                        id: "sidecar.\(language.lang)",
                                        label: language.label.isEmpty ? language.lang : language.label,
                                        selected: selected
                                    ) {
                                        shell.act(.selectText(ActionSelectText(track: firstFile.id)))
                                    }
                                }
                            }
                        }
                    }
                    .frame(maxHeight: 210)
                }
                .frame(width: 210, alignment: .leading)
                .padding(.vertical, 16)
                .padding(.horizontal, 10)
            }

            if activeSidecarHasMultipleFiles(for: seen.play) {
                Divider().overlay(Color.white.opacity(0.10))
                Button {
                    shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                } label: {
                    HStack {
                        Text(macFallbackWord(seen, "player.next_subtitle", "Try another subtitle"))
                            .brand(13, 600)
                            .foregroundStyle(Accent)
                        Spacer()
                    }
                    .padding(.horizontal, 22)
                    .frame(height: 38)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .focusable()
                .focused($trackFocus, equals: "sub.next")
            }
        }
        .fixedSize(horizontal: true, vertical: true)
        .background(Color.black.opacity(0.60), in: MacRounded(Corner.panel))
        .macGlass(Corner.panel)
        .shadow(color: .black.opacity(0.65), radius: 22, y: 10)
        .onAppear { trackFocus = orderedTracks.first?.id }
        .onKeyPress(phases: .down) { press in
            guard !orderedTracks.isEmpty else { return .ignored }
            let idx = trackFocus.flatMap { id in orderedTracks.firstIndex { $0.id == id } } ?? 0
            switch press.key {
            case .downArrow, .rightArrow:
                trackFocus = orderedTracks[(idx + 1) % orderedTracks.count].id
            case .upArrow, .leftArrow:
                trackFocus = orderedTracks[(idx + orderedTracks.count - 1) % orderedTracks.count].id
            case .home:
                trackFocus = orderedTracks.first?.id
            case .end:
                trackFocus = orderedTracks.last?.id
            case .return, .space:
                orderedTracks[idx].act()
            case .escape, .tab:
                showTracks = false
            default:
                return .ignored
            }
            return .handled
        }
    }

    private func trackOptionRow(id: String, label: String, selected: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        let isHovered = hoveredTrackRow == id || trackFocus == id
        return Button(action: action) {
            HStack(spacing: 10) {
                Icon("icon_check", 14, tint: .white)
                    .opacity(selected ? 1.0 : 0.0)
                    .frame(width: 16)
                Text(label)
                    .brand(14, selected ? 600 : 400)
                    .foregroundStyle(selected ? .white : .white.opacity(isHovered ? 0.92 : 0.72))
                    .lineLimit(1)
                    .truncationMode(.tail)
                Spacer(minLength: 4)
            }
            .padding(.horizontal, 10)
            .frame(height: 34)
            .background(
                isHovered ? Color.white.opacity(0.10) : Color.clear,
                in: RoundedRectangle(cornerRadius: Corner.field, style: .continuous)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .focusable()
        .focused($trackFocus, equals: id)
        .focusEffectDisabled()
        .onHover { hovering in
            hoveredTrackRow = hovering ? id : (hoveredTrackRow == id ? nil : hoveredTrackRow)
        }
        .saysItsWords(state: selected ? macFallbackWord(seen, "say.chosen", "Selected") : "")
    }
}

/// The rating of what is playing, and never the rating of a title whose page was open before it.
/// Falls back to an active `ageCard` time window before title details arrive.
func macAgeMark(_ detail: TitleDetail?, playing play: PlayView?, positionMs: Int64 = 0) -> AgeMark? {
    guard let play, play.hasTitle else { return nil }
    if let detail, detail.title == play.title, detail.hasAge,
       !detail.age.label.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        return detail.age
    }
    let pos = UInt64(max(0, positionMs))
    if let card = play.windows.first(where: { $0.kind == .ageCard && pos >= $0.startMs && pos < $0.endMs }),
       card.hasText {
        let label = card.text.trimmingCharacters(in: .whitespacesAndNewlines)
        if !label.isEmpty {
            return AgeMark.with {
                $0.label = label
                $0.tone = .unspecified
            }
        }
    }
    return nil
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

func macTrackName(_ track: Track, _ language: String, fallback: String = "Original") -> String {
    let locale = language.isEmpty ? "en" : language
    if let lang = track.hasLang ? track.lang.lowercased() : nil,
       !lang.isEmpty, lang != "und", lang != "zxx",
       let word = Locale(identifier: locale).localizedString(forLanguageCode: lang),
       !word.isEmpty {
        return word.prefix(1).uppercased() + word.dropFirst()
    }
    let label = track.label.trimmingCharacters(in: .whitespacesAndNewlines)
    return label.isEmpty || ["unknown", "und", "zxx"].contains(label.lowercased()) ? fallback : label
}
