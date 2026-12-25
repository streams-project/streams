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
    @State private var rate = 100

    private let rates = [75, 100, 125, 150, 200]

    var body: some SwiftUI.View {
        let playing = seen.play?.state == .playing
        let titleName = seen.detail?.name ?? ""
        ZStack {
            Color.black.ignoresSafeArea()
            #if canImport(AppKit)
            MacVideoSurface(player: shell.player)
                .ignoresSafeArea()
                .accessibilityHidden(true)
            #endif

            if showControls {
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
                                shell.act(.seek(ActionSeek(toMs: max(0, Int(seen.positionMs) - 10_000))))
                            } label: {
                                Icon("icon_back_10", 22, tint: .white)
                                    .frame(width: 40, height: 40)
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.leftArrow, modifiers: [])

                            Button {
                                shell.act(playing ? .pause(ActionPause()) : .unpause(ActionUnpause()))
                            } label: {
                                Icon(playing ? "icon_pause" : "icon_play", 26, tint: Back)
                                    .frame(width: 48, height: 48)
                                    .background(Color.white, in: Circle())
                            }
                            .buttonStyle(.plain)
                            .keyboardShortcut(.space, modifiers: [])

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

                            Spacer()

                            Menu {
                                ForEach(rates, id: \.self) { value in
                                    Button("\(Double(value) / 100.0, specifier: "%.2g")×") {
                                        rate = value
                                        shell.player.command(.rate(DriverCommandRate(percent: value)))
                                    }
                                }
                            } label: {
                                Text("\(Double(rate) / 100.0, specifier: "%.2g")×")
                                    .brand(13, 700)
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 12)
                                    .frame(height: 36)
                                    .background(Raised.opacity(0.85), in: RoundedRectangle(cornerRadius: Corner.button))
                            }
                            .menuStyle(.borderlessButton)
                            .fixedSize()

                            Button { showTracks.toggle() } label: {
                                HStack(spacing: 6) {
                                    Icon("icon_subtitles", 18, tint: .white)
                                    Text(macFallbackWord(seen, "player.subtitles", "Tracks"))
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
                            colors: [Color.clear, Color.black.opacity(0.82)],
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
        VStack(alignment: .leading, spacing: 14) {
            Text(macFallbackWord(seen, "player.audio", "Audio")).brand(13, 700).foregroundStyle(Muted)
            if seen.audio.isEmpty {
                Text("Default").brand(13, 400).foregroundStyle(.white)
            } else {
                ForEach(seen.audio, id: \.id) { track in
                    Button {
                        shell.act(.selectAudio(ActionSelectAudio(track: track.id)))
                    } label: {
                        HStack {
                            Text(track.label ?? track.lang ?? track.id).foregroundStyle(.white)
                            Spacer()
                            if track.selected == true { Icon("icon_check", 14, tint: Accent) }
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
                Text(macFallbackWord(seen, "player.subtitles.off", "Off")).foregroundStyle(.white)
            }
            .buttonStyle(.plain)
            ForEach(seen.text, id: \.id) { track in
                Button {
                    shell.act(.selectText(ActionSelectText(track: track.id)))
                } label: {
                    HStack {
                        Text(track.label ?? track.lang ?? track.id).foregroundStyle(.white)
                        Spacer()
                        if track.selected == true { Icon("icon_check", 14, tint: Accent) }
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(16)
        .frame(width: 240)
        .background(Plate)
    }
}
