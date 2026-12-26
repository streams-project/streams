import Contract
import Ports
import SurfacesShared
import SwiftUI
#if canImport(AppKit)
import AppKit
#endif

#if canImport(AppKit)
private struct MacVideoSurface: NSViewRepresentable {
    let player: Player

    func makeNSView(context: Context) -> NSView {
        player.picture(context) as? NSView ?? NSView()
    }

    func updateNSView(_ nsView: NSView, context: Context) {}
}
#endif

struct MacWatchView: SwiftUI.View {
    let shell: Shell
    let seen: Seen

    @State private var showControls = true
    @State private var showTracks = false
    @State private var volume = 100
    @State private var muted = false

    private var activeSkipWindow: TimeWindow? {
        let pos = UInt64(max(0, seen.positionMs))
        return seen.play?.windows.first { w in
            (w.kind == .intro || w.kind == .recap) && w.hasSeekToMs && pos >= w.startMs && pos < w.endMs
        }
    }

    var body: some SwiftUI.View {
        let state = seen.play?.state
        let playing = state == .playing
        let buffering = state == .resolving || state == .starting || state == .stalled
        let failed = state == .failed
        let stillAsking = seen.play?.stillAsking == true
        let titleName = seen.detail?.name ?? ""
        let ratePercent = currentRatePercent(for: seen.play)
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let hasMultipleSidecars = activeSidecarHasMultipleFiles(for: seen.play)

        ZStack {
            Color.black.ignoresSafeArea()
            #if canImport(AppKit)
            MacVideoSurface(player: shell.player)
                .ignoresSafeArea()
                .accessibilityHidden(true)
            #endif

            SidecarSubtitleOverlay(
                shell: shell,
                fileId: activeSidecar,
                positionMs: seen.positionMs,
                bottomPadding: showControls ? 150 : 48,
                fontSize: 22
            )

            if buffering && !failed {
                ProgressView().tint(.white).scaleEffect(1.3)
            }

            if failed {
                VStack(spacing: 16) {
                    Text(macFallbackWord(seen, "error.no_source", "Playback failed."))
                        .brand(18, 700)
                        .foregroundStyle(.white)
                    HStack(spacing: 12) {
                        Button { shell.back() } label: {
                            Text(macFallbackWord(seen, "player.back", "Back"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 18)
                                .frame(height: 40)
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)

                        Button { shell.retry() } label: {
                            Text(macFallbackWord(seen, "error.try_again", "Try again"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .padding(.horizontal, 20)
                                .frame(height: 40)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(28)
                .background(Plate.opacity(0.95), in: RoundedRectangle(cornerRadius: Corner.panel))
            } else if stillAsking {
                VStack(spacing: 16) {
                    Text(macFallbackWord(seen, "player.still", "Are you still watching?"))
                        .brand(20, 700)
                        .foregroundStyle(.white)
                    HStack(spacing: 12) {
                        Button { shell.back() } label: {
                            Text(macFallbackWord(seen, "player.still.no", "I'm Done"))
                                .brand(14, 600)
                                .foregroundStyle(.white)
                                .padding(.horizontal, 18)
                                .frame(height: 40)
                                .background(Raised, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)

                        Button { shell.act(.unpause(ActionUnpause())) } label: {
                            Text(macFallbackWord(seen, "player.still.yes", "Continue Watching"))
                                .brand(14, 700)
                                .foregroundStyle(Back)
                                .padding(.horizontal, 20)
                                .frame(height: 40)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(28)
                .background(Plate.opacity(0.95), in: RoundedRectangle(cornerRadius: Corner.panel))
            } else if showControls {
                VStack {
                    // Top bar
                    HStack(spacing: 12) {
                        Button { shell.back() } label: {
                            HStack(spacing: 6) {
                                Icon("icon_back", 18, tint: .white)
                                Text(macFallbackWord(seen, "player.back", "Back"))
                                    .brand(14, 600)
                                    .foregroundStyle(.white)
                            }
                            .padding(.horizontal, 12)
                            .frame(height: 36)
                            .background(Color.black.opacity(0.55), in: RoundedRectangle(cornerRadius: Corner.button))
                        }
                        .buttonStyle(.plain)
                        .keyboardShortcut(.escape, modifiers: [])

                        if !titleName.isEmpty {
                            Text(titleName)
                                .brand(16, 700)
                                .foregroundStyle(.white)
                                .lineLimit(1)
                        }
                        if let ep = seen.play.flatMap({ $0.hasEpisode ? $0.episode : nil }) {
                            Text("S\(ep.season) E\(ep.episode)")
                                .brand(13, 600)
                                .foregroundStyle(Muted)
                        }
                        Spacer()
                        if shell.player.isPictureInPictureSupported {
                            Button { shell.player.togglePictureInPicture() } label: {
                                Image(systemName: shell.player.isPictureInPictureActive ? "pip.exit" : "pip.enter")
                                    .foregroundStyle(.white)
                                    .frame(width: 36, height: 36)
                                    .background(Color.black.opacity(0.55), in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(20)

                    Spacer()

                    // Contextual Skip Intro/Recap & Next Episode pills
                    HStack {
                        Spacer()
                        if let skip = activeSkipWindow, skip.hasSeekToMs {
                            let toMs = Int(skip.seekToMs)
                            let labelKey = skip.kind == .recap ? "player.skip_recap" : "player.skip_intro"
                            Button {
                                shell.act(.seek(ActionSeek(toMs: toMs)))
                            } label: {
                                Text(macFallbackWord(seen, labelKey, skip.kind == .recap ? "Skip Recap" : "Skip Intro"))
                                    .brand(14, 700)
                                    .foregroundStyle(Back)
                                    .padding(.horizontal, 18)
                                    .frame(height: 38)
                                    .background(Color.white, in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .buttonStyle(.plain)
                            .saysItsWords()
                        }
                        if let play = seen.play, play.hasNextEpisode, play.hasTitle {
                            let next = play.nextEpisode
                            let titleKey = play.title
                            Button {
                                let path = macTitlePath(titleKey)
                                shell.go("\(Address.watch)\(path)/\(next.season)/\(next.episode)")
                            } label: {
                                HStack(spacing: 6) {
                                    Text(macFallbackWord(seen, "player.next", "Next Episode"))
                                        .brand(14, 700)
                                        .foregroundStyle(.white)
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
                    .padding(.bottom, 6)

                    // Bottom controls
                    VStack(spacing: 12) {
                        HStack(spacing: 12) {
                            Text(macClock(seen.positionMs)).brand(12, 600).foregroundStyle(.white).monospacedDigit()
                            Slider(
                                value: Binding(
                                    get: { seen.lengthMs > 0 ? Double(seen.positionMs) / Double(seen.lengthMs) : 0 },
                                    set: { frac in
                                        let toMs = Int(Double(seen.lengthMs) * frac)
                                        shell.act(.seek(ActionSeek(toMs: toMs)))
                                    }
                                ),
                                in: 0...1
                            )
                            .tint(Accent)
                            Text(macClock(seen.lengthMs)).brand(12, 600).foregroundStyle(Muted).monospacedDigit()
                        }

                        HStack(spacing: 12) {
                            Button {
                                shell.act(.seek(ActionSeek(toMs: 0)))
                            } label: {
                                Icon("icon_restart", 20, tint: .white)
                                    .frame(width: 36, height: 36)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut("r", modifiers: [])
                            .says(macFallbackWord(seen, "player.restart", "Start Over"))

                            Button {
                                shell.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
                            } label: {
                                Icon("icon_back_10", 22, tint: .white)
                                    .frame(width: 40, height: 40)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.leftArrow, modifiers: [])
                            .says(macFallbackWord(seen, "player.back_10", "Seek back 10 seconds"))

                            Button {
                                shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
                            } label: {
                                Icon(playing ? "icon_pause" : "icon_play", 26, tint: Back)
                                    .frame(width: 48, height: 48)
                                    .background(Color.white, in: Circle())
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.space, modifiers: [])
                            .says(macFallbackWord(seen, playing ? "say.pause" : "common.play", playing ? "Pause" : "Play"))

                            Button {
                                let target = Int(seen.positionMs) + 10_000
                                let clamped = seen.lengthMs > 0 ? min(Int(seen.lengthMs), target) : target
                                shell.act(.seek(ActionSeek(toMs: clamped)))
                            } label: {
                                Icon("icon_forward_10", 22, tint: .white)
                                    .frame(width: 40, height: 40)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.rightArrow, modifiers: [])
                            .says(macFallbackWord(seen, "player.forward_10", "Seek forward 10 seconds"))

                            Button {
                                muted.toggle()
                                shell.player.command(DriverCommand.with {
                                    $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(muted ? 0 : volume) }
                                })
                            } label: {
                                Icon(muted || volume == 0 ? "icon_muted" : "icon_speaker", 20, tint: .white)
                                    .frame(width: 36, height: 36)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut("m", modifiers: [])
                            .says(macFallbackWord(seen, "player.unmute", "Mute"))

                            Slider(
                                value: Binding(
                                    get: { muted ? 0 : Double(volume) },
                                    set: { next in
                                        volume = Int(next)
                                        muted = volume == 0
                                        shell.player.command(DriverCommand.with {
                                            $0.volume = DriverCommand.Volume.with { $0.percent = UInt32(volume) }
                                        })
                                    }
                                ),
                                in: 0...100
                            )
                            .frame(width: 84)
                            .tint(.white)

                            Spacer()

                            Menu {
                                ForEach(playbackRates, id: \.self) { value in
                                    Button {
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
                                    .brand(13, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 12)
                                    .frame(height: 36)
                                    .background(Raised.opacity(0.85), in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .menuStyle(.borderlessButton)
                            .fixedSize()
                            .help(macFallbackWord(seen, "player.speed", "Playback speed"))
                            .accessibilityLabel(macFallbackWord(seen, "player.speed", "Playback speed"))
                            .accessibilityValue(playbackRateLabel(ratePercent))

                            if hasMultipleSidecars {
                                Button {
                                    shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                                } label: {
                                    Text(macFallbackWord(seen, "player.next_subtitle", "Try another subtitle"))
                                        .brand(13, 600)
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 12)
                                        .frame(height: 36)
                                        .background(Raised.opacity(0.85), in: RoundedRectangle(cornerRadius: Corner.button))
                                }
                                .buttonStyle(.plain)
                                .saysItsWords()
                            }

                            Button { showTracks.toggle() } label: {
                                HStack(spacing: 6) {
                                    Icon("icon_subtitles", 18, tint: .white)
                                    Text(macFallbackWord(seen, "player.subtitles", "Subtitles"))
                                        .brand(13, 600)
                                        .foregroundStyle(.white)
                                }
                                .padding(.horizontal, 12)
                                .frame(height: 36)
                                .background(Raised.opacity(0.85), in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .buttonStyle(.plain)
                            .popover(isPresented: $showTracks) {
                                tracksPopover
                            }
                        }
                    }
                    .padding(20)
                    .background(
                        LinearGradient(
                            colors: [Color.clear, Color.black.opacity(0.86)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
                }
            }
        }
        .contentShape(Rectangle())
        .onTapGesture {
            withAnimation(.easeInOut(duration: 0.16)) { showControls.toggle() }
        }
        .environment(\.layoutDirection, .leftToRight)
    }

    private var tracksPopover: some SwiftUI.View {
        let activeSidecar = activeSidecarFileId(for: seen.play)
        let sidecars = sidecarLanguages(for: seen.play)
        let hasSelectedText = activeSidecar != nil || seen.text.contains(where: \.selected)

        return VStack(alignment: .leading, spacing: 14) {
            Text(macFallbackWord(seen, "player.audio", "Audio")).brand(13, 700).foregroundStyle(Muted)
            if seen.audio.isEmpty {
                Text(macFallbackWord(seen, "settings.off", "Default")).brand(13, 400).foregroundStyle(.white)
            } else {
                ForEach(seen.audio, id: \.id) { track in
                    Button {
                        shell.act(.selectAudio(ActionSelectAudio(track: track.id)))
                    } label: {
                        HStack {
                            Text(track.hasLabel ? track.label : (track.hasLang ? track.lang : track.id)).foregroundStyle(.white)
                            Spacer()
                            if track.selected { Icon("icon_check", 14, tint: Accent) }
                        }
                    }
                    .buttonStyle(.plain)
                }
            }

            Divider()

            Text(macFallbackWord(seen, "player.subtitles", "Subtitles")).brand(13, 700).foregroundStyle(Muted)
            Button {
                shell.act(.selectText(ActionSelectText(track: nil)))
            } label: {
                HStack {
                    Text(macFallbackWord(seen, "player.subtitles_off", "Off")).foregroundStyle(.white)
                    Spacer()
                    if !hasSelectedText { Icon("icon_check", 14, tint: Accent) }
                }
            }
            .buttonStyle(.plain)
            ForEach(seen.text, id: \.id) { track in
                Button {
                    shell.act(.selectText(ActionSelectText(track: track.id)))
                } label: {
                    HStack {
                        Text(track.hasLabel ? track.label : (track.hasLang ? track.lang : track.id)).foregroundStyle(.white)
                        Spacer()
                        if activeSidecar == nil && track.selected { Icon("icon_check", 14, tint: Accent) }
                    }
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
                            Text(language.label.isEmpty ? language.lang : language.label).foregroundStyle(.white)
                            Spacer()
                            if selected { Icon("icon_check", 14, tint: Accent) }
                        }
                    }
                    .buttonStyle(.plain)
                }
            }
            if activeSidecarHasMultipleFiles(for: seen.play) {
                Divider()
                Button {
                    shell.act(.nextSubtitleFile(ActionNextSubtitleFile()))
                } label: {
                    Text(macFallbackWord(seen, "player.next_subtitle", "Try another subtitle"))
                        .brand(13, 600)
                        .foregroundStyle(Accent)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(16)
        .frame(width: 240)
        .background(Plate)
    }
}
