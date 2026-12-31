import Contract
import Ports
import SurfacesShared
import SwiftUI

/// Every sound, every language to read and every speed, in the television's three columns.
struct TrackPanel: SwiftUI.View {
    let shell: Shell
    let seen: Seen
    let page: Page
    let close: () -> Void

    var body: some SwiftUI.View {
        let sounds = oneOfEach(seen.audio), lines = linesOf(seen), rate = currentRatePercent(for: seen.play)
        VStack(alignment: .trailing, spacing: 12) {
            HStack(alignment: .top, spacing: 24) {
                if !sounds.isEmpty {
                    column("player.audio") {
                        ForEach(sounds, id: \.id) { sound in
                            line(nameOf(sound, seen.language), sound.selected) { shell.act(.selectAudio(ActionSelectAudio(track: sound.id))) }
                        }
                    }
                }
                column("player.subtitles") {
                    line(seen.say("player.subtitles_off"), !lines.contains(where: \.selected)) {
                        shell.act(.selectText(ActionSelectText(track: nil)))
                    }
                    ForEach(lines, id: \.id) { words in
                        line(nameOf(words, seen.language), words.selected) { shell.act(.selectText(ActionSelectText(track: words.id))) }
                    }
                    if activeSidecarHasMultipleFiles(for: seen.play) {
                        line(seen.say("player.next_subtitle"), false) { shell.act(.nextSubtitleFile(ActionNextSubtitleFile())) }
                    }
                }
                if !isLive(seen) {
                    column("player.speed") {
                        ForEach(playbackRates, id: \.self) { percent in
                            line(number(playbackRateLabel(percent)), percent == rate) { shell.act(.setRate(ActionSetRate(percent: percent))) }
                        }
                    }
                }
            }
            Pill(word: seen.say("common.done"), first: true, page: page, act: close)
        }
        // The transport runs left to right, but its lists follow the language.
        .environment(\.layoutDirection, seen.rtl ? .rightToLeft : .leftToRight)
        .padding(24)
        .glass(Round.panel)
        .padding(.horizontal, 20)
        .forward(Depth.panel)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
    }

    private func column(_ head: String, @ViewBuilder _ lines: () -> some SwiftUI.View) -> some SwiftUI.View {
        let speeds = Reach.target * CGFloat(playbackRates.count) + 48
        let height = min(page.height - 160, max(page.height * 0.56, speeds))
        return VStack(alignment: .leading, spacing: 8) {
            Text(seen.say(head)).brand(20, 700).foregroundStyle(Ink).padding(.leading, 16).accessibilityAddTraits(.isHeader)
            ScrollView { VStack(spacing: 0) { lines() } }.scrollIndicators(.hidden)
        }
        // Leave space for Done, the glass inset and a margin above and below the panel.
        .frame(maxWidth: 300, maxHeight: height, alignment: .topLeading)
    }

    private func line(_ word: String, _ chosen: Bool, _ act: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: act) {
            HStack(spacing: 12) {
                Icon("icon_check", 20, tint: Ink).opacity(chosen ? 1 : 0).decoration()
                Text(word).brand(17, chosen ? 700 : 500).foregroundStyle(Ink).lineLimit(2).multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .frame(minHeight: Reach.target)
            .background(chosen ? Quiet : .clear, in: Capsule())
        }
        .buttonStyle(.plain)
        .reachable(says: word, state: chosen ? seen.say("say.chosen") : "", corner: Reach.target / 2)
    }
}
