import Contract
import Foundation
import Ports
import SwiftUI

/// Standard viewer-selectable playback speeds as percentages of normal speed.
public let playbackRates: [UInt32] = [50, 75, 100, 125, 150, 200]

/// Formats a playback rate percentage (e.g. `50 -> "0.5x"`, `100 -> "1.0x"`, `125 -> "1.25x"`).
public func playbackRateLabel(_ percent: UInt32) -> String {
    if percent % 100 == 0 {
        return "\(percent / 100).0x"
    }
    if percent % 10 == 0 {
        return String(format: "%.1fx", Double(percent) / 100.0)
    }
    return String(format: "%.2fx", Double(percent) / 100.0)
}

/// Active playback speed percentage from `PlayView` (absent means 100 / 1.0x).
public func currentRatePercent(for play: PlayView?) -> UInt32 {
    guard let play, play.hasRatePercent else { return 100 }
    return play.ratePercent
}

/// Sidecar subtitle languages discovered by Core from `/v1/subtitles`.
public func sidecarLanguages(for play: PlayView?) -> [SubtitleLanguage] {
    guard let play, play.hasSubtitles else { return [] }
    return play.subtitles.languages.filter { !$0.files.isEmpty }
}

/// Currently active sidecar subtitle file ID from Core, if any.
public func activeSidecarFileId(for play: PlayView?) -> String? {
    guard let play, play.hasActiveSubtitleFile, !play.activeSubtitleFile.isEmpty else { return nil }
    return play.activeSubtitleFile
}

/// The sidecar language containing `play.activeSubtitleFile`, if any.
public func activeSidecarLanguage(for play: PlayView?) -> SubtitleLanguage? {
    guard let activeId = activeSidecarFileId(for: play) else { return nil }
    return sidecarLanguages(for: play).first { lang in
        lang.files.contains { $0.id == activeId }
    }
}

/// True when the active sidecar subtitle language offers more than one file to cycle through.
public func activeSidecarHasMultipleFiles(for play: PlayView?) -> Bool {
    (activeSidecarLanguage(for: play)?.files.count ?? 0) > 1
}

/// Finds the active cue text whose `startMs...endMs` window covers `positionMs`.
public func activeCueText(in cues: [Cue], at positionMs: Int64) -> String? {
    guard !cues.isEmpty, positionMs >= 0 else { return nil }
    let pos = UInt64(positionMs)
    var low = 0
    var high = cues.count - 1
    while low <= high {
        let mid = low + (high - low) / 2
        let cue = cues[mid]
        if pos < cue.startMs {
            high = mid - 1
        } else if pos > cue.endMs {
            low = mid + 1
        } else {
            return cue.text.isEmpty ? nil : cue.text
        }
    }
    return nil
}

/// Fetches `/v1/subtitles/{fileId}` via `shell.ask` when Core selects a sidecar subtitle file and
/// renders the active cue (`startMs...endMs`) over the video stage.
public struct SidecarSubtitleOverlay: SwiftUI.View {
    let shell: Shell
    let fileId: String?
    let positionMs: Int64
    let bottomPadding: CGFloat
    let fontSize: CGFloat

    @State private var cues: [Cue] = []
    @State private var liveMs: Int64? = nil

    public init(
        shell: Shell,
        fileId: String?,
        positionMs: Int64,
        bottomPadding: CGFloat = 96,
        fontSize: CGFloat = 20
    ) {
        self.shell = shell
        self.fileId = fileId
        self.positionMs = positionMs
        self.bottomPadding = bottomPadding
        self.fontSize = fontSize
    }

    public var body: some SwiftUI.View {
        let currentMs = liveMs ?? positionMs
        let line = activeCueText(in: cues, at: currentMs)

        Group {
            if let line {
                VStack {
                    Spacer(minLength: 0)
                    Text(line)
                        .brand(fontSize, 600)
                        .foregroundStyle(.white)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 8)
                        .background(Color.black.opacity(0.72), in: RoundedRectangle(cornerRadius: 8))
                        .padding(.horizontal, 32)
                        .padding(.bottom, bottomPadding)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
        }
        .task(id: fileId) {
            cues = []
            liveMs = nil
            guard let fileId, !fileId.isEmpty else { return }
            let encoded = fileId.addingPercentEncoding(
                withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~"))
            ) ?? fileId
            let (status, data) = await shell.askStatus("/v1/subtitles/\(encoded)")
            guard !Task.isCancelled, (200...299).contains(status),
                  let body = try? SubtitleBody(serializedBytes: data) else {
                return
            }
            cues = body.cues
            while !Task.isCancelled {
                let now = shell.player.now()
                liveMs = now > 0 ? now : nil
                try? await Task.sleep(nanoseconds: 200_000_000)
            }
        }
    }
}
